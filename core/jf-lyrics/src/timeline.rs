//! Flat timeline arrays and the cursor lookup that shells replicate.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::{Line, LyricDoc};

/// Marks "no active line" in [`LyricTimeline::segment_lines`] and "before the
/// first line" in [`LyricTimeline::place_lines`].
pub const NO_LINE: u32 = u32::MAX;

/// The shortest pause without a mark in which the line before it dims.
const LONG_PAUSE_MS: u32 = 8_000;
/// The shortest pause the lyrics mark (a timed line without text) that shows
/// as an instrumental.
const MARKED_PAUSE_MS: u32 = 4_000;
/// How long a word is sung at least to be a long note.
const LONG_NOTE_MS: u32 = 900;

/// What a line of a synced document is to the views.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LineKind {
    /// A line with words, or with background vocals alone.
    #[default]
    Words,
    /// An instrumental the lyrics mark, shown as dots ("• • •").
    Dots,
    /// Only the end of the line before it (many LRC files have one after every
    /// line): not shown.
    End,
}

/// Sorted lookup arrays for a document; unsynced documents give empty arrays.
///
/// This is what crosses the FFI: plain `u32` arrays, so each frame a shell
/// does two binary searches and nothing else (ADR-0001).
///
/// # Cursor rules
///
/// For a time `t`:
///
/// * A line is *active* when `start ≤ t < end`; a line without an end stays
///   active once started. Zero-length lines are never active.
/// * [`Cursor::line`] is the active line that started last (the later line wins
///   ties). Overlapping lines, as in duets, therefore hand back to the earlier
///   line when the later one ends. It is `None` before the first line, in gaps
///   between lines, and after the last line ends.
/// * [`Cursor::word`] is the last word of that line with `start ≤ t`, as an
///   index into [`Line::words`](crate::Line::words); `None` before the line's first word.
/// * [`Cursor::word_progress`] is `(t − start) / (end − start)` clamped to
///   `0..=1` (1 for zero-length words, 0 without a word).
///
/// The active-line rule is precomputed as a step function: from
/// `segment_starts[k]` until the next breakpoint the active line is
/// `segment_lines[k]` ([`NO_LINE`] for none). A shell finds `k` with one binary
/// search (the last breakpoint `≤ t`), then the word with a second one in the
/// line's slice of `word_starts`.
///
/// # The current line
///
/// The cursor says what is being sung; [`LyricTimeline::place`] says where the
/// lyrics stay, and which line is bright, in the pauses too (v0.1.2). Every
/// lyrics view follows it, and it changes only at the cursor's own breakpoints.
///
/// * The line just sung stays the current one until the next begins, so
///   nothing changes while a singer breathes.
/// * In a pause of 8 s or more it dims as soon as it is sung, like the lines
///   before it, and the lyrics stay at it with no line bright.
/// * A pause of 4 s or more that the lyrics mark as instrumental, with a timed
///   line without text, shows that line as dots ([`LineKind::Dots`]), and they
///   are the current line until the next one. Any other line without text only
///   ends the line before it and is not shown ([`LineKind::End`]).
/// * After the last line the song's end closes the pause, if it is known; an
///   unknown one counts as long. There are no dots: they say that more comes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricTimeline {
    /// Start of each line (`lines[i]` ↔ index `i`), ascending.
    pub line_starts: Vec<u32>,
    /// End of each line; `u32::MAX` when the line has no end (it never ends).
    pub line_ends: Vec<u32>,
    /// Breakpoints of the active-line step function, strictly ascending.
    pub segment_starts: Vec<u32>,
    /// Active line from the matching breakpoint until the next one, or [`NO_LINE`].
    pub segment_lines: Vec<u32>,
    /// Words of line `i` are at `word_offsets[i]..word_offsets[i + 1]` in the word arrays.
    pub word_offsets: Vec<u32>,
    /// Word starts, ascending within each line.
    pub word_starts: Vec<u32>,
    /// Word ends, never before the word's start.
    pub word_ends: Vec<u32>,
    /// Whether the word is a long note (ADR-0059 §3): sung for 900 ms or more and
    /// short enough to swell letter by letter while it is.
    #[serde(default)]
    pub word_held: Vec<bool>,
    /// What each line is to the views, by its index.
    pub line_kinds: Vec<LineKind>,
    /// Breakpoints of the places, strictly ascending.
    pub place_starts: Vec<u32>,
    /// The line the lyrics stay at from the matching breakpoint, or [`NO_LINE`].
    pub place_lines: Vec<u32>,
    /// Whether that line is the current one; false once it has dimmed.
    pub place_current: Vec<bool>,
}

/// Where the lyrics stay at a time; see [`LyricTimeline`] for the rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// Index of the line in [`LyricDoc::lines`]: the one being sung, and in a
    /// pause the one sung last. `None` before the first line.
    pub line: Option<usize>,
    /// Whether it is the current line, the bright one.
    pub current: bool,
}

/// Position of the playhead in the lyrics; see [`LyricTimeline`] for the rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Cursor {
    /// Index of the active line in [`LyricDoc::lines`].
    pub line: Option<usize>,
    /// Index of the current word in that line's words.
    pub word: Option<usize>,
    /// How much of the current word has been sung, `0.0..=1.0`.
    pub word_progress: f32,
}

impl LyricDoc {
    /// Builds the flat lookup arrays for this document, in a song whose end is
    /// not known.
    pub fn timeline(&self) -> LyricTimeline {
        self.timeline_until(None)
    }

    /// Builds the flat lookup arrays for this document in a song that ends at
    /// `end_ms`, which only the pause after the last line needs.
    ///
    /// Lines without a start (unsynced documents) are never active. Word starts
    /// are made non-decreasing per line, as the parsers already guarantee.
    pub fn timeline_until(&self, end_ms: Option<u32>) -> LyricTimeline {
        let mut tl = LyricTimeline::default();
        if !self.is_synced() {
            return tl;
        }
        tl.word_offsets.push(0);
        for line in &self.lines {
            let start = line.start_ms.unwrap_or(u32::MAX);
            tl.line_starts.push(start);
            tl.line_ends.push(line.end_ms.unwrap_or(u32::MAX));
            let mut floor = 0;
            for word in &line.words {
                floor = floor.max(word.start_ms);
                tl.word_starts.push(floor);
                let end = word.end_ms.max(floor);
                tl.word_ends.push(end);
                tl.word_held
                    .push(end - floor >= LONG_NOTE_MS && is_short(&word.text));
            }
            tl.word_offsets.push(tl.word_starts.len() as u32);
        }
        (tl.segment_starts, tl.segment_lines) = segments(&tl.line_starts, &tl.line_ends);
        let blank = |line: &Line| line.text.is_empty() && line.words.is_empty() && line.background.is_empty();
        tl.line_kinds = self
            .lines
            .iter()
            .map(|line| {
                if blank(line) {
                    LineKind::End
                } else {
                    LineKind::Words
                }
            })
            .collect();
        tl.set_places(end_ms);
        tl
    }
}

/// Whether a word is short enough to swell letter by letter: at most 12 letters,
/// 4 syllables of Korean or 3 characters of Chinese or Japanese.
fn is_short(text: &str) -> bool {
    let (mut letters, mut characters, mut syllables) = (0, 0, 0);
    for c in text.chars().filter(|c| c.is_alphanumeric()) {
        if matches!(c as u32, 0xAC00..=0xD7A3) {
            syllables += 1;
        } else if crate::text::is_cjk(c) {
            characters += 1;
        } else {
            letters += 1;
        }
    }
    letters + characters + syllables > 0 && letters <= 12 && characters <= 3 && syllables <= 4
}

/// Sweeps line starts and ends to precompute the active line between breakpoints.
fn segments(starts: &[u32], ends: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let live: Vec<usize> = (0..starts.len()).filter(|&i| starts[i] < ends[i]).collect();
    let mut by_start = live.clone();
    by_start.sort_by_key(|&i| starts[i]);
    let mut by_end = live;
    by_end.sort_by_key(|&i| ends[i]);
    let mut points: Vec<u32> = by_start.iter().map(|&i| starts[i]).collect();
    points.extend(by_end.iter().map(|&i| ends[i]).filter(|&e| e != u32::MAX));
    points.sort_unstable();
    points.dedup();

    let (mut seg_starts, mut seg_lines) = (Vec::new(), Vec::new());
    let mut active: BTreeSet<(u32, usize)> = BTreeSet::new();
    let (mut next_start, mut next_end) = (0, 0);
    for &point in &points {
        while next_end < by_end.len() && ends[by_end[next_end]] <= point {
            let i = by_end[next_end];
            active.remove(&(starts[i], i));
            next_end += 1;
        }
        while next_start < by_start.len() && starts[by_start[next_start]] <= point {
            let i = by_start[next_start];
            if ends[i] > point {
                active.insert((starts[i], i));
            }
            next_start += 1;
        }
        let line = active.last().map_or(NO_LINE, |&(_, i)| i as u32);
        if seg_lines.last() != Some(&line) {
            seg_starts.push(point);
            seg_lines.push(line);
        }
    }
    (seg_starts, seg_lines)
}

impl LyricTimeline {
    /// Works out the places from the active lines, and which lines without
    /// text show as dots.
    fn set_places(&mut self, end_ms: Option<u32>) {
        let count = self.segment_starts.len();
        let active = |k: usize| self.segment_lines[k];
        let sung = |k: usize| {
            self.line_kinds
                .get(active(k) as usize)
                .is_some_and(|&kind| kind == LineKind::Words)
        };
        let mut places: Vec<(u32, u32, bool)> = Vec::new();
        let mut put = |from: u32, line: u32, current: bool| {
            if places.last().is_none_or(|&(_, l, c)| (l, c) != (line, current)) {
                places.push((from, line, current));
            }
        };
        let mut dots = Vec::new();
        // The line that was sung last.
        let mut held = NO_LINE;
        let mut k = 0;
        while k < count {
            let start = self.segment_starts[k];
            if sung(k) {
                held = active(k);
                put(start, held, true);
                k += 1;
                continue;
            }
            // A pause: to the next line with words, or to the end of the song.
            let next = (k..count).find(|&k| sung(k));
            // A mark begins in the pause: an empty line that outlasts the one sung over it
            // marks nothing.
            let mark = (k..next.unwrap_or(count))
                .find(|&k| self.line_starts.get(active(k) as usize) == Some(&self.segment_starts[k]));
            let end = next.map(|k| self.segment_starts[k]);
            match (mark, end) {
                (Some(mark), Some(end)) if end - self.segment_starts[mark] >= MARKED_PAUSE_MS => {
                    if mark > k {
                        put(start, held, held != NO_LINE);
                    }
                    put(self.segment_starts[mark], active(mark), true);
                    dots.push(active(mark) as usize);
                }
                _ => {
                    let long = end
                        .or(end_ms)
                        .is_none_or(|end| end.saturating_sub(start) >= LONG_PAUSE_MS);
                    put(start, held, held != NO_LINE && !long);
                }
            }
            k = next.unwrap_or(count);
        }
        for line in dots {
            self.line_kinds[line] = LineKind::Dots;
        }
        self.place_starts = places.iter().map(|p| p.0).collect();
        self.place_lines = places.iter().map(|p| p.1).collect();
        self.place_current = places.iter().map(|p| p.2).collect();
    }

    /// Where the lyrics stay at `t_ms`, following the rules on
    /// [`LyricTimeline`]. Costs one binary search.
    pub fn place(&self, t_ms: u32) -> Place {
        let k = self.place_starts.partition_point(|&s| s <= t_ms);
        let Some(k) = k.checked_sub(1) else {
            return Place::default();
        };
        match (self.place_lines.get(k), self.place_current.get(k)) {
            (Some(&line), Some(&current)) if line != NO_LINE => Place {
                line: Some(line as usize),
                current,
            },
            _ => Place::default(),
        }
    }

    /// True when the timeline has no timed lines.
    pub fn is_empty(&self) -> bool {
        self.segment_starts.is_empty()
    }

    /// The earliest time after `t_ms` at which the cursor's line or word
    /// changes, or the current word finishes (its progress reaches 1).
    ///
    /// Until then only [`Cursor::word_progress`] moves, so a view that draws no
    /// word sweep can sleep until this time instead of drawing every frame, and
    /// one that does sweep knows when the sweep ends. `None` when nothing
    /// changes after `t_ms`. Costs two binary searches, like [`Self::cursor`].
    pub fn next_change(&self, t_ms: u32) -> Option<u32> {
        let k = self.segment_starts.partition_point(|&s| s <= t_ms);
        let mut next = self.segment_starts.get(k).copied();
        let line = match k.checked_sub(1).and_then(|k| self.segment_lines.get(k)) {
            Some(&line) if line != NO_LINE => line as usize,
            _ => return next,
        };
        let (Some(&from), Some(&to)) = (self.word_offsets.get(line), self.word_offsets.get(line + 1)) else {
            return next;
        };
        let (from, to) = (from as usize, to as usize);
        let starts = self.word_starts.get(from..to).unwrap_or_default();
        let w = starts.partition_point(|&s| s <= t_ms);
        if let Some(&start) = starts.get(w) {
            next = Some(next.map_or(start, |n| n.min(start)));
        }
        if let Some(current) = w.checked_sub(1)
            && let Some(&end) = self.word_ends.get(from + current)
            && end > t_ms
            && end != u32::MAX
        {
            next = Some(next.map_or(end, |n| n.min(end)));
        }
        next
    }

    /// The cursor at `t_ms`, following the rules on [`LyricTimeline`].
    pub fn cursor(&self, t_ms: u32) -> Cursor {
        let k = self.segment_starts.partition_point(|&s| s <= t_ms);
        let line = match k.checked_sub(1).and_then(|k| self.segment_lines.get(k)) {
            Some(&line) if line != NO_LINE => line as usize,
            _ => return Cursor::default(),
        };
        let (Some(&from), Some(&to)) = (self.word_offsets.get(line), self.word_offsets.get(line + 1)) else {
            return Cursor {
                line: Some(line),
                ..Cursor::default()
            };
        };
        let (from, to) = (from as usize, to as usize);
        let starts = self.word_starts.get(from..to).unwrap_or_default();
        let Some(word) = starts.partition_point(|&s| s <= t_ms).checked_sub(1) else {
            return Cursor {
                line: Some(line),
                ..Cursor::default()
            };
        };
        let start = starts[word];
        let end = self.word_ends.get(from + word).copied().unwrap_or(start);
        let word_progress = if end <= start {
            1.0
        } else {
            ((t_ms - start) as f32 / (end - start) as f32).clamp(0.0, 1.0)
        };
        Cursor {
            line: Some(line),
            word: Some(word),
            word_progress,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Direction, Format, Timing, Word};

    fn word(start: u32, end: u32) -> Word {
        Word {
            start_ms: start,
            end_ms: end,
            text: "w".into(),
            joins_next: false,
        }
    }

    fn doc(lines: &[(u32, Option<u32>, Vec<Word>)]) -> LyricDoc {
        let mut doc = LyricDoc::empty(Format::Lrc);
        doc.timing = Timing::Word;
        doc.lines = lines
            .iter()
            .enumerate()
            .map(|(i, (start, end, words))| Line {
                id: i as u32,
                start_ms: Some(*start),
                end_ms: *end,
                agent: None,
                text: String::new(),
                words: words.clone(),
                background: Vec::new(),
                direction: Direction::Auto,
            })
            .collect();
        doc
    }

    fn at(tl: &LyricTimeline, t: u32) -> (Option<usize>, Option<usize>) {
        let c = tl.cursor(t);
        (c.line, c.word)
    }

    #[test]
    fn edges() {
        let d = doc(&[
            (1_000, Some(2_000), vec![word(1_000, 1_400), word(1_500, 2_000)]),
            (3_000, Some(4_000), vec![]),
            (4_000, Some(5_000), vec![word(4_200, 4_200)]),
        ]);
        let tl = d.timeline();
        assert_eq!(at(&tl, 0), (None, None), "before the first line");
        assert_eq!(at(&tl, 999), (None, None));
        assert_eq!(at(&tl, 1_000), (Some(0), Some(0)), "exactly at the start");
        assert_eq!(
            at(&tl, 1_450),
            (Some(0), Some(0)),
            "between words: the last started word"
        );
        assert_eq!(tl.cursor(1_450).word_progress, 1.0);
        assert_eq!(at(&tl, 2_000), (None, None), "a gap between lines");
        assert_eq!(at(&tl, 3_500), (Some(1), None), "a line without words");
        assert_eq!(
            at(&tl, 4_000),
            (Some(2), None),
            "contiguous lines hand over at the boundary"
        );
        assert_eq!(tl.cursor(4_200).word_progress, 1.0, "zero-length word");
        assert_eq!(at(&tl, 5_000), (None, None), "after the last line ends");
        assert_eq!(at(&tl, u32::MAX), (None, None));
    }

    #[test]
    fn long_notes_are_words_held_and_short() {
        let sung = |text: &str, ms: u32| Word {
            start_ms: 1_000,
            end_ms: 1_000 + ms,
            text: text.into(),
            joins_next: false,
        };
        let held = |text: &str, ms: u32| {
            let tl = doc(&[(1_000, None, vec![sung(text, ms)])]).timeline();
            assert_eq!(tl.word_held.len(), tl.word_starts.len());
            tl.word_held[0]
        };
        assert!(held("love", 900) && !held("love", 899));
        assert!(held("remembering,", 2_000) && !held("internationally", 2_000));
        assert!(held("爱", 1_500) && held("夜の歌", 1_500) && !held("走在纸灯", 1_500));
        assert!(held("사랑해요", 1_500) && !held("사랑했었어요", 1_500));
        assert!(!held("…", 5_000), "nothing to swell");
    }

    #[test]
    fn progress_inside_a_word() {
        let tl = doc(&[(0, None, vec![word(1_000, 2_000)])]).timeline();
        assert_eq!(tl.cursor(1_000).word_progress, 0.0);
        assert_eq!(tl.cursor(1_250).word_progress, 0.25);
        assert_eq!(tl.cursor(1_999).word_progress, 0.999);
        assert_eq!(tl.cursor(9_000).word_progress, 1.0);
        assert_eq!(
            tl.cursor(500),
            Cursor {
                line: Some(0),
                word: None,
                word_progress: 0.0
            }
        );
        assert_eq!(
            at(&tl, u32::MAX - 1),
            (Some(0), Some(0)),
            "an open last line stays active"
        );
    }

    #[test]
    fn overlapping_lines_fall_back_to_the_earlier_one() {
        let tl = doc(&[
            (0, Some(10_000), vec![]),
            (2_000, Some(4_000), vec![]),
            (2_000, Some(3_000), vec![]),
        ])
        .timeline();
        assert_eq!(at(&tl, 1_000).0, Some(0));
        assert_eq!(at(&tl, 2_000).0, Some(2), "equal starts: the later line");
        assert_eq!(at(&tl, 3_000).0, Some(1));
        assert_eq!(at(&tl, 4_000).0, Some(0));
        assert_eq!(at(&tl, 10_000).0, None);
        assert_eq!(tl.segment_starts, [0, 2_000, 3_000, 4_000, 10_000]);
        assert_eq!(tl.segment_lines, [0, 2, 1, 0, NO_LINE]);
    }

    /// Lines by start, end and text, in a song that ends at `end`.
    fn lines(rows: &[(u32, u32, &str)], end: Option<u32>) -> LyricTimeline {
        let mut d = doc(&rows
            .iter()
            .map(|&(start, end, _)| (start, Some(end), vec![]))
            .collect::<Vec<_>>());
        for (line, (_, _, text)) in d.lines.iter_mut().zip(rows) {
            line.text = (*text).into();
        }
        d.timeline_until(end)
    }

    fn place(tl: &LyricTimeline, t: u32) -> (Option<usize>, bool) {
        let p = tl.place(t);
        (p.line, p.current)
    }

    #[test]
    fn a_line_stays_current_until_the_next_begins() {
        let tl = lines(
            &[
                (1_000, 4_000, "one"),
                (5_500, 9_000, "two"),
                (9_000, 12_000, "three"),
            ],
            None,
        );
        assert_eq!(place(&tl, 999), (None, false), "before the first line");
        assert_eq!(place(&tl, 1_000), (Some(0), true));
        assert_eq!(tl.cursor(4_500).line, None, "nothing is being sung");
        assert_eq!(place(&tl, 4_000), (Some(0), true));
        assert_eq!(place(&tl, 5_499), (Some(0), true));
        assert_eq!(place(&tl, 5_500), (Some(1), true));
        assert_eq!(place(&tl, 9_000), (Some(2), true), "lines that meet");
    }

    #[test]
    fn a_long_pause_dims_the_line_sung_last() {
        let pause = |next| lines(&[(1_000, 4_000, "one"), (next, next + 3_000, "two")], None);
        assert_eq!(place(&pause(11_999), 4_000), (Some(0), true), "just under 8 s");
        let long = pause(12_000);
        assert_eq!(place(&long, 3_999), (Some(0), true));
        assert_eq!(place(&long, 4_000), (Some(0), false), "as soon as it is sung");
        assert_eq!(place(&long, 11_999), (Some(0), false), "the lyrics stay at it");
        assert_eq!(place(&long, 12_000), (Some(1), true));
    }

    #[test]
    fn a_marked_pause_shows_dots() {
        let marked = |next| {
            lines(
                &[
                    (1_000, 4_000, "one"),
                    (5_000, next, ""),
                    (next, next + 3_000, "two"),
                ],
                None,
            )
        };
        let short = marked(8_999);
        assert_eq!(
            short.line_kinds,
            [LineKind::Words, LineKind::End, LineKind::Words]
        );
        assert_eq!(place(&short, 6_000), (Some(0), true), "a line's end is not shown");
        let long = marked(9_000);
        assert_eq!(
            long.line_kinds,
            [LineKind::Words, LineKind::Dots, LineKind::Words]
        );
        assert_eq!(place(&long, 4_500), (Some(0), true), "up to the mark");
        assert_eq!(place(&long, 5_000), (Some(1), true));
        assert_eq!(place(&long, 9_000), (Some(2), true));
        // An intro the lyrics mark.
        let intro = lines(&[(0, 15_000, ""), (15_000, 18_000, "one")], None);
        assert_eq!(place(&intro, 0), (Some(0), true));
        assert_eq!(intro.line_kinds[0], LineKind::Dots);
    }

    #[test]
    fn an_empty_line_marks_only_the_pause_it_begins_in() {
        // It has no end, so it is the active line again after "two".
        let mut d = doc(&[
            (0, Some(1_000), vec![]),
            (5_000, None, vec![]),
            (6_000, Some(7_000), vec![]),
            (12_000, Some(13_000), vec![]),
        ]);
        for (line, text) in d.lines.iter_mut().zip(["one", "", "two", "three"]) {
            line.text = text.into();
        }
        let tl = d.timeline();
        assert_eq!(tl.cursor(8_000).line, Some(1));
        assert_eq!(tl.line_kinds[1], LineKind::End);
        assert_eq!(place(&tl, 8_000), (Some(2), true));
    }

    #[test]
    fn the_songs_end_closes_the_last_pause() {
        let rows = [(1_000, 4_000, "one"), (4_000, 200_000, "")];
        assert_eq!(place(&lines(&rows, Some(11_999)), 5_000), (Some(0), true));
        assert_eq!(place(&lines(&rows, Some(12_000)), 5_000), (Some(0), false));
        assert_eq!(place(&lines(&rows, None), 5_000), (Some(0), false), "not known");
        assert_eq!(
            lines(&rows, Some(60_000)).line_kinds,
            [LineKind::Words, LineKind::End],
            "no dots: they say that more comes"
        );
    }

    #[test]
    fn background_vocals_alone_are_words() {
        let mut d = doc(&[(0, Some(1_000), vec![]), (1_000, Some(2_000), vec![])]);
        d.lines[0].background = vec![word(0, 500)];
        assert_eq!(d.timeline().line_kinds, [LineKind::Words, LineKind::End]);
    }

    #[test]
    fn unsynced_documents_have_no_cursor() {
        let mut d = doc(&[(0, None, vec![])]);
        d.timing = Timing::Unsynced;
        let tl = d.timeline();
        assert!(tl.is_empty());
        assert_eq!(tl.cursor(5), Cursor::default());
        assert_eq!(tl.place(5), Place::default());
        assert!(tl.line_kinds.is_empty());
    }

    #[test]
    fn inconsistent_arrays_do_not_panic() {
        let tl = LyricTimeline {
            segment_starts: vec![0],
            segment_lines: vec![3],
            ..LyricTimeline::default()
        };
        assert_eq!(tl.cursor(10).line, Some(3));
    }
}
