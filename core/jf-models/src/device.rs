//! The computer or phone the models run on: what it can hold, and how long
//! a model would work there. The catalogues recommend a model by it, and a
//! device is offered only what it can run.

use std::num::NonZero;
use std::time::Duration;

/// A computer, or a phone or tablet, as far as choosing a model goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Device {
    /// Its memory in bytes, where it is known.
    pub memory_bytes: Option<u64>,
    /// How many threads its processor runs at once.
    pub cores: usize,
    /// A phone or a tablet: most of the memory is the system's and other
    /// apps', an app that takes too much is ended, and a core does less.
    pub phone: bool,
}

/// How much longer a phone's core works on the same than a computer's.
const PHONE_SLOWNESS: u32 = 2;

impl Device {
    /// This device. Its memory is read from `/proc/meminfo` (Linux and
    /// Android); elsewhere the caller asks the system and fills it in.
    pub fn this() -> Device {
        Device {
            memory_bytes: std::fs::read_to_string("/proc/meminfo")
                .ok()
                .and_then(|text| memory_total(&text)),
            cores: std::thread::available_parallelism().map_or(1, NonZero::get),
            phone: cfg!(any(target_os = "android", target_os = "ios")),
        }
    }

    /// Whether a model that takes `bytes` of memory while it works runs here:
    /// within two thirds of a computer's memory, a third of a phone's. Where
    /// the memory is not known, every model is taken to run.
    pub fn runs(&self, bytes: u64) -> bool {
        let share = if self.phone { 1 } else { 2 };
        self.memory_bytes
            .is_none_or(|memory| bytes.saturating_mul(3) <= memory.saturating_mul(share))
    }

    /// Whether `bytes` are little enough here to work beside everything else
    /// the person does: half of what [`Device::runs`] allows. Without knowing
    /// the memory, a gigabyte on a computer and half of one on a phone.
    pub fn spares(&self, bytes: u64) -> bool {
        match self.memory_bytes {
            Some(_) => self.runs(bytes.saturating_mul(2)),
            None => bytes <= if self.phone { 1 << 29 } else { 1 << 30 },
        }
    }

    /// The threads a model works with here: `min(4, cores − 1)`, at least
    /// one, so that the rest of the app and the system keep a core.
    pub fn threads(&self) -> usize {
        self.cores.saturating_sub(1).clamp(1, 4)
    }

    /// About how long work takes here that keeps one core of an ordinary
    /// computer busy for `seconds`.
    pub fn takes(&self, seconds: u32) -> Duration {
        let slowness = if self.phone { PHONE_SLOWNESS } else { 1 };
        Duration::from_secs(u64::from(seconds) * u64::from(slowness)) / self.threads() as u32
    }
}

/// `MemTotal` of `/proc/meminfo`, in bytes.
fn memory_total(text: &str) -> Option<u64> {
    let line = text.lines().find_map(|line| line.strip_prefix("MemTotal:"))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kib * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    fn device(memory_gb: u64, cores: usize, phone: bool) -> Device {
        Device {
            memory_bytes: Some(memory_gb * GB),
            cores,
            phone,
        }
    }

    #[test]
    fn a_phone_runs_less_than_a_computer_of_the_same_memory() {
        let (computer, phone) = (device(6, 8, false), device(6, 8, true));
        assert!(computer.runs(4 * GB) && !computer.runs(4 * GB + 1));
        assert!(phone.runs(2 * GB) && !phone.runs(2 * GB + 1));
        assert!(computer.spares(2 * GB) && !computer.spares(2 * GB + 1));
        assert!(phone.spares(GB) && !phone.spares(GB + 1));
        // Where the memory is not known, everything is offered, and little recommended.
        for phone in [false, true] {
            let unknown = Device {
                memory_bytes: None,
                ..device(0, 8, phone)
            };
            assert!(unknown.runs(u64::MAX));
            assert!(unknown.spares(GB / 2) && !unknown.spares(2 * GB));
        }
    }

    #[test]
    fn a_core_is_left_to_the_rest() {
        let threads = |cores| device(8, cores, false).threads();
        assert_eq!([0, 1, 2, 4, 5, 16].map(threads), [1, 1, 1, 3, 4, 4]);
        assert_eq!(device(8, 8, false).takes(400), Duration::from_secs(100));
        assert_eq!(device(8, 8, true).takes(400), Duration::from_secs(200));
        assert_eq!(device(8, 2, false).takes(400), Duration::from_secs(400));
    }

    #[test]
    fn the_memory_comes_from_the_system() {
        let text = "MemTotal:       16384256 kB\nMemFree:         1024000 kB\n";
        assert_eq!(memory_total(text), Some(16_384_256 * 1024));
        for bad in ["", "MemTotal: lots", "MemTotal: 12 MB", "MemFree: 12 kB"] {
            assert_eq!(memory_total(bad), None, "{bad}");
        }
        let this = Device::this();
        assert!(this.cores >= 1);
        if cfg!(target_os = "linux") {
            assert!(
                this.memory_bytes.is_some_and(|bytes| bytes > 100_000_000),
                "{this:?}"
            );
        }
    }
}
