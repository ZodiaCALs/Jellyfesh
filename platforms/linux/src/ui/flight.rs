//! What flies over the window (ADR-0056): a cover on its way from where it was to
//! where it is large (an album's page, Now Playing) and back, and the pictures of
//! what closes (a menu, a sheet, a notice), which are gone already and only fade.
//!
//! One widget lies over everything and is never clicked. The covers at both ends
//! are left out while theirs is on its way. Its end is asked for on every frame:
//! a page that is still being filled may move it.

use std::cell::RefCell;

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};

use crate::logic::motion::{Drive, Flow, Look, Step, Way};
use crate::ui::style;
use crate::ui::widgets::art::{self, Art};
use crate::ui::widgets::motion::{Frames, MotionBin, Picture, draw};

/// A cover on its way.
#[derive(Debug)]
struct Cover {
    texture: gdk::Texture,
    from: graphene::Rect,
    from_radius: f32,
    to: glib::WeakRef<Art>,
    /// How much of the way is behind it, 0 to 1.
    way: Way,
    ms: f64,
    /// Left out while it flies.
    hidden: Vec<glib::WeakRef<gtk::Widget>>,
}

/// Something that closed.
#[derive(Debug)]
struct Closed {
    picture: Picture,
    at: (f64, f64),
    origin: (f64, f64),
    flow: Flow,
}

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Flight {
        pub(super) covers: RefCell<Vec<Cover>>,
        pub(super) closed: RefCell<Vec<Closed>>,
        pub frames: Frames,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Flight {
        const NAME: &'static str = "JfFlight";
        type Type = super::Flight;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("flight");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for Flight {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_can_target(false);
        }

        fn dispose(&self) {
            self.frames.stop();
        }
    }

    impl WidgetImpl for Flight {
        fn unmap(&self) {
            self.obj().settle();
            self.parent_unmap();
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let layer = self.obj();
            for closed in self.closed.borrow().iter() {
                snapshot.save();
                snapshot.translate(&graphene::Point::new(closed.at.0 as f32, closed.at.1 as f32));
                let size = (closed.picture.width, closed.picture.height);
                draw(snapshot, closed.flow.look(), size, closed.origin, |s| {
                    closed.picture.draw(s);
                });
                snapshot.restore();
            }
            for cover in self.covers.borrow().iter() {
                if let Some((rect, radius)) = cover.place(&layer) {
                    cover.draw(snapshot, &rect, radius);
                }
            }
        }
    }
}

/// Where a cover's picture is drawn in `layer`: the square in its widget, as large
/// as it is at rest (Now Playing's is smaller while paused).
fn square(art: &Art, layer: &Flight) -> Option<graphene::Rect> {
    let bounds = art.compute_bounds(layer)?;
    let side = bounds.width().min(bounds.height()) * resting(art);
    (art.is_mapped() && side > 0.0).then(|| {
        graphene::Rect::new(
            bounds.x() + (bounds.width() - side) / 2.0,
            bounds.y() + (bounds.height() - side) / 2.0,
            side,
            side,
        )
    })
}

/// How large the motion bins around a cover draw it once they are at rest.
fn resting(art: &Art) -> f32 {
    let mut scale = 1.0;
    let mut around = art.parent();
    while let Some(widget) = around {
        if let Some(bin) = widget.downcast_ref::<MotionBin>() {
            scale *= bin.end().scale;
        }
        around = widget.parent();
    }
    scale as f32
}

/// [`square`], if its scroller (or the window) shows at least a part of it.
fn in_sight(art: &Art, layer: &Flight) -> Option<graphene::Rect> {
    let square = square(art, layer)?;
    let seen = match art.ancestor(gtk::ScrolledWindow::static_type()) {
        Some(scroller) => scroller.compute_bounds(layer)?,
        None => graphene::Rect::new(0.0, 0.0, layer.width() as f32, layer.height() as f32),
    };
    square.intersection(&seen).map(|_| square)
}

fn mix(from: f32, to: f32, share: f64) -> f32 {
    from + (to - from) * share as f32
}

fn middle(rect: &graphene::Rect) -> (f64, f64) {
    let c = rect.center();
    (f64::from(c.x()), f64::from(c.y()))
}

impl Cover {
    /// Where it is now, with its corners; `None` once its end is out of sight.
    fn place(&self, layer: &Flight) -> Option<(graphene::Rect, f32)> {
        let art = self.to.upgrade()?;
        let to = square(&art, layer)?;
        let share = self.way.at(self.ms);
        let rect = graphene::Rect::new(
            mix(self.from.x(), to.x(), share),
            mix(self.from.y(), to.y(), share),
            mix(self.from.width(), to.width(), share).max(1.0),
            mix(self.from.height(), to.height(), share).max(1.0),
        );
        let radius = mix(self.from_radius, art.corner(to.width()), share).clamp(0.0, rect.width() / 2.0);
        Some((rect, radius))
    }

    fn draw(&self, snapshot: &gtk::Snapshot, rect: &graphene::Rect, radius: f32) {
        let corner = graphene::Size::new(radius, radius);
        let outline = gsk::RoundedRect::new(*rect, corner, corner, corner, corner);
        for (colour, shadow) in style::shadow("elevation.shadow-2") {
            snapshot.append_outset_shadow(
                &outline,
                &colour,
                shadow[0] as f32,
                shadow[1] as f32,
                shadow[3] as f32,
                shadow[2] as f32,
            );
        }
        art::append_cover(snapshot, &outline, &self.texture, gsk::ScalingFilter::Trilinear);
    }

    fn show(&self, shown: bool) {
        for widget in self.hidden.iter().filter_map(|w| w.upgrade()) {
            widget.set_opacity(if shown { 1.0 } else { 0.0 });
        }
    }
}

/// A card's cover has its buttons on it, which go and come with it.
fn with_what_is_on_it(art: Art) -> gtk::Widget {
    art.parent()
        .filter(|around| around.has_css_class("card-cover"))
        .unwrap_or_else(|| art.upcast())
}

glib::wrapper! {
    /// The layer over the window on which covers fly.
    pub struct Flight(ObjectSubclass<imp::Flight>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for Flight {
    fn default() -> Self {
        glib::Object::new()
    }
}

/// Where a cover sets out from: its square in the window, and its corners there.
#[derive(Debug, Clone)]
pub struct Departure {
    texture: gdk::Texture,
    square: graphene::Rect,
    radius: f32,
    /// The widget it left.
    art: glib::WeakRef<Art>,
}

impl Departure {
    /// Its square in `widget`.
    pub fn square_in(&self, widget: &impl IsA<gtk::Widget>, layer: &Flight) -> Option<graphene::Rect> {
        let origin = layer.compute_point(widget, &graphene::Point::zero())?;
        Some(self.square.offset_r(origin.x(), origin.y()))
    }
}

impl Flight {
    /// Where the cover `art` shows could set out from; `None` while it has no
    /// picture or is out of sight.
    pub fn from(&self, art: &Art) -> Option<Departure> {
        let square = in_sight(art, self)?;
        Some(Departure {
            texture: art.texture().filter(|_| !art.is_vinyl())?,
            square,
            radius: art.corner(square.width()),
            art: art.downgrade(),
        })
    }

    /// Flies a cover from `from` to `to`, both left out meanwhile. One that is still
    /// on its way to `from` turns round where it is. False, and it stays, when `to`
    /// is out of sight.
    pub fn fly(&self, from: Departure, to: &Art, drive: Drive) -> bool {
        let imp = self.imp();
        let Some(end) = in_sight(to, self).filter(|_| drive != Drive::Jump && self.is_mapped()) else {
            return false;
        };
        let mut from = from;
        let mut speed = 0.0;
        let mut covers = imp.covers.borrow_mut();
        let source = from.art.upgrade();
        if let Some(i) = covers
            .iter()
            .position(|c| source.is_some() && c.to.upgrade() == source)
        {
            let on_its_way = covers.remove(i);
            on_its_way.show(true);
            if let (Some((rect, radius)), Some(old_end)) = (
                on_its_way.place(self),
                on_its_way.to.upgrade().and_then(|a| square(&a, self)),
            ) {
                // Its speed along the new way.
                let (a, b) = (middle(&on_its_way.from), middle(&old_end));
                let (c, d) = (middle(&rect), middle(&end));
                let fast = on_its_way.way.speed_at(on_its_way.ms);
                let (vx, vy) = ((b.0 - a.0) * fast, (b.1 - a.1) * fast);
                let (wx, wy) = (d.0 - c.0, d.1 - c.1);
                let long = wx * wx + wy * wy;
                if long > 1.0 {
                    speed = (vx * wx + vy * wy) / long;
                }
                from.square = rect;
                from.radius = radius;
            }
        }
        let cover = Cover {
            texture: from.texture,
            from: from.square,
            from_radius: from.radius,
            to: to.downgrade(),
            way: Way::new(0.0, 1.0, speed, drive),
            ms: 0.0,
            hidden: source
                .into_iter()
                .chain([to.clone()])
                .map(|art| with_what_is_on_it(art).downgrade())
                .collect(),
        };
        cover.show(false);
        covers.push(cover);
        drop(covers);
        self.run();
        true
    }

    /// Draws `picture`, of something that has closed, going as `step` says from
    /// (`x`, `y`) in the window, around `origin` (shares of its size).
    pub fn close(&self, picture: Picture, (x, y): (f64, f64), origin: (f64, f64), step: Step) {
        if step.is_at_once() || !self.is_mapped() {
            return;
        }
        let mut flow = Flow::at(Look::REST);
        flow.go(step);
        self.imp().closed.borrow_mut().push(Closed {
            picture,
            at: (x, y),
            origin,
            flow,
        });
        self.run();
    }

    fn run(&self) {
        self.imp().frames.run(self, |layer, ms| {
            let imp = layer.imp();
            let mut closed = imp.closed.borrow_mut();
            for c in closed.iter_mut() {
                c.flow.advance(ms);
            }
            closed.retain(|c| !c.flow.over());
            let mut covers = imp.covers.borrow_mut();
            for cover in covers.iter_mut() {
                cover.ms += ms;
            }
            covers.retain(|cover| {
                let flies = !cover.way.over(cover.ms) && cover.place(layer).is_some();
                if !flies {
                    cover.show(true);
                }
                flies
            });
            layer.queue_draw();
            let more = !closed.is_empty() || !covers.is_empty();
            if !more {
                imp.frames.ended();
            }
            more
        });
        self.queue_draw();
    }

    /// Everything is where it belongs, at once.
    pub fn settle(&self) {
        let imp = self.imp();
        imp.frames.stop();
        imp.closed.borrow_mut().clear();
        for cover in imp.covers.take() {
            cover.show(true);
        }
        self.queue_draw();
    }
}
