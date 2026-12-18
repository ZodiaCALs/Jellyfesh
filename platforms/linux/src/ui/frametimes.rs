//! Frame timings, for measuring how quickly the window switches (ADR-0045).
//!
//! With `JELLYFESH_FRAME_TIMES=1` in the environment, every frame of the main
//! window is written to standard error as `jf-frame <start> <took> <gap>`:
//! when GTK began it (µs on the monotonic clock), how long GTK took for it
//! from `before-paint` to `after-paint` (animations, layout, drawing and
//! handing the frame over) and how long since the frame before began. Each
//! switch writes `jf-mark <time> <what>` as it starts (a place, Now Playing
//! opening or closing, a pane), so the frames that follow are its frames.
//! Without the variable nothing is connected and `mark` returns at once.

use std::cell::Cell;
use std::sync::OnceLock;

use gtk::glib;
use gtk::prelude::*;

/// Whether frame timings were asked for (read once).
fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED
        .get_or_init(|| std::env::var_os("JELLYFESH_FRAME_TIMES").is_some_and(|v| !v.is_empty() && v != "0"))
}

/// Writes the frames of `window` from when it is first realized.
pub fn install(window: &impl IsA<gtk::Widget>) {
    if !enabled() {
        return;
    }
    window.connect_realize(|window| {
        let Some(clock) = window.frame_clock() else {
            return;
        };
        let started = std::rc::Rc::new(Cell::new(0_i64));
        let previous = std::rc::Rc::new(Cell::new(0_i64));
        {
            let started = started.clone();
            clock.connect_before_paint(move |_| started.set(glib::monotonic_time()));
        }
        clock.connect_after_paint(move |_| {
            let start = started.get();
            if start == 0 {
                return;
            }
            let gap = if previous.get() == 0 {
                0
            } else {
                start - previous.get()
            };
            previous.set(start);
            eprintln!("jf-frame {start} {} {gap}", glib::monotonic_time() - start);
        });
    });
}

/// Notes that a switch starts now (`what`: "section albums", "now-playing open", …).
pub fn mark(what: &str) {
    if enabled() {
        eprintln!("jf-mark {} {what}", glib::monotonic_time());
    }
}
