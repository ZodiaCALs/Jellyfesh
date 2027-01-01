//! A bar that runs to its new value instead of jumping there (ADR-0056, "A number,
//! a bar, a ring that changes").

use std::rc::Rc;

use gtk::prelude::*;

use crate::logic::motion::{self, Drive};
use crate::ui::style;
use crate::ui::widgets::motion::Glide;

#[derive(Debug, Clone)]
pub struct Progress {
    pub bar: gtk::ProgressBar,
    glide: Rc<Glide>,
}

impl Default for Progress {
    fn default() -> Self {
        Progress::new()
    }
}

impl Progress {
    pub fn new() -> Progress {
        let bar = gtk::ProgressBar::new();
        let weak = bar.downgrade();
        let glide = Glide::new(&bar, 0.0, move |fraction| {
            if let Some(bar) = weak.upgrade() {
                bar.set_fraction(fraction.clamp(0.0, 1.0));
            }
        });
        Progress { bar, glide }
    }

    /// Runs to `fraction`. Less than before is something else that begins: it is
    /// there at once.
    pub fn set(&self, fraction: f64) {
        let drive = if fraction < self.glide.end() {
            Drive::Jump
        } else {
            motion::value(style::movement())
        };
        self.glide.send(fraction, drive);
    }
}
