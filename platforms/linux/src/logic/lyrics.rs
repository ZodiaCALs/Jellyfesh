//! Lyrics view decisions: which extra lines to show, what a line is drawn
//! as, where to scroll, how each line is coloured and sized (every line the
//! same size, ADR-0038), and how the lines cascade when the active one
//! changes (design-controls.md, "Now Playing"). Which line is the current
//! one, in the pauses too, is the core's to say (`LyricTimeline::place`,
//! docs/lyrics-model.md, "The current line").

use jf_core::{AuxKind, Line, LineKind, LyricDoc, LyricTimeline};
use jf_tokens::lyrics as tokens;

use crate::logic::motion::{Drive, Movement, Way};
use crate::logic::sweep::{LineText, line_text};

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

/// What an instrumental the lyrics mark shows ([`LineKind::Dots`]).
pub const DOTS: &str = "• • •";

/// What line `index` is to the views, as the core's timeline has it. Lyrics
/// without times have no kinds: there a blank line is not shown.
pub fn line_kind(line: &Line, timeline: Option<&LyricTimeline>, index: usize) -> LineKind {
    let blank = line.text.trim().is_empty() && line.words.is_empty() && line.background.is_empty();
    timeline
        .and_then(|t| t.line_kinds.get(index).copied())
        .unwrap_or(if blank { LineKind::End } else { LineKind::Words })
}

/// The text a line of `kind` shows; one with background vocals alone shows
/// them.
pub fn shown_text(line: &Line, kind: LineKind) -> LineText {
    let text = match kind {
        LineKind::Dots => DOTS.to_owned(),
        _ if line.text.trim().is_empty() && line.words.is_empty() => background(line),
        _ => return line_text(line),
    };
    LineText {
        text,
        words: Vec::new(),
    }
}

/// The background vocals of a line that has words of its own too, shown
/// smaller under them.
pub fn background_vocals(line: &Line) -> Option<String> {
    let own = !line.text.trim().is_empty() || !line.words.is_empty();
    Some(background(line)).filter(|t| own && !t.is_empty())
}

fn background(line: &Line) -> String {
    let mut out = String::new();
    for word in &line.background {
        out.push_str(&word.text);
        if !word.joins_next {
            out.push(' ');
        }
    }
    out.trim().to_owned()
}

/// The share of the pane's height over which the lines fade out at its top and
/// at its bottom, instead of being cut there; more of it with Gradual Change
/// (ADR-0051 §4).
pub fn pane_fade(gradual: bool) -> f64 {
    f64::from(if gradual {
        tokens::FADE_GRADUAL
    } else {
        tokens::FADE
    })
}

/// How long a line's colours take to change when it becomes the current one or
/// stops being it: `lyrics.change-gradual` with Gradual Change, `dur-2`
/// without, and `dur-1` with reduced motion, whatever the setting says.
pub fn change_ms(gradual: bool, m: Movement) -> u32 {
    match (m, gradual) {
        (Movement::None, _) => 0,
        (Movement::Fades, _) => jf_tokens::motion::DUR_1_MS,
        (Movement::Lively | Movement::Calm, true) => tokens::CHANGE_GRADUAL_MS,
        (Movement::Lively | Movement::Calm, false) => jf_tokens::motion::DUR_2_MS,
    }
}

/// How a line is drawn relative to the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineState {
    /// Sung already.
    Past,
    /// The current one, by the core's place.
    Active,
    /// Not reached yet.
    Future,
}

/// The state of line `index` when `active` is the current line. Without one
/// (a long pause) every line is drawn inactive; lines up to `last_started`
/// count as past.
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
/// of the viewport height, 0.38 in the tokens), within `0..=max_offset`. A line
/// too high for that begins where the lines have faded in at the top (`fade`,
/// a fraction too), so that its first row is not faint.
pub fn scroll_target(
    line_top: f64,
    line_height: f64,
    viewport: f64,
    anchor: f64,
    fade: f64,
    max_offset: f64,
) -> f64 {
    let above = (viewport * anchor - line_height / 2.0).max(viewport * fade);
    (line_top - above).clamp(0.0, max_offset.max(0.0))
}

/// The lyrics column width (px) from which lines take the full
/// `lyrics.line` size: Now Playing's lyrics panel at its widest.
pub const FULL_SIZE_WIDTH: f64 = 640.0;

/// The lyric line size for a lyrics column `width` px wide: `lyrics.line`
/// (40 px in Luminous) from [`FULL_SIZE_WIDTH`], smaller in narrower
/// columns within `lyrics.line` fluid range (28 to 40 px), times `scale`
/// (Lyrics Size and Customize's Text Size), in whole pixels so text does not
/// reflow on every resize step.
pub fn line_size(width: f64, scale: f64) -> f64 {
    let fluid = tokens::LINE_FLUID;
    let full = f64::from(tokens::LINE.size);
    let base = (width * full / FULL_SIZE_WIDTH).clamp(f64::from(fluid.min), f64::from(fluid.max));
    (base * scale).round()
}

/// The translation and romanization sizes at `scale`, in whole pixels
/// (`lyrics.translation`, `lyrics.romanization`).
pub fn aux_sizes(scale: f64) -> (f64, f64) {
    (
        (f64::from(tokens::TRANSLATION.size) * scale).round(),
        (f64::from(tokens::ROMANIZATION.size) * scale).round(),
    )
}

/// Lines further from the first one to set out than this all go with the last one.
const MOST_IN_TURN: usize = 12;

/// The turn in which each line sets out to the next one: a moment after the one above
/// it, and where the song goes `back`, and the lines down, after the one below it, so
/// that none runs into another. The first is the first of those `on_screen`.
pub fn setting_out(on_screen: &[bool], back: bool) -> Vec<usize> {
    let first = match back {
        true => on_screen.iter().rposition(|seen| *seen),
        false => on_screen.iter().position(|seen| *seen),
    };
    let first = first.unwrap_or(0);
    let turn = |i: usize| match back {
        true => first.saturating_sub(i),
        false => i.saturating_sub(first),
    };
    (0..on_screen.len()).map(|i| turn(i).min(MOST_IN_TURN)).collect()
}

/// The lines on their way to the next one: each from where it is drawn to its
/// place, each in its turn ([`setting_out`]).
#[derive(Debug, Clone, Default)]
pub struct Glides {
    /// Each line's way, and how long it waits, in ms.
    lines: Vec<(Way, f64)>,
    ms: f64,
}

impl Glides {
    /// From `from` px beside their places; line `i` is the `ranks[i]`th to set out,
    /// each `stagger` ms after the one before. Lines that are on their way already
    /// (`before`) go on with the speed they have.
    pub fn new(before: &Glides, from: &[f64], ranks: &[usize], drive: Drive, stagger: f64) -> Glides {
        let lines = from
            .iter()
            .enumerate()
            .map(|(i, from)| {
                let rank = ranks.get(i).copied().unwrap_or(0);
                let way = Way::new(*from, 0.0, before.speed(i), drive);
                (way, rank as f64 * stagger)
            })
            .collect();
        Glides { lines, ms: 0.0 }
    }

    pub fn advance(&mut self, ms: f64) {
        self.ms += ms;
    }

    /// How far line `index` is from its place.
    pub fn offset(&self, index: usize) -> f64 {
        self.lines
            .get(index)
            .map_or(0.0, |(way, waits)| way.at(self.ms - waits))
    }

    fn speed(&self, index: usize) -> f64 {
        self.lines.get(index).map_or(0.0, |(way, waits)| {
            let ms = self.ms - waits;
            if way.over(ms.max(0.0)) {
                0.0
            } else {
                way.speed_at(ms)
            }
        })
    }

    /// Whether every line is in its place.
    pub fn over(&self) -> bool {
        self.lines
            .iter()
            .all(|(way, waits)| self.ms >= *waits && way.over(self.ms - waits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::motion;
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
    fn gradual_change_takes_longer_and_fades_further() {
        assert_eq!((pane_fade(true) * 100.0).round(), 24.0);
        assert_eq!((pane_fade(false) * 100.0).round(), 12.0);
        for m in [Movement::Lively, Movement::Calm] {
            assert_eq!(change_ms(true, m), 600);
            assert_eq!(change_ms(false, m), 240);
        }
        for gradual in [true, false] {
            assert_eq!(change_ms(gradual, Movement::Fades), 160);
            assert_eq!(change_ms(gradual, Movement::None), 0);
        }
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
    fn the_lines_set_out_one_after_another() {
        let on_screen = [false, true, true, true, false];
        assert_eq!(setting_out(&on_screen, false), [0, 0, 1, 2, 3]);
        // Going back they go down: the lowest first.
        assert_eq!(setting_out(&on_screen, true), [3, 2, 1, 0, 0]);
        let many = setting_out(&[true; 30], false);
        assert_eq!((many[11], many[12], many[29]), (11, 12, 12));
        assert_eq!(setting_out(&[false; 3], false), [0, 1, 2]);
        assert!(setting_out(&[], true).is_empty());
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

    /// Lines by start, end and text.
    fn timed(lines: &[(u32, u32, &str)]) -> LyricDoc {
        let lines: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(id, &(start, end, text))| {
                json!({ "id": id, "start_ms": start, "end_ms": end, "agent": null, "text": text,
                        "words": [], "background": [], "direction": "ltr" })
            })
            .collect();
        serde_json::from_value(json!({
            "language": "en", "timing": "line", "offset_ms": 0, "agents": [], "lines": lines,
            "tracks": [], "source": { "format": "lrc", "origin": null }, "metadata": {}
        }))
        .unwrap()
    }

    #[test]
    fn a_marked_instrumental_shows_as_dots_and_a_line_that_only_ends_another_does_not() {
        let doc = timed(&[
            (0, 2_000, "one"),
            (2_000, 3_000, ""),
            (3_000, 5_000, "two"),
            (5_000, 12_000, ""),
            (12_000, 13_000, "three"),
        ]);
        let timeline = doc.timeline_until(Some(14_000));
        let shown: Vec<_> = (0..5)
            .map(|i| line_kind(&doc.lines[i], Some(&timeline), i))
            .collect();
        assert_eq!(
            shown,
            [
                LineKind::Words,
                LineKind::End,
                LineKind::Words,
                LineKind::Dots,
                LineKind::Words
            ]
        );
        assert_eq!(shown_text(&doc.lines[3], shown[3]).text, "• • •");
        assert_eq!(shown_text(&doc.lines[4], shown[4]).text, "three");
        // The dots are the current line, where the lyrics stay.
        let place = timeline.place(8_000);
        assert_eq!((place.line, place.current), (Some(3), true));
    }

    #[test]
    fn lyrics_without_times_leave_out_blank_lines() {
        let doc = timed(&[(0, 0, "one"), (0, 0, " "), (0, 0, "")]);
        let kind = |i: usize| line_kind(&doc.lines[i], None, i);
        assert_eq!(
            [kind(0), kind(1), kind(2)],
            [LineKind::Words, LineKind::End, LineKind::End]
        );
    }

    #[test]
    fn background_vocals_show_under_a_line_or_in_its_place() {
        let mut doc = timed(&[(0, 0, "one"), (0, 0, "")]);
        for line in &mut doc.lines {
            line.background = serde_json::from_value(json!([
                { "start_ms": 0, "end_ms": 0, "text": "oh", "joins_next": true },
                { "start_ms": 0, "end_ms": 0, "text": "-oh", "joins_next": false },
                { "start_ms": 0, "end_ms": 0, "text": "yeah", "joins_next": false }
            ]))
            .unwrap();
        }
        let (words, alone) = (&doc.lines[0], &doc.lines[1]);
        assert_eq!(shown_text(words, LineKind::Words).text, "one");
        assert_eq!(background_vocals(words).as_deref(), Some("oh-oh yeah"));
        assert_eq!(line_kind(alone, None, 1), LineKind::Words);
        assert_eq!(shown_text(alone, LineKind::Words).text, "oh-oh yeah");
        assert_eq!(background_vocals(alone), None);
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
    fn scrolls_the_line_to_the_anchor() {
        // A 40 px line at 500 px in a 600 px viewport: its middle (520) at 38 %.
        assert_eq!(
            scroll_target(500.0, 40.0, 600.0, 0.38, 0.12, 10_000.0),
            520.0 - 228.0
        );
        assert_eq!(scroll_target(10.0, 40.0, 600.0, 0.38, 0.12, 10_000.0), 0.0);
        assert_eq!(scroll_target(5_000.0, 40.0, 600.0, 0.38, 0.12, 1_000.0), 1_000.0);
        assert_eq!(scroll_target(5_000.0, 40.0, 600.0, 0.38, 0.12, -5.0), 0.0);
    }

    #[test]
    fn a_tall_line_begins_where_the_lines_have_faded_in() {
        // 240 px of a 480 px pane: its middle at 38 % would put its top at 62,
        // half faded.
        let target = |fade| scroll_target(1_000.0, 240.0, 480.0, 0.38, fade, 10_000.0);
        assert!((target(0.24) - (1_000.0 - 115.2)).abs() < 1e-9);
        assert!((target(0.12) - (1_000.0 - 62.4)).abs() < 1e-9);
    }

    #[test]
    fn line_size_is_fluid_within_the_tokens() {
        let (min, max) = (
            f64::from(tokens::LINE_FLUID.min),
            f64::from(tokens::LINE_FLUID.max),
        );
        // Luminous: 40 px lines from the panel's full width, never under
        // the fluid minimum (28 px) on phones.
        assert_eq!(line_size(FULL_SIZE_WIDTH, 1.0), f64::from(tokens::LINE.size));
        assert_eq!(line_size(FULL_SIZE_WIDTH, 1.0), 40.0);
        assert_eq!(line_size(2_000.0, 1.0), max);
        assert_eq!(line_size(300.0, 1.0), min);
        assert_eq!(min, 28.0);
        assert_eq!(line_size(560.0, 1.0), 35.0);
    }

    #[test]
    fn lyrics_size_scales_every_size() {
        // What was Small and Large until v0.1.2.
        assert_eq!(line_size(FULL_SIZE_WIDTH, 0.8), 32.0);
        assert_eq!(line_size(560.0, 1.2), 42.0);
        assert_eq!(aux_sizes(1.0), (18.0, 15.0));
        assert_eq!(aux_sizes(0.8), (14.0, 12.0));
        assert_eq!(aux_sizes(1.2), (22.0, 18.0));
        // The smallest and the largest (ADR-0059).
        assert_eq!(line_size(300.0, 0.6), 17.0);
        assert_eq!(line_size(FULL_SIZE_WIDTH, 2.0), 80.0);
        assert_eq!(aux_sizes(2.0), (36.0, 30.0));
    }

    #[test]
    fn the_lines_glide_one_after_another() {
        let (drive, stagger) = motion::lyrics_glide(Movement::Lively).unwrap();
        let mut glides = Glides::new(
            &Glides::default(),
            &[90.0; 8],
            &[0, 0, 1, 2, 3, 4, 5, 6],
            drive,
            stagger,
        );
        assert!((0..8).all(|i| glides.offset(i) == 90.0));
        glides.advance(60.0);
        // The first two set out together, the third after them, the fourth not yet.
        assert_eq!(glides.offset(0), glides.offset(1));
        assert!(glides.offset(1) < glides.offset(2) && glides.offset(2) < 90.0);
        assert_eq!(glides.offset(3), 90.0);
        // Each further down is further from its place.
        glides.advance(140.0);
        for i in 1..7 {
            assert!(glides.offset(i) <= glides.offset(i + 1) + 1e-9, "{i}");
        }
        assert!(!glides.over());
        // Another line begins midway: they go on from where they are, no slower.
        let now: Vec<f64> = (0..8).map(|i| glides.offset(i) + 90.0).collect();
        let mut next = Glides::new(&glides, &now, &[0; 8], drive, 0.0);
        assert!((next.offset(2) - now[2]).abs() < 1e-9);
        next.advance(1.0);
        let still = Glides::new(&Glides::default(), &now, &[0; 8], drive, 0.0);
        let mut still = still;
        still.advance(1.0);
        assert!(next.offset(2) < still.offset(2));
        next.advance(1_500.0);
        assert!(next.over() && next.offset(7).abs() < 0.1);
        // Calm: all of them together.
        let (drive, stagger) = motion::lyrics_glide(Movement::Calm).unwrap();
        let mut calm = Glides::new(&Glides::default(), &[90.0; 3], &[0, 1, 2], drive, stagger);
        calm.advance(100.0);
        assert_eq!(calm.offset(0), calm.offset(2));
        calm.advance(280.0);
        assert!(calm.over() && calm.offset(1) == 0.0);
        // A line that there is no more has nowhere to go.
        assert_eq!(calm.offset(9), 0.0);
    }
}
