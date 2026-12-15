//! The Fluid backdrop (ADR-0039, Jellyfesh Pro) as the view draws it: the
//! base colour, then each glow of the core's spec (`LookSnapshot::fluid`)
//! as a radial gradient of its colour (`ThemeSnapshot::fluid`) where the
//! core's formula puts it (`jf_core::fluid_offset`). GTK has no compositor
//! animations, so the widget draws a frame from this on its frame clock, at
//! most every [`FRAME_MS`] (the glows move a few pixels a second), and none
//! while it is not mapped or the window is hidden; still, at rest, under
//! reduced motion.

use jf_core::{FLUID_STOPS, FluidSpec};

/// The least time between two frames: about 30 a second.
pub const FRAME_MS: i64 = 33;

/// One glow to draw, in the widget's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glow {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub color: [u8; 4],
}

/// The glows of `spec` in a `width` × `height` widget at `t_ms` into the
/// motion (at rest when `still`), in `palette`'s colours, in drawing order.
pub fn glows(
    spec: &FluidSpec,
    palette: &[[u8; 4]; 4],
    width: f32,
    height: f32,
    t_ms: f64,
    still: bool,
) -> Vec<Glow> {
    let long = width.max(height);
    spec.glows
        .iter()
        .map(|glow| {
            let at = if still {
                jf_core::FluidKeyframe {
                    dx: 0.0,
                    dy: 0.0,
                    scale: 1.0,
                }
            } else {
                jf_core::fluid_offset(glow, t_ms)
            };
            Glow {
                x: glow.x * width + at.dx * long,
                y: glow.y * height + at.dy * long,
                radius: (glow.radius * long * at.scale).max(1.0),
                color: palette[usize::from(glow.color).min(3)],
            }
        })
        .collect()
}

/// A glow's gradient stops: (offset 0–1 from its centre, its colour at the
/// core's opacity there).
pub fn stops(color: [u8; 4]) -> [(f32, [u8; 4]); 4] {
    FLUID_STOPS.map(|(offset, alpha)| {
        let a = (f32::from(color[3]) * alpha).round().clamp(0.0, 255.0) as u8;
        (offset, [color[0], color[1], color[2], a])
    })
}

/// The palette crossfading from `from` to `to` (0 to 1), per channel.
pub fn mix(from: &[[u8; 4]; 4], to: &[[u8; 4]; 4], t: f64) -> [[u8; 4]; 4] {
    let mut out = *to;
    for (i, colour) in out.iter_mut().enumerate() {
        *colour = crate::logic::theme::mix(from[i], to[i], t);
    }
    out
}

/// Whether a frame at `now_us` is due after the one drawn at `last_us`
/// (`None`: none yet).
pub fn due(last_us: Option<i64>, now_us: i64) -> bool {
    last_us.is_none_or(|last| now_us - last >= FRAME_MS * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_core::FluidMotion;

    const PALETTE: [[u8; 4]; 4] = [
        [10, 20, 30, 255],
        [200, 0, 0, 255],
        [0, 200, 0, 255],
        [0, 0, 200, 255],
    ];

    #[test]
    fn glows_rest_where_the_spec_says_when_still() {
        let spec = jf_core::fluid_spec(FluidMotion::Flowing);
        let drawn = glows(&spec, &PALETTE, 1000.0, 500.0, 12_345.0, true);
        assert_eq!(drawn.len(), spec.glows.len());
        for (g, s) in drawn.iter().zip(&spec.glows) {
            assert!((g.x - s.x * 1000.0).abs() < 1e-3 && (g.y - s.y * 500.0).abs() < 1e-3);
            assert!((g.radius - s.radius * 1000.0).abs() < 1e-3, "of the longer side");
            assert_eq!(g.color, PALETTE[usize::from(s.color)]);
        }
    }

    #[test]
    fn glows_move_with_time_and_come_back() {
        let spec = jf_core::fluid_spec(FluidMotion::Lively);
        let first = &spec.glows[0];
        let at = |t: f64| glows(&spec, &PALETTE, 800.0, 800.0, t, false)[0];
        let start = at(0.0);
        let later = at(f64::from(first.period_ms) / 4.0);
        assert!((start.x - later.x).abs() + (start.y - later.y).abs() > 5.0);
        let round = at(f64::from(first.period_ms));
        assert!((start.x - round.x).abs() < 0.01 && (start.y - round.y).abs() < 0.01);
    }

    #[test]
    fn stops_fade_to_nothing_and_frames_wait() {
        let s = stops([1, 2, 3, 255]);
        assert_eq!(s[0], (0.0, [1, 2, 3, 255]));
        assert_eq!(s[3].1[3], 0);
        assert!(due(None, 0));
        assert!(!due(Some(1_000_000), 1_020_000));
        assert!(due(Some(1_000_000), 1_033_000));
        let half = mix(&PALETTE, &[[0, 0, 0, 255]; 4], 0.5);
        assert_eq!(half[1], [100, 0, 0, 255]);
    }
}
