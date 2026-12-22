//! NetEase's credit lines: who wrote, composed or arranged the song, sent as
//! JSON among the lyrics, in the LRC (`lrc.lyric`) and the word timing
//! (`yrc.lyric`) alike:
//!
//! ```text
//! {"t":0,"c":[{"tx":"作词: "},{"tx":"Someone","li":"…"}]}
//! {"t":-1,"c":[{"tx":"作曲: "},{"tx":"Someone Else"}]}
//! ```
//!
//! `t` is where the line starts in milliseconds, `-1` for a credit without a
//! time; `c` holds pieces of text (`tx`). Each becomes a plain timed line
//! with its pieces' text ([`place`]): a credit with a time starts there; one
//! without starts the song, a millisecond after the credit before it and on
//! a stamp no sung line has, so the credits keep their order and no two lines
//! share a stamp (the core reads two lines with one stamp as a line and its
//! translation).

use std::collections::BTreeSet;

use serde::Deserialize;

/// A credit line, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credit {
    /// Where it starts (ms), or `None` for NetEase's `-1` (or no time).
    pub start_ms: Option<u64>,
    /// The pieces' text on one line, spaces collapsed; may be empty.
    pub text: String,
}

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    t: Option<f64>,
    #[serde(default)]
    c: Vec<Piece>,
}

#[derive(Deserialize)]
struct Piece {
    #[serde(default)]
    tx: String,
}

/// Reads `line` as a credit: any JSON object line (NetEase sends nothing
/// else as JSON there, and it is never lyrics). Text that is not JSON is
/// `None`, so a line such as `{Chorus}` stays a lyric.
pub fn parse(line: &str) -> Option<Credit> {
    let line = line.trim();
    if !line.starts_with('{') {
        return None;
    }
    let raw: Raw = serde_json::from_str(line).ok()?;
    let text: String = raw.c.iter().map(|p| p.tx.as_str()).collect();
    Some(Credit {
        start_ms: raw
            .t
            .filter(|t| t.is_finite() && *t >= 0.0)
            .map(|t| t.round() as u64),
        text: text.split_whitespace().collect::<Vec<_>>().join(" "),
    })
}

/// The credits with text, in order, each with where it starts: its own time,
/// else a millisecond after the credit before it (the first at 0), skipping
/// the stamps of the sung lines (`taken`).
pub fn place(credits: Vec<Credit>, taken: &BTreeSet<u64>) -> Vec<(u64, String)> {
    let mut last: Option<u64> = None;
    credits
        .into_iter()
        .filter(|c| !c.text.is_empty())
        .map(|credit| {
            let at = credit.start_ms.unwrap_or_else(|| {
                let mut at = last.map_or(0, |t| t + 1);
                while taken.contains(&at) {
                    at += 1;
                }
                at
            });
            last = Some(at);
            (at, credit.text)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line Jellyfesh v0.1.1 showed raw as the lyrics (the owner's report).
    const REPORTED: &str = r#"{"t":-1,"c":[{"tx":"作曲: "},{"tx":"Alexander Hansen"}]}"#;

    #[test]
    fn reads_credits_with_and_without_a_time() {
        assert_eq!(
            parse(REPORTED),
            Some(Credit {
                start_ms: None,
                text: "作曲: Alexander Hansen".into()
            })
        );
        assert_eq!(
            parse(r#"{"t":1500,"c":[{"tx":"作词: ","li":"x"},{"tx":" Mock  Writer ","or":"y"}]}"#),
            Some(Credit {
                start_ms: Some(1500),
                text: "作词: Mock Writer".into()
            })
        );
        assert_eq!(parse(r#"{"t":0,"c":[]}"#).unwrap().text, "");
        assert_eq!(parse(r#"{"t":0}"#).unwrap().text, "", "JSON without pieces");
        for lyric in ["{not json}", "{Chorus}", "[00:01.00]Line", "plain"] {
            assert_eq!(parse(lyric), None, "{lyric}");
        }
    }

    #[test]
    fn credits_without_a_time_start_the_song_in_order_on_free_stamps() {
        let credit = |text: &str, start_ms| Credit {
            start_ms,
            text: text.into(),
        };
        let none = BTreeSet::new();
        assert_eq!(
            place(
                vec![credit("A", None), credit("", None), credit("B", None)],
                &none
            ),
            [(0, "A".to_string()), (1, "B".to_string())]
        );
        assert_eq!(
            place(vec![credit("A", Some(0)), credit("B", None)], &none),
            [(0, "A".to_string()), (1, "B".to_string())]
        );
        let taken = BTreeSet::from([0, 2]);
        assert_eq!(
            place(vec![credit("A", None), credit("B", None)], &taken),
            [(1, "A".to_string()), (3, "B".to_string())]
        );
    }
}
