//! Run-time theme CSS: the core's Misty colours (resolved from the artwork
//! hue, sent as sRGB) become GTK named colours, and libadwaita's own named
//! colours are pointed at them so native widgets match.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::logic::tokens_css::color_name;

/// Colour name (`ink.ink-90`) to RGBA, as in the core's `Theme`.
pub type Colors = BTreeMap<String, [u8; 4]>;

/// A colour for GTK CSS.
pub fn css_color([r, g, b, a]: [u8; 4]) -> String {
    if a == 255 {
        format!("rgb({r},{g},{b})")
    } else {
        format!(
            "rgba({r},{g},{b},{})",
            crate::logic::tokens_css::num(f64::from(a) / 255.0)
        )
    }
}

/// `a` blended towards `b` by `t` (0 to 1), per channel.
pub fn mix(a: [u8; 4], b: [u8; 4], t: f64) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = (f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * t).round() as u8;
    }
    out
}

/// Every colour of `to`, blended from the same colour in `from` (a hue
/// change crossfades, architecture §6).
pub fn mix_maps(from: &Colors, to: &Colors, t: f64) -> Colors {
    to.iter()
        .map(|(name, &target)| {
            let start = from.get(name).copied().unwrap_or(target);
            (name.clone(), mix(start, target, t))
        })
        .collect()
}

/// libadwaita 1.5 named colours and the Misty colour each one takes.
pub const ADWAITA: &[(&str, &str)] = &[
    ("accent_color", "accent.accent-text"),
    ("accent_bg_color", "accent.accent"),
    ("accent_fg_color", "accent.on-accent"),
    ("destructive_color", "semantic.danger"),
    ("destructive_bg_color", "semantic.danger"),
    ("destructive_fg_color", "accent.on-accent"),
    ("success_color", "semantic.success"),
    ("success_bg_color", "semantic.success"),
    ("success_fg_color", "accent.on-accent"),
    ("warning_color", "semantic.warning"),
    ("warning_bg_color", "semantic.warning"),
    ("warning_fg_color", "accent.on-accent"),
    ("error_color", "semantic.danger"),
    ("error_bg_color", "semantic.danger"),
    ("error_fg_color", "accent.on-accent"),
    ("window_bg_color", "field.sky"),
    ("window_fg_color", "ink.ink-90"),
    ("view_bg_color", "field.sky-high"),
    ("view_fg_color", "ink.ink-90"),
    ("headerbar_bg_color", "field.sky"),
    ("headerbar_fg_color", "ink.ink-90"),
    ("headerbar_border_color", "ink.ink-90"),
    ("headerbar_backdrop_color", "field.sky"),
    ("headerbar_shade_color", "line.line-soft"),
    ("headerbar_darker_shade_color", "line.line"),
    ("sidebar_bg_color", "glass.cloud-soft"),
    ("sidebar_fg_color", "ink.ink-90"),
    ("sidebar_backdrop_color", "glass.cloud-soft"),
    ("sidebar_shade_color", "line.line-soft"),
    ("secondary_sidebar_bg_color", "glass.cloud"),
    ("secondary_sidebar_fg_color", "ink.ink-90"),
    ("secondary_sidebar_backdrop_color", "glass.cloud"),
    ("secondary_sidebar_shade_color", "line.line-soft"),
    ("card_bg_color", "glass.cloud"),
    ("card_fg_color", "ink.ink-90"),
    ("card_shade_color", "line.line-soft"),
    ("dialog_bg_color", "glass.cloud"),
    ("dialog_fg_color", "ink.ink-90"),
    ("popover_bg_color", "glass.cloud"),
    ("popover_fg_color", "ink.ink-90"),
    ("popover_shade_color", "line.line-soft"),
    ("thumbnail_bg_color", "glass.cloud"),
    ("thumbnail_fg_color", "ink.ink-90"),
    ("shade_color", "line.line-soft"),
    ("scrollbar_outline_color", "glass.glass-edge-soft"),
];

/// The theme stylesheet: one `@define-color jf_*` per Misty colour, then
/// libadwaita's colours pointed at them.
pub fn theme_css(colors: &Colors) -> String {
    let mut css = String::with_capacity(colors.len() * 48 + ADWAITA.len() * 48);
    for (name, &rgba) in colors {
        let _ = writeln!(css, "@define-color {} {};", color_name(name), css_color(rgba));
    }
    for (adw, misty) in ADWAITA {
        if colors.contains_key(*misty) {
            let _ = writeln!(css, "@define-color {adw} @{};", color_name(misty));
        }
    }
    css
}

/// Whether GTK draws a tinted shadow as a glow: the renderers for graphics
/// cards of GTK 4.14.0 to 4.14.5 (Ubuntu 24.04 has 4.14.5) take a blurred
/// shadow's red, green and blue as they are, without its transparency. Black
/// ones come out right.
pub fn shadows_glow(gtk: (u32, u32, u32), renderer: &str) -> bool {
    matches!(gtk, (4, 14, 0..=5)) && matches!(renderer, "GskNglRenderer" | "GskVulkanRenderer")
}

/// The theme's colours for such a renderer: the shadows black, and as dark on
/// the field as the tinted ones.
pub fn black_shadows(mut colors: Colors) -> Colors {
    let luma = |[r, g, b, _]: [u8; 4]| 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
    let field = colors.get("field.sky").map_or(255.0, |c| luma(*c)).max(1.0);
    for (name, color) in &mut colors {
        if name.starts_with("elevation.shadow-") {
            let darkens = (1.0 - luma(*color) / field).clamp(0.0, 1.0);
            *color = [0, 0, 0, (f64::from(color[3]) * darkens).round() as u8];
        }
    }
    colors
}

/// How glass surfaces are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glass {
    /// Tinted backdrop blur (CSS `backdrop-filter`, GTK 4.22 and later).
    Live,
    /// Solid Cloud (Misty MAT-08): older GTK, high contrast, reduced effects.
    Solid,
}

/// Live glass needs GTK 4.22 and is off under high contrast, reduced
/// effects, or with animations off (ADR-0006).
pub fn glass(gtk_minor: u32, high_contrast: bool, reduce_effects: bool, animations: bool) -> Glass {
    if gtk_minor >= 22 && !high_contrast && !reduce_effects && animations {
        Glass::Live
    } else {
        Glass::Solid
    }
}

/// The layers of a shadow token (`elevation.shadow-2`) as the stylesheets draw
/// them, for what draws one itself: the colour's name, the share of it, and how far
/// it falls to the side and down, its blur and its spread.
pub fn shadow(path: &str, dark: bool) -> Vec<(String, f32, [f64; 4])> {
    use jf_tokens::elevation::{SHADOW_1, SHADOW_2, SHADOW_3};
    let token = match path {
        "elevation.shadow-1" => &SHADOW_1,
        "elevation.shadow-3" => &SHADOW_3,
        _ => &SHADOW_2,
    };
    let layers = if dark { token.dark } else { token.light };
    layers
        .iter()
        .enumerate()
        .map(|(i, layer)| {
            let own = [layer.x, layer.y, layer.blur, layer.spread].map(f64::from);
            match crate::logic::tokens_css::drawn(path, i) {
                Some([drop, blur, spread, share]) => {
                    (layer.color.to_owned(), share as f32, [0.0, drop, blur, spread])
                }
                None => (layer.color.to_owned(), 1.0, own),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shadow_drawn_by_hand_is_the_stylesheets() {
        let light = shadow("elevation.shadow-2", false);
        assert_eq!(light.len(), 2);
        assert_eq!(
            light[0],
            ("elevation.shadow-2.0".into(), 1.0, [0.0, 2.0, 6.0, 0.0])
        );
        assert_eq!(light[1].2, [0.0, 22.0, 48.0, -24.0]);
        // The one GTK draws wrongly has the stylesheets' numbers.
        let large = shadow("elevation.shadow-3", true);
        assert_eq!((large[1].1, large[1].2), (0.5, [0.0, 26.0, 36.0, -6.0]));
    }

    #[test]
    fn shadows_are_black_where_gtk_would_make_them_glow() {
        assert!(shadows_glow((4, 14, 5), "GskNglRenderer"));
        assert!(shadows_glow((4, 14, 0), "GskVulkanRenderer"));
        // Its older renderer, without a graphics card, and the later versions.
        assert!(!shadows_glow((4, 14, 5), "GskGLRenderer"));
        assert!(!shadows_glow((4, 14, 5), "GskCairoRenderer"));
        assert!(!shadows_glow((4, 14, 6), "GskNglRenderer"));
        assert!(!shadows_glow((4, 16, 0), "GskNglRenderer"));

        let mut c = colors();
        c.insert("elevation.shadow-1.1".into(), [20, 47, 75, 56]);
        c.insert("elevation.scrim".into(), [11, 23, 35, 76]);
        let black = black_shadows(c.clone());
        let [r, g, b, a] = black["elevation.shadow-1.1"];
        assert_eq!([r, g, b], [0, 0, 0]);
        // What each takes from the field's light, which is what one sees.
        let darker = |[r, g, b, a]: [u8; 4]| {
            let of = |x: u8, y: u8| f64::from(a) / 255.0 * (f64::from(y) - f64::from(x));
            0.2126 * of(r, 238) + 0.7152 * of(g, 243) + 0.0722 * of(b, 249)
        };
        assert!((darker([r, g, b, a]) - darker(c["elevation.shadow-1.1"])).abs() < 0.6);
        // Nothing else changes; the scrim is no shadow.
        assert_eq!(black["elevation.scrim"], c["elevation.scrim"]);
        assert_eq!(black["ink.ink-90"], c["ink.ink-90"]);
    }

    fn colors() -> Colors {
        let mut c = Colors::new();
        c.insert("ink.ink-90".into(), [16, 24, 32, 235]);
        c.insert("field.sky".into(), [238, 243, 249, 255]);
        c.insert("accent.accent".into(), [0, 89, 167, 255]);
        c
    }

    #[test]
    fn css_colours() {
        assert_eq!(css_color([1, 2, 3, 255]), "rgb(1,2,3)");
        assert_eq!(css_color([16, 24, 32, 235]), "rgba(16,24,32,0.9216)");
        assert_eq!(css_color([0, 0, 0, 0]), "rgba(0,0,0,0)");
    }

    #[test]
    fn mixes() {
        assert_eq!(mix([0, 0, 0, 0], [200, 100, 50, 255], 0.5), [100, 50, 25, 128]);
        assert_eq!(mix([9, 9, 9, 9], [1, 1, 1, 1], 7.0), [1, 1, 1, 1]);
        let mut to = colors();
        to.insert("new.colour".into(), [5, 5, 5, 5]);
        let m = mix_maps(&colors(), &to, 0.3);
        assert_eq!(m["ink.ink-90"], [16, 24, 32, 235]);
        assert_eq!(m["new.colour"], [5, 5, 5, 5], "no start colour: shown at once");
    }

    #[test]
    fn stylesheet_defines_misty_then_adwaita_colours() {
        let css = theme_css(&colors());
        assert!(css.contains("@define-color jf_ink_90 rgba(16,24,32,0.9216);"));
        assert!(css.contains("@define-color jf_sky rgb(238,243,249);"));
        assert!(css.contains("@define-color window_bg_color @jf_sky;"));
        assert!(css.contains("@define-color accent_bg_color @jf_accent;"));
        // Colours the theme lacks are not referenced.
        assert!(!css.contains("card_bg_color"));
    }

    #[test]
    fn every_adwaita_colour_points_at_a_core_colour() {
        let theme = jf_core::theme::theme_for_artwork(None);
        for (adw, misty) in ADWAITA {
            assert!(theme.light.colors.contains_key(*misty), "{adw} -> {misty}");
        }
    }

    #[test]
    fn glass_needs_new_gtk_and_no_reduction() {
        assert_eq!(glass(22, false, false, true), Glass::Live);
        assert_eq!(glass(24, false, false, true), Glass::Live);
        assert_eq!(glass(14, false, false, true), Glass::Solid);
        assert_eq!(glass(24, true, false, true), Glass::Solid);
        assert_eq!(glass(24, false, true, true), Glass::Solid);
        assert_eq!(glass(24, false, false, false), Glass::Solid);
    }
}
