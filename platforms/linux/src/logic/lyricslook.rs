//! Lyrics Look (ADR-0059 §1): what can be chosen for the lyrics, in Now Playing's menu
//! and in Settings, and where the menu opens, so that the lyrics stay in sight.

use jf_core::{LyricsHighlight, LyricsSnapshot, LyricsWeight, Settings};

/// How heavy the lyrics can be, in the order of their names.
pub const WEIGHTS: [LyricsWeight; 5] = [
    LyricsWeight::Regular,
    LyricsWeight::Medium,
    LyricsWeight::Semibold,
    LyricsWeight::Bold,
    LyricsWeight::Heavy,
];

/// A weight as CSS and fonts have it.
pub fn weight_css(weight: LyricsWeight) -> u32 {
    match weight {
        LyricsWeight::Regular => 400,
        LyricsWeight::Medium => 500,
        LyricsWeight::Semibold => 600,
        LyricsWeight::Bold => 700,
        LyricsWeight::Heavy => 800,
    }
}

/// The colours for the words already sung, in the order of their names: white, red,
/// orange, yellow, green, cyan, blue and violet. Before them stand the cover's own and
/// the accent, after them any other.
pub const COLOURS: [u32; 8] = [
    0xFF_FF_FF, 0xFF_5A_5F, 0xFF_9F_0A, 0xFF_D6_0A, 0x30_D1_58, 0x64_D2_FF, 0x5E_9E_FF, 0xBF_5A_F2,
];

/// Where a colour stands in that row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swatch {
    Artwork,
    Accent,
    /// One of [`COLOURS`].
    Colour(usize),
    /// A colour of the person's own.
    Other(u32),
}

/// The swatch of what sung words are drawn in.
pub fn swatch_of(highlight: LyricsHighlight) -> Swatch {
    match highlight {
        LyricsHighlight::Artwork => Swatch::Artwork,
        LyricsHighlight::Accent => Swatch::Accent,
        LyricsHighlight::Custom { rgb } => COLOURS
            .iter()
            .position(|colour| *colour == rgb)
            .map_or(Swatch::Other(rgb), Swatch::Colour),
    }
}

/// What the lyrics' font is called in the settings when it is the app's.
pub const APP_FONT: &str = "";

/// The lyrics' font as the list of fonts has it.
pub fn font_of(settings: &Settings) -> &str {
    settings.lyrics_font.as_deref().unwrap_or(APP_FONT)
}

/// Whether anything that the menu sets is not as it was at first.
pub fn changed(settings: &Settings) -> bool {
    let mut first = settings.clone();
    reset(&mut first);
    first != *settings
}

/// Sets everything that the menu sets as it was at first.
pub fn reset(settings: &mut Settings) {
    let first = Settings::default();
    settings.lyrics_scale = first.lyrics_scale;
    settings.lyrics_font = first.lyrics_font;
    settings.lyrics_weight = first.lyrics_weight;
    settings.lyrics_colour = first.lyrics_colour;
    settings.word_by_word = first.word_by_word;
    settings.word_rise = first.word_rise;
    settings.word_grow = first.word_grow;
    settings.word_estimate = first.word_estimate;
    settings.lyrics_align = first.lyrics_align;
    settings.show_translation = first.show_translation;
    settings.show_romanization = first.show_romanization;
    settings.lyrics_gradual = first.lyrics_gradual;
}

/// Whether a song's lyrics have times for their lines and none for their words.
pub fn lines_only(lyrics: Option<&LyricsSnapshot>) -> bool {
    lyrics
        .filter(|l| !l.estimated)
        .and_then(|l| l.doc.as_ref())
        .is_some_and(|doc| doc.is_synced() && doc.lines.iter().all(|line| line.words.is_empty()))
}

/// Room between the menu and what is around it, in px.
pub const MENU_GAP: f64 = 8.0;
/// How much of the lyrics' width the menu leaves free at least, or it opens over the
/// artwork beside them.
const LYRICS_FREE: f64 = 0.85;

/// Where the menu's left edge goes in a window `window` px wide: under the right end of
/// its button (`button`), or, where the lyrics would be behind it there, over the artwork
/// beside them. The others are the left edge and the right one of each.
pub fn menu_left(
    button: f64,
    menu: f64,
    window: f64,
    lyrics: Option<(f64, f64)>,
    artwork: Option<(f64, f64)>,
) -> f64 {
    let under = (button - menu).min(window - menu - MENU_GAP).max(MENU_GAP);
    let beside = lyrics.zip(artwork).filter(|(l, a)| {
        let free = under - l.0;
        l.0 > a.0 && free < (l.1 - l.0) * LYRICS_FREE
    });
    beside.map_or(under, |(l, a)| a.0.min(l.0 - menu - MENU_GAP).max(MENU_GAP))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weights_are_in_order() {
        let css: Vec<u32> = WEIGHTS.iter().map(|w| weight_css(*w)).collect();
        assert_eq!(css, [400, 500, 600, 700, 800]);
    }

    #[test]
    fn a_colour_finds_its_swatch() {
        assert_eq!(swatch_of(LyricsHighlight::Artwork), Swatch::Artwork);
        assert_eq!(swatch_of(LyricsHighlight::Accent), Swatch::Accent);
        for (i, rgb) in COLOURS.into_iter().enumerate() {
            assert_eq!(swatch_of(LyricsHighlight::Custom { rgb }), Swatch::Colour(i));
        }
        let own = LyricsHighlight::Custom { rgb: 0x12_34_56 };
        assert_eq!(swatch_of(own), Swatch::Other(0x12_34_56));
    }

    #[test]
    fn reset_takes_back_what_the_menu_sets_and_nothing_else() {
        let mut settings = Settings {
            transparency: 0.25,
            desktop_lyrics: true,
            ..Settings::default()
        };
        assert!(!changed(&settings));
        let before = settings.clone();
        settings.lyrics_scale = 1.4;
        settings.lyrics_font = Some("serif".into());
        settings.word_estimate = true;
        settings.show_translation = !settings.show_translation;
        assert!(changed(&settings));
        reset(&mut settings);
        assert!(!changed(&settings));
        assert_eq!(settings, before);
        for change in [
            |s: &mut Settings| s.lyrics_weight = Some(LyricsWeight::Heavy),
            |s: &mut Settings| s.lyrics_colour = Some(LyricsHighlight::Accent),
            |s: &mut Settings| s.word_by_word = false,
            |s: &mut Settings| s.word_rise = false,
            |s: &mut Settings| s.word_grow = false,
            |s: &mut Settings| s.lyrics_align = jf_core::LyricsAlign::Center,
            |s: &mut Settings| s.show_romanization = !s.show_romanization,
            |s: &mut Settings| s.lyrics_gradual = false,
        ] {
            let mut settings = Settings::default();
            change(&mut settings);
            assert!(changed(&settings));
        }
    }

    #[test]
    fn lyrics_with_times_for_lines_alone() {
        let lyrics = |start: Option<u32>, words: serde_json::Value, estimated: bool| {
            let timing = if start.is_some() { "line" } else { "unsynced" };
            let doc = serde_json::json!({
                "language": "en", "timing": timing, "offset_ms": 0, "agents": [], "tracks": [],
                "lines": [{ "id": 0, "start_ms": start, "end_ms": 1000, "agent": null, "text": "one",
                            "words": words, "background": [], "direction": "ltr" }],
                "source": { "format": "lrc", "origin": null }, "metadata": {}
            });
            LyricsSnapshot {
                uid: 1,
                doc: Some(serde_json::from_value(doc).unwrap()),
                timeline: None,
                source: None,
                estimated,
            }
        };
        let none = || serde_json::json!([]);
        let word = || serde_json::json!([{ "start_ms": 0, "end_ms": 9, "text": "one", "joins_next": false }]);
        assert!(lines_only(Some(&lyrics(Some(0), none(), false))));
        assert!(!lines_only(Some(&lyrics(Some(0), word(), false))));
        assert!(!lines_only(Some(&lyrics(Some(0), word(), true))), "estimated");
        assert!(!lines_only(Some(&lyrics(None, none(), false))), "without times");
        assert!(!lines_only(None));
    }

    #[test]
    fn the_menu_leaves_the_lyrics_in_sight() {
        // Lyrics across the window: under the button, at their end.
        assert_eq!(
            menu_left(1_250.0, 320.0, 1_280.0, Some((40.0, 1_240.0)), None),
            930.0
        );
        // Beside the artwork in the middle of a window: over that.
        let (lyrics, artwork) = (Some((570.0, 1_210.0)), Some((52.0, 432.0)));
        assert_eq!(menu_left(1_250.0, 320.0, 1_280.0, lyrics, artwork), 52.0);
        // In a wide one they are free as it is.
        let (lyrics, artwork) = (Some((700.0, 1_340.0)), Some((200.0, 580.0)));
        assert_eq!(menu_left(1_890.0, 320.0, 1_920.0, lyrics, artwork), 1_570.0);
        // Never out of the window.
        assert_eq!(menu_left(200.0, 320.0, 360.0, None, None), 8.0);
    }
}
