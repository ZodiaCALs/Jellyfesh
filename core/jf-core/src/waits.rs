//! Waiting before a busy source is asked again (ADR-0053), on the helper threads that ask it: in
//! real time, or on a clock that a test moves, so that no test waits.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// How often a wait looks whether it is still wanted.
const LOOK: Duration = Duration::from_millis(100);

/// The clock the core's waits for busy sources go by: the system's, or a test's.
#[derive(Clone, Default)]
pub struct Waits(Option<Arc<Manual>>);

#[derive(Default)]
struct Manual {
    state: Mutex<State>,
    changed: Condvar,
}

/// A test's clock: how far it was moved, and until when each wait goes.
#[derive(Default)]
struct State {
    now: Duration,
    waits: Vec<Duration>,
}

impl Manual {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Waits {
    /// Real time.
    pub fn system() -> Waits {
        Waits(None)
    }

    /// A clock that stands still until [`Waits::advance`] moves it.
    pub fn manual() -> Waits {
        Waits(Some(Arc::default()))
    }

    /// Moves a manual clock on; the waits that are over by then end.
    pub fn advance(&self, by: Duration) {
        if let Some(clock) = &self.0 {
            clock.lock().now += by;
            clock.changed.notify_all();
        }
    }

    /// What is left of each wait on a manual clock, the shortest first.
    pub fn waiting(&self) -> Vec<Duration> {
        let Some(clock) = &self.0 else {
            return Vec::new();
        };
        let state = clock.lock();
        let mut left: Vec<Duration> = state
            .waits
            .iter()
            .map(|until| until.saturating_sub(state.now))
            .collect();
        left.sort();
        left
    }

    /// Waits for `wait`, unless `stop` says that nobody wants what comes after it: then `false`,
    /// soon after.
    pub(crate) fn wait(&self, wait: Duration, stop: impl Fn() -> bool) -> bool {
        let Some(clock) = &self.0 else {
            let started = std::time::Instant::now();
            while !stop() {
                match wait.checked_sub(started.elapsed()) {
                    Some(left) if !left.is_zero() => std::thread::sleep(left.min(LOOK)),
                    _ => return true,
                }
            }
            return false;
        };
        let mut state = clock.lock();
        let until = state.now + wait;
        state.waits.push(until);
        let over = loop {
            if stop() {
                break false;
            }
            if state.now >= until {
                break true;
            }
            state = clock
                .changed
                .wait_timeout(state, LOOK / 10)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        };
        if let Some(at) = state.waits.iter().position(|w| *w == until) {
            state.waits.remove(at);
        }
        over
    }

    /// A number from 0 to 1 that makes a wait a little longer; none on a manual clock.
    pub(crate) fn chance(&self) -> f64 {
        use std::hash::{BuildHasher, RandomState};
        match &self.0 {
            Some(_) => 0.0,
            None => f64::from(RandomState::new().hash_one(0) as u32) / f64::from(u32::MAX),
        }
    }
}

impl std::fmt::Debug for Waits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            None => f.write_str("Waits::system"),
            Some(clock) => write!(f, "Waits::manual({:?})", clock.lock().now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn a_manual_clock_ends_the_waits_it_passes() {
        let waits = Waits::manual();
        let (short, long, stop) = (Arc::new(AtomicBool::new(false)), Arc::default(), Arc::default());
        let start = |wait: u64, over: &Arc<AtomicBool>, stop: &Arc<AtomicBool>| {
            let (waits, over, stop) = (waits.clone(), over.clone(), stop.clone());
            std::thread::spawn(move || {
                let done = waits.wait(Duration::from_secs(wait), || stop.load(Ordering::SeqCst));
                over.store(done, Ordering::SeqCst);
            })
        };
        let threads = [start(5, &short, &stop), start(30, &long, &stop)];
        while waits.waiting().len() < 2 {
            std::thread::yield_now();
        }
        assert_eq!(waits.waiting(), [Duration::from_secs(5), Duration::from_secs(30)]);
        waits.advance(Duration::from_secs(10));
        while waits.waiting().len() > 1 {
            std::thread::yield_now();
        }
        assert_eq!(waits.waiting(), [Duration::from_secs(20)]);
        // Nobody wants the other any more.
        stop.store(true, Ordering::SeqCst);
        for thread in threads {
            thread.join().unwrap();
        }
        assert!(short.load(Ordering::SeqCst) && !long.load(Ordering::SeqCst));
        assert!(waits.waiting().is_empty());
        assert_eq!(waits.chance(), 0.0);
    }

    #[test]
    fn real_time_passes_and_stops_when_told() {
        let waits = Waits::system();
        assert!(waits.wait(Duration::from_millis(1), || false));
        assert!(waits.wait(Duration::ZERO, || false));
        assert!(!waits.wait(Duration::from_secs(60), || true));
        assert!((0.0..=1.0).contains(&waits.chance()));
        waits.advance(Duration::from_secs(1));
        assert!(waits.waiting().is_empty(), "real time is not moved");
    }
}
