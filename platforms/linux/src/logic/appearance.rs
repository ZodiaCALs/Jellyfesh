//! Preferences → Appearance (design-controls.md, "Preferences →
//! Appearance"): the accent swatches and the custom hue, the transparency
//! slider, and the segmented controls' choices, as settings values. The
//! core keeps every value (`SetSettings`); these functions only map
//! controls to settings and back.

use jf_core::{
    AppearancePref, FluidMotion, GlassStyle, HomeLayout, HueSource, LYRICS_SCALE_MAX, LYRICS_SCALE_MIN,
    LYRICS_SCALE_STEP, LyricsAlign, Navigation, NowPlayingBackground, PanelMaterial,
};

/// The accent swatches' hues in the order shown: blue, sky, teal, green,
/// lime, amber, orange, red, pink, violet.
pub const ACCENT_HUES: [f32; 10] = [250.0, 210.0, 180.0, 150.0, 120.0, 60.0, 30.0, 0.0, 330.0, 290.0];

/// A hue in degrees, wrapped into 0 ≤ h < 360.
pub fn wrap_hue(hue: f64) -> f32 {
    if !hue.is_finite() {
        return 0.0;
    }
    let h = hue.rem_euclid(360.0);
    // rem_euclid of a value just under 0 can round up to 360.
    if h >= 360.0 { 0.0 } else { h as f32 }
}

/// The hue the custom slider (0 to 360) stands for, in whole degrees.
pub fn slider_hue(value: f64) -> f32 {
    wrap_hue(value.round())
}

/// The swatch showing `hue` (within half a degree), if any.
pub fn swatch_index(hue: f32) -> Option<usize> {
    let h = wrap_hue(f64::from(hue));
    ACCENT_HUES.iter().position(|&s| {
        let d = (s - h).abs();
        d.min(360.0 - d) < 0.5
    })
}

/// Whether the accent follows the artwork ("Follow the artwork" on).
pub fn follows_artwork(source: &HueSource) -> bool {
    matches!(source, HueSource::Artwork)
}

/// The hue the custom slider and the preview show: the fixed hue, or the
/// theme's current hue while the accent follows the artwork.
pub fn shown_hue(source: &HueSource, theme_hue: Option<f32>) -> f32 {
    match source {
        HueSource::Fixed { hue } => wrap_hue(f64::from(*hue)),
        HueSource::Artwork => wrap_hue(f64::from(theme_hue.unwrap_or(jf_tokens::DEFAULT_HUE))),
    }
}

/// The hue source when "Follow the artwork" is switched: off keeps the
/// hue on screen, so the colours do not jump.
pub fn hue_source_for(follow: bool, shown: f32) -> HueSource {
    if follow {
        HueSource::Artwork
    } else {
        HueSource::Fixed {
            hue: wrap_hue(f64::from(shown)),
        }
    }
}

/// Transparency as a whole percentage, 0 (Solid) to 100 (Clear).
pub fn transparency_percent(transparency: f32) -> u32 {
    let t = if transparency.is_finite() {
        transparency
    } else {
        0.5
    };
    (t.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// The transparency setting for a slider at `percent`.
pub fn transparency_from_percent(percent: f64) -> f32 {
    if !percent.is_finite() {
        return 0.5;
    }
    ((percent.round() / 100.0).clamp(0.0, 1.0)) as f32
}

/// The transparency glass is drawn with: the setting, or solid with
/// "Reduce motion and transparency" or high contrast (Misty MAT-08).
pub fn glass_transparency(setting: f32, reduce: bool, high_contrast: bool) -> f32 {
    if reduce || high_contrast {
        0.0
    } else if setting.is_finite() {
        setting.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

/// Theme: System · Light · Dark.
pub fn appearance_index(pref: AppearancePref) -> u32 {
    match pref {
        AppearancePref::System => 0,
        AppearancePref::Light => 1,
        AppearancePref::Dark => 2,
    }
}

pub fn appearance_at(index: u32) -> AppearancePref {
    match index {
        1 => AppearancePref::Light,
        2 => AppearancePref::Dark,
        _ => AppearancePref::System,
    }
}

/// Layout › Navigation (v0.1.2, ADR-0050), in the order of its pictures.
pub const NAVIGATIONS: [Navigation; 3] = [Navigation::Sidebar, Navigation::TopBar, Navigation::Rail];

/// Layout › Home, in the segmented control's order.
pub const HOME_LAYOUTS: [HomeLayout; 2] = [HomeLayout::Shelves, HomeLayout::Compact];

/// Now Playing Backdrop (v0.0.10): Artwork · Blurred Cover · Misty, and
/// from v0.1.1 Fluid (ADR-0039, Jellyfesh Pro).
pub fn background_index(background: NowPlayingBackground) -> u32 {
    match background {
        NowPlayingBackground::Artwork => 0,
        NowPlayingBackground::BlurredCover => 1,
        NowPlayingBackground::Misty => 2,
        NowPlayingBackground::Fluid => 3,
    }
}

pub fn background_at(index: u32) -> NowPlayingBackground {
    match index {
        1 => NowPlayingBackground::BlurredCover,
        2 => NowPlayingBackground::Misty,
        3 => NowPlayingBackground::Fluid,
        _ => NowPlayingBackground::Artwork,
    }
}

/// Glass Style (ADR-0039): Standard · Clear · Frosted · Smoked · Milky · Deep.
pub fn glass_style_index(style: GlassStyle) -> u32 {
    GlassStyle::ALL.iter().position(|s| *s == style).unwrap_or(0) as u32
}

pub fn glass_style_at(index: u32) -> GlassStyle {
    GlassStyle::ALL.get(index as usize).copied().unwrap_or_default()
}

/// Fluid Motion (ADR-0039): Calm · Flowing · Lively.
pub fn fluid_motion_index(motion: FluidMotion) -> u32 {
    FluidMotion::ALL.iter().position(|m| *m == motion).unwrap_or(1) as u32
}

pub fn fluid_motion_at(index: u32) -> FluidMotion {
    FluidMotion::ALL.get(index as usize).copied().unwrap_or_default()
}

/// Lyrics Size's slider, in percent: from, to and the step between two
/// sizes (ADR-0059: 60 % to 200 % in steps of 5).
pub fn lyrics_percents() -> (f64, f64, f64) {
    let percent = |scale: f32| f64::from(lyrics_percent(scale));
    (
        percent(LYRICS_SCALE_MIN),
        percent(LYRICS_SCALE_MAX),
        percent(LYRICS_SCALE_STEP),
    )
}

/// A lyrics size in whole percent.
pub fn lyrics_percent(scale: f32) -> u32 {
    (f64::from(scale) * 100.0).round() as u32
}

/// The lyrics size for a slider at `percent`, on a step; 1 for no number.
pub fn lyrics_scale_at(percent: f64) -> f32 {
    let (from, to, step) = lyrics_percents();
    if !percent.is_finite() {
        return 1.0;
    }
    (((percent / step).round() * step).clamp(from, to) / 100.0) as f32
}

/// Lyrics alignment: Start · Centre.
pub fn lyrics_align_index(align: LyricsAlign) -> u32 {
    match align {
        LyricsAlign::Start => 0,
        LyricsAlign::Center => 1,
    }
}

pub fn lyrics_align_at(index: u32) -> LyricsAlign {
    if index == 1 {
        LyricsAlign::Center
    } else {
        LyricsAlign::Start
    }
}

/// Panel Material (Settings › Appearance › Transparency, the core's
/// `Settings::panel_material`): Solid, Frosted, in the segmented control's
/// order.
pub fn panel_index(material: PanelMaterial) -> u32 {
    match material {
        PanelMaterial::Solid => 0,
        PanelMaterial::Frosted => 1,
    }
}

pub fn panel_at(index: u32) -> PanelMaterial {
    if index == 1 {
        PanelMaterial::Frosted
    } else {
        PanelMaterial::Solid
    }
}

/// A Panel Material in words ("solid", "frosted"), as this device kept it
/// before the core's settings had it, and as scripted runs name it.
pub fn panel_named(text: &str) -> PanelMaterial {
    if text.trim() == "frosted" {
        PanelMaterial::Frosted
    } else {
        PanelMaterial::Solid
    }
}

/// Whether menus and popovers stay solid whatever is chosen: under Reduce
/// Motion and Transparency, the system's high contrast, on a display that
/// cannot show through a window (no compositing), and where the glass has
/// no live blur (GTK before 4.22, or glass turned solid): Frosted is a fill
/// over Veil's blur, never the fill alone (docs/ui.md, "Panel Material").
pub fn panels_solid_only(reduce: bool, high_contrast: bool, composited: bool, live_blur: bool) -> bool {
    reduce || high_contrast || !composited || !live_blur
}

/// The material menus open on now.
pub fn panel_material_in_use(choice: PanelMaterial, solid_only: bool) -> PanelMaterial {
    if solid_only { PanelMaterial::Solid } else { choice }
}

/// Settings › Appearance › Animations, in the order they are shown.
pub const ANIMATIONS: [jf_core::Animations; 3] = [
    jf_core::Animations::Lively,
    jf_core::Animations::Calm,
    jf_core::Animations::Off,
];

/// What is said under the choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovementNote {
    /// What the levels are.
    Levels,
    /// Why things only fade: the system asks for it, or Reduce Motion and
    /// Transparency is on.
    System,
    Reduced,
}

/// The note for the choice; with Off nothing moves whatever is asked for.
pub fn movement_note(chosen: jf_core::Animations, system: bool, reduce_effects: bool) -> MovementNote {
    match chosen {
        jf_core::Animations::Off => MovementNote::Levels,
        _ if system => MovementNote::System,
        _ if reduce_effects => MovementNote::Reduced,
        _ => MovementNote::Levels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_under_the_animations() {
        use jf_core::Animations::{Calm, Lively, Off};
        assert_eq!(ANIMATIONS[0], jf_core::Animations::default());
        assert_eq!(movement_note(Lively, false, false), MovementNote::Levels);
        assert_eq!(movement_note(Calm, true, true), MovementNote::System);
        assert_eq!(movement_note(Lively, false, true), MovementNote::Reduced);
        assert_eq!(movement_note(Off, true, true), MovementNote::Levels);
    }

    #[test]
    fn panels_are_solid_unless_frosted_is_chosen_and_allowed() {
        assert_eq!(panel_named("frosted\n"), PanelMaterial::Frosted);
        assert_eq!(panel_named("glass"), PanelMaterial::Solid);
        for m in [PanelMaterial::Solid, PanelMaterial::Frosted] {
            assert_eq!(panel_at(panel_index(m)), m);
        }
        let frosted = PanelMaterial::Frosted;
        assert_eq!(
            panel_material_in_use(frosted, panels_solid_only(false, false, true, true)),
            frosted
        );
        // Reduce Motion and Transparency, high contrast, no compositing, no
        // live blur (GTK before 4.22).
        for (reduce, contrast, composited, live) in [
            (true, false, true, true),
            (false, true, true, true),
            (false, false, false, true),
            (false, false, true, false),
        ] {
            assert_eq!(
                panel_material_in_use(frosted, panels_solid_only(reduce, contrast, composited, live)),
                PanelMaterial::Solid
            );
        }
    }

    #[test]
    fn the_backdrop_choices_in_order() {
        for i in 0..4 {
            assert_eq!(background_index(background_at(i)), i);
        }
        assert_eq!(background_at(1), NowPlayingBackground::BlurredCover);
        assert_eq!(background_at(3), NowPlayingBackground::Fluid);
        assert_eq!(background_at(9), NowPlayingBackground::Artwork);
        for i in 0..6 {
            assert_eq!(glass_style_index(glass_style_at(i)), i);
        }
        assert_eq!(glass_style_at(4), GlassStyle::Milky);
        assert_eq!(glass_style_at(99), GlassStyle::Standard);
        assert_eq!(fluid_motion_at(0), FluidMotion::Calm);
        assert_eq!(fluid_motion_index(FluidMotion::Lively), 2);
        assert_eq!(fluid_motion_at(7), FluidMotion::Flowing);
    }

    #[test]
    fn swatches_are_the_ten_hues_of_the_spec() {
        assert_eq!(ACCENT_HUES.len(), 10);
        assert_eq!(swatch_index(250.0), Some(0));
        assert_eq!(swatch_index(0.0), Some(7));
        assert_eq!(swatch_index(359.8), Some(7));
        assert_eq!(swatch_index(290.3), Some(9));
        assert_eq!(swatch_index(291.0), None);
        assert_eq!(swatch_index(-110.0), Some(0));
    }

    #[test]
    fn hues_wrap_into_a_circle() {
        assert_eq!(wrap_hue(360.0), 0.0);
        assert_eq!(wrap_hue(-30.0), 330.0);
        assert_eq!(wrap_hue(725.0), 5.0);
        assert_eq!(wrap_hue(f64::NAN), 0.0);
        assert_eq!(slider_hue(359.6), 0.0);
        assert_eq!(slider_hue(42.4), 42.0);
    }

    #[test]
    fn following_the_artwork_keeps_the_hue_on_screen() {
        assert!(follows_artwork(&HueSource::Artwork));
        assert!(!follows_artwork(&HueSource::Fixed { hue: 30.0 }));
        assert_eq!(shown_hue(&HueSource::Fixed { hue: 400.0 }, Some(10.0)), 40.0);
        assert_eq!(shown_hue(&HueSource::Artwork, Some(18.0)), 18.0);
        assert_eq!(shown_hue(&HueSource::Artwork, None), jf_tokens::DEFAULT_HUE);
        assert_eq!(hue_source_for(false, 18.0), HueSource::Fixed { hue: 18.0 });
        assert_eq!(hue_source_for(true, 18.0), HueSource::Artwork);
    }

    #[test]
    fn transparency_is_a_percentage() {
        assert_eq!(transparency_percent(0.5), 50);
        assert_eq!(transparency_percent(0.0), 0);
        assert_eq!(transparency_percent(1.0), 100);
        assert_eq!(transparency_percent(7.0), 100);
        assert_eq!(transparency_percent(f32::NAN), 50);
        assert_eq!(transparency_from_percent(50.0), 0.5);
        assert_eq!(transparency_from_percent(33.4), 0.33);
        assert_eq!(transparency_from_percent(150.0), 1.0);
        assert_eq!(transparency_from_percent(f64::NAN), 0.5);
    }

    #[test]
    fn reduced_transparency_and_high_contrast_make_glass_solid() {
        assert_eq!(glass_transparency(0.8, false, false), 0.8);
        assert_eq!(glass_transparency(0.8, true, false), 0.0);
        assert_eq!(glass_transparency(0.8, false, true), 0.0);
        assert_eq!(glass_transparency(f32::NAN, false, false), 0.5);
        assert_eq!(glass_transparency(-1.0, false, false), 0.0);
    }

    #[test]
    fn segmented_choices_round_trip() {
        for i in 0..3 {
            assert_eq!(appearance_index(appearance_at(i)), i);
        }
        for i in 0..2 {
            assert_eq!(lyrics_align_index(lyrics_align_at(i)), i);
        }
        assert_eq!(appearance_at(9), AppearancePref::System);
    }

    #[test]
    fn the_lyrics_size_goes_in_steps_of_five_percent() {
        assert_eq!(lyrics_percents(), (60.0, 200.0, 5.0));
        for percent in (60..=200).step_by(5) {
            assert_eq!(lyrics_percent(lyrics_scale_at(f64::from(percent))), percent);
        }
        assert_eq!(lyrics_percent(lyrics_scale_at(117.6)), 120);
        assert_eq!(lyrics_percent(lyrics_scale_at(10.0)), 60);
        assert_eq!(lyrics_percent(lyrics_scale_at(900.0)), 200);
        assert_eq!(lyrics_scale_at(f64::NAN), 1.0);
    }
}
