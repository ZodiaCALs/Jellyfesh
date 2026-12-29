//! The mini-player's progress (design-controls.md, "Mini-player and the
//! desktop player bar"): a straight 2 px line along the capsule's bottom
//! edge, inset by its corner radius, instead of v0.0.3's ring. It covers
//! the capsule (laid over it, never taking clicks) and redraws only when
//! its fill moves by a device pixel.
//!
//! The mini player's window has it where the core says (ADR-0049): a strip of
//! its own, or a ring along a round window's edge.

use std::cell::Cell;

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};

use crate::logic::{layout, schedule, seek};
use crate::ui::style;

/// Where the progress runs.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Track {
    /// Along the bottom of the capsule the widget covers.
    #[default]
    Edge,
    /// All of the widget, which is as high as the line is thick.
    Strip,
    /// Along the edge of the circle the widget covers, this wide: from the
    /// top, clockwise.
    Ring(f32),
}

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct ProgressLine {
        pub track: Cell<Track>,
        /// White, over a cover of any colour.
        pub over_cover: Cell<bool>,
        pub fraction: Cell<f64>,
        pub duration_us: Cell<Option<i64>>,
        pub step_index: Cell<i64>,
        pub radius: Cell<f64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ProgressLine {
        const NAME: &'static str = "JfProgressLine";
        type Type = super::ProgressLine;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("progressline");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for ProgressLine {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_can_target(false);
            self.step_index.set(-1);
        }
    }

    impl WidgetImpl for ProgressLine {
        fn measure(&self, _o: gtk::Orientation, _f: i32) -> (i32, i32, i32, i32) {
            (0, 0, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            self.obj().draw(snapshot);
        }
    }
}

glib::wrapper! {
    /// A progress line along the bottom edge of the widget it covers.
    pub struct ProgressLine(ObjectSubclass<imp::ProgressLine>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl ProgressLine {
    /// A line for a surface with `corner_radius` px corners.
    pub fn new(corner_radius: f64) -> ProgressLine {
        let line: ProgressLine = glib::Object::new();
        line.imp().radius.set(corner_radius);
        line
    }

    /// Where it runs, and whether over a cover.
    pub fn set_track(&self, track: Track, over_cover: bool) {
        let imp = self.imp();
        let moved = imp.track.replace(track) != track;
        if imp.over_cover.replace(over_cover) != over_cover || moved {
            imp.step_index.set(-1);
            self.queue_draw();
        }
    }

    /// How long the whole of it is.
    fn length(&self) -> f64 {
        match self.imp().track.get() {
            Track::Edge => self.line().length(),
            Track::Strip => f64::from(self.width()),
            Track::Ring(width) => {
                std::f64::consts::PI
                    * (f64::from(self.width().min(self.height())) - f64::from(width)).max(0.0)
            }
        }
    }

    fn line(&self) -> seek::Line {
        layout::mini_line(
            f64::from(self.width()),
            f64::from(self.height()),
            self.imp().radius.get(),
        )
    }

    /// The time one device pixel of the line stands for.
    fn step_us(&self, duration_us: Option<i64>) -> Option<i64> {
        schedule::bar_step_device_us(duration_us, self.length(), f64::from(self.scale_factor()))
    }

    /// Shows a position; redraws only when the fill moved by a device pixel.
    pub fn set_position(&self, position_us: i64, duration_us: Option<i64>) {
        let imp = self.imp();
        let step = self.step_us(duration_us).unwrap_or(i64::MAX);
        let index = schedule::bar_step_index(position_us, step);
        if index != imp.step_index.get() || imp.duration_us.get() != duration_us {
            imp.step_index.set(index);
            imp.duration_us.set(duration_us);
            imp.fraction.set(seek::fraction(position_us, duration_us));
            self.queue_draw();
        }
    }

    /// When the line next moves by a device pixel while playing.
    pub fn next_change(&self, position_us: i64) -> Option<i64> {
        let step = self.step_us(self.imp().duration_us.get());
        schedule::next_bar_change(position_us, step, false)
    }

    pub fn fraction(&self) -> f64 {
        self.imp().fraction.get()
    }

    /// The played part's colour, and the rest's.
    fn colors(&self) -> (gdk::RGBA, gdk::RGBA) {
        if self.imp().over_cover.get() {
            return (
                gdk::RGBA::WHITE.with_alpha(0.92),
                gdk::RGBA::WHITE.with_alpha(0.28),
            );
        }
        // Quiet: the played part in its CSS colour (ink-70) over ink-10.
        (self.color(), style::style().rgba("ink.ink-10"))
    }

    fn draw(&self, snapshot: &gtk::Snapshot) {
        if self.length() <= 0.0 {
            return;
        }
        let (played, rest) = self.colors();
        let (x0, x1, y, thickness) = match self.imp().track.get() {
            Track::Ring(width) => return self.draw_ring(snapshot, width),
            Track::Strip => {
                let height = self.height() as f32;
                (0.0, self.width() as f32, height / 2.0, height)
            }
            Track::Edge => {
                let line = self.line();
                (
                    line.x0 as f32,
                    line.x1 as f32,
                    line.y as f32,
                    jf_tokens::player::MINI_PROGRESS,
                )
            }
        };
        let r = graphene::Size::new(thickness / 2.0, thickness / 2.0);
        let track = graphene::Rect::new(x0, y - thickness / 2.0, x1 - x0, thickness);
        snapshot.push_rounded_clip(&gsk::RoundedRect::new(track, r, r, r, r));
        snapshot.append_color(&rest, &track);
        let xp = x0 + (x1 - x0) * self.imp().fraction.get().clamp(0.0, 1.0) as f32;
        if xp > x0 {
            let fill = graphene::Rect::new(x0, y - thickness / 2.0, xp - x0, thickness);
            // Its corners never overlap while it is shorter than it is thick.
            let end = (thickness / 2.0).min((xp - x0) / 2.0);
            let r = graphene::Size::new(end, end);
            snapshot.push_rounded_clip(&gsk::RoundedRect::new(fill, r, r, r, r));
            snapshot.append_color(&played, &fill);
            snapshot.pop();
        }
        snapshot.pop();
    }

    /// White on a dark line, so it is seen on any cover.
    fn draw_ring(&self, snapshot: &gtk::Snapshot, width: f32) {
        let (w, h) = (self.width() as f32, self.height() as f32);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let radius = (w.min(h) - width) / 2.0;
        // From the top to `turn` of the way round, in two arcs at most: one
        // cannot go all the way.
        let arc = |turn: f32| {
            let path = gsk::PathBuilder::new();
            path.move_to(cx, cy - radius);
            for part in [turn.min(0.5), turn] {
                let angle = part * std::f32::consts::TAU;
                path.svg_arc_to(
                    radius,
                    radius,
                    0.0,
                    false,
                    true,
                    cx + radius * angle.sin(),
                    cy - radius * angle.cos(),
                );
            }
            path.to_path()
        };
        let stroke = gsk::Stroke::new(width);
        snapshot.append_stroke(&arc(1.0), &stroke, &gdk::RGBA::BLACK.with_alpha(0.4));
        let turn = self.imp().fraction.get().clamp(0.0, 1.0) as f32;
        if turn > 0.0 {
            stroke.set_line_cap(gsk::LineCap::Round);
            snapshot.append_stroke(&arc(turn), &stroke, &gdk::RGBA::WHITE.with_alpha(0.92));
        }
    }
}
