//! Jellyfesh Web's music library: the catalogue of the folders the person added. The page reads
//! the files through the browser and keeps the tracks in IndexedDB; this groups, sorts and
//! searches them by the native library's rules (`jf-library`, which needs SQLite and the file
//! system, so the rules are mirrored here and `tests/mirrors.rs` compares them with the
//! originals):
//!
//! * text is matched after NFKC, lowercasing and removing Latin, Greek and Cyrillic
//!   diacritics, with whitespace collapsed ([`normalize`]);
//! * an album is its title with its album artist, else its first track artist, so "A feat. B"
//!   stays on A's album;
//! * a track's artists are its ARTISTS list, else its several ARTIST values, else its one ARTIST
//!   value split at `;`, ` / ` and featuring markers ([`split_artists`]), duplicates dropped;
//! * the sort orders of `TrackSort` and `AlbumSort`: unknown artists, albums and years last in
//!   both directions;
//! * search in tiers: exact title, title prefix, then every piece found in the title, artist or
//!   album (the native library ranks the last tier with full-text indexes; here a match in the
//!   title ranks above one in the artist, then the album).

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::rules::ReplayGainInfo;

/// Normalises text for matching (`jf_library` `normalize`).
pub fn normalize(text: &str) -> String {
    normalize_plain(text).unwrap_or_else(|| normalize_any(text))
}

/// [`normalize`] for the text most names are made of, which only needs lower
/// case and single spaces: ASCII, kana, Han and Hangul syllables. `None` when
/// there is anything else in it (`jf_library` `normalize_plain`).
fn normalize_plain(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars() {
        if c.is_ascii() {
            if c.is_whitespace() {
                gap = true;
                continue;
            }
        } else if !matches!(c,
            '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FA}' | '\u{30FC}'..='\u{30FE}'
            | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7A3}')
        {
            return None;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push(c.to_ascii_lowercase());
    }
    Some(out)
}

/// [`normalize`] for any text.
fn normalize_any(text: &str) -> String {
    let lower = text.nfkc().collect::<String>().to_lowercase();
    let folded: String = lower
        .nfd()
        .filter(|c| !('\u{0300}'..='\u{036F}').contains(c))
        .nfc()
        .collect();
    let mut out = String::with_capacity(folded.len());
    for word in folded.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Splits an artist tag into artists, conservatively (`jf_library` `split_artists`): at `;`,
/// `；`, ` / ` and featuring markers, never at `&`, `,`, `and`, `x` or `vs.`.
pub fn split_artists(text: &str) -> Vec<String> {
    split_artist_spans(text)
        .into_iter()
        .map(|span| text[span].to_owned())
        .collect()
}

/// [`split_artists`] as byte ranges of `text` (`jf_library` `split_artist_spans`), so the text
/// between the names can be kept as written.
pub fn split_artist_spans(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut spans = Vec::new();
    let (main, featured) = split_featuring(text);
    for piece in [Some(main), featured].into_iter().flatten() {
        for name in piece.split([';', '；']).flat_map(|chunk| chunk.split(" / ")) {
            let name = name.trim();
            if !name.is_empty() {
                // `name` is a slice of `text`.
                let start = (name.as_ptr() as usize) - (text.as_ptr() as usize);
                spans.push(start..start + name.len());
            }
        }
    }
    spans
}

/// A piece of Now Playing's artist line (ADR-0038 §3; `jf_library` `ArtistPiece`): an artist's
/// name with the page it opens, or plain text. For the library `artist` is the artist's id (its
/// normalised name); for a source's song, the source's id of its artist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArtistPiece {
    pub text: String,
    pub artist: Option<String>,
}

/// A track's artist tag in pieces (`jf_library` `artist_pieces`): each name
/// [`split_artist_spans`] finds, with the one of `artists` (id and name, in order) whose name it
/// is as search compares them, and the text between, as written. When no name matches: the whole
/// text for a single artist, else the artists' names joined by ", ".
pub fn artist_pieces(text: Option<&str>, artists: &[(String, String)]) -> Vec<ArtistPiece> {
    fn push(pieces: &mut Vec<ArtistPiece>, text: &str, artist: Option<&str>) {
        if text.is_empty() {
            return;
        }
        match pieces.last_mut() {
            Some(last) if artist.is_none() && last.artist.is_none() => last.text.push_str(text),
            _ => pieces.push(ArtistPiece {
                text: text.to_owned(),
                artist: artist.map(str::to_owned),
            }),
        }
    }
    let mut pieces = Vec::new();
    let text = text.map(str::trim).filter(|t| !t.is_empty());
    let mut linked = 0;
    if let Some(text) = text {
        let mut used = vec![false; artists.len()];
        let mut at = 0;
        for span in split_artist_spans(text) {
            let norm = normalize(&text[span.clone()]);
            let found = artists
                .iter()
                .enumerate()
                .find(|(i, (_, name))| !used[*i] && normalize(name) == norm);
            let Some((index, (id, _))) = found else {
                continue;
            };
            used[index] = true;
            linked += 1;
            push(&mut pieces, &text[at..span.start], None);
            push(&mut pieces, &text[span.clone()], Some(id));
            at = span.end;
        }
        push(&mut pieces, &text[at..], None);
    }
    if linked > 0 {
        return pieces;
    }
    match (text, artists) {
        (_, []) => pieces,
        (Some(text), [(id, _)]) => vec![ArtistPiece {
            text: text.to_owned(),
            artist: Some(id.clone()),
        }],
        (_, artists) => {
            let mut joined = Vec::new();
            for (index, (id, name)) in artists.iter().enumerate() {
                if index > 0 {
                    push(&mut joined, ", ", None);
                }
                push(&mut joined, name, Some(id));
            }
            joined
        }
    }
}

/// A source's song's artist line (ADR-0038 §3; the core's `names::source_artists`): its primary
/// artist (`merge::primary_artist_name`) with `artist_id` when the source gave one, the rest of the
/// text plain. Plugins name only the primary artist.
pub fn source_artist_pieces(artist: Option<&str>, artist_id: Option<&str>) -> Vec<ArtistPiece> {
    let Some(text) = artist.map(str::trim).filter(|t| !t.is_empty()) else {
        return Vec::new();
    };
    let plain = |text: &str| ArtistPiece {
        text: text.to_owned(),
        artist: None,
    };
    let Some(id) = artist_id.filter(|id| !id.trim().is_empty()) else {
        return vec![plain(text)];
    };
    let primary = jf_plugin_model::merge::primary_artist_name(text);
    if primary.is_empty() {
        return vec![ArtistPiece {
            text: text.to_owned(),
            artist: Some(id.to_owned()),
        }];
    }
    // `primary` is a slice of `text`.
    let start = (primary.as_ptr() as usize) - (text.as_ptr() as usize);
    let end = start + primary.len();
    let mut pieces = Vec::new();
    if start > 0 {
        pieces.push(plain(&text[..start]));
    }
    pieces.push(ArtistPiece {
        text: primary.to_owned(),
        artist: Some(id.to_owned()),
    });
    if end < text.len() {
        pieces.push(plain(&text[end..]));
    }
    pieces
}

fn split_featuring(text: &str) -> (&str, Option<&str>) {
    const MARKERS: &[&str] = &["feat.", "feat", "ft.", "featuring"];
    let lower = text.to_ascii_lowercase();
    let mut best: Option<(usize, usize, Option<char>)> = None;
    for marker in MARKERS {
        for (start, _) in lower.match_indices(marker) {
            let end = start + marker.len();
            let before = lower[..start].chars().next_back();
            let after = lower[end..].chars().next();
            let opener = match before {
                Some(c @ ('(' | '[')) => Some(c),
                Some(c) if c.is_whitespace() => None,
                _ => continue,
            };
            if !after.is_some_and(char::is_whitespace) {
                continue;
            }
            if best.is_none_or(|(best_start, ..)| start < best_start) {
                best = Some((start, end, opener));
            }
        }
    }
    let Some((start, end, opener)) = best else {
        return (text, None);
    };
    let main_end = if opener.is_some() { start - 1 } else { start };
    let mut featured = text[end..].trim();
    if let Some(open) = opener {
        let close = if open == '(' { ')' } else { ']' };
        featured = featured.strip_suffix(close).unwrap_or(featured).trim_end();
    }
    let main = text[..main_end].trim_end();
    if main.is_empty() || featured.is_empty() {
        return (text, None);
    }
    (main, Some(featured))
}

/// The artists a track is credited to, as the native scan finds them.
pub fn artists_of(artist_values: &[String], explicit_artists: &[String]) -> Vec<String> {
    credited(artist_values, explicit_artists)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// [`artists_of`], each with the name normalised.
fn credited(artist_values: &[String], explicit_artists: &[String]) -> Vec<(String, String)> {
    let names = if !explicit_artists.is_empty() {
        explicit_artists.to_vec()
    } else if artist_values.len() > 1 {
        artist_values.to_vec()
    } else {
        artist_values
            .first()
            .map(|one| split_artists(one))
            .unwrap_or_default()
    };
    let mut found: Vec<(String, String)> = Vec::with_capacity(names.len());
    for name in names {
        let norm = normalize(&name);
        if !found.iter().any(|(_, known)| *known == norm) {
            found.push((name, norm));
        }
    }
    found
}

/// A track as the page keeps it, after reading the file's tags.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibTrack {
    /// `<folder>/<path>`: unique in the library.
    pub key: String,
    /// The folder's id in the page's store.
    pub folder: u32,
    /// Where the file is inside the folder, `/`-separated.
    pub path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    #[serde(default)]
    pub artist_values: Vec<String>,
    #[serde(default)]
    pub explicit_artists: Vec<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub duration_ms: Option<u64>,
    pub replaygain: Option<ReplayGainInfo>,
    /// The cover's id in the page's artwork store.
    pub artwork: Option<String>,
    /// The lyrics file beside it, by its path in the folder.
    pub lyrics_path: Option<String>,
    /// The file's size and modification time when it was read, to notice changes.
    pub size: f64,
    pub modified_ms: f64,
    /// When it was first added (ms since the epoch).
    pub added_ms: f64,
    /// The GENRE tags, joined as jf-library keeps them (AI Sorting's Style).
    #[serde(default)]
    pub genre: Option<String>,
    /// The LANGUAGE tag as written (AI Sorting's Language).
    #[serde(default)]
    pub language: Option<String>,
}

impl LibTrack {
    /// The title, else the file name without its extension (as lists show it).
    pub fn shown_title(&self) -> String {
        self.display_title()
    }

    /// The title, else the file name without its extension.
    fn display_title(&self) -> String {
        if let Some(title) = self.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            return title.to_owned();
        }
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        match name.rfind('.') {
            Some(dot) if dot > 0 => name[..dot].to_owned(),
            _ => name.to_owned(),
        }
    }
}

/// A track in a list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TrackView {
    pub key: String,
    pub title: String,
    pub artist: Option<String>,
    /// The first artist it is credited to.
    pub artist_id: Option<String>,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub duration_ms: Option<u64>,
    pub artwork: Option<String>,
}

/// An album in a list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AlbumView {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    /// The artist it is grouped under, when that artist has songs of their own in the library.
    pub artist_id: Option<String>,
    /// The earliest year among its tracks.
    pub year: Option<i32>,
    pub track_count: usize,
    pub duration_ms: u64,
    /// The cover of its first track that has one.
    pub artwork: Option<String>,
}

/// An artist in a list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArtistView {
    pub id: String,
    pub name: String,
    pub album_count: usize,
    pub track_count: usize,
    pub artwork: Option<String>,
}

/// The library's size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Stats {
    pub tracks: usize,
    pub albums: usize,
    pub artists: usize,
    pub duration_ms: u64,
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchResults {
    pub tracks: Vec<TrackView>,
    pub albums: Vec<AlbumView>,
    pub artists: Vec<ArtistView>,
}

/// How to sort tracks (`jf_library::TrackSort`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackSort {
    Title,
    Artist,
    Album,
    Year,
    Duration,
    Path,
    Added,
}

/// How to sort albums (`jf_library::AlbumSort`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlbumSort {
    Title,
    Artist,
    Year,
    Added,
}

#[derive(Debug)]
struct Norms {
    title: String,
    artist: String,
    album: String,
}

#[derive(Debug)]
struct Album {
    id: String,
    title: String,
    artist: Option<String>,
    title_norm: String,
    artist_norm: String,
    /// Track indexes, in library order.
    tracks: Vec<usize>,
}

#[derive(Debug)]
struct Artist {
    id: String,
    name: String,
    norm: String,
    tracks: Vec<usize>,
}

/// What the lists need of the tracks, in the order of the tracks: made for the ones there are, and
/// added to as more come after them.
#[derive(Debug, Default)]
struct Index {
    norms: Vec<Norms>,
    albums: Vec<Album>,
    /// By normalised title and artist.
    album_ids: HashMap<(String, String), usize>,
    /// The albums grouped under an artist, by the artist's normalised name.
    albums_by: HashMap<String, Vec<usize>>,
    album_of: Vec<Option<usize>>,
    artists: Vec<Artist>,
    /// Each track's first credited artist.
    artist_of: Vec<Option<usize>>,
    artist_ids: HashMap<String, usize>,
}

/// The catalogue.
#[derive(Debug, Default)]
pub struct Library {
    /// In key order.
    tracks: Vec<LibTrack>,
    /// Of the first tracks, or none after any change but more of them at the end.
    index: Option<Index>,
    /// The last lists asked for, in their order: the next page of one needs no sorting.
    track_order: Option<(TrackSort, bool, Vec<usize>)>,
    album_order: Option<(AlbumSort, bool, Vec<usize>)>,
}

impl Library {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces every track.
    pub fn load(&mut self, mut tracks: Vec<LibTrack>) {
        tracks.sort_by(|a, b| a.key.cmp(&b.key));
        tracks.dedup_by(|a, b| a.key == b.key);
        self.tracks = tracks;
        self.forget();
    }

    /// Adds tracks that come after all the others by key, as the page's store lists them one part
    /// after the other: the index grows with them. Any others go where they belong.
    pub fn append(&mut self, tracks: Vec<LibTrack>) {
        let mut last = self.tracks.last().map(|t| t.key.as_str());
        let after = tracks.iter().all(|t| {
            let before = last.replace(&t.key);
            before.is_none_or(|before| before < t.key.as_str())
        });
        if !after {
            self.upsert(tracks);
            return;
        }
        self.tracks.extend(tracks);
        self.track_order = None;
        self.album_order = None;
        self.index();
    }

    /// Adds tracks, replacing those with the same key.
    pub fn upsert(&mut self, mut tracks: Vec<LibTrack>) {
        tracks.sort_by(|a, b| a.key.cmp(&b.key));
        // The last one of a key counts.
        tracks.dedup_by(|later, kept| {
            let same = later.key == kept.key;
            if same {
                std::mem::swap(later, kept);
            }
            same
        });
        let known = self.tracks.len();
        for track in tracks {
            match self.tracks[..known].binary_search_by(|t| t.key.cmp(&track.key)) {
                Ok(i) => self.tracks[i] = track,
                Err(_) => self.tracks.push(track),
            }
        }
        // Two sorted runs: put together in one pass.
        self.tracks.sort_by(|a, b| a.key.cmp(&b.key));
        self.forget();
    }

    /// Removes the tracks with these keys.
    pub fn remove(&mut self, keys: &[String]) {
        let keys: HashSet<&str> = keys.iter().map(String::as_str).collect();
        self.tracks.retain(|t| !keys.contains(t.key.as_str()));
        self.forget();
    }

    /// Removes every track of a folder.
    pub fn remove_folder(&mut self, folder: u32) {
        self.tracks.retain(|t| t.folder != folder);
        self.forget();
    }

    /// The tracks changed: the index and the orders are made again when they are asked for.
    fn forget(&mut self) {
        self.index = None;
        self.track_order = None;
        self.album_order = None;
    }

    /// Every track, in key order.
    pub fn all(&self) -> &[LibTrack] {
        &self.tracks
    }

    /// The track with this key.
    pub fn track(&self, key: &str) -> Option<&LibTrack> {
        let i = self.tracks.binary_search_by(|t| t.key.as_str().cmp(key)).ok()?;
        self.tracks.get(i)
    }

    /// The track's artist line in pieces, each artist's name with its id (ADR-0038 §3): the
    /// artists it is credited to, matched in its ARTIST text. Empty for an unknown track.
    pub fn artist_pieces(&self, key: &str) -> Vec<ArtistPiece> {
        let Some(track) = self.track(key) else {
            return Vec::new();
        };
        let artists: Vec<(String, String)> = artists_of(&track.artist_values, &track.explicit_artists)
            .into_iter()
            .filter_map(|name| {
                let id = normalize(&name);
                (!id.is_empty()).then_some((id, name))
            })
            .collect();
        artist_pieces(track.artist.as_deref(), &artists)
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    fn index(&mut self) -> &Index {
        let index = self.index.get_or_insert_default();
        index.add(&self.tracks);
        index
    }

    pub fn stats(&mut self) -> Stats {
        let index = self.index();
        let (albums, artists) = (index.albums.len(), index.artists.len());
        Stats {
            tracks: self.tracks.len(),
            albums,
            artists,
            duration_ms: self.tracks.iter().filter_map(|t| t.duration_ms).sum(),
        }
    }

    fn track_view(&self, index: &Index, i: usize) -> TrackView {
        let track = &self.tracks[i];
        TrackView {
            key: track.key.clone(),
            title: track.display_title(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            artist_id: index.artist_of[i].map(|a| index.artists[a].id.clone()),
            album_id: index.album_of[i].map(|a| index.albums[a].id.clone()),
            year: track.year,
            track_no: track.track_no,
            disc_no: track.disc_no,
            duration_ms: track.duration_ms,
            artwork: track.artwork.clone(),
        }
    }

    fn album_view(&self, index: &Index, album: &Album) -> AlbumView {
        let tracks = || album.tracks.iter().map(|&i| &self.tracks[i]);
        let mut by_position: Vec<usize> = album.tracks.clone();
        by_position.sort_by(|&a, &b| album_order(&self.tracks, a, b));
        AlbumView {
            id: album.id.clone(),
            title: album.title.clone(),
            artist: album.artist.clone(),
            artist_id: index
                .artist_ids
                .contains_key(&album.artist_norm)
                .then(|| album.artist_norm.clone()),
            year: tracks().filter_map(|t| t.year).min(),
            track_count: album.tracks.len(),
            duration_ms: tracks().filter_map(|t| t.duration_ms).sum(),
            artwork: by_position.iter().find_map(|&i| self.tracks[i].artwork.clone()),
        }
    }

    fn artist_view(&self, index: &Index, artist: &Artist) -> ArtistView {
        let albums = self.artist_album_indexes(index, artist);
        ArtistView {
            id: artist.id.clone(),
            name: artist.name.clone(),
            album_count: albums.len(),
            track_count: artist.tracks.len(),
            artwork: albums
                .iter()
                .find_map(|&a| self.album_view(index, &index.albums[a]).artwork)
                .or_else(|| artist.tracks.iter().find_map(|&i| self.tracks[i].artwork.clone())),
        }
    }

    /// Albums with a track credited to the artist, or grouped under the artist's name; by year
    /// (unknown last), then title.
    fn artist_album_indexes(&self, index: &Index, artist: &Artist) -> Vec<usize> {
        let mut set: BTreeSet<usize> = artist.tracks.iter().filter_map(|&i| index.album_of[i]).collect();
        set.extend(index.albums_by.get(&artist.norm).into_iter().flatten());
        let years: HashMap<usize, Option<i32>> = set
            .iter()
            .map(|&a| {
                let year = index.albums[a]
                    .tracks
                    .iter()
                    .filter_map(|&i| self.tracks[i].year)
                    .min();
                (a, year)
            })
            .collect();
        let mut list: Vec<usize> = set.into_iter().collect();
        list.sort_by(|&a, &b| {
            nulls_last(years[&a], years[&b], false)
                .then_with(|| index.albums[a].title_norm.cmp(&index.albums[b].title_norm))
                .then(a.cmp(&b))
        });
        list
    }

    /// A page of albums.
    pub fn albums(
        &mut self,
        sort: AlbumSort,
        descending: bool,
        offset: usize,
        limit: usize,
    ) -> Vec<AlbumView> {
        self.sort_albums(sort, descending);
        let index = self.index.as_ref().expect("built to sort");
        let (_, _, order) = self.album_order.as_ref().expect("sorted above");
        order
            .iter()
            .skip(offset)
            .take(limit)
            .map(|&a| self.album_view(index, &index.albums[a]))
            .collect()
    }

    /// Puts the albums into an order, unless they are in it.
    fn sort_albums(&mut self, sort: AlbumSort, descending: bool) {
        if matches!(&self.album_order, Some((s, d, _)) if (*s, *d) == (sort, descending)) {
            return;
        }
        self.index();
        let index = self.index.as_ref().expect("built above");
        let year = |a: usize| {
            index.albums[a]
                .tracks
                .iter()
                .filter_map(|&i| self.tracks[i].year)
                .min()
        };
        let added = |a: usize| {
            index.albums[a]
                .tracks
                .iter()
                .map(|&i| self.tracks[i].added_ms)
                .fold(f64::INFINITY, f64::min)
        };
        let dir = |o: Ordering| if descending { o.reverse() } else { o };
        let mut order: Vec<usize> = (0..index.albums.len()).collect();
        order.sort_by(|&a, &b| {
            let (x, y) = (&index.albums[a], &index.albums[b]);
            match sort {
                AlbumSort::Title => dir(x.title_norm.cmp(&y.title_norm))
                    .then_with(|| dir(x.artist_norm.cmp(&y.artist_norm)))
                    .then_with(|| dir(a.cmp(&b))),
                AlbumSort::Artist => x
                    .artist_norm
                    .is_empty()
                    .cmp(&y.artist_norm.is_empty())
                    .then_with(|| dir(x.artist_norm.cmp(&y.artist_norm)))
                    .then_with(|| nulls_last(year(a), year(b), descending))
                    .then_with(|| dir(x.title_norm.cmp(&y.title_norm)))
                    .then_with(|| dir(a.cmp(&b))),
                AlbumSort::Year => nulls_last(year(a), year(b), descending)
                    .then_with(|| dir(x.title_norm.cmp(&y.title_norm)))
                    .then_with(|| dir(x.artist_norm.cmp(&y.artist_norm)))
                    .then_with(|| dir(a.cmp(&b))),
                AlbumSort::Added => dir(added(a).total_cmp(&added(b))).then_with(|| dir(a.cmp(&b))),
            }
        });
        self.album_order = Some((sort, descending, order));
    }

    /// An album and its tracks in disc and track order.
    pub fn album(&mut self, id: &str) -> Option<(AlbumView, Vec<TrackView>)> {
        self.index();
        let index = self.index.as_ref().expect("built above");
        let album = index.albums.iter().find(|a| a.id == id)?;
        let mut tracks = album.tracks.clone();
        tracks.sort_by(|&a, &b| album_order(&self.tracks, a, b));
        Some((
            self.album_view(index, album),
            tracks.into_iter().map(|i| self.track_view(index, i)).collect(),
        ))
    }

    /// A page of artists, by name.
    pub fn artists(&mut self, offset: usize, limit: usize) -> Vec<ArtistView> {
        self.index();
        let index = self.index.as_ref().expect("built above");
        let mut order: Vec<usize> = (0..index.artists.len()).collect();
        order.sort_by(|&a, &b| index.artists[a].norm.cmp(&index.artists[b].norm).then(a.cmp(&b)));
        order
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|a| self.artist_view(index, &index.artists[a]))
            .collect()
    }

    /// An artist, their albums (by year) and their tracks (by album, disc and track).
    pub fn artist(&mut self, id: &str) -> Option<(ArtistView, Vec<AlbumView>, Vec<TrackView>)> {
        self.index();
        let index = self.index.as_ref().expect("built above");
        let artist = index.artists.iter().find(|a| a.id == id)?;
        let albums = self
            .artist_album_indexes(index, artist)
            .into_iter()
            .map(|a| self.album_view(index, &index.albums[a]))
            .collect();
        let mut tracks = artist.tracks.clone();
        tracks.sort_by(|&a, &b| {
            index.norms[a]
                .album
                .cmp(&index.norms[b].album)
                .then_with(|| album_order(&self.tracks, a, b))
        });
        Some((
            self.artist_view(index, artist),
            albums,
            tracks.into_iter().map(|i| self.track_view(index, i)).collect(),
        ))
    }

    /// A page of tracks.
    pub fn tracks(
        &mut self,
        sort: TrackSort,
        descending: bool,
        offset: usize,
        limit: usize,
    ) -> Vec<TrackView> {
        self.sort_tracks(sort, descending);
        let index = self.index.as_ref().expect("built to sort");
        let (_, _, order) = self.track_order.as_ref().expect("sorted above");
        order
            .iter()
            .skip(offset)
            .take(limit)
            .map(|&i| self.track_view(index, i))
            .collect()
    }

    /// Puts the tracks into an order, unless they are in it.
    fn sort_tracks(&mut self, sort: TrackSort, descending: bool) {
        if matches!(&self.track_order, Some((s, d, _)) if (*s, *d) == (sort, descending)) {
            return;
        }
        self.index();
        let index = self.index.as_ref().expect("built above");
        let t = &self.tracks;
        let n = &index.norms;
        let dir = |o: Ordering| if descending { o.reverse() } else { o };
        let rest = |a: usize, b: usize, from_album: bool| {
            let album = if from_album {
                dir(n[a].album.cmp(&n[b].album))
            } else {
                Ordering::Equal
            };
            album
                .then_with(|| dir(t[a].disc_no.cmp(&t[b].disc_no)))
                .then_with(|| dir(t[a].track_no.cmp(&t[b].track_no)))
                .then_with(|| dir(n[a].title.cmp(&n[b].title)))
                .then_with(|| dir(a.cmp(&b)))
        };
        let mut order: Vec<usize> = (0..t.len()).collect();
        order.sort_by(|&a, &b| match sort {
            TrackSort::Title => dir(n[a].title.cmp(&n[b].title)).then_with(|| dir(a.cmp(&b))),
            TrackSort::Artist => t[a]
                .artist
                .is_none()
                .cmp(&t[b].artist.is_none())
                .then_with(|| dir(n[a].artist.cmp(&n[b].artist)))
                .then_with(|| rest(a, b, true)),
            TrackSort::Album => t[a]
                .album
                .is_none()
                .cmp(&t[b].album.is_none())
                .then_with(|| dir(n[a].album.cmp(&n[b].album)))
                .then_with(|| dir(index.album_of[a].cmp(&index.album_of[b])))
                .then_with(|| rest(a, b, false)),
            TrackSort::Year => t[a]
                .year
                .is_none()
                .cmp(&t[b].year.is_none())
                .then_with(|| dir(t[a].year.cmp(&t[b].year)))
                .then_with(|| rest(a, b, true)),
            TrackSort::Duration => t[a]
                .duration_ms
                .is_none()
                .cmp(&t[b].duration_ms.is_none())
                .then_with(|| dir(t[a].duration_ms.cmp(&t[b].duration_ms)))
                .then_with(|| dir(a.cmp(&b))),
            TrackSort::Path => dir((t[a].folder, &t[a].path).cmp(&(t[b].folder, &t[b].path))),
            TrackSort::Added => dir(t[a].added_ms.total_cmp(&t[b].added_ms)).then_with(|| dir(a.cmp(&b))),
        });
        self.track_order = Some((sort, descending, order));
    }

    /// The keys of every track, in `sort` order (to play the whole list).
    pub fn track_keys(&mut self, sort: TrackSort, descending: bool) -> Vec<String> {
        self.sort_tracks(sort, descending);
        let (_, _, order) = self.track_order.as_ref().expect("sorted above");
        order.iter().map(|&i| self.tracks[i].key.clone()).collect()
    }

    /// The tracks with these keys, in the order asked: `None` for a key the
    /// library no longer has (a song kept in Favourites, a playlist or the
    /// history after its folder went).
    pub fn tracks_by_key(&mut self, keys: &[String]) -> Vec<Option<TrackView>> {
        self.index();
        let index = self.index.as_ref().expect("built above");
        keys.iter()
            .map(|key| {
                let i = self.tracks.binary_search_by(|t| t.key.as_str().cmp(key)).ok()?;
                Some(self.track_view(index, i))
            })
            .collect()
    }

    /// Up to `limit` tracks, albums and artists matching `text`.
    pub fn search(&mut self, text: &str, limit: usize) -> SearchResults {
        let query = normalize(text);
        let empty = SearchResults {
            tracks: Vec::new(),
            albums: Vec::new(),
            artists: Vec::new(),
        };
        if query.is_empty() {
            return empty;
        }
        let pieces: Vec<&str> = query.split(' ').collect();
        self.index();
        let index = self.index.as_ref().expect("built above");
        let tracks = rank(
            (0..self.tracks.len()).map(|i| {
                let n = &index.norms[i];
                (i, [n.title.as_str(), n.artist.as_str(), n.album.as_str()])
            }),
            &query,
            &pieces,
            limit,
        );
        let albums = rank(
            index
                .albums
                .iter()
                .enumerate()
                .map(|(a, album)| (a, [album.title_norm.as_str(), album.artist_norm.as_str(), ""])),
            &query,
            &pieces,
            limit,
        );
        let artists = rank(
            index
                .artists
                .iter()
                .enumerate()
                .map(|(a, artist)| (a, [artist.norm.as_str(), "", ""])),
            &query,
            &pieces,
            limit,
        );
        SearchResults {
            tracks: tracks.into_iter().map(|i| self.track_view(index, i)).collect(),
            albums: albums
                .into_iter()
                .map(|a| self.album_view(index, &index.albums[a]))
                .collect(),
            artists: artists
                .into_iter()
                .map(|a| self.artist_view(index, &index.artists[a]))
                .collect(),
        }
    }
}

/// Disc (unknown as 1), then track number (unknown last), title and library order: the order
/// of an album's tracks.
fn album_order(tracks: &[LibTrack], a: usize, b: usize) -> Ordering {
    let (x, y) = (&tracks[a], &tracks[b]);
    x.disc_no
        .unwrap_or(1)
        .cmp(&y.disc_no.unwrap_or(1))
        .then_with(|| x.track_no.is_none().cmp(&y.track_no.is_none()))
        .then_with(|| x.track_no.cmp(&y.track_no))
        .then_with(|| normalize(&x.display_title()).cmp(&normalize(&y.display_title())))
        .then(a.cmp(&b))
}

/// Unknown values last in both directions; known ones by `descending`.
fn nulls_last(a: Option<i32>, b: Option<i32>, descending: bool) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) if descending => y.cmp(&x),
        (Some(x), Some(y)) => x.cmp(&y),
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
    }
}

/// Search tiers over normalised columns (the first is the name): exact name, name prefix, then
/// every piece in some column, a name match first.
fn rank<'a>(
    rows: impl Iterator<Item = (usize, [&'a str; 3])>,
    query: &str,
    pieces: &[&str],
    limit: usize,
) -> Vec<usize> {
    let mut found: Vec<(u8, usize)> = rows
        .filter_map(|(i, columns)| {
            let [name, second, _] = columns;
            let tier = if name == query {
                0
            } else if name.starts_with(query) {
                1
            } else if !pieces.iter().all(|p| columns.iter().any(|c| c.contains(p))) {
                return None;
            } else if pieces.iter().all(|p| name.contains(p)) {
                2
            } else if pieces.iter().all(|p| name.contains(p) || second.contains(p)) {
                3
            } else {
                4
            };
            Some((tier, i))
        })
        .collect();
    found.sort();
    found.into_iter().take(limit).map(|(_, i)| i).collect()
}

impl Index {
    /// Takes in the tracks after those it has.
    fn add(&mut self, tracks: &[LibTrack]) {
        // The artists of the track before.
        let mut artists: Vec<usize> = Vec::new();
        let mut before: Option<&LibTrack> = None;
        for (i, track) in tracks.iter().enumerate().skip(self.norms.len()) {
            let title = normalize(&track.display_title());
            // The songs of an album follow each other: what they have in common was found already.
            if before.is_none_or(|before| !same_but_title(before, track)) {
                let credited = credited(&track.artist_values, &track.explicit_artists);
                let title_norm = normalize(track.album.as_deref().unwrap_or_default());
                let album = self.album(track, &title_norm, &credited);
                self.album_of.push(album);
                self.norms.push(Norms {
                    title,
                    artist: normalize(track.artist.as_deref().unwrap_or_default()),
                    album: title_norm,
                });
                artists.clear();
                artists.extend(
                    credited
                        .into_iter()
                        .filter(|(_, norm)| !norm.is_empty())
                        .map(|(name, norm)| self.artist(name, norm)),
                );
            } else if let (Some(album), Some(norms)) = (self.album_of.last(), self.norms.last()) {
                self.album_of.push(*album);
                self.norms.push(Norms {
                    title,
                    artist: norms.artist.clone(),
                    album: norms.album.clone(),
                });
            }
            if let Some(Some(album)) = self.album_of.last() {
                self.albums[*album].tracks.push(i);
            }
            for artist in &artists {
                self.artists[*artist].tracks.push(i);
            }
            self.artist_of.push(artists.first().copied());
            before = Some(track);
        }
    }

    /// The album of a track whose album's name is `title_norm`, normalised; made when it is new.
    fn album(&mut self, track: &LibTrack, title_norm: &str, credited: &[(String, String)]) -> Option<usize> {
        let title = track.album.as_ref().filter(|_| !title_norm.is_empty())?;
        // Grouped by album artist, else the primary track artist.
        let artist = track
            .album_artist
            .as_ref()
            .or_else(|| credited.first().map(|(name, _)| name))
            .or(track.artist.as_ref());
        let key = (
            title_norm.to_owned(),
            normalize(artist.map(String::as_str).unwrap_or_default()),
        );
        let known = self
            .album_ids
            .entry(key)
            .or_insert_with_key(|(title_norm, artist_norm)| {
                let next = self.albums.len();
                self.albums_by.entry(artist_norm.clone()).or_default().push(next);
                self.albums.push(Album {
                    id: format!("{title_norm}\u{1f}{artist_norm}"),
                    title: title.clone(),
                    artist: artist.cloned(),
                    title_norm: title_norm.clone(),
                    artist_norm: artist_norm.clone(),
                    tracks: Vec::new(),
                });
                next
            });
        Some(*known)
    }

    /// The artist of a normalised name; made, as `name`, when it is new.
    fn artist(&mut self, name: String, norm: String) -> usize {
        *self.artist_ids.entry(norm).or_insert_with_key(|norm| {
            self.artists.push(Artist {
                id: norm.clone(),
                name,
                norm: norm.clone(),
                tracks: Vec::new(),
            });
            self.artists.len() - 1
        })
    }
}

/// Whether two tracks have the same artists and the same album by their tags.
fn same_but_title(a: &LibTrack, b: &LibTrack) -> bool {
    a.album == b.album
        && a.artist == b.artist
        && a.artist_values == b.artist_values
        && a.album_artist == b.album_artist
        && a.explicit_artists == b.explicit_artists
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(key: &str, title: &str, artist: &str, album: Option<&str>) -> LibTrack {
        LibTrack {
            key: key.into(),
            folder: 1,
            path: key.trim_start_matches("1/").into(),
            title: Some(title.into()),
            artist: Some(artist.into()),
            artist_values: vec![artist.into()],
            explicit_artists: Vec::new(),
            album: album.map(Into::into),
            album_artist: None,
            year: None,
            track_no: None,
            disc_no: None,
            duration_ms: Some(1000),
            replaygain: None,
            artwork: None,
            lyrics_path: None,
            size: 1.0,
            modified_ms: 0.0,
            added_ms: 0.0,
            genre: None,
            language: None,
        }
    }

    #[test]
    fn featured_artists_stay_on_the_main_artists_album() {
        let mut library = Library::new();
        library.load(vec![
            track("1/a.flac", "One", "Aurora", Some("Sky")),
            track("1/b.flac", "Two", "Aurora feat. Bo", Some("Sky")),
            track("1/c.flac", "Three", "Bo", Some("Sky")),
        ]);
        let albums = library.albums(AlbumSort::Title, false, 0, 10);
        assert_eq!(albums.len(), 2, "{albums:?}");
        assert_eq!(albums[0].artist.as_deref(), Some("Aurora"));
        assert_eq!(albums[0].track_count, 2);
        let artists = library.artists(0, 10);
        let names: Vec<&str> = artists.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Aurora", "Bo"]);
        assert_eq!(artists[1].track_count, 2);
        // Bo's albums: the one Bo is featured on and Bo's own.
        assert_eq!(albums[0].artist_id.as_deref(), Some("aurora"));
        let (_, bo_albums, bo_tracks) = library.artist("bo").unwrap();
        let featured = bo_tracks.iter().find(|t| t.title == "Two").unwrap();
        assert_eq!(
            featured.artist_id.as_deref(),
            Some("aurora"),
            "credited to Aurora first"
        );
        assert_eq!(bo_albums.len(), 2);
        assert_eq!(bo_tracks.len(), 2);
        let stats = library.stats();
        assert_eq!(
            (stats.tracks, stats.albums, stats.artists, stats.duration_ms),
            (3, 2, 2, 3000)
        );
    }

    #[test]
    fn unknown_values_sort_last_both_ways() {
        let mut library = Library::new();
        let mut a = track("1/a.flac", "Alpha", "Zed", Some("A"));
        a.year = Some(1999);
        let mut b = track("1/b.flac", "Beta", "Ann", Some("B"));
        b.year = Some(2005);
        let mut c = track("1/c.flac", "Gamma", "Cy", None);
        c.artist = None;
        c.artist_values.clear();
        library.load(vec![a, b, c]);
        let titles = |list: Vec<TrackView>| list.into_iter().map(|t| t.title).collect::<Vec<_>>();
        assert_eq!(
            titles(library.tracks(TrackSort::Artist, false, 0, 10)),
            ["Beta", "Alpha", "Gamma"]
        );
        assert_eq!(
            titles(library.tracks(TrackSort::Artist, true, 0, 10)),
            ["Alpha", "Beta", "Gamma"]
        );
        assert_eq!(
            titles(library.tracks(TrackSort::Year, true, 0, 10)),
            ["Beta", "Alpha", "Gamma"]
        );
        let albums = library.albums(AlbumSort::Year, true, 0, 10);
        assert_eq!(albums[0].title, "B");
        assert_eq!(
            library.track_keys(TrackSort::Title, false),
            ["1/a.flac", "1/b.flac", "1/c.flac"]
        );
    }

    #[test]
    fn albums_play_in_disc_and_track_order() {
        let mut library = Library::new();
        let mut tracks = Vec::new();
        for (key, disc, no) in [
            ("1/d.flac", Some(2), Some(1)),
            ("1/a.flac", None, Some(2)),
            ("1/b.flac", Some(1), Some(1)),
        ] {
            let mut t = track(key, key, "Aurora", Some("Sky"));
            t.disc_no = disc;
            t.track_no = no;
            tracks.push(t);
        }
        library.load(tracks);
        let id = library.albums(AlbumSort::Title, false, 0, 1)[0].id.clone();
        let (_, list) = library.album(&id).unwrap();
        let keys: Vec<&str> = list.iter().map(|t| t.key.as_str()).collect();
        assert_eq!(keys, ["1/b.flac", "1/a.flac", "1/d.flac"]);
    }

    #[test]
    fn search_ranks_exact_then_prefix_then_anywhere() {
        let mut library = Library::new();
        library.load(vec![
            track("1/a.flac", "Moonlight Drive", "Doors", Some("Strange Days")),
            track("1/b.flac", "Moon", "Sigur Rós", Some("Ágætis byrjun")),
            track("1/c.flac", "Blue Moon", "Billie", None),
            track("1/d.flac", "Song", "Moon Band", None),
        ]);
        let found = library.search("MOON", 10);
        let titles: Vec<&str> = found.tracks.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["Moon", "Moonlight Drive", "Blue Moon", "Song"]);
        assert_eq!(library.search("sigur ros", 10).artists[0].name, "Sigur Rós");
        assert_eq!(library.search("ÁGÆTIS", 10).albums.len(), 1);
        assert!(library.search("   ", 10).tracks.is_empty());
    }

    #[test]
    fn upserts_replace_and_removals_forget() {
        let mut library = Library::new();
        library.load(vec![track("1/a.flac", "Old", "A", None)]);
        let mut other = track("2/b.flac", "B", "A", None);
        other.folder = 2;
        library.upsert(vec![track("1/a.flac", "New", "A", None), other]);
        assert_eq!(library.len(), 2);
        assert_eq!(library.tracks(TrackSort::Path, false, 0, 1)[0].title, "New");
        library.remove(&["1/a.flac".into()]);
        assert_eq!(library.len(), 1);
        library.remove_folder(2);
        assert!(library.is_empty());
    }

    /// Songs of a few artists and albums, some with a guest or without an album.
    fn some_tracks() -> Vec<LibTrack> {
        (0..60)
            .map(|n| {
                let artist = ["Aurora", "Bo", "夜曲", "Zoë"][n % 4];
                let by = if n % 7 == 0 {
                    format!("{artist} feat. Bo")
                } else {
                    artist.into()
                };
                let album = ["Sky", "Sea", "Été"][n % 3];
                let key = format!("1/{artist}/{:02}.flac", 59 - n);
                let mut t = track(
                    &key,
                    &format!("Song {}", n % 11),
                    &by,
                    (n % 5 > 0).then_some(album),
                );
                t.year = (n % 4 > 0).then_some(1990 + (n % 6) as i32);
                t.album_artist = (n % 13 == 0).then(|| "Cy".into());
                t.track_no = Some((n % 9) as u32);
                t.added_ms = ((n * 37) % 60) as f64;
                t
            })
            .collect()
    }

    /// Everything the lists say.
    fn lists(library: &mut Library) -> String {
        let artists = library.artists(0, 100);
        format!(
            "{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}",
            library.stats(),
            library.tracks(TrackSort::Artist, false, 0, 100),
            library.tracks(TrackSort::Year, true, 0, 100),
            library.albums(AlbumSort::Added, true, 0, 100),
            artists.iter().map(|a| library.artist(&a.id)).collect::<Vec<_>>(),
            library.search("so", 100),
        )
    }

    #[test]
    fn a_library_loaded_in_parts_is_the_same() {
        let mut whole = Library::new();
        whole.load(some_tracks());
        let mut sorted = some_tracks();
        sorted.sort_by(|a, b| a.key.cmp(&b.key));
        let mut parts = Library::new();
        for part in sorted.chunks(7) {
            parts.append(part.to_vec());
            // A list asked for in between is not the last word.
            parts.tracks(TrackSort::Artist, false, 0, 5);
            parts.albums(AlbumSort::Added, true, 0, 5);
        }
        assert_eq!(lists(&mut parts), lists(&mut whole));
        // Parts in any order, and one song twice: the later one counts.
        let mut any = Library::new();
        let mut old = some_tracks()[20].clone();
        old.title = Some("Before".into());
        any.append(vec![old]);
        for part in some_tracks().chunks(9) {
            any.append(part.to_vec());
        }
        assert_eq!(lists(&mut any), lists(&mut whole));
    }

    #[test]
    fn upserts_leave_the_library_as_a_load_of_all_would() {
        let mut whole = Library::new();
        whole.load(some_tracks());
        let mut library = Library::new();
        let (first, rest) = (some_tracks(), some_tracks());
        library.load(first.into_iter().step_by(3).collect());
        library.tracks(TrackSort::Artist, false, 0, 5);
        for part in rest.chunks(8) {
            let mut stale = part[0].clone();
            stale.title = Some("Before".into());
            library.upsert([vec![stale], part.to_vec()].concat());
        }
        assert_eq!(lists(&mut library), lists(&mut whole));
    }

    #[test]
    fn pages_put_together_are_the_list() {
        let mut library = Library::new();
        library.load(some_tracks());
        for sort in [TrackSort::Title, TrackSort::Artist, TrackSort::Added] {
            for descending in [false, true] {
                let whole = library.tracks(sort, descending, 0, 100);
                let pages: Vec<TrackView> = (0..60)
                    .step_by(13)
                    .flat_map(|at| library.tracks(sort, descending, at, 13))
                    .collect();
                assert_eq!(pages, whole);
                let keys: Vec<&str> = whole.iter().map(|t| t.key.as_str()).collect();
                assert_eq!(library.track_keys(sort, descending), keys);
            }
        }
    }

    #[test]
    fn tracks_are_found_by_key() {
        let mut library = Library::new();
        library.load(vec![
            track("1/b.flac", "B", "Aurora", Some("Sky")),
            track("1/a.flac", "A", "Aurora", Some("Sky")),
        ]);
        let found = library.tracks_by_key(&["1/a.flac".into(), "9/gone.flac".into(), "1/b.flac".into()]);
        let titles: Vec<Option<&str>> = found
            .iter()
            .map(|t| t.as_ref().map(|t| t.title.as_str()))
            .collect();
        assert_eq!(titles, [Some("A"), None, Some("B")]);
        assert!(
            found[0].as_ref().unwrap().album_id.is_some(),
            "with its album, as in the lists"
        );
    }

    #[test]
    fn untitled_tracks_show_their_file_name() {
        let mut t = track("1/x/Some Song.mp3", "", "A", None);
        t.title = None;
        assert_eq!(t.display_title(), "Some Song");
    }

    #[test]
    fn a_sources_primary_artist_is_the_link() {
        let pieces = source_artist_pieces(Some("Main, Guest feat. Other"), Some("a1"));
        assert_eq!(
            pieces,
            [
                ArtistPiece {
                    text: "Main".into(),
                    artist: Some("a1".into()),
                },
                ArtistPiece {
                    text: ", Guest feat. Other".into(),
                    artist: None,
                },
            ]
        );
        assert_eq!(
            source_artist_pieces(Some("Solo"), None),
            [ArtistPiece {
                text: "Solo".into(),
                artist: None,
            }]
        );
        assert!(source_artist_pieces(None, Some("a1")).is_empty());
    }

    #[test]
    fn a_tracks_artists_open_their_pages() {
        let mut library = Library::new();
        library.load(vec![track("1/a.flac", "Two", "Aurora feat. Bo", Some("Lights"))]);
        let pieces = library.artist_pieces("1/a.flac");
        let shown: Vec<(&str, Option<&str>)> = pieces
            .iter()
            .map(|p| (p.text.as_str(), p.artist.as_deref()))
            .collect();
        assert_eq!(
            shown,
            [("Aurora", Some("aurora")), (" feat. ", None), ("Bo", Some("bo"))]
        );
        assert!(library.artist("bo").is_some(), "the id opens the artist's page");
        assert!(library.artist_pieces("1/missing.flac").is_empty());
    }
}
