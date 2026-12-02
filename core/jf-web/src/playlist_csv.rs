//! CSV playlists in Jellyfesh Web (ADR-0031 §1), by the core's rules
//! (`jf-core/src/playlist_import.rs`, the reference) where a browser allows
//! them. The rows are `jf_session::playlist_csv`'s, as in the core.
//!
//! * [`import`] reads a file and finds what it can at once: a row by its
//!   link in the source its Source column names, then in every other
//!   source (link templates); then by title and artist in the browser's
//!   library (normalised title and primary artist, lengths within 3 s when
//!   both are known; the same album, then the closest length, then the
//!   first). The browser's library keeps no ISRC, so ISRCs are not
//!   matched here.
//! * It lists the rows left to search ([`SearchRow`], each with its query),
//!   and the sources to ask, in order: ready ones that can search and play
//!   in Jellyfesh (the page leaves remote ones out). The page asks its
//!   plugin workers [`ROWS_AT_ONCE`] rows at a time, songs only, [`RESULTS`]
//!   from each source, [`ROW_MS`] per row and [`SEARCH_MS`] in all, shows
//!   "Finding Songs… {done} of {total}" with Cancel, and takes each row's
//!   song with [`pick`]: the same rule, the source the row names first, then
//!   in order, playable before unplayable.
//! * A row with no artist is found only by its link.
//! * [`export`] writes a playlist's rows (the page fills Source and Link
//!   for a source's songs and leaves them empty for library songs).

use std::collections::HashMap;

use jf_plugin_model::links::Links;
use jf_plugin_model::merge::{SongKey, normalize_title, primary_artist_name};
use jf_plugin_model::{Item, ItemKind};
use jf_session::playlist_csv::{self, CsvSong};
use serde::{Deserialize, Serialize};

use crate::library::Library;

/// Rows searched at the same time (the core's `ROWS_AT_ONCE`).
pub const ROWS_AT_ONCE: usize = 4;
/// How long the sources have for one row, ms.
pub const ROW_MS: u32 = 8_000;
/// How long the search of all the rows may take, ms.
pub const SEARCH_MS: u32 = 180_000;
/// Songs asked of each source for a row.
pub const RESULTS: u32 = 5;

/// A source an import may find songs in: ready and playing in Jellyfesh.
#[derive(Debug, Clone, Deserialize)]
pub struct ImportSource {
    pub plugin: String,
    pub name: String,
    #[serde(default)]
    pub links: Links,
    /// It can be searched.
    #[serde(default)]
    pub searches: bool,
}

/// What a row was found as.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Found {
    /// A library song, by its key.
    Library { key: String },
    /// A source's song.
    Source { plugin: String, item: Box<Item> },
}

/// A row the page searches the sources for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchRow {
    pub row: usize,
    pub query: String,
}

/// What [`import`] found at once, and what is left to search.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Import {
    /// The rows, for the result's list of songs not found.
    pub songs: Vec<CsvSong>,
    /// Each row's song, when found.
    pub found: Vec<Option<Found>>,
    /// The rows to search, in order.
    pub search: Vec<SearchRow>,
    /// The sources to ask for them, in order.
    pub sources: Vec<String>,
}

/// Reads a CSV playlist and finds its rows by link and in the library.
pub fn import(bytes: &[u8], library: &Library, sources: &[ImportSource]) -> Result<Import, String> {
    let songs = playlist_csv::read(bytes).map_err(|e| e.to_string())?;
    if songs.is_empty() {
        return Err("the file lists no songs".to_owned());
    }
    let mut found: Vec<Option<Found>> = songs.iter().map(|song| by_link(song, sources)).collect();
    // The library, by normalised title and primary artist.
    let mut index: HashMap<(String, String), Vec<(SongKey, &crate::library::LibTrack)>> = HashMap::new();
    for track in library.all() {
        if let Some(key) = SongKey::new(&track.shown_title(), track.artist.as_deref(), track.duration_ms) {
            index
                .entry((key.title.clone(), key.artist.clone()))
                .or_default()
                .push((key, track));
        }
    }
    let mut search = Vec::new();
    for (row, song) in songs.iter().enumerate() {
        if found[row].is_some() {
            continue;
        }
        let Some(wanted) = SongKey::new(&song.title, song.artist.as_deref(), song.duration_ms) else {
            continue;
        };
        let album = song.album.as_deref().map(normalize_title);
        let best = index
            .get(&(wanted.title.clone(), wanted.artist.clone()))
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, (key, _))| wanted.matches(key))
            .min_by_key(|(order, (key, track))| {
                let same_album = album.is_some() && track.album.as_deref().map(normalize_title) == album;
                let gap = match (wanted.duration_ms, key.duration_ms) {
                    (Some(a), Some(b)) => a.abs_diff(b),
                    _ => u64::MAX,
                };
                (!same_album, gap, *order)
            });
        match best {
            Some((_, (_, track))) => {
                found[row] = Some(Found::Library {
                    key: track.key.clone(),
                })
            }
            None => {
                let artist = song
                    .artist
                    .as_deref()
                    .map(primary_artist_name)
                    .unwrap_or_default();
                search.push(SearchRow {
                    row,
                    query: format!("{} {artist}", song.title).trim().to_owned(),
                });
            }
        }
    }
    let sources = sources
        .iter()
        .filter(|s| s.searches)
        .map(|s| s.plugin.clone())
        .collect();
    Ok(Import {
        songs,
        found,
        search,
        sources,
    })
}

fn names(source: &ImportSource, named: &str) -> bool {
    !named.is_empty()
        && (source.name.eq_ignore_ascii_case(named) || source.plugin.eq_ignore_ascii_case(named))
}

/// A row's song by its link.
fn by_link(song: &CsvSong, sources: &[ImportSource]) -> Option<Found> {
    let link = song.link.as_deref()?;
    let named = song.source.as_deref().map(str::trim).unwrap_or_default();
    let (first, rest): (Vec<&ImportSource>, Vec<&ImportSource>) =
        sources.iter().partition(|s| names(s, named));
    first.into_iter().chain(rest).find_map(|source| {
        let id = source.links.id_for(ItemKind::Track, link)?;
        let mut item = Item {
            id: id.clone(),
            kind: ItemKind::Track,
            title: if song.title.is_empty() {
                id
            } else {
                song.title.clone()
            },
            artist: song.artist.clone(),
            album: song.album.clone(),
            album_id: None,
            artist_id: None,
            duration_ms: song.duration_ms.and_then(|ms| u32::try_from(ms).ok()),
            track_number: None,
            disc_number: None,
            year: None,
            child_count: None,
            isrc: song.isrc.clone(),
            artwork: None,
            explicit: false,
            playable: true,
            unplayable: None,
        };
        item.title = item.title.trim().to_owned();
        Some(Found::Source {
            plugin: source.plugin.clone(),
            item: Box::new(item),
        })
    })
}

/// The song a searched row takes from the sources' answers (`(plugin,
/// items)` in any order): the same title and primary artist, lengths within
/// 3 s; the source the row names first, then in `sources`' order, playable
/// before unplayable.
pub fn pick(song: &CsvSong, sources: &[ImportSource], answers: &[(String, Vec<Item>)]) -> Option<Found> {
    let key = SongKey::new(&song.title, song.artist.as_deref(), song.duration_ms)?;
    let named = song.source.as_deref().map(str::trim).unwrap_or_default();
    answers
        .iter()
        .filter_map(|(plugin, items)| {
            let order = sources.iter().position(|s| &s.plugin == plugin)?;
            Some((order, &sources[order], items))
        })
        .flat_map(|(order, source, items)| {
            items
                .iter()
                .filter(|item| item.kind == ItemKind::Track)
                .filter(|item| {
                    SongKey::new(
                        &item.title,
                        item.artist.as_deref(),
                        item.duration_ms.map(u64::from),
                    )
                    .is_some_and(|found| key.matches(&found))
                })
                .map(move |item| (order, source, item))
        })
        .min_by_key(|(order, source, item)| (!item.playable, !names(source, named), *order))
        .map(|(_, source, item)| Found::Source {
            plugin: source.plugin.clone(),
            item: Box::new(item.clone()),
        })
}

/// A playlist's CSV file (UTF-8 with a byte-order mark).
pub fn export(songs: &[CsvSong]) -> Vec<u8> {
    playlist_csv::write(songs)
}

/// The file name a playlist named `name` is saved as ("Road Songs.csv").
pub fn file_name(name: &str) -> String {
    jf_plugin_model::filenames::file_name(name, "csv")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LibTrack;

    fn track(key: &str, title: &str, artist: &str, album: Option<&str>, ms: Option<u64>) -> LibTrack {
        serde_json::from_value(serde_json::json!({
            "key": key, "folder": 1, "path": key, "title": title, "artist": artist, "album": album,
            "album_artist": null, "year": null, "track_no": null, "disc_no": null, "duration_ms": ms,
            "replaygain": null, "artwork": null, "lyrics_path": null, "size": 1.0, "modified_ms": 0.0,
            "added_ms": 0.0
        }))
        .unwrap()
    }

    fn sources() -> Vec<ImportSource> {
        vec![
            ImportSource {
                plugin: "org.example.a".into(),
                name: "Alpha".into(),
                links: Links {
                    track: Some("https://music.example.com/song/{id}".into()),
                    ..Links::default()
                },
                searches: true,
            },
            ImportSource {
                plugin: "org.example.b".into(),
                name: "Beta".into(),
                links: Links::default(),
                searches: true,
            },
        ]
    }

    #[test]
    fn links_then_the_library_then_a_search() {
        let mut library = Library::new();
        library.load(vec![
            track("m/a.flac", "Song", "Artist", Some("Live"), Some(300_000)),
            track(
                "m/b.flac",
                "Song (Remastered)",
                "Artist",
                Some("Album"),
                Some(201_000),
            ),
        ]);
        let csv = "Title,Artist,Album,Duration,Source,Link\r\n\
                   Linked,Someone,,,Alpha,https://music.example.com/song/42?si=x\r\n\
                   song,ARTIST,Album,3:20,,\r\n\
                   Elsewhere,Artist feat. Guest,,,,\r\n\
                   No Artist,,,,,\r\n";
        let import = import(csv.as_bytes(), &library, &sources()).unwrap();
        assert!(matches!(&import.found[0], Some(Found::Source { plugin, item })
            if plugin == "org.example.a" && item.id == "42" && item.title == "Linked"));
        assert_eq!(
            import.found[1],
            Some(Found::Library {
                key: "m/b.flac".into()
            })
        );
        assert_eq!(import.found[2], None);
        assert_eq!(import.found[3], None);
        assert_eq!(
            import.search,
            vec![SearchRow {
                row: 2,
                query: "Elsewhere Artist".into()
            }]
        );
        assert_eq!(
            import.sources,
            vec!["org.example.a".to_owned(), "org.example.b".into()]
        );
        assert!(super::import(b"Artist\nA\n", &library, &sources()).is_err());
    }

    #[test]
    fn a_search_answer_by_the_core_rule() {
        let mut found = jf_plugin_model::Item {
            id: "b1".into(),
            kind: ItemKind::Track,
            title: "Elsewhere".into(),
            artist: Some("Artist".into()),
            album: None,
            album_id: None,
            artist_id: None,
            duration_ms: None,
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
        let song = CsvSong {
            title: "Elsewhere".into(),
            artist: Some("Artist".into()),
            source: Some("beta".into()),
            ..CsvSong::default()
        };
        let mut other = found.clone();
        other.id = "a1".into();
        let answers = vec![
            ("org.example.a".to_owned(), vec![other]),
            ("org.example.b".to_owned(), vec![found.clone()]),
        ];
        assert!(
            matches!(pick(&song, &sources(), &answers), Some(Found::Source { plugin, .. }) if plugin == "org.example.b")
        );
        found.title = "Another".into();
        assert_eq!(
            pick(&song, &sources(), &[("org.example.b".to_owned(), vec![found])]),
            None
        );
        assert_eq!(file_name("Road Songs"), "Road Songs.csv");
    }
}
