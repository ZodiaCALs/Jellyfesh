//! Words for lines that only have times of their own (ADR-0059 §4).
//!
//! Most synced lyrics say when a line begins and nothing about its words. For
//! people who want every line to light word by word, [`LyricDoc::with_estimated_words`]
//! spreads a line's words over it: each gets a share by how much there is to
//! sing in it, never slower than [`SLOWEST_MS`] a syllable, so that a line with a
//! pause after it is not stretched over the pause. It is a guess and is never
//! kept: views show it, and everything else goes on with the document as it came.

use crate::model::{Line, LyricDoc, Timing, Word};
use crate::text::is_cjk;

/// The slowest an estimated syllable is sung.
pub const SLOWEST_MS: u32 = 520;
/// What a line that never ends counts as.
const OPEN_LINE_MS: u32 = 5_000;
/// The share of a line its words fill; the rest is the breath before the next.
const SUNG_SHARE: f32 = 0.94;

/// A word being cut out of a line: its text, how much there is to sing in it,
/// and whether the next one follows without a space.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    text: String,
    weight: f32,
    joins_next: bool,
}

impl LyricDoc {
    /// This document with words in the lines that have none, or `None` when it
    /// needs none: unsynced, or with words' times already.
    pub fn with_estimated_words(&self) -> Option<LyricDoc> {
        if self.timing != Timing::Line {
            return None;
        }
        let mut doc = self.clone();
        let japanese = is_japanese(self);
        for line in &mut doc.lines {
            line.words = words(line, japanese);
        }
        doc.timing = Timing::Word;
        Some(doc)
    }
}

/// Whether the document is Japanese: it says so, or a line has kana.
fn is_japanese(doc: &LyricDoc) -> bool {
    let kana = |c: char| matches!(c as u32, 0x3041..=0x30FF | 0xFF66..=0xFF9F);
    match doc.language.as_deref() {
        Some(language) => language.starts_with("ja"),
        None => doc.lines.iter().any(|line| line.text.chars().any(kana)),
    }
}

fn words(line: &Line, japanese: bool) -> Vec<Word> {
    let Some(start) = line.start_ms else {
        return Vec::new();
    };
    let pieces = pieces(&line.text, japanese);
    let weight: f32 = pieces.iter().map(|p| p.weight).sum();
    if weight <= 0.0 {
        return Vec::new();
    }
    let length = line.end_ms.map_or(OPEN_LINE_MS, |end| end.saturating_sub(start));
    let sung = (length as f32 * SUNG_SHARE).min(weight * SLOWEST_MS as f32);
    let at = |weight_before: f32| start.saturating_add((sung * weight_before / weight).round() as u32);
    let mut before = 0.0;
    pieces
        .into_iter()
        .map(|piece| {
            let start_ms = at(before);
            before += piece.weight;
            Word {
                start_ms,
                end_ms: at(before),
                text: piece.text,
                joins_next: piece.joins_next,
            }
        })
        .collect()
}

/// Cuts `text` into words: at spaces, and between the characters of Chinese and
/// Japanese. What cannot be sung (punctuation, signs, further white space) stays
/// with the word before it; what opens a word, or stands before the first, with
/// the one after. The words are the text again when a space follows each that
/// doesn't join the next.
fn pieces(text: &str, japanese: bool) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    // A space came after the last word.
    let mut apart = false;
    // What waits for the next word: opening signs, and signs after a space.
    let mut waiting = String::new();
    for c in text.chars() {
        if c == ' ' {
            match pieces.last_mut() {
                // A sign alone between two spaces belongs to the word before.
                Some(last) if !waiting.is_empty() => {
                    if apart {
                        last.text.push(' ');
                    }
                    last.text.push_str(&waiting);
                    waiting.clear();
                }
                Some(last) if apart => last.text.push(' '),
                Some(_) => {}
                None => waiting.push(' '),
            }
            apart = true;
        } else if !c.is_alphanumeric() {
            match pieces.last_mut() {
                Some(last) if !apart && waiting.is_empty() && !opens(c) => last.text.push(c),
                _ => waiting.push(c),
            }
        } else {
            let more = !apart && waiting.is_empty() && !is_character(c);
            match pieces.last_mut() {
                Some(last) if more && !last.is_character() => last.text.push(c),
                last => {
                    if let Some(last) = last {
                        last.joins_next = !apart;
                    }
                    let mut text = std::mem::take(&mut waiting);
                    text.push(c);
                    pieces.push(Piece {
                        text,
                        weight: 0.0,
                        joins_next: false,
                    });
                }
            }
            apart = false;
        }
    }
    if let Some(last) = pieces.last_mut() {
        if apart && !waiting.is_empty() {
            last.text.push(' ');
        }
        last.text.push_str(&waiting);
    }
    for piece in &mut pieces {
        piece.weight = weight(&piece.text, japanese);
    }
    pieces
}

/// Whether `c` belongs to the word after it.
fn opens(c: char) -> bool {
    matches!(
        c,
        '(' | '['
            | '{'
            | '<'
            | '“'
            | '‘'
            | '«'
            | '¿'
            | '¡'
            | '（'
            | '［'
            | '｛'
            | '「'
            | '『'
            | '《'
            | '〈'
            | '【'
            | '〔'
    )
}

/// Whether `c` is a word of its own: a character of Chinese or Japanese.
fn is_character(c: char) -> bool {
    is_cjk(c) && !is_hangul(c)
}

impl Piece {
    /// Whether it is one character of Chinese or Japanese, which takes no more letters.
    fn is_character(&self) -> bool {
        self.text
            .chars()
            .rev()
            .find(|c| c.is_alphanumeric())
            .is_some_and(is_character)
    }
}

fn is_hangul(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF)
}

/// How much there is to sing in `text`, in syllables: a character of Chinese or
/// Korean each, half as much again for one of Japanese (most are read with two),
/// a kana each but the small ones, and in other scripts each run of vowels; a digit is
/// one. A pause after a comma or a full stop counts a little.
fn weight(text: &str, japanese: bool) -> f32 {
    let mut weight = 0.0;
    let mut in_vowels = false;
    let mut letters = false;
    let mut counted = 0.0;
    for c in text.chars() {
        let vowel = is_vowel(c);
        match c {
            'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'ゃ' | 'ゅ' | 'ょ' | 'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ'
            | 'ャ' | 'ュ' | 'ョ' => {
                weight += 0.3;
            }
            'っ' | 'ッ' | 'ー' | 'ん' | 'ン' => weight += 0.7,
            _ if is_hangul(c) => weight += 1.0,
            _ if is_cjk(c) => {
                let kana = matches!(c as u32, 0x3041..=0x30FF | 0xFF66..=0xFF9F);
                weight += if japanese && !kana { 1.5 } else { 1.0 };
            }
            _ if c.is_numeric() => weight += 1.0,
            _ if c.is_alphabetic() => {
                letters = true;
                if vowel && !in_vowels {
                    counted += 1.0;
                }
            }
            ',' | '，' | '、' | ';' | '；' => weight += 0.25,
            '.' | '。' | '!' | '！' | '?' | '？' | '…' => weight += 0.4,
            _ => {}
        }
        in_vowels = vowel;
    }
    if letters {
        // A word without a vowel ("hmm") is still sung; one with an English silent e at its end has one less.
        let silent = counted > 1.0
            && text.is_ascii()
            && text.trim_end_matches(|c: char| !c.is_alphabetic()).ends_with('e');
        let sung: f32 = if silent { counted - 1.0 } else { counted };
        weight += sung.max(1.0);
    }
    weight
}

fn is_vowel(c: char) -> bool {
    let base = c.to_lowercase().next().unwrap_or(c);
    matches!(
        base,
        'a' | 'e' | 'i' | 'o' | 'u' | 'y'
            | 'à'..='æ' | 'è'..='ï' | 'ò'..='ö' | 'ø' | 'ù'..='ý' | 'ÿ' | 'ā' | 'ă' | 'ą' | 'ē' | 'ė' | 'ę' | 'ě' | 'ī' | 'į' | 'ı' | 'ō' | 'ő' | 'œ'
            | 'ū' | 'ů' | 'ű' | 'ų' | 'ơ' | 'ư'
            | 'ạ'..='ỹ'
            | 'а' | 'е' | 'ё' | 'и' | 'о' | 'у' | 'ы' | 'э' | 'ю' | 'я' | 'і' | 'ї' | 'є'
            | 'α' | 'ε' | 'η' | 'ι' | 'ο' | 'υ' | 'ω' | 'ά' | 'έ' | 'ή' | 'ί' | 'ό' | 'ύ' | 'ώ'
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Format, parse_lrc};

    fn cut(text: &str) -> Vec<String> {
        pieces(text, false).into_iter().map(|p| p.text).collect()
    }

    fn joined(words: &[Word]) -> String {
        let mut text = String::new();
        for (i, word) in words.iter().enumerate() {
            text.push_str(&word.text);
            if !word.joins_next && i + 1 < words.len() {
                text.push(' ');
            }
        }
        text
    }

    #[test]
    fn a_line_is_cut_into_words_and_characters() {
        assert_eq!(
            cut("Walking under paper lanterns"),
            ["Walking", "under", "paper", "lanterns"]
        );
        assert_eq!(cut("走在，纸灯笼下。"), ["走", "在，", "纸", "灯", "笼", "下。"]);
        assert_eq!(cut("“Oh, love”"), ["“Oh,", "love”"]);
        assert_eq!(cut("I love 東京 tonight"), ["I", "love", "東", "京", "tonight"]);
        assert_eq!(cut("東京tonight"), ["東", "京", "tonight"]);
        assert_eq!(cut("사랑해 너를"), ["사랑해", "너를"]);
        assert_eq!(cut("don't stop-motion"), ["don't", "stop-motion"]);
        assert!(cut("…").is_empty() && cut("").is_empty() && cut("♪ ♪").is_empty());
    }

    /// The views draw a line from its words: put together they are the line's text, whatever is in it.
    #[test]
    fn the_words_are_the_text_again() {
        for text in [
            "Walking under paper lanterns",
            "君の\u{3000}名前を 呼んだ",
            "oh - oh - yeah",
            "two  spaces",
            "(走在) 纸灯笼下…",
            "¿Dónde estás?",
            "- Hello -",
            "a \u{3000} b",
        ] {
            let words = words(
                &Line {
                    id: 0,
                    start_ms: Some(0),
                    end_ms: Some(4_000),
                    agent: None,
                    text: text.into(),
                    words: Vec::new(),
                    background: Vec::new(),
                    direction: crate::Direction::Auto,
                },
                false,
            );
            assert_eq!(joined(&words), text, "{words:?}");
        }
    }

    #[test]
    fn longer_words_take_longer_and_nothing_overlaps() {
        let doc = parse_lrc("[00:10.00]I remember everything\n[00:12.00]you said\n[00:20.00]").unwrap();
        let made = doc.with_estimated_words().unwrap();
        assert_eq!(made.timing, Timing::Word);
        let words = &made.lines[0].words;
        assert_eq!(words[0].start_ms, 10_000);
        assert!(words.windows(2).all(|w| w[0].end_ms == w[1].start_ms));
        let length = |i: usize| words[i].end_ms - words[i].start_ms;
        assert!(length(1) > 2 * length(0) && length(2) > 2 * length(0));
        assert!(words[2].end_ms < 12_000, "a breath before the next line");
        // Two syllables in a line of eight seconds: sung at the slowest pace, not stretched.
        let said = &made.lines[1].words;
        assert_eq!(said.last().unwrap().end_ms, 12_000 + 2 * SLOWEST_MS);
    }

    #[test]
    fn syllables_by_script() {
        let of = |text: &str| weight(text, false);
        assert_eq!(
            (of("everything"), of("love"), of("hmm"), of("the")),
            (4.0, 1.0, 1.0, 1.0)
        );
        assert_eq!((of("走"), of("사랑해"), of("42")), (1.0, 3.0, 2.0));
        assert_eq!(weight("東", true), 1.5);
        assert!(weight("きょ", true) < weight("きよ", true));
        assert!(of("love,") > of("love"));
    }

    #[test]
    fn only_lines_with_times_of_their_own_are_estimated() {
        assert!(LyricDoc::empty(Format::Plain).with_estimated_words().is_none());
        let timed = crate::parse_lrc("[00:01.00]<00:01.00>one <00:02.00>two").unwrap();
        assert_eq!(timed.timing, Timing::Word);
        assert!(timed.with_estimated_words().is_none());
        // An instrumental mark stays without words, and the source stays as it was.
        let doc = crate::parse_lrc("[00:01.00]one\n[00:03.00]\n[00:09.00]two").unwrap();
        let made = doc.with_estimated_words().unwrap();
        assert!(made.lines[1].words.is_empty() && !made.lines[2].words.is_empty());
        assert!(doc.lines.iter().all(|line| line.words.is_empty()));
    }
}
