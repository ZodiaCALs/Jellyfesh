//! What opens over the window by itself, one after another (`logic::byitself`):
//! the welcome guide, the plugin guide and the offer to sign this device in,
//! each when the core says that it has not been seen, and never over the
//! opening animation or a dialog that is open.

use std::cell::Cell;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;

use crate::logic::byitself::{Sheet, due, next};
use crate::logic::pro::offers_itself;
use crate::ui::state::{Change, app, try_app};
use crate::ui::{opening, pluginguide, prosignin, welcome};

thread_local! {
    /// The last one that opened.
    static LAST: Cell<Option<Sheet>> = const { Cell::new(None) };
}

/// Opens what is due, now and whenever something becomes due or is out of the
/// way.
pub fn follow() {
    app().listen(|change| {
        if matches!(change, Change::Pro | Change::Settings) {
            soon();
        }
    });
    if let Some(window) = app().window.borrow().upgrade() {
        window.connect_visible_dialog_notify(|_| soon());
        // Over the window, once it is there.
        window.connect_map(|_| {
            glib::idle_add_local_once(open_next);
        });
    }
    glib::idle_add_local_once(open_next);
}

/// After what is going on now: a dialog closing, or another about to open.
pub fn soon() {
    glib::timeout_add_local_once(Duration::from_millis(250), open_next);
}

fn open_next() {
    let Some(a) = try_app() else { return };
    let due = due(&a.settings.borrow(), offers_itself(&a.pro.borrow()));
    let Some(sheet) = next(due, LAST.get()) else {
        if due.is_none() {
            LAST.set(None);
        }
        return;
    };
    let window = a.window.borrow().upgrade();
    let free = window.is_some_and(|w| w.is_mapped() && w.visible_dialog().is_none());
    if !free || opening::playing() {
        return;
    }
    LAST.set(Some(sheet));
    match sheet {
        Sheet::WelcomeGuide => welcome::present(),
        Sheet::PluginGuide => pluginguide::present(),
        Sheet::SignIn => prosignin::present(),
    }
}
