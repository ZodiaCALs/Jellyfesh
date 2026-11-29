//! Synced lyrics with a translation, as TTML (plugin API
//! `lyric-format.ttml`): each line a `<p>` from its stamp to the next one,
//! with the translation in a `ttm:role="x-translation"` span (and a
//! romanisation, should QQ Music ever send one in plain LRC, in an
//! `x-roman` one). Jellyfesh reads those as tracks of their own, which the
//! apps show or hide (Show Translations), whatever the scripts: two lines
//! with one stamp in LRC are split only when one is Latin and the other
//! CJK, which a Japanese song with a Chinese translation is not. The same
//! module as the NetEase plugin's.

use jf_community_common::lrc::{Line, Lrc};

/// How long the last line lasts.
const LAST_LINE_MS: u64 = 5_000;

/// `mm:ss.xxx` → `hh:mm:ss.xxx`.
fn clock(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        (ms / 60_000) % 60,
        (ms / 1000) % 60,
        ms % 1000
    )
}

/// Text for XML.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// The text of `extra`'s first unused line at `time_ms`, unless it is empty,
/// the services' "no translation here" (`//`) or the line itself.
fn matching(extra: Option<&Lrc>, used: &mut [bool], line: &Line) -> Option<String> {
    let extra = extra?;
    let (index, found) = extra
        .lines
        .iter()
        .enumerate()
        .find(|(i, l)| !used[*i] && l.time_ms == line.time_ms)?;
    used[index] = true;
    let text = found.text.trim();
    (!text.is_empty() && text != "//" && text != line.text.trim()).then(|| text.to_string())
}

/// The lyrics as TTML, `None` when they are not synced.
pub fn from_lrc(original: &Lrc, translation: Option<&Lrc>, roman: Option<&Lrc>) -> Option<String> {
    if !original.is_synced() {
        return None;
    }
    let mut used_translation = vec![false; translation.map_or(0, |t| t.lines.len())];
    let mut used_roman = vec![false; roman.map_or(0, |r| r.lines.len())];
    let mut out = String::from(
        "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" \
         xmlns:itunes=\"http://music.apple.com/lyric-ttml-internal\" itunes:timing=\"Line\">\n<body>\n<div>\n",
    );
    for (index, line) in original.lines.iter().enumerate() {
        if line.text.trim().is_empty() {
            continue;
        }
        let end = original.lines[index + 1..]
            .iter()
            .map(|next| next.time_ms)
            .find(|t| *t > line.time_ms)
            .unwrap_or(line.time_ms + LAST_LINE_MS);
        out.push_str(&format!(
            "<p begin=\"{}\" end=\"{}\">{}",
            clock(line.time_ms),
            clock(end),
            escape(line.text.trim())
        ));
        if let Some(text) = matching(translation, &mut used_translation, line) {
            // No `xml:lang`: the answer does not say which language it is.
            out.push_str(&format!(
                "<span ttm:role=\"x-translation\">{}</span>",
                escape(&text)
            ));
        }
        if let Some(text) = matching(roman, &mut used_roman, line) {
            out.push_str(&format!("<span ttm:role=\"x-roman\">{}</span>", escape(&text)));
        }
        out.push_str("</p>\n");
    }
    out.push_str("</div>\n</body>\n</tt>\n");
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_community_common::lrc;

    #[test]
    fn lines_with_their_translation_and_romanisation() {
        let original = lrc::parse("[ti:Mock]\n[00:01.00]夜空に星\n[00:03.50]\n[00:04.00]雨の音 & <風>\n");
        let translation = lrc::parse("[00:01.00]夜空中的星\n[00:04.00]//\n");
        let roman = lrc::parse("[00:01.00]yozora ni hoshi\n[00:04.00]ame no oto\n");
        let ttml = from_lrc(&original, Some(&translation), Some(&roman)).unwrap();
        assert_eq!(
            ttml,
            "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" \
             xmlns:itunes=\"http://music.apple.com/lyric-ttml-internal\" itunes:timing=\"Line\">\n<body>\n<div>\n\
             <p begin=\"00:00:01.000\" end=\"00:00:03.500\">夜空に星<span \
             ttm:role=\"x-translation\">夜空中的星</span><span ttm:role=\"x-roman\">yozora ni hoshi</span></p>\n\
             <p begin=\"00:00:04.000\" end=\"00:00:09.000\">雨の音 &amp; &lt;風&gt;<span ttm:role=\"x-roman\">ame \
             no oto</span></p>\n</div>\n</body>\n</tt>\n"
        );
        assert_eq!(from_lrc(&lrc::parse("no stamps"), None, None), None);
    }
}
