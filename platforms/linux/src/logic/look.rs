//! The look (ADR-0020, docs/ui.md "The Look slice"): the core's resolved
//! values as the numbers and names the views draw with. With `customized`
//! false every value is the Luminous default, whatever the slice holds, so
//! the app draws exactly as in v0.0.6.
//!
//! Most of the look is CSS: the stylesheet templates are expanded again
//! from the design tokens with the look applied ([`tokens`]): radii × the
//! corner scale, spacing × the density, every type size × the text scale,
//! the aurora's strength and glass blur × the glass;
//! [`extra_css`] adds the typeface, and [`lyrics_css`] is the lyrics' own font,
//! weight and colour. Glass alpha is the Transparency
//! setting × the glass ([`transparency`]); the highlight of a word being
//! sung is drawn in code (lyrics have no glow, ADR-0038); the sidebar, Home
//! and the layouts are widgets. The vinyl record ([`vinyl`]) needs Pro but no appearance plugin.
//!
//! From v0.1.1 (ADR-0039) the slice also says the glass style, the font
//! family and the backdrop, which follow Pro rather than `customized`: the
//! style's recipe tints the grades ([`styled_theme`]) and scales their blur
//! and saturation ([`tokens`]); a family Typeface names is the font of
//! every window while it is installed ([`font_css`]).

use jf_core::{
    Density, HomeSection, LookSnapshot, LyricsHighlight, LyricsWeight, MiniPlayerStyle, NowPlayingLayout,
    Place, Theme, Typeface,
};
use serde_json::Value;

/// `theme` with its glass grades drawn in the look's glass style: each
/// grade's alpha × the recipe's (at most 1), and its colour the recipe's
/// own tint where it has one. Apply before the Transparency setting
/// (`Theme::with_transparency`), which still wins.
pub fn styled_theme(theme: &Theme, look: &LookSnapshot) -> Theme {
    let recipe = &look.glass_recipe;
    let mut out = theme.clone();
    let tint = recipe.tint.and_then(|key| theme.colors.get(key).copied());
    for name in jf_palette_tints() {
        if let Some(colour) = out.colors.get_mut(*name) {
            let [r, g, b] = tint.map_or([colour[0], colour[1], colour[2]], |t| [t[0], t[1], t[2]]);
            let alpha = (f32::from(colour[3]) / 255.0 * recipe.alpha).clamp(0.0, 1.0);
            *colour = [r, g, b, (alpha * 255.0).round() as u8];
        }
    }
    out
}

/// The glass grades' tint colours (`jf_palette::GLASS_TINTS`).
fn jf_palette_tints() -> &'static [&'static str] {
    &["glass.tint-clear", "glass.tint-mist", "glass.tint-veil"]
}

/// The colour of sung words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sung {
    /// The lyrics' sung ink (`lyrics.ink-sung`): v0.0.6, and Artwork.
    Ink,
    /// The accent text colour.
    Accent,
    /// The person's colour, `0xRRGGBB`.
    Rgb(u32),
}

/// What sung words are drawn in. The core says it for everyone (ADR-0059): the colour
/// the person chose while Pro is active, else the appearance plugin's.
pub fn sung(look: &LookSnapshot) -> Sung {
    match look.lyrics_highlight {
        LyricsHighlight::Artwork => Sung::Ink,
        LyricsHighlight::Accent => Sung::Accent,
        LyricsHighlight::Custom { rgb } => Sung::Rgb(rgb & 0xFF_FF_FF),
    }
}

fn clamp(v: f32, lo: f32, hi: f32, otherwise: f32) -> f64 {
    f64::from(if v.is_finite() { v.clamp(lo, hi) } else { otherwise })
}

/// Radii ×, 0–2 (1 is Luminous).
pub fn corner_scale(look: &LookSnapshot) -> f64 {
    if look.customized {
        clamp(look.corner_scale, 0.0, 2.0, 1.0)
    } else {
        1.0
    }
}

/// How much glass shows what is behind it, 0 (solid) to 1 (Luminous).
pub fn glass(look: &LookSnapshot) -> f64 {
    if look.customized {
        clamp(look.glass, 0.0, 1.0, 1.0)
    } else {
        1.0
    }
}

/// The Transparency the glass is drawn with: the setting's, times the
/// look's glass, so the setting and Reduce Transparency still win.
pub fn transparency(setting: f32, look: &LookSnapshot) -> f32 {
    (f64::from(setting.clamp(0.0, 1.0)) * glass(look)) as f32
}

/// The field's aurora strength (`field.aurora-strength` while not
/// customized).
pub fn aurora(look: &LookSnapshot) -> f64 {
    let token = f64::from(jf_tokens::field::AURORA_STRENGTH);
    if look.customized {
        clamp(look.aurora, 0.0, 1.0, token as f32)
    } else {
        token
    }
}

/// Every type size ×, 0.85–1.30.
pub fn text_scale(look: &LookSnapshot) -> f64 {
    if look.customized {
        clamp(look.text_scale, 0.85, 1.3, 1.0)
    } else {
        1.0
    }
}

/// Spacing × 0.8, 1 or 1.2 for the density.
pub fn density_scale(look: &LookSnapshot) -> f64 {
    if !look.customized {
        return 1.0;
    }
    match look.density {
        Density::Compact => 0.8,
        Density::Standard => 1.0,
        Density::Roomy => 1.2,
    }
}

/// Now Playing's artwork as a turning record (ADR-0038 §4): the core's
/// `vinyl`, which it sets only while Pro is active, with or without an
/// appearance plugin (so `customized` does not matter here).
pub fn vinyl(look: &LookSnapshot) -> bool {
    look.vinyl
}

/// The font of every window as CSS, as [`family_css`] has it; `None` while the look
/// is not customized.
pub fn font_css(look: &LookSnapshot, installed: &[String]) -> Option<String> {
    if !look.customized {
        return None;
    }
    family_css(look.typeface, look.font_family.as_deref(), installed)
}

/// A font as CSS: the `family` named while it is one of `installed` (Pango's
/// families), else the typeface, which is one of the system's own faces. GNOME has no
/// rounded face, so Rounded is its sans (docs/ui.md, "Allowed differences"). `None` is
/// the system font.
fn family_css(typeface: Typeface, family: Option<&str>, installed: &[String]) -> Option<String> {
    if let Some(family) = family
        && crate::logic::fonts::installed(family, installed)
    {
        return Some(crate::logic::fonts::css_family(family.trim()));
    }
    match typeface {
        Typeface::System | Typeface::Rounded => None,
        Typeface::Serif => Some("serif".to_owned()),
        Typeface::Mono => Some("monospace".to_owned()),
    }
}

/// Now Playing's layout: Stage (v0.0.6), Artwork or Lyrics.
pub fn now_playing(look: &LookSnapshot) -> NowPlayingLayout {
    if look.customized {
        look.now_playing
    } else {
        NowPlayingLayout::Stage
    }
}

/// The player at the bottom: Bar (v0.0.6), Compact or Floating.
pub fn mini_player(look: &LookSnapshot) -> MiniPlayerStyle {
    if look.customized {
        look.mini_player
    } else {
        MiniPlayerStyle::Bar
    }
}

const LIBRARY: [Place; 6] = [
    Place::Home,
    Place::Albums,
    Place::Artists,
    Place::Songs,
    Place::Playlists,
    Place::Favourites,
];

const ALL_PLACES: [Place; 8] = [
    Place::Home,
    Place::Albums,
    Place::Artists,
    Place::Songs,
    Place::Playlists,
    Place::Favourites,
    Place::Search,
    Place::Sources,
];

/// The sidebar's places, in order: the look's, each once; all eight (the
/// Luminous order) while not customized, or when none of the library's
/// would be left (the core keeps one, so this only guards a bad answer).
pub fn sidebar(look: &LookSnapshot) -> Vec<Place> {
    if !look.customized {
        return ALL_PLACES.to_vec();
    }
    let mut places: Vec<Place> = Vec::new();
    for p in &look.sidebar {
        if !places.contains(p) {
            places.push(*p);
        }
    }
    if places.iter().any(|p| LIBRARY.contains(p)) {
        places
    } else {
        ALL_PLACES.to_vec()
    }
}

/// Home's sections, in order, each once (Luminous's while not
/// customized).
pub fn home(look: &LookSnapshot) -> Vec<HomeSection> {
    let source = if look.customized {
        look.home.clone()
    } else {
        LookSnapshot::defaults(0).home
    };
    let mut out: Vec<HomeSection> = Vec::new();
    for s in source {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// Scales a dimension token's `$value` (px or rem) by `k`.
fn scale_dimension(token: &mut Value, k: f64) {
    if let Some(v) = token.pointer_mut("/$value/value")
        && let Some(n) = v.as_f64()
    {
        *v = Value::from(n * k);
    }
}

/// Scales the type size of a typography token by `k`.
fn scale_type(token: &mut Value, k: f64) {
    if let Some(v) = token.pointer_mut("/$value/fontSize/value")
        && let Some(n) = v.as_f64()
    {
        *v = Value::from(n * k);
    }
}

/// Applies `f` to every token of `$type` `kind` in `group`.
fn each(tokens: &mut Value, group: &str, kind: &str, f: impl Fn(&str, &mut Value)) {
    let Some(map) = tokens.get_mut(group).and_then(Value::as_object_mut) else {
        return;
    };
    for (name, token) in map.iter_mut() {
        if token.get("$type").and_then(Value::as_str) == Some(kind) {
            f(name, token);
        }
    }
}

/// The design tokens with the look applied: radii × the corner scale (not
/// the pill radius), spacing × the density, every type size × the text
/// scale, the aurora's strength and glass blur × the glass; and, customized or
/// not, the glass style's blur × and saturation (ADR-0039). Not customized in
/// Standard glass, the tokens are as they are.
pub fn tokens(base: &Value, look: &LookSnapshot) -> Value {
    let mut t = base.clone();
    let recipe = &look.glass_recipe;
    if (recipe.blur - 1.0).abs() > 1e-6 {
        let blur = f64::from(recipe.blur);
        each(&mut t, "glass", "dimension", |name, token| {
            if name.starts_with("glass-blur") {
                scale_dimension(token, blur);
            }
        });
    }
    if (recipe.saturation - jf_tokens::glass::GLASS_SAT).abs() > 1e-6
        && let Some(v) = t.pointer_mut("/glass/glass-sat/$value")
    {
        *v = Value::from(f64::from(recipe.saturation));
    }
    if !look.customized {
        return t;
    }
    let corners = corner_scale(look);
    each(&mut t, "radius", "dimension", |name, token| {
        if name != "r-full" {
            scale_dimension(token, corners);
        }
    });
    // The artwork's own radii (list, grid, hero), as its widgets draw them.
    each(&mut t, "artwork", "dimension", |name, token| {
        if name.starts_with("radius") {
            scale_dimension(token, corners);
        }
    });
    let density = density_scale(look);
    each(&mut t, "space", "dimension", |_, token| {
        scale_dimension(token, density)
    });
    let text = text_scale(look);
    each(&mut t, "type", "dimension", |name, token| {
        if name != "measure" {
            scale_dimension(token, text);
        }
    });
    each(&mut t, "type-roles", "typography", |_, token| {
        scale_type(token, text)
    });
    each(&mut t, "lyrics", "typography", |_, token| scale_type(token, text));
    let glass = glass(look);
    each(&mut t, "glass", "dimension", |name, token| {
        if name.starts_with("glass-blur") {
            scale_dimension(token, glass);
        }
    });
    if let Some(v) = t.pointer_mut("/field/aurora-strength/$value") {
        *v = Value::from(aurora(look));
    }
    t
}

/// The stylesheet's own sizes of text, at the text scale; those of the tokens
/// are scaled there.
fn text_sizes(template: &str, scale: f64) -> String {
    const SIZE: &str = "font-size: ";
    let mut css = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find(SIZE) {
        let (before, after) = rest.split_at(at + SIZE.len());
        css.push_str(before);
        rest = after;
        if let Some((px, tail)) = after.split_once("px")
            && let Ok(px) = px.parse::<f64>()
        {
            css.push_str(&crate::logic::tokens_css::num(px * scale));
            css.push_str("px");
            rest = tail;
        }
    }
    css.push_str(rest);
    css
}

/// libadwaita's text classes and their sizes, in points.
const ADWAITA_SIZES: [(&str, f64); 7] = [
    (".large-title", 24.0),
    (".title-1", 20.0),
    (".title-2, .title-3", 15.0),
    (".title-4", 13.0),
    (".heading, .body", 11.0),
    (".caption, .caption-heading", 9.0),
    ("statuspage.compact .title", 18.0),
];

/// The text that the stylesheets give no size, at the text scale: the desktop's
/// size (in rem, so that a menu in a window does not take it twice) and
/// libadwaita's. A sheet of its own under theirs, whose sizes win.
pub fn text_css(look: &LookSnapshot) -> String {
    use crate::logic::tokens_css::num;
    let k = text_scale(look);
    if (k - 1.0).abs() < 1e-6 {
        return String::new();
    }
    let mut css = format!("window, popover, tooltip {{ font-size: {}rem; }}\n", num(k));
    for (classes, points) in ADWAITA_SIZES {
        css.push_str(&format!("{classes} {{ font-size: {}pt; }}\n", num(points * k)));
    }
    css
}

/// What the tokens cannot say: the typeface or font for every window (a family
/// only while it is `installed`), and what a phone has no room for in larger text.
/// Empty while not customized.
pub fn extra_css(look: &LookSnapshot, installed: &[String]) -> String {
    let mut css = String::new();
    if text_scale(look) > 1.1 {
        // Side by side in a phone's width: three words; the names of the five
        // tabs, which grow a little; and the equalizer's ten frequencies, which
        // keep their size.
        css.push_str(
            "window.phone .pref-segmented > button.segment { padding: 0 8px; }\n\
             window.jf-window.phone button.phone-tab label { font-size: 12px; }\n\
             window.phone .eq-label { font-size: 11px; }\n",
        );
    }
    if look.customized
        && let Some(family) = font_css(look, installed)
    {
        css.push_str(&format!(
            "window, popover, tooltip {{ font-family: {family}; }}\n"
        ));
    }
    css
}

/// The lyrics' own font, weight and colour (ADR-0059), wherever lyrics are drawn: Now
/// Playing, the line under the cover, the lyrics bar, the mini player and Desktop Lyrics.
/// The core says them for everyone, whether an appearance plugin sets the look or not.
/// A sheet of its own over the app's, which choosing one need not make again.
pub fn lyrics_css(look: &LookSnapshot, installed: &[String]) -> String {
    use crate::logic::tokens_css::color_name;
    let mut css = String::new();
    let own = family_css(
        look.lyrics_typeface,
        look.lyrics_font_family.as_deref(),
        installed,
    );
    if own != font_css(look, installed) {
        // `initial` is the desktop's own font.
        let family = own.unwrap_or_else(|| "initial".to_owned());
        css.push_str(&format!(
            ".lyric-text, .lyric-translation, .lyric-romanization, .lyrics-bar-text, \
             .lyrics-bar-translation, .lyrics-bar-next {{ font-family: {family}; }}\n"
        ));
    }
    // Bold is what the sheets have, each of those places with its own.
    if look.lyrics_weight != LyricsWeight::Bold {
        let weight = crate::logic::lyricslook::weight_css(look.lyrics_weight);
        css.push_str(&format!(
            ".lyric-text, .lyrics-bar-text, .desktop-lyrics-title {{ font-weight: {weight}; }}\n"
        ));
    }
    // Words fill with the colour in code; a line that is sung whole takes it whole, but
    // for one that dims in a long pause.
    let colour = match sung(look) {
        Sung::Ink => None,
        Sung::Accent => Some(format!("@{}", color_name("accent.accent-text"))),
        Sung::Rgb(rgb) => Some(format!("#{rgb:06x}")),
    };
    if let Some(colour) = colour {
        css.push_str(&format!(
            ".lyric.active:not(.swept) .lyric-text, \
             .lyrics-bar > box:not(.resting) .lyrics-bar-text.sung {{ color: {colour}; }}\n"
        ));
    }
    css
}

/// A stylesheet template expanded with the look: the build's own CSS while
/// not customized in Standard glass. `installed` is Pango's families.
pub fn stylesheet(
    template: &str,
    base: &Value,
    look: &LookSnapshot,
    installed: &[String],
) -> Result<String, String> {
    let sized = text_sizes(template, text_scale(look));
    let mut css = crate::logic::tokens_css::expand(&sized, &tokens(base, look))?;
    css.push_str(&extra_css(look, installed));
    Ok(css)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn custom() -> LookSnapshot {
        LookSnapshot {
            customized: true,
            ..LookSnapshot::defaults(1)
        }
    }

    fn base() -> Value {
        json!({
            "radius": {
                "r-lg": { "$type": "dimension", "$value": { "value": 0.75, "unit": "rem" } },
                "r-full": { "$type": "dimension", "$value": { "value": 999, "unit": "px" } }
            },
            "space": { "s3": { "$type": "dimension", "$value": { "value": 0.75, "unit": "rem" } } },
            "artwork": {
                "radius-hero": { "$type": "dimension", "$value": { "value": 24, "unit": "px" } },
                "size-mini": { "$type": "dimension", "$value": { "value": 44, "unit": "px" } }
            },
            "type": {
                "text-h1": { "$type": "dimension", "$value": { "value": 2, "unit": "rem" } },
                "measure": { "$type": "dimension", "$value": { "value": 640, "unit": "px" } }
            },
            "type-roles": {
                "list-title": { "$type": "typography", "$value": { "fontSize": { "value": 15, "unit": "px" }, "lineHeight": 1.3, "fontWeight": 600 } }
            },
            "lyrics": {
                "line": { "$type": "typography", "$value": { "fontSize": { "value": 40, "unit": "px" }, "lineHeight": 1.18, "fontWeight": 700 } }
            },
            "glass": { "glass-blur": { "$type": "dimension", "$value": { "value": 24, "unit": "px" } } },
            "field": { "aurora-strength": { "$type": "number", "$value": 0.75 } }
        })
    }

    const TEMPLATE: &str = ".card { border-radius: {{radius.r-lg}}; padding: {{space.s3}}; } \
         .pill { border-radius: {{radius.r-full}}; } h1 { font-size: {{type.text-h1}}; max-width: {{type.measure}}; } \
         .row { {{type-roles.list-title}}; } .lyric-text { {{lyrics.line}}; } \
         .glass { filter: blur({{glass.glass-blur}}); } .field { opacity: {{field.aurora-strength * 1.07}}; } \
         .hero { border-radius: {{artwork.radius-hero}}; min-width: {{artwork.size-mini}}; } \
         .note { font-size: 13px; } .glyph { font-size: 80%; }";

    #[test]
    fn not_customized_is_luminous() {
        let look = LookSnapshot {
            corner_scale: 2.0,
            typeface: Typeface::Serif,
            now_playing: NowPlayingLayout::Lyrics,
            sidebar: vec![Place::Songs],
            ..LookSnapshot::defaults(1)
        };
        assert_eq!(tokens(&base(), &look), base());
        assert_eq!(extra_css(&look, &[]), "");
        assert_eq!(lyrics_css(&LookSnapshot::defaults(1), &[]), "");
        assert_eq!(
            stylesheet(TEMPLATE, &base(), &look, &[]).unwrap(),
            crate::logic::tokens_css::expand(TEMPLATE, &base()).unwrap(),
            "the build's own stylesheet"
        );
        assert_eq!(now_playing(&look), NowPlayingLayout::Stage);
        assert_eq!(mini_player(&look), MiniPlayerStyle::Bar);
        assert_eq!(sidebar(&look).len(), 8);
        assert!(!vinyl(&look));
        assert!(
            vinyl(&LookSnapshot {
                vinyl: true,
                ..LookSnapshot::defaults(1)
            }),
            "the record needs no appearance plugin"
        );
        assert_eq!(transparency(0.5, &look), 0.5);
    }

    #[test]
    fn the_lyrics_colour() {
        // The core's answer counts also where no plugin customizes the look (ADR-0059).
        let mut look = LookSnapshot::defaults(1);
        assert_eq!(sung(&look), Sung::Ink);
        look.lyrics_highlight = LyricsHighlight::Accent;
        assert_eq!(sung(&look), Sung::Accent);
        // A line that is sung whole takes it, one that dims in a long pause does not,
        // nor the words to come of one that fills.
        let whole = ".lyric.active:not(.swept) .lyric-text, \
                     .lyrics-bar > box:not(.resting) .lyrics-bar-text.sung";
        assert_eq!(
            lyrics_css(&look, &[]),
            format!("{whole} {{ color: @jf_accent_text; }}\n")
        );
        look.lyrics_highlight = LyricsHighlight::Custom { rgb: 0xFF12_3456 };
        assert_eq!(sung(&look), Sung::Rgb(0x12_3456));
        assert!(lyrics_css(&look, &[]).contains(&format!("{whole} {{ color: #123456; }}")));
    }

    #[test]
    fn the_lyrics_font_and_weight() {
        let families = ["Inter".to_owned()];
        let of = |look: &LookSnapshot| lyrics_css(look, &families);
        let mut look = LookSnapshot {
            lyrics_typeface: Typeface::Serif,
            lyrics_weight: LyricsWeight::Medium,
            ..LookSnapshot::defaults(1)
        };
        let css = of(&look);
        assert!(
            css.contains(".lyrics-bar-translation, .lyrics-bar-next { font-family: serif; }"),
            "{css}"
        );
        assert!(
            css.contains(".lyric-text, .lyrics-bar-text, .desktop-lyrics-title { font-weight: 500; }"),
            "{css}"
        );
        look.lyrics_font_family = Some("Inter".into());
        assert!(of(&look).contains("font-family: \"Inter\";"));
        // One that is not installed leaves the typeface.
        look.lyrics_font_family = Some("Avenir Next".into());
        assert!(of(&look).contains("font-family: serif;"));
        // The app's own font needs no words; the system's does where the app has another.
        let app = LookSnapshot {
            typeface: Typeface::Mono,
            lyrics_typeface: Typeface::Mono,
            ..custom()
        };
        assert_eq!(of(&app), "");
        let system = LookSnapshot {
            lyrics_typeface: Typeface::System,
            ..app
        };
        assert!(of(&system).contains("font-family: initial;"));
    }

    #[test]
    fn the_stylesheet_takes_the_look() {
        let look = LookSnapshot {
            corner_scale: 1.5,
            density: Density::Compact,
            text_scale: 1.2,
            glass: 0.5,
            aurora: 0.3,
            typeface: Typeface::Serif,
            ..custom()
        };
        let css = stylesheet(TEMPLATE, &base(), &look, &[]).unwrap();
        // 12 px × 1.5; the pill stays a pill.
        assert!(
            css.contains(".card { border-radius: 18px; padding: 9.6px; }"),
            "{css}"
        );
        assert!(css.contains(".pill { border-radius: 999px; }"), "{css}");
        // 32 px × 1.2; the measure is a width, not a type size.
        assert!(
            css.contains("h1 { font-size: 38.4px; max-width: 640px; }"),
            "{css}"
        );
        assert!(
            css.contains(".row { font-size: 18px; line-height: 1.3; font-weight: 600; }"),
            "{css}"
        );
        assert!(
            css.contains(".lyric-text { font-size: 48px; line-height: 1.18; font-weight: 700; }"),
            "{css}"
        );
        assert!(css.contains("filter: blur(12px)"), "{css}");
        // The artwork's radius with the rest; its size stays.
        assert!(
            css.contains(".hero { border-radius: 36px; min-width: 44px; }"),
            "{css}"
        );
        assert!(css.contains("opacity: 0.321"), "{css}");
        assert!(css.contains("font-family: serif"), "{css}");
        // The sizes the sheet gives itself, and the text without one.
        assert!(
            css.contains(".note { font-size: 15.6px; } .glyph { font-size: 80%; }"),
            "{css}"
        );
        assert!(css.contains("window.phone .eq-label { font-size: 11px; }"));
        let sheet = include_str!("../../data/css/style.css");
        let sized = text_sizes(sheet, 1.2);
        assert!(sized.contains(".scale-end {\n  font-size: 14.4px;"));
        let texts = text_css(&look);
        assert!(
            texts.contains("window, popover, tooltip { font-size: 1.2rem; }"),
            "{texts}"
        );
        assert!(
            texts.contains(".heading, .body { font-size: 13.2pt; }"),
            "{texts}"
        );
        // At 1 nothing changes.
        assert_eq!(text_sizes(sheet, 1.0), sheet);
        assert_eq!(text_css(&custom()), "");
        assert!(!extra_css(&custom(), &[]).contains("font-size"));
    }

    #[test]
    fn values_stay_in_range() {
        let look = LookSnapshot {
            corner_scale: 9.0,
            text_scale: 0.1,
            glass: f32::NAN,
            aurora: -1.0,
            ..custom()
        };
        assert_eq!(corner_scale(&look), 2.0);
        assert!((text_scale(&look) - 0.85).abs() < 1e-6);
        assert_eq!(glass(&look), 1.0);
        assert_eq!(aurora(&look), 0.0);
        assert!(
            (transparency(
                0.8,
                &LookSnapshot {
                    glass: 0.5,
                    ..custom()
                }
            ) - 0.4)
                .abs()
                < 1e-6
        );
    }

    #[test]
    fn typefaces() {
        let face = |typeface| font_css(&LookSnapshot { typeface, ..custom() }, &[]);
        assert_eq!(face(Typeface::System), None);
        assert_eq!(face(Typeface::Rounded), None, "GNOME's sans");
        assert_eq!(face(Typeface::Serif).as_deref(), Some("serif"));
        assert_eq!(face(Typeface::Mono).as_deref(), Some("monospace"));
    }

    #[test]
    fn places_and_sections_in_the_looks_order() {
        let look = LookSnapshot {
            sidebar: vec![Place::Songs, Place::Search, Place::Songs, Place::Home],
            home: vec![
                HomeSection::MostPlayed,
                HomeSection::Favourites,
                HomeSection::MostPlayed,
            ],
            ..custom()
        };
        assert_eq!(sidebar(&look), [Place::Songs, Place::Search, Place::Home]);
        assert_eq!(home(&look), [HomeSection::MostPlayed, HomeSection::Favourites]);
        // Without a library place: every place.
        let none = LookSnapshot {
            sidebar: vec![Place::Search],
            ..custom()
        };
        assert_eq!(sidebar(&none).len(), 8);
        assert_eq!(
            home(&LookSnapshot::defaults(1)),
            [
                HomeSection::Summary,
                HomeSection::RecentlyAdded,
                HomeSection::RecentlyPlayed,
                HomeSection::MostPlayed
            ]
        );
    }
}
