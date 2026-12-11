//! Radio (ADR-0035) in the core: the station between refills, the queue
//! entries it added, and what is kept with the session. The rules (seeds,
//! picks, the no-repeat window, resting sources) are `jf_radio`'s, shared
//! with Jellyfesh Web; the actor (`actor/radio.rs`) drives them: it builds
//! the seeds, answers the station's asks (the library at once, the sources'
//! `similar` on a `jf-radio` thread) and queues the picks.

use jf_radio::{Answer, Plan, Song, Station};
use serde::{Deserialize, Serialize};

use crate::types::RadioSnapshot;

/// The session setting Radio is kept under while it is on.
pub(crate) const KEPT_KEY: &str = "radio";

/// What a `jf-radio` thread tells the actor: the answers to a refill's asks.
#[derive(Debug)]
pub(crate) struct RadioMsg {
    /// The refill it answers; a station started or stopped since ignores it.
    pub refill: u64,
    pub plan: Plan,
    pub answers: Vec<Answer>,
    /// The seeds the plan was made from.
    pub seeds: Vec<Song>,
}

/// Radio while it is on.
#[derive(Debug)]
pub(crate) struct On {
    pub station: Station,
    /// The queue entries Radio added, oldest first: Stop Radio removes those
    /// still to play.
    pub added: Vec<u64>,
    /// The refill running, by number.
    pub refilling: Option<u64>,
    /// The last refill found nothing: no refill until the next song starts.
    pub quiet: bool,
}

/// Radio as the session keeps it, so it survives a restart with the queue.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Kept {
    pub station: Station,
    pub added: Vec<u64>,
}

/// Radio's state in the actor.
#[derive(Debug, Default)]
pub(crate) struct Radio {
    pub on: Option<On>,
    version: u64,
    /// Refills started, to tell their answers apart.
    refills: u64,
    /// The seed of the next station ([`crate::Config::radio_seed`]).
    seed: Option<u64>,
    /// Stations started with that seed (each gets the next one).
    started: u64,
}

impl Radio {
    pub(crate) fn new(seed: Option<u64>) -> Radio {
        Radio {
            seed,
            ..Radio::default()
        }
    }

    /// Radio as kept by the last session: on again, with its station and
    /// entries, when it was on.
    pub(crate) fn restore(&mut self, kept: Kept) {
        self.on = Some(On {
            station: kept.station,
            added: kept.added,
            refilling: None,
            quiet: false,
        });
    }

    /// What to keep with the session (`None`: Radio is off).
    pub(crate) fn kept(&self) -> Option<Kept> {
        self.on.as_ref().map(|on| Kept {
            station: on.station.clone(),
            added: on.added.clone(),
        })
    }

    /// A new station.
    pub(crate) fn station(&mut self) -> Station {
        let seed = match self.seed {
            Some(seed) => seed.wrapping_add(self.started),
            None => rand_seed(),
        };
        self.started += 1;
        Station::new(seed)
    }

    /// The number of the next refill.
    pub(crate) fn next_refill(&mut self) -> u64 {
        self.refills += 1;
        self.refills
    }

    pub(crate) fn snapshot(&mut self, seeds: usize) -> RadioSnapshot {
        self.version += 1;
        RadioSnapshot {
            version: self.version,
            on: self.on.is_some(),
            seeds: u32::try_from(seeds).unwrap_or(u32::MAX),
            finding: self.on.as_ref().is_some_and(|on| on.refilling.is_some()),
        }
    }
}

/// A random seed for a station.
fn rand_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    // The standard library's hasher keys are random per process; mixed with
    // the time, a new station rarely repeats the last one's picks.
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_i64(crate::actor::unix_ms());
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_seed_gives_each_station_the_next_one() {
        let mut radio = Radio::new(Some(40));
        let a = serde_json::to_value(radio.station()).unwrap();
        let b = serde_json::to_value(radio.station()).unwrap();
        assert_eq!(a["seed"], 40);
        assert_eq!(b["seed"], 41);
        let mut random = Radio::new(None);
        assert_ne!(
            serde_json::to_value(random.station()).unwrap()["seed"],
            serde_json::to_value(random.station()).unwrap()["seed"]
        );
    }

    #[test]
    fn radio_is_kept_while_it_is_on() {
        let mut radio = Radio::new(Some(1));
        assert!(radio.kept().is_none());
        let station = radio.station();
        radio.on = Some(On {
            station,
            added: vec![4, 5],
            refilling: Some(3),
            quiet: true,
        });
        let kept = serde_json::to_string(&radio.kept().unwrap()).unwrap();
        let mut again = Radio::new(None);
        again.restore(serde_json::from_str(&kept).unwrap());
        let on = again.on.as_ref().unwrap();
        assert_eq!(on.added, [4, 5]);
        assert!(
            on.refilling.is_none() && !on.quiet,
            "a restored station refills when asked"
        );
        let snapshot = again.snapshot(3);
        assert!(snapshot.on && !snapshot.finding);
        assert_eq!((snapshot.seeds, snapshot.version), (3, 1));
        assert_eq!(again.snapshot(3).version, 2);
    }
}
