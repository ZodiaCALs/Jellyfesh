//! The language of a song (ADR-0030 §4).
//!
//! 1. **Stated:** a language tag (ISO 639, BCP 47) or the source's word for
//!    it ("国语", "粤语").
//! 2. **No vocals:** lyrics that only say so, or a title marked instrumental
//!    or karaoke: `zxx`.
//! 3. **Lyrics:** scripts first. At least a quarter CJK (a CJK character
//!    counts three letters): Hangul is Korean; kana over 5 % of the Han and
//!    kana is Japanese; otherwise Chinese, or Cantonese when three or more
//!    distinct written-Cantonese characters show. Otherwise `whatlang`, with
//!    an allowlist, when it is sure enough.
//! 4. **No lyrics:** the same on the title, then the album, then the artist
//!    name, with lower confidence. The core's artist consensus fills in what
//!    stays unknown.

use whatlang::{Detector, Lang};

use crate::text::{Scripts, clean_lyrics, fold, is_han, lyrics_say_instrumental, title_says_instrumental};
use crate::{Basis, Settings, Song, Verdict};

/// Lyrics shorter than this (weighted letters) say nothing.
const MIN_LYRICS: usize = 20;
/// The share of CJK that makes a text CJK.
const CJK_SHARE: f32 = 0.25;
/// Characters that only written Cantonese uses.
const CANTONESE: &[char] = &[
    '嘅', '咗', '喺', '唔', '冇', '佢', '哋', '嘢', '啲', '嚟', '乜', '咁', '噉', '嗰', '冚', '攞', '揾',
    '睇', '咩', '嘞', '啱', '咪', '囉', '喎', '嘛', '畀',
];
/// Distinct Cantonese characters that make Chinese lyrics Cantonese.
const CANTONESE_MIN: usize = 3;

/// The languages `whatlang` may answer, and their BCP 47 tags. Every
/// language more makes short texts less certain, so languages rare in music
/// libraries stay out; their songs fall back to the title and the core's
/// artist consensus.
const LATIN: &[(Lang, &str)] = &[
    (Lang::Eng, "en"),
    (Lang::Spa, "es"),
    (Lang::Por, "pt"),
    (Lang::Fra, "fr"),
    (Lang::Deu, "de"),
    (Lang::Ita, "it"),
    (Lang::Rus, "ru"),
    (Lang::Ukr, "uk"),
    (Lang::Pol, "pl"),
    (Lang::Tur, "tr"),
    (Lang::Ind, "id"),
    (Lang::Vie, "vi"),
    (Lang::Tha, "th"),
    (Lang::Ara, "ar"),
    (Lang::Heb, "he"),
    (Lang::Hin, "hi"),
    (Lang::Ell, "el"),
];

/// The verdict for one song.
pub fn classify(song: &Song, settings: &Settings) -> Verdict {
    let key = song.key;
    if let Some(tag) = song
        .language
        .as_deref()
        .and_then(|l| stated(l, settings.cantonese))
    {
        return Verdict::new(key, tag, Basis::Stated, 1.0);
    }
    let lyrics = song
        .lyrics
        .as_deref()
        .filter(|_| settings.use_lyrics)
        .map(clean_lyrics)
        .filter(|l| !l.is_empty());
    if let Some(lyrics) = &lyrics
        && lyrics_say_instrumental(lyrics)
    {
        return Verdict::new(key, "zxx", Basis::Lyrics, 0.9);
    }
    if title_says_instrumental(&song.title) {
        return Verdict::new(key, "zxx", Basis::Title, 0.9);
    }
    if let Some((tag, confidence)) = lyrics
        .as_deref()
        .and_then(|l| from_text(l, settings.cantonese, MIN_LYRICS, true))
    {
        return Verdict::new(key, tag, Basis::Lyrics, confidence);
    }
    let names = [
        (Some(song.title.as_str()), 1.0),
        (song.album.as_deref(), 0.7),
        (song.artist.as_deref(), 0.5),
    ];
    for (text, scale) in names {
        if let Some((tag, confidence)) = text.and_then(|t| from_text(t, settings.cantonese, 1, false)) {
            return Verdict::new(key, tag, Basis::Title, confidence * scale);
        }
    }
    Verdict::new(key, "und", Basis::Title, 0.0)
}

/// The language a text is in, and how sure that is. `long` is for lyrics;
/// titles and names get less confidence, and Latin-script ones need a sure
/// answer.
fn from_text(text: &str, cantonese: bool, min: usize, long: bool) -> Option<(String, f32)> {
    let s = Scripts::of(text);
    if s.weighted() < min {
        return None;
    }
    let sure = if long {
        if s.weighted() >= 60 { 0.9 } else { 0.7 }
    } else {
        0.6
    };
    if s.cjk_share() >= CJK_SHARE {
        let tag = if s.hangul >= s.han + s.kana {
            "ko"
        } else if s.kana * 20 > s.han + s.kana {
            "ja"
        } else if cantonese && cantonese_characters(text) >= CANTONESE_MIN {
            "yue"
        } else {
            // A short Han-only text may well be Japanese: the core's
            // consensus can still move it.
            return Some(("zh".into(), if long { sure } else { 0.4 }));
        };
        return Some((tag.into(), sure));
    }
    let latin: String = text.chars().filter(|&c| !is_han(c)).collect();
    let info = Detector::with_allowlist(LATIN.iter().map(|(l, _)| *l).collect()).detect(&latin)?;
    let tag = LATIN.iter().find(|(l, _)| *l == info.lang())?.1;
    if info.is_reliable() {
        Some((tag.into(), if long { 0.85 } else { 0.5 }))
    } else if long && s.weighted() >= 120 && info.confidence() >= 0.5 {
        Some((tag.into(), 0.6))
    } else {
        None
    }
}

fn cantonese_characters(text: &str) -> usize {
    CANTONESE.iter().filter(|c| text.contains(**c)).count()
}

/// A stated language as a BCP 47 primary tag; `None` for "several",
/// "unknown" and words it does not know.
pub fn stated(text: &str, cantonese: bool) -> Option<&'static str> {
    let first = text
        .split([',', ';', '/', '、'])
        .map(str::trim)
        .find(|t| !t.is_empty())?;
    let folded = fold(first);
    let words: &[(&[&str], &str)] = &[
        (
            &[
                "国语",
                "國語",
                "普通话",
                "普通話",
                "华语",
                "華語",
                "汉语",
                "漢語",
                "中文",
                "mandarin",
                "chinese",
            ],
            "zh",
        ),
        (&["粤语", "粵語", "广东话", "廣東話", "cantonese"], "yue"),
        (&["日语", "日語", "日本語", "japanese"], "ja"),
        (&["韩语", "韓語", "한국어", "korean"], "ko"),
        (&["英语", "英語", "english"], "en"),
        (&["闽南语", "閩南語", "台语", "台語", "hokkien"], "nan"),
        (&["西班牙语", "西班牙語", "spanish"], "es"),
        (&["法语", "法語", "french"], "fr"),
        (&["德语", "德語", "german"], "de"),
        (&["泰语", "泰語", "thai"], "th"),
        (&["越南语", "越南語", "vietnamese"], "vi"),
        (&["纯音乐", "純音樂", "instrumental", "インスト"], "zxx"),
    ];
    let tag = words
        .iter()
        .find(|(names, _)| names.iter().any(|n| folded == *n))
        .map(|(_, tag)| *tag)
        .or_else(|| code(&folded))?;
    Some(if tag == "yue" && !cantonese { "zh" } else { tag })
}

/// An ISO 639-1, -2 or -3 code, or a BCP 47 tag, as its primary tag.
fn code(folded: &str) -> Option<&'static str> {
    let primary = folded.split(['-', '_']).next()?;
    if !primary.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let table: &[(&str, &str)] = &[
        ("en", "en"),
        ("eng", "en"),
        ("ja", "ja"),
        ("jpn", "ja"),
        ("ko", "ko"),
        ("kor", "ko"),
        ("zh", "zh"),
        ("zho", "zh"),
        ("chi", "zh"),
        ("cmn", "zh"),
        ("yue", "yue"),
        ("nan", "nan"),
        ("es", "es"),
        ("spa", "es"),
        ("pt", "pt"),
        ("por", "pt"),
        ("fr", "fr"),
        ("fra", "fr"),
        ("fre", "fr"),
        ("de", "de"),
        ("deu", "de"),
        ("ger", "de"),
        ("it", "it"),
        ("ita", "it"),
        ("ru", "ru"),
        ("rus", "ru"),
        ("uk", "uk"),
        ("ukr", "uk"),
        ("nl", "nl"),
        ("nld", "nl"),
        ("dut", "nl"),
        ("sv", "sv"),
        ("swe", "sv"),
        ("nb", "nb"),
        ("nob", "nb"),
        ("no", "nb"),
        ("nor", "nb"),
        ("da", "da"),
        ("dan", "da"),
        ("fi", "fi"),
        ("fin", "fi"),
        ("pl", "pl"),
        ("pol", "pl"),
        ("cs", "cs"),
        ("ces", "cs"),
        ("cze", "cs"),
        ("tr", "tr"),
        ("tur", "tr"),
        ("id", "id"),
        ("ind", "id"),
        ("vi", "vi"),
        ("vie", "vi"),
        ("tl", "tl"),
        ("tgl", "tl"),
        ("fil", "tl"),
        ("th", "th"),
        ("tha", "th"),
        ("ar", "ar"),
        ("ara", "ar"),
        ("he", "he"),
        ("heb", "he"),
        ("hi", "hi"),
        ("hin", "hi"),
        ("el", "el"),
        ("ell", "el"),
        ("gre", "el"),
        ("hu", "hu"),
        ("hun", "hu"),
        ("ro", "ro"),
        ("ron", "ro"),
        ("rum", "ro"),
        ("ca", "ca"),
        ("cat", "ca"),
        ("la", "la"),
        ("lat", "la"),
        ("ms", "ms"),
        ("msa", "ms"),
        ("may", "ms"),
        ("zxx", "zxx"),
    ];
    table.iter().find(|(c, _)| *c == primary).map(|(_, tag)| *tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, lyrics: Option<&str>) -> Song {
        Song {
            title: title.into(),
            lyrics: lyrics.map(str::to_owned),
            ..Song::default()
        }
    }

    #[test]
    fn stated_languages() {
        for (text, cantonese, want) in [
            ("jpn", true, Some("ja")),
            ("zh-Hant", true, Some("zh")),
            ("yue", true, Some("yue")),
            ("yue", false, Some("zh")),
            ("国语", true, Some("zh")),
            ("粵語", true, Some("yue")),
            ("English; French", true, Some("en")),
            ("mul", true, None),
            ("und", true, None),
            ("klingon", true, None),
            ("", true, None),
        ] {
            assert_eq!(stated(text, cantonese), want, "{text}");
        }
    }

    #[test]
    fn lyrics_off_falls_back_to_the_title() {
        let mut settings = Settings::default();
        let s = song(
            "君と夏の雨",
            Some("I walk alone through empty streets and I miss you more each night, my love"),
        );
        assert_eq!(classify(&s, &settings).group, "en");
        settings.use_lyrics = false;
        let v = classify(&s, &settings);
        assert_eq!((v.group.as_str(), v.basis), ("ja", Basis::Title));
    }
}
