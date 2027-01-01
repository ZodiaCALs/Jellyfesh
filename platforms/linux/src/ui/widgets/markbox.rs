//! A box in which the mark of what is chosen glides from the old to the new: the
//! filled capsule of a place in the sidebar, the bar and the phone's tabs, and the
//! thumb of a segmented control. At rest the stylesheet draws the mark, as the
//! chosen one's own background; on its way the box draws it, under everything in
//! it, and the chosen one leaves it out (the class `mark-moves`, `logic::motion`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};

use crate::logic::motion::{self, Drive, Way};
use crate::ui::style;
use crate::ui::widgets::motion::Frames;

/// How a mark looks, as the stylesheet draws it at rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// The accent's soft fill behind a place, with the corners of its row
    /// (`radius.r-lg`) or as a capsule.
    Place,
    Capsule,
    /// A segmented control's thumb: Cloud, with its edge and its small shadow.
    Thumb,
}

/// The mark's corner and its two sides, each on its way.
#[derive(Debug, Clone, Copy)]
pub struct Course {
    x: Way,
    y: Way,
    width: Way,
    height: Way,
}

impl Course {
    /// From `from`, with the speeds a mark on its way there had, to `to`.
    fn new(from: &graphene::Rect, speeds: [f64; 4], to: &graphene::Rect, drive: Drive) -> Course {
        let way = |from: f32, to: f32, speed: f64| Way::new(f64::from(from), f64::from(to), speed, drive);
        Course {
            x: way(from.x(), to.x(), speeds[0]),
            y: way(from.y(), to.y(), speeds[1]),
            width: way(from.width(), to.width(), speeds[2]),
            height: way(from.height(), to.height(), speeds[3]),
        }
    }

    fn at(&self, ms: f64) -> graphene::Rect {
        graphene::Rect::new(
            self.x.at(ms) as f32,
            self.y.at(ms) as f32,
            self.width.at(ms).max(0.0) as f32,
            self.height.at(ms).max(0.0) as f32,
        )
    }

    fn speeds(&self, ms: f64) -> [f64; 4] {
        [self.x, self.y, self.width, self.height].map(|way| way.speed_at(ms))
    }

    fn over(&self, ms: f64) -> bool {
        self.x.over(ms) && self.y.over(ms) && self.width.over(ms) && self.height.over(ms)
    }
}

/// Where a mark is asked to go, until the two are laid out.
#[derive(Debug)]
pub struct Asked {
    from: Option<glib::WeakRef<gtk::Widget>>,
    to: glib::WeakRef<gtk::Widget>,
    drive: Drive,
}

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct MarkBox {
        pub asked: RefCell<Option<Asked>>,
        pub course: Cell<Option<Course>>,
        pub ms: Cell<f64>,
        pub look: Cell<Option<Mark>>,
        pub frames: Frames,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MarkBox {
        const NAME: &'static str = "JfMarkBox";
        type Type = super::MarkBox;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for MarkBox {
        fn dispose(&self) {
            self.frames.stop();
        }
    }

    impl WidgetImpl for MarkBox {
        fn unmap(&self) {
            self.obj().rest();
            self.parent_unmap();
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            // The box and what is in it have their places now.
            self.obj().set_out();
            if let (Some(course), Some(mark)) = (self.course.get(), self.look.get()) {
                super::draw(snapshot, mark, &course.at(self.ms.get()));
            }
            self.parent_snapshot(snapshot);
        }
    }

    impl BoxImpl for MarkBox {}
}

fn draw(snapshot: &gtk::Snapshot, mark: Mark, rect: &graphene::Rect) {
    let round = (rect.height() / 2.0).min(rect.width() / 2.0);
    let radius = match mark {
        // The look's corners, as the stylesheet has them.
        Mark::Place => style::corner(jf_tokens::radius::R_LG).min(round),
        Mark::Capsule | Mark::Thumb => round,
    };
    let corner = graphene::Size::new(radius, radius);
    let outline = gsk::RoundedRect::new(*rect, corner, corner, corner, corner);
    let fill = match mark {
        Mark::Place | Mark::Capsule => style::style().rgba("accent.accent-soft"),
        Mark::Thumb => style::style().rgba("glass.cloud"),
    };
    // `.segment:checked` in controls-d.css.
    if mark == Mark::Thumb {
        let shade = gdk::RGBA::new(0.0, 0.0, 0.0, 0.25);
        snapshot.append_outset_shadow(&outline, &shade, 0.0, 1.0, 0.0, 2.0);
    }
    snapshot.push_rounded_clip(&outline);
    snapshot.append_color(&fill, rect);
    snapshot.pop();
    if mark == Mark::Thumb {
        let edge = style::style().rgba("glass.glass-edge");
        snapshot.append_inset_shadow(&outline, &edge, 0.0, 0.0, 1.0, 0.0);
    }
}

glib::wrapper! {
    /// A box whose mark glides.
    pub struct MarkBox(ObjectSubclass<imp::MarkBox>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl MarkBox {
    pub fn new(orientation: gtk::Orientation, spacing: i32) -> MarkBox {
        glib::Object::builder()
            .property("orientation", orientation)
            .property("spacing", spacing)
            .build()
    }

    /// Lets the mark glide from `from` to `to`, two widgets in the box: from where
    /// it is, when it is still on its way.
    pub fn glide(&self, mark: Mark, from: Option<&impl IsA<gtk::Widget>>, to: &impl IsA<gtk::Widget>) {
        let imp = self.imp();
        let drive = motion::mark(style::movement());
        let to = to.upcast_ref::<gtk::Widget>();
        let from = from.map(|w| w.upcast_ref::<gtk::Widget>());
        let on_its_way = imp.course.get().is_some();
        if drive == Drive::Jump || !self.is_mapped() || (from == Some(to) || from.is_none()) && !on_its_way {
            self.rest();
            return;
        }
        *imp.asked.borrow_mut() = Some(Asked {
            from: from.map(|w| w.downgrade()),
            to: to.downgrade(),
            drive,
        });
        imp.look.set(Some(mark));
        self.add_css_class("mark-moves");
        imp.frames.run(self, |own, ms| {
            let imp = own.imp();
            if imp.asked.borrow().is_some() {
                // Not laid out yet.
                own.queue_draw();
                return true;
            }
            imp.ms.set(imp.ms.get() + ms);
            let over = imp.course.get().is_none_or(|c| c.over(imp.ms.get()));
            if over {
                imp.frames.ended();
                own.rest();
            } else {
                own.queue_draw();
            }
            !over
        });
        self.queue_draw();
    }

    /// Where a widget in the box is.
    fn place_of(&self, widget: Option<gtk::Widget>) -> Option<graphene::Rect> {
        widget
            .filter(|w| w.is_mapped() && w.width() > 0)
            .and_then(|w| w.compute_bounds(self))
    }

    /// Sends the mark where it was asked to go.
    fn set_out(&self) {
        let imp = self.imp();
        let Some(asked) = imp.asked.borrow_mut().take() else {
            return;
        };
        let ms = imp.ms.get();
        let start = match imp.course.get() {
            Some(course) => Some((course.at(ms), course.speeds(ms))),
            None => {
                let from = asked.from.and_then(|w| w.upgrade());
                self.place_of(from).map(|place| (place, [0.0; 4]))
            }
        };
        let end = self.place_of(asked.to.upgrade());
        imp.ms.set(0.0);
        imp.course.set(match (start, end) {
            (Some((from, speeds)), Some(to)) => Some(Course::new(&from, speeds, &to, asked.drive)),
            _ => None,
        });
    }

    /// The mark is where it belongs, and the stylesheet's again.
    fn rest(&self) {
        let imp = self.imp();
        imp.frames.stop();
        imp.asked.borrow_mut().take();
        imp.course.set(None);
        if imp.look.take().is_some() {
            self.remove_css_class("mark-moves");
            self.queue_draw();
        }
    }
}

/// Lets a segmented control's thumb glide to the segment that is chosen: a row of
/// toggle buttons of which one is active at a time.
pub fn follow_segments(row: &MarkBox, buttons: &[gtk::ToggleButton]) {
    let chosen: Rc<RefCell<Option<glib::WeakRef<gtk::ToggleButton>>>> = Rc::new(RefCell::new(
        buttons.iter().find(|b| b.is_active()).map(|b| b.downgrade()),
    ));
    for button in buttons {
        let (chosen, row) = (chosen.clone(), row.downgrade());
        button.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            let before = chosen.replace(Some(button.downgrade())).and_then(|b| b.upgrade());
            if let Some(row) = row.upgrade() {
                row.glide(Mark::Thumb, before.as_ref(), button);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_sent_back_goes_on_from_where_it_is() {
        let drive = motion::mark(motion::Movement::Lively);
        let (a, b) = (
            graphene::Rect::new(0.0, 10.0, 100.0, 40.0),
            graphene::Rect::new(0.0, 210.0, 60.0, 40.0),
        );
        let out = Course::new(&a, [0.0; 4], &b, drive);
        assert_eq!((out.at(0.0).y(), out.at(0.0).width()), (10.0, 100.0));
        let midway = out.at(80.0);
        assert!(midway.y() > 10.0 && midway.y() < 210.0);
        let back = Course::new(&midway, out.speeds(80.0), &a, drive);
        assert_eq!(back.at(0.0).y(), midway.y());
        // On a little first, then back.
        assert!(back.at(8.0).y() > midway.y());
        assert!(back.over(900.0) && (back.at(900.0).y() - 10.0).abs() < 0.3);
    }
}
