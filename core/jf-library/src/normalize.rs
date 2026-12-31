//! Text normalisation shared by indexing and search.

use unicode_normalization::UnicodeNormalization;

/// Normalises text for matching: NFKC (folds full-width and half-width forms,
/// ligatures and other compatibility characters), lowercase, Latin/Greek/Cyrillic
/// diacritics removed, whitespace collapsed to single spaces and trimmed.
///
/// Only combining marks in U+0300–U+036F are removed, so Japanese voicing marks
/// (U+3099/U+309A) and Arabic vowel marks survive: `が` never becomes `か`.
pub fn normalize(text: &str) -> String {
    normalize_plain(text).unwrap_or_else(|| normalize_any(text))
}

/// [`normalize`] for the text most names are made of, which only needs lower
/// case and single spaces: ASCII, kana, Han and Hangul syllables. `None` when
/// there is anything else in it. A large library is normalised whole when it is
/// indexed, and the Unicode tables cost ten times as much.
fn normalize_plain(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars() {
        if c.is_ascii() {
            if c.is_whitespace() {
                gap = true;
                continue;
            }
        } else if !matches!(c,
            '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FA}' | '\u{30FC}'..='\u{30FE}'
            | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7A3}')
        {
            return None;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push(c.to_ascii_lowercase());
    }
    Some(out)
}

/// [`normalize`] for any text.
fn normalize_any(text: &str) -> String {
    let lower = text.nfkc().collect::<String>().to_lowercase();
    let folded: String = lower
        .nfd()
        .filter(|c| !('\u{0300}'..='\u{036F}').contains(c))
        .nfc()
        .collect();
    let mut out = String::with_capacity(folded.len());
    for word in folded.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{normalize, normalize_any, normalize_plain};

    #[test]
    fn folds_case_width_and_diacritics() {
        assert_eq!(normalize("Beyoncé"), "beyonce");
        assert_eq!(normalize("ＭＯＯＮ　Ｌｉｇｈｔ"), "moon light");
        assert_eq!(normalize("Sigur Rós"), "sigur ros");
        assert_eq!(normalize("ﬁre"), "fire");
        assert_eq!(normalize("  a \t b  "), "a b");
    }

    #[test]
    fn keeps_cjk_and_arabic_marks() {
        assert_eq!(normalize("がぎ"), "がぎ");
        assert_eq!(normalize("ｶﾞｷﾞ"), "ガギ");
        assert_eq!(normalize("晴天"), "晴天");
        assert_eq!(normalize("سَلام"), "سَلام");
    }

    #[test]
    fn plain_text_takes_the_short_way_to_the_same() {
        for c in (0..=0xFFFF).filter_map(char::from_u32) {
            let text = format!(" A{c}b {c}{c}ガ\t{c}한 ");
            if let Some(plain) = normalize_plain(&text) {
                assert_eq!(plain, normalize_any(&text), "U+{:04X}", u32::from(c));
            }
        }
        for text in ["", "  ", "The Moon", "夜曲 さくら", "한국어 노래"] {
            assert_eq!(normalize_plain(text), Some(normalize_any(text)));
        }
        for text in ["Beyoncé", "ＭＯＯＮ", "か\u{3099}", "\u{1100}\u{1161}"] {
            assert_eq!(normalize_plain(text), None, "{text:?}");
        }
    }
}
