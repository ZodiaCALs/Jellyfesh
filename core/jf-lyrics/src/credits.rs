//! NetEase Cloud Music's credit lines, which its lyrics carry as JSON among
//! the lines, one object per line:
//!
//! ```text
//! {"t":0,"c":[{"tx":"作词: "},{"tx":"Someone","li":"…"}]}
//! {"t":-1,"c":[{"tx":"作曲: "},{"tx":"Someone Else"}]}
//! ```
//!
//! `t` is where the line starts in milliseconds, `-1` for a credit without a
//! time; `c` holds pieces of text (`tx`). A plugin converts them, but lyrics
//! that still carry them (a plugin that passes NetEase's text on, a saved
//! `.lrc`) must not show the JSON: LRC and plain text read such a line as a
//! line with its pieces' text ([`Credit::text`]). In LRC a credit with a time
//! starts there and a credit without one starts with the credit before it,
//! the first at the start of the song ([`place`]); lines that start together
//! keep the file's order, so the credits stay in order before the sung lines.

use serde::Deserialize;

/// A credit line, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Credit {
    /// Where it starts (ms), or `None` for a negative or missing time.
    pub start: Option<u32>,
    /// The pieces' text, joined (`作曲: Someone Else`); may be empty.
    pub text: String,
}

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    t: Option<f64>,
    /// Required: an object without pieces is not a credit.
    c: Vec<Piece>,
}

#[derive(Deserialize)]
struct Piece {
    #[serde(default)]
    tx: String,
}

/// Reads `line` (trimmed) as a credit: a JSON object with a `c` array of
/// pieces. Anything else, including other JSON, is `None`.
pub(crate) fn parse(line: &str) -> Option<Credit> {
    if !(line.starts_with('{') && line.ends_with('}')) {
        return None;
    }
    let raw: Raw = serde_json::from_str(line).ok()?;
    let start = raw
        .t
        .filter(|t| t.is_finite() && *t >= 0.0)
        .map(|t| t.min(f64::from(u32::MAX)).round() as u32);
    Some(Credit {
        start,
        text: raw.c.iter().map(|piece| piece.tx.as_str()).collect(),
    })
}

/// Where each of `starts` (credits in order; `None` without a time) goes: a
/// time stays; a credit without one starts with the credit before it, the
/// first at 0.
pub(crate) fn place(starts: &[Option<u32>]) -> Vec<u32> {
    let mut last = 0;
    starts
        .iter()
        .map(|start| {
            let at = start.unwrap_or(last);
            last = at;
            at
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_credit_lines() {
        assert_eq!(
            parse(r#"{"t":-1,"c":[{"tx":"作曲: "},{"tx":"Alexander Hansen"}]}"#),
            Some(Credit {
                start: None,
                text: "作曲: Alexander Hansen".into()
            })
        );
        assert_eq!(
            parse(r#"{"t":1500,"c":[{"tx":"作词: ","li":"x"},{"tx":"Mock Writer","or":"y"}]}"#),
            Some(Credit {
                start: Some(1500),
                text: "作词: Mock Writer".into()
            })
        );
        assert_eq!(
            parse(r#"{"c":[{"tx":"No time"}]}"#).unwrap().start,
            None,
            "a missing time"
        );
        assert_eq!(parse(r#"{"t":0,"c":[]}"#).unwrap().text, "", "no pieces");
        for other in [
            "{not json}",
            r#"{"t":0}"#,
            r#"{"t":0,"c":"x"}"#,
            "[00:01.00]{}",
            "{",
        ] {
            assert_eq!(parse(other), None, "{other}");
        }
    }

    #[test]
    fn untimed_credits_start_the_song_in_order() {
        assert_eq!(place(&[None, None, None]), [0, 0, 0]);
        assert_eq!(place(&[Some(0), None]), [0, 0]);
        assert_eq!(place(&[Some(1500), None, Some(3000)]), [1500, 1500, 3000]);
    }
}
