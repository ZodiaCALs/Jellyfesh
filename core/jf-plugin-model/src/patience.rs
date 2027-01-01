//! Waiting for a source that cannot answer just now (ADR-0053).
//!
//! A service that is asked too often says so, and a network goes away for a
//! moment. Both pass by themselves, so the same request is made again after
//! a wait, and after a longer one each time that did not help. The core and
//! Jellyfesh Web wait by the rules here:
//!
//! * 2 and 5 seconds for a page someone looks at, which then says why it is
//!   empty ([`Patience::short`]);
//! * 2, 5, 15 and 30 seconds, about a minute in all, for a song or a list
//!   someone waits for ([`Patience::brief`]);
//! * 1, 2 and 5 minutes more, about nine minutes in all, for the rest of a
//!   list whose songs already play ([`Patience::long`]);
//! * each up to a fifth longer at random, so that requests that failed
//!   together do not come back together;
//! * never sooner than the service asks (`Retry-After`), and not at all when
//!   it asks for more time than the patience has left.
//!
//! No clock and no sleep here: whoever asks waits by its own means.

use std::time::Duration;

use crate::{CallError, PluginError};

/// The waits in seconds. A short patience ends after the first two, a brief one after four.
const WAITS: [u64; 7] = [2, 5, 15, 30, 60, 120, 300];
const SHORT: usize = 2;
const BRIEF: usize = 4;

/// The pause between the pages of a list once its source was busy.
pub const EASE: Duration = Duration::from_secs(1);
/// A Shuffle plays the songs it has rather than wait longer than this for the others.
pub const SHUFFLE_WAITS: Duration = Duration::from_secs(3);

/// Why a source cannot answer just now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// The service says that it is asked too often.
    Busy,
    /// The service was not reached.
    Unreachable,
}

impl Hold {
    /// What holds a call up; `None` for an error that asking again does not mend. A call that
    /// broke the plugin's limits is one of those: three in a row turn the plugin off.
    pub fn of(error: &CallError) -> Option<Hold> {
        match error {
            CallError::Plugin(PluginError::RateLimited) => Some(Hold::Busy),
            CallError::Plugin(PluginError::Network(text)) => {
                // The sandbox refused the request, and will again: a host that is not the plugin's,
                // or an address the network made up for one that is (a plugin built before v0.2.0
                // says "blocked address" first).
                let refused = ["not allowed: ", "blocked address: ", "this network sends "]
                    .iter()
                    .any(|start| text.starts_with(start));
                (!refused).then_some(Hold::Unreachable)
            }
            _ => None,
        }
    }
}

/// How long to go on asking a source that cannot answer.
#[derive(Debug, Clone)]
pub struct Patience {
    /// The waits it has.
    most: usize,
    /// The waits it had.
    had: usize,
}

impl Patience {
    /// For a page someone looks at: a few seconds, then it says why it is empty.
    pub fn short() -> Patience {
        Patience { most: SHORT, had: 0 }
    }

    /// For a song or a list someone waits for: about a minute.
    pub fn brief() -> Patience {
        Patience { most: BRIEF, had: 0 }
    }

    /// For the rest of a list whose songs already play: about nine minutes.
    pub fn long() -> Patience {
        Patience {
            most: WAITS.len(),
            had: 0,
        }
    }

    /// Asks once: for something that is asked for again anyway.
    pub fn none() -> Patience {
        Patience { most: 0, had: 0 }
    }

    /// The songs that came play now: the rest may take its time. The waits it had count.
    pub fn lengthen(&mut self) {
        self.most = WAITS.len();
    }

    /// The source answered: the next trouble starts with a short wait again.
    pub fn answered(&mut self) {
        self.had = 0;
    }

    /// How long to wait before asking again, or `None` to give up. `asked` is how long the
    /// service wants to be left alone, if it said; `random` is a number from 0 to 1.
    pub fn next(&mut self, asked: Option<Duration>, random: f64) -> Option<Duration> {
        let left = WAITS.get(self.had..self.most)?;
        let wait = Duration::from_secs(*left.first()?);
        let lasts = Duration::from_secs(left.iter().sum());
        let asked = asked.unwrap_or_default();
        if asked > lasts {
            return None;
        }
        self.had += 1;
        Some(wait.max(asked).mul_f64(1.0 + random.clamp(0.0, 1.0) / 5.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(mut patience: Patience, asked: Option<u64>) -> Vec<u64> {
        std::iter::from_fn(|| patience.next(asked.map(Duration::from_secs), 0.0))
            .map(|wait| wait.as_secs())
            .collect()
    }

    #[test]
    fn waits_grow_and_end() {
        assert_eq!(seconds(Patience::short(), None), [2, 5]);
        assert_eq!(seconds(Patience::brief(), None), [2, 5, 15, 30]);
        assert_eq!(seconds(Patience::long(), None), [2, 5, 15, 30, 60, 120, 300]);
        assert!(seconds(Patience::none(), None).is_empty());
        // Songs play by now: the waits go on where they were.
        let mut patience = Patience::brief();
        patience.next(None, 0.0);
        patience.next(None, 0.0);
        patience.lengthen();
        assert_eq!(seconds(patience.clone(), None), [15, 30, 60, 120, 300]);
        patience.answered();
        assert_eq!(seconds(patience, None).len(), 7, "an answer starts them anew");
    }

    #[test]
    fn a_little_chance_makes_them_longer_never_shorter() {
        let wait = |random| Patience::brief().next(None, random).unwrap();
        assert_eq!(wait(0.0), Duration::from_secs(2));
        assert_eq!(wait(1.0), Duration::from_millis(2_400));
        assert_eq!(wait(-3.0), Duration::from_secs(2));
    }

    #[test]
    fn the_services_own_time_counts_when_it_is_longer() {
        assert_eq!(seconds(Patience::brief(), Some(1)), [2, 5, 15, 30]);
        // Ten seconds asked each time.
        assert_eq!(seconds(Patience::brief(), Some(10)), [10, 10, 15, 30]);
        // Longer than someone waits for an answer, but not than a list's rest may take.
        assert!(seconds(Patience::brief(), Some(60)).is_empty());
        assert_eq!(seconds(Patience::long(), Some(60))[..2], [60, 60]);
        assert!(seconds(Patience::long(), Some(3_600)).is_empty());
    }

    #[test]
    fn only_what_passes_by_itself_holds_a_call_up() {
        let plugin = |error| Hold::of(&CallError::Plugin(error));
        assert_eq!(plugin(PluginError::RateLimited), Some(Hold::Busy));
        assert_eq!(
            plugin(PluginError::Network("timed out".into())),
            Some(Hold::Unreachable)
        );
        assert_eq!(plugin(PluginError::Network("not allowed: x".into())), None);
        assert_eq!(plugin(PluginError::Network("blocked address: x".into())), None);
        assert_eq!(
            plugin(PluginError::Network(
                "this network sends music.163.com to 0.0.0.0, which is nowhere".into()
            )),
            None
        );
        assert_eq!(plugin(PluginError::AuthRequired), None);
        assert_eq!(plugin(PluginError::Service("gone".into())), None);
        // Its limits: asking again would turn the plugin off.
        assert_eq!(Hold::of(&CallError::Timeout), None);
        assert_eq!(Hold::of(&CallError::Cancelled), None);
    }
}
