//! Library view decisions (design-controls.md, "Library"): the sort menus'
//! choices, the album page's facts, the footer under an album's or a
//! playlist's songs, and the level glyph on the playing row. Nothing here
//! sorts or filters library data: the menus name one of the core's orders
//! (`AlbumSort`, `TrackSort` with `descending`), and the rest only shows
//! what the core returned.

use std::f64::consts::TAU;

use jf_core::{AlbumSort, TrackSort};

use crate::logic::format;

/// The Albums sort menu, in its order (docs/ui.md, "Albums"), by menu key.
pub const ALBUM_SORTS: [(&str, AlbumSort); 4] = [
    ("title", AlbumSort::Title),
    ("artist", AlbumSort::Artist),
    ("year", AlbumSort::Year),
    ("added", AlbumSort::Added),
];

/// The Songs sort menu, in its order (docs/ui.md, "Songs"), by menu key.
pub const SONG_SORTS: [(&str, TrackSort); 5] = [
    ("title", TrackSort::Title),
    ("artist", TrackSort::Artist),
    ("album", TrackSort::Album),
    ("year", TrackSort::Year),
    ("added", TrackSort::Added),
];

/// The order Albums starts in, as in every app.
pub const ALBUMS_START: &str = "title";

/// The order Songs starts in: by artist, as in every app (docs/parity.md,
/// V6).
pub const SONGS_START: &str = "artist";

/// The core's album order for a menu key (Title for an unknown one).
pub fn album_sort(key: &str) -> AlbumSort {
    ALBUM_SORTS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(AlbumSort::Title, |(_, s)| *s)
}

/// The core's song order for a menu key (Title for an unknown one).
pub fn song_sort(key: &str) -> TrackSort {
    SONG_SORTS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(TrackSort::Title, |(_, s)| *s)
}

/// Whether choosing a sort turns Descending on: years and Recently Added
/// show the newest first; names read from A. The person can then flip it.
pub fn starts_descending(key: &str) -> bool {
    matches!(key, "year" | "added")
}

/// What the footer under a list of songs says, as the web's `summary`:
/// "12 songs, 48 minutes", "14 songs, 1 hour 5 minutes", or "3 songs"
/// alone when none of their lengths is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub songs: u64,
    /// The songs' lengths added up; `None` when that is nothing.
    pub length: Option<format::Length>,
}

/// The [`Totals`] of a list of songs from their lengths (`None`: not
/// known, which adds nothing).
pub fn totals(durations: impl IntoIterator<Item = Option<u64>>) -> Totals {
    let (mut songs, mut total_ms) = (0u64, 0u64);
    for d in durations {
        songs += 1;
        total_ms = total_ms.saturating_add(d.unwrap_or(0));
    }
    Totals {
        songs,
        length: format::length(total_ms),
    }
}

/// [`totals`] for a playlist from the core's summary: its number of
/// entries and their lengths added up (the ones the core knows).
pub fn playlist_totals(entries: u32, duration_ms: u64) -> Totals {
    Totals {
        songs: u64::from(entries),
        length: format::length(duration_ms),
    }
}

/// The genre an album page names: the one most of its songs have (the
/// first of equals, in track order), if any song has one.
pub fn main_genre<'a>(genres: impl IntoIterator<Item = Option<&'a str>>) -> Option<String> {
    let mut seen: Vec<(&str, usize)> = Vec::new();
    for g in genres
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|g| !g.is_empty())
    {
        match seen.iter_mut().find(|(name, _)| *name == g) {
            Some((_, n)) => *n += 1,
            None => seen.push((g, 1)),
        }
    }
    let best = seen.iter().map(|(_, n)| *n).max()?;
    seen.iter()
        .find(|(_, n)| *n == best)
        .map(|(g, _)| (*g).to_owned())
}

/// The level glyph's three bars standing still (reduced motion, paused).
pub const LEVEL_STILL: [f64; 3] = [0.45, 0.85, 0.6];

/// The level glyph's bar heights (0 to 1 of the glyph) `t` seconds into
/// playback: each bar mixes two slow waves at its own rates, so the three
/// move independently and never repeat in step.
pub fn level_bars(t: f64) -> [f64; 3] {
    const RATES: [(f64, f64, f64); 3] = [(1.7, 2.9, 0.0), (2.3, 1.3, 1.9), (1.1, 3.7, 4.1)];
    let mut out = [0.0; 3];
    for (bar, (a, b, phase)) in out.iter_mut().zip(RATES) {
        let wave = 0.6 * (TAU * a * t + phase).sin() + 0.4 * (TAU * b * t + 2.0 * phase).sin();
        *bar = (0.55 + 0.42 * wave).clamp(0.18, 1.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::format::Length;

    #[test]
    fn sort_keys_name_the_cores_orders() {
        for (key, sort) in ALBUM_SORTS {
            assert_eq!(album_sort(key), sort);
        }
        for (key, sort) in SONG_SORTS {
            assert_eq!(song_sort(key), sort);
        }
        assert_eq!(album_sort("nonsense"), AlbumSort::Title);
        assert_eq!(song_sort("nonsense"), TrackSort::Title);
        let keys: Vec<&str> = SONG_SORTS.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["title", "artist", "album", "year", "added"]);
        let keys: Vec<&str> = ALBUM_SORTS.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["title", "artist", "year", "added"]);
    }

    #[test]
    fn albums_start_by_title_and_songs_by_artist() {
        assert_eq!(album_sort(ALBUMS_START), AlbumSort::Title);
        assert_eq!(song_sort(SONGS_START), TrackSort::Artist);
        assert!(!starts_descending(ALBUMS_START));
        assert!(!starts_descending(SONGS_START));
    }

    #[test]
    fn newest_first_for_years_and_recently_added() {
        assert!(starts_descending("year"));
        assert!(starts_descending("added"));
        assert!(!starts_descending("title"));
        assert!(!starts_descending("artist"));
        assert!(!starts_descending("album"));
    }

    fn songs(songs: u64, length: Option<Length>) -> Totals {
        Totals { songs, length }
    }

    #[test]
    fn totals_count_songs_and_round_minutes() {
        assert_eq!(
            totals([Some(64_000), Some(32_000), None]),
            songs(3, Some(Length::Minutes(2)))
        );
        assert_eq!(totals([Some(10_000)]), songs(1, Some(Length::Minutes(1))));
        assert_eq!(totals([Some(u64::MAX), Some(5)]).songs, 2);
    }

    #[test]
    fn totals_without_a_known_length_give_the_count_alone() {
        // "3 songs", never "3 songs, 0 minutes".
        assert_eq!(totals([None, None, None]), songs(3, None));
        assert_eq!(totals([Some(0)]), songs(1, None));
        assert_eq!(totals(Vec::<Option<u64>>::new()), songs(0, None));
    }

    #[test]
    fn totals_give_hours_from_an_hour_on() {
        // Thirteen five-minute songs: "13 songs, 1 hour 5 minutes".
        assert_eq!(
            totals([Some(300_000); 13]),
            songs(13, Some(Length::HoursAndMinutes(1, 5)))
        );
        assert_eq!(totals([Some(300_000); 12]), songs(12, Some(Length::Hours(1))));
    }

    #[test]
    fn a_playlist_counts_as_an_album_does() {
        // The core adds up the lengths it knows; an entry without one
        // counts as a song of no length, as on an album page.
        let lengths = [Some(64_000), Some(32_000), None];
        let known: u64 = lengths.iter().flatten().sum();
        assert_eq!(playlist_totals(3, known), totals(lengths));
        assert_eq!(playlist_totals(10, 361_000), songs(10, Some(Length::Minutes(6))));
        assert_eq!(playlist_totals(4, 0), songs(4, None));
        assert_eq!(playlist_totals(0, 0), songs(0, None));
    }

    #[test]
    fn the_main_genre_is_the_commonest() {
        assert_eq!(
            main_genre([Some("Ambient"), Some("Jazz"), Some("Jazz")]),
            Some("Jazz".into())
        );
        assert_eq!(
            main_genre([Some("Ambient"), Some("Jazz")]),
            Some("Ambient".into())
        );
        assert_eq!(main_genre([None, Some(" "), None]), None);
        assert_eq!(main_genre([Some(" Folk ")]), Some("Folk".into()));
    }

    #[test]
    fn level_bars_move_within_the_glyph() {
        let mut changed = false;
        let first = level_bars(0.0);
        for i in 0..600 {
            let bars = level_bars(f64::from(i) / 60.0);
            for h in bars {
                assert!((0.18..=1.0).contains(&h), "{h}");
            }
            changed |= bars != first;
        }
        assert!(changed);
        // The bars do not move together.
        let a = level_bars(0.3);
        assert!(a[0] != a[1] && a[1] != a[2]);
        for h in LEVEL_STILL {
            assert!((0.18..=1.0).contains(&h));
        }
    }
}
