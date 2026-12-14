//! Radio (ADR-0035, ADR-0040) in the page, by the core's rules: `jf_radio`'s
//! station (the same seeds, reach, picks, no-repeat window and resting
//! sources), fed with what the page keeps:
//!
//! * the seeds: the page's favourites (library songs still in the library,
//!   and songs of sources Radio may play), then each such source's liked
//!   songs as the page keeps them ([`SourceLibraries`]);
//! * a library song's similar songs: the library's songs by one of its
//!   artists, and those sharing one of its genres (split as `jf-library`
//!   splits them), as the core's library answers; its artists' other songs:
//!   the first part alone;
//! * a source song's: its plugin's `similar`, or for its artists' other
//!   songs the page of its album (`browse`), which the page asks through its
//!   plugin worker ([`WebRadio::asks`]) and hands back ([`WebRadio::pick`]).
//!
//! The page queues library songs as files (`/library/<key>`), as its session
//! does, and source songs as the core does.

use std::collections::BTreeSet;
use std::path::PathBuf;

use jf_plugin_model::{Capability, ContentPolicy, Item, ItemKind, PlaybackMode};
use jf_radio::{Answer, Context, Failure, Plan, Song, Station, Want};
use jf_session::TrackRef;
use serde::{Deserialize, Serialize};

use crate::collections::{Collections, LIBRARY};
use crate::library::Library;
use crate::session::NewEntry;
use crate::source_library::{Part, SourceLibraries};

/// Songs like a library song the library gives (each part), as the core asks.
pub const LIBRARY_LIKE: usize = 50;

/// What Radio says when it has nothing to start from (the core's words).
pub const NO_SEEDS: &str = "Like a few songs, then start Radio.";
/// What Radio says offline when no liked song plays without the network.
pub const NOTHING_OFFLINE: &str = "You're offline, and none of your liked songs is on this device.";

/// A source as Radio sees it: what its manifest says and whether it is ready.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SourceRules {
    pub plugin: String,
    #[serde(default)]
    pub policy: ContentPolicy,
    pub mode: PlaybackMode,
    pub capabilities: Vec<Capability>,
    /// On, and signed in when it signs in.
    pub ready: bool,
}

impl SourceRules {
    /// Its songs may join Radio (`jf_radio::source_mixes`).
    pub fn mixes(&self) -> bool {
        self.ready && jf_radio::source_mixes(&self.policy, self.mode, &self.capabilities)
    }
}

/// The genres of a genre tag, as `jf-library` splits them: at `;`, `/`,
/// `,`, `|` and NUL, trimmed and lowercased, each once.
pub fn genres(tag: &str) -> Vec<String> {
    let mut genres: Vec<String> = Vec::new();
    for genre in tag.split([';', '/', ',', '|', '\0']) {
        let genre = genre.trim().to_lowercase();
        if !genre.is_empty() && !genres.contains(&genre) {
            genres.push(genre);
        }
    }
    genres
}

/// The page's queue path of a library song.
fn library_path(key: &str) -> PathBuf {
    PathBuf::from(format!("/library/{key}"))
}

/// A library song as one of Radio's songs, while it is in the library.
pub fn library_song(library: &Library, key: &str) -> Option<Song> {
    let track = library.track(key)?;
    Some(Song {
        track: TrackRef::File(library_path(key)),
        title: track.shown_title(),
        artist: track.artist.clone(),
        local: true,
    })
}

/// A source's song as one of Radio's songs (Jellyfesh Web keeps no
/// downloads: it needs the network).
pub fn source_song(plugin: &str, item: &Item) -> Song {
    Song {
        track: TrackRef::Source(crate::session::source_track(plugin, item)),
        title: item.title.clone(),
        artist: item.artist.clone(),
        local: false,
    }
}

/// The station's seeds: the favourites, then each mixing source's liked
/// songs, in `sources`' order (see the module documentation).
pub fn seeds(
    collections: &Collections,
    library: &Library,
    lists: &SourceLibraries,
    sources: &[SourceRules],
) -> Vec<Song> {
    let mixes = |plugin: &str| sources.iter().any(|s| s.plugin == plugin && s.mixes());
    let favourites = collections
        .favorites(0, jf_radio::MAX_SEEDS)
        .into_iter()
        .filter(|f| f.item.kind == ItemKind::Track)
        .filter_map(|f| {
            if f.plugin == LIBRARY {
                library_song(library, &f.item.id)
            } else if mixes(&f.plugin) && f.item.playable {
                Some(source_song(&f.plugin, &f.item))
            } else {
                None
            }
        })
        .collect();
    let liked = sources
        .iter()
        .filter(|s| s.mixes())
        .map(|s| {
            lists
                .sources()
                .iter()
                .find(|l| l.plugin == s.plugin)
                .and_then(|l| l.lists.iter().find(|list| list.part == Part::LikedSongs))
                .map(|list| {
                    list.entries
                        .iter()
                        .filter(|e| e.item.kind == ItemKind::Track && e.item.playable)
                        .map(|e| source_song(&s.plugin, &e.item))
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    jf_radio::seeds(favourites, liked)
}

/// Songs like the library song `key`: the library's songs by one of its
/// artists, then those sharing one of its genres, at most [`LIBRARY_LIKE`]
/// of each, in key order, each once, the song itself left out.
pub fn library_like(library: &Library, key: &str) -> Vec<Song> {
    library_songs(library, key, true)
}

/// The library song `key`'s artists' other songs (ADR-0040): the library's
/// songs by one of its artists, at most [`LIBRARY_LIKE`], in key order, the
/// song itself left out, as the core's `tracks_of_artists` answers.
pub fn library_artists(library: &Library, key: &str) -> Vec<Song> {
    library_songs(library, key, false)
}

/// The library's songs by one of the song `key`'s artists, and with
/// `genres` those sharing one of its genres.
fn library_songs(library: &Library, key: &str, with_genres: bool) -> Vec<Song> {
    let Some(seed) = library.track(key) else {
        return Vec::new();
    };
    let artists: BTreeSet<String> = crate::library::artists_of(&seed.artist_values, &seed.explicit_artists)
        .iter()
        .map(|a| crate::library::normalize(a))
        .filter(|a| !a.is_empty())
        .collect();
    let wanted = seed.genre.as_deref().map(genres).unwrap_or_default();
    let mut by_artist = Vec::new();
    let mut by_genre = Vec::new();
    for track in library.all() {
        if track.key == key {
            continue;
        }
        let shares_artist = crate::library::artists_of(&track.artist_values, &track.explicit_artists)
            .iter()
            .any(|a| artists.contains(&crate::library::normalize(a)));
        if shares_artist && by_artist.len() < LIBRARY_LIKE {
            by_artist.push(track.key.clone());
        }
        let shares_genre = with_genres
            && track
                .genre
                .as_deref()
                .is_some_and(|g| genres(g).iter().any(|g| wanted.contains(g)));
        if shares_genre && by_genre.len() < LIBRARY_LIKE {
            by_genre.push(track.key.clone());
        }
    }
    let mut keys: Vec<String> = by_artist.into_iter().chain(by_genre).collect();
    keys.sort();
    keys.dedup();
    keys.iter().filter_map(|k| library_song(library, k)).collect()
}

/// What the page queues for one of Radio's songs: a library song by its file id (`lib:<key>`), a
/// source's song with the item rebuilt from it; `None` for anything else.
pub fn entry(song: &Song) -> Option<NewEntry> {
    match &song.track {
        TrackRef::File(path) => {
            let key = path.to_str()?.strip_prefix("/library/")?;
            Some(NewEntry::File {
                id: format!("{}{key}", crate::session::LIBRARY_ID),
            })
        }
        TrackRef::Source(track) => Some(NewEntry::Source {
            plugin: track.plugin.clone(),
            item: Box::new(crate::session::item_from(track)),
        }),
        TrackRef::Library(_) => None,
    }
}

/// A source song whose songs the page asks its plugin for: `similar` for
/// songs like it (`want` `like`), the album's page through `browse` for its
/// artists' other songs (`want` `artist`, `item` the album).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ask {
    /// The seed's id, to hand back with the answer.
    pub seed: String,
    pub want: Want,
    pub plugin: String,
    /// The song as its plugin listed it, or its album.
    pub item: Item,
    /// How many songs to ask for.
    pub count: u32,
}

/// How a source's call ended, as the page hands it back (with the ask's
/// `seed` and `want`; `like` when it is missing).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Asked {
    /// The checked songs it answered with (an album's: its playable songs).
    Songs {
        seed: String,
        #[serde(default)]
        want: Want,
        items: Vec<Item>,
    },
    /// It answered `unsupported` (or does not declare the call).
    Unsupported {
        seed: String,
        #[serde(default)]
        want: Want,
    },
    /// Any other failure: an error, a timeout, a broken limit.
    Failed {
        seed: String,
        #[serde(default)]
        want: Want,
        message: String,
    },
}

/// An album of a source, as the page asks its plugin to list it.
fn album_item(track: &jf_session::SourceTrack, album: &str) -> Item {
    Item {
        id: album.to_owned(),
        kind: ItemKind::Album,
        title: track.album.clone().unwrap_or_else(|| album.to_owned()),
        artist: track.artist.clone(),
        album: None,
        album_id: None,
        artist_id: track.artist_id.clone(),
        duration_ms: None,
        track_number: None,
        disc_number: None,
        year: None,
        child_count: None,
        isrc: None,
        artwork: None,
        explicit: false,
        playable: false,
        unplayable: None,
    }
}

/// Radio's station in the page, with the refill on its way.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebRadio {
    station: Station,
    #[serde(skip)]
    pending: Option<Pending>,
}

/// A refill waiting for the sources' answers.
#[derive(Debug, Clone)]
struct Pending {
    plan: Plan,
    seeds: Vec<Song>,
    answers: Vec<Answer>,
}

impl WebRadio {
    pub fn new(seed: u64) -> WebRadio {
        WebRadio {
            station: Station::new(seed),
            pending: None,
        }
    }

    pub fn station(&self) -> &Station {
        &self.station
    }

    /// The first song: a random liked song that may play now.
    pub fn start(&mut self, seeds: &[Song], ctx: &Context) -> Result<Song, &'static str> {
        if seeds.is_empty() {
            return Err(NO_SEEDS);
        }
        self.station.start(seeds, ctx).ok_or(NOTHING_OFFLINE)
    }

    /// Plans a refill of `need` songs: the library's answers at once, and
    /// the source songs whose songs the page asks its plugins for (none:
    /// [`WebRadio::pick`] may be called at once). A refill still waiting is
    /// replaced.
    pub fn asks(&mut self, seeds: Vec<Song>, need: usize, ctx: &Context, library: &Library) -> Vec<Ask> {
        let plan = self.station.plan(&seeds, need, ctx);
        let mut answers = Vec::new();
        let mut asks = Vec::new();
        for ask in &plan.asks {
            let (seed, want) = (ask.seed.id(), ask.want);
            match &ask.seed.track {
                TrackRef::File(path) => {
                    let key = path
                        .to_string_lossy()
                        .strip_prefix("/library/")
                        .map(str::to_owned)
                        .unwrap_or_default();
                    let songs = match want {
                        Want::Like => library_like(library, &key),
                        Want::Artist => library_artists(library, &key),
                    };
                    answers.push(Answer {
                        seed,
                        want,
                        result: Ok(songs),
                    });
                }
                TrackRef::Library(_) => answers.push(Answer {
                    seed,
                    want,
                    result: Ok(Vec::new()),
                }),
                TrackRef::Source(track) => asks.push(Ask {
                    seed,
                    want,
                    plugin: track.plugin.clone(),
                    item: match ask.album() {
                        Some(album) => album_item(track, album),
                        None => crate::session::item_from(track),
                    },
                    count: jf_radio::ASK,
                }),
            }
        }
        self.pending = Some(Pending { plan, seeds, answers });
        asks
    }

    /// The refill's songs, from the sources' answers to [`WebRadio::asks`];
    /// empty when no refill waits.
    pub fn pick(&mut self, asked: Vec<Asked>, ctx: &Context) -> Vec<Song> {
        let Some(mut pending) = self.pending.take() else {
            return Vec::new();
        };
        for answer in asked {
            let (seed, want, result) = match answer {
                Asked::Songs { seed, want, items } => {
                    // The seed's source: a liked song, or a song found (a second hop).
                    let plugin = pending
                        .seeds
                        .iter()
                        .chain(self.station.found())
                        .find(|s| s.id() == seed)
                        .and_then(Song::source)
                        .unwrap_or_default()
                        .to_owned();
                    let songs = items
                        .iter()
                        .filter(|i| i.kind == ItemKind::Track && i.playable)
                        .map(|i| source_song(&plugin, i))
                        .collect();
                    (seed, want, Ok(songs))
                }
                Asked::Unsupported { seed, want } => (seed, want, Err(Failure::Unsupported)),
                Asked::Failed { seed, want, message } => (seed, want, Err(Failure::Failed(message))),
            };
            pending.answers.push(Answer { seed, want, result });
        }
        self.station
            .pick(pending.plan, pending.answers, &pending.seeds, ctx)
            .into_iter()
            .map(|p| p.song)
            .collect()
    }

    /// A song started playing while Radio is on.
    pub fn played(&mut self, song: &Song) {
        self.station.played(song);
        if let Some(source) = song.source() {
            self.station.succeeded(source);
        }
    }

    /// One of Radio's source songs would not start: its source rests.
    pub fn failed(&mut self, source: &str, now_ms: i64) {
        self.station.failed(source, now_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genres_split_as_the_library_splits_them() {
        assert_eq!(
            genres("Dream Pop; Shoegaze / dream pop|Jazz,"),
            ["dream pop", "shoegaze", "jazz"]
        );
        assert!(genres(" ; ").is_empty());
    }

    #[test]
    fn spotify_and_links_only_sources_never_mix() {
        let rules = |policy: ContentPolicy, mode, capabilities: Vec<Capability>, ready| SourceRules {
            plugin: "p".into(),
            policy,
            mode,
            capabilities,
            ready,
        };
        let stream = vec![Capability::ResolveStream, Capability::Library];
        assert!(
            rules(
                ContentPolicy::default(),
                PlaybackMode::Stream,
                stream.clone(),
                true
            )
            .mixes()
        );
        assert!(
            !rules(
                ContentPolicy::default(),
                PlaybackMode::Stream,
                stream.clone(),
                false
            )
            .mixes()
        );
        let spotify = ContentPolicy {
            mixed_queue: false,
            ..ContentPolicy::default()
        };
        assert!(!rules(spotify, PlaybackMode::Remote, vec![Capability::Library], true).mixes());
        assert!(
            !rules(
                ContentPolicy::default(),
                PlaybackMode::Stream,
                vec![Capability::Library],
                true
            )
            .mixes()
        );
    }

    #[test]
    fn radio_songs_queue_and_come_back_as_the_same_songs() {
        let mut session = crate::session::Session::new(7);
        session.add_file(crate::session::FileMeta {
            id: "lib:3/Album/01 Tone.flac".into(),
            name: "01 Tone.flac".into(),
            title: "Tone".into(),
            artist: Some("Lin Yue".into()),
            album: Some("Album".into()),
            duration_ms: Some(1_000),
            replaygain: None,
        });
        let library = Song {
            track: TrackRef::File(library_path("3/Album/01 Tone.flac")),
            title: "Tone".into(),
            artist: Some("Lin Yue".into()),
            local: true,
        };
        let item = Item {
            id: "tr-1".into(),
            kind: ItemKind::Track,
            title: "Night Ferry".into(),
            artist: Some("Tidal Choir".into()),
            album: None,
            album_id: None,
            artist_id: Some("ar-1".into()),
            duration_ms: Some(200_000),
            track_number: None,
            disc_number: None,
            year: None,
            child_count: None,
            isrc: None,
            artwork: None,
            explicit: false,
            playable: true,
            unplayable: None,
        };
        let source = source_song("org.jellyfesh.subsonic", &item);
        let entries: Vec<NewEntry> = [&library, &source].into_iter().filter_map(entry).collect();
        assert_eq!(
            entries[0],
            NewEntry::File {
                id: "lib:3/Album/01 Tone.flac".into()
            }
        );
        assert!(
            matches!(&entries[1], NewEntry::Source { plugin, item } if plugin == "org.jellyfesh.subsonic" && item.id == "tr-1")
        );
        let uids = session.enqueue(entries, false);
        assert_eq!(uids.len(), 2, "both join the queue");
        let back: Vec<Song> = uids.iter().filter_map(|uid| session.radio_song(*uid)).collect();
        assert_eq!(
            back.iter().map(Song::id).collect::<Vec<_>>(),
            [library.id(), source.id()]
        );
        assert_eq!(
            back.iter().map(Song::key).collect::<Vec<_>>(),
            [library.key(), source.key()]
        );
        assert_eq!(back.iter().map(|s| s.local).collect::<Vec<_>>(), [true, false]);
        assert!(
            entry(&Song {
                track: TrackRef::Library(1),
                ..library
            })
            .is_none()
        );
    }
}
