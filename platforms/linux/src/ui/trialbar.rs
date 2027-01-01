//! The bar Settings shows while new looks are tried (ADR-0046): under the
//! header bar, "Trying a new look." with Undo and Keep. Keep saves the
//! trial, or opens the Pro sheet when it tries a Pro look while Pro is off
//! (the core keeps it once a code turns Pro on). Leaving Settings ›
//! Appearance or Customize's settings undoes a trial that was not kept.

use adw::prelude::*;
use jf_core::Command;

use crate::logic::motion;
use crate::logic::trial::{self, Keep, Note};
use crate::ui::i18n::tr;
use crate::ui::state::{Change, app, soon};
use crate::ui::widgets::buttons::small_pill;
use crate::ui::widgets::motion::{MotionBin, picture};
use crate::ui::{pro, style};

/// The bar over `page`, which makes way for it; hidden while nothing is tried.
pub fn bar(page: &MotionBin) -> MotionBin {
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
    let undo = small_pill(&tr("Undo"));
    let keep = small_pill(&tr("Keep"));
    keep.add_css_class("suggested-action");
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.add_css_class("trial-bar");
    row.append(&words);
    row.append(&undo);
    row.append(&keep);
    row.update_property(&[gtk::accessible::Property::Label(&tr("Trying a new look."))]);
    // It comes out from under the header bar.
    let bar = MotionBin::new(&row);
    bar.set_overflow(gtk::Overflow::Hidden);
    bar.set_visible(false);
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
        let (bar, page) = (bar.downgrade(), page.downgrade());
        let (note, row) = (note.downgrade(), row.downgrade());
        move || {
            let (Some(bar), Some(page)) = (bar.upgrade(), page.upgrade()) else {
                return;
            };
            let (Some(note), Some(row)) = (note.upgrade(), row.upgrade()) else {
                return;
            };
            let Some(n) = trial::bar(&app().trial.borrow()) else {
                go(&bar, &page);
                return;
            };
            note.set_label(&match n {
                Note::KeepOrUndo => tr("Keep it, or Undo to go back."),
                Note::NeedsPro => tr("Keeping it needs Jellyfesh Pro."),
            });
            if !bar.is_visible() {
                come(&bar, &page);
                // Orca hears it when it comes.
                row.announce(
                    &tr("Trying a new look."),
                    gtk::AccessibleAnnouncementPriority::Medium,
                );
            }
        }
    };
    show();
    app().listen_for(&bar, move |c| {
        if matches!(c, Change::Trial | Change::Pro) {
            show();
        }
    });
    bar
}

fn come(bar: &MotionBin, page: &MotionBin) {
    let m = style::movement();
    page.make_way(motion::rows(m).glide, || bar.set_visible(true));
    let (_, height, _, _) = bar.measure(gtk::Orientation::Vertical, page.width());
    bar.come(motion::bar(m, f64::from(height)).coming);
}

fn go(bar: &MotionBin, page: &MotionBin) {
    if !bar.is_visible() {
        return;
    }
    let m = style::movement();
    let was = picture(bar);
    page.make_way(motion::rows(m).glide, || bar.set_visible(false));
    if let Some(was) = was {
        let (width, height) = (page.width() as f32, page.height() as f32);
        let under = gtk::graphene::Rect::new(0.0, 0.0, width, height + was.height as f32);
        page.part_with(was.clone(), motion::bar(m, was.height).going, Some(under));
    }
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
        soon(left);
    });
}
