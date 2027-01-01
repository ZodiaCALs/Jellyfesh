//! Sign In This Device (ADR-0054; docs/ui.md and docs/sign-in-this-device.md):
//! the owner's list of codes can name a Pro server, and a device whose code
//! was entered before that asks once whether to sign in: why, what the server
//! keeps, and until when Pro works without it. The rules, the days and every
//! request are the core's; nothing is sent before the person agrees.
//!
//! It opens by itself while the core says that the person has not seen the
//! offer, after the guides of the first start (`ui::byitself`); Settings ›
//! Extensions and the Pro sheet open it again. Closing it in any way is Not
//! Now.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use jf_core::Command;

use crate::logic::pro::offer;
use crate::ui::i18n::{tr, trf};
use crate::ui::pro::{code_problem_text, date, enter_code};
use crate::ui::state::{Change, app};

const WIDTH: i32 = 460;

thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
}

fn paragraph(text: &str) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).wrap(true).build()
}

/// The dialog.
pub fn present() {
    let a = app();
    if offer(&a.pro.borrow()).is_none() || OPEN.with(|o| o.replace(true)) {
        return;
    }
    let dialog = adw::Dialog::builder()
        .title(tr("Sign In This Device"))
        .content_width(WIDTH)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.add_css_class("sign-in");
    body.append(&paragraph(&tr(
        "Your Jellyfesh Pro code now signs in the devices it is used on, so that the seller can see and limit where it is used.",
    )));
    body.append(&paragraph(&tr(
        "If you sign in, the Jellyfesh Pro server keeps this device’s system and model, the Jellyfesh version, the IP address and the place it suggests, and the times of the first sign-in and the last check, and it counts how often the code is used each day. It never gets the code itself or anything about your music.",
    )));
    let until = paragraph("");
    body.append(&until);
    let problem = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .accessible_role(gtk::AccessibleRole::Alert)
        .build();
    problem.add_css_class("error");
    body.append(&problem);
    // One under the other where a phone's line is too narrow for both.
    let buttons = crate::ui::widgets::flow::Flow::new(8);
    buttons.set_halign(gtk::Align::End);
    let not_now = gtk::Button::with_label(&tr("Not Now"));
    let sign_in = gtk::Button::with_label(&tr("Sign In This Device"));
    sign_in.add_css_class("suggested-action");
    buttons.append(&not_now);
    buttons.append(&sign_in);
    body.append(&buttons);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&body)
        .build();
    view.set_content(Some(&scroller));
    dialog.set_child(Some(&view));
    dialog.set_default_widget(Some(&sign_in));

    let weak = dialog.downgrade();
    not_now.connect_clicked(move |_| {
        if let Some(d) = weak.upgrade() {
            d.close();
        }
    });
    // Why it failed shows here, not in a message too.
    sign_in.connect_clicked(|_| {
        app().send_quiet(Command::SignInDevice);
    });
    // The offer is gone (signed in, or no longer asked for), or needs the
    // code again: closing the dialog then is no Not Now.
    let settled = Rc::new(Cell::new(false));
    let show = {
        let not_now = not_now.downgrade();
        let (dialog, view, until, problem, button) = (
            dialog.downgrade(),
            view.downgrade(),
            until.downgrade(),
            problem.downgrade(),
            sign_in.downgrade(),
        );
        let settled = settled.clone();
        move || {
            let (Some(dialog), Some(view), Some(until), Some(problem), Some(button)) = (
                dialog.upgrade(),
                view.upgrade(),
                until.upgrade(),
                problem.upgrade(),
                button.upgrade(),
            ) else {
                return;
            };
            let now = offer(&app().pro.borrow());
            let Some(now) = now.filter(|o| !o.code_needed) else {
                settled.set(true);
                dialog.close();
                if now.is_some() {
                    enter_code();
                }
                return;
            };
            until.set_label(&match now.until_ms {
                Some(ms) => trf(
                    "Jellyfesh Pro stays on until {date} without it, then pauses until you sign in. Your music and everything else go on as before.",
                    &[("date", &date(ms))],
                ),
                None => tr(
                    "Jellyfesh Pro is paused until you sign in. Your music and everything else go on as before.",
                ),
            });
            let error = now.error.map(code_problem_text);
            problem.set_visible(error.is_some());
            problem.set_label(&error.unwrap_or_default());
            if now.signing_in
                && let Some(not_now) = not_now.upgrade()
            {
                // The focus stays in the dialog, or Escape would not close it.
                not_now.grab_focus();
            }
            button.set_sensitive(!now.signing_in);
            button.set_label(&if now.signing_in {
                tr("Signing In…")
            } else {
                tr("Sign In This Device")
            });
            // As high as what it says now, at the width it has: an error makes it
            // grow, and so does a narrow window, whose whole width it takes.
            let window = app().window.borrow().upgrade().map_or(WIDTH, |w| w.width());
            let (_, height, _, _) = view.measure(gtk::Orientation::Vertical, WIDTH.min(window));
            dialog.set_content_height(height);
        }
    };
    let again = show.clone();
    a.listen_for(&dialog, move |change| {
        if matches!(change, Change::Pro) {
            again();
        }
    });
    let sizes = {
        let again = show.clone();
        Rc::new(RefCell::new(crate::ui::window::size_changes(again)))
    };
    dialog.connect_closed(move |_| {
        sizes.take();
        OPEN.with(|o| o.set(false));
        if !settled.get() {
            app().send_quiet(Command::PutOffSignIn);
        }
    });
    let parent = a.window.borrow().upgrade();
    crate::ui::popups::present(&dialog, parent.as_ref());
    show();
    sign_in.grab_focus();
}
