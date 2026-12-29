//! Synced lyrics with a translation or a romanisation, as TTML (plugin API
//! `lyric-format.ttml`): each line a `<p>` from its stamp to the next one,
//! with the translation in a `ttm:role="x-translation"` span and the
//! romanisation in an `x-roman` one. Jellyfesh reads those as tracks of
//! their own, which the apps show or hide (Show Translations, Show
//! Romanization), whatever the scripts: two lines with one stamp in LRC are
//! split only when one is Latin and the other CJK, which a Japanese song
//! with a Chinese translation is not.
//!
//! Word-timed lyrics ([`crate::yrc`]) come the same way, each word in a
//! `<span>` with its own times.

use jf_community_common::lrc::{Line, Lrc};

use crate::yrc;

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

/// The start of a document whose lines are timed by `timing` (`Line` or `Word`).
fn open(timing: &str) -> String {
    format!(
        "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" \
         xmlns:itunes=\"http://music.apple.com/lyric-ttml-internal\" itunes:timing=\"{timing}\">\n<body>\n<div>\n"
    )
}

/// The end of a document.
const CLOSE: &str = "</div>\n</body>\n</tt>\n";

/// One line: its times, its words (as XML), and what goes beside it. No `xml:lang`: the answer does
/// not say which languages they are.
fn paragraph(
    start_ms: u64,
    end_ms: u64,
    words: &str,
    translation: Option<String>,
    roman: Option<String>,
) -> String {
    let beside = |role: &str, text: Option<String>| {
        text.map_or_else(String::new, |t| {
            format!("<span ttm:role=\"{role}\">{}</span>", escape(&t))
        })
    };
    format!(
        "<p begin=\"{}\" end=\"{}\">{words}{}{}</p>\n",
        clock(start_ms),
        clock(end_ms),
        beside("x-translation", translation),
        beside("x-roman", roman)
    )
}

/// When a line without an end of its own ends: where the next one that starts later does.
fn end_of(start_ms: u64, next: impl Iterator<Item = u64>) -> u64 {
    let mut later = next.filter(|t| *t > start_ms);
    later.next().unwrap_or(start_ms + LAST_LINE_MS)
}

/// Word-timed lyrics as TTML, each word in a span of its own.
pub fn from_yrc(lines: &[yrc::Line], translation: Option<&Lrc>, roman: Option<&Lrc>) -> String {
    let beside = |extra: Option<&Lrc>| match extra {
        Some(extra) => yrc::beside(lines, extra),
        None => vec![None; lines.len()],
    };
    let mut out = open("Word");
    for (index, ((line, translation), roman)) in lines
        .iter()
        .zip(beside(translation))
        .zip(beside(roman))
        .enumerate()
    {
        let mut words = escape(&line.text);
        for word in &line.words {
            words.push_str(&format!(
                "<span begin=\"{}\" end=\"{}\">{}</span>{}",
                clock(word.start_ms),
                clock(word.end_ms),
                escape(&word.text),
                if word.space_after { " " } else { "" }
            ));
        }
        let end = line
            .end_ms()
            .unwrap_or_else(|| end_of(line.start_ms, lines[index + 1..].iter().map(|l| l.start_ms)));
        out.push_str(&paragraph(line.start_ms, end, &words, translation, roman));
    }
    out + CLOSE
}

/// The lyrics as TTML, `None` when they are not synced.
pub fn from_lrc(original: &Lrc, translation: Option<&Lrc>, roman: Option<&Lrc>) -> Option<String> {
    if !original.is_synced() {
        return None;
    }
    let mut used_translation = vec![false; translation.map_or(0, |t| t.lines.len())];
    let mut used_roman = vec![false; roman.map_or(0, |r| r.lines.len())];
    let mut out = open("Line");
    for (index, line) in original.lines.iter().enumerate() {
        if line.text.trim().is_empty() {
            continue;
        }
        out.push_str(&paragraph(
            line.time_ms,
            end_of(
                line.time_ms,
                original.lines[index + 1..].iter().map(|l| l.time_ms),
            ),
            &escape(line.text.trim()),
            matching(translation, &mut used_translation, line),
            matching(roman, &mut used_roman, line),
        ));
    }
    Some(out + CLOSE)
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

    #[test]
    fn words_keep_their_times_beside_both_tracks() {
        let lines = yrc::parse(
            "{\"t\":-1,\"c\":[{\"tx\":\"作词: \"},{\"tx\":\"Mock\"}]}\n\
             [1000,1200](1000,500,0)夜(1600,600,0)空\n[3000,900](3000,400,0)Oh (3500,400,0)<my>\n",
        )
        .unwrap();
        // NetEase's own stamps for the two may be a little off the words'.
        let translation = lrc::parse("[00:01.02]夜晚的天空\n[00:03.00]//\n");
        let roman = lrc::parse("[00:00.98]yozora\n");
        let ttml = from_yrc(&lines, Some(&translation), Some(&roman));
        assert_eq!(
            ttml,
            "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" \
             xmlns:itunes=\"http://music.apple.com/lyric-ttml-internal\" itunes:timing=\"Word\">\n<body>\n<div>\n\
             <p begin=\"00:00:00.000\" end=\"00:00:01.000\">作词: Mock</p>\n\
             <p begin=\"00:00:01.000\" end=\"00:00:02.200\"><span begin=\"00:00:01.000\" \
             end=\"00:00:01.500\">夜</span><span begin=\"00:00:01.600\" end=\"00:00:02.200\">空</span><span \
             ttm:role=\"x-translation\">夜晚的天空</span><span ttm:role=\"x-roman\">yozora</span></p>\n\
             <p begin=\"00:00:03.000\" end=\"00:00:03.900\"><span begin=\"00:00:03.000\" \
             end=\"00:00:03.400\">Oh</span> <span begin=\"00:00:03.500\" end=\"00:00:03.900\">‹my›</span></p>\n\
             </div>\n</body>\n</tt>\n"
        );
    }
}
