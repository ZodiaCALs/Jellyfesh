//! Now Playing's vinyl record (ADR-0038 §4): when it turns and where it is.
//! One turn every `vinyl.turn` (10 s) while music plays; paused or stopped it
//! stays where it is and goes on from there; with reduced motion it does
//! not turn. The angle is kept here, from the frame clock's time, so the
//! widget only draws it.

use jf_tokens::vinyl as tokens;

/// The record turns: the look shows it, music plays, and motion is allowed.
pub fn turns(vinyl: bool, playing: bool, motion_allowed: bool) -> bool {
    vinyl && playing && motion_allowed
}

/// Degrees per microsecond: one turn every `vinyl.turn`.
fn degrees_per_us() -> f64 {
    360.0 / (f64::from(tokens::TURN_MS) * 1000.0)
}

/// Where the record is: the angle it stopped at, and since when it turns.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spin {
    /// The angle when it last stopped (or started), in degrees, 0–360.
    base: f64,
    /// The frame time it started turning at, in µs; `None` while still.
    since_us: Option<i64>,
}

impl Spin {
    /// The angle at `now_us`, in degrees from 0 up to 360.
    pub fn angle(&self, now_us: i64) -> f64 {
        let turned = self.since_us.map_or(0.0, |since| {
            (now_us.saturating_sub(since)).max(0) as f64 * degrees_per_us()
        });
        (self.base + turned).rem_euclid(360.0)
    }

    /// Whether it turns now.
    pub fn turning(&self) -> bool {
        self.since_us.is_some()
    }

    /// Starts or stops it at `now_us`: stopping keeps the angle it reached,
    /// starting goes on from it. Asking for what it already does changes
    /// nothing.
    pub fn set_turning(&mut self, turning: bool, now_us: i64) {
        match (turning, self.since_us) {
            (true, None) => self.since_us = Some(now_us),
            (false, Some(_)) => {
                self.base = self.angle(now_us);
                self.since_us = None;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: i64 = 1_000_000;

    #[test]
    fn it_turns_only_while_shown_playing_and_motion_is_allowed() {
        assert!(turns(true, true, true));
        assert!(!turns(false, true, true), "the cover");
        assert!(!turns(true, false, true), "paused");
        assert!(!turns(true, true, false), "reduced motion");
    }

    #[test]
    fn one_turn_every_ten_seconds() {
        assert_eq!(tokens::TURN_MS, 10_000);
        let mut spin = Spin::default();
        spin.set_turning(true, 5 * SECOND);
        assert!(spin.turning());
        assert!((spin.angle(5 * SECOND + 2_500_000) - 90.0).abs() < 1e-9);
        assert!(
            (spin.angle(5 * SECOND + 10 * SECOND) - 0.0).abs() < 1e-9,
            "a whole turn"
        );
        assert!((spin.angle(5 * SECOND + 12_500_000) - 90.0).abs() < 1e-9);
    }

    #[test]
    fn paused_it_keeps_its_angle_and_goes_on_from_there() {
        let mut spin = Spin::default();
        spin.set_turning(true, 0);
        spin.set_turning(false, 5 * SECOND);
        assert!(!spin.turning());
        assert!(
            (spin.angle(60 * SECOND) - 180.0).abs() < 1e-9,
            "still while paused"
        );
        spin.set_turning(true, 60 * SECOND);
        assert!((spin.angle(62_500_000) - 270.0).abs() < 1e-9);
        // Asking again changes nothing.
        spin.set_turning(true, 61 * SECOND);
        assert!((spin.angle(62_500_000) - 270.0).abs() < 1e-9);
        // A clock that goes back never turns it backwards.
        assert!((spin.angle(59 * SECOND) - 180.0).abs() < 1e-9);
    }
}
