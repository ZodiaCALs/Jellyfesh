//! Lists that are read again after a change, but only where somebody sees them.
//! The places' pages stay in memory (ADR-0045), and every song played changes
//! the library: without this each page visited so far would read and draw its
//! lists again at every song, behind the one that shows.

use std::cell::Cell;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;

/// Reads something again after each change: at once while its view shows, else
/// once, as the view shows the next time. Lives as long as its last copy (its
/// view's listener has one).
#[derive(Clone)]
pub struct Fresh(Rc<Inner>);

struct Inner {
    view: glib::WeakRef<gtk::Widget>,
    read: Box<dyn Fn()>,
    /// It changed while the view did not show.
    stale: Cell<bool>,
}

impl Fresh {
    pub fn new(view: &impl IsA<gtk::Widget>, read: impl Fn() + 'static) -> Fresh {
        let view = view.upcast_ref::<gtk::Widget>();
        let inner = Rc::new(Inner {
            view: view.downgrade(),
            read: Box::new(read),
            stale: Cell::new(false),
        });
        let weak = Rc::downgrade(&inner);
        view.connect_map(move |_| {
            if let Some(inner) = weak.upgrade()
                && inner.stale.replace(false)
            {
                (inner.read)();
            }
        });
        Fresh(inner)
    }

    /// What the view shows changed.
    pub fn changed(&self) {
        let shows = self.0.view.upgrade().is_some_and(|view| view.is_mapped());
        self.0.stale.set(!shows);
        if shows {
            (self.0.read)();
        }
    }

    /// Reads now, whether the view shows or not (its first time, a Refresh).
    pub fn now(&self) {
        self.0.stale.set(false);
        (self.0.read)();
    }
}
