//! Frame timings, for measuring how quickly the window switches (ADR-0045).
//!
//! With `JELLYFESH_FRAME_TIMES=1` in the environment, every frame of the main
//! window is written to standard error as `jf-frame <start> <took> <gap>`:
//! when GTK began it (µs on the monotonic clock), how long GTK took for it
//! from `before-paint` to `after-paint` (animations, layout, drawing and
//! handing the frame over) and how long since the frame before began. Each
//! switch writes `jf-mark <time> <what>` as it starts (a place, Now Playing
//! opening or closing, a pane), so the frames that follow are its frames.
//! The application then has the action `fling`, too: it scrolls the page that
//! shows by so many px a frame for so many frames (`100:120`), and writes a
//! mark before and after. Without the variable nothing is connected and `mark`
//! returns at once.

use std::cell::Cell;
use std::sync::OnceLock;

use gtk::prelude::*;
use gtk::{gio, glib};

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
        add_fling(window.upcast_ref());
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

/// Adds the `fling` action to the application of `window`.
fn add_fling(window: &gtk::Widget) {
    let Some(app) = window.downcast_ref::<gtk::Window>().and_then(|w| w.application()) else {
        return;
    };
    let fling = gio::SimpleAction::new("fling", Some(glib::VariantTy::STRING));
    let window = window.downgrade();
    fling.connect_activate(move |_, how| {
        let how = how.and_then(|v| v.str()).unwrap_or_default();
        let (Some((step, frames)), Some(window)) = (how.split_once(':'), window.upgrade()) else {
            return;
        };
        let (Ok(step), Ok(frames)) = (step.parse::<f64>(), frames.parse::<u32>()) else {
            return;
        };
        let Some(scroll) = longest_list(&window) else {
            return;
        };
        let moves = scroll.vadjustment();
        let left = Cell::new(frames);
        mark("fling");
        scroll.add_tick_callback(move |_, _| {
            if left.get() == 0 {
                mark("fling done");
                return glib::ControlFlow::Break;
            }
            left.set(left.get() - 1);
            moves.set_value(moves.value() + step);
            glib::ControlFlow::Continue
        });
    });
    app.add_action(&fling);
}

/// Of the lists that show, the one with the most to scroll.
fn longest_list(widget: &gtk::Widget) -> Option<gtk::ScrolledWindow> {
    let room = |scroll: &gtk::ScrolledWindow| {
        let a = scroll.vadjustment();
        a.upper() - a.page_size()
    };
    let own = widget
        .downcast_ref::<gtk::ScrolledWindow>()
        .filter(|scroll| scroll.is_mapped())
        .cloned();
    let mut child = widget.first_child();
    let children = std::iter::from_fn(move || {
        let next = child.take()?;
        child = next.next_sibling();
        Some(next)
    });
    children
        .filter_map(|child| longest_list(&child))
        .chain(own)
        .max_by(|a, b| room(a).total_cmp(&room(b)))
}
