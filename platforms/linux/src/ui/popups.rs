//! What opens over the window and closes again: menus and popovers, sheets,
//! notices (ADR-0056). They are the toolkit's, and so is how it moves them: GTK
//! lets a popover appear, and libadwaita grows a sheet and slides a notice its own
//! way and its own time. So the toolkit opens and closes them at once
//! (`style::at_once`), the stylesheet lets them grow (`logic::motion`), and what
//! closes is drawn going on the window's layer, from its last picture: it takes
//! no clicks any more, and what it was over does.
//!
//! In a window as narrow as a phone's, libadwaita's sheet comes from the lower
//! edge and follows the finger; that one is left to it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib, graphene};

use crate::logic::motion::{self, Corner, GROWS, Step};
use crate::ui::state::try_app;
use crate::ui::style;
use crate::ui::widgets::motion::{Keeper, Picture, in_window, picture};
use crate::ui::window;

/// The first widget in `around` with this CSS name, itself included.
fn named(around: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if around.css_name() == name {
        return Some(around.clone());
    }
    let mut child = around.first_child();
    while let Some(c) = child {
        if let Some(found) = named(&c, name) {
            return Some(found);
        }
        child = c.next_sibling();
    }
    None
}

/// Draws `picture`, of something in `widget`'s window, going as `step` says from
/// `at` around `origin`: over the main window, and not for what belongs to another.
fn leave(
    widget: &gtk::Widget,
    picture: Option<Picture>,
    at: Option<(f64, f64)>,
    origin: (f64, f64),
    step: Step,
) {
    let layer = window::flight().filter(|layer| layer.root() == widget.root());
    if let (Some(layer), Some(picture), Some(at)) = (layer, picture, at) {
        layer.close(picture, at, origin, step);
    }
}

// ---- Menus and popovers --------------------------------------------------------------------

/// The class of a popover that has been told how to grow.
const TOLD: &str = "jf-popover";

/// Lets a popover grow out of the corner at its button as it opens, and go as it
/// closes.
pub fn grows(popover: &impl IsA<gtk::Popover>) {
    let popover = popover.upcast_ref::<gtk::Popover>();
    if popover.has_css_class(TOLD) {
        return;
    }
    popover.add_css_class(TOLD);
    let open = Rc::new(Open {
        corner: Cell::new(Corner { x: 50, y: 0 }),
        at: Cell::new(None),
        contents: RefCell::new(None),
    });
    let opened = open.clone();
    popover.connect_map(move |popover| {
        let corner = corner_at_button(popover);
        for name in Corner::names() {
            popover.remove_css_class(&name);
        }
        popover.add_css_class(&corner.name());
        opened.corner.set(corner);
        opened.at.set(place_in_window(popover));
        *opened.contents.borrow_mut() = popover.first_child().map(|c| Keeper::of(&c));
        // Without a compositor nothing shows through it.
        if gdk::Display::default().is_some_and(|d| d.is_composited()) {
            popover.add_css_class(GROWS);
        }
    });
    popover.connect_unmap(move |popover| {
        popover.remove_css_class(GROWS);
        let picture = open.contents.take().and_then(|contents| contents.picture());
        let at = popover.first_child().and_then(|contents| {
            let (x, y) = open.at.get()?;
            let corner = contents.compute_point(popover, &graphene::Point::zero())?;
            Some((x + f64::from(corner.x()), y + f64::from(corner.y())))
        });
        let going = motion::popup(style::movement()).going;
        let origin = open.corner.get().share();
        leave(popover.upcast_ref(), picture, at, origin, going);
    });
}

/// How an open popover came, and what it shows.
struct Open {
    corner: Cell<Corner>,
    /// Where it opened in its window; once it has closed nothing says so.
    at: Cell<Option<(f64, f64)>>,
    contents: RefCell<Option<Keeper>>,
}

/// Where a popover is in its window.
fn place_in_window(popover: &gtk::Popover) -> Option<(f64, f64)> {
    let popup = popover.surface()?.downcast::<gdk::Popup>().ok()?;
    let window = popover.root()?.downcast::<gtk::Window>().ok()?;
    // Both are counted from the corner of their surfaces, which have room for
    // their shadows.
    let (wx, wy) = window.surface_transform();
    let (px, py) = popover.surface_transform();
    Some((
        f64::from(popup.position_x()) - wx + px,
        f64::from(popup.position_y()) - wy + py,
    ))
}

/// The corner of an open popover at the button it came from, or at the place it
/// points to.
fn corner_at_button(popover: &gtk::Popover) -> Corner {
    let (_, size) = popover.preferred_size();
    let middle = || {
        let parent = popover.parent()?;
        let (pointing, rect) = popover.pointing_to();
        let (x, y) = if pointing {
            (
                f64::from(rect.x()) + f64::from(rect.width()) / 2.0,
                f64::from(rect.y()) + f64::from(rect.height()) / 2.0,
            )
        } else {
            (f64::from(parent.width()) / 2.0, f64::from(parent.height()) / 2.0)
        };
        let (left, top) = in_window(&parent)?;
        let (px, py) = place_in_window(popover)?;
        Some((left + x - px, top + y - py))
    };
    let (width, height) = (f64::from(size.width()), f64::from(size.height()));
    middle().map_or(Corner { x: 50, y: 0 }, |(x, y)| Corner::at(x, y, width, height))
}

// ---- Sheets --------------------------------------------------------------------------------

/// Whether libadwaita shows a dialog as a sheet from the lower edge in a window of
/// this size (AdwDialog's own rule).
fn from_below(window: &gtk::Widget) -> bool {
    as_on_a_phone(window.width()) || window.height() <= 360
}

/// Whether a window `width` px wide shows its sheets from the lower edge.
pub fn as_on_a_phone(width: i32) -> bool {
    width <= 450
}

const MIDDLE: (f64, f64) = (0.5, 0.5);

/// Lets a dialog go as the table says once it closes, however that comes about.
fn goes(dialog: &impl IsA<adw::Dialog>) {
    dialog.upcast_ref::<adw::Dialog>().connect_closed(|dialog| {
        let Some(floating) = named(dialog.upcast_ref(), "floating-sheet") else {
            return;
        };
        let going = motion::sheet(style::movement()).going;
        // It closes in this very moment; the picture goes on without it.
        for (part, step) in [("dimming", Step::fade(going.fade)), ("sheet", going)] {
            if let Some(part) = named(&floating, part) {
                leave(&part, picture(&part), in_window(&part), MIDDLE, step);
            }
        }
        style::at_once_for_now();
    });
}

/// Opens a dialog over `parent`'s window.
pub fn present(dialog: &impl IsA<adw::Dialog>, parent: Option<&impl IsA<gtk::Widget>>) {
    let window = parent.and_then(|p| p.root()).map(|r| r.upcast::<gtk::Widget>());
    hand_focus_back(dialog, window.as_ref());
    if window.as_ref().is_some_and(from_below) {
        dialog.present(parent);
        return;
    }
    goes(dialog);
    style::at_once(|| dialog.present(parent));
    dialog.upcast_ref::<adw::Dialog>().add_css_class(GROWS);
}

/// Opens a question over `parent`'s window and waits for its answer.
pub async fn ask(dialog: &adw::AlertDialog, parent: Option<&impl IsA<gtk::Widget>>) -> glib::GString {
    let window = parent.and_then(|p| p.root()).map(|r| r.upcast::<gtk::Widget>());
    hand_focus_back(dialog, window.as_ref());
    let (send, answer) = async_channel::bounded(1);
    let choose = || {
        dialog
            .clone()
            .choose(parent, gtk::gio::Cancellable::NONE, move |response| {
                let _ = send.try_send(response);
            });
    };
    if window.as_ref().is_some_and(from_below) {
        choose();
    } else {
        goes(dialog);
        style::at_once(choose);
        dialog.add_css_class(GROWS);
    }
    answer.recv().await.unwrap_or_default()
}

/// The focus goes back to what opened a sheet. Where that is gone by then (who signed in
/// has no Sign In… any more), it goes to what is nearest to its place now: the toolkit
/// gives it to the window's first button.
fn hand_focus_back(dialog: &impl IsA<adw::Dialog>, window: Option<&gtk::Widget>) {
    let focus = window
        .and_then(|window| window.root())
        .and_then(|root| root.focus());
    let around: Vec<_> = std::iter::successors(focus, |widget| widget.parent())
        .map(|widget| widget.downgrade())
        .collect();
    dialog.upcast_ref::<adw::Dialog>().connect_closed(move |_| {
        let around = around.clone();
        // What closed it may be changing the page just now.
        glib::idle_add_local_once(move || {
            let here = |widget: &gtk::Widget| widget.is_mapped();
            let nearest = around.iter().position(|w| w.upgrade().is_some_and(|w| here(&w)));
            if let Some(nearest) = nearest.filter(|n| *n > 0)
                && let Some(widget) = around[nearest].upgrade()
            {
                widget.child_focus(gtk::DirectionType::TabForward);
            }
        });
    });
}

/// Gives a sheet, `width` px wide where there is room, the height of what it says now:
/// it keeps the one it opened with otherwise.
pub fn fit_height(sheet: &adw::Dialog, content: &impl IsA<gtk::Widget>, width: i32) {
    let window = try_app().and_then(|a| a.window.borrow().upgrade());
    let across = window.map_or(width, |window| window.width().min(width));
    let (_, height, _, _) = content.measure(gtk::Orientation::Vertical, across);
    sheet.set_content_height(height);
}

/// Closes the menu or the sheet that `widget` is in.
pub fn close_around(widget: &impl IsA<gtk::Widget>) {
    let popover = widget.ancestor(gtk::Popover::static_type());
    if let Some(popover) = popover.and_downcast::<gtk::Popover>() {
        popover.popdown();
        return;
    }
    let sheet = widget.ancestor(adw::Dialog::static_type());
    if let Some(sheet) = sheet.and_downcast::<adw::Dialog>() {
        sheet.close();
    }
}

// ---- Notices -------------------------------------------------------------------------------

/// Shows a notice in `overlay`.
pub fn notice(overlay: &adw::ToastOverlay, toast: adw::Toast) {
    // Before the overlay hears of it, which then takes it away.
    let around = overlay.downgrade();
    toast.connect_dismissed(move |_| {
        let Some(overlay) = around.upgrade() else { return };
        if let Some(widget) = shown_in(&overlay) {
            let going = motion::notice(style::movement()).going;
            leave(&widget, picture(&widget), in_window(&widget), MIDDLE, going);
        }
        style::at_once_for_now();
        // The next one that waited.
        glib::idle_add_local_full(glib::Priority::HIGH, move || {
            if let Some(next) = shown_in(&overlay) {
                next.add_css_class(GROWS);
            }
            glib::ControlFlow::Break
        });
    });
    style::at_once(|| overlay.add_toast(toast));
    if let Some(widget) = shown_in(overlay) {
        widget.add_css_class(GROWS);
    }
}

/// The notice that shows in `overlay`: the last of the widgets of its own.
fn shown_in(overlay: &adw::ToastOverlay) -> Option<gtk::Widget> {
    overlay.last_child().filter(|w| w.css_name() == "toast")
}
