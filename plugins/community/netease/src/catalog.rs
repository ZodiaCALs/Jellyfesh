//! Search, the library, and the details behind them.
//!
//! * Search: `weapi/cloudsearch/get/web` once per kind (`type` 1 songs, 10
//!   albums, 100 artists, 1000 playlists). Songs come with the account's
//!   privileges. Outside mainland China its results come scrambled; then the
//!   site's older search (`api/search/get`) is asked, whose songs are read
//!   once more (`weapi/v3/song/detail`) for what the account may do with them.
//! * Library: the account's playlists, its own and the ones it saved
//!   (`weapi/user/playlist`); the liked songs, which are the playlist with
//!   `specialType` 5 among them; the saved albums (`weapi/album/sublist`) and
//!   the followed artists (`weapi/artist/sublist`), both paged by the service.
//!   The same lists fill the app's Favourites and Playlists pages (API 1.3
//!   `library`).
//! * A playlist's songs: `weapi/v6/playlist/detail` has the ids of all of
//!   them (`trackIds`) and its first songs with what the account may do with
//!   them (`tracks`, `privileges`: up to a thousand signed in, ten otherwise).
//!   The others are asked for many at a time (`weapi/v3/song/detail`).
//! * An album's songs: `weapi/v1/album/<id>`. An artist's albums:
//!   `weapi/artist/albums/<id>`.
//!
//! What was read is kept for a while ([`crate::kept`]): the next pages of a
//! list, playing it, its details and opening it again ask for nothing.

use std::collections::HashMap;
use std::rc::Rc;

use jf_community_common::matching::{self, Candidate};
use jf_community_common::paging;
use jf_plugin_sdk::prelude::*;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use serde_json::value::RawValue;

use crate::api;
use crate::items::{self, Id};
use crate::kept::{self, KeptAlbum, KeptMatch, KeptPlaylist, KeptSong, KeptStretch};
use crate::model::{self, Album, Artist, Entries, OlderSong, Playlist, Privilege, Song};

/// The search kinds in the order results are listed, with NetEase's `type`.
const KINDS: [(ItemKind, u32); 4] = [
    (ItemKind::Artist, 100),
    (ItemKind::Album, 10),
    (ItemKind::Playlist, 1000),
    (ItemKind::Track, 1),
];
/// The album kind's and the track kind's index in [`KINDS`].
const ALBUMS: usize = 1;
const TRACKS: usize = 3;

/// How many of a playlist's songs its details are asked for, as the web player asks, and the most
/// songs `v3/song/detail` gives at once.
const BATCH: usize = 1000;

/// What NetEase sends outside mainland China instead of search results, from both searches.
const SCRAMBLED_RESULTS: &str = "NetEase Cloud Music scrambles its search results outside mainland China, and this \
     plugin does not read them.";

/// Where a search continues: an offset per kind, or done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SearchCursor {
    offsets: [usize; 4],
    done: [bool; 4],
}

impl SearchCursor {
    /// Reads `"0,10,-,40"` (`-`: no more of that kind).
    pub fn parse(cursor: Option<&str>) -> Result<SearchCursor> {
        let Some(cursor) = cursor.filter(|c| !c.is_empty()) else {
            return Ok(SearchCursor::default());
        };
        let bad = || PluginError::invalid_input(format!("bad cursor {cursor:?}"));
        let parts: Vec<&str> = cursor.split(',').collect();
        if parts.len() != 4 {
            return Err(bad());
        }
        let mut out = SearchCursor::default();
        for (i, part) in parts.iter().enumerate() {
            if *part == "-" {
                out.done[i] = true;
            } else {
                out.offsets[i] = part.parse().map_err(|_| bad())?;
            }
        }
        Ok(out)
    }

    /// Writes the cursor back.
    pub fn encode(&self) -> String {
        (0..4)
            .map(|i| {
                if self.done[i] {
                    "-".to_string()
                } else {
                    self.offsets[i].to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// How many of each kind to ask for: a tenth each for artists, albums and
/// playlists and the rest for songs when songs are wanted, an even share
/// otherwise.
pub fn allocation(wanted: [bool; 4], limit: u32) -> [u32; 4] {
    let count = wanted.iter().filter(|w| **w).count() as u32;
    let mut out = [0u32; 4];
    if count == 0 {
        return out;
    }
    if count == 1 {
        let only = wanted.iter().position(|w| *w).unwrap_or(TRACKS);
        out[only] = limit;
        return out;
    }
    if wanted[TRACKS] {
        let small = limit / 10;
        for i in 0..TRACKS {
            if wanted[i] {
                out[i] = small;
            }
        }
        out[TRACKS] = limit - out.iter().take(TRACKS).sum::<u32>();
        return out;
    }
    let share = limit / count;
    let mut left = limit - share * count;
    for i in 0..4 {
        if wanted[i] {
            out[i] = share + u32::from(left > 0);
            left = left.saturating_sub(1);
        }
    }
    out
}

/// A search answer's `result`: the lists by kind, or a string (the scrambled form).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct SearchAnswer {
    result: Option<Box<RawValue>>,
}

/// What a search found, of the one kind it asked for. `S`: how it writes a song.
#[derive(Debug, Default, Deserialize)]
#[serde(default, bound = "S: DeserializeOwned + Default")]
struct Found<S = Song> {
    artists: Entries<Artist>,
    #[serde(rename = "artistCount", deserialize_with = "model::lenient_opt_i64")]
    artist_count: Option<i64>,
    albums: Entries<Album>,
    #[serde(rename = "albumCount", deserialize_with = "model::lenient_opt_i64")]
    album_count: Option<i64>,
    playlists: Entries<Playlist>,
    #[serde(rename = "playlistCount", deserialize_with = "model::lenient_opt_i64")]
    playlist_count: Option<i64>,
    songs: Entries<S>,
    #[serde(rename = "songCount", deserialize_with = "model::lenient_opt_i64")]
    song_count: Option<i64>,
}

impl SearchAnswer {
    /// The lists found; `None` when they came scrambled.
    fn found<S: DeserializeOwned + Default>(&self) -> Result<Option<Found<S>>> {
        let result = self.result.as_deref().map_or("null", RawValue::get);
        if result.starts_with('"') {
            return Ok(None);
        }
        Ok(Some(
            model::read::<Option<Found<S>>>(result.as_bytes())?.unwrap_or_default(),
        ))
    }
}

/// Searches for one kind.
fn find(query: &str, kind: usize, count: u32, offset: usize, total: bool) -> Result<Found> {
    let kind = KINDS[kind].1;
    if !kept::with(|store| store.older_search) {
        let answer: SearchAnswer = api::call(
            "/cloudsearch/get/web",
            json!({ "s": query, "type": kind, "limit": count, "offset": offset, "total": total }),
        )?;
        if let Some(found) = answer.found()? {
            return Ok(found);
        }
        jf_plugin_sdk::info!("NetEase scrambled its search results; asking its older search from now on");
        kept::with(|store| store.older_search = true);
    }
    find_older(query, kind, count, offset, total)
}

/// Asks the site's older search, which has no scrambled form as far as public reports say. Its songs
/// have the older shape and say nothing of what the account may do with them.
fn find_older(query: &str, kind: u32, count: u32, offset: usize, total: bool) -> Result<Found> {
    let answer: SearchAnswer = api::call_plain(
        "/search/get",
        &[
            ("s", query),
            ("type", &kind.to_string()),
            ("limit", &count.to_string()),
            ("offset", &offset.to_string()),
            ("total", if total { "true" } else { "false" }),
        ],
    )?;
    let Some(found) = answer.found::<OlderSong>()? else {
        return Err(PluginError::service(SCRAMBLED_RESULTS));
    };
    Ok(Found {
        artists: found.artists,
        artist_count: found.artist_count,
        albums: found.albums,
        album_count: found.album_count,
        playlists: found.playlists,
        playlist_count: found.playlist_count,
        songs: Entries {
            given: found.songs.given,
            list: found.songs.list.into_iter().map(Song::from).collect(),
        },
        song_count: found.song_count,
    })
}

/// One kind's search answer: the items, how many entries the answer had,
/// and the total, if said.
fn search_kind(
    query: &str,
    kind: usize,
    count: u32,
    offset: usize,
) -> Result<(Vec<Item>, usize, Option<usize>)> {
    let found = find(query, kind, count, offset, true)?;
    let (items, given, total) = match KINDS[kind].0 {
        ItemKind::Artist => (
            found.artists.list.iter().filter_map(items::artist).collect(),
            found.artists.given,
            found.artist_count,
        ),
        ItemKind::Album => (
            found.albums.list.iter().filter_map(items::album).collect(),
            found.albums.given,
            found.album_count,
        ),
        ItemKind::Playlist => (
            found.playlists.list.iter().filter_map(items::playlist).collect(),
            found.playlists.given,
            found.playlist_count,
        ),
        _ => (tracks(&found.songs.list)?, found.songs.given, found.song_count),
    };
    let mut items: Vec<Item> = items;
    items.truncate(count as usize);
    Ok((
        items,
        given.min(count as usize),
        total.and_then(|t| usize::try_from(t).ok()),
    ))
}

/// `catalog.search`.
pub fn search(query: &str, filters: &SearchFilters, page: &PageRequest) -> Result<ItemPage> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(ItemPage::new(Vec::new()));
    }
    let wants = |kind| filters.kinds.is_empty() || filters.kinds.contains(&kind);
    let wanted = KINDS.map(|(kind, _)| wants(kind));
    let mut cursor = SearchCursor::parse(page.cursor.as_deref())?;
    let left = [0, 1, 2, 3].map(|i| wanted[i] && !cursor.done[i]);
    let counts = allocation(left, paging::limit(page) as u32);
    let mut results = Vec::new();
    for i in 0..4 {
        if !wanted[i] {
            cursor.done[i] = true;
            continue;
        }
        if counts[i] == 0 || cursor.done[i] {
            continue;
        }
        let (found, entries, total) = search_kind(query, i, counts[i], cursor.offsets[i])?;
        cursor.offsets[i] += entries;
        cursor.done[i] = entries < counts[i] as usize || total.is_some_and(|t| cursor.offsets[i] >= t);
        results.extend(found);
    }
    let more = (0..4).any(|i| wanted[i] && !cursor.done[i]);
    Ok(ItemPage {
        items: results,
        next: more.then(|| cursor.encode()),
        total: None,
    })
}

/// The root of the library.
fn root() -> ItemPage {
    ItemPage::new(vec![
        items::folder("liked", "Liked Songs"),
        items::folder("playlists", "My Playlists"),
        items::folder("saved", "Saved Playlists"),
        items::folder("albums", "Saved Albums"),
        items::folder("artists", "Followed Artists"),
    ])
}

/// `catalog.browse`.
pub fn browse(node: Option<&Item>, page: &PageRequest) -> Result<ItemPage> {
    let Some(node) = node else {
        api::require_session()?;
        return Ok(root());
    };
    match Id::parse(&node.id) {
        Some(Id::Folder("liked")) => liked(page),
        Some(Id::Folder(which @ ("playlists" | "saved"))) => {
            let (own, saved) = user_playlists()?;
            paging::slice(if which == "playlists" { own } else { saved }, page)
        }
        Some(Id::Folder("albums")) => saved_albums(page),
        Some(Id::Folder("artists")) => followed_artists(page),
        Some(Id::Folder(name)) => {
            crate::discover::browse_folder(name, page).unwrap_or(Err(PluginError::NotFound))
        }
        Some(Id::Playlist(id)) => page_of_songs(&playlist(id)?.ids, page),
        Some(Id::Album(id)) => paging::slice(album(id)?.songs.clone(), page),
        Some(Id::Artist(id)) => artist_albums(id, page),
        Some(Id::Track(_)) => Err(PluginError::invalid_input("a track has no children")),
        None => Err(PluginError::NotFound),
    }
}

/// The songs of an answer by id, each with whether the answer says what the account may do with it:
/// in the privileges next to the songs, or inside them.
fn by_id<'a>(
    songs: &'a [Song],
    privileges: Entries<Privilege>,
) -> impl Iterator<Item = (u64, bool, Rc<KeptSong>)> + 'a {
    let rights: HashMap<u64, Privilege> = privileges.list.into_iter().map(|p| (p.id, p)).collect();
    songs.iter().filter_map(move |song| {
        let privilege = rights.get(&song.id).or(song.privilege.as_ref());
        let kept = KeptSong {
            item: items::track(song, privilege)?,
            picture: song.al.as_ref().and_then(|a| a.pic_url.clone()),
            released: song.publish_time,
        };
        Some((song.id, privilege.is_some(), Rc::new(kept)))
    })
}

/// The songs of an answer as tracks, in its order. The ones that say what the account may do with
/// them are kept.
pub fn keep_songs(songs: &[Song], privileges: Entries<Privilege>) -> Vec<Item> {
    let now = clock::monotonic_ms();
    let found: Vec<_> = by_id(songs, privileges).collect();
    let items = found.iter().map(|(.., song)| song.item.clone()).collect();
    let sure = found.into_iter().filter(|(_, sure, _)| *sure);
    kept::with(|store| store.keep_songs(sure.map(|(id, _, song)| (id, Some(song))), now));
    items
}

/// The songs of a short list as tracks. The ones that came without their privileges are asked for
/// in one more request, so that nothing that cannot play looks playable.
pub fn tracks(list: &[Song]) -> Result<Vec<Item>> {
    let mut items = keep_songs(list, Entries::default());
    let ids: Vec<u64> = list.iter().map(|s| s.id).filter(|id| *id > 0).collect();
    read_ahead(&ids, ids.len())?;
    let now = clock::monotonic_ms();
    kept::with(|store| {
        for item in &mut items {
            if let Some(Id::Track(id)) = Id::parse(&item.id)
                && let Some(Some(song)) = store.song(id, now)
            {
                *item = song.item.clone();
            }
        }
    });
    Ok(items)
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Details {
    songs: Entries<Song>,
    privileges: Entries<Privilege>,
}

/// Asks for the songs with these ids (at most [`BATCH`]) and keeps them; one that NetEase leaves out
/// is kept as gone.
fn read_songs(ids: &[u64]) -> Result<()> {
    let wanted: Vec<String> = ids.iter().map(|id| format!("{{\"id\":{id}}}")).collect();
    let now = clock::monotonic_ms();
    let found: Details = api::call(
        "/v3/song/detail",
        json!({ "c": format!("[{}]", wanted.join(",")) }),
    )?;
    let mut songs: HashMap<u64, Rc<KeptSong>> = by_id(&found.songs.list, found.privileges)
        .map(|(id, _, song)| (id, song))
        .collect();
    let all: Vec<_> = ids.iter().map(|id| (*id, songs.remove(id))).collect();
    kept::with(|store| store.keep_songs(all, now));
    Ok(())
}

/// Reads songs of the list `ids` that are not known: those among its first `needed`, and as many of
/// the ones after them as NetEase gives at once, which are shown or played next.
fn read_ahead(ids: &[u64], needed: usize) -> Result<()> {
    let now = clock::monotonic_ms();
    let own = kept::with(|store| store.unknown(&ids[..needed], BATCH, now));
    if own.is_empty() {
        return Ok(());
    }
    if !kept::with(|store| store.few_at_once) {
        match read_songs(&kept::with(|store| store.unknown(ids, BATCH, now))) {
            Err(PluginError::Service(error)) if ids.len() > needed => {
                jf_plugin_sdk::info!("NetEase did not give many songs at once ({error}); asking for fewer");
                kept::with(|store| store.few_at_once = true);
            }
            other => return other,
        }
    }
    read_songs(&own)
}

/// The first `count` songs of a list of ids, as tracks, without the ones NetEase no longer has.
pub fn songs(ids: &[u64], count: usize) -> Result<Vec<Item>> {
    read_ahead(ids, count)?;
    let now = clock::monotonic_ms();
    Ok(kept::with(|store| {
        ids[..count]
            .iter()
            .filter_map(|id| store.song(*id, now)?)
            .map(|song| song.item.clone())
            .collect()
    }))
}

/// One page of a list of song ids, as tracks.
fn page_of_songs(ids: &[u64], page: &PageRequest) -> Result<ItemPage> {
    let start = paging::offset(page)?.min(ids.len());
    let end = start.saturating_add(paging::limit(page)).min(ids.len());
    Ok(ItemPage {
        items: songs(&ids[start..], end - start)?,
        next: (end < ids.len()).then(|| end.to_string()),
        total: u32::try_from(ids.len()).ok(),
    })
}

/// One song.
pub fn song(id: u64) -> Result<Rc<KeptSong>> {
    let now = clock::monotonic_ms();
    if kept::with(|store| store.song(id, now)).is_none() {
        read_songs(&[id])?;
    }
    kept::with(|store| store.song(id, now))
        .flatten()
        .ok_or(PluginError::NotFound)
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LikedIds {
    ids: Entries<model::Number>,
}

/// The liked songs, the one liked last first: the account's playlist with `specialType` 5. Without
/// one, the liked ids, which NetEase gives in no order.
fn liked(page: &PageRequest) -> Result<ItemPage> {
    if let Some(list) = account_playlists()?.iter().find(|l| l.special_type == Some(5)) {
        return page_of_songs(&playlist(list.id)?.ids, page);
    }
    let session = api::require_session()?;
    let now = clock::monotonic_ms();
    if let Some(ids) = kept::with(|store| store.liked.get(&session.user_id, now, kept::ACCOUNT_MS)) {
        return page_of_songs(&ids, page);
    }
    let found: LikedIds = api::call("/song/like/get", json!({ "uid": session.user_id }))?;
    let ids: Rc<Vec<u64>> = Rc::new(found.ids.list.iter().map(|n| n.0).filter(|id| *id > 0).collect());
    kept::with(|store| store.liked.put(session.user_id, now, ids.clone()));
    page_of_songs(&ids, page)
}

/// `library.likes`: the liked songs, the saved albums and the followed artists.
pub fn library_likes(kind: ItemKind, page: &PageRequest) -> Result<ItemPage> {
    match kind {
        ItemKind::Track => liked(page),
        ItemKind::Album => saved_albums(page),
        ItemKind::Artist => followed_artists(page),
        _ => Err(PluginError::Unsupported),
    }
}

/// One page of a list NetEase pages itself. It is asked for as many entries at once as a page may
/// have, which are kept for `age`: smaller pages and other readings of the list are cut from them.
fn paged<T: DeserializeOwned>(
    path: &str,
    page: &PageRequest,
    age: u64,
    stretch: impl FnOnce(T) -> KeptStretch,
) -> Result<ItemPage> {
    let offset = paging::offset(page)?;
    let now = clock::monotonic_ms();
    let known = kept::with(|store| store.stretch(path, offset, now, age));
    let (start, found) = match known {
        Some(known) => known,
        None => {
            let answer = api::call(
                path,
                json!({ "limit": paging::MAX_PAGE, "offset": offset, "total": true }),
            )?;
            let found = Rc::new(stretch(answer));
            kept::with(|store| store.keep_stretch(path, offset, found.clone(), now));
            (offset, found)
        }
    };
    let from = offset - start;
    let to = from.saturating_add(paging::limit(page)).min(found.items.len());
    let next = if to < found.items.len() {
        Some(start + to)
    } else {
        (found.more && found.given > 0).then_some(start + found.given)
    };
    Ok(ItemPage {
        items: found.items.get(from..to).unwrap_or_default().to_vec(),
        next: next.map(|n| n.to_string()),
        total: found.total.and_then(|t| u32::try_from(t).ok()),
    })
}

/// A page of what the account saved or follows.
#[derive(Debug, Default, Deserialize)]
#[serde(default, bound = "T: DeserializeOwned + Default")]
struct Saved<T> {
    data: Entries<T>,
    #[serde(deserialize_with = "model::lenient_opt_i64")]
    count: Option<i64>,
    #[serde(rename = "hasMore", deserialize_with = "model::lenient_bool")]
    more: bool,
}

/// The account's saved albums, newest first.
fn saved_albums(page: &PageRequest) -> Result<ItemPage> {
    api::require_session()?;
    paged("/album/sublist", page, kept::ACCOUNT_MS, |found: Saved<Album>| {
        KeptStretch::new(&found.data, items::album, found.more, found.count)
    })
}

/// The artists the account follows.
fn followed_artists(page: &PageRequest) -> Result<ItemPage> {
    api::require_session()?;
    paged(
        "/artist/sublist",
        page,
        kept::ACCOUNT_MS,
        |found: Saved<Artist>| KeptStretch::new(&found.data, items::artist, found.more, found.count),
    )
}

/// `library.playlists`: the account's own playlists, then the ones it saved
/// (followed), in pages.
pub fn library_playlists(page: &PageRequest) -> Result<PlaylistPage> {
    let (own, saved) = user_playlists()?;
    let entries: Vec<PlaylistEntry> = own
        .into_iter()
        .map(PlaylistEntry::owned)
        .chain(saved.into_iter().map(PlaylistEntry::followed))
        .collect();
    let start = paging::offset(page)?;
    let total = entries.len();
    let end = start.saturating_add(paging::limit(page)).min(total);
    Ok(PlaylistPage {
        entries: entries
            .into_iter()
            .skip(start)
            .take(end.saturating_sub(start))
            .collect(),
        next: (end < total).then(|| end.to_string()),
        total: u32::try_from(total).ok(),
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct AccountPlaylists {
    playlist: Entries<Playlist>,
}

/// The account's playlists: its own, the liked songs' among them, and the ones it saved.
fn account_playlists() -> Result<Rc<Vec<Playlist>>> {
    let session = api::require_session()?;
    let now = clock::monotonic_ms();
    if let Some(lists) = kept::with(|store| store.account(now)) {
        return Ok(lists);
    }
    let found: AccountPlaylists = api::call(
        "/user/playlist",
        json!({ "uid": session.user_id, "limit": 1000, "offset": 0, "includeVideo": true }),
    )?;
    let lists = Rc::new(found.playlist.list);
    kept::with(|store| store.keep_account(lists.clone(), now));
    Ok(lists)
}

/// The account's own playlists (without the liked songs, which have their
/// own section) and the playlists it saved.
fn user_playlists() -> Result<(Vec<Item>, Vec<Item>)> {
    let session = api::require_session()?;
    let mut own = Vec::new();
    let mut saved = Vec::new();
    for list in account_playlists()?.iter() {
        let creator = list.creator.as_ref().map(|c| c.user_id).unwrap_or(list.user_id);
        let mine = creator == session.user_id && list.subscribed != Some(true);
        if mine && list.special_type == Some(5) {
            continue;
        }
        if let Some(item) = items::playlist(list) {
            if mine {
                own.push(item);
            } else {
                saved.push(item);
            }
        }
    }
    Ok((own, saved))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct PlaylistAnswer {
    playlist: Option<Playlist>,
    privileges: Entries<Privilege>,
}

/// A playlist and the ids of all its songs. The songs NetEase sends with it are kept.
pub fn playlist(id: u64) -> Result<Rc<KeptPlaylist>> {
    let now = clock::monotonic_ms();
    if let Some(list) = kept::with(|store| store.playlist(id, now)) {
        return Ok(list);
    }
    let answer: PlaylistAnswer = api::call("/v6/playlist/detail", json!({ "id": id, "n": BATCH, "s": 8 }))?;
    let mut facts = answer
        .playlist
        .filter(|p| p.id != 0)
        .ok_or(PluginError::NotFound)?;
    let songs = std::mem::take(&mut facts.tracks).list;
    let named = std::mem::take(&mut facts.track_ids).list;
    let ids: Vec<u64> = match named.is_empty() {
        true => songs.iter().map(|s| s.id).collect(),
        false => named.iter().map(|t| t.id).collect(),
    };
    keep_songs(&songs, answer.privileges);
    let ids = ids.into_iter().filter(|id| *id > 0).collect();
    Ok(kept::with(|store| store.keep_playlist(id, facts, ids, now)))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct AlbumAnswer {
    album: Option<Album>,
    songs: Entries<Song>,
}

/// An album and its songs.
pub fn album(id: u64) -> Result<Rc<KeptAlbum>> {
    let now = clock::monotonic_ms();
    if let Some(album) = kept::with(|store| store.albums.get(&id, now, kept::LIST_MS)) {
        return Ok(album);
    }
    let answer: AlbumAnswer = api::call(&format!("/v1/album/{id}"), json!({}))?;
    let album = Rc::new(KeptAlbum {
        facts: answer.album.filter(|a| a.id != 0).ok_or(PluginError::NotFound)?,
        songs: tracks(&answer.songs.list)?,
    });
    kept::with(|store| store.albums.put(id, now, album.clone()));
    Ok(album)
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ArtistAlbums {
    #[serde(rename = "hotAlbums")]
    albums: Entries<Album>,
    #[serde(deserialize_with = "model::lenient_bool")]
    more: bool,
}

fn artist_albums(id: u64, page: &PageRequest) -> Result<ItemPage> {
    let path = format!("/artist/albums/{id}");
    paged(&path, page, kept::LIST_MS, |found: ArtistAlbums| {
        KeptStretch::new(&found.albums, items::album, found.more, None)
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ArtistAnswer {
    artist: Option<Artist>,
}

/// An artist's details.
pub fn artist(id: u64) -> Result<Rc<Artist>> {
    let now = clock::monotonic_ms();
    if let Some(artist) = kept::with(|store| store.artists.get(&id, now, kept::LIST_MS)) {
        return Ok(artist);
    }
    let answer: ArtistAnswer = api::call(&format!("/v1/artist/{id}"), json!({}))?;
    let artist = Rc::new(answer.artist.filter(|a| a.id != 0).ok_or(PluginError::NotFound)?);
    kept::with(|store| store.artists.put(id, now, artist.clone()));
    Ok(artist)
}

/// Asks for the ten best results of one kind; none when NetEase scrambles them.
fn matches(query: &str, kind: usize) -> Result<Found> {
    match find(query, kind, 10, 0, false) {
        Err(PluginError::Service(message)) if message == SCRAMBLED_RESULTS => Ok(Found::default()),
        found => found,
    }
}

/// The names of `artists`, as Jellyfesh joins them.
fn names<'a>(artists: impl IntoIterator<Item = &'a Artist>) -> Option<String> {
    jf_community_common::join_artists(artists.into_iter().filter_map(|a| a.name.as_deref()))
}

/// Finds NetEase's own song for an item from another source (see
/// `jf_community_common::matching`). The answer is kept: the song's lyrics and
/// its cover are asked for one after the other.
pub fn find_song(item: &Item) -> Result<Option<Rc<KeptMatch>>> {
    let title = item.title.trim();
    if title.is_empty() {
        return Ok(None);
    }
    let query = match item.artist.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
        Some(artist) => format!("{title} {}", matching::primary_artist(artist)),
        None => title.to_string(),
    };
    let now = clock::monotonic_ms();
    let key = (query.clone(), item.album.clone(), item.duration_ms);
    if let Some(found) = kept::with(|store| store.matches.get(&key, now, kept::SONG_MS)) {
        return Ok(found);
    }
    let found = matches(&query, TRACKS)?.songs.list;
    let artists: Vec<Option<String>> = found.iter().map(|s| names(&s.ar)).collect();
    let paired: Vec<(&Song, Option<&str>)> = found.iter().zip(artists.iter().map(|a| a.as_deref())).collect();
    let best = matching::best(item, &paired, |(song, artist)| Candidate {
        title: song.name.as_deref().unwrap_or_default(),
        artist: *artist,
        album: song.al.as_ref().and_then(|a| a.name.as_deref()),
        duration_ms: song.dt.and_then(|d| u32::try_from(d).ok()),
    })
    .map(|(song, _)| {
        // The older search names no pictures; the song's own details do.
        let picture = song.al.as_ref().and_then(|a| a.pic_url.clone());
        Rc::new(KeptMatch {
            id: song.id,
            picture: picture.or_else(|| self::song(song.id).ok()?.picture.clone()),
        })
    });
    kept::with(|store| store.matches.put(key, now, best.clone()));
    Ok(best)
}

/// Finds NetEase's own album for an album item from another source.
pub fn find_album(item: &Item) -> Result<Option<Album>> {
    let title = item.title.trim();
    if title.is_empty() {
        return Ok(None);
    }
    let found = matches(title, ALBUMS)?.albums.list;
    let artists: Vec<Option<String>> = found
        .iter()
        .map(|a| match a.artists.is_empty() {
            true => names(&a.artist),
            false => names(&a.artists),
        })
        .collect();
    let paired: Vec<(&Album, Option<&str>)> =
        found.iter().zip(artists.iter().map(|a| a.as_deref())).collect();
    let mut wanted = item.clone();
    wanted.duration_ms = None;
    Ok(matching::best(&wanted, &paired, |(album, artist)| Candidate {
        title: album.name.as_deref().unwrap_or_default(),
        artist: *artist,
        album: None,
        duration_ms: None,
    })
    .map(|(album, _)| (*album).clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_cursors_round_trip() {
        let cursor = SearchCursor::parse(Some("4,-,0,20")).unwrap();
        assert_eq!(cursor.offsets, [4, 0, 0, 20]);
        assert_eq!(cursor.done, [false, true, false, false]);
        assert_eq!(cursor.encode(), "4,-,0,20");
        assert_eq!(SearchCursor::parse(None).unwrap(), SearchCursor::default());
        assert!(SearchCursor::parse(Some("1,2,3")).is_err());
        assert!(SearchCursor::parse(Some("a,b,c,d")).is_err());
    }

    #[test]
    fn shares_a_page_between_kinds() {
        assert_eq!(allocation([true; 4], 50), [5, 5, 5, 35]);
        assert_eq!(allocation([false, false, false, true], 50), [0, 0, 0, 50]);
        assert_eq!(allocation([true, false, false, false], 7), [7, 0, 0, 0]);
        assert_eq!(allocation([true, true, false, false], 7), [4, 3, 0, 0]);
        assert_eq!(allocation([true, true, true, false], 10), [4, 3, 3, 0]);
        assert_eq!(allocation([true; 4], 5), [0, 0, 0, 5]);
        assert_eq!(allocation([false; 4], 9), [0; 4]);
    }
}
