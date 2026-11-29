//! SentencePiece unigram tokenization, as XLM-RoBERTa's tokenizer does it.
//!
//! * **Normalisation:** NFKC; control characters dropped; runs of white
//!   space become one space; the ends trimmed. (SentencePiece's `nmt_nfkc`
//!   tables differ from plain NFKC only for rare characters.)
//! * **Words:** the text is split at spaces and each word gets the `▁`
//!   (U+2581) that stands for the space before it.
//! * **Pieces:** the segmentation of each word with the highest total score
//!   (Viterbi). A character no piece covers becomes the unknown token, with
//!   the lowest score minus 10; consecutive unknowns become one.
//! * **Special tokens** never match text. A text becomes `<s>`, its pieces,
//!   `</s>`, cut to the model's longest input.

use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use crate::TextError;

/// The piece that marks a space.
const SPACE: char = '\u{2581}';
/// How much less likely an unknown character is than the rarest piece.
const UNKNOWN_PENALTY: f32 = 10.0;

/// A unigram tokenizer: its pieces, their scores and its special tokens.
#[derive(Debug, Clone)]
pub struct Tokenizer {
    lookup: HashMap<Box<str>, u32>,
    scores: Vec<f32>,
    /// The longest piece, in characters.
    max_chars: usize,
    unknown_score: f32,
    unk: u32,
    bos: u32,
    eos: u32,
}

impl Tokenizer {
    /// A tokenizer for `pieces` (by id) with their `scores`. `special` lists
    /// ids that never match text; `unk`, `bos` and `eos` are the unknown,
    /// start and end tokens.
    pub fn new(
        pieces: &[String],
        scores: &[f32],
        special: &[u32],
        unk: u32,
        bos: u32,
        eos: u32,
    ) -> Result<Tokenizer, TextError> {
        let n = pieces.len();
        if n == 0 || scores.len() != n || [unk, bos, eos].iter().any(|&id| id as usize >= n) {
            return Err(TextError::format(
                "the tokenizer's pieces, scores or special ids do not fit",
            ));
        }
        if scores.iter().any(|s| !s.is_finite()) {
            return Err(TextError::format("a tokenizer score is not a number"));
        }
        let mut lookup = HashMap::with_capacity(n);
        let mut max_chars = 1;
        for (id, piece) in pieces.iter().enumerate() {
            let id = id as u32;
            if piece.is_empty() || special.contains(&id) || id == unk || id == bos || id == eos {
                continue;
            }
            max_chars = max_chars.max(piece.chars().count());
            // The first of two equal pieces wins, as in SentencePiece.
            lookup.entry(piece.as_str().into()).or_insert(id);
        }
        let lowest = scores.iter().copied().fold(f32::INFINITY, f32::min);
        Ok(Tokenizer {
            lookup,
            scores: scores.to_vec(),
            max_chars,
            unknown_score: lowest - UNKNOWN_PENALTY,
            unk,
            bos,
            eos,
        })
    }

    /// The token ids of `text`: `<s>`, its pieces and `</s>`, at most
    /// `max_tokens` of them (at least the two special tokens).
    pub fn encode(&self, text: &str, max_tokens: usize) -> Vec<u32> {
        let limit = max_tokens.max(2) - 1;
        let mut ids = vec![self.bos];
        'words: for word in normalize(text).split(' ') {
            if word.is_empty() {
                continue;
            }
            let word = format!("{SPACE}{word}");
            for id in self.segment(&word) {
                if ids.len() >= limit {
                    break 'words;
                }
                ids.push(id);
            }
        }
        ids.push(self.eos);
        ids
    }

    /// The best segmentation of one word.
    fn segment(&self, word: &str) -> Vec<u32> {
        let bounds: Vec<usize> = word
            .char_indices()
            .map(|(i, _)| i)
            .chain(std::iter::once(word.len()))
            .collect();
        let n = bounds.len() - 1;
        // For each position: the best score so far, where its last piece
        // starts and which piece it is.
        let mut best: Vec<(f64, usize, u32)> = vec![(f64::NEG_INFINITY, 0, 0); n + 1];
        best[0].0 = 0.0;
        for i in 0..n {
            let base = best[i].0;
            if base == f64::NEG_INFINITY {
                continue;
            }
            let mut covered = false;
            for len in 1..=self.max_chars.min(n - i) {
                let Some(&id) = self.lookup.get(&word[bounds[i]..bounds[i + len]]) else {
                    continue;
                };
                covered |= len == 1;
                let score = base + f64::from(self.scores[id as usize]);
                if score > best[i + len].0 {
                    best[i + len] = (score, i, id);
                }
            }
            if !covered {
                let score = base + f64::from(self.unknown_score);
                if score > best[i + 1].0 {
                    best[i + 1] = (score, i, self.unk);
                }
            }
        }
        let mut out = Vec::new();
        let mut at = n;
        while at > 0 {
            let (_, start, id) = best[at];
            out.push(id);
            at = start;
        }
        out.reverse();
        out.dedup_by(|a, b| *a == self.unk && *b == self.unk);
        out
    }
}

/// NFKC, control characters dropped, white space collapsed and trimmed.
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.nfkc() {
        if c.is_whitespace() {
            space = true;
        } else if !c.is_control() {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small vocabulary: ids 0–3 are `<s>`, `<pad>`, `</s>`, `<unk>`.
    pub(crate) fn sample() -> Tokenizer {
        let vocab: &[(&str, f32)] = &[
            ("<s>", 0.0),
            ("<pad>", 0.0),
            ("</s>", 0.0),
            ("<unk>", 0.0),
            ("▁", -2.0),
            ("▁hello", -3.0),
            ("▁he", -4.0),
            ("llo", -4.5),
            ("h", -6.0),
            ("e", -6.0),
            ("l", -6.0),
            ("o", -6.0),
            ("▁world", -3.5),
            ("我", -5.0),
            ("爱", -5.0),
            ("你", -5.0),
            ("爱你", -6.0),
            ("▁我", -5.5),
            ("<mask>", 0.0),
            ("w", -6.0),
            ("r", -6.0),
            ("d", -6.0),
        ];
        let pieces: Vec<String> = vocab.iter().map(|(p, _)| (*p).to_owned()).collect();
        let scores: Vec<f32> = vocab.iter().map(|(_, s)| *s).collect();
        Tokenizer::new(&pieces, &scores, &[1, 18], 3, 0, 2).unwrap()
    }

    #[test]
    fn picks_the_best_segmentation() {
        let t = sample();
        // "▁hello" (−3) beats "▁he" + "llo" (−8.5).
        assert_eq!(t.encode("hello", 64), [0, 5, 2]);
        assert_eq!(t.encode("hello world", 64), [0, 5, 12, 2]);
        // "▁he" + "l" + "l" (−16) beats "▁" + "h" + "e" + "l" + "l" (−26).
        assert_eq!(t.encode("hell", 64), [0, 6, 10, 10, 2]);
        // "爱你" (−6) beats "爱" + "你" (−10).
        assert_eq!(t.encode("我爱你", 64), [0, 17, 16, 2]);
    }

    #[test]
    fn unknown_characters_become_one_unknown_token() {
        let t = sample();
        // "▁" then two characters no piece covers, then "o".
        assert_eq!(t.encode("ßßo", 64), [0, 4, 3, 11, 2]);
        // Special tokens never match the text.
        assert!(!t.encode("<s>", 64)[1..].contains(&0));
    }

    #[test]
    fn normalises_white_space_and_width() {
        let t = sample();
        assert_eq!(t.encode("  hello\t\n world  ", 64), t.encode("hello world", 64));
        // NFKC: full-width letters are plain letters.
        assert_eq!(t.encode("ｈｅｌｌｏ", 64), t.encode("hello", 64));
        assert_eq!(normalize("a\u{0007}b \u{3000} c"), "ab c");
        assert_eq!(t.encode("", 64), [0, 2]);
    }

    #[test]
    fn cuts_to_the_longest_input() {
        let t = sample();
        let ids = t.encode("hello world hello world", 4);
        assert_eq!(ids, [0, 5, 12, 2]);
        assert_eq!(t.encode("hello", 0), [0, 2]);
    }

    #[test]
    fn refuses_inconsistent_vocabularies() {
        let pieces = vec!["a".to_owned(), "b".to_owned()];
        assert!(Tokenizer::new(&pieces, &[0.0], &[], 0, 0, 1).is_err());
        assert!(Tokenizer::new(&pieces, &[0.0, 0.0], &[], 5, 0, 1).is_err());
        assert!(Tokenizer::new(&pieces, &[0.0, f32::NAN], &[], 0, 0, 1).is_err());
    }
}
