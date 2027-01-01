//! How much the app moves, and the springs it moves on (ADR-0056).
//!
//! The levels are the person's (Settings › Appearance › Animations); what a level
//! comes to also depends on the system's own setting for less movement and on
//! Reduce Motion and Transparency. Every app has this rule and these springs in its
//! own language, held to `tests/contract/movement.json`, which the test below
//! writes from here.

use crate::movement;

/// What moves, once everything that has a say is heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Movement {
    /// Springs, and lists that come in one after another.
    Lively,
    /// Short, soft movements on Misty's curves.
    Calm,
    /// Less movement was asked for: short fades, and nothing travels.
    Fades,
    /// Every change shows at once.
    None,
}

/// The level chosen, as the core's `Animations` has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    Lively,
    Calm,
    Off,
}

impl Movement {
    /// What `level` comes to. `system_less`: the system asks for less movement;
    /// `system_none`: the system's animations are turned off altogether (Linux,
    /// Windows); `reduce`: Reduce Motion and Transparency is on.
    pub const fn of(level: Level, system_less: bool, system_none: bool, reduce: bool) -> Movement {
        match level {
            Level::Off => Movement::None,
            _ if system_none => Movement::None,
            _ if system_less || reduce => Movement::Fades,
            Level::Lively => Movement::Lively,
            Level::Calm => Movement::Calm,
        }
    }

    /// Whether anything travels or changes its size.
    pub const fn travels(self) -> bool {
        matches!(self, Movement::Lively | Movement::Calm)
    }
}

/// A spring, as Apple writes one: how long it takes to answer, in ms, and how
/// much it bounces (0: not at all, 1: for ever).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub response: f32,
    pub bounce: f32,
}

impl Spring {
    /// For pages, panels, sheets, rows and everything that travels.
    pub const STANDARD: Spring = Spring {
        response: movement::RESPONSE_MS as f32,
        bounce: movement::BOUNCE,
    };
    /// For small things under a finger or a pointer.
    pub const SNAPPY: Spring = Spring {
        response: movement::SNAPPY_RESPONSE_MS as f32,
        bounce: movement::SNAPPY_BOUNCE,
    };

    /// The damping ratio: 1 comes to rest without passing its end.
    pub fn damping_ratio(self) -> f32 {
        1.0 - self.bounce
    }

    /// The stiffness with a mass of 1, in 1/s².
    pub fn stiffness(self) -> f32 {
        let omega = std::f32::consts::TAU / (self.response / 1000.0);
        omega * omega
    }

    /// Where it is `ms` after it started from rest at 0 towards 1: past 1 while it
    /// bounces.
    pub fn at(self, ms: f32) -> f32 {
        if ms <= 0.0 {
            return 0.0;
        }
        let t = f64::from(ms) / 1000.0;
        let omega = std::f64::consts::TAU / (f64::from(self.response) / 1000.0);
        let zeta = f64::from(self.damping_ratio()).clamp(0.05, 1.0);
        let left = if zeta < 1.0 {
            let damped = omega * (1.0 - zeta * zeta).sqrt();
            (-zeta * omega * t).exp()
                * ((damped * t).cos() + zeta / (1.0 - zeta * zeta).sqrt() * (damped * t).sin())
        } else {
            (-omega * t).exp() * (1.0 + omega * t)
        };
        (1.0 - left) as f32
    }

    /// When it has come to rest: from then on it is never further than a
    /// thousandth from its end. What a toolkit that wants a length takes.
    pub fn settles_ms(self) -> u32 {
        let mut last = 0;
        for ms in 0..3_000 {
            if (self.at(ms as f32) - 1.0).abs() > 0.001 {
                last = ms;
            }
        }
        last + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_level_comes_to() {
        use Level::{Calm, Lively, Off};
        assert_eq!(Movement::of(Lively, false, false, false), Movement::Lively);
        assert_eq!(Movement::of(Calm, false, false, false), Movement::Calm);
        for level in [Lively, Calm] {
            assert_eq!(Movement::of(level, true, false, false), Movement::Fades);
            assert_eq!(Movement::of(level, false, false, true), Movement::Fades);
            assert_eq!(Movement::of(level, false, true, false), Movement::None);
            assert_eq!(Movement::of(level, true, true, true), Movement::None);
        }
        for system_less in [false, true] {
            assert_eq!(Movement::of(Off, system_less, false, false), Movement::None);
        }
        assert!(Movement::Lively.travels() && Movement::Calm.travels());
        assert!(!Movement::Fades.travels() && !Movement::None.travels());
    }

    /// ADR-0056 §4: it starts at once, most of the way is done in 200 ms, all of it in
    /// half a second or a little more, and the bounce is small.
    #[test]
    fn the_springs_are_quick() {
        for spring in [Spring::STANDARD, Spring::SNAPPY] {
            assert_eq!(spring.at(0.0), 0.0);
            assert!(spring.at(16.0) > 0.02, "{spring:?} has started in the next frame");
            assert!(spring.at(200.0) > 0.9, "{spring:?}: {}", spring.at(200.0));
            let highest = (0..1_000).map(|ms| spring.at(ms as f32)).fold(0.0, f32::max);
            assert!(
                highest > 1.0 && highest < 1.08,
                "{spring:?} passes its end by {highest}"
            );
            assert!(
                spring.settles_ms() <= 560,
                "{spring:?} settles in {}",
                spring.settles_ms()
            );
        }
        assert!(Spring::SNAPPY.settles_ms() <= Spring::STANDARD.settles_ms() + 60);
    }
}
