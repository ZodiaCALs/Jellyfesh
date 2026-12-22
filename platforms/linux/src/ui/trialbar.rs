//! The bar Settings shows while new looks are tried (ADR-0046): under the
//! header bar, "Trying a new look." with Undo and Keep. Keep saves the
//! trial, or opens the Pro sheet when it tries a Pro look while Pro is off
//! (the core keeps it once a code turns Pro on). Leaving Settings ›
//! Appearance or Customize's settings undoes a trial that was not kept.

use adw::prelude::*;
use gtk::glib;
use jf_core::Command;

use crate::logic::trial::{self, Keep, Note};
use crate::ui::i18n::tr;
use crate::ui::pro;
use crate::ui::state::{Change, app};

/// The bar, hidden while nothing is tried.
pub fn bar() -> gtk::Revealer {
    let title = gtk::Label::builder()
        .label(tr("Trying a new look."))
        .xalign(0.0)
        .wrap(true)
        .build();
    title.add_css_class("heading");
    let note = gtk::Label::builder().xalign(0.0).wrap(true).build();
    note.add_css_class("trial-note");
    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.set_hexpand(true);
    words.set_valign(gtk::Align::Center);
    words.append(&title);
    words.append(&note);
    let undo = gtk::Button::with_label(&tr("Undo"));
    undo.add_css_class("pill");
    undo.set_valign(gtk::Align::Center);
    let keep = gtk::Button::with_label(&tr("Keep"));
    keep.add_css_class("pill");
    keep.add_css_class("suggested-action");
    keep.set_valign(gtk::Align::Center);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.add_css_class("trial-bar");
    row.append(&words);
    row.append(&undo);
    row.append(&keep);
    row.update_property(&[gtk::accessible::Property::Label(&tr("Trying a new look."))]);
    // It slides down, or fades in while motion is reduced (ADR-0045 §2).
    let transition = if crate::ui::style::reduce_effects() {
        gtk::RevealerTransitionType::Crossfade
    } else {
        gtk::RevealerTransitionType::SlideDown
    };
    let revealer = gtk::Revealer::builder()
        .transition_type(transition)
        .transition_duration(jf_tokens::switching::POPUP_MS)
        .child(&row)
        .build();
    undo.connect_clicked(|_| {
        app().send(Command::UndoTrial);
    });
    keep.connect_clicked(|_| {
        let a = app();
        let shown = a.trial.borrow().clone();
        if trial::keep(&shown) == Keep::ProSheet {
            pro::present_sheet();
        }
        a.send(Command::KeepTrial);
    });
    let show = {
        let (revealer, note, row) = (revealer.downgrade(), note.downgrade(), row.downgrade());
        move || {
            let (Some(revealer), Some(note), Some(row)) = (revealer.upgrade(), note.upgrade(), row.upgrade())
            else {
                return;
            };
            let shown = trial::bar(&app().trial.borrow());
            if let Some(n) = shown {
                note.set_label(&match n {
                    Note::KeepOrUndo => tr("Keep it, or Undo to go back."),
                    Note::NeedsPro => tr("Keeping it needs Jellyfesh Pro."),
                });
                if !revealer.reveals_child() {
                    // Orca hears it when it comes.
                    row.announce(
                        &tr("Trying a new look."),
                        gtk::AccessibleAnnouncementPriority::Medium,
                    );
                }
            }
            revealer.set_reveal_child(shown.is_some());
        }
    };
    show();
    app().listen_for(&revealer, move |c| {
        if matches!(c, Change::Trial | Change::Pro) {
            show();
        }
    });
    revealer
}

/// Undoes a trial that was not kept: the page that started it was left.
pub fn left() {
    let a = app();
    let active = trial::undo_on_leaving(&a.trial.borrow());
    if active {
        a.send(Command::UndoTrial);
    }
}

/// Undoes a trial when `page` is no longer on screen: another Settings
/// section, another page, or the window hidden. A dialog over it (the Pro
/// sheet) leaves it on screen.
pub fn undo_when_left(page: &impl IsA<gtk::Widget>) {
    page.connect_unmap(|_| {
        // After the change that hid it has been applied.
        glib::idle_add_local_once(left);
    });
}
