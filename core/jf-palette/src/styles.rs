//! Glass styles (ADR-0039, Jellyfesh Pro): Standard, Clear, Frosted, Smoked, Milky and Deep, as
//! recipes over Misty's grades, from the `glass-styles` tokens.
//!
//! A recipe scales each grade's tint alpha and blur, sets the saturation behind the glass, and
//! may name a theme colour that tints the glass in place of each grade's own tint (its colour
//! only: the alpha stays the grade's, scaled). The Transparency setting ([`crate::glass_alpha`])
//! and Customize's Glass apply after the recipe, and Reduce Motion and Transparency still makes
//! glass solid Cloud. Platforms whose materials come in thicknesses (macOS) move by
//! [`GlassRecipe::thickness`] steps instead of setting a blur radius.

use jf_tokens::glass_styles as t;
use serde::{Deserialize, Serialize};

/// A glass style, chosen in Settings › Appearance › Transparency (Jellyfesh Pro).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassStyle {
    /// Misty's grades as they are.
    #[default]
    Standard,
    /// A thin tint over a light blur.
    Clear,
    /// A heavy, cool blur under a fuller tint.
    Frosted,
    /// A grey tint that mutes the colours behind it.
    Smoked,
    /// A soft, nearly opaque fill.
    Milky,
    /// The deepest blur and the richest colour.
    Deep,
}

impl GlassStyle {
    /// Every style, in the order Settings lists them.
    pub const ALL: [GlassStyle; 6] = [
        GlassStyle::Standard,
        GlassStyle::Clear,
        GlassStyle::Frosted,
        GlassStyle::Smoked,
        GlassStyle::Milky,
        GlassStyle::Deep,
    ];
}

/// How a style draws Misty's glass grades.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GlassRecipe {
    /// Each grade's tint alpha × this, before the Transparency setting ([`styled_alpha`]).
    pub alpha: f32,
    /// Each grade's blur radius × this.
    pub blur: f32,
    /// The saturation behind the glass (1 leaves the colours as they are; Misty's is 1.75).
    pub saturation: f32,
    /// The theme colour (a `Theme` key such as `glass-styles.smoke`) whose colour tints every
    /// grade, or `None` for each grade's own tint (`glass.tint-clear`, `-mist`, `-veil`).
    pub tint: Option<&'static str>,
    /// For materials that come in thicknesses: steps thicker (positive) or thinner (negative)
    /// than the grade's usual one.
    pub thickness: i8,
}

/// The recipe of `style`.
pub fn glass_recipe(style: GlassStyle) -> GlassRecipe {
    let recipe = |alpha, blur, saturation, tint, thickness| GlassRecipe {
        alpha,
        blur,
        saturation,
        tint,
        thickness,
    };
    match style {
        GlassStyle::Standard => recipe(t::STANDARD_ALPHA, t::STANDARD_BLUR, t::STANDARD_SAT, None, 0),
        GlassStyle::Clear => recipe(t::CLEAR_ALPHA, t::CLEAR_BLUR, t::CLEAR_SAT, None, -1),
        GlassStyle::Frosted => recipe(t::FROSTED_ALPHA, t::FROSTED_BLUR, t::FROSTED_SAT, None, 1),
        GlassStyle::Smoked => recipe(
            t::SMOKED_ALPHA,
            t::SMOKED_BLUR,
            t::SMOKED_SAT,
            Some(t::SMOKE.name),
            0,
        ),
        GlassStyle::Milky => recipe(t::MILKY_ALPHA, t::MILKY_BLUR, t::MILKY_SAT, Some(t::MILK.name), 2),
        GlassStyle::Deep => recipe(t::DEEP_ALPHA, t::DEEP_BLUR, t::DEEP_SAT, Some(t::DEEP.name), 1),
    }
}

/// A grade's tint alpha in `style`, before the Transparency setting: the grade's alpha × the
/// recipe's, at most 1. A NaN alpha reads as clear (0).
pub fn styled_alpha(grade_alpha: f32, style: GlassStyle) -> f32 {
    let alpha = if grade_alpha.is_finite() {
        grade_alpha.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (alpha * glass_recipe(style).alpha).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, composite, contrast_ratio, resolve_color, resolve_theme};

    #[test]
    fn standard_is_mistys_glass() {
        let r = glass_recipe(GlassStyle::Standard);
        assert_eq!((r.alpha, r.blur, r.tint, r.thickness), (1.0, 1.0, None, 0));
        assert_eq!(r.saturation, jf_tokens::glass::GLASS_SAT);
        assert_eq!(GlassStyle::default(), GlassStyle::Standard);
    }

    #[test]
    fn every_style_is_distinct() {
        let recipes: Vec<_> = GlassStyle::ALL.iter().map(|s| glass_recipe(*s)).collect();
        for (i, a) in recipes.iter().enumerate() {
            for b in &recipes[i + 1..] {
                let same = (a.alpha - b.alpha).abs() < 0.05
                    && (a.blur - b.blur).abs() < 0.05
                    && (a.saturation - b.saturation).abs() < 0.05
                    && a.tint == b.tint;
                assert!(!same, "{a:?} and {b:?} look alike");
            }
        }
        // Clear is the clearest and thinnest, Deep the most blurred and saturated, Milky the
        // most opaque, Smoked the only one that mutes colour.
        let by = |s| glass_recipe(s);
        assert!(by(GlassStyle::Clear).alpha < 1.0 && by(GlassStyle::Clear).blur < 1.0);
        assert!(
            GlassStyle::ALL
                .iter()
                .all(|s| by(*s).blur <= by(GlassStyle::Deep).blur)
        );
        assert!(
            GlassStyle::ALL
                .iter()
                .all(|s| by(*s).saturation <= by(GlassStyle::Deep).saturation)
        );
        assert!(
            GlassStyle::ALL
                .iter()
                .all(|s| by(*s).alpha <= by(GlassStyle::Milky).alpha)
        );
        assert!(
            GlassStyle::ALL
                .iter()
                .all(|s| (by(*s).saturation < 1.0) == (*s == GlassStyle::Smoked))
        );
    }

    #[test]
    fn tints_are_theme_colours() {
        let theme = resolve_theme(30.0, Appearance::Light);
        for style in GlassStyle::ALL {
            if let Some(key) = glass_recipe(style).tint {
                assert!(theme.color(key).is_some(), "{key} is not in the theme");
            }
        }
    }

    #[test]
    fn styled_alpha_stays_in_range() {
        assert_eq!(styled_alpha(0.42, GlassStyle::Standard), 0.42);
        assert!((styled_alpha(0.42, GlassStyle::Clear) - 0.231).abs() < 1e-6);
        assert_eq!(styled_alpha(0.9, GlassStyle::Milky), 1.0);
        assert_eq!(styled_alpha(f32::NAN, GlassStyle::Frosted), 0.0);
        assert_eq!(styled_alpha(-1.0, GlassStyle::Deep), 0.0);
    }

    /// Smoked darkens the light appearance, so its grey must stay light enough: ink-90 over
    /// Veil's smoke on the darkest pixel a light backdrop may have (`backdrop.l-band-light`'s
    /// low end) still reads at 4.5:1, at every hue.
    #[test]
    fn ink_reads_on_smoked_glass() {
        let low = jf_tokens::backdrop::L_BAND_LIGHT[0];
        for hue in (0..360).step_by(15) {
            let hue = hue as f32;
            let bg = crate::oklch_to_srgb(low, 0.0, 0.0);
            let smoke = resolve_color(&jf_tokens::glass_styles::SMOKE, hue, Appearance::Light);
            let alpha = styled_alpha(jf_tokens::glass::GLASS_ALPHA_VEIL.light, GlassStyle::Smoked);
            let glass = composite([smoke[0], smoke[1], smoke[2], (alpha * 255.0) as u8], bg);
            let ink = resolve_color(&jf_tokens::ink::INK_90, hue, Appearance::Light);
            let ratio = contrast_ratio(composite(ink, glass), glass);
            assert!(ratio >= 4.5, "hue {hue}: {ratio}");
        }
    }
}
