//! What the measurements (`cost.rs`, `scale.rs`) count: processor time, allocations and each
//! thread's wake-ups. Processor time and not the clock, because the machine is shared with other
//! work: a step is run a few times and its least cost counts (Linux only; elsewhere the times
//! are nought).

#![allow(dead_code, unreachable_pub)] // each measurement uses a different part

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

pub mod library;

/// Counts allocations and the bytes asked for.
struct Counting;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

// SAFETY: forwards to the system allocator; the counters are atomics.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        // SAFETY: the caller's contract.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        // SAFETY: the caller's contract.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(new_size as u64, Relaxed);
        // SAFETY: the caller's contract.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Allocations and bytes asked for since the process started.
pub fn allocated() -> (u64, u64) {
    (ALLOCS.load(Relaxed), BYTES.load(Relaxed))
}

/// The processor time every thread of this process has used, ended ones too.
#[cfg(target_os = "linux")]
pub fn processor_time() -> Duration {
    #[repr(C)]
    struct Timespec {
        seconds: i64,
        nanoseconds: i64,
    }
    unsafe extern "C" {
        fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
    }
    /// `CLOCK_PROCESS_CPUTIME_ID` in Linux's headers.
    const PROCESS: i32 = 2;
    let mut time = Timespec {
        seconds: 0,
        nanoseconds: 0,
    };
    // SAFETY: the C library's function with a valid clock and a place of the layout 64-bit Linux
    // gives `struct timespec`.
    unsafe { clock_gettime(PROCESS, &raw mut time) };
    Duration::new(time.seconds as u64, time.nanoseconds as u32)
}

#[cfg(not(target_os = "linux"))]
pub fn processor_time() -> Duration {
    Duration::ZERO
}

/// What one step cost the whole process.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cost {
    pub processor: Duration,
    pub wall: Duration,
    pub allocations: u64,
    pub bytes: u64,
}

/// Runs `step` and says what it cost.
pub fn cost<T>(step: impl FnOnce() -> T) -> (T, Cost) {
    let (allocations, bytes) = allocated();
    let (processor, wall) = (processor_time(), Instant::now());
    let value = step();
    let cost = Cost {
        processor: processor_time() - processor,
        wall: wall.elapsed(),
        allocations: allocated().0 - allocations,
        bytes: allocated().1 - bytes,
    };
    (value, cost)
}

/// The least of `runs` runs, after one that warms the caches.
pub fn least<T>(runs: usize, mut step: impl FnMut() -> T) -> Cost {
    step();
    (0..runs)
        .map(|_| cost(&mut step).1)
        .min_by_key(|c| c.processor)
        .unwrap_or_default()
}

/// The memory this process holds now, in KiB (`VmRSS`), and its file-backed part.
pub fn resident_kib() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |name: &str| {
        status
            .lines()
            .find(|line| line.starts_with(name))
            .and_then(|line| line.split_whitespace().nth(1)?.parse().ok())
            .unwrap_or(0)
    };
    (field("VmRSS:"), field("RssFile:"))
}

/// A thread's name, context switches and CPU ticks, from `/proc/self/task` (empty elsewhere).
#[derive(Debug, Clone, Default)]
pub struct ThreadSample {
    pub name: String,
    pub switches: u64,
    pub ticks: u64,
}

pub fn threads() -> BTreeMap<u32, ThreadSample> {
    let mut out = BTreeMap::new();
    let Ok(tasks) = std::fs::read_dir("/proc/self/task") else {
        return out;
    };
    for entry in tasks.flatten() {
        let Ok(tid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let dir = entry.path();
        let name = std::fs::read_to_string(dir.join("comm")).unwrap_or_default();
        let status = std::fs::read_to_string(dir.join("status")).unwrap_or_default();
        let switches = status
            .lines()
            .filter(|l| {
                l.starts_with("voluntary_ctxt_switches") || l.starts_with("nonvoluntary_ctxt_switches")
            })
            .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
            .sum();
        let stat = std::fs::read_to_string(dir.join("stat")).unwrap_or_default();
        // Fields after the parenthesised name: state is field 3, utime 14, stime 15.
        let after = stat.rsplit_once(')').map(|(_, rest)| rest).unwrap_or("");
        let fields: Vec<&str> = after.split_whitespace().collect();
        let ticks = fields.get(11).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0)
            + fields.get(12).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        out.insert(
            tid,
            ThreadSample {
                name: name.trim().to_owned(),
                switches,
                ticks,
            },
        );
    }
    out
}

/// Waits until `probe` says so.
pub fn wait_until(what: &str, timeout: Duration, mut probe: impl FnMut() -> bool) {
    let end = Instant::now() + timeout;
    while !probe() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
