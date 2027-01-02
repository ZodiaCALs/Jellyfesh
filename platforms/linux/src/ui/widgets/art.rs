//! Square artwork with rounded corners, loaded off the main thread.
//!
//! Without artwork (or until it is decoded) the widget shows its CSS
//! background with a quiet note glyph, so a grid of covers never jumps.
//!
//! Now Playing's artwork can be the vinyl record instead (ADR-0038 §4,
//! [`Art::set_vinyl`]): a `#141416` disc with hairline grooves, the cover as
//! its round label with a spindle hole, drawn turned by [`Art::set_angle`].
//! The disc is recorded once per size and only its transform changes from
//! frame to frame, so turning it lays nothing out again.
//!
//! A cover that had to be loaded takes the note's place in a short fade (ADR-0056),
//! but not while its list is scrolled.

use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};

use crate::logic::motion::{self, Way};
use crate::ui::state::try_app;
use crate::ui::style;
use crate::ui::thumbs::{ArtKey, Ticket, size_for};
use crate::ui::widgets::motion::{Frames, scrolls};

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Art {
        pub texture: RefCell<Option<gdk::Texture>>,
        pub key: RefCell<Option<ArtKey>>,
        pub radius: Cell<f32>,
        pub size: Cell<i32>,
        pub min: Cell<i32>,
        pub round: Cell<bool>,
        /// Grows past its size with the space it gets (grid cards) or not.
        pub fixed: Cell<bool>,
        /// The picture it waits for.
        pub ticket: RefCell<Option<Ticket>>,
        /// The vinyl record instead of the square cover.
        pub vinyl: Cell<bool>,
        /// How far the record has turned, in degrees.
        pub angle: Cell<f32>,
        /// The disc and its grooves, recorded for one side length.
        pub disc: RefCell<Option<(f32, Option<gsk::RenderNode>)>>,
        /// A picture that was loading, on its way in, and for how long already.
        pub coming: Cell<Option<(Way, f64)>>,
        pub frames: Frames,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Art {
        const NAME: &'static str = "JfArt";
        type Type = super::Art;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("art");
            klass.set_accessible_role(gtk::AccessibleRole::Img);
        }
    }

    impl ObjectImpl for Art {}

    impl WidgetImpl for Art {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let size = self.size.get();
            match orientation {
                gtk::Orientation::Horizontal => (self.min.get().min(size), size, -1, -1),
                _ => {
                    let side = match (for_size > 0, self.fixed.get()) {
                        (true, true) => for_size.min(size),
                        (true, false) => for_size,
                        (false, _) => size,
                    };
                    (side, side, -1, -1)
                }
            }
        }

        fn unmap(&self) {
            self.frames.stop();
            self.coming.set(None);
            self.parent_unmap();
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let (w, h) = (widget.width() as f32, widget.height() as f32);
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            let side = w.min(h);
            let bounds = graphene::Rect::new((w - side) / 2.0, (h - side) / 2.0, side, side);
            if self.vinyl.get() {
                self.draw_vinyl(snapshot, &bounds);
                return;
            }
            let radius = widget.corner(side);
            let corner = graphene::Size::new(radius, radius);
            let rounded = gsk::RoundedRect::new(bounds, corner, corner, corner, corner);
            let texture = self.texture.borrow();
            let shown = match (texture.as_ref(), self.coming.get()) {
                (None, _) => 0.0,
                (Some(_), None) => 1.0,
                (Some(_), Some((way, ms))) => way.at(ms).clamp(0.0, 1.0),
            };
            if shown < 1.0 {
                self.draw_note(snapshot, &bounds);
            }
            if let Some(texture) = texture.as_ref().filter(|_| shown > 0.0) {
                if shown < 1.0 {
                    snapshot.push_opacity(shown);
                }
                let wide = side * widget.scale_factor() as f32;
                super::append_cover(snapshot, &rounded, texture, super::filter_at(texture, wide));
                if shown < 1.0 {
                    snapshot.pop();
                }
            }
        }
    }

    impl Art {
        /// A placeholder note in the CSS colour, at a third of the side.
        fn draw_note(&self, snapshot: &gtk::Snapshot, bounds: &graphene::Rect) {
            let side = bounds.width();
            let glyph = side / 3.0;
            if glyph < 8.0 {
                return;
            }
            let Ok(path) = gsk::Path::parse(
                "M9 17.5V6l10-2v11.5 M9 17.5a2.5 2.5 0 1 1-5 0a2.5 2.5 0 1 1 5 0z \
                 M19 15.5a2.5 2.5 0 1 1-5 0a2.5 2.5 0 1 1 5 0z",
            ) else {
                return;
            };
            snapshot.save();
            snapshot.translate(&graphene::Point::new(
                bounds.x() + (side - glyph) / 2.0,
                bounds.y() + (side - glyph) / 2.0,
            ));
            let s = glyph / 24.0;
            snapshot.scale(s, s);
            let stroke = gsk::Stroke::new(1.5);
            stroke.set_line_cap(gsk::LineCap::Round);
            stroke.set_line_join(gsk::LineJoin::Round);
            snapshot.append_stroke(&path, &stroke, &self.obj().color());
            snapshot.restore();
        }

        /// The record in `bounds` (a square), turned by the angle.
        fn draw_vinyl(&self, snapshot: &gtk::Snapshot, bounds: &graphene::Rect) {
            let side = bounds.width();
            let half = side / 2.0;
            snapshot.save();
            snapshot.translate(&graphene::Point::new(bounds.x() + half, bounds.y() + half));
            snapshot.rotate(self.angle.get());
            snapshot.translate(&graphene::Point::new(-half, -half));
            if let Some(disc) = self.disc_node(side) {
                snapshot.append_node(&disc);
            }
            // The cover as the round label.
            let label = side * super::LABEL;
            let at = (side - label) / 2.0;
            let label_rect = graphene::Rect::new(at, at, label, label);
            let label_clip = super::circle(&label_rect);
            match self.texture.borrow().as_ref() {
                Some(texture) => {
                    let (tw, th) = (texture.width() as f32, texture.height() as f32);
                    let scale = (label / tw).max(label / th);
                    let (dw, dh) = (tw * scale, th * scale);
                    let rect = graphene::Rect::new(at + (label - dw) / 2.0, at + (label - dh) / 2.0, dw, dh);
                    let filter = gsk::ScalingFilter::Trilinear;
                    super::append_clipped(snapshot, &label_clip, texture, &rect, filter);
                }
                None => {
                    snapshot.push_rounded_clip(&label_clip);
                    snapshot.append_color(&super::LABEL_EMPTY, &label_rect);
                    snapshot.pop();
                }
            }
            // The spindle hole.
            let hole = side * super::HOLE;
            let hole_rect = graphene::Rect::new((side - hole) / 2.0, (side - hole) / 2.0, hole, hole);
            snapshot.push_rounded_clip(&super::circle(&hole_rect));
            snapshot.append_color(&super::DISC, &hole_rect);
            snapshot.pop();
            snapshot.restore();
        }

        /// The disc with its grooves at `side` px, recorded once per size.
        fn disc_node(&self, side: f32) -> Option<gsk::RenderNode> {
            if let Some((cached, node)) = self.disc.borrow().as_ref()
                && (*cached - side).abs() < 0.5
            {
                return node.clone();
            }
            let node = super::record_disc(side);
            *self.disc.borrow_mut() = Some((side, node.clone()));
            node
        }
    }
}

/// The record's tokens (ADR-0038 §4).
const LABEL: f32 = jf_tokens::vinyl::LABEL;
const HOLE: f32 = jf_tokens::vinyl::HOLE;
const GROOVE_STEP: f32 = jf_tokens::vinyl::GROOVE_STEP;
const GROOVE_ALPHA: f32 = jf_tokens::vinyl::GROOVE_ALPHA;
/// The disc, `#141416` in both appearances.
const DISC: gdk::RGBA = gdk::RGBA::new(0x14 as f32 / 255.0, 0x14 as f32 / 255.0, 0x16 as f32 / 255.0, 1.0);
/// The label before the cover arrives.
const LABEL_EMPTY: gdk::RGBA = gdk::RGBA::new(0.24, 0.24, 0.26, 1.0);

/// The cover in `outline` (a square with its corners): it fills the square, and the
/// longer side is cropped. `filter`: how it is made smaller ([`filter_at`]).
pub fn append_cover(
    snapshot: &gtk::Snapshot,
    outline: &gsk::RoundedRect,
    texture: &gdk::Texture,
    filter: gsk::ScalingFilter,
) {
    let bounds = outline.bounds();
    let side = bounds.width();
    let (tw, th) = (texture.width() as f32, texture.height() as f32);
    let scale = (side / tw).max(side / th);
    let (dw, dh) = (tw * scale, th * scale);
    let rect = graphene::Rect::new(
        bounds.x() + (side - dw) / 2.0,
        bounds.y() + (side - dh) / 2.0,
        dw,
        dh,
    );
    append_clipped(snapshot, outline, texture, &rect, filter);
}

/// How a picture is drawn that is `wide` px wide on the screen. Down to half its size
/// each point has its neighbours to go by, and it is drawn as it is: a list's covers
/// are, whose pictures are made for their size. Smaller than that, points would be
/// left out, and the renderer makes a smaller picture of it first.
fn filter_at(texture: &gdk::Texture, wide: f32) -> gsk::ScalingFilter {
    if texture.width().min(texture.height()) as f32 <= wide * 2.0 {
        gsk::ScalingFilter::Linear
    } else {
        gsk::ScalingFilter::Trilinear
    }
}

/// The picture at `rect`, inside `clip`.
fn append_clipped(
    snapshot: &gtk::Snapshot,
    clip: &gsk::RoundedRect,
    texture: &gdk::Texture,
    rect: &graphene::Rect,
    filter: gsk::ScalingFilter,
) {
    snapshot.push_rounded_clip(clip);
    if filter == gsk::ScalingFilter::Linear {
        snapshot.append_texture(texture, rect);
        snapshot.pop();
        return;
    }
    snapshot.append_scaled_texture(texture, filter, rect);
    // GTK 4.14's older GL renderer, the one without a graphics card, keeps the
    // scaled picture under the key of what a clip holds, and took it, square,
    // for the clipped one when only a part of a cover was drawn again. With a
    // second node the clip holds a container, whose key is its own.
    snapshot.append_color(&gdk::RGBA::TRANSPARENT, rect);
    snapshot.pop();
}

/// A circle filling `rect` (a square), as a rounded clip.
fn circle(rect: &graphene::Rect) -> gsk::RoundedRect {
    let r = rect.width() / 2.0;
    let corner = graphene::Size::new(r, r);
    gsk::RoundedRect::new(*rect, corner, corner, corner, corner)
}

/// The disc at `side` px: the dark circle, and a hairline ring every
/// `vinyl.groove-step` of the diameter from just outside the label to just
/// inside the rim.
fn record_disc(side: f32) -> Option<gsk::RenderNode> {
    let snapshot = gtk::Snapshot::new();
    let rect = graphene::Rect::new(0.0, 0.0, side, side);
    snapshot.push_rounded_clip(&circle(&rect));
    snapshot.append_color(&DISC, &rect);
    let center = graphene::Point::new(side / 2.0, side / 2.0);
    let step = (side * GROOVE_STEP).max(2.0);
    let inner = side * (LABEL / 2.0 + 0.02);
    let outer = side * 0.48;
    let builder = gsk::PathBuilder::new();
    let mut radius = inner;
    while radius <= outer {
        builder.add_circle(&center, radius);
        radius += step;
    }
    let stroke = gsk::Stroke::new(1.0);
    snapshot.append_stroke(
        &builder.to_path(),
        &stroke,
        &gdk::RGBA::new(1.0, 1.0, 1.0, GROOVE_ALPHA),
    );
    snapshot.pop();
    snapshot.to_node()
}

glib::wrapper! {
    /// Artwork in a rounded square.
    pub struct Art(ObjectSubclass<imp::Art>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Art {
    /// Artwork of natural `size` px with corner `radius` (artwork tokens,
    /// times the look's corner scale).
    pub fn new(size: i32, radius: f32) -> Art {
        let a: Art = glib::Object::new();
        a.imp().size.set(size);
        a.imp().min.set(size.min(48));
        a.imp().radius.set(radius);
        a.add_css_class("art");
        ARTS.with(|arts| arts.borrow_mut().push(a.downgrade()));
        a
    }

    /// A circle instead of a rounded square (mini-player, artists).
    pub fn set_round(&self, round: bool) {
        self.imp().round.set(round);
        // The ground under the cover is round with it.
        if round {
            self.add_css_class("round");
        } else {
            self.remove_css_class("round");
        }
        self.queue_draw();
    }

    /// Keeps the artwork at its size even when its parent offers more.
    pub fn set_fixed(&self, fixed: bool) {
        self.imp().fixed.set(fixed);
        self.queue_resize();
    }

    /// The narrowest the artwork gets; grid views size their columns by it.
    pub fn set_min_size(&self, min: i32) {
        self.imp().min.set(min);
        self.queue_resize();
    }

    pub fn set_size(&self, size: i32) {
        if self.imp().size.get() != size {
            self.imp().size.set(size);
            self.queue_resize();
        }
    }

    /// Shows artwork by key, loading it at the size the widget needs.
    pub fn set_art(&self, key: Option<ArtKey>) {
        let imp = self.imp();
        if *imp.key.borrow() == key && (key.is_none() || imp.texture.borrow().is_some()) {
            return;
        }
        // What it waited for is not for it any more.
        imp.ticket.take();
        *imp.key.borrow_mut() = key.clone();
        let Some(key) = key else {
            self.set_texture(None);
            return;
        };
        let Some(app) = try_app() else { return };
        let size = size_for(imp.size.get() * self.scale_factor().max(1));
        if let Some(t) = app.thumbs.cached(&key, size) {
            self.set_texture(Some(t));
            return;
        }
        // Keep showing the old picture until the new one is ready only when
        // it is the same artwork; otherwise show the placeholder.
        self.set_texture(None);
        let weak = self.downgrade();
        let ticket = app.thumbs.load(key, size, move |texture| {
            if let Some(art) = weak.upgrade() {
                art.imp().ticket.take();
                art.loaded(texture.cloned());
            }
        });
        *imp.ticket.borrow_mut() = ticket;
    }

    /// It will show another picture: one that is still loading is not waited for.
    pub fn stop_waiting(&self) {
        if self.imp().ticket.take().is_some() {
            self.imp().key.take();
        }
    }

    pub fn set_texture(&self, texture: Option<gdk::Texture>) {
        let imp = self.imp();
        *imp.texture.borrow_mut() = texture;
        imp.coming.set(None);
        imp.frames.stop();
        self.queue_draw();
    }

    /// Shows a picture that had to be loaded first, in the place of the note.
    fn loaded(&self, texture: Option<gdk::Texture>) {
        let drive = motion::loaded(style::movement());
        let fades = texture.is_some() && drive != motion::Drive::Jump;
        self.set_texture(texture);
        if !fades || !self.is_mapped() || scrolls() {
            return;
        }
        let imp = self.imp();
        imp.coming.set(Some((Way::new(0.0, 1.0, 0.0, drive), 0.0)));
        imp.frames.run(self, |art, ms| {
            let imp = art.imp();
            let now = imp.coming.get().map(|(way, since)| (way, since + ms));
            let now = now.filter(|(way, ms)| !way.over(*ms));
            imp.coming.set(now);
            if now.is_none() {
                imp.frames.ended();
            }
            art.queue_draw();
            now.is_some()
        });
    }

    /// What it shows.
    pub fn key(&self) -> Option<ArtKey> {
        self.imp().key.borrow().clone()
    }

    pub fn is_vinyl(&self) -> bool {
        self.imp().vinyl.get()
    }

    /// Its corners where it is `side` px wide: the look's (ADR-0020), and never more
    /// than half the side, so Corners at 2 rounds a small cover into a circle at
    /// most.
    pub fn corner(&self, side: f32) -> f32 {
        if self.imp().round.get() {
            side / 2.0
        } else {
            style::corner(self.imp().radius.get()).min(side / 2.0)
        }
    }

    pub fn texture(&self) -> Option<gdk::Texture> {
        self.imp().texture.borrow().clone()
    }

    /// Draws the vinyl record instead of the square cover (ADR-0038 §4).
    pub fn set_vinyl(&self, vinyl: bool) {
        if self.imp().vinyl.replace(vinyl) != vinyl {
            if vinyl {
                self.add_css_class("vinyl");
            } else {
                self.remove_css_class("vinyl");
            }
            self.queue_draw();
        }
    }

    /// Turns the record to `degrees`; only its transform changes, nothing is
    /// laid out again.
    pub fn set_angle(&self, degrees: f32) {
        if (self.imp().angle.replace(degrees) - degrees).abs() > f32::EPSILON {
            self.queue_draw();
        }
    }
}

thread_local! {
    /// Every artwork, so a new look redraws their corners.
    static ARTS: std::cell::RefCell<Vec<glib::WeakRef<Art>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Redraws every artwork (the look's corner scale changed).
pub fn redraw_all() {
    ARTS.with(|arts| {
        arts.borrow_mut().retain(|w| match w.upgrade() {
            Some(a) => {
                a.queue_draw();
                true
            }
            None => false,
        })
    });
}
