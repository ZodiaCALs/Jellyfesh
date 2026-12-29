//! The opening animation's plan (ADR-0047), all of it from the tokens
//! (`jf_tokens::opening`): what each part of the icon looks like at a moment,
//! the jellyfish on the icon's canvas, and each App Icon's colours.
//! `ui::opening` draws it.

use jf_tokens::{motion, opening};

use crate::logic::easing::CubicBezier;
use crate::logic::motion::{EXIT, FLUID, SPRING, delayed_progress};

/// CSS's `ease-in-out`: the jellyfish's one stroke.
const IN_OUT: CubicBezier = CubicBezier::new([0.42, 0.0, 0.58, 1.0]);
/// When the bell is highest, and when it is narrowest, as shares of its
/// stroke.
const HIGHEST: f64 = 0.55;
const NARROWEST: f64 = 0.35;

/// How the cover looks at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// The cover's opacity, with everything in it.
    pub cover: f64,
    /// The icon's and the name's scale together, as they leave.
    pub scale: f64,
    pub glow: Shown,
    pub tile: Shown,
    /// The half disc's scale, which passes 1 a little.
    pub core: f64,
    /// How much of each arc is drawn, from its top down both sides.
    pub inner: f64,
    pub outer: f64,
    /// How much of each tentacle is drawn, from its top down.
    pub tentacles: [f64; 5],
    /// How far the bell is up, a share of the icon's side, and its width.
    pub rise: f64,
    pub width: f64,
    /// How far each tentacle is up.
    pub trails: [f64; 5],
    /// The name: its opacity, and how far it is under its place, in px.
    pub name: f64,
    pub name_drop: f64,
}

/// What fades in and grows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    pub opacity: f64,
    pub scale: f64,
}

impl Moment {
    /// The finished icon.
    const FINISHED: Moment = Moment {
        cover: 1.0,
        scale: 1.0,
        glow: Shown {
            opacity: 1.0,
            scale: 1.0,
        },
        tile: Shown {
            opacity: 1.0,
            scale: 1.0,
        },
        core: 1.0,
        inner: 1.0,
        outer: 1.0,
        tentacles: [1.0; 5],
        rise: 0.0,
        width: 1.0,
        trails: [0.0; 5],
        name: 1.0,
        name_drop: 0.0,
    };
}

fn part(ms: f64, delay_ms: u32, length_ms: u32) -> f64 {
    delayed_progress(ms, f64::from(delay_ms), f64::from(length_ms))
}

fn between(from: f32, to: f32, share: f64) -> f64 {
    f64::from(from) + f64::from(to - from) * share
}

/// To 1 at `there` of a stroke and back at `back` of it, eased in and out.
fn there_and_back(stroke: f64, there: f64, back: f64) -> f64 {
    if stroke <= there {
        IN_OUT.ease(stroke / there)
    } else {
        1.0 - IN_OUT.ease((stroke - there) / (back - there))
    }
}

/// How far up a part of the jellyfish is that follows the bell after
/// `behind_ms`.
fn rise(ms: f64, behind_ms: u32) -> f64 {
    let stroke = part(ms, opening::SWIM_DELAY_MS + behind_ms, opening::SWIM_MS);
    f64::from(opening::SWIM_RISE) * there_and_back(stroke, HIGHEST, 1.0)
}

/// Which place from the middle a tentacle has: 0, 1 or 2.
fn place(tentacle: usize) -> u32 {
    (tentacle as i32 - 2).unsigned_abs()
}

/// The cover `ms` after its start, or nothing once it has gone. `moves`: the
/// person allows movement; else the finished icon fades in and out.
pub fn moment(ms: f64, moves: bool) -> Option<Moment> {
    if !moves {
        if ms >= f64::from(opening::STILL_MS + motion::DUR_1_MS) {
            return None;
        }
        let shown = FLUID.ease(part(ms, 0, motion::DUR_1_MS));
        return Some(Moment {
            cover: 1.0 - EXIT.ease(part(ms, opening::STILL_MS, motion::DUR_1_MS)),
            glow: Shown {
                opacity: shown,
                scale: 1.0,
            },
            tile: Shown {
                opacity: shown,
                scale: 1.0,
            },
            name: shown,
            ..Moment::FINISHED
        });
    }
    if ms >= f64::from(opening::TOTAL_MS) {
        return None;
    }
    let comes = |length_ms| {
        let share = FLUID.ease(part(ms, 0, length_ms));
        Shown {
            opacity: share,
            scale: between(opening::TILE_SCALE, 1.0, share),
        }
    };
    let leaves = EXIT.ease(part(ms, opening::LEAVE_DELAY_MS, opening::LEAVE_MS));
    let named = FLUID.ease(part(ms, opening::NAME_DELAY_MS, opening::NAME_MS));
    let stroke = part(ms, opening::SWIM_DELAY_MS, opening::SWIM_MS);
    let drawn_in = if stroke < HIGHEST {
        there_and_back(stroke, NARROWEST, HIGHEST)
    } else {
        0.0
    };
    Some(Moment {
        cover: 1.0 - leaves,
        scale: between(1.0, opening::LEAVE_SCALE, leaves),
        // The glow comes with the tile, over twice as long.
        glow: comes(2 * opening::TILE_MS),
        tile: comes(opening::TILE_MS),
        core: SPRING.ease(part(ms, opening::CORE_DELAY_MS, opening::CORE_MS)),
        inner: FLUID.ease(part(ms, opening::INNER_DELAY_MS, opening::INNER_MS)),
        outer: FLUID.ease(part(ms, opening::OUTER_DELAY_MS, opening::OUTER_MS)),
        tentacles: std::array::from_fn(|i| {
            let delay = opening::TENTACLE_DELAY_MS + place(i) * opening::TENTACLE_STEP_MS;
            FLUID.ease(part(ms, delay, opening::TENTACLE_MS))
        }),
        rise: rise(ms, 0),
        width: between(1.0, opening::SWIM_WIDTH, drawn_in),
        trails: std::array::from_fn(|i| {
            rise(
                ms,
                opening::SWIM_TRAIL_MS + place(i) * opening::SWIM_TRAIL_STEP_MS,
            )
        }),
        name: named,
        name_drop: f64::from(opening::NAME_RISE) * (1.0 - named),
    })
}

/// What is left of the cover `ms` after a click or a key ended it, or nothing
/// once it has gone.
pub fn left(ms: f64) -> Option<f64> {
    (ms < f64::from(opening::SKIP_MS)).then(|| 1.0 - EXIT.ease(part(ms, 0, opening::SKIP_MS)))
}

/// The animation's own time. A window's first frames take long, and nobody
/// sees anything before them: it starts with the first frame that comes soon
/// after the one before. What a slow frame takes later (a page filling) is not
/// cut from it either, up to a share that nobody waits for.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pace {
    first_us: Option<i64>,
    last_us: Option<i64>,
    runs: bool,
    ms: f64,
    waited_ms: f64,
}

/// Two frames this close are steady; without any it starts this long after the
/// first.
const STEADY_MS: f64 = 50.0;
const START_MS: f64 = 1_000.0;
/// The longest step between two frames once it runs, and the most that may be
/// waited for in all.
const STEP_MS: f64 = 34.0;
const WAIT_MS: f64 = 500.0;

impl Pace {
    /// The time in ms at a frame of the clock's `now_us`.
    pub fn at(&mut self, now_us: i64) -> f64 {
        let since = |then: i64| (now_us - then).max(0) as f64 / 1_000.0;
        let first = *self.first_us.get_or_insert(now_us);
        let Some(took) = self.last_us.replace(now_us).map(since) else {
            return 0.0;
        };
        if !self.runs {
            self.runs = took <= STEADY_MS || since(first) >= START_MS;
            return 0.0;
        }
        let over = (took - STEP_MS).min(WAIT_MS - self.waited_ms).max(0.0);
        self.waited_ms += over;
        self.ms += took - over;
        self.ms
    }

    /// A click or a key has ended it: what is left waits for nothing.
    pub fn hurry(&mut self) {
        self.runs = true;
        self.waited_ms = WAIT_MS;
    }
}

/// An App Icon's colours: the tile's top and bottom, the glyph's top and
/// bottom, and the light on the tile with its opacity.
pub fn palette(app_icon: &str, dark: bool) -> [&'static str; 5] {
    let token = match app_icon {
        "ice" => opening::ICON_ICE,
        "steel" => opening::ICON_STEEL,
        "original" => opening::ICON_ORIGINAL,
        "navy-tide" => opening::ICON_NAVY_TIDE,
        "royal" => opening::ICON_ROYAL,
        "teal-deep" => opening::ICON_TEAL_DEEP,
        "sea-glass" => opening::ICON_SEA_GLASS,
        "electric" => opening::ICON_ELECTRIC,
        "abyss" => opening::ICON_ABYSS,
        "lagoon" => opening::ICON_LAGOON,
        // Automatic.
        _ if dark => opening::ICON_STEEL,
        _ => opening::ICON_ICE,
    };
    let mut colors = token.split_whitespace();
    std::array::from_fn(|_| colors.next().unwrap_or("#000000"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: f64) -> Moment {
        moment(ms, true).unwrap()
    }

    #[test]
    fn it_begins_on_the_field_alone_and_ends_with_nothing_over_the_window() {
        let first = at(0.0);
        assert_eq!(first.cover, 1.0);
        assert_eq!((first.tile.opacity, first.name, first.core), (0.0, 0.0, 0.0));
        assert_eq!(first.tentacles, [0.0; 5]);
        assert!(at(1_499.0).cover < 0.02);
        assert_eq!(moment(1_500.0, true), None);
        assert_eq!(
            opening::LEAVE_DELAY_MS + opening::LEAVE_MS,
            opening::TOTAL_MS,
            "it is gone when the time is over"
        );
    }

    #[test]
    fn the_icon_is_finished_before_the_jellyfish_moves() {
        let before = at(f64::from(opening::SWIM_DELAY_MS));
        assert_eq!((before.inner, before.outer, before.core), (1.0, 1.0, 1.0));
        assert!(before.tentacles[2] > 0.999, "{before:?}");
        assert_eq!((before.rise, before.width), (0.0, 1.0));
        // And it has settled when the last part of its stroke is over.
        let after = at(1_239.0);
        assert!(after.trails.iter().all(|t| *t < 0.033 && *t >= 0.0));
        assert_eq!(moment(1_430.0, true).unwrap().trails, [0.0; 5]);
    }

    #[test]
    fn one_stroke_draws_the_bell_in_and_lifts_it_and_the_tentacles_follow() {
        let stroke = |share: f64| f64::from(opening::SWIM_DELAY_MS) + share * f64::from(opening::SWIM_MS);
        let narrow = at(stroke(0.35));
        assert!((narrow.width - 0.95).abs() < 1e-6, "{narrow:?}");
        let high = at(stroke(0.55));
        assert!((high.rise - 0.033).abs() < 1e-6, "{high:?}");
        assert!((high.width - 1.0).abs() < 1e-6, "{high:?}");
        let rising = at(stroke(0.3));
        assert!(rising.rise > rising.trails[2]);
        assert!(rising.trails[2] > rising.trails[1]);
        assert!(rising.trails[1] > rising.trails[0]);
        assert_eq!(rising.trails[1], rising.trails[3]);
    }

    #[test]
    fn the_tentacles_are_drawn_from_the_middle_out() {
        let some = at(600.0).tentacles;
        assert!(
            some[2] > some[1] && some[1] > some[0] && some[0] > 0.0,
            "{some:?}"
        );
        assert_eq!((some[1], some[0]), (some[3], some[4]));
    }

    #[test]
    fn with_reduced_motion_the_finished_icon_only_fades() {
        for ms in [0.0, 80.0, 400.0, 900.0] {
            let now = moment(ms, false).unwrap();
            assert_eq!(
                (now.scale, now.core, now.inner, now.rise, now.width, now.name_drop),
                (1.0, 1.0, 1.0, 0.0, 1.0, 0.0)
            );
            assert_eq!((now.tile.scale, now.glow.scale), (1.0, 1.0));
        }
        assert_eq!(moment(0.0, false).unwrap().tile.opacity, 0.0);
        assert_eq!(moment(800.0, false).unwrap().cover, 1.0);
        assert_eq!(moment(960.0, false), None);
    }

    #[test]
    fn a_click_or_a_key_fades_it_at_once() {
        assert_eq!(left(0.0), Some(1.0));
        assert!(left(70.0).unwrap() < 1.0);
        assert_eq!(left(140.0), None);
    }

    #[test]
    fn it_starts_when_the_windows_frames_come_steadily() {
        let mut pace = Pace::default();
        // The first frame takes 400 ms, the second 100.
        for ms in [0, 400, 500] {
            assert_eq!(pace.at(ms * 1_000), 0.0, "{ms}");
        }
        assert_eq!(pace.at(516_000), 0.0, "the first that came soon");
        assert_eq!(pace.at(532_000), 16.0);
        // Where none does, it starts all the same.
        let mut slow = Pace::default();
        for ms in [0, 400, 800, 1_200] {
            assert_eq!(slow.at(ms * 1_000), 0.0, "{ms}");
        }
        assert!(slow.at(1_300_000) > 0.0);
    }

    #[test]
    fn a_slow_frame_takes_little_from_it() {
        let mut pace = Pace::default();
        pace.at(0);
        pace.at(16_000);
        assert_eq!(pace.at(32_000), 16.0);
        // 300 ms for a page: it goes on where it was.
        assert_eq!(pace.at(332_000), 50.0);
        // But never more than half a second in all is waited for.
        assert_eq!(pace.at(2_332_000), 1_816.0);
        assert_eq!(pace.at(2_432_000), 1_916.0);
    }

    #[test]
    fn once_ended_it_waits_for_nothing() {
        let mut pace = Pace::default();
        pace.at(0);
        pace.hurry();
        assert_eq!(pace.at(140_000), 140.0);
    }

    #[test]
    fn every_app_icon_has_its_colours() {
        let icons = [
            "ice",
            "steel",
            "original",
            "navy-tide",
            "royal",
            "teal-deep",
            "sea-glass",
            "electric",
            "abyss",
            "lagoon",
        ];
        for icon in icons {
            let colors = palette(icon, false);
            assert_eq!(colors, palette(icon, true));
            for (n, color) in colors.iter().enumerate() {
                assert_eq!(color.len(), if n == 4 { 9 } else { 7 }, "{icon}: {color}");
                assert!(u32::from_str_radix(&color[1..], 16).is_ok());
            }
        }
        assert_eq!(palette("automatic", false), palette("ice", false));
        assert_eq!(palette("automatic", true), palette("steel", true));
        assert_eq!(palette("", true), palette("steel", true));
    }
}
