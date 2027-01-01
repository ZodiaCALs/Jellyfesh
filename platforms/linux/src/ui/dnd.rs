//! Drag-and-drop reordering for list views (queue, playlist entries).
//!
//! Each row is a drag source carrying its position and a drop target; a
//! drop above or below a row becomes one move command (`logic::queue`).
//!
//! Where things move (ADR-0056) the row is lifted out of the list, a little larger
//! and with a shadow, and the others make room where it would land
//! (`ui::rowmoves`); else a line shows where. A drop leaves them so until the core
//! has moved the entry and the list shows it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::logic::motion::{self, Look};
use crate::logic::queue::{Drop, move_target};
use crate::ui::rowmoves;
use crate::ui::rows::ListRow;
use crate::ui::style;
use crate::ui::widgets::motion::MotionBin;

/// Called with (from, target row, side) when a row is dropped.
pub type OnMove = Rc<dyn Fn(u32, u32, Drop)>;

/// The row that is dragged.
struct Dragged {
    list: glib::WeakRef<gtk::ListView>,
    from: u32,
    height: f64,
    /// It is out of the list, and the others make room.
    lifted: bool,
    dropped: bool,
}

thread_local! {
    static DRAGGED: RefCell<Option<Dragged>> = const { RefCell::new(None) };
}

/// Around the lifted row, for its shadow and for growing (style.css, `.drag-row`).
const ROOM: i32 = 24;

/// Makes the row inside `item` draggable and a drop target.
pub fn attach(row: &impl IsA<gtk::Widget>, item: &gtk::ListItem, on_move: OnMove) {
    let row = row.as_ref();
    row.add_controller(source(row, item));
    row.add_controller(target(row, item, on_move));
}

fn source(row: &gtk::Widget, item: &gtk::ListItem) -> gtk::DragSource {
    let source = gtk::DragSource::new();
    source.set_actions(gdk::DragAction::MOVE);
    // Where the pointer took it.
    let held = Rc::new(std::cell::Cell::new((0.0, 0.0)));
    let weak_item = item.downgrade();
    let taken = held.clone();
    source.connect_prepare(move |_, x, y| {
        taken.set((x, y));
        let item = weak_item.upgrade()?;
        Some(gdk::ContentProvider::for_value(&item.position().to_value()))
    });
    let (weak_row, weak_item) = (row.downgrade(), item.downgrade());
    source.connect_drag_begin(move |_, drag| {
        let (Some(row), Some(item)) = (weak_row.upgrade(), weak_item.upgrade()) else {
            return;
        };
        let lifted = style::movement().travels() && show_lifted(&row, drag, held.get());
        if !lifted {
            row.add_css_class("dragging");
        }
        DRAGGED.with(|d| {
            *d.borrow_mut() = Some(Dragged {
                list: row
                    .ancestor(gtk::ListView::static_type())
                    .and_downcast::<gtk::ListView>()
                    .map(|list| list.downgrade())
                    .unwrap_or_default(),
                from: item.position(),
                height: f64::from(row.height()),
                lifted,
                dropped: false,
            });
        });
        if lifted {
            lift(&row);
        }
    });
    let weak_row = row.downgrade();
    source.connect_drag_end(move |_, _, _| {
        if let Some(row) = weak_row.upgrade() {
            row.remove_css_class("dragging");
        }
        let Some(dragged) = DRAGGED.with(|d| d.borrow_mut().take()) else {
            return;
        };
        let list = dragged.list.clone();
        let back = move || {
            if let Some(list) = list.upgrade().filter(|_| dragged.lifted) {
                rowmoves::put_back(&list);
            }
        };
        if dragged.dropped {
            // The list shows the move in a moment; if nothing comes of it, all is
            // as it was.
            const SOON: Duration = Duration::from_millis(700);
            glib::timeout_add_local_once(SOON, back);
        } else {
            back();
        }
    });
    source
}

/// Shows the row under the pointer as it was in the list, rising from it; false
/// without a picture of it.
fn show_lifted(row: &gtk::Widget, drag: &gdk::Drag, (x, y): (f64, f64)) -> bool {
    let Some(picture) = row.downcast_ref::<ListRow>().and_then(|r| r.mover().last(r)) else {
        return false;
    };
    let snapshot = gtk::Snapshot::new();
    picture.draw(&snapshot);
    let size = gtk::graphene::Size::new(picture.width as f32, picture.height as f32);
    let image = gtk::Picture::builder()
        .can_shrink(false)
        .content_fit(gtk::ContentFit::Fill)
        .build();
    image.set_paintable(snapshot.to_paintable(Some(&size)).as_ref());
    image.add_css_class("drag-row");
    let bin = MotionBin::new(&image);
    bin.connect_map(|bin| {
        let m = style::movement();
        let look = Look {
            scale: motion::dragged(m),
            ..Look::REST
        };
        bin.send(look, motion::rows(m).glide);
    });
    let Ok(icon) = gtk::DragIcon::for_drag(drag).downcast::<gtk::DragIcon>() else {
        return false;
    };
    icon.set_child(Some(&bin));
    drag.set_hotspot(x as i32 + ROOM, y as i32 + ROOM);
    true
}

/// Takes the row out of the list: its place stays empty.
fn lift(row: &gtk::Widget) {
    if let Some(row) = row.downcast_ref::<ListRow>() {
        let away = Look {
            opacity: 0.0,
            ..Look::REST
        };
        row.mover().send(row, away, motion::Drive::Jump);
    }
}

fn target(row: &gtk::Widget, item: &gtk::ListItem, on_move: OnMove) -> gtk::DropTarget {
    let target = gtk::DropTarget::new(glib::Type::U32, gdk::DragAction::MOVE);
    let (weak_row, weak_item) = (row.downgrade(), item.downgrade());
    target.connect_motion(move |_, _, y| {
        if let (Some(row), Some(item)) = (weak_row.upgrade(), weak_item.upgrade()) {
            let side = Drop::at(y, f64::from(row.height()));
            if !make_room(&row, item.position(), side) {
                let classes = classes_with(&row, side);
                let refs: Vec<&str> = classes.iter().map(String::as_str).collect();
                row.set_css_classes(&refs);
            }
        }
        gdk::DragAction::MOVE
    });
    let weak_row = row.downgrade();
    target.connect_leave(move |_| {
        if let Some(row) = weak_row.upgrade() {
            row.remove_css_class("drop-above");
            row.remove_css_class("drop-below");
        }
    });
    let weak_item = item.downgrade();
    let weak_row = row.downgrade();
    target.connect_drop(move |_, value, _, y| {
        let (Some(item), Some(row)) = (weak_item.upgrade(), weak_row.upgrade()) else {
            return false;
        };
        row.remove_css_class("drop-above");
        row.remove_css_class("drop-below");
        let Ok(from) = value.get::<u32>() else {
            return false;
        };
        let side = Drop::at(y, f64::from(row.height()));
        DRAGGED.with(|d| {
            if let Some(dragged) = d.borrow_mut().as_mut() {
                dragged.dropped = true;
            }
        });
        on_move(from, item.position(), side);
        true
    });
    target
}

/// Lets the others make room for the row that is dragged, were it dropped `side` of
/// the row at `target`; false when it was not lifted out of this list.
fn make_room(row: &gtk::Widget, target: u32, side: Drop) -> bool {
    DRAGGED.with(|d| {
        let d = d.borrow();
        let Some(dragged) = d.as_ref().filter(|d| d.lifted) else {
            return false;
        };
        let Some(list) = dragged.list.upgrade().filter(|list| row.is_ancestor(list)) else {
            return false;
        };
        let len = list.model().map_or(0, |m| m.n_items());
        let to = move_target(dragged.from as usize, target as usize, side, len as usize);
        let to = to.map_or(dragged.from, |to| to as u32);
        rowmoves::room_for(&list, dragged.from, to, dragged.height);
        true
    })
}

fn classes_with(row: &gtk::Widget, side: Drop) -> Vec<String> {
    let mut classes: Vec<String> = row
        .css_classes()
        .iter()
        .map(|c| c.to_string())
        .filter(|c| c != "drop-above" && c != "drop-below")
        .collect();
    classes.push(match side {
        Drop::Before => "drop-above".into(),
        Drop::After => "drop-below".into(),
    });
    classes
}
