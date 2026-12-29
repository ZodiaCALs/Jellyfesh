//! NetEase lyrics to a payload.
//!
//! The lyric answer has the lyrics as LRC (`lrc.lyric`) and, when someone
//! translated or romanised them, the translation and the romanisation as LRC
//! with the same time stamps (`tlyric.lyric`, `romalrc.lyric`, asked for
//! with `tv` and `rv`). Credits at the top may come as JSON lines
//! (`{"t":0,"c":[{"tx":"Lyrics: "},{"tx":"Someone"}]}`, `-1` for a credit
//! without a time), which become plain timed lines at the start of the song
//! ([`crate::credits`]); an answer with nothing but credits (and NetEase's
//! instrumental line) has no lyrics. Synced lyrics with a translation (when the setting
//! wants it) or a romanisation come as TTML, each in a track of its own
//! ([`crate::ttml`]); without either, as LRC. When the answer also has
//! word-timed lyrics (`yrc`, with its own translation `ytlrc` and romanisation
//! `yromalrc`), they win, and the apps show them word by word: as TTML too
//! with a translation or a romanisation, else as enhanced LRC
//! ([`crate::yrc`]).
//!
//! A song's lyrics are asked for once and kept for an hour ([`crate::kept`]):
//! a song on repeat asks for nothing.

use std::collections::BTreeSet;

use jf_community_common::lrc;
use jf_plugin_sdk::prelude::*;

use crate::api;
use crate::credits::{self, Credit};
use crate::kept;
use crate::model::{LyricText, Lyrics};
use crate::yrc;

/// What Jellyfesh shows as the source.
pub const ATTRIBUTION: &str = "Lyrics from NetEase Cloud Music";

/// LRC text without its JSON credit lines, and the credits, in order.
fn split_credits(text: &str) -> (String, Vec<Credit>) {
    let mut rest = String::with_capacity(text.len());
    let mut found = Vec::new();
    for line in text.lines() {
        match credits::parse(line) {
            Some(credit) => found.push(credit),
            None => {
                rest.push_str(line);
                rest.push('\n');
            }
        }
    }
    (rest, found)
}

/// Puts the credits back as lines: timed at the start of the song when the
/// lyrics are synced ([`credits::place`]), else plain lines before the rest.
fn add_credits(lyrics: &mut lrc::Lrc, found: Vec<Credit>) {
    if lyrics.is_synced() {
        let taken: BTreeSet<u64> = lyrics.lines.iter().map(|l| l.time_ms).collect();
        let mut lines: Vec<lrc::Line> = credits::place(found, &taken)
            .into_iter()
            .map(|(time_ms, text)| lrc::Line { time_ms, text })
            .collect();
        lines.append(&mut lyrics.lines);
        // A credit comes before a line that starts with it.
        lines.sort_by_key(|l| l.time_ms);
        lyrics.lines = lines;
    } else {
        let mut plain: Vec<String> = found
            .into_iter()
            .map(|c| c.text)
            .filter(|t| !t.is_empty())
            .collect();
        plain.append(&mut lyrics.plain);
        lyrics.plain = plain;
    }
}

/// LRC with NetEase's credit lines as lines of their own (the credits at the
/// start of the song); `None` when nothing but credits and NetEase's
/// instrumental line is left: those are no lyrics.
pub fn with_credits(text: &str) -> Option<lrc::Lrc> {
    let (rest, found) = split_credits(text);
    let mut parsed = lrc::parse(&rest);
    if parsed.is_empty() || instrumental(&parsed) {
        return None;
    }
    add_credits(&mut parsed, found);
    Some(parsed)
}

/// A translation or romanisation: its lines, without the credits it may repeat.
fn extra(text: &str) -> lrc::Lrc {
    lrc::parse(&split_credits(text).0)
}

/// The lyrics of song `id`, with NetEase's translation where `translations`
/// wants it; `None` when it has none.
pub fn of_song(id: u64, translations: bool) -> Result<Option<LyricPayload>> {
    let now = clock::monotonic_ms();
    let key = (id, translations);
    if let Some(found) = kept::with(|store| store.lyrics.get(&key, now, kept::SONG_MS)) {
        return Ok(found);
    }
    let found = payload(&fetch(id)?, translations);
    kept::with(|store| store.lyrics.put(key, now, found.clone()));
    Ok(found)
}

/// The lyric answer for song `id`: `song/lyric/v1`, which can add the
/// word-timed lyrics (`yv`, `ytv`, `yrv`), else the older `song/lyric` when
/// that fails (the web interface's support for the newer endpoint is not
/// confirmed). The sign-in, the rate limit and the network are not retried.
fn fetch(id: u64) -> Result<Lyrics> {
    let newer = api::call::<Lyrics>(
        "/song/lyric/v1",
        serde_json::json!({
            "id": id, "cp": false, "lv": -1, "tv": -1, "rv": -1, "yv": -1, "ytv": -1, "yrv": -1
        }),
    );
    match newer {
        Ok(answer) => Ok(answer),
        Err(error @ (PluginError::AuthRequired | PluginError::RateLimited | PluginError::Network(_))) => {
            Err(error)
        }
        Err(error) => {
            jf_plugin_sdk::info!("song/lyric/v1 did not answer ({error:?}); asking song/lyric");
            api::call(
                "/song/lyric",
                serde_json::json!({ "id": id, "lv": -1, "tv": -1, "rv": -1 }),
            )
        }
    }
}

/// NetEase marks instrumentals with one line far in the future ("纯音乐，请欣赏",
/// "pure music, enjoy" at 99:00 or later).
fn instrumental(lyrics: &lrc::Lrc) -> bool {
    let texts: Vec<&lrc::Line> = lyrics
        .lines
        .iter()
        .filter(|l| !l.text.trim().is_empty())
        .collect();
    texts.len() == 1 && texts[0].time_ms >= 99 * 60_000 && texts[0].text.contains("纯音乐")
}

fn text(lyric: Option<&LyricText>) -> Option<&str> {
    lyric
        .and_then(|l| l.lyric.as_deref())
        .filter(|t| !t.trim().is_empty())
}

/// A payload of NetEase's.
fn made(format: LyricFormat, text: String) -> LyricPayload {
    let mut payload = LyricPayload::new(format, text);
    payload.attribution = Some(ATTRIBUTION.into());
    payload
}

/// Word-timed lyrics, when the answer has some: with the translation and the
/// romanisation timed for them, else the ones timed for the LRC.
fn word_timed(answer: &Lyrics, translations: bool) -> Option<LyricPayload> {
    let lines = yrc::parse(text(answer.yrc.as_ref())?)?;
    let beside = |own: &Option<LyricText>, other: &Option<LyricText>| {
        let found = text(own.as_ref()).or_else(|| text(other.as_ref())).map(extra);
        found.filter(lrc::Lrc::is_synced)
    };
    let translation = translations
        .then(|| beside(&answer.ytlrc, &answer.tlyric))
        .flatten();
    let roman = beside(&answer.yromalrc, &answer.romalrc);
    Some(match (translation, roman) {
        (None, None) => made(LyricFormat::Elrc, yrc::to_elrc(&lines)),
        (translation, roman) => made(
            LyricFormat::Ttml,
            crate::ttml::from_yrc(&lines, translation.as_ref(), roman.as_ref()),
        ),
    })
}

/// The payload for an answer, or `None` when there are no lyrics.
pub fn payload(answer: &Lyrics, translations: bool) -> Option<LyricPayload> {
    if answer.nolyric {
        return None;
    }
    if let Some(payload) = word_timed(answer, translations) {
        return Some(payload);
    }
    let original = text(answer.lrc.as_ref()).unwrap_or_default();
    if original.trim().is_empty() {
        return None;
    }
    let parsed = with_credits(original)?;
    let translation = translations
        .then(|| text(answer.tlyric.as_ref()))
        .flatten()
        .map(extra);
    let roman = text(answer.romalrc.as_ref()).map(extra);
    if parsed.is_synced()
        && (translation.is_some() || roman.is_some())
        && let Some(document) = crate::ttml::from_lrc(&parsed, translation.as_ref(), roman.as_ref())
    {
        return Some(made(LyricFormat::Ttml, document));
    }
    let format = if parsed.is_synced() {
        LyricFormat::Lrc
    } else {
        LyricFormat::Plain
    };
    Some(made(format, lrc::render(&parsed)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(value: serde_json::Value) -> Lyrics {
        serde_json::from_value(value).unwrap()
    }

    /// The line Jellyfesh v0.1.1 showed raw as the lyrics (the owner's report): a composer
    /// credit NetEase sends at time -1.
    const REPORTED: &str = r#"{"t":-1,"c":[{"tx":"作曲: "},{"tx":"Alexander Hansen"}]}"#;

    fn rendered(text: &str) -> Option<String> {
        with_credits(text).map(|l| lrc::render(&l))
    }

    #[test]
    fn converts_credit_lines() {
        let text = "{\"t\":0,\"c\":[{\"tx\":\"作词: \"},{\"tx\":\"Mock Writer\",\"li\":\"x\"}]}\n\
                    {\"t\":1500,\"c\":[{\"tx\":\"作曲: \"},{\"tx\":\"Mock Composer\"}]}\n[00:12.00]Line\n";
        assert_eq!(
            rendered(text).as_deref(),
            Some("[00:00.00]作词: Mock Writer\n[00:01.50]作曲: Mock Composer\n[00:12.00]Line\n")
        );
        assert_eq!(rendered("{not json}\n").as_deref(), Some("{not json}\n"));
    }

    #[test]
    fn credits_without_a_time_start_the_song_in_order() {
        let text = format!(
            "{REPORTED}\n{{\"t\":-1,\"c\":[{{\"tx\":\"作词: \"}},{{\"tx\":\"Mock Writer\"}}]}}\n\
             [00:04.20]Lanterns in the rain\n[00:09.00]Paper boats\n"
        );
        assert_eq!(
            rendered(&text).as_deref(),
            Some(
                "[00:00.00]作曲: Alexander Hansen\n[00:00.001]作词: Mock Writer\n[00:04.20]Lanterns in the \
                 rain\n[00:09.00]Paper boats\n"
            )
        );
        // A sung line at the very start keeps its stamp; the credits take the next free ones.
        assert_eq!(
            rendered(&format!("{REPORTED}\n[00:00.00]From the first note\n")).as_deref(),
            Some("[00:00.00]From the first note\n[00:00.001]作曲: Alexander Hansen\n")
        );
        // Unsynced lyrics: the credit is a plain line before them.
        assert_eq!(
            rendered(&format!("{REPORTED}\nWords only\n")).as_deref(),
            Some("作曲: Alexander Hansen\nWords only\n")
        );
    }

    #[test]
    fn credits_alone_are_no_lyrics() {
        // As the reported song's answer: nothing but the composer's credit.
        assert_eq!(
            payload(
                &answer(json!({ "lrc": { "lyric": format!("{REPORTED}\n") } })),
                true
            ),
            None
        );
        let instrumental = format!("{REPORTED}\n[99:00.00]纯音乐，请欣赏\n");
        assert_eq!(
            payload(&answer(json!({ "lrc": { "lyric": instrumental } })), true),
            None
        );
        // With lyrics, the credit leads them, as a line the core reads.
        let lyrics = format!("{REPORTED}\n[00:04.20]Lanterns in the rain\n");
        let got = payload(&answer(json!({ "lrc": { "lyric": lyrics } })), true).unwrap();
        assert_eq!(got.format, LyricFormat::Lrc);
        let doc = jf_lyrics::parse(&got.text, Some(jf_lyrics::Format::Lrc)).unwrap();
        let lines: Vec<(Option<u32>, &str)> =
            doc.lines.iter().map(|l| (l.start_ms, l.text.as_str())).collect();
        assert_eq!(
            lines,
            [
                (Some(0), "作曲: Alexander Hansen"),
                (Some(4200), "Lanterns in the rain")
            ]
        );
    }

    #[test]
    fn a_translation_or_romanisation_comes_as_ttml() {
        let both = json!({
            "lrc": { "lyric": "[by:mock]\n[00:01.00]第一行\n[00:03.00]第二行\n" },
            "tlyric": { "lyric": "[00:01.00]First line\n[00:03.00]Second line\n" }
        });
        let got = payload(&answer(both.clone()), true).unwrap();
        assert_eq!(got.format, LyricFormat::Ttml);
        assert!(got.text.contains(
            "<p begin=\"00:00:01.000\" end=\"00:00:03.000\">第一行<span ttm:role=\"x-translation\">First \
             line</span></p>"
        ));
        assert_eq!(got.attribution.as_deref(), Some(ATTRIBUTION));
        // Without the translation wanted, and no romanisation: plain LRC.
        let without = payload(&answer(both), false).unwrap();
        assert_eq!(
            (without.format, without.text.as_str()),
            (
                LyricFormat::Lrc,
                "[by:mock]\n[00:01.00]第一行\n[00:03.00]第二行\n"
            )
        );
        // A romanisation comes whatever the setting.
        let roman = payload(
            &answer(json!({
                "lrc": { "lyric": "[00:01.00]夜空に星\n" },
                "tlyric": { "lyric": "[00:01.00]夜空中的星\n" },
                "romalrc": { "lyric": "[00:01.00]yozora ni hoshi\n" }
            })),
            false,
        )
        .unwrap();
        assert_eq!(roman.format, LyricFormat::Ttml);
        assert!(
            roman
                .text
                .contains("夜空に星<span ttm:role=\"x-roman\">yozora ni hoshi</span></p>")
        );
        assert!(!roman.text.contains("x-translation"));
    }

    #[test]
    fn no_lyrics_for_instrumentals_or_empty_answers() {
        assert!(payload(&answer(json!({ "nolyric": true })), true).is_none());
        assert!(payload(&answer(json!({ "lrc": { "lyric": "" } })), true).is_none());
        assert!(
            payload(
                &answer(json!({ "lrc": { "lyric": "[99:00.00]纯音乐，请欣赏\n" } })),
                true
            )
            .is_none()
        );
        assert!(payload(&answer(json!({ "uncollected": true })), true).is_none());
    }

    #[test]
    fn word_timed_lyrics_win_with_their_own_translation() {
        let both = json!({
            "lrc": { "lyric": "[00:01.00]Lantern light\n" },
            "tlyric": { "lyric": "[00:01.00]灯笼的光（LRC 的翻译）\n" },
            "yrc": { "lyric": "[1000,1000](1000,500,0)Lantern (1500,500,0)light\n" },
            "ytlrc": { "lyric": "[00:01.00]灯笼的光\n" }
        });
        let got = payload(&answer(both.clone()), true).unwrap();
        assert_eq!(got.format, LyricFormat::Ttml);
        assert!(
            got.text
                .contains("light</span><span ttm:role=\"x-translation\">灯笼的光</span></p>\n</div>"),
            "{}",
            got.text
        );
        assert_eq!(got.attribution.as_deref(), Some(ATTRIBUTION));
        let without = payload(&answer(both), false).unwrap();
        assert_eq!(
            (without.format, without.text.as_str()),
            (
                LyricFormat::Elrc,
                "[00:01.00]<00:01.00>Lantern <00:01.50>light<00:02.00>\n"
            )
        );
        // Without its own translation, the LRC's is used.
        let lrc_translation = json!({
            "yrc": { "lyric": "[1000,1000](1000,500,0)Lantern (1500,500,0)light\n" },
            "tlyric": { "lyric": "[00:01.00]灯笼的光\n" }
        });
        assert!(
            payload(&answer(lrc_translation), true)
                .unwrap()
                .text
                .contains("<span ttm:role=\"x-translation\">灯笼的光</span>")
        );
        // YRC that times nothing leaves the LRC.
        let empty =
            json!({ "lrc": { "lyric": "[00:01.00]Line\n" }, "yrc": { "lyric": "{\"t\":0,\"c\":[]}\n" } });
        assert_eq!(payload(&answer(empty), true).unwrap().format, LyricFormat::Lrc);
    }

    /// A Japanese song with a Chinese translation and romaji: each is a track of its own, beside
    /// words that keep their times. (As two lines with one stamp, the translation was a second
    /// line of the song: both are CJK.)
    #[test]
    fn word_timed_lyrics_keep_the_translation_and_the_romanisation_apart() {
        let song = json!({
            "yrc": { "lyric": "[1000,1000](1000,500,0)夜(1500,500,0)空\n[3000,900](3000,900,0)星\n" },
            "ytlrc": { "lyric": "[00:01.00]夜空\u{e9}\n[00:03.00]星星\n" },
            "romalrc": { "lyric": "[00:01.00]yozora\n[00:03.00]hoshi\n" }
        });
        let read = |translations| {
            let got = payload(&answer(song.clone()), translations).unwrap();
            assert_eq!(got.format, LyricFormat::Ttml);
            jf_lyrics::parse(&got.text, Some(jf_lyrics::Format::Ttml)).unwrap()
        };
        let doc = read(true);
        assert_eq!(doc.timing, jf_lyrics::Timing::Word);
        let lines: Vec<(&str, usize)> = doc
            .lines
            .iter()
            .map(|l| (l.text.as_str(), l.words.len()))
            .collect();
        assert_eq!(lines, [("夜空", 2), ("星", 1)]);
        let kinds: Vec<(jf_lyrics::AuxKind, usize)> =
            doc.tracks.iter().map(|t| (t.kind, t.lines.len())).collect();
        assert_eq!(
            kinds,
            [
                (jf_lyrics::AuxKind::Translation, 2),
                (jf_lyrics::AuxKind::Romanization, 2)
            ]
        );
        // The setting leaves out the translation only.
        let kinds: Vec<jf_lyrics::AuxKind> = read(false).tracks.iter().map(|t| t.kind).collect();
        assert_eq!(kinds, [jf_lyrics::AuxKind::Romanization]);
    }

    #[test]
    fn unsynced_lyrics_are_plain() {
        let got = payload(
            &answer(json!({ "lrc": { "lyric": "Words only\nMore words" } })),
            true,
        )
        .unwrap();
        assert_eq!(got.format, LyricFormat::Plain);
        assert_eq!(got.text, "Words only\nMore words\n");
    }
}
