//! Rows and covers on their way (ADR-0056): those of a list that shows for the
//! first time come one after another, and where rows are added, removed, sorted or
//! moved the others glide to their new places.
//!
//! The list is laid out as it will be, and its rows draw themselves where they
//! were and go from there (`widgets::motion::Mover`): a click reaches the row that
//! is laid out under it. What went is drawn going, from its last picture. All of
//! it is worked out just before the list is drawn for the first time after the
//! change, when everything has its place. Nothing of it runs while a list scrolls.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{glib, graphene};

use crate::logic::motion::{self, Look, Movement};
use crate::ui::cards::Card;
use crate::ui::models::PagedModel;
use crate::ui::rows::ListRow;
use crate::ui::style;
use crate::ui::widgets::motion::{MotionBin, Mover, Picture};

/// A row or a cover that draws itself on its way.
enum Mobile {
    Row(ListRow),
    Card(Card),
}

impl Mobile {
    fn of(widget: &gtk::Widget) -> Option<Mobile> {
        widget
            .downcast_ref::<ListRow>()
            .map(|row| Mobile::Row(row.clone()))
            .or_else(|| {
                widget
                    .downcast_ref::<Card>()
                    .map(|card| Mobile::Card(card.clone()))
            })
    }

    fn widget(&self) -> &gtk::Widget {
        match self {
            Mobile::Row(row) => row.upcast_ref(),
            Mobile::Card(card) => card.upcast_ref(),
        }
    }

    fn mover(&self) -> Mover {
        match self {
            Mobile::Row(row) => row.mover(),
            Mobile::Card(card) => card.mover(),
        }
    }

    /// What it shows, whichever widget shows it; `None` while it shows nothing.
    fn key(&self) -> Option<String> {
        match self {
            Mobile::Row(row) => row.key(),
            Mobile::Card(card) => card.key(),
        }
    }
}

/// The rows and covers in `list` that show something.
fn rows_in(list: &gtk::Widget) -> Vec<Mobile> {
    fn walk(widget: &gtk::Widget, found: &mut Vec<Mobile>) {
        if !widget.is_mapped() {
            return;
        }
        if let Some(mobile) = Mobile::of(widget) {
            found.push(mobile);
            return;
        }
        let mut child = widget.first_child();
        while let Some(c) = child {
            walk(&c, found);
            child = c.next_sibling();
        }
    }
    let mut found = Vec::new();
    walk(list, &mut found);
    found
}

/// The part of `bin` in which `list` shows: its scroller's.
fn view(list: &gtk::Widget, bin: &MotionBin) -> graphene::Rect {
    let whole = graphene::Rect::new(0.0, 0.0, bin.width() as f32, bin.height() as f32);
    list.ancestor(gtk::ScrolledWindow::static_type())
        .or_else(|| scroller_in(list))
        .and_then(|scroll| scroll.compute_bounds(bin))
        .and_then(|bounds| bounds.intersection(&whole))
        .unwrap_or(whole)
}

/// The scroller in `list`, for a page whose whole content was given.
fn scroller_in(list: &gtk::Widget) -> Option<gtk::Widget> {
    let mut child = list.first_child();
    while let Some(c) = child {
        if c.is_mapped() {
            if c.has_css_class("page-scroll") {
                return Some(c);
            }
            if let Some(found) = scroller_in(&c) {
                return Some(found);
            }
        }
        child = c.next_sibling();
    }
    None
}

// ---- The first time ------------------------------------------------------------------------

/// A list that has not shown a row yet.
struct Waiting {
    list: glib::WeakRef<gtk::Widget>,
    /// It is looked at before the next frame.
    asked: Cell<bool>,
}

/// That a list is looked at before the next frame: until then, or until nobody sees
/// it any more.
struct Asked(Rc<Waiting>);

impl Drop for Asked {
    fn drop(&mut self) {
        self.0.asked.set(false);
    }
}

/// The class under which rows do not show until they come (style.css).
const AWAITS: &str = "awaits-rows";

thread_local! {
    static WAITING: RefCell<Vec<Rc<Waiting>>> = const { RefCell::new(Vec::new()) };
}

/// Has the rows and covers in `list` (or in a page) come one after another the
/// first time there are any to see.
pub fn first_time(list: &impl IsA<gtk::Widget>) {
    let list = list.upcast_ref::<gtk::Widget>();
    if motion::first_row(style::movement(), 0, false).is_none() {
        return;
    }
    list.add_css_class(AWAITS);
    let waiting = Rc::new(Waiting {
        list: list.downgrade(),
        asked: Cell::new(false),
    });
    WAITING.with(|w| w.borrow_mut().push(waiting.clone()));
    let weak = Rc::downgrade(&waiting);
    list.connect_map(move |_| {
        if let Some(waiting) = weak.upgrade() {
            waiting.look();
        }
    });
    waiting.look();
}

/// A row or a cover has something to show.
pub fn filled() {
    let waiting = WAITING.with(|w| {
        let mut w = w.borrow_mut();
        if !w.is_empty() {
            w.retain(|one| one.list.upgrade().is_some());
        }
        w.clone()
    });
    for one in waiting {
        one.look();
    }
}

impl Waiting {
    /// Looks at the list just before it is drawn, if it shows.
    fn look(self: &Rc<Self>) {
        let list = self.list.upgrade().filter(|l| l.is_mapped());
        let bin = list.as_ref().and_then(MotionBin::around);
        let (Some(_), Some(bin)) = (list, bin) else {
            return;
        };
        if self.asked.replace(true) {
            return;
        }
        let asked = Asked(self.clone());
        bin.before_drawing(move |bin| asked.0.come(bin));
    }

    fn come(self: &Rc<Self>, bin: &MotionBin) {
        let Some(list) = self.list.upgrade() else { return };
        let view = view(&list, bin);
        let mut seen: Vec<(graphene::Rect, Mobile)> = rows_in(&list)
            .into_iter()
            .filter(|row| row.key().is_some())
            .filter_map(|row| Some((row.widget().compute_bounds(bin)?, row)))
            .filter(|(place, _)| place.intersection(&view).is_some())
            .collect();
        if seen.is_empty() {
            return;
        }
        WAITING.with(|w| w.borrow_mut().retain(|one| !Rc::ptr_eq(one, self)));
        list.remove_css_class(AWAITS);
        // As they are read: line after line, from the start.
        seen.sort_by(|(a, _), (b, _)| {
            let line = |r: &graphene::Rect| (r.y() / 8.0).round() as i32;
            (line(a), a.x() as i32).cmp(&(line(b), b.x() as i32))
        });
        let m = style::movement();
        for (index, (_, row)) in seen.iter().enumerate() {
            let cover = matches!(row, Mobile::Card(_));
            if let Some(step) = motion::first_row(m, index, cover) {
                row.mover().come(row.widget(), step);
            }
        }
    }
}

// ---- Rows that make room --------------------------------------------------------------------

/// Where a row was before a change, and what it looked like.
struct Was {
    place: graphene::Rect,
    picture: Option<Picture>,
    /// It was being dragged: it is where it was dropped.
    lifted: bool,
}

/// Changes what `list` shows with `change`, at once; the rows that were there go to
/// their new places, those that are new show, and those that are gone go.
pub fn rearrange(list: &impl IsA<gtk::Widget>, change: impl FnOnce()) {
    let list = list.upcast_ref::<gtk::Widget>();
    let m = style::movement();
    let Some(bin) = MotionBin::around(list).filter(|_| m != Movement::None && list.is_mapped()) else {
        change();
        return;
    };
    let before = places(list, &bin);
    change();
    if before.is_empty() {
        return;
    }
    let list = list.downgrade();
    bin.before_drawing(move |bin| {
        if let Some(list) = list.upgrade() {
            make_room(&list, bin, before, m);
        }
    });
}

/// Lets the rows of `list` go to their new places as `model`'s change.
pub fn follow(model: &PagedModel, list: &impl IsA<gtk::Widget>) {
    let list = list.upcast_ref::<gtk::Widget>().downgrade();
    model.set_arranger(move |change| match list.upgrade() {
        Some(list) => rearrange(&list, change),
        None => change(),
    });
}

/// Where each of the list's rows is drawn now, by what it shows.
fn places(list: &gtk::Widget, bin: &MotionBin) -> HashMap<String, Was> {
    let view = view(list, bin);
    rows_in(list)
        .into_iter()
        .filter_map(|row| {
            let (key, look) = (row.key()?, row.mover().look());
            let place = row
                .widget()
                .compute_bounds(bin)?
                .offset_r(look.x as f32, look.y as f32);
            let lifted = look.opacity <= 0.0;
            let seen = place.intersection(&view).is_some() && !lifted;
            let picture = seen.then(|| row.mover().last(row.widget())).flatten();
            let was = Was {
                place,
                picture,
                lifted,
            };
            Some((key, was))
        })
        .collect()
}

fn make_room(list: &gtk::Widget, bin: &MotionBin, mut before: HashMap<String, Was>, m: Movement) {
    let steps = motion::rows(m);
    let view = view(list, bin);
    for row in rows_in(list) {
        let Some(key) = row.key() else { continue };
        let was = before.remove(&key);
        let Some(now) = row.widget().compute_bounds(bin) else {
            continue;
        };
        let seen = |place: &graphene::Rect| place.intersection(&view).is_some();
        match was {
            Some(was) if !was.lifted && (seen(&now) || seen(&was.place)) => {
                // One from far away comes from just out of sight.
                let (wide, high) = (f64::from(view.width()), f64::from(view.height()));
                let from = Look {
                    x: f64::from(was.place.x() - now.x()).clamp(-wide, wide),
                    y: f64::from(was.place.y() - now.y()).clamp(-high, high),
                    ..Look::REST
                };
                if from.x.abs() + from.y.abs() > 0.5 {
                    row.mover().glide(row.widget(), from, steps.glide);
                } else {
                    row.mover().rest(row.widget());
                }
            }
            None if seen(&now) => row.mover().come(row.widget(), steps.coming),
            _ => row.mover().rest(row.widget()),
        }
    }
    for (_, was) in before {
        if let Some(picture) = was.picture {
            bin.part_with(picture, steps.going, Some(view));
        }
    }
}

// ---- A row that is dragged -------------------------------------------------------------------

/// Lets the other rows of a list make room for the one dragged from `from`, which
/// would be at `to` if it were dropped now. It is out of the list meanwhile.
pub fn room_for(list: &impl IsA<gtk::Widget>, from: u32, to: u32, height: f64) {
    let drive = motion::rows(style::movement()).glide;
    for row in rows_in(list.upcast_ref()) {
        let Mobile::Row(row) = row else { continue };
        let Some(at) = row.position().filter(|at| *at != from) else {
            continue;
        };
        let y = if from < at && at <= to {
            -height
        } else if to <= at && at < from {
            height
        } else {
            0.0
        };
        row.mover().send(&row, Look { y, ..Look::REST }, drive);
    }
}

/// Every row goes back to its place, the one that was lifted out too.
pub fn put_back(list: &impl IsA<gtk::Widget>) {
    let drive = motion::rows(style::movement()).glide;
    for row in rows_in(list.upcast_ref()) {
        if row.mover().look().opacity <= 0.0 {
            row.mover().rest(row.widget());
        } else {
            row.mover().send(row.widget(), Look::REST, drive);
        }
    }
}
