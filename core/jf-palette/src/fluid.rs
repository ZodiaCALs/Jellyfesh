//! The Fluid backdrop (ADR-0039, Jellyfesh Pro): soft glows in four colours of the artwork,
//! drifting slowly over the first of them behind Now Playing.
//!
//! * [`fluid_palette`] picks the four colours: the artwork's most prominent distinct colour
//!   clusters (or, for a cover with fewer, neighbours of its strongest hue), each moved into the
//!   backdrop's lightness band for the appearance (`backdrop.l-band-light` and `l-band-dark`)
//!   with its chroma capped (`fluid-backdrop.chroma-*`), so ink-90 keeps 4.5:1 over every colour
//!   and over the half-way mix of any two (gradients blend them). Without artwork the field's own
//!   colours at the theme's hue are used ([`fluid_palette_for_hue`]).
//! * [`fluid_spec`] says how the glows move for a motion preset: where each glow rests, its
//!   radius, and a closed path of keyframes it goes round once per period. Every app animates
//!   these with its compositor (Core Animation, Windows composition, Compose layers, CSS
//!   animations), so the work per frame is the GPU's; only GTK steps them itself.

use image::DynamicImage;
use jf_tokens::{backdrop, brand, fluid_backdrop as t};
use serde::{Deserialize, Serialize};

use crate::backdrop::{ink_reads, least_readable_ink};
use crate::color::{normalize_hue, oklab_to_linear_srgb};
use crate::{Appearance, PaletteError, resolve_color, srgb_to_oklch, to_rgba8};

/// How many colours the Fluid backdrop uses: the base (first) and three glows.
pub const FLUID_COLORS: usize = 4;

/// How the Fluid backdrop moves (Settings › Appearance › Fluid Motion).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FluidMotion {
    /// Slow and close: a round takes about a minute.
    Calm,
    /// The default.
    #[default]
    Flowing,
    /// Quicker, wider drifts.
    Lively,
}

impl FluidMotion {
    /// Every preset, slowest first.
    pub const ALL: [FluidMotion; 3] = [FluidMotion::Calm, FluidMotion::Flowing, FluidMotion::Lively];

    /// One round of a glow's path, in ms (before each glow's own factor).
    pub fn period_ms(self) -> u32 {
        match self {
            FluidMotion::Calm => t::CALM_PERIOD_MS,
            FluidMotion::Flowing => t::FLOWING_PERIOD_MS,
            FluidMotion::Lively => t::LIVELY_PERIOD_MS,
        }
    }

    /// How far a glow travels from where it rests, a share of the window's longer side.
    pub fn travel(self) -> f32 {
        match self {
            FluidMotion::Calm => t::CALM_TRAVEL,
            FluidMotion::Flowing => t::FLOWING_TRAVEL,
            FluidMotion::Lively => t::LIVELY_TRAVEL,
        }
    }
}

/// The Fluid backdrop's colours for both appearances, 8-bit sRGB with alpha (always opaque):
/// the base first, then the three glows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FluidPalette {
    pub light: [[u8; 4]; FLUID_COLORS],
    pub dark: [[u8; 4]; FLUID_COLORS],
}

/// Clusters looked for in the artwork.
const CLUSTERS: usize = 6;
/// Two picked colours differ at least this much (OKLab distance), or the second is left out.
const DISTINCT: f32 = 0.06;
/// Hue steps (degrees) for the colours a cover with fewer distinct ones lacks.
const NEIGHBOURS: [f32; 3] = [32.0, -32.0, 64.0];
/// Chroma a grey cover's colours get, in the theme's fallback hue.
const GREY_CHROMA: f32 = 0.03;

/// The Fluid backdrop's colours for `img`, or for `fallback_hue` when it has no opaque pixel.
pub fn fluid_palette(img: &DynamicImage, fallback_hue: f32) -> FluidPalette {
    let clusters = crate::hue::clusters(img, CLUSTERS);
    if clusters.is_empty() {
        return fluid_palette_for_hue(fallback_hue);
    }
    // OKLCH of each cluster, most prominent first; a nearly grey cover keeps its lightness in
    // the fallback hue with a little chroma, so it still moves in colour.
    let grey = clusters
        .iter()
        .all(|(lab, _)| lab[1].hypot(lab[2]) < brand::HUE_MIN_CHROMA);
    let lch = |lab: [f32; 3]| -> [f32; 3] {
        let c = lab[1].hypot(lab[2]);
        if grey {
            [lab[0], GREY_CHROMA, normalize_hue(fallback_hue)]
        } else {
            [lab[0], c, normalize_hue(lab[2].atan2(lab[1]).to_degrees())]
        }
    };
    let mut picked: Vec<[f32; 3]> = Vec::with_capacity(FLUID_COLORS);
    for (lab, _) in &clusters {
        let colour = lch(*lab);
        if picked.iter().all(|p| distance(*p, colour) >= DISTINCT) {
            picked.push(colour);
        }
        if picked.len() == FLUID_COLORS {
            break;
        }
    }
    // Fewer distinct colours than four: neighbours of the most colourful one in hue.
    let strongest = picked
        .iter()
        .copied()
        .max_by(|a, b| a[1].total_cmp(&b[1]))
        .unwrap_or([0.5, GREY_CHROMA, fallback_hue]);
    let mut step = NEIGHBOURS.iter().cycle();
    while picked.len() < FLUID_COLORS {
        let offset = step.next().copied().unwrap_or(32.0);
        let lightness = (strongest[0] + offset.signum() * 0.06).clamp(0.0, 1.0);
        picked.push([
            lightness,
            strongest[1].max(GREY_CHROMA),
            normalize_hue(strongest[2] + offset),
        ]);
    }
    let colours: [[f32; 3]; FLUID_COLORS] = [picked[0], picked[1], picked[2], picked[3]];
    FluidPalette {
        light: banded(colours, Appearance::Light),
        dark: banded(colours, Appearance::Dark),
    }
}

/// The Fluid backdrop's colours for artwork bytes (JPEG or PNG), with `brand.hue-fallback` for
/// a cover with no opaque pixel.
pub fn fluid_palette_from_bytes(bytes: &[u8]) -> Result<FluidPalette, PaletteError> {
    let img = image::load_from_memory(bytes)?;
    Ok(fluid_palette(&img, brand::HUE_FALLBACK))
}

/// The Fluid backdrop's colours without artwork: the field's sky and its three aurora colours at
/// `hue`, in the same bands.
pub fn fluid_palette_for_hue(hue: f32) -> FluidPalette {
    let field = |appearance| {
        let defs = [
            &jf_tokens::field::SKY,
            &jf_tokens::field::AURORA_1,
            &jf_tokens::field::AURORA_2,
            &jf_tokens::field::AURORA_3,
        ];
        defs.map(|def| {
            let [r, g, b, _] = resolve_color(def, hue, appearance);
            let o = srgb_to_oklch([r, g, b].map(|v| f32::from(v) / 255.0));
            [o.l, o.c, o.h]
        })
    };
    FluidPalette {
        light: banded(field(Appearance::Light), Appearance::Light),
        dark: banded(field(Appearance::Dark), Appearance::Dark),
    }
}

/// OKLab distance between two OKLCH colours.
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let lab = |[l, c, h]: [f32; 3]| {
        let h = h.to_radians();
        [l, c * h.cos(), c * h.sin()]
    };
    let (a, b) = (lab(a), lab(b));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The colours moved into the appearance's lightness band, their chroma capped and kept inside
/// sRGB, then pushed away from the ink until ink-90 reads over each colour and over the half-way
/// mix of every two.
fn banded(colours: [[f32; 3]; FLUID_COLORS], appearance: Appearance) -> [[u8; 4]; FLUID_COLORS] {
    let dark = appearance.is_dark();
    let [lo, hi] = if dark {
        backdrop::L_BAND_DARK
    } else {
        backdrop::L_BAND_LIGHT
    };
    let cap = if dark { t::CHROMA_DARK } else { t::CHROMA_LIGHT };
    let ink = least_readable_ink(appearance);
    let mut lch = colours.map(|[l, c, h]| {
        let l = lo + (hi - lo) * l.clamp(0.0, 1.0);
        let c = (c * backdrop::SATURATION).min(cap).max(0.0);
        [l, c, h]
    });
    // Away from the ink: lighter in the light appearance, darker in the dark.
    let away = if dark { -0.01 } else { 0.01 };
    for _ in 0..100 {
        let rgb = lch.map(srgb8);
        let mut moved = false;
        for i in 0..FLUID_COLORS {
            let mixed_ok = (0..FLUID_COLORS).all(|j| ink_reads(&ink, mix(rgb[i], rgb[j])));
            if !ink_reads(&ink, rgb[i]) || !mixed_ok {
                lch[i][0] = (lch[i][0] + away).clamp(0.0, 1.0);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    lch.map(|colour| {
        let [r, g, b] = srgb8(colour);
        [r, g, b, 255]
    })
}

/// An OKLCH colour as 8-bit sRGB, its chroma lowered until it is inside the gamut.
fn srgb8([l, c, h]: [f32; 3]) -> [u8; 3] {
    let (l, h) = (f64::from(l), f64::from(h).to_radians());
    let mut c = f64::from(c);
    let inside = |c: f64| {
        oklab_to_linear_srgb([l, c * h.cos(), c * h.sin()])
            .iter()
            .all(|v| (-1e-4..=1.0 + 1e-4).contains(v))
    };
    while c > 0.0 && !inside(c) {
        c = (c - 0.002).max(0.0);
    }
    let rgb = crate::oklch_to_srgb(l as f32, c as f32, h.to_degrees() as f32);
    let [r, g, b, _] = to_rgba8(rgb, 1.0);
    [r, g, b]
}

/// The half-way mix of two colours, as a gradient between them draws it (in gamma-encoded sRGB).
fn mix(a: [u8; 3], b: [u8; 3]) -> [u8; 3] {
    [0, 1, 2].map(|i| (u16::from(a[i]) + u16::from(b[i])).div_ceil(2) as u8)
}

/// One keyframe of a glow's path: its offset from where it rests (shares of the window's longer
/// side) and its scale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FluidKeyframe {
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
}

/// One glow of the Fluid backdrop.
///
/// At `t` ms its centre is offset from (`x`, `y`) by, in shares of the window's longer side,
///
/// * `dx = travel_x · cos(2π·t / period + phase_x)`,
/// * `dy = travel_y · sin(4π·t / period + phase_y)` (twice as fast: a slanted figure of eight),
///
/// and it is scaled by `1 + pulse · sin(2π·t / period + phase_y)` ([`fluid_offset`]). `path`
/// is the same curve sampled at eight equal times, for animation APIs that take keyframes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FluidGlow {
    /// The colour: an index into the palette (0 is the base colour, drawn last over the others
    /// so the base itself seems to flow).
    pub color: u8,
    /// Where it rests: its centre as shares of the window's width and height.
    pub x: f32,
    pub y: f32,
    /// Its radius, a share of the window's longer side.
    pub radius: f32,
    /// One round of its path, in ms.
    pub period_ms: u32,
    /// How far it travels across and up and down, shares of the window's longer side.
    pub travel_x: f32,
    pub travel_y: f32,
    /// How much it grows and shrinks (a share of its size).
    pub pulse: f32,
    /// Where on its path it starts, in radians.
    pub phase_x: f32,
    pub phase_y: f32,
    /// Its path: keyframes at equal times through one period; the path is closed (after the
    /// last comes the first). Interpolate smoothly (Catmull-Rom).
    pub path: Vec<FluidKeyframe>,
}

/// Where `glow` is `t_ms` into its motion: its offset and scale (the formula on [`FluidGlow`]).
pub fn fluid_offset(glow: &FluidGlow, t_ms: f64) -> FluidKeyframe {
    let period = f64::from(glow.period_ms.max(1));
    let theta = std::f64::consts::TAU * (t_ms.rem_euclid(period) / period);
    FluidKeyframe {
        dx: (f64::from(glow.travel_x) * (theta + f64::from(glow.phase_x)).cos()) as f32,
        dy: (f64::from(glow.travel_y) * (2.0 * theta + f64::from(glow.phase_y)).sin()) as f32,
        scale: (1.0 + f64::from(glow.pulse) * (theta + f64::from(glow.phase_y)).sin()) as f32,
    }
}

/// How the Fluid backdrop moves for a preset: draw the base colour, then each glow in order as a
/// radial gradient of its colour (opacity [`FLUID_STOPS`] from its centre to its radius).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FluidSpec {
    pub motion: FluidMotion,
    pub glows: Vec<FluidGlow>,
}

/// A glow's opacity from its centre (0) to its radius (1): a soft, smoothstep-like fall-off, so
/// the glows need no blur.
pub const FLUID_STOPS: [(f32, f32); 4] = [(0.0, 1.0), (0.35, 0.78), (0.7, 0.26), (1.0, 0.0)];

/// Keyframes per path.
const KEYFRAMES: usize = 8;
/// Up and down against across.
const TRAVEL_Y: f32 = 0.75;
/// How much a glow grows and shrinks.
const PULSE: f32 = 0.06;

/// Each glow's colour, rest position, radius, period factor and path phases.
const GLOWS: [(u8, f32, f32, f32, f32, f32, f32); 4] = [
    (1, 0.20, 0.22, 0.62, 1.00, 0.0, 0.6),
    (2, 0.84, 0.28, 0.56, 1.23, 2.1, 1.9),
    (3, 0.26, 0.86, 0.58, 0.87, 4.0, 3.3),
    (0, 0.70, 0.66, 0.44, 1.11, 1.3, 5.1),
];

/// The Fluid backdrop's motion for `motion`.
pub fn fluid_spec(motion: FluidMotion) -> FluidSpec {
    let travel = motion.travel();
    let glows = GLOWS
        .iter()
        .map(|&(color, x, y, radius, factor, phase_x, phase_y)| {
            let mut glow = FluidGlow {
                color,
                x,
                y,
                radius,
                period_ms: (motion.period_ms() as f32 * factor).round() as u32,
                travel_x: travel,
                travel_y: travel * TRAVEL_Y,
                pulse: PULSE,
                phase_x,
                phase_y,
                path: Vec::new(),
            };
            let period = f64::from(glow.period_ms);
            glow.path = (0..KEYFRAMES)
                .map(|k| fluid_offset(&glow, period * k as f64 / KEYFRAMES as f64))
                .collect();
            glow
        })
        .collect();
    FluidSpec { motion, glows }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{composite, contrast_ratio};
    use image::{Rgb, RgbImage};

    fn quarters(colours: [[u8; 3]; 4]) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(64, 64, |x, y| {
            Rgb(colours[usize::from(x >= 32) + 2 * usize::from(y >= 32)])
        }))
    }

    /// ink-90 at every hue reads at 4.5:1 over `colour`.
    fn reads(colour: [u8; 3], appearance: Appearance) -> bool {
        let bg = colour.map(|v| f32::from(v) / 255.0);
        (0..360).step_by(5).all(|hue| {
            let ink = resolve_color(&jf_tokens::ink::INK_90, hue as f32, appearance);
            contrast_ratio(composite(ink, bg), bg) >= 4.5
        })
    }

    fn check(palette: &FluidPalette) {
        for (colours, appearance) in [
            (palette.light, Appearance::Light),
            (palette.dark, Appearance::Dark),
        ] {
            for a in colours {
                assert_eq!(a[3], 255);
                assert!(reads([a[0], a[1], a[2]], appearance), "{appearance:?}: {a:?}");
                for b in colours {
                    let m = mix([a[0], a[1], a[2]], [b[0], b[1], b[2]]);
                    assert!(reads(m, appearance), "{appearance:?}: mix of {a:?} and {b:?}");
                }
            }
        }
    }

    #[test]
    fn four_artwork_colours_in_the_bands() {
        let img = quarters([[220, 40, 40], [30, 90, 200], [240, 200, 40], [20, 140, 90]]);
        let palette = fluid_palette(&img, 250.0);
        check(&palette);
        // Four different hues survive, in both appearances.
        for colours in [palette.light, palette.dark] {
            let hues: Vec<f32> = colours
                .iter()
                .map(|c| srgb_to_oklch([c[0], c[1], c[2]].map(|v| f32::from(v) / 255.0)).h)
                .collect();
            for (i, a) in hues.iter().enumerate() {
                for b in &hues[i + 1..] {
                    let d = (a - b).abs();
                    assert!(d.min(360.0 - d) > 15.0, "{hues:?}");
                }
            }
        }
        // Light glows are light, dark ones dark.
        let l = |c: [u8; 4]| srgb_to_oklch([c[0], c[1], c[2]].map(|v| f32::from(v) / 255.0)).l;
        assert!(
            palette
                .light
                .iter()
                .all(|c| l(*c) >= backdrop::L_BAND_LIGHT[0] - 0.01)
        );
        assert!(
            palette
                .dark
                .iter()
                .all(|c| l(*c) <= backdrop::L_BAND_DARK[1] + 0.01)
        );
    }

    #[test]
    fn a_one_colour_cover_still_gets_four_colours() {
        let img = DynamicImage::ImageRgb8(RgbImage::from_pixel(40, 40, Rgb([200, 60, 120])));
        let palette = fluid_palette(&img, 250.0);
        check(&palette);
        let mut light = palette.light.to_vec();
        light.dedup();
        assert_eq!(light.len(), FLUID_COLORS, "{light:?}");
    }

    #[test]
    fn a_grey_cover_moves_in_the_fallback_hue() {
        let img = quarters([[20, 20, 20], [120, 120, 120], [200, 200, 200], [250, 250, 250]]);
        let palette = fluid_palette(&img, 30.0);
        check(&palette);
        let c = palette.dark[1];
        let o = srgb_to_oklch([c[0], c[1], c[2]].map(|v| f32::from(v) / 255.0));
        assert!(o.c > 0.005, "{o:?}");
    }

    #[test]
    fn without_artwork_the_fields_colours() {
        for hue in [0.0, 120.0, 250.0, 330.0] {
            check(&fluid_palette_for_hue(hue));
        }
        let empty = DynamicImage::ImageRgba8(image::RgbaImage::new(8, 8));
        assert_eq!(fluid_palette(&empty, 120.0), fluid_palette_for_hue(120.0));
    }

    #[test]
    fn the_same_cover_gives_the_same_colours() {
        let img = quarters([[220, 40, 40], [30, 90, 200], [240, 200, 40], [20, 140, 90]]);
        assert_eq!(fluid_palette(&img, 250.0), fluid_palette(&img, 250.0));
    }

    #[test]
    fn presets_differ_in_speed_and_travel() {
        let [calm, flowing, lively] = FluidMotion::ALL.map(fluid_spec);
        assert_eq!(FluidMotion::default(), FluidMotion::Flowing);
        for (a, b) in [(&calm, &flowing), (&flowing, &lively)] {
            for (ga, gb) in a.glows.iter().zip(&b.glows) {
                assert!(ga.period_ms > gb.period_ms);
                let reach = |g: &FluidGlow| g.path.iter().map(|k| k.dx.hypot(k.dy)).fold(0.0, f32::max);
                assert!(reach(ga) < reach(gb));
            }
        }
    }

    #[test]
    fn glows_stay_near_the_window_and_use_every_colour() {
        for motion in FluidMotion::ALL {
            let spec = fluid_spec(motion);
            assert_eq!(spec.glows.len(), 4);
            let mut colours: Vec<u8> = spec.glows.iter().map(|g| g.color).collect();
            colours.sort_unstable();
            assert_eq!(colours, [0, 1, 2, 3]);
            for glow in &spec.glows {
                assert_eq!(glow.path.len(), KEYFRAMES);
                assert!(glow.period_ms >= 10_000, "{glow:?}");
                for k in &glow.path {
                    // The centre never leaves the window by more than a fifth of it.
                    assert!(
                        (-0.2..=1.2).contains(&(glow.x + k.dx)) && (-0.2..=1.2).contains(&(glow.y + k.dy))
                    );
                    assert!((0.9..=1.1).contains(&k.scale));
                }
            }
            // Different periods, so the glows never move in step.
            let mut periods: Vec<u32> = spec.glows.iter().map(|g| g.period_ms).collect();
            periods.dedup();
            assert_eq!(periods.len(), 4);
        }
    }

    #[test]
    fn the_formula_and_the_path_agree() {
        let spec = fluid_spec(FluidMotion::Flowing);
        for glow in &spec.glows {
            let period = f64::from(glow.period_ms);
            for (k, key) in glow.path.iter().enumerate() {
                let at = fluid_offset(glow, period * k as f64 / KEYFRAMES as f64);
                assert!((at.dx - key.dx).abs() < 1e-6 && (at.dy - key.dy).abs() < 1e-6);
            }
            // Closed: one period later it is where it started, and it never stands still.
            let start = fluid_offset(glow, 0.0);
            let round = fluid_offset(glow, period);
            assert!((start.dx - round.dx).abs() < 1e-5 && (start.dy - round.dy).abs() < 1e-5);
            let quarter = fluid_offset(glow, period / 4.0);
            assert!((start.dx - quarter.dx).abs() + (start.dy - quarter.dy).abs() > 0.01);
            assert_eq!(
                (glow.travel_x, glow.pulse),
                (FluidMotion::Flowing.travel(), PULSE)
            );
        }
    }

    #[test]
    fn the_stops_fall_from_full_to_nothing() {
        assert_eq!(FLUID_STOPS.first(), Some(&(0.0, 1.0)));
        assert_eq!(FLUID_STOPS.last(), Some(&(1.0, 0.0)));
        assert!(FLUID_STOPS.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 > w[1].1));
    }
}
