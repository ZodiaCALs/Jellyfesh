//! Lyrics view decisions: which extra lines to show, which line is the
//! current one between two lines, where to scroll, how each line is
//! coloured and sized (every line the same size, ADR-0038), and how the
//! lines cascade when the active one changes (design-controls.md, "Now
//! Playing").

use jf_core::{AuxKind, Line, LyricDoc, LyricTimeline, LyricsBar, LyricsSize};
use jf_tokens::lyrics as tokens;

use crate::logic::easing::CubicBezier;

/// Translation and romanization text to show under `line`, following the
/// Lyrics settings: romanization first (it reads the original aloud), then
/// the translation.
pub fn aux_lines(
    doc: &LyricDoc,
    line: &Line,
    translation: bool,
    romanization: bool,
) -> Vec<(AuxKind, String)> {
    let mut out = Vec::new();
    for (kind, wanted) in [
        (AuxKind::Romanization, romanization),
        (AuxKind::Translation, translation),
    ] {
        if !wanted {
            continue;
        }
        if let Some(text) = doc
            .track(kind)
            .and_then(|t| t.lines.get(&line.id))
            .map(|l| l.text.trim())
            .filter(|t| !t.is_empty())
        {
            out.push((kind, text.to_owned()));
        }
    }
    out
}

/// Whether a line has something to sing: blank timed lines only mark a
/// pause (docs/lyrics-model.md), and are never drawn.
pub fn has_words(line: &Line) -> bool {
    !line.text.trim().is_empty() || !line.words.is_empty()
}

/// A pause after a line this long or longer (ms) dims the line; in a
/// shorter one it stays the current line until the next begins.
pub const LONG_PAUSE_MS: u32 = 8_000;
/// The same for a pause the lyrics mark as instrumental, with a blank timed
/// line. A shorter one only says where the line before it ends.
pub const MARKED_PAUSE_MS: u32 = 4_000;

/// Where the song is in its lines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Place {
    /// The current line: the one being sung, and in the pause after it the
    /// same one until the next begins. `None` before the first line and in a
    /// long pause, when every line already sung is dim.
    pub current: Option<usize>,
    /// The line the view stays at: the current one, or in a long pause the
    /// one sung last, so nothing moves when it dims.
    pub at: Option<usize>,
}

/// Where the song is at `t_ms`. `song_end_ms` ends the pause after the last
/// line (`None`, not known: a long one).
pub fn place(doc: &LyricDoc, timeline: &LyricTimeline, song_end_ms: Option<u32>, t_ms: u32) -> Place {
    let (starts, lines) = (&timeline.segment_starts, &timeline.segment_lines);
    // The timeline's stretches, each with its line: one with words, a blank
    // one, or none.
    let line = |k: usize| {
        let index = lines.get(k).map(|&l| l as usize)?;
        (index < doc.lines.len()).then_some(index)
    };
    let with_words = |k: usize| line(k).filter(|&l| has_words(&doc.lines[l]));
    let Some(now) = starts.partition_point(|&s| s <= t_ms).checked_sub(1) else {
        return Place::default();
    };
    if let Some(l) = with_words(now) {
        return Place {
            current: Some(l),
            at: Some(l),
        };
    }
    let Some(before) = (0..now).rev().find(|&k| with_words(k).is_some()) else {
        return Place::default();
    };
    let next = (now + 1..starts.len()).find(|&k| with_words(k).is_some());
    let marked = (before + 1..next.unwrap_or(starts.len())).any(|k| line(k).is_some());
    let least = if marked { MARKED_PAUSE_MS } else { LONG_PAUSE_MS };
    let long = next
        .map(|k| starts[k])
        .or(song_end_ms)
        .is_none_or(|end| end.saturating_sub(starts[before + 1]) >= least);
    let at = with_words(before);
    Place {
        current: at.filter(|_| !long),
        at,
    }
}

/// What one line of lyrics shows (the lyrics bar, the mini player, the
/// Artwork layout's line and Desktop Lyrics).
#[derive(Debug, Clone, PartialEq)]
pub struct OneLine {
    /// The line, the next one and the words' progress, as the core has them
    /// (`jf_core::lyrics_bar`), but never a blank line.
    pub bar: LyricsBar,
    /// In a long pause the line stays, dimmed ([`Place::current`]).
    pub resting: bool,
}

/// One line of lyrics at `t_ms`, by the pane's rule ([`place`]); `None`
/// before the first line.
pub fn one_line(
    doc: &LyricDoc,
    timeline: &LyricTimeline,
    song_end_ms: Option<u32>,
    t_ms: u32,
) -> Option<OneLine> {
    let place = place(doc, timeline, song_end_ms, t_ms);
    let line = place.at?;
    let mut bar = jf_core::lyrics_bar(timeline, t_ms);
    if bar.line != Some(line) {
        // A blank line: the one sung last stays, every word of it lit.
        let words = |i: usize| timeline.word_offsets.get(i).map_or(0, |&w| w as usize);
        bar.line = Some(line);
        bar.words = vec![1.0; words(line + 1).saturating_sub(words(line))];
        bar.line_progress = 0.0;
    }
    let started = timeline.line_starts.partition_point(|&s| s <= t_ms);
    bar.next =
        (started..doc.lines.len()).find(|&i| doc.lines[i].start_ms.is_some() && has_words(&doc.lines[i]));
    Some(OneLine {
        bar,
        resting: place.current.is_none(),
    })
}

/// The lines fade out over this share of the pane's height at its top and
/// at its bottom, instead of being cut there (12 % and 88 %, as on the Mac).
pub const PANE_FADE: f64 = 0.12;

/// How a line is drawn relative to the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineState {
    /// Sung already.
    Past,
    /// The current one ([`Place::current`]).
    Active,
    /// Not reached yet.
    Future,
}

/// The state of line `index` when `active` is the current line
/// ([`Place::current`]). Without one (a long pause) every line is drawn
/// inactive; lines up to `last_started` count as past.
pub fn line_state(index: usize, active: Option<usize>, last_started: Option<usize>) -> LineState {
    match active {
        Some(a) if a == index => LineState::Active,
        _ => match last_started {
            Some(s) if index <= s => LineState::Past,
            _ => LineState::Future,
        },
    }
}

/// The index of the last line that started at or before `t_ms`.
pub fn last_started(line_starts: &[u32], t_ms: u32) -> Option<usize> {
    line_starts.partition_point(|&s| s <= t_ms).checked_sub(1)
}

/// Where a key takes the keyboard's focus in the lines, which are one Tab
/// stop, entered at the current line, with Up and Down from line to line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStep {
    /// Into the lines.
    Enter,
    Up,
    Down,
}

/// The line `step` goes to from line `from` (for [`KeyStep::Enter`], the
/// one the view stays at), of those that can be chosen: a line without a
/// time, or blank, cannot. `None`: no line that way.
pub fn key_line(choosable: &[bool], from: Option<usize>, step: KeyStep) -> Option<usize> {
    let from = from.unwrap_or(0).min(choosable.len());
    let up = || (0..from).rev().find(|&i| choosable[i]);
    let down = |first: usize| (first..choosable.len()).find(|&i| choosable[i]);
    match step {
        KeyStep::Enter => down(from).or_else(up),
        KeyStep::Up => up(),
        KeyStep::Down => down(from + 1),
    }
}

/// The scroll offset that puts the middle of a line at `anchor` (a fraction
/// of the viewport height, 0.38 in the tokens), within `0..=max_offset`.
pub fn scroll_target(line_top: f64, line_height: f64, viewport: f64, anchor: f64, max_offset: f64) -> f64 {
    let target = line_top + line_height / 2.0 - viewport * anchor;
    target.clamp(0.0, max_offset.max(0.0))
}

/// The factor the Lyrics size setting applies to every lyrics size
/// (`lyrics.scale-small`, 1, `lyrics.scale-large`).
pub fn size_scale(size: LyricsSize) -> f64 {
    match size {
        LyricsSize::Small => f64::from(tokens::SCALE_SMALL),
        LyricsSize::Medium => 1.0,
        LyricsSize::Large => f64::from(tokens::SCALE_LARGE),
    }
}

/// The lyrics column width (px) from which lines take the full
/// `lyrics.line` size: Now Playing's lyrics panel at its widest.
pub const FULL_SIZE_WIDTH: f64 = 640.0;

/// The lyric line size for a lyrics column `width` px wide: `lyrics.line`
/// (40 px in Luminous) from [`FULL_SIZE_WIDTH`], smaller in narrower
/// columns within `lyrics.line` fluid range (28 to 40 px), times the Lyrics
/// size, in whole pixels so text does not reflow on every resize step.
pub fn line_size(width: f64, size: LyricsSize) -> f64 {
    let fluid = tokens::LINE_FLUID;
    let full = f64::from(tokens::LINE.size);
    let base = (width * full / FULL_SIZE_WIDTH).clamp(f64::from(fluid.min), f64::from(fluid.max));
    (base * size_scale(size)).round()
}

/// The translation and romanization sizes for the Lyrics size, in whole
/// pixels (`lyrics.translation`, `lyrics.romanization`).
pub fn aux_sizes(size: LyricsSize) -> (f64, f64) {
    let s = size_scale(size);
    (
        (f64::from(tokens::TRANSLATION.size) * s).round(),
        (f64::from(tokens::ROMANIZATION.size) * s).round(),
    )
}

/// The cascade when the active line changes: the lines on screen move by
/// `distance` px (where the view scrolled), line `k` (counted from the top
/// of the screen) starting `k × stagger_ms` after the first, each over
/// `duration_ms` on `curve`. The distance line `k` still has to go
/// `elapsed_ms` after the change.
pub fn cascade_offset(
    k: usize,
    elapsed_ms: f64,
    duration_ms: f64,
    stagger_ms: f64,
    distance: f64,
    curve: &CubicBezier,
) -> f64 {
    let t = crate::logic::motion::delayed_progress(elapsed_ms, k as f64 * stagger_ms, duration_ms);
    distance * (1.0 - curve.ease(t))
}

/// How long a cascade over `lines` lines lasts.
pub fn cascade_ms(lines: usize, duration_ms: f64, stagger_ms: f64) -> f64 {
    duration_ms + lines.saturating_sub(1) as f64 * stagger_ms
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc() -> LyricDoc {
        serde_json::from_value(json!({
            "language": "en", "timing": "line", "offset_ms": 0, "agents": [],
            "lines": [
                { "id": 0, "start_ms": 0, "end_ms": 1000, "agent": null, "text": "one",
                  "words": [], "background": [], "direction": "ltr" },
                { "id": 1, "start_ms": 1000, "end_ms": 2000, "agent": null, "text": "two",
                  "words": [], "background": [], "direction": "ltr" }
            ],
            "tracks": [
                { "kind": "translation", "language": "zh-Hans",
                  "lines": { "0": { "text": "一", "words": [] }, "1": { "text": " ", "words": [] } } },
                { "kind": "romanization", "language": "en-Latn",
                  "lines": { "0": { "text": "wan", "words": [] } } }
            ],
            "source": { "format": "lrc", "origin": null },
            "metadata": {}
        }))
        .unwrap()
    }

    #[test]
    fn shows_aux_lines_per_settings() {
        let d = doc();
        let first = &d.lines[0];
        assert_eq!(
            aux_lines(&d, first, true, true),
            vec![
                (AuxKind::Romanization, "wan".into()),
                (AuxKind::Translation, "一".into())
            ]
        );
        assert_eq!(
            aux_lines(&d, first, true, false),
            vec![(AuxKind::Translation, "一".into())]
        );
        assert!(aux_lines(&d, first, false, false).is_empty());
        // Blank translations are not shown.
        assert!(aux_lines(&d, &d.lines[1], true, true).is_empty());
    }

    #[test]
    fn line_states() {
        assert_eq!(line_state(2, Some(2), Some(2)), LineState::Active);
        assert_eq!(line_state(1, Some(2), Some(2)), LineState::Past);
        assert_eq!(line_state(3, Some(2), Some(2)), LineState::Future);
        // In a long pause after line 2 nothing is current: line 2 is past.
        assert_eq!(line_state(2, None, Some(2)), LineState::Past);
        assert_eq!(line_state(3, None, Some(2)), LineState::Future);
        assert_eq!(line_state(0, None, None), LineState::Future);
        assert_eq!(last_started(&[1000, 2000, 3000], 999), None);
        assert_eq!(last_started(&[1000, 2000, 3000], 2000), Some(1));
        assert_eq!(last_started(&[1000, 2000, 3000], 9000), Some(2));
    }

    /// Lines by start, end and text (one word each when `words`), with their
    /// timeline.
    fn timed(lines: &[(u32, Option<u32>, &str)], words: bool) -> (LyricDoc, LyricTimeline) {
        let lines: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(id, &(start, end, text))| {
                let words = if words && !text.is_empty() {
                    json!([{ "start_ms": start, "end_ms": end, "text": text, "joins_next": false }])
                } else {
                    json!([])
                };
                json!({ "id": id, "start_ms": start, "end_ms": end, "agent": null, "text": text,
                        "words": words, "background": [], "direction": "ltr" })
            })
            .collect();
        let doc: LyricDoc = serde_json::from_value(json!({
            "language": "en", "timing": if words { "word" } else { "line" }, "offset_ms": 0,
            "agents": [], "lines": lines, "tracks": [],
            "source": { "format": "lrc", "origin": null }, "metadata": {}
        }))
        .unwrap();
        let timeline = doc.timeline();
        (doc, timeline)
    }

    /// The current line and the line the view stays at, at `t` ms.
    fn at(lyrics: &(LyricDoc, LyricTimeline), end: Option<u32>, t: u32) -> (Option<usize>, Option<usize>) {
        let p = place(&lyrics.0, &lyrics.1, end, t);
        (p.current, p.at)
    }

    #[test]
    fn a_line_stays_current_until_the_next_begins() {
        let l = timed(
            &[
                (1_000, Some(4_000), "one"),
                (5_500, Some(9_000), "two"),
                (9_000, Some(12_000), "three"),
            ],
            true,
        );
        assert_eq!(at(&l, None, 999), (None, None), "before the first line");
        assert_eq!(at(&l, None, 1_000), (Some(0), Some(0)));
        // The pause of 1.5 s: line 0 is sung, and still the current line.
        assert_eq!(at(&l, None, 4_000), (Some(0), Some(0)));
        assert_eq!(at(&l, None, 5_499), (Some(0), Some(0)));
        assert_eq!(at(&l, None, 5_500), (Some(1), Some(1)));
        // Lines that meet hand over at once.
        assert_eq!(at(&l, None, 8_999), (Some(1), Some(1)));
        assert_eq!(at(&l, None, 9_000), (Some(2), Some(2)));
    }

    #[test]
    fn a_long_pause_dims_the_line_sung_last() {
        let lines = |next: u32| {
            timed(
                &[(1_000, Some(4_000), "one"), (next, Some(next + 3_000), "two")],
                false,
            )
        };
        // Just under 8 s: it stays; from 8 s on it dims as soon as it is sung,
        // and the view stays at it.
        assert_eq!(at(&lines(11_999), None, 4_000), (Some(0), Some(0)));
        assert_eq!(at(&lines(12_000), None, 3_999), (Some(0), Some(0)));
        assert_eq!(at(&lines(12_000), None, 4_000), (None, Some(0)));
        assert_eq!(at(&lines(12_000), None, 11_999), (None, Some(0)));
        assert_eq!(at(&lines(12_000), None, 12_000), (Some(1), Some(1)));
    }

    #[test]
    fn a_pause_the_lyrics_mark_dims_it_sooner() {
        // A blank line says where a line ends: a short one changes nothing.
        let lines = |next: u32| {
            timed(
                &[
                    (1_000, Some(4_000), "one"),
                    (4_000, Some(next), ""),
                    (next, Some(next + 3_000), "two"),
                ],
                false,
            )
        };
        assert_eq!(at(&lines(7_999), None, 4_500), (Some(0), Some(0)));
        assert_eq!(at(&lines(8_000), None, 4_500), (None, Some(0)));
        assert_eq!(at(&lines(8_000), None, 8_000), (Some(2), Some(2)));
        // The pause is counted from the end of the line, not from the mark.
        let l = timed(
            &[
                (1_000, Some(4_000), "one"),
                (7_000, Some(8_500), ""),
                (8_500, Some(9_000), "two"),
            ],
            true,
        );
        assert_eq!(at(&l, None, 4_000), (None, Some(0)));
        assert_eq!(at(&l, None, 7_500), (None, Some(0)));
        // Blank lines before the first words: nothing is current yet.
        let l = timed(&[(0, Some(2_000), ""), (2_000, Some(3_000), "one")], false);
        assert_eq!(at(&l, None, 500), (None, None));
        assert_eq!(at(&l, None, 2_000), (Some(1), Some(1)));
    }

    #[test]
    fn the_last_line_stays_through_a_short_ending() {
        let l = timed(&[(1_000, Some(4_000), "one")], true);
        // 6 s to the end of the song, 9 s, and a song of unknown length.
        assert_eq!(at(&l, Some(10_000), 5_000), (Some(0), Some(0)));
        assert_eq!(at(&l, Some(13_000), 5_000), (None, Some(0)));
        assert_eq!(at(&l, None, 5_000), (None, Some(0)));
        // Metadata that says the song ends before its words do.
        assert_eq!(at(&l, Some(2_000), 5_000), (Some(0), Some(0)));
        // A line without an end is sung to the end of the song.
        let l = timed(&[(1_000, None, "one")], false);
        assert_eq!(at(&l, None, 60_000), (Some(0), Some(0)));
    }

    #[test]
    fn overlapping_lines_leave_the_one_that_ended_last() {
        // A duet: the second voice comes and goes inside the first one's line.
        let l = timed(
            &[
                (1_000, Some(9_000), "one"),
                (3_000, Some(5_000), "two"),
                (11_000, Some(12_000), "three"),
            ],
            true,
        );
        assert_eq!(at(&l, None, 4_000), (Some(1), Some(1)));
        assert_eq!(at(&l, None, 6_000), (Some(0), Some(0)));
        assert_eq!(at(&l, None, 10_000), (Some(0), Some(0)));
        assert_eq!(at(&l, None, 11_000), (Some(2), Some(2)));
    }

    #[test]
    fn the_keyboard_goes_from_line_to_line() {
        // Line 1 is blank and line 4 has no time.
        let lines = [true, false, true, true, false];
        // Into the lines at the one the view stays at, or the nearest.
        assert_eq!(key_line(&lines, Some(2), KeyStep::Enter), Some(2));
        assert_eq!(key_line(&lines, Some(1), KeyStep::Enter), Some(2));
        assert_eq!(key_line(&lines, Some(4), KeyStep::Enter), Some(3));
        assert_eq!(key_line(&lines, None, KeyStep::Enter), Some(0));
        // Up and Down pass over the lines that cannot be chosen, and stop at
        // the ends.
        assert_eq!(key_line(&lines, Some(0), KeyStep::Down), Some(2));
        assert_eq!(key_line(&lines, Some(3), KeyStep::Down), None);
        assert_eq!(key_line(&lines, Some(2), KeyStep::Up), Some(0));
        assert_eq!(key_line(&lines, Some(0), KeyStep::Up), None);
        // Lyrics without times have nothing to go to.
        assert_eq!(key_line(&[false, false], Some(1), KeyStep::Enter), None);
        assert_eq!(key_line(&[], Some(1), KeyStep::Enter), None);
    }

    #[test]
    fn one_line_keeps_the_line_sung_last() {
        let l = timed(
            &[
                (1_000, Some(4_000), "one"),
                (4_000, Some(6_000), ""),
                (6_000, Some(9_000), "two"),
                (9_000, Some(20_000), ""),
                (20_000, Some(21_000), "three"),
            ],
            true,
        );
        let show = |t: u32| one_line(&l.0, &l.1, Some(22_000), t);
        assert_eq!(show(500), None, "before the first line");
        let sung = show(2_500).unwrap();
        assert_eq!((sung.bar.line, sung.bar.next), (Some(0), Some(2)));
        assert_eq!(sung.bar.words, vec![0.5]);
        assert!(!sung.resting);
        // The blank line never shows: the line before it stays, whole, and
        // what comes next is the next line with words.
        let short = show(5_000).unwrap();
        assert_eq!((short.bar.line, short.bar.next), (Some(0), Some(2)));
        assert_eq!(short.bar.words, vec![1.0]);
        assert!(!short.resting);
        let long = show(12_000).unwrap();
        assert_eq!((long.bar.line, long.bar.next), (Some(2), Some(4)));
        assert_eq!(long.bar.words, vec![1.0]);
        assert!(long.resting);
        // Nothing comes after the last line.
        let last = show(21_500).unwrap();
        assert_eq!((last.bar.line, last.bar.next), (Some(4), None));
        assert!(!last.resting);
    }

    #[test]
    fn scrolls_the_line_to_the_anchor() {
        // A 40 px line at 500 px in a 600 px viewport: its middle (520) at 38 %.
        assert_eq!(scroll_target(500.0, 40.0, 600.0, 0.38, 10_000.0), 520.0 - 228.0);
        assert_eq!(scroll_target(10.0, 40.0, 600.0, 0.38, 10_000.0), 0.0);
        assert_eq!(scroll_target(5_000.0, 40.0, 600.0, 0.38, 1_000.0), 1_000.0);
        assert_eq!(scroll_target(5_000.0, 40.0, 600.0, 0.38, -5.0), 0.0);
    }

    #[test]
    fn line_size_is_fluid_within_the_tokens() {
        let (min, max) = (
            f64::from(tokens::LINE_FLUID.min),
            f64::from(tokens::LINE_FLUID.max),
        );
        // Luminous: 40 px lines from the panel's full width, never under
        // the fluid minimum (28 px) on phones.
        assert_eq!(
            line_size(FULL_SIZE_WIDTH, LyricsSize::Medium),
            f64::from(tokens::LINE.size)
        );
        assert_eq!(line_size(FULL_SIZE_WIDTH, LyricsSize::Medium), 40.0);
        assert_eq!(line_size(2_000.0, LyricsSize::Medium), max);
        assert_eq!(line_size(300.0, LyricsSize::Medium), min);
        assert_eq!(min, 28.0);
        assert_eq!(line_size(560.0, LyricsSize::Medium), 35.0);
    }

    #[test]
    fn lyrics_size_scales_every_size() {
        assert_eq!(size_scale(LyricsSize::Small), f64::from(0.8f32));
        assert_eq!(size_scale(LyricsSize::Large), f64::from(1.2f32));
        assert_eq!(line_size(FULL_SIZE_WIDTH, LyricsSize::Small), 32.0);
        assert_eq!(line_size(560.0, LyricsSize::Large), 42.0);
        assert_eq!(line_size(2_000.0, LyricsSize::Large), 48.0);
        assert_eq!(line_size(300.0, LyricsSize::Small), 22.0);
        assert_eq!(aux_sizes(LyricsSize::Medium), (18.0, 15.0));
        assert_eq!(aux_sizes(LyricsSize::Small), (14.0, 12.0));
        assert_eq!(aux_sizes(LyricsSize::Large), (22.0, 18.0));
    }

    #[test]
    fn lines_settle_in_a_cascade() {
        let fluid = crate::logic::motion::FLUID;
        // The first line moves at once, the third waits 60 ms.
        assert_eq!(cascade_offset(0, 0.0, 380.0, 30.0, 90.0, &fluid), 90.0);
        assert!(cascade_offset(0, 30.0, 380.0, 30.0, 90.0, &fluid) < 90.0);
        assert_eq!(cascade_offset(2, 59.0, 380.0, 30.0, 90.0, &fluid), 90.0);
        assert!(cascade_offset(2, 100.0, 380.0, 30.0, 90.0, &fluid) < 90.0);
        // Every line arrives, and lower lines are never ahead of upper ones.
        let total = cascade_ms(8, 380.0, 30.0);
        assert_eq!(total, 380.0 + 7.0 * 30.0);
        for k in 0..8 {
            assert_eq!(cascade_offset(k, total, 380.0, 30.0, 90.0, &fluid), 0.0);
        }
        for ms in (0..700).step_by(10) {
            let t = f64::from(ms);
            for k in 1..8 {
                let above = cascade_offset(k - 1, t, 380.0, 30.0, 90.0, &fluid);
                let below = cascade_offset(k, t, 380.0, 30.0, 90.0, &fluid);
                assert!(below >= above - 1e-9, "line {k} at {ms} ms");
            }
        }
        assert_eq!(cascade_ms(0, 380.0, 30.0), 380.0);
    }
}
