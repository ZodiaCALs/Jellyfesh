//! Rows and cards that nobody sees yet. A list makes some two hundred of them around
//! what it shows, and binds them all again when its scrollbar jumps. Each is filled
//! when it comes into view; the others when there is time between two frames, so that
//! they have their words and their pictures by then.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use gtk::glib;
use gtk::prelude::*;

use crate::ui::cards::Card;
use crate::ui::rows::ListRow;

/// What is done of it at once: little enough not to hold up a frame.
const SLICE: Duration = Duration::from_millis(2);

/// Whether a row or a card shows what its item says.
#[derive(Debug, Default)]
pub struct Filling {
    stale: Cell<bool>,
    /// It is in the queue.
    waits: Cell<bool>,
}

impl Filling {
    /// What its item says is another thing now.
    pub fn outdate(&self) {
        self.stale.set(true);
    }

    /// Whether it has to be filled now, which is then done.
    pub fn take(&self) -> bool {
        self.stale.take()
    }
}

thread_local! {
    static WAITING: RefCell<VecDeque<glib::WeakRef<gtk::Widget>>> = const { RefCell::new(VecDeque::new()) };
    static AT_IT: Cell<bool> = const { Cell::new(false) };
}

/// Has `widget`, a row or a card, filled when there is time.
pub fn when_there_is_time(widget: &impl IsA<gtk::Widget>, filling: &Filling) {
    if filling.waits.replace(true) {
        return;
    }
    WAITING.with(|w| w.borrow_mut().push_back(widget.upcast_ref().downgrade()));
    if !AT_IT.with(|at_it| at_it.replace(true)) {
        glib::idle_add_local_full(glib::Priority::LOW, fill_some);
    }
}

fn fill_some() -> glib::ControlFlow {
    let begun = Instant::now();
    while begun.elapsed() < SLICE {
        let Some(next) = WAITING.with(|w| w.borrow_mut().pop_front()) else {
            AT_IT.with(|at_it| at_it.set(false));
            return glib::ControlFlow::Break;
        };
        let Some(widget) = next.upgrade() else { continue };
        if let Some(row) = widget.downcast_ref::<ListRow>() {
            row.filling().waits.set(false);
            row.catch_up();
        } else if let Some(card) = widget.downcast_ref::<Card>() {
            card.filling().waits.set(false);
            card.catch_up();
        }
    }
    glib::ControlFlow::Continue
}
