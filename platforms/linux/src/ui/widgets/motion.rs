//! Draws the movements of `logic::motion` on the window's frame clock.
//!
//! [`MotionBin`] holds one child and draws it moved, scaled and fading: the
//! child is laid out once, in its place, and takes clicks and keys there from
//! its first frame; a frame of a movement only draws the child's finished
//! picture through another transform. What was there before it is drawn going,
//! from the picture of its last frame, which the bin keeps (GTK throws a widget's
//! own away as soon as anything in it is to be drawn again), so nothing of it is
//! laid out, drawn or clicked any more. [`Mover`] does the same for a widget that
//! draws itself (a list's rows and covers).

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};

use crate::logic::motion::{self, Change, Drive, Flow, Look, Pace, Step, Way};
use crate::ui::style;

/// How many times as long everything takes: 1, or what `JELLYFESH_SLOW` says in a
/// debug build, to look at a movement (docs/linux.md).
pub fn slow() -> f64 {
    #[cfg(debug_assertions)]
    {
        use std::sync::OnceLock;
        static SLOW: OnceLock<f64> = OnceLock::new();
        *SLOW.get_or_init(|| {
            std::env::var("JELLYFESH_SLOW")
                .ok()
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v >= 1.0)
                .unwrap_or(1.0)
        })
    }
    #[cfg(not(debug_assertions))]
    1.0
}

/// The frames of a movement: they run while something moves, and no longer.
#[derive(Default)]
pub struct Frames {
    id: RefCell<Option<gtk::TickCallbackId>>,
    pace: Rc<Cell<Pace>>,
}

impl std::fmt::Debug for Frames {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Frames")
            .field("running", &self.id.borrow().is_some())
            .finish()
    }
}

impl Frames {
    /// Calls `step` on each frame of `widget`'s clock with the ms since the one
    /// before, until it says that everything has come to rest (false). Frames that
    /// run already go on with their own `step`.
    pub fn run<W: IsA<gtk::Widget>>(&self, widget: &W, step: impl Fn(&W, f64) -> bool + 'static) {
        // A new movement waits for a slow frame again.
        self.pace.set(Pace::default());
        if self.id.borrow().is_some() {
            return;
        }
        let pace = self.pace.clone();
        let id = widget.add_tick_callback(move |widget, clock| {
            let mut now = pace.get();
            let ms = now.step(clock.frame_time()) / slow();
            pace.set(now);
            if step(widget, ms) {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
        *self.id.borrow_mut() = Some(id);
    }

    /// The step has ended them itself.
    pub fn ended(&self) {
        self.id.borrow_mut().take();
    }

    pub fn stop(&self) {
        if let Some(id) = self.id.borrow_mut().take() {
            id.remove();
        }
    }
}

/// One value on its way, for what is no widget of its own: it calls back with
/// where it is on each frame.
pub struct Glide {
    frames: Frames,
    way: Cell<Way>,
    ms: Cell<f64>,
    show: Box<dyn Fn(f64)>,
    widget: glib::WeakRef<gtk::Widget>,
    /// Itself, for the frames.
    own: Weak<Glide>,
}

impl std::fmt::Debug for Glide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Glide").field("at", &self.at()).finish()
    }
}

impl Glide {
    /// A value at `at`, whose frames are `widget`'s.
    pub fn new(widget: &impl IsA<gtk::Widget>, at: f64, show: impl Fn(f64) + 'static) -> Rc<Glide> {
        Rc::new_cyclic(|own| Glide {
            frames: Frames::default(),
            way: Cell::new(Way::rest(at)),
            ms: Cell::new(0.0),
            show: Box::new(show),
            widget: widget.upcast_ref::<gtk::Widget>().downgrade(),
            own: own.clone(),
        })
    }

    pub fn at(&self) -> f64 {
        self.way.get().at(self.ms.get())
    }

    /// Where it is, or is going.
    pub fn end(&self) -> f64 {
        self.way.get().end()
    }

    /// Sends it to `to`, from where it is and with the speed it has; to where it is
    /// going already, it goes on.
    pub fn send(&self, to: f64, drive: Drive) {
        let (way, ms) = (self.way.get(), self.ms.get());
        if way.end() == to && !way.over(ms) {
            return;
        }
        let shows = self.widget.upgrade().filter(|w| w.is_mapped());
        let Some(widget) = shows.filter(|_| drive != Drive::Jump && way.at(ms) != to) else {
            self.frames.stop();
            self.way.set(Way::rest(to));
            (self.show)(to);
            return;
        };
        self.way.set(Way::new(way.at(ms), to, way.speed_at(ms), drive));
        self.ms.set(0.0);
        let own = self.own.clone();
        self.frames.run(&widget, move |_, ms| {
            let Some(glide) = own.upgrade() else {
                return false;
            };
            glide.ms.set(glide.ms.get() + ms);
            let (way, ms) = (glide.way.get(), glide.ms.get());
            if way.over(ms) {
                glide.way.set(Way::rest(way.end()));
                glide.frames.ended();
                (glide.show)(way.end());
                return false;
            }
            (glide.show)(way.at(ms));
            true
        });
    }
}

/// Lets a small window that has just opened grow where it stands (the mini player,
/// Desktop Lyrics), whose whole content is in a [`MotionBin`].
pub fn grow_where_it_stands(window: &gtk::Window) {
    // Around it the desktop shows, where something puts the two together.
    let clear = gtk::prelude::WidgetExt::display(window).is_composited();
    let bin = gtk::prelude::GtkWindowExt::child(window).and_downcast::<MotionBin>();
    if let Some(bin) = bin.filter(|_| clear) {
        bin.come(motion::window(style::movement()));
    }
}

// ---- Scrolling -----------------------------------------------------------------------------

thread_local! {
    /// When something was scrolled last (µs, monotonic).
    static SCROLLED: Cell<i64> = const { Cell::new(i64::MIN) };
}

/// Called by what scrolls a page or a pane.
pub fn scrolled() {
    SCROLLED.with(|s| s.set(glib::monotonic_time()));
}

/// Whether a list is being scrolled: no movement belongs to a row then (ADR-0056).
pub fn scrolls() -> bool {
    const STILL_US: i64 = 150_000;
    glib::monotonic_time().saturating_sub(SCROLLED.with(Cell::get)) < STILL_US
}

// ---- Pictures ------------------------------------------------------------------------------

/// A picture of what a widget showed.
#[derive(Debug, Clone)]
pub struct Picture {
    node: gsk::RenderNode,
    pub width: f64,
    pub height: f64,
    /// Where the widget was in its window.
    pub at: Option<(f64, f64)>,
}

impl Picture {
    pub fn draw(&self, snapshot: &gtk::Snapshot) {
        snapshot.append_node(&self.node);
    }
}

/// What `paint` draws, as one node.
fn drawn(paint: impl FnOnce(&gtk::Snapshot)) -> Option<gsk::RenderNode> {
    let snapshot = gtk::Snapshot::new();
    paint(&snapshot);
    snapshot.to_node()
}

/// Takes a picture of `widget` as it is now, in which only what has changed since
/// the last frame is drawn again; `None` while it does not show.
pub fn picture(widget: &impl IsA<gtk::Widget>) -> Option<Picture> {
    let widget = widget.upcast_ref::<gtk::Widget>();
    let parent = widget.parent()?;
    if !widget.is_mapped() || widget.width() <= 0 || widget.height() <= 0 {
        return None;
    }
    // Drawn from its parent, it is where it is in there.
    let corner = widget.compute_point(&parent, &graphene::Point::zero())?;
    let node = drawn(|snapshot| {
        snapshot.translate(&graphene::Point::new(-corner.x(), -corner.y()));
        parent.snapshot_child(widget, snapshot);
    })?;
    Some(Picture {
        node,
        width: f64::from(widget.width()),
        height: f64::from(widget.height()),
        at: in_window(widget),
    })
}

/// Keeps what a widget of the toolkit's showed last, for when it has gone.
#[derive(Debug)]
pub struct Keeper(gtk::WidgetPaintable);

impl Keeper {
    pub fn of(widget: &impl IsA<gtk::Widget>) -> Keeper {
        Keeper(gtk::WidgetPaintable::new(Some(widget)))
    }

    /// Its last picture, which GTK replaces only once this turn of the main loop is
    /// over.
    pub fn picture(&self) -> Option<Picture> {
        let image = self.0.current_image();
        let (width, height) = (image.intrinsic_width(), image.intrinsic_height());
        let size = (f64::from(width), f64::from(height));
        Some(Picture {
            node: drawn(|snapshot| image.snapshot(snapshot, size.0, size.1))?,
            width: size.0,
            height: size.1,
            at: None,
        })
    }
}

/// A widget's corner in its window.
pub fn in_window(widget: &gtk::Widget) -> Option<(f64, f64)> {
    let root = widget.root()?;
    let at = widget.compute_point(&root, &graphene::Point::zero())?;
    Some((f64::from(at.x()), f64::from(at.y())))
}

/// Draws something as it looks on its way: `size` large, with the point that stays
/// in its place while it changes its size.
pub fn draw(
    snapshot: &gtk::Snapshot,
    look: Look,
    (width, height): (f64, f64),
    (ox, oy): (f64, f64),
    draw: impl FnOnce(&gtk::Snapshot),
) {
    if look.is_rest() {
        draw(snapshot);
        return;
    }
    if look.opacity <= 0.0 {
        return;
    }
    snapshot.save();
    let (cx, cy) = ((width * ox) as f32, (height * oy) as f32);
    snapshot.translate(&graphene::Point::new(cx + look.x as f32, cy + look.y as f32));
    snapshot.scale(look.scale as f32, look.scale as f32);
    snapshot.translate(&graphene::Point::new(-cx, -cy));
    if look.opacity < 1.0 {
        snapshot.push_opacity(look.opacity);
        draw(snapshot);
        snapshot.pop();
    } else {
        draw(snapshot);
    }
    snapshot.restore();
}

// ---- A widget that draws itself ------------------------------------------------------------

#[derive(Debug)]
struct Moving {
    flow: Cell<Flow>,
    frames: Frames,
    /// What the widget drew last, in its place.
    last: RefCell<Option<gsk::RenderNode>>,
}

/// Where a widget is that draws itself on its way (`rows::ListRow`, `cards::Card`).
#[derive(Debug, Clone)]
pub struct Mover(Rc<Moving>);

impl Default for Mover {
    fn default() -> Self {
        Mover(Rc::new(Moving {
            flow: Cell::new(Flow::at(Look::REST)),
            frames: Frames::default(),
            last: RefCell::new(None),
        }))
    }
}

impl Mover {
    pub fn look(&self) -> Look {
        self.0.flow.get().look()
    }

    /// Brings `widget` into its place from the far end of `step`.
    pub fn come(&self, widget: &impl IsA<gtk::Widget>, step: Step) {
        self.start(widget, Flow::coming(step), step.is_at_once());
    }

    /// Brings `widget` into its place from `from`.
    pub fn glide(&self, widget: &impl IsA<gtk::Widget>, from: Look, drive: Drive) {
        let mut flow = Flow::at(from);
        flow.send_to(Look::REST, drive);
        self.start(widget, flow, drive == Drive::Jump);
    }

    /// Sends `widget` to `to`, where it stays.
    pub fn send(&self, widget: &impl IsA<gtk::Widget>, to: Look, drive: Drive) {
        let mut flow = self.0.flow.get();
        if flow.end() == to {
            return;
        }
        flow.send_to(to, drive);
        self.start(widget, flow, drive == Drive::Jump);
    }

    fn start(&self, widget: &impl IsA<gtk::Widget>, flow: Flow, at_once: bool) {
        self.0.flow.set(flow);
        if at_once || !widget.is_mapped() {
            self.settle(widget);
            return;
        }
        let moving = Rc::downgrade(&self.0);
        self.0.frames.run(widget, move |widget, ms| {
            let Some(moving) = moving.upgrade() else {
                return false;
            };
            let mut flow = moving.flow.get();
            flow.advance(ms);
            let over = flow.over();
            moving.flow.set(if over { Flow::at(flow.look()) } else { flow });
            if over {
                moving.frames.ended();
            }
            widget.queue_draw();
            !over
        });
        widget.queue_draw();
    }

    /// In its place, at once, whatever it was asked before.
    pub fn rest(&self, widget: &impl IsA<gtk::Widget>) {
        if self.0.flow.get() != Flow::at(Look::REST) {
            self.0.flow.set(Flow::at(Look::REST));
            self.settle(widget);
        }
    }

    /// Where it was sent, at once.
    pub fn settle(&self, widget: &impl IsA<gtk::Widget>) {
        self.0.frames.stop();
        self.0.flow.set(Flow::at(self.0.flow.get().end()));
        widget.queue_draw();
    }

    /// Draws `widget` where it is, with `paint`.
    pub fn draw(
        &self,
        widget: &impl IsA<gtk::Widget>,
        snapshot: &gtk::Snapshot,
        paint: impl FnOnce(&gtk::Snapshot),
    ) {
        let size = (f64::from(widget.width()), f64::from(widget.height()));
        let node = drawn(paint);
        if let Some(node) = &node {
            draw(snapshot, self.look(), size, (0.5, 0.5), |snapshot| {
                snapshot.append_node(node);
            });
        }
        *self.0.last.borrow_mut() = node;
    }

    /// What `widget` drew last.
    pub fn last(&self, widget: &impl IsA<gtk::Widget>) -> Option<Picture> {
        Some(Picture {
            node: self.0.last.borrow().clone()?,
            width: f64::from(widget.width()),
            height: f64::from(widget.height()),
            at: in_window(widget.upcast_ref()),
        })
    }
}

// ---- A bin whose child moves ---------------------------------------------------------------

/// Something that left, on its way out.
#[derive(Debug)]
struct Gone {
    /// What it was, so that it can turn round and come back.
    key: String,
    picture: Picture,
    flow: Flow,
    /// As high as this from the top it only fades.
    still: f64,
    /// Drawn elsewhere (a cover on its way to another page), in the picture.
    hole: Option<graphene::Rect>,
    /// Seen only here, in the bin.
    clip: Option<graphene::Rect>,
}

/// Something in place of something else, at [`MotionBin::switch`].
#[derive(Debug, Clone, Copy)]
pub struct Parted {
    /// How much of the top stays where it is, before and after (a page's header
    /// bar, which has the window's buttons).
    pub still: (f64, f64),
    /// What of the old is drawn elsewhere.
    pub hole: Option<graphene::Rect>,
}

impl Parted {
    pub const WHOLE: Parted = Parted {
        still: (0.0, 0.0),
        hole: None,
    };
}

mod imp {
    use super::*;

    /// Told that a movement has ended.
    type DoneFn = Box<dyn FnOnce(&super::MotionBin)>;

    pub struct MotionBin {
        pub child: RefCell<Option<gtk::Widget>>,
        /// Where the child is.
        pub flow: Cell<Flow>,
        pub frames: Frames,
        /// As high as this from the top the child is at rest.
        pub still: Cell<f64>,
        pub(super) gone: RefCell<Vec<Gone>>,
        pub done: RefCell<Option<DoneFn>>,
        /// What is worked out just before the next drawing.
        pub before: RefCell<Vec<DoneFn>>,
        /// What the child showed last, in its place.
        pub last: RefCell<Option<gsk::RenderNode>>,
    }

    impl std::fmt::Debug for MotionBin {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("MotionBin").finish_non_exhaustive()
        }
    }

    impl Default for MotionBin {
        fn default() -> Self {
            MotionBin {
                child: RefCell::new(None),
                flow: Cell::new(Flow::at(Look::REST)),
                frames: Frames::default(),
                still: Cell::new(0.0),
                gone: RefCell::new(Vec::new()),
                done: RefCell::new(None),
                before: RefCell::new(Vec::new()),
                last: RefCell::new(None),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MotionBin {
        const NAME: &'static str = "JfMotionBin";
        type Type = super::MotionBin;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("motionbin");
            klass.set_layout_manager_type::<gtk::BinLayout>();
        }
    }

    impl ObjectImpl for MotionBin {
        fn dispose(&self) {
            self.frames.stop();
            if let Some(child) = self.child.borrow_mut().take() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for MotionBin {
        fn compute_expand(&self, hexpand: &mut bool, vexpand: &mut bool) {
            if let Some(child) = self.child.borrow().as_ref() {
                *hexpand = child.compute_expand(gtk::Orientation::Horizontal);
                *vexpand = child.compute_expand(gtk::Orientation::Vertical);
            }
        }

        fn unmap(&self) {
            // Nobody sees the rest of it.
            self.before.take();
            self.obj().settle();
            self.last.take();
            self.parent_unmap();
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            for work in self.before.take() {
                work(&widget);
            }
            let gone = self.gone.borrow();
            if !gone.is_empty() {
                let here = in_window(widget.upcast_ref());
                for g in gone.iter() {
                    g.draw(snapshot, here);
                }
            }
            let Some(child) = self.child.borrow().clone() else {
                return;
            };
            let node = drawn(|s| widget.snapshot_child(&child, s));
            if let Some(node) = &node {
                let size = (f64::from(widget.width()), f64::from(widget.height()));
                let look = self.flow.get().look();
                super::draw_in_two(snapshot, look, size, (self.still.get(), 1.0), &|s| {
                    s.append_node(node);
                });
            }
            *self.last.borrow_mut() = node;
        }
    }
}

/// Draws something with its top at rest, which shows as `still` says: how high, and
/// how much of it shows. The rest is on its way, and never over the top.
fn draw_in_two(
    snapshot: &gtk::Snapshot,
    look: Look,
    size: (f64, f64),
    (still, shows): (f64, f64),
    paint: &dyn Fn(&gtk::Snapshot),
) {
    const MIDDLE: (f64, f64) = (0.5, 0.5);
    if still <= 0.0 || look.is_rest() {
        draw(snapshot, look, size, MIDDLE, paint);
        return;
    }
    let (width, height) = (size.0 as f32, size.1 as f32);
    let top = graphene::Rect::new(0.0, 0.0, width, still as f32);
    let rest = graphene::Rect::new(0.0, still as f32, width, height - still as f32);
    let clipped = |snapshot: &gtk::Snapshot, part: &graphene::Rect, paint: &dyn Fn(&gtk::Snapshot)| {
        snapshot.push_clip(part);
        paint(snapshot);
        snapshot.pop();
    };
    let at_rest = Look {
        opacity: shows,
        ..Look::REST
    };
    clipped(snapshot, &top, &|s| draw(s, at_rest, size, MIDDLE, paint));
    clipped(snapshot, &rest, &|s| {
        draw(s, look, size, MIDDLE, |s| clipped(s, &rest, paint));
    });
}

impl Gone {
    fn draw(&self, snapshot: &gtk::Snapshot, here: Option<(f64, f64)>) {
        // Where it was, wherever this is now (a list scrolled back to its top).
        let (dx, dy) = match (self.picture.at, here) {
            (Some(was), Some(now)) => (was.0 - now.0, was.1 - now.1),
            _ => (0.0, 0.0),
        };
        let size = (self.picture.width, self.picture.height);
        let look = self.flow.look();
        if let Some(clip) = &self.clip {
            snapshot.push_clip(clip);
        }
        snapshot.save();
        snapshot.translate(&graphene::Point::new(dx as f32, dy as f32));
        draw_in_two(
            snapshot,
            look,
            size,
            (self.still, look.opacity),
            &|s| match &self.hole {
                None => self.picture.draw(s),
                Some(hole) => {
                    for part in around(hole, size) {
                        s.push_clip(&part);
                        self.picture.draw(s);
                        s.pop();
                    }
                }
            },
        );
        snapshot.restore();
        if self.clip.is_some() {
            snapshot.pop();
        }
    }
}

/// What of something `size` large is around `hole`: above it, below it and at its
/// sides.
fn around(hole: &graphene::Rect, (width, height): (f64, f64)) -> Vec<graphene::Rect> {
    let (w, h) = (width as f32, height as f32);
    let (left, top) = (hole.x().clamp(0.0, w), hole.y().clamp(0.0, h));
    let right = (hole.x() + hole.width()).clamp(left, w);
    let bottom = (hole.y() + hole.height()).clamp(top, h);
    [
        (0.0, 0.0, w, top),
        (0.0, bottom, w, h - bottom),
        (0.0, top, left, bottom - top),
        (right, top, w - right, bottom - top),
    ]
    .into_iter()
    .filter(|(_, _, w, h)| *w > 0.0 && *h > 0.0)
    .map(|(x, y, w, h)| graphene::Rect::new(x, y, w, h))
    .collect()
}

glib::wrapper! {
    /// Draws one child moved, scaled and fading, and what was there before it.
    pub struct MotionBin(ObjectSubclass<imp::MotionBin>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl MotionBin {
    pub fn new(child: &impl IsA<gtk::Widget>) -> MotionBin {
        let bin: MotionBin = glib::Object::new();
        child.set_parent(&bin);
        *bin.imp().child.borrow_mut() = Some(child.clone().upcast());
        bin
    }

    pub fn child(&self) -> Option<gtk::Widget> {
        self.imp().child.borrow().clone()
    }

    /// The nearest one around `widget`.
    pub fn around(widget: &impl IsA<gtk::Widget>) -> Option<MotionBin> {
        widget
            .ancestor(MotionBin::static_type())
            .and_downcast::<MotionBin>()
    }

    /// Where the child is now.
    pub fn look(&self) -> Look {
        self.imp().flow.get().look()
    }

    /// Where the child is, or is going.
    pub fn end(&self) -> Look {
        self.imp().flow.get().end()
    }

    /// Brings the child into its place as `step` says: from the step's far end, or
    /// from where it is while it is still on its way.
    pub fn come(&self, step: Step) {
        self.come_then(step, |_| {});
    }

    /// [`MotionBin::come`], then `done`.
    pub fn come_then(&self, step: Step, done: impl FnOnce(&MotionBin) + 'static) {
        let mut flow = self.imp().flow.get();
        if flow.over() {
            flow = Flow::coming(step);
        } else {
            flow.come(step);
        }
        self.start(flow, step, done);
    }

    /// Sends the child away as `step` says, then `done` (which hides it).
    pub fn go(&self, step: Step, done: impl FnOnce(&MotionBin) + 'static) {
        let mut flow = self.imp().flow.get();
        flow.go(step);
        self.start(flow, step, done);
    }

    /// Sends the child to `look`, where it stays (the artwork at rest while paused).
    pub fn send(&self, look: Look, drive: Drive) {
        let mut flow = self.imp().flow.get();
        if flow.end() == look {
            return;
        }
        flow.send_to(look, drive);
        let step = Step {
            travel: drive,
            ..Step::fade(drive)
        };
        self.start(flow, step, |_| {});
    }

    /// Changes with `change` where the bin is laid out (something above it comes or
    /// goes); the child goes to its new place from where it was drawn.
    pub fn make_way(&self, drive: Drive, change: impl FnOnce()) {
        let was = in_window(self.upcast_ref());
        change();
        self.before_drawing(move |bin| {
            let (Some(was), Some(now)) = (was, in_window(bin.upcast_ref())) else {
                return;
            };
            let (dx, dy) = (was.0 - now.0, was.1 - now.1);
            if dx == 0.0 && dy == 0.0 {
                return;
            }
            let look = bin.look();
            let mut flow = Flow::at(Look {
                x: look.x + dx,
                y: look.y + dy,
                ..look
            });
            flow.send_to(Look::REST, drive);
            let step = Step {
                travel: drive,
                ..Step::fade(drive)
            };
            bin.start(flow, step, |_| {});
        });
    }

    fn start(&self, flow: Flow, step: Step, done: impl FnOnce(&MotionBin) + 'static) {
        let imp = self.imp();
        imp.flow.set(flow);
        *imp.done.borrow_mut() = Some(Box::new(done));
        if step.is_at_once() || !self.is_mapped() {
            self.settle();
            return;
        }
        self.run();
        self.queue_draw();
    }

    /// Changes what the child shows with `swap`: the new comes and the old goes, as
    /// `change` says. `from` and `to` name the two, so that going back to one that
    /// is still on its way out turns it round.
    pub fn switch(&self, from: &str, to: &str, change: Change, swap: impl FnOnce()) {
        self.switch_parted(from, || {
            swap();
            (to.to_owned(), Some(change), Parted::WHOLE)
        });
    }

    /// [`MotionBin::switch`] where `swap` says what the new one is, how it comes
    /// (`None`: nothing has changed) and what of the two does not take part.
    pub fn switch_parted(&self, from: &str, swap: impl FnOnce() -> (String, Option<Change>, Parted)) {
        let imp = self.imp();
        let picture = self.last();
        let (to, change, parted) = swap();
        let change = change.unwrap_or(Change::AT_ONCE);
        let moves = !(change.coming.is_at_once() && change.going.is_at_once());
        let Some(picture) = picture.filter(|_| moves) else {
            self.settle();
            return;
        };
        let mut left = imp.flow.get();
        left.go(change.going);
        let mut gone = imp.gone.borrow_mut();
        let back = gone.iter().position(|g| g.key == to).map(|i| gone.remove(i));
        let mut flow = match back {
            Some(g) => g.flow,
            None => Flow::coming(change.coming),
        };
        flow.come(change.coming);
        // Two at most: what left before them is hardly to be seen any more.
        let more = gone.len().saturating_sub(1);
        gone.drain(..more);
        gone.push(Gone {
            key: from.to_owned(),
            picture,
            flow: left,
            still: parted.still.0,
            hole: parted.hole,
            clip: None,
        });
        drop(gone);
        imp.still.set(parted.still.1);
        self.start(flow, change.coming, |_| {});
    }

    /// What the child showed last, while the bin shows.
    fn last(&self) -> Option<Picture> {
        let node = self.imp().last.borrow().clone().filter(|_| self.is_mapped())?;
        Some(Picture {
            node,
            width: f64::from(self.width()),
            height: f64::from(self.height()),
            at: in_window(self.upcast_ref()),
        })
    }

    /// How much of the top is at rest, whatever the rest does.
    pub fn set_still(&self, height: f64) {
        self.imp().still.set(height);
    }

    /// Lets the child come as `step` says instead of as it was sent, before it has
    /// been drawn.
    pub fn come_as(&self, step: Step) {
        self.imp().flow.set(Flow::coming(step));
    }

    /// Draws `picture`, of something that stood here, going as `step` says, seen
    /// only inside of `clip` (in this bin).
    pub fn part_with(&self, picture: Picture, step: Step, clip: Option<graphene::Rect>) {
        if step.is_at_once() || !self.is_mapped() {
            return;
        }
        let mut flow = Flow::at(Look::REST);
        flow.go(step);
        self.imp().gone.borrow_mut().push(Gone {
            key: String::new(),
            picture,
            flow,
            still: 0.0,
            hole: None,
            clip,
        });
        self.run();
        self.queue_draw();
    }

    /// Calls `work` once everything in the bin has its place, just before it is
    /// drawn the next time. What it sends on its way sets out in that very frame.
    pub fn before_drawing(&self, work: impl FnOnce(&MotionBin) + 'static) {
        self.imp().before.borrow_mut().push(Box::new(work));
        self.queue_draw();
    }

    fn run(&self) {
        self.imp().frames.run(self, |bin, ms| {
            let imp = bin.imp();
            let mut flow = imp.flow.get();
            flow.advance(ms);
            let over = flow.over();
            imp.flow.set(if over { Flow::at(flow.look()) } else { flow });
            let mut gone = imp.gone.borrow_mut();
            for g in gone.iter_mut() {
                g.flow.advance(ms);
            }
            gone.retain(|g| !g.flow.over());
            let more = !gone.is_empty() || !over;
            drop(gone);
            bin.queue_draw();
            if !more {
                imp.frames.ended();
            }
            if over {
                let done = imp.done.borrow_mut().take();
                if let Some(done) = done {
                    done(bin);
                }
            }
            more
        });
    }

    /// Ends every movement: everything where it belongs, what left gone.
    pub fn settle(&self) {
        let imp = self.imp();
        imp.frames.stop();
        imp.gone.borrow_mut().clear();
        imp.flow.set(Flow::at(imp.flow.get().end()));
        self.queue_draw();
        let done = imp.done.borrow_mut().take();
        if let Some(done) = done {
            done(self);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_with_a_hole_is_drawn_around_it() {
        let area = |parts: &[graphene::Rect]| -> f32 { parts.iter().map(|r| r.width() * r.height()).sum() };
        let hole = graphene::Rect::new(20.0, 30.0, 40.0, 50.0);
        let parts = around(&hole, (200.0, 100.0));
        assert_eq!(parts.len(), 4);
        assert_eq!(area(&parts), 200.0 * 100.0 - 40.0 * 50.0);
        // One in the corner, and one that is partly out of the picture.
        assert_eq!(
            around(&graphene::Rect::new(0.0, 0.0, 40.0, 50.0), (200.0, 100.0)).len(),
            2
        );
        let cut = around(&graphene::Rect::new(-10.0, 90.0, 40.0, 50.0), (200.0, 100.0));
        assert_eq!(area(&cut), 200.0 * 100.0 - 30.0 * 10.0);
    }
}
