//! The words of the line being sung (ADR-0059 §3; docs/ui.md, "The lyrics' menu, and
//! words one by one"): how they light, how far each has gone up, and how the letters of a
//! long note swell. All of it follows from the time alone, so a seek finds every word where
//! it belongs. How far and how fast is `logic::motion`'s to say, when each word is sung the
//! core's.

use jf_core::{Cursor, LyricTimeline, Settings};

use crate::logic::motion::{self, Movement};

/// How the words of the line being sung light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// All at once, when the line begins.
    Line,
    /// Each word at once, when it begins.
    Word,
    /// Each word from its start to its end.
    Fill,
}

/// What the words of the line being sung do: what the person chose, as far as the app
/// moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effects {
    pub light: Light,
    /// A word goes up as it begins (Words Rise).
    rise: Option<motion::Words>,
    /// A word that is held swells (Long Notes Grow).
    grow: Option<motion::Words>,
}

impl Default for Effects {
    fn default() -> Self {
        Effects {
            light: Light::Line,
            rise: None,
            grow: None,
        }
    }
}

/// When a word is sung, in ms from the song's start.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WordTime {
    pub start: u32,
    pub end: u32,
    /// It is a long note.
    pub held: bool,
}

/// When the words of line `index` are sung.
pub fn times(timeline: &LyricTimeline, index: usize) -> Vec<WordTime> {
    let bound = |i: usize| timeline.word_offsets.get(i).map_or(0, |at| *at as usize);
    (bound(index)..bound(index + 1))
        .filter_map(|word| {
            Some(WordTime {
                start: *timeline.word_starts.get(word)?,
                end: *timeline.word_ends.get(word)?,
                held: timeline.word_held.get(word).copied().unwrap_or(false),
            })
        })
        .collect()
}

impl WordTime {
    fn since(&self, ms: f64) -> f64 {
        ms - f64::from(self.start)
    }

    fn length(&self) -> f64 {
        f64::from(self.end.saturating_sub(self.start))
    }
}

impl Effects {
    /// With less movement asked for the whole line lights, as it does with Word by Word
    /// off; with none a word lights as it begins; Calm only fills.
    pub fn of(settings: &Settings, m: Movement) -> Effects {
        let light = match m {
            _ if !settings.word_by_word => Light::Line,
            Movement::Fades => Light::Line,
            Movement::None => Light::Word,
            Movement::Calm | Movement::Lively => Light::Fill,
        };
        let moves = motion::words(m).filter(|_| light == Light::Fill);
        Effects {
            light,
            rise: moves.filter(|_| settings.word_rise),
            grow: moves.filter(|_| settings.word_grow),
        }
    }

    /// What of line `index`, the current one, is lit while the song is at `cursor`: all
    /// of its `words` before the one named, and that one as far as it says.
    pub fn lit(&self, cursor: &Cursor, index: usize, words: usize) -> Option<(usize, f32)> {
        let (word, progress) = if cursor.line == Some(index) {
            (cursor.word?, cursor.word_progress)
        } else {
            // In the pause after the line every word of it stays lit.
            (words.checked_sub(1)?, 1.0)
        };
        match self.light {
            Light::Line => None,
            Light::Word => Some((word, 1.0)),
            Light::Fill => Some((word, progress)),
        }
    }

    /// Whether a word of line `index` is filling at `cursor`.
    pub fn fills(&self, cursor: &Cursor, index: usize, words: &[WordTime]) -> bool {
        let sung = cursor.word.filter(|_| cursor.line == Some(index));
        self.light == Light::Fill
            && cursor.word_progress < 1.0
            && sung
                .and_then(|word| words.get(word))
                .is_some_and(|word| word.end > word.start)
    }

    /// Whether any of `words` ever moves: the line is drawn word by word then.
    pub fn move_any(&self, words: &[WordTime]) -> bool {
        !words.is_empty() && (self.rise.is_some() || words.iter().any(|w| self.swells(w)))
    }

    /// Whether one of `words` is on its way at `ms`.
    pub fn moving(&self, words: &[WordTime], ms: f64) -> bool {
        words.iter().any(|word| {
            let since = word.since(ms);
            let rises = self.rise.is_some_and(|w| since < w.rise_ms(word.length()));
            (rises && since >= 0.0) || self.swelling(word, ms)
        })
    }

    /// How far up `word` is at `ms`, as a share of the text's size.
    pub fn risen(&self, word: &WordTime, ms: f64) -> f64 {
        self.rise.map_or(0.0, |w| w.risen(word.since(ms), word.length()))
    }

    /// Whether `word` swells while it is sung.
    pub fn swells(&self, word: &WordTime) -> bool {
        word.held && self.grow.is_some()
    }

    /// Whether it does so at `ms`.
    pub fn swelling(&self, word: &WordTime, ms: f64) -> bool {
        self.swells(word) && (0.0..word.length()).contains(&word.since(ms))
    }

    /// How large letter `letter` of `word`, which has `letters`, is at `ms`.
    pub fn swell(&self, word: &WordTime, letter: usize, letters: usize, ms: f64) -> f64 {
        self.grow
            .filter(|_| word.held)
            .map_or(1.0, |w| w.swell(word.since(ms), word.length(), letter, letters))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORD: WordTime = WordTime {
        start: 1_000,
        end: 1_500,
        held: false,
    };
    const NOTE: WordTime = WordTime {
        start: 2_000,
        end: 4_000,
        held: true,
    };

    fn lively() -> Effects {
        Effects::of(&Settings::default(), Movement::Lively)
    }

    #[test]
    fn what_the_words_do_follows_the_setting_and_how_much_moves() {
        let on = Settings::default();
        assert!(on.word_by_word && on.word_rise && on.word_grow);
        let light = |s: &Settings, m| Effects::of(s, m).light;
        assert_eq!(light(&on, Movement::Lively), Light::Fill);
        assert_eq!(light(&on, Movement::Calm), Light::Fill);
        assert_eq!(light(&on, Movement::Fades), Light::Line);
        assert_eq!(light(&on, Movement::None), Light::Word);
        // Only Lively moves a word.
        assert!(lively().move_any(&[WORD]));
        for m in [Movement::Calm, Movement::Fades, Movement::None] {
            assert!(!Effects::of(&on, m).move_any(&[WORD, NOTE]), "{m:?}");
        }
        let off = Settings {
            word_by_word: false,
            ..Settings::default()
        };
        for m in [Movement::Lively, Movement::Calm, Movement::Fades, Movement::None] {
            assert_eq!(Effects::of(&off, m), Effects::default(), "{m:?}");
        }
        let level = Settings {
            word_rise: false,
            ..Settings::default()
        };
        let grows = Effects::of(&level, Movement::Lively);
        assert!(!grows.move_any(&[WORD]), "only a long note moves then");
        assert!(grows.move_any(&[WORD, NOTE]));
        assert!(!lively().move_any(&[]), "a line without the words' times");
    }

    #[test]
    fn what_is_lit_follows_the_song() {
        let effects = |m| Effects::of(&Settings::default(), m);
        let at = |line, word, word_progress| Cursor {
            line,
            word,
            word_progress,
        };
        let sung = at(Some(4), Some(1), 0.25);
        assert_eq!(effects(Movement::Lively).lit(&sung, 4, 3), Some((1, 0.25)));
        // Without any movement a word lights when it begins.
        assert_eq!(effects(Movement::None).lit(&sung, 4, 3), Some((1, 1.0)));
        assert_eq!(effects(Movement::Fades).lit(&sung, 4, 3), None);
        // Before its first word, and in the pause after the line.
        let (before, after) = (at(Some(4), None, 0.0), at(None, None, 0.0));
        assert_eq!(lively().lit(&before, 4, 3), None);
        assert_eq!(lively().lit(&after, 4, 3), Some((2, 1.0)));
        assert_eq!(lively().lit(&after, 4, 0), None);
    }

    #[test]
    fn frames_are_drawn_only_while_a_word_fills() {
        let words = [WORD, NOTE, WordTime { end: 2_000, ..NOTE }];
        let fills = |m, line, word, word_progress| {
            let cursor = Cursor {
                line,
                word,
                word_progress,
            };
            Effects::of(&Settings::default(), m).fills(&cursor, 4, &words)
        };
        assert!(fills(Movement::Lively, Some(4), Some(0), 0.5));
        assert!(fills(Movement::Calm, Some(4), Some(0), 0.0));
        assert!(!fills(Movement::None, Some(4), Some(0), 0.5));
        assert!(!fills(Movement::Lively, Some(4), Some(0), 1.0), "it is sung");
        assert!(
            !fills(Movement::Lively, Some(4), Some(2), 0.0),
            "it takes no time"
        );
        assert!(!fills(Movement::Lively, Some(3), Some(0), 0.5), "another line's");
        assert!(!fills(Movement::Lively, None, None, 0.0));
    }

    #[test]
    fn a_word_goes_up_as_it_begins_and_stays_there() {
        let e = lively();
        assert_eq!(e.risen(&WORD, 999.0), 0.0);
        assert_eq!(e.risen(&WORD, 1_000.0), 0.0);
        let middle = e.risen(&WORD, 1_200.0);
        assert!(middle > 0.0 && middle < 0.06, "{middle}");
        assert!((e.risen(&WORD, 1_500.0) - 0.06).abs() < 1e-9);
        assert!((e.risen(&WORD, 60_000.0) - 0.06).abs() < 1e-9);
        // A short word takes 300 ms, also after it is sung.
        let short = WordTime { end: 1_080, ..WORD };
        assert!(e.risen(&short, 1_080.0) < 0.06);
        assert!((e.risen(&short, 1_300.0) - 0.06).abs() < 1e-9);
        assert!(e.moving(&[short], 1_200.0));
        assert!(!e.moving(&[short], 1_300.0));
        assert!(!e.moving(&[short], 900.0), "nothing before it begins");
    }

    #[test]
    fn the_letters_of_a_long_note_swell_one_after_another() {
        let e = lively();
        let at = |letter, ms| e.swell(&NOTE, letter, 4, ms);
        for letter in 0..4 {
            assert_eq!(at(letter, 2_000.0), 1.0);
            assert!((at(letter, 4_000.0) - 1.0).abs() < 1e-9);
        }
        // The first is largest first, the last one last.
        assert!((at(0, 2_500.0) - 1.08).abs() < 1e-9);
        assert!((at(3, 3_500.0) - 1.08).abs() < 1e-9);
        assert!(at(0, 2_500.0) > at(1, 2_500.0) && at(1, 2_500.0) > at(2, 2_500.0));
        // One letter takes the whole note.
        assert!((e.swell(&NOTE, 0, 1, 3_000.0) - 1.08).abs() < 1e-9);
        // A word that is not held keeps its size.
        assert_eq!(e.swell(&WORD, 0, 4, 1_250.0), 1.0);
        assert!(e.moving(&[NOTE], 3_900.0));
    }

    #[test]
    fn the_times_are_the_lines_own() {
        let timeline = LyricTimeline {
            word_offsets: vec![0, 2, 2, 3],
            word_starts: vec![0, 500, 9_000],
            word_ends: vec![400, 1_000, 11_000],
            word_held: vec![false, false, true],
            ..LyricTimeline::default()
        };
        let word = |start, end, held| WordTime { start, end, held };
        assert_eq!(
            times(&timeline, 0),
            [word(0, 400, false), word(500, 1_000, false)]
        );
        assert!(times(&timeline, 1).is_empty());
        assert_eq!(times(&timeline, 2), [word(9_000, 11_000, true)]);
        assert!(times(&timeline, 3).is_empty());
    }
}
