//! What NetEase answered, kept for a while in the plugin's memory, so that scrolling through a list,
//! playing it, reading its details and opening it again ask for nothing twice (ADR-0053). NetEase
//! counts requests, and answers "too frequent" after too many.
//!
//! A list a person opens stays as it was read for ten minutes, or until the account's playlists say
//! that its songs changed; what tells the plugin about changes (those playlists, the saved albums,
//! the followed artists) is asked for again after two. Nothing here is written anywhere. Signing in
//! or out forgets it all, and so does Refresh in the app, which starts the plugin anew.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jf_plugin_sdk::prelude::*;

use crate::model::{Album, Artist, Entries, Playlist};

/// How long a playlist's songs, an album and an artist stay as they were read.
pub const LIST_MS: u64 = 10 * 60 * 1000;
/// How long the account's own lists do: its playlists, saved albums and followed artists.
pub const ACCOUNT_MS: u64 = 2 * 60 * 1000;
/// How long Discover's lists do; NetEase makes them once a day or so.
pub const DISCOVER_MS: u64 = 30 * 60 * 1000;
/// How long a song's facts and rights, and its lyrics do.
pub const SONG_MS: u64 = 60 * 60 * 1000;

/// About how many songs are kept: more than Jellyfesh gathers of one list (5,000).
const MAX_SONGS: usize = 6_000;

/// Values by key with the time each was read. When it is full, the oldest goes.
#[derive(Debug)]
pub struct Kept<K, V> {
    most: usize,
    entries: Vec<(K, u64, V)>,
}

impl<K: PartialEq, V: Clone> Kept<K, V> {
    const fn new(most: usize) -> Kept<K, V> {
        Kept {
            most,
            entries: Vec::new(),
        }
    }

    /// The value of `key`, if it was read less than `age` ago.
    pub fn get(&self, key: &K, now: u64, age: u64) -> Option<V> {
        self.read(key)
            .filter(|(at, _)| now.saturating_sub(*at) < age)
            .map(|(_, value)| value)
    }

    /// The value of `key` however old, and when it was read.
    fn read(&self, key: &K) -> Option<(u64, V)> {
        self.entries
            .iter()
            .find(|(k, ..)| k == key)
            .map(|(_, at, value)| (*at, value.clone()))
    }

    pub fn put(&mut self, key: K, now: u64, value: V) {
        self.entries.retain(|(k, ..)| *k != key);
        if self.entries.len() >= self.most {
            self.entries.remove(0);
        }
        self.entries.push((key, now, value));
    }
}

/// A song as an item, with what its details add.
#[derive(Debug)]
pub struct KeptSong {
    pub item: Item,
    /// Its picture's address, without a size.
    pub picture: Option<String>,
    /// When it came out (ms since 1970).
    pub released: Option<i64>,
}

/// A playlist: its facts, and the ids of all its songs.
#[derive(Debug)]
pub struct KeptPlaylist {
    /// Without its songs (`tracks`, `track_ids`).
    pub facts: Playlist,
    pub ids: Vec<u64>,
    /// When its songs last changed, by the playlist itself or by the account's playlists as they were
    /// when it was read: whichever is later, so a playlist that lags behind them is not asked for
    /// over and over.
    pub changed: Option<i64>,
}

/// An album and its songs.
#[derive(Debug)]
pub struct KeptAlbum {
    pub facts: Album,
    pub songs: Vec<Item>,
}

/// A stretch of a list NetEase pages itself.
#[derive(Debug)]
pub struct KeptStretch {
    pub items: Vec<Item>,
    /// How many entries NetEase gave, the ones that make no item included.
    pub given: usize,
    /// Whether more follow.
    pub more: bool,
    /// How many the whole list has, if said.
    pub total: Option<i64>,
}

impl KeptStretch {
    pub fn new<T>(
        entries: &Entries<T>,
        item: impl Fn(&T) -> Option<Item>,
        more: bool,
        total: Option<i64>,
    ) -> KeptStretch {
        KeptStretch {
            items: entries.list.iter().filter_map(item).collect(),
            given: entries.given,
            more,
            total,
        }
    }
}

/// NetEase's own song for one from another source.
#[derive(Debug)]
pub struct KeptMatch {
    pub id: u64,
    /// Its picture's address, without a size.
    pub picture: Option<String>,
}

/// What a song from another source is searched by: the words, its album and its length.
type Wanted = (String, Option<String>, Option<u32>);

/// Everything kept.
#[derive(Debug)]
pub struct Store {
    /// Songs by id; `None` for one NetEase no longer has.
    songs: HashMap<u64, (u64, Option<Rc<KeptSong>>)>,
    playlists: Kept<u64, Rc<KeptPlaylist>>,
    /// An artist's fifty albums and some more: they play one after another.
    pub albums: Kept<u64, Rc<KeptAlbum>>,
    pub artists: Kept<u64, Rc<Artist>>,
    /// Stretches of the lists NetEase pages itself, by path and offset.
    stretches: Kept<(String, usize), Rc<KeptStretch>>,
    /// Discover's lists by name.
    pub lists: Kept<String, Rc<Vec<Item>>>,
    /// The account's playlists, the liked songs' first.
    account: Option<(u64, Rc<Vec<Playlist>>)>,
    /// The liked ids of an account without a playlist of its liked songs.
    pub liked: Kept<u64, Rc<Vec<u64>>>,
    /// Lyrics by song, and whether they have the translation.
    pub lyrics: Kept<(u64, bool), Option<LyricPayload>>,
    /// NetEase's songs for songs from other sources.
    pub matches: Kept<Wanted, Option<Rc<KeptMatch>>>,
    /// NetEase would not give many songs at once: ask for a page's own only.
    pub few_at_once: bool,
    /// NetEase scrambles the results of the web player's search here: ask the older one.
    pub older_search: bool,
}

impl Default for Store {
    fn default() -> Store {
        Store {
            songs: HashMap::new(),
            playlists: Kept::new(8),
            albums: Kept::new(60),
            artists: Kept::new(8),
            stretches: Kept::new(24),
            lists: Kept::new(8),
            account: None,
            liked: Kept::new(1),
            lyrics: Kept::new(24),
            matches: Kept::new(24),
            few_at_once: false,
            older_search: false,
        }
    }
}

impl Store {
    /// The song `id`, if it is known: `Some(None)` for one NetEase no longer has.
    pub fn song(&self, id: u64, now: u64) -> Option<Option<Rc<KeptSong>>> {
        let (at, song) = self.songs.get(&id)?;
        (now.saturating_sub(*at) < SONG_MS).then(|| song.clone())
    }

    /// The first `most` of these ids whose songs are not known.
    pub fn unknown(&self, ids: &[u64], most: usize, now: u64) -> Vec<u64> {
        ids.iter()
            .copied()
            .filter(|id| self.song(*id, now).is_none())
            .take(most)
            .collect()
    }

    /// Keeps songs. With too many, the ones read longest ago go.
    pub fn keep_songs(&mut self, songs: impl IntoIterator<Item = (u64, Option<Rc<KeptSong>>)>, now: u64) {
        self.songs
            .extend(songs.into_iter().map(|(id, song)| (id, (now, song))));
        if self.songs.len() > MAX_SONGS {
            let mut read: Vec<u64> = self.songs.values().map(|(at, _)| *at).collect();
            let spare = read.len() - MAX_SONGS;
            let old = *read.select_nth_unstable(spare - 1).1;
            self.songs.retain(|_, (at, _)| *at > old);
        }
    }

    /// The stretch of the list at `path` that the entry at `offset` is in, and where it starts.
    pub fn stretch(&self, path: &str, offset: usize, now: u64, age: u64) -> Option<(usize, Rc<KeptStretch>)> {
        let holds = |((p, start), at, found): &&((String, usize), u64, Rc<KeptStretch>)| {
            p == path
                && *start <= offset
                && (offset < start + found.given || offset == *start)
                && now.saturating_sub(*at) < age
        };
        let ((_, start), _, found) = self.stretches.entries.iter().find(holds)?;
        Some((*start, found.clone()))
    }

    pub fn keep_stretch(&mut self, path: &str, offset: usize, found: Rc<KeptStretch>, now: u64) {
        self.stretches.put((path.to_string(), offset), now, found);
    }

    /// The account's playlists, read less than two minutes ago.
    pub fn account(&self, now: u64) -> Option<Rc<Vec<Playlist>>> {
        self.account
            .as_ref()
            .filter(|(at, _)| now.saturating_sub(*at) < ACCOUNT_MS)
            .map(|(_, lists)| lists.clone())
    }

    pub fn keep_account(&mut self, lists: Rc<Vec<Playlist>>, now: u64) {
        self.account = Some((now, lists));
    }

    /// When the songs of the playlist `id` last changed, as the account's playlists say, and when they
    /// said so.
    fn said_changed(&self, id: u64) -> Option<(u64, i64)> {
        let (at, lists) = self.account.as_ref()?;
        let changed = lists.iter().find(|l| l.id == id)?.changed?;
        Some((*at, changed))
    }

    /// The playlist `id`, unless the account's playlists, read since, say that its songs changed.
    /// When they say that they did not, it counts as read then.
    pub fn playlist(&self, id: u64, now: u64) -> Option<Rc<KeptPlaylist>> {
        let (mut at, list) = self.playlists.read(&id)?;
        if let Some((said_at, changed)) = self.said_changed(id).filter(|(said_at, _)| *said_at > at)
            && let Some(known) = list.changed
        {
            if changed > known {
                return None;
            }
            at = said_at;
        }
        (now.saturating_sub(at) < LIST_MS).then_some(list)
    }

    pub fn keep_playlist(&mut self, id: u64, facts: Playlist, ids: Vec<u64>, now: u64) -> Rc<KeptPlaylist> {
        let changed = facts
            .changed
            .max(self.said_changed(id).map(|(_, changed)| changed));
        let list = Rc::new(KeptPlaylist { facts, ids, changed });
        self.playlists.put(id, now, list.clone());
        list
    }
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

/// Reads or changes what is kept.
pub fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    STORE.with(|store| f(&mut store.borrow_mut()))
}

/// Forgets everything: what an account may play is its own.
pub fn forget() {
    with(|store| *store = Store::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: u64 = 60_000;

    fn song(id: u64) -> (u64, Option<Rc<KeptSong>>) {
        let song = KeptSong {
            item: Item::new(ItemKind::Track, format!("ncm:tr:{id}"), "a song"),
            picture: None,
            released: None,
        };
        (id, Some(Rc::new(song)))
    }

    fn playlist(id: u64, changed: Option<i64>) -> Playlist {
        Playlist {
            id,
            changed,
            ..Playlist::default()
        }
    }

    #[test]
    fn values_age_and_the_oldest_goes_first() {
        let mut kept: Kept<u64, &str> = Kept::new(2);
        kept.put(1, 0, "one");
        kept.put(2, 5, "two");
        assert_eq!(kept.get(&1, 9, 10), Some("one"));
        assert_eq!(kept.get(&1, 10, 10), None);
        kept.put(3, 6, "three");
        assert_eq!((kept.get(&1, 6, 10), kept.get(&2, 6, 10)), (None, Some("two")));
        // Written again, a value is the newest.
        kept.put(2, 7, "two again");
        kept.put(4, 8, "four");
        assert_eq!(
            (kept.get(&3, 8, 10), kept.get(&2, 8, 10)),
            (None, Some("two again"))
        );
    }

    #[test]
    fn songs_read_longest_ago_make_room() {
        let mut store = Store::default();
        store.keep_songs((0..4_000).map(song), 1);
        store.keep_songs((4_000..5_000).map(song), 2);
        store.keep_songs((5_000..7_000).map(song), 3);
        assert_eq!(
            store.unknown(&[0, 3_999, 4_000, 6_999], 9, 4),
            [0, 3_999],
            "the oldest went"
        );
        assert_eq!(store.unknown(&[0, 3_999, 4_000, 6_999], 1, 4), [0]);
        assert_eq!(store.unknown(&[4_000], 9, 2 + SONG_MS), [4_000], "an hour later");
        // A song NetEase no longer has is known to be gone.
        store.keep_songs([(9, None)], 5);
        assert!(matches!(store.song(9, 6), Some(None)));
    }

    #[test]
    fn a_stretch_holds_the_pages_inside_it() {
        let stretch = |given: usize, more| {
            Rc::new(KeptStretch {
                items: Vec::new(),
                given,
                more,
                total: None,
            })
        };
        let mut store = Store::default();
        // NetEase may give fewer than asked for.
        store.keep_stretch("/a", 0, stretch(100, true), 0);
        store.keep_stretch("/a", 100, stretch(30, false), 5);
        let start = |path, offset, now| store.stretch(path, offset, now, 10).map(|(start, _)| start);
        assert_eq!(
            (start("/a", 0, 1), start("/a", 99, 1), start("/a", 100, 6)),
            (Some(0), Some(0), Some(100))
        );
        assert_eq!((start("/a", 130, 6), start("/b", 0, 1)), (None, None));
        assert_eq!(
            (start("/a", 0, 10), start("/a", 129, 14)),
            (None, Some(100)),
            "each has its age"
        );
        // A list without entries is known to be empty.
        store.keep_stretch("/none", 0, stretch(0, false), 0);
        assert_eq!(store.stretch("/none", 0, 1, 10).map(|(start, _)| start), Some(0));
    }

    #[test]
    fn a_playlist_stays_until_its_songs_change() {
        let mut store = Store::default();
        store.keep_playlist(1, playlist(1, Some(100)), vec![7, 8], 0);
        assert!(store.playlist(1, LIST_MS - 1).is_some());
        assert!(store.playlist(1, LIST_MS).is_none(), "ten minutes later");
        // The account's playlists say nothing changed: as good as read again.
        store.keep_account(Rc::new(vec![playlist(1, Some(100))]), 9 * MINUTE);
        assert!(store.playlist(1, 18 * MINUTE).is_some());
        assert!(store.playlist(1, 19 * MINUTE).is_none());
        // They say it changed.
        store.keep_account(Rc::new(vec![playlist(1, Some(200))]), 20 * MINUTE);
        assert!(store.playlist(1, 20 * MINUTE).is_none());
        // Read again, it may still give its old time: it is not asked for over and over.
        store.keep_playlist(1, playlist(1, Some(100)), vec![7, 8, 9], 20 * MINUTE + 1);
        store.keep_account(Rc::new(vec![playlist(1, Some(200))]), 21 * MINUTE);
        assert_eq!(store.playlist(1, 21 * MINUTE).unwrap().ids, [7, 8, 9]);
        // Without a time of its own, only its age counts.
        store.keep_playlist(2, playlist(2, None), Vec::new(), 0);
        store.keep_account(Rc::new(vec![playlist(2, None)]), MINUTE);
        assert!(store.playlist(2, 9 * MINUTE).is_some());
        assert!(store.playlist(2, LIST_MS).is_none());
    }
}
