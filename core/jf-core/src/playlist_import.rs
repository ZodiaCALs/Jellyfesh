//! CSV playlists in the core (ADR-0031 §1). The file's rows come from
//! [`jf_session::playlist_csv`]; this finds each row's song and writes the
//! rows of an export.
//!
//! **Import.** `ImportPlaylist` of a `.csv` file runs on a thread of its own
//! (with its own library connection), so the actor goes on. Each row is
//! looked for in turn, best first:
//! 1. by its link, in the source its Source column names (by name or id,
//!    without regard to case) and then in every other one, through the
//!    plugins' link templates;
//! 2. by its ISRC, in the library;
//! 3. by its title and artist in the library: the same normalised title and
//!    primary artist ([`SongKey`], the rules search merging uses), and lengths
//!    within 3 s when both are known; among several, the one on the same
//!    album, then the closest in length, then the first added;
//! 4. by searching the sources ([`ROWS_AT_ONCE`] rows at a time, songs
//!    only, [`RESULTS`] of them from each source, each row within
//!    [`ROW_WAIT`], all of them within [`SEARCH_BUDGET`]); a result is taken
//!    by the same rule, from the source the row names first, then in the
//!    sources' order, playable before unplayable. Rows not reached in time
//!    are not found.
//!
//! Only sources that are ready (on, allowed and signed in) and play in
//! Jellyfesh are asked: a remote source's songs (Spotify) cannot join a
//! playlist. A row with no artist is found only by its link or ISRC.
//! While the sources are searched, progress goes to the apps; `Cancel`
//! stops the search and keeps what was found. When it is over the actor
//! makes the playlist, named after the file, of the songs found in the
//! file's order (none when nothing was found), and the apps show what was
//! not found.
//!
//! **Export** ([`export_rows`]): every entry, in order. A library song gives
//! its tags; a file outside the library its name; a source's song the data
//! it was listed with, the source's name and its link when the plugin has a
//! link template. Library songs and files leave Source and Link empty.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use jf_library::{Library, PlaylistItem, TrackNames};
use jf_plugin_host::links::Links;
use jf_plugin_host::merge::SongKey;
use jf_plugin_host::{Capability, Item, ItemKind as HostKind, PageRequest, PlaybackMode, SearchFilters};
use jf_session::playlist_csv::{self, CsvSong};
use jf_session::{SourceTrack, TrackRef};

use crate::CoreError;
use crate::sources::Ctx;
use crate::types::{CommandId, MissingSong};

/// Rows searched at the same time.
pub(crate) const ROWS_AT_ONCE: usize = 4;
/// How long the sources have for one row.
pub(crate) const ROW_WAIT: Duration = Duration::from_secs(8);
/// How long the search of all the rows may take.
pub(crate) const SEARCH_BUDGET: Duration = Duration::from_secs(180);
/// Songs asked of each source for a row.
pub(crate) const RESULTS: u32 = 5;
/// Progress goes out at most this often (and at the end).
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

/// Whether `path` names a CSV playlist (by its extension, as the save and
/// open dialogs choose).
pub(crate) fn is_csv(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
}

/// The rows of a CSV playlist file.
pub(crate) fn read_file(path: &Path) -> Result<Vec<CsvSong>, CoreError> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(playlist_csv::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    let songs = playlist_csv::read(&bytes).map_err(|e| CoreError::Other(e.to_string()))?;
    if songs.is_empty() {
        return Err(CoreError::Other("the file lists no songs".into()));
    }
    Ok(songs)
}

/// A source an import may find songs in.
#[derive(Debug, Clone)]
pub(crate) struct ImportSource {
    pub plugin: String,
    pub name: String,
    pub links: Links,
    /// It can be searched.
    pub searches: bool,
}

/// The sources an import asks, in the `Sources` order: ready, and playing
/// in Jellyfesh (not remote).
pub(crate) fn import_sources(ctx: &Ctx) -> Vec<ImportSource> {
    let community = ctx.host.allow_community();
    ctx.host
        .plugins()
        .into_iter()
        .filter(|p| crate::sources::ready(p, community) && p.playback_mode != PlaybackMode::Remote)
        .map(|p| ImportSource {
            searches: p.capabilities.contains(&Capability::Search),
            plugin: p.id,
            name: p.name,
            links: p.links,
        })
        .collect()
}

/// What an import's thread tells the actor.
#[derive(Debug)]
pub(crate) enum ImportMsg {
    Progress {
        request: CommandId,
        done: u32,
        found: u32,
        searching: bool,
    },
    /// Over (or cancelled): the songs found, in the file's order, and the
    /// rows not found.
    Finished {
        request: CommandId,
        found: Vec<TrackRef>,
        missing: Vec<MissingSong>,
    },
}

/// The imports running, by their `ImportPlaylist` command, each with its
/// name, size and cancel flag.
#[derive(Debug, Default)]
pub(crate) struct Imports {
    running: HashMap<CommandId, (String, u32, Arc<AtomicBool>)>,
}

impl Imports {
    pub(crate) fn begin(&mut self, request: CommandId, name: String, total: u32) -> Arc<AtomicBool> {
        let cancel = Arc::new(AtomicBool::new(false));
        self.running.insert(request, (name, total, cancel.clone()));
        cancel
    }

    /// `CancelPlaylistImport`: the search stops and what was found is kept.
    pub(crate) fn cancel(&self, request: CommandId) -> Result<(), CoreError> {
        let (_, _, cancel) = self
            .running
            .get(&request)
            .ok_or_else(|| CoreError::Other("that import is not running".into()))?;
        cancel.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// The name and size of a running import.
    pub(crate) fn get(&self, request: CommandId) -> Option<(String, u32)> {
        self.running
            .get(&request)
            .map(|(name, total, _)| (name.clone(), *total))
    }

    pub(crate) fn end(&mut self, request: CommandId) -> Option<(String, u32)> {
        self.running
            .remove(&request)
            .map(|(name, total, _)| (name, total))
    }
}

/// One import, on its own thread: finds every row's song and sends the
/// progress and the end to `report`.
pub(crate) fn run(
    request: CommandId,
    songs: &[CsvSong],
    library: Option<&Library>,
    sources: &[ImportSource],
    ctx: Option<&Arc<Ctx>>,
    cancel: &AtomicBool,
    report: &dyn Fn(ImportMsg),
) {
    let total = songs.len();
    let mut found: Vec<Option<TrackRef>> = vec![None; total];
    for (row, song) in songs.iter().enumerate() {
        found[row] = by_link(song, sources).map(TrackRef::Source);
    }
    if found.iter().any(Option::is_none)
        && let Some(library) = library
    {
        match library.track_names() {
            Ok(names) => in_library(songs, &names, &mut found),
            Err(e) => tracing::warn!(error = %e, "an import could not read the library"),
        }
    }
    let count =
        |found: &[Option<TrackRef>]| u32::try_from(found.iter().flatten().count()).unwrap_or(u32::MAX);
    // Rows searching may find: those with a title and an artist.
    let wanted: Vec<(usize, SongKey)> = (0..total)
        .filter(|row| found[*row].is_none())
        .filter_map(|row| key(&songs[row]).map(|key| (row, key)))
        .collect();
    let searchable: Vec<&ImportSource> = sources.iter().filter(|s| s.searches).collect();
    let decided = |left: usize| u32::try_from(total - left).unwrap_or(u32::MAX);
    match ctx {
        Some(ctx) if !wanted.is_empty() && !searchable.is_empty() && !cancel.load(Ordering::SeqCst) => {
            report(ImportMsg::Progress {
                request,
                done: decided(wanted.len()),
                found: count(&found),
                searching: true,
            });
            let mut left = wanted.len();
            let mut last = Instant::now();
            search(ctx, songs, &wanted, &searchable, cancel, &mut |row, track| {
                found[row] = track;
                left -= 1;
                if left == 0 || last.elapsed() >= PROGRESS_EVERY {
                    last = Instant::now();
                    report(ImportMsg::Progress {
                        request,
                        done: decided(left),
                        found: count(&found),
                        searching: true,
                    });
                }
            });
        }
        _ => {}
    }
    let missing = songs
        .iter()
        .zip(&found)
        .filter(|(_, track)| track.is_none())
        .map(|(song, _)| MissingSong {
            title: if song.title.is_empty() {
                song.link.clone().unwrap_or_default()
            } else {
                song.title.clone()
            },
            artist: song.artist.clone(),
        })
        .collect();
    report(ImportMsg::Finished {
        request,
        found: found.into_iter().flatten().collect(),
        missing,
    });
}

/// A row's matching key: `None` without a title or an artist.
fn key(song: &CsvSong) -> Option<SongKey> {
    SongKey::new(&song.title, song.artist.as_deref(), song.duration_ms)
}

/// Step 1: the source's song a row's link opens.
fn by_link(song: &CsvSong, sources: &[ImportSource]) -> Option<SourceTrack> {
    let link = song.link.as_deref()?;
    let named = song.source.as_deref().map(str::trim).unwrap_or_default();
    let is_named = |s: &ImportSource| {
        !named.is_empty() && (s.name.eq_ignore_ascii_case(named) || s.plugin.eq_ignore_ascii_case(named))
    };
    let (first, rest): (Vec<&ImportSource>, Vec<&ImportSource>) = sources.iter().partition(|s| is_named(s));
    first.into_iter().chain(rest).find_map(|source| {
        let id = source.links.id_for(HostKind::Track, link)?;
        Some(SourceTrack {
            plugin: source.plugin.clone(),
            title: if song.title.is_empty() {
                id.clone()
            } else {
                song.title.clone()
            },
            id,
            artist: song.artist.clone(),
            album: song.album.clone(),
            duration_ms: song.duration_ms,
            artwork_url: None,
            isrc: song.isrc.clone(),
            artist_id: None,
            album_id: None,
        })
    })
}

/// Library tracks by normalised title and primary artist.
type NameIndex<'a> = HashMap<(String, String), Vec<(SongKey, &'a TrackNames)>>;

/// A row to search: its index, its key, its query and the source it names.
type RowSearch = (usize, SongKey, String, Option<String>);

/// Steps 2 and 3: rows not found yet, by ISRC and then by title and artist
/// in the library.
fn in_library(songs: &[CsvSong], names: &[TrackNames], found: &mut [Option<TrackRef>]) {
    let canonical = jf_plugin_host::sanitize::isrc;
    let mut by_isrc: HashMap<String, i64> = HashMap::new();
    for track in names {
        if let Some(isrc) = track.isrc.as_deref().and_then(canonical) {
            by_isrc.entry(isrc).or_insert(track.id);
        }
    }
    let mut by_name: Option<NameIndex<'_>> = None;
    for (row, song) in songs.iter().enumerate() {
        if found[row].is_some() {
            continue;
        }
        if let Some(id) = song
            .isrc
            .as_deref()
            .and_then(canonical)
            .and_then(|i| by_isrc.get(&i))
        {
            found[row] = Some(TrackRef::Library(*id));
            continue;
        }
        let Some(wanted) = key(song) else {
            continue;
        };
        let index = by_name.get_or_insert_with(|| {
            let mut index: NameIndex<'_> = HashMap::new();
            for track in names {
                if let Some(key) = SongKey::new(&track.title, track.artist.as_deref(), track.duration_ms) {
                    index
                        .entry((key.title.clone(), key.artist.clone()))
                        .or_default()
                        .push((key, track));
                }
            }
            index
        });
        let album = song.album.as_deref().map(jf_plugin_host::merge::normalize_title);
        let best = index
            .get(&(wanted.title.clone(), wanted.artist.clone()))
            .into_iter()
            .flatten()
            .filter(|(key, _)| wanted.matches(key))
            .min_by_key(|(key, track)| {
                let same_album = album.is_some()
                    && track.album.as_deref().map(jf_plugin_host::merge::normalize_title) == album;
                let gap = match (wanted.duration_ms, key.duration_ms) {
                    (Some(a), Some(b)) => a.abs_diff(b),
                    _ => u64::MAX,
                };
                (!same_album, gap, track.id)
            });
        if let Some((_, track)) = best {
            found[row] = Some(TrackRef::Library(track.id));
        }
    }
}

/// Step 4: searches the sources for `wanted` rows; `done` hears of each row
/// once, with its song or `None`, until the search is cancelled or out of
/// time (rows not heard of by then are not found).
fn search(
    ctx: &Arc<Ctx>,
    songs: &[CsvSong],
    wanted: &[(usize, SongKey)],
    sources: &[&ImportSource],
    cancel: &AtomicBool,
    done: &mut dyn FnMut(usize, Option<TrackRef>),
) {
    let deadline = Instant::now() + SEARCH_BUDGET;
    let jobs: Arc<Vec<RowSearch>> = Arc::new(
        wanted
            .iter()
            .map(|(row, key)| {
                let song = &songs[*row];
                let artist = song
                    .artist
                    .as_deref()
                    .map(jf_plugin_host::merge::primary_artist_name)
                    .unwrap_or_default();
                let query = format!("{} {artist}", song.title).trim().to_owned();
                (*row, key.clone(), query, song.source.clone())
            })
            .collect(),
    );
    let sources: Arc<Vec<ImportSource>> = Arc::new(sources.iter().map(|s| (*s).clone()).collect());
    let next = Arc::new(AtomicUsize::new(0));
    // The workers stop on their own once cancelled; this thread stops
    // listening at once.
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = crossbeam_channel::unbounded::<(usize, Option<TrackRef>)>();
    for n in 0..ROWS_AT_ONCE.min(jobs.len()) {
        let (ctx, jobs, sources, next, stop, tx) = (
            ctx.clone(),
            jobs.clone(),
            sources.clone(),
            next.clone(),
            stop.clone(),
            tx.clone(),
        );
        let spawned = std::thread::Builder::new()
            .name(format!("jf-import-{n}"))
            .spawn(move || search_worker(&ctx, &jobs, &sources, &next, &stop, deadline, &tx));
        if let Err(e) = spawned {
            tracing::warn!("could not start an import search: {e}");
        }
    }
    drop(tx);
    let mut heard = 0;
    while heard < jobs.len() {
        if cancel.load(Ordering::SeqCst) {
            break;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        match rx.recv_timeout(left.min(Duration::from_millis(100))) {
            Ok((row, track)) => {
                heard += 1;
                done(row, track);
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }
    }
    stop.store(true, Ordering::SeqCst);
}

/// One searching thread: takes rows until none are left, the search is
/// stopped or time is up.
fn search_worker(
    ctx: &Ctx,
    jobs: &[RowSearch],
    sources: &[ImportSource],
    next: &AtomicUsize,
    stop: &AtomicBool,
    deadline: Instant,
    tx: &Sender<(usize, Option<TrackRef>)>,
) {
    loop {
        if stop.load(Ordering::SeqCst) || Instant::now() >= deadline {
            return;
        }
        let Some((row, key, query, named)) = jobs.get(next.fetch_add(1, Ordering::SeqCst)) else {
            return;
        };
        let until = (Instant::now() + ROW_WAIT).min(deadline);
        let replies: Vec<_> = sources
            .iter()
            .map(|source| {
                ctx.host.search(
                    &source.plugin,
                    query,
                    SearchFilters {
                        kinds: vec![HostKind::Track],
                    },
                    PageRequest {
                        cursor: None,
                        limit: RESULTS,
                    },
                )
            })
            .collect();
        let mut answers: Vec<(usize, Vec<Item>)> = Vec::new();
        for (index, reply) in replies.iter().enumerate() {
            loop {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                match reply.recv_timeout(left.min(Duration::from_millis(100))) {
                    Ok(Ok(page)) => {
                        answers.push((index, page.items));
                        break;
                    }
                    Ok(Err(_)) | Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                }
            }
        }
        let track = pick(key, named.as_deref(), sources, &answers).map(|(source, item)| {
            ctx.remember(&source.plugin, std::slice::from_ref(item));
            TrackRef::Source(crate::sources::source_track(&source.plugin, item))
        });
        if tx.send((*row, track)).is_err() {
            return;
        }
    }
}

/// The song a row takes from the sources' answers: see the module docs.
fn pick<'a>(
    key: &SongKey,
    named: Option<&str>,
    sources: &'a [ImportSource],
    answers: &'a [(usize, Vec<Item>)],
) -> Option<(&'a ImportSource, &'a Item)> {
    let named = named.map(str::trim).unwrap_or_default();
    let candidates = answers.iter().flat_map(|(index, items)| {
        let source = &sources[*index];
        items
            .iter()
            .filter(|item| item.kind == HostKind::Track)
            .filter(|item| {
                SongKey::new(
                    &item.title,
                    item.artist.as_deref(),
                    item.duration_ms.map(u64::from),
                )
                .is_some_and(|found| key.matches(&found))
            })
            .map(move |item| (*index, source, item))
    });
    candidates
        .min_by_key(|(index, source, item)| {
            let is_named = !named.is_empty()
                && (source.name.eq_ignore_ascii_case(named) || source.plugin.eq_ignore_ascii_case(named));
            (!item.playable, !is_named, *index)
        })
        .map(|(_, source, item)| (source, item))
}

/// The rows of a playlist's CSV export: see the module docs. `source`
/// gives a plugin's name and links (`None` once it is uninstalled: its id
/// stands for the name, without a link).
pub(crate) fn export_rows(
    library: &Library,
    id: i64,
    source: &dyn Fn(&str) -> Option<(String, Links)>,
) -> Result<Vec<CsvSong>, CoreError> {
    if library.playlist(id)?.is_none() {
        return Err(CoreError::Other(format!("no playlist {id}")));
    }
    let entries = library.playlist_entries(id, 0, usize::MAX)?;
    Ok(entries
        .iter()
        .map(|entry| match (&entry.item, &entry.track) {
            (PlaylistItem::Source { plugin, id, .. }, _) => {
                let TrackRef::Source(track) = crate::items::track_for(&entry.item, None) else {
                    unreachable!("a source entry is a source track")
                };
                let (name, link) = match source(plugin) {
                    Some((name, links)) => (name, links.url_for(HostKind::Track, id)),
                    None => (plugin.clone(), None),
                };
                CsvSong {
                    title: track.title,
                    artist: track.artist,
                    album: track.album,
                    duration_ms: track.duration_ms,
                    isrc: track.isrc,
                    source: Some(name),
                    link,
                }
            }
            (_, Some(track)) => CsvSong {
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                duration_ms: track.duration_ms,
                isrc: track.isrc.clone(),
                source: None,
                link: None,
            },
            (PlaylistItem::File(path), None) => CsvSong {
                title: crate::items::file_title(path),
                ..CsvSong::default()
            },
            (PlaylistItem::Library(id), None) => CsvSong {
                title: id.to_string(),
                ..CsvSong::default()
            },
        })
        .collect())
}

/// Writes a playlist's CSV export to `path`, replacing the file atomically.
pub(crate) fn export(
    library: &Library,
    id: i64,
    path: &Path,
    source: &dyn Fn(&str) -> Option<(String, Links)>,
) -> Result<(), CoreError> {
    let rows = export_rows(library, id, source)?;
    let bytes = playlist_csv::write(&rows);
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = dir.join(format!(".{name}.part"));
    std::fs::write(&temp, &bytes)?;
    std::fs::rename(&temp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(plugin: &str, name: &str, template: Option<&str>) -> ImportSource {
        ImportSource {
            plugin: plugin.into(),
            name: name.into(),
            links: Links {
                track: template.map(str::to_owned),
                ..Links::default()
            },
            searches: true,
        }
    }

    fn row(title: &str, artist: Option<&str>) -> CsvSong {
        CsvSong {
            title: title.into(),
            artist: artist.map(str::to_owned),
            ..CsvSong::default()
        }
    }

    #[test]
    fn links_find_the_named_source_first() {
        let sources = [
            source(
                "org.example.a",
                "Alpha",
                Some("https://music.example.com/song/{id}"),
            ),
            source(
                "org.example.b",
                "Beta",
                Some("https://music.example.com/song/{id}"),
            ),
            source("org.example.c", "Gamma", None),
        ];
        let mut song = row("Song", Some("Artist"));
        song.link = Some("https://music.example.com/song/42?share=1".into());
        assert_eq!(by_link(&song, &sources).unwrap().plugin, "org.example.a");
        song.source = Some("BETA".into());
        let found = by_link(&song, &sources).unwrap();
        assert_eq!(
            (found.plugin.as_str(), found.id.as_str()),
            ("org.example.b", "42")
        );
        assert_eq!(found.title, "Song");
        song.source = Some("org.example.b".into());
        assert_eq!(by_link(&song, &sources).unwrap().plugin, "org.example.b");
        song.link = Some("https://elsewhere.example/song/42".into());
        assert!(by_link(&song, &sources).is_none());
    }

    fn names(
        id: i64,
        title: &str,
        artist: &str,
        album: Option<&str>,
        ms: Option<u64>,
        isrc: Option<&str>,
    ) -> TrackNames {
        TrackNames {
            id,
            title: title.into(),
            artist: Some(artist.into()),
            album: album.map(str::to_owned),
            duration_ms: ms,
            isrc: isrc.map(str::to_owned),
        }
    }

    #[test]
    fn the_library_by_isrc_then_by_title_and_artist() {
        let library = [
            names(1, "Song", "Artist", Some("Live"), Some(300_000), None),
            names(
                2,
                "Song (Remastered)",
                "Artist feat. Guest",
                Some("Album"),
                Some(200_500),
                None,
            ),
            names(3, "Song", "Artist", Some("Album"), Some(201_000), None),
            names(4, "Other", "Someone", None, None, Some("xx-a01-26-00001")),
        ];
        let mut by_isrc = row("Unrelated title", Some("Nobody"));
        by_isrc.isrc = Some("XXA012600001".into());
        let mut on_album = row("song", Some("ARTIST"));
        on_album.album = Some("Album".into());
        on_album.duration_ms = Some(200_000);
        let mut too_long = row("Song", Some("Artist"));
        too_long.duration_ms = Some(250_000);
        let rows = vec![
            by_isrc,
            on_album,
            too_long,
            row("Song", None),
            row("Missing", Some("Artist")),
        ];
        let mut found = vec![None; rows.len()];
        in_library(&rows, &library, &mut found);
        assert_eq!(
            found,
            vec![
                Some(TrackRef::Library(4)),
                // Same album, then the closest length: 2 (500 ms) over 3 (1 s).
                Some(TrackRef::Library(2)),
                None,
                None,
                None
            ]
        );
    }

    fn item(id: &str, title: &str, artist: &str, playable: bool) -> Item {
        let mut item = crate::sources::bare_item(id, HostKind::Track);
        item.title = title.into();
        item.artist = Some(artist.into());
        item.playable = playable;
        item
    }

    #[test]
    fn search_answers_by_rule_named_source_and_playability() {
        let sources = [
            source("org.example.a", "Alpha", None),
            source("org.example.b", "Beta", None),
        ];
        let key = SongKey::new("Song", Some("Artist"), None).unwrap();
        let answers = vec![
            (
                0,
                vec![
                    item("a1", "Song (Live)", "Artist", true),
                    item("a2", "Song", "Artist", true),
                ],
            ),
            (
                1,
                vec![
                    item("b1", "Song", "Artist", true),
                    item("b2", "Song", "Somebody", true),
                ],
            ),
        ];
        let picked =
            |named| pick(&key, named, &sources, &answers).map(|(s, i)| (s.plugin.clone(), i.id.clone()));
        // "Song (Live)" normalises to "song" too: the first of the first source.
        assert_eq!(picked(None), Some(("org.example.a".into(), "a1".into())));
        assert_eq!(picked(Some("beta")), Some(("org.example.b".into(), "b1".into())));
        let unplayable = vec![
            (0, vec![item("a1", "Song", "Artist", false)]),
            (1, vec![item("b1", "Song", "Artist", true)]),
        ];
        assert_eq!(
            pick(&key, None, &sources, &unplayable).map(|(_, i)| i.id.clone()),
            Some("b1".into())
        );
        let none = vec![(0, vec![item("a1", "Another", "Artist", true)])];
        assert!(pick(&key, None, &sources, &none).is_none());
    }

    #[test]
    fn rows_without_sources_are_found_in_the_library_or_missing() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(&dir.path().join("library.sqlite"), &dir.path().join("cache")).unwrap();
        let songs = vec![row("Nowhere", Some("Nobody")), row("Untitled", None)];
        let reports = std::sync::Mutex::new(Vec::new());
        run(
            CommandId(7),
            &songs,
            Some(&library),
            &[],
            None,
            &AtomicBool::new(false),
            &|msg| reports.lock().unwrap().push(msg),
        );
        let reports = reports.into_inner().unwrap();
        assert_eq!(reports.len(), 1, "no search, no progress: {reports:?}");
        let ImportMsg::Finished {
            request,
            found,
            missing,
        } = &reports[0]
        else {
            panic!("{reports:?}");
        };
        assert_eq!(*request, CommandId(7));
        assert!(found.is_empty());
        assert_eq!(
            missing,
            &vec![
                MissingSong {
                    title: "Nowhere".into(),
                    artist: Some("Nobody".into())
                },
                MissingSong {
                    title: "Untitled".into(),
                    artist: None
                }
            ]
        );
    }
}
