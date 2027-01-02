//! What the mini player's window shows (docs/ui.md, "The mini player";
//! ADR-0049), laid out at the lengths the core gives
//! (`logic::miniwindow::places`): the cover with the lines and the buttons
//! beside it, all in one row, or the cover alone with them over it, on a dark
//! that shows while the window is pointed at. It draws the window's own
//! outline: the surface, its one edge, and the ring of a circle.
//!
//! The text's and the corners' sizes are CSS (`ui::miniwindow`); the parts'
//! places and sizes are this widget's.

use std::cell::{Cell, RefCell};

use adw::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};
use jf_core::{MiniPlayerLayout, MiniWindow, MiniWindowLines, MiniWindowProgress, WindowRect};
use jf_tokens::mini_window as tokens;

use crate::logic::easing::CubicBezier;
use crate::logic::miniwindow::{Places, Rows, VEIL_FADE, mirrored, places};
use crate::logic::motion::{FLUID, Movement};
use crate::ui::style;
use crate::ui::widgets::glyph;
use crate::ui::widgets::progressline::{ProgressLine, Track};

/// The widgets the window lays out.
#[derive(Debug)]
pub struct Parts {
    pub cover: gtk::Button,
    pub title: gtk::Label,
    pub second: gtk::Label,
    /// The line being sung.
    pub sung: gtk::Widget,
    pub previous: gtk::Button,
    pub play: gtk::Button,
    pub next: gtk::Button,
    /// Keep on Top…, where the desktop has to be asked for it.
    pub pin: gtk::Button,
    pub close: gtk::Button,
    pub progress: ProgressLine,
}

impl Parts {
    /// Every part, in the order the keyboard goes through them.
    fn all(&self) -> [&gtk::Widget; 10] {
        [
            self.cover.upcast_ref(),
            self.title.upcast_ref(),
            self.second.upcast_ref(),
            &self.sung,
            self.previous.upcast_ref(),
            self.play.upcast_ref(),
            self.next.upcast_ref(),
            self.progress.upcast_ref(),
            self.pin.upcast_ref(),
            self.close.upcast_ref(),
        ]
    }
}

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct MiniView {
        pub parts: RefCell<Option<Parts>>,
        pub window: Cell<Option<MiniWindow>>,
        /// A line is being sung (or the last one stays): its row shows it
        /// instead of the artist.
        pub singing: Cell<bool>,
        /// How far Close, and over a cover the lines and the buttons, show.
        pub controls: Cell<f64>,
        pub fading: RefCell<Option<adw::TimedAnimation>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MiniView {
        const NAME: &'static str = "JfMiniView";
        type Type = super::MiniView;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("miniview");
            klass.set_accessible_role(gtk::AccessibleRole::Group);
        }
    }

    impl ObjectImpl for MiniView {
        fn dispose(&self) {
            self.parts.borrow_mut().take();
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for MiniView {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let Some(w) = self.window.get() else {
                return (0, 0, -1, -1);
            };
            // The window can be dragged down to its smallest.
            let (min, natural) = if orientation == gtk::Orientation::Horizontal {
                (w.limits.min_width, w.width)
            } else {
                (w.limits.min_height, w.height)
            };
            (min as i32, natural.max(min).round() as i32, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let obj = self.obj();
            let parts = self.parts.borrow();
            let (Some(p), Some(w)) = (parts.as_ref(), obj.fitted(width, height)) else {
                return;
            };
            let places = self.places(p, &w);
            let rtl = obj.direction() == gtk::TextDirection::Rtl;
            let put = |child: &gtk::Widget, at: WindowRect| {
                let at = if rtl { mirrored(at, w.width) } else { at };
                let shown = at.width >= 1.0 && at.height >= 1.0;
                child.set_child_visible(shown);
                if shown {
                    // GTK asks before it lets a widget have a size.
                    let _ = child.measure(gtk::Orientation::Horizontal, -1);
                    let to = graphene::Point::new(at.x.round(), at.y.round());
                    child.allocate(
                        at.width.round() as i32,
                        at.height.round() as i32,
                        -1,
                        Some(gsk::Transform::new().translate(&to)),
                    );
                }
            };
            // A row of text is as high as the core counts it, a little less than
            // the font's own height: the text stands in the row's middle.
            let write = |text: &gtk::Widget, row: WindowRect| {
                let high = if row.height > 0.0 {
                    text.measure(gtk::Orientation::Vertical, -1).1 as f32
                } else {
                    0.0
                };
                let y = row.y + (row.height - high) / 2.0;
                put(text, WindowRect::new(row.x, y, row.width, high));
            };
            // The names are as wide as their words at most, or GTK would set those
            // written from right to left at the far end: they start where the
            // others do, and stand in the middle over the cover.
            let over_cover = w.layout == MiniPlayerLayout::Cover;
            let name = |label: &gtk::Label, row: WindowRect| {
                let words = label.measure(gtk::Orientation::Horizontal, -1).1 as f32;
                let width = words.min(row.width);
                let before = if over_cover {
                    (row.width - width) / 2.0
                } else {
                    0.0
                };
                write(
                    label.upcast_ref(),
                    WindowRect::new(row.x + before, row.y, width, row.height),
                );
            };
            put(p.cover.upcast_ref(), places.cover);
            name(&p.title, places.title);
            // One row for the artist and the line being sung, where the core
            // has room for two rows.
            let shared = w.lyrics && w.lines == MiniWindowLines::Two;
            let sung = if shared { places.second } else { places.sung };
            name(&p.second, places.second);
            write(&p.sung, sung);
            if shared {
                p.second.set_child_visible(!self.singing.get());
                p.sung.set_child_visible(self.singing.get());
            }
            for (button, at) in [
                (&p.previous, places.previous),
                (&p.play, places.play),
                (&p.next, places.next),
                (&p.close, places.close),
            ] {
                put(button.upcast_ref(), at);
            }
            if p.pin.is_visible() {
                put(p.pin.upcast_ref(), places.pin);
            }
            let all = WindowRect::new(0.0, 0.0, w.width, w.height);
            put(p.progress.upcast_ref(), places.line.unwrap_or(all));
            // The window's menu, which GTK leaves to its parent.
            let mut child = obj.first_child();
            while let Some(c) = child {
                if let Some(menu) = c.downcast_ref::<gtk::Popover>() {
                    menu.present();
                }
                child = c.next_sibling();
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let obj = self.obj();
            let parts = self.parts.borrow();
            let (Some(p), Some(w)) = (parts.as_ref(), obj.fitted(obj.width(), obj.height())) else {
                return;
            };
            let bounds = graphene::Rect::new(0.0, 0.0, w.width, w.height);
            let rounded = |by: f32| {
                let corner = (w.corner - by).max(0.0);
                let corner = graphene::Size::new(corner, corner);
                let rect = graphene::Rect::new(by, by, w.width - 2.0 * by, w.height - 2.0 * by);
                gsk::RoundedRect::new(rect, corner, corner, corner, corner)
            };
            let outline = rounded(0.0);
            let theme = style::style();
            let child = |widget: &gtk::Widget| {
                if widget.is_visible() && widget.is_child_visible() {
                    obj.snapshot_child(widget, snapshot);
                }
            };
            snapshot.push_rounded_clip(&outline);
            let ring = w.progress == MiniWindowProgress::Ring;
            let over_cover = w.layout == MiniPlayerLayout::Cover;
            // Under a cover the card stops short of the edge: the light of it
            // would show through the smoothed corners as a line.
            snapshot.push_rounded_clip(&rounded(if over_cover { 1.0 } else { 0.0 }));
            snapshot.append_color(&theme.rgba("glass.cloud"), &bounds);
            snapshot.pop();
            child(p.cover.upcast_ref());
            let controls = self.controls.get();
            if !over_cover || controls > 0.0 {
                if over_cover {
                    snapshot.push_opacity(controls);
                    self.draw_veil(snapshot, &bounds, self.places(p, &w).veil);
                }
                for part in [p.title.upcast_ref(), p.second.upcast_ref(), &p.sung] {
                    child(part);
                }
                for button in [&p.previous, &p.play, &p.next] {
                    child(button.upcast_ref());
                }
                if !ring {
                    child(p.progress.upcast_ref());
                }
                if over_cover {
                    snapshot.pop();
                }
            }
            if controls > 0.0 {
                snapshot.push_opacity(controls);
                child(p.pin.upcast_ref());
                child(p.close.upcast_ref());
                snapshot.pop();
            }
            snapshot.pop();
            if ring {
                child(p.progress.upcast_ref());
            } else {
                let edge = theme.rgba("line.line-soft");
                snapshot.append_border(&outline, &[1.0; 4], &[edge; 4]);
            }
        }
    }

    impl MiniView {
        /// The parts' places, with the rows of text as high as the core counts
        /// them (`jf-window`).
        fn places(&self, p: &Parts, w: &MiniWindow) -> Places {
            let sung = (w.lyric * 1.35 * w.text_scale).ceil();
            let two = w.lines == MiniWindowLines::Two;
            let second = w.second * 1.2 * w.text_scale;
            let rows = Rows {
                title: w.title * 1.2 * w.text_scale,
                second: match w.lines {
                    MiniWindowLines::One => 0.0,
                    // As high whether the line being sung is there or not.
                    MiniWindowLines::Two if w.lyrics => second.max(sung),
                    _ => second,
                },
                sung: if w.lyrics && !two { sung } else { 0.0 },
            };
            places(w, &rows, p.pin.is_visible())
        }

        /// The dark behind what lies over the cover: at its full strength
        /// under the lines, which are read on it, and fading out above them.
        fn draw_veil(&self, snapshot: &gtk::Snapshot, bounds: &graphene::Rect, top: f32) {
            let dark = gdk::RGBA::BLACK.with_alpha(tokens::SCRIM);
            let clear = gdk::RGBA::BLACK.with_alpha(0.0);
            let fade = graphene::Rect::new(0.0, top - VEIL_FADE, bounds.width(), VEIL_FADE);
            snapshot.append_linear_gradient(
                &fade,
                &graphene::Point::new(0.0, fade.y()),
                &graphene::Point::new(0.0, top),
                &[gsk::ColorStop::new(0.0, clear), gsk::ColorStop::new(1.0, dark)],
            );
            snapshot.append_color(
                &dark,
                &graphene::Rect::new(0.0, top, bounds.width(), bounds.height() - top),
            );
        }
    }
}

glib::wrapper! {
    pub struct MiniView(ObjectSubclass<imp::MiniView>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl MiniView {
    pub fn new(parts: Parts, window: MiniWindow) -> MiniView {
        let view: MiniView = glib::Object::new();
        for part in parts.all() {
            part.set_parent(&view);
        }
        *view.imp().parts.borrow_mut() = Some(parts);
        view.set_window(window);
        view
    }

    /// The window's lengths, as the core has them for its settings.
    pub fn window(&self) -> Option<MiniWindow> {
        self.imp().window.get()
    }

    /// The window as it is at this size.
    fn fitted(&self, width: i32, height: i32) -> Option<MiniWindow> {
        let w = self.window()?;
        let (width, height) = (width as f32, height as f32);
        let same = (w.width - width).abs() < 0.5 && (w.height - height).abs() < 0.5;
        Some(if same { w } else { w.sized(width, height) })
    }

    /// Lays the parts out for `window`.
    pub fn set_window(&self, window: MiniWindow) {
        self.imp().window.set(Some(window));
        let over_cover = window.layout == MiniPlayerLayout::Cover;
        if let Some(p) = self.imp().parts.borrow().as_ref() {
            // Over the cover a press moves the window: the cover is no button.
            p.cover.set_can_target(!over_cover);
            p.cover.set_focusable(!over_cover);
            let xalign = if over_cover { 0.5 } else { 0.0 };
            p.title.set_xalign(xalign);
            p.second.set_xalign(xalign);
            p.progress.set_track(
                match window.progress {
                    MiniWindowProgress::Line => Track::Strip,
                    MiniWindowProgress::Ring => Track::Ring(window.progress_width),
                },
                over_cover,
            );
        }
        if over_cover {
            self.add_css_class("over-cover");
        } else {
            self.remove_css_class("over-cover");
        }
        self.reachable();
        self.queue_resize();
    }

    /// The sizes of the glyphs' boxes: previous' and next's, and Close's.
    pub fn set_glyphs(&self, skip: i32, close: i32) {
        if let Some(p) = self.imp().parts.borrow().as_ref() {
            for (button, size) in [
                (&p.previous, skip),
                (&p.next, skip),
                (&p.close, close),
                (&p.pin, close),
            ] {
                if let Some(glyph) = glyph::of(button) {
                    glyph.set_pixel_size(size);
                }
            }
        }
    }

    /// Shows Keep on Top… beside Close.
    pub fn show_pin(&self, shown: bool) {
        if let Some(p) = self.imp().parts.borrow().as_ref()
            && p.pin.is_visible() != shown
        {
            p.pin.set_visible(shown);
            self.queue_allocate();
        }
    }

    /// Whether a line of the lyrics shows in its row.
    pub fn set_singing(&self, singing: bool) {
        if self.imp().singing.replace(singing) != singing {
            self.queue_allocate();
        }
    }

    /// Shows Close, and over a cover the lines and the buttons, or lets them
    /// fade out.
    pub fn show_controls(&self, shown: bool) {
        let imp = self.imp();
        let to = if shown { 1.0 } else { 0.0 };
        if let Some(a) = imp.fading.borrow_mut().take() {
            a.pause();
        }
        let from = imp.controls.get();
        let ms = match style::movement() {
            Movement::Lively | Movement::Calm => tokens::CONTROLS_MS,
            Movement::Fades => jf_tokens::motion::DUR_1_MS,
            Movement::None => 0,
        };
        if ms == 0 || !self.is_mapped() || from == to {
            imp.controls.set(to);
            self.reachable();
            self.queue_draw();
            return;
        }
        let curve: CubicBezier = FLUID;
        let weak = self.downgrade();
        let target = adw::CallbackAnimationTarget::new(move |t| {
            if let Some(view) = weak.upgrade() {
                view.imp().controls.set(from + (to - from) * curve.ease(t));
                view.reachable();
                view.queue_draw();
            }
        });
        let fade = adw::TimedAnimation::new(self, 0.0, 1.0, ms, target);
        fade.set_easing(adw::Easing::Linear);
        fade.play();
        *imp.fading.borrow_mut() = Some(fade);
    }

    /// What does not show takes no clicks.
    fn reachable(&self) {
        let imp = self.imp();
        let shown = imp.controls.get() > 0.0;
        let over_cover = self.window().is_some_and(|w| w.layout == MiniPlayerLayout::Cover);
        if let Some(p) = imp.parts.borrow().as_ref() {
            for button in [&p.previous, &p.play, &p.next] {
                button.set_can_target(shown || !over_cover);
            }
            p.close.set_can_target(shown);
            p.pin.set_can_target(shown);
        }
    }
}
