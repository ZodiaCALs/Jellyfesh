//! The opening animation (ADR-0047; docs/ui.md, "Opening Animation"): over the
//! whole window in the field's colour, the app icon draws itself with the name
//! under it, the jellyfish takes one stroke, and the window is there
//! (`logic::opening` says how it looks at each moment). It is drawn from the
//! tokens' lengths, so it is sharp at every scale.
//!
//! It holds nothing up: the app loads underneath, a click ends it and reaches
//! nothing under it, and a key ends it and does what it does. It takes no
//! focus and is hidden from screen readers. It plays when the app starts, and
//! once when Opening Animation is turned on; what opens by itself waits for it
//! (`ui::byitself`). The core answers before the window is built here, so the
//! settings are known and no copy of them is kept.

use std::cell::{Cell, RefCell};

use adw::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gdk_pixbuf, glib, graphene, gsk};
use jf_tokens::opening as tokens;

use crate::logic::motion::Movement;
use crate::logic::nav;
use crate::logic::opening::{self, Moment, Pace};
use crate::ui::state::app;
use crate::ui::style;

/// The name's artwork, for a light and a dark window.
const NAME_LIGHT: &str = "/org/jellyfesh/Jellyfesh/brand/type-light.svg";
const NAME_DARK: &str = "/org/jellyfesh/Jellyfesh/brand/type-dark.svg";
/// Its width for a height of 1.
const NAME_SHAPE: f32 = 889.0 / 262.0;

/// One of the tile's shadows: `elevation.shadow-2`'s colours. That token's wide
/// shadow is narrower than what throws it, and GTK's GL renderers draw one like
/// it under something this small in blocks; this one is as wide as the tile and
/// fainter.
#[derive(Debug, Clone, Copy)]
pub struct TileShadow {
    color: &'static str,
    share: f32,
    down: f32,
    blur: f32,
}

const SHADOWS: [TileShadow; 2] = [
    TileShadow {
        color: "elevation.shadow-2.0",
        share: 1.0,
        down: 2.0,
        blur: 6.0,
    },
    TileShadow {
        color: "elevation.shadow-2.1",
        share: 0.6,
        down: 10.0,
        blur: 26.0,
    },
];

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Opening {
        pub playing: Cell<bool>,
        pub moves: Cell<bool>,
        pub pace: RefCell<Pace>,
        pub moment: Cell<Option<Moment>>,
        /// When a click or a key ended it, in the animation's own ms, and how
        /// much of the cover there was then.
        pub ended: Cell<Option<(f64, f64)>>,
        pub now_ms: Cell<f64>,
        /// The icon's five colours.
        pub colors: RefCell<Vec<gdk::RGBA>>,
        /// The tile's shadows, by colour.
        pub shadows: RefCell<Vec<(gdk::RGBA, TileShadow)>>,
        pub dark: Cell<bool>,
        /// The name as a picture, and the scale it was made for.
        pub name: RefCell<Option<(gdk::Texture, i32)>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Opening {
        const NAME: &'static str = "JfOpening";
        type Type = super::Opening;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("opening");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for Opening {}

    impl WidgetImpl for Opening {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let Some(m) = self.moment.get() else { return };
            let obj = self.obj();
            let (width, height) = (obj.width() as f32, obj.height() as f32);
            let side = if obj.width() <= nav::PHONE_MAX_WIDTH as i32 {
                tokens::ICON_COMPACT
            } else {
                tokens::ICON
            };
            let whole = side + tokens::GAP + tokens::NAME_HEIGHT;
            snapshot.save();
            snapshot.translate(&graphene::Point::new(width / 2.0, height / 2.0));
            snapshot.scale(m.scale as f32, m.scale as f32);
            snapshot.save();
            snapshot.translate(&graphene::Point::new(0.0, (side - whole) / 2.0));
            self.icon(snapshot, &m, side);
            snapshot.restore();
            snapshot.translate(&graphene::Point::new(
                0.0,
                (whole - tokens::NAME_HEIGHT) / 2.0 + m.name_drop as f32,
            ));
            self.name(snapshot, m.name);
            snapshot.restore();
        }
    }

    impl Opening {
        fn color(&self, index: usize, alpha: f32) -> gdk::RGBA {
            let color = self
                .colors
                .borrow()
                .get(index)
                .copied()
                .unwrap_or(gdk::RGBA::BLACK);
            color.with_alpha(color.alpha() * alpha)
        }

        /// The icon with its glow and its shadow, its middle at the origin.
        fn icon(&self, snapshot: &gtk::Snapshot, m: &Moment, side: f32) {
            let origin = graphene::Point::zero();
            if m.glow.opacity > 0.0 {
                let radius = side * tokens::GLOW / 2.0 * m.glow.scale as f32;
                let light = |alpha: f32| self.color(0, alpha * m.glow.opacity as f32);
                snapshot.append_radial_gradient(
                    &graphene::Rect::new(-radius, -radius, 2.0 * radius, 2.0 * radius),
                    &origin,
                    radius,
                    radius,
                    0.0,
                    1.0,
                    &[
                        gsk::ColorStop::new(0.0, light(0.4)),
                        gsk::ColorStop::new(1.0, light(0.0)),
                    ],
                );
            }
            if m.tile.opacity <= 0.0 {
                return;
            }
            snapshot.save();
            snapshot.scale(m.tile.scale as f32, m.tile.scale as f32);
            snapshot.translate(&graphene::Point::new(-side / 2.0, -side / 2.0));
            snapshot.push_opacity(m.tile.opacity);
            let square = graphene::Rect::new(0.0, 0.0, side, side);
            let tile = gsk::RoundedRect::from_rect(square, side * tokens::CORNER);
            for (color, shadow) in self.shadows.borrow().iter() {
                snapshot.append_outset_shadow(&tile, color, 0.0, shadow.down, 0.0, shadow.blur);
            }
            snapshot.push_rounded_clip(&tile);
            snapshot.append_linear_gradient(
                &square,
                &origin,
                &graphene::Point::new(0.0, side),
                &[
                    gsk::ColorStop::new(0.0, self.color(0, 1.0)),
                    gsk::ColorStop::new(1.0, self.color(1, 1.0)),
                ],
            );
            let unit = side / tokens::CANVAS;
            let radius = tokens::SHINE_RADIUS * unit;
            snapshot.append_radial_gradient(
                &square,
                &graphene::Point::new(tokens::SHINE_CENTER[0] * unit, tokens::SHINE_CENTER[1] * unit),
                radius,
                radius,
                0.0,
                1.0,
                &[
                    gsk::ColorStop::new(0.0, self.color(4, 1.0)),
                    gsk::ColorStop::new(0.55, self.color(4, 0.42)),
                    gsk::ColorStop::new(1.0, self.color(4, 0.0)),
                ],
            );
            self.glyph(snapshot, m, side);
            snapshot.pop();
            snapshot.pop();
            snapshot.restore();
        }

        /// The jellyfish: the lines and the half disc, in one gradient.
        fn glyph(&self, snapshot: &gtk::Snapshot, m: &Moment, side: f32) {
            let unit = side / tokens::CANVAS;
            let square = graphene::Rect::new(0.0, 0.0, side, side);
            let ink = |snapshot: &gtk::Snapshot| {
                snapshot.append_linear_gradient(
                    &square,
                    &graphene::Point::new(0.0, tokens::LINE_GRADIENT[0] * unit),
                    &graphene::Point::new(0.0, tokens::LINE_GRADIENT[1] * unit),
                    &[
                        gsk::ColorStop::new(0.0, self.color(2, tokens::LINE_ALPHA)),
                        gsk::ColorStop::new(1.0, self.color(3, tokens::LINE_ALPHA)),
                    ],
                );
            };
            let (middle, base) = (
                tokens::ARC_CENTER[0] * unit,
                tokens::ARC_CENTER[1] * unit - m.rise as f32 * side,
            );
            let width = m.width as f32;

            let lines = gsk::PathBuilder::new();
            let mut any = false;
            for (radius, drawn) in [(tokens::ARC_INNER, m.inner), (tokens::ARC_OUTER, m.outer)] {
                if drawn <= 0.0 {
                    continue;
                }
                any = true;
                // From the top down both sides at once.
                let (across, up) = (std::f64::consts::FRAC_PI_2 * drawn).sin_cos();
                let (rx, ry) = (radius * unit * width, radius * unit);
                let (x, y) = (rx * across as f32, base - ry * up as f32);
                lines.move_to(middle - x, y);
                lines.svg_arc_to(rx, ry, 0.0, false, true, middle + x, y);
            }
            for (i, drawn) in m.tentacles.iter().enumerate() {
                if *drawn <= 0.0 {
                    continue;
                }
                any = true;
                let x = tokens::TENTACLE_X[i] * unit;
                let up = m.trails[i] as f32 * side;
                let top = tokens::TENTACLE_TOP * unit - up;
                let length = (tokens::TENTACLE_END[i] - tokens::TENTACLE_TOP) * unit;
                lines.move_to(x, top);
                lines.line_to(x, top + length * *drawn as f32);
            }
            if any {
                let stroke = gsk::Stroke::builder(tokens::STROKE * unit)
                    .line_cap(gsk::LineCap::Round)
                    .build();
                snapshot.push_stroke(&lines.to_path(), &stroke);
                ink(snapshot);
                snapshot.pop();
            }
            if m.core > 0.0 {
                let ry = tokens::CORE_RADIUS * unit * m.core as f32;
                let rx = ry * width;
                let disc = gsk::PathBuilder::new();
                disc.move_to(middle - rx, base);
                disc.svg_arc_to(rx, ry, 0.0, false, true, middle + rx, base);
                disc.close();
                snapshot.push_fill(&disc.to_path(), gsk::FillRule::Winding);
                ink(snapshot);
                snapshot.pop();
            }
        }

        /// The name, its middle at the origin.
        fn name(&self, snapshot: &gtk::Snapshot, opacity: f64) {
            if opacity <= 0.0 {
                return;
            }
            let (width, height) = (tokens::NAME_HEIGHT * NAME_SHAPE, tokens::NAME_HEIGHT);
            let Some(texture) = self.name_texture(width, height) else {
                return;
            };
            snapshot.push_opacity(opacity);
            snapshot.append_scaled_texture(
                &texture,
                gsk::ScalingFilter::Trilinear,
                &graphene::Rect::new(-width / 2.0, -height / 2.0, width, height),
            );
            snapshot.pop();
        }

        fn name_texture(&self, width: f32, height: f32) -> Option<gdk::Texture> {
            let scale = self.obj().scale_factor();
            if let Some((texture, made_for)) = &*self.name.borrow()
                && *made_for == scale
            {
                return Some(texture.clone());
            }
            let path = if self.dark.get() { NAME_DARK } else { NAME_LIGHT };
            let px = |length: f32| (length * scale as f32).ceil() as i32;
            let texture = match gdk_pixbuf::Pixbuf::from_resource_at_scale(path, px(width), px(height), true)
            {
                Ok(picture) => gdk::Texture::for_pixbuf(&picture),
                Err(e) => {
                    tracing::debug!("the name's artwork: {e}");
                    return None;
                }
            };
            *self.name.borrow_mut() = Some((texture.clone(), scale));
            Some(texture)
        }
    }
}

glib::wrapper! {
    pub struct Opening(ObjectSubclass<imp::Opening>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

thread_local! {
    static COVER: RefCell<Option<Opening>> = const { RefCell::new(None) };
}

/// The cover, for the top of the main window. It is not there until it plays.
pub fn cover() -> Opening {
    let cover: Opening = glib::Object::builder()
        .property("visible", false)
        .property("can-focus", false)
        .property("focusable", false)
        .build();
    cover.update_state(&[gtk::accessible::State::Hidden(true)]);
    // A click ends it, wherever it is, and goes no further.
    let click = gtk::GestureClick::builder().button(0).build();
    let weak = cover.downgrade();
    click.connect_pressed(move |gesture, _, _, _| {
        gesture.set_state(gtk::EventSequenceState::Claimed);
        if let Some(cover) = weak.upgrade() {
            cover.end();
        }
    });
    cover.add_controller(click);
    COVER.with(|c| *c.borrow_mut() = Some(cover.clone()));
    cover
}

/// Whether it lies over the window now.
pub fn playing() -> bool {
    COVER.with(|c| c.borrow().as_ref().is_some_and(|c| c.imp().playing.get()))
}

/// Whether it plays as the app opens: while its switch is on and anything is to
/// move at all (ADR-0056 §5).
pub fn wanted() -> bool {
    app().settings.borrow().opening_animation && style::movement() != Movement::None
}

/// Plays it once over the main window, with the settings as they are.
pub fn play() {
    if let Some(cover) = COVER.with(|c| c.borrow().clone()) {
        cover.play();
    }
}

impl Opening {
    fn play(&self) {
        let (a, imp) = (app(), self.imp());
        let dark = adw::StyleManager::default().is_dark();
        let colors = opening::palette(&a.settings.borrow().app_icon, dark);
        *imp.colors.borrow_mut() = colors
            .iter()
            .map(|c| gdk::RGBA::parse(*c).unwrap_or(gdk::RGBA::BLACK))
            .collect();
        let theme = style::colors_for(&a, dark);
        *imp.shadows.borrow_mut() = SHADOWS
            .iter()
            .filter_map(|shadow| {
                let [r, g, b, a] = theme.get(shadow.color)?.map(|v| f32::from(v) / 255.0);
                Some((gdk::RGBA::new(r, g, b, a * shadow.share), *shadow))
            })
            .collect();
        if imp.dark.replace(dark) != dark {
            imp.name.take();
        }
        imp.moves.set(style::movement().travels());
        *imp.pace.borrow_mut() = Pace::default();
        imp.ended.set(None);
        imp.now_ms.set(0.0);
        self.show_at(0.0);
        self.set_visible(true);
        self.set_can_target(true);
        if imp.playing.replace(true) {
            return;
        }
        // Any key ends it and does what it does.
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = self.downgrade();
        keys.connect_key_pressed(move |_, _, _, _| {
            if let Some(cover) = weak.upgrade() {
                cover.end();
            }
            glib::Propagation::Proceed
        });
        let window = a.window.borrow().upgrade();
        if let Some(window) = &window {
            window.add_controller(keys.clone());
        }
        let window = window.map(|w| w.downgrade());
        self.add_tick_callback(move |cover, clock| {
            if cover.step(clock.frame_time()) {
                return glib::ControlFlow::Continue;
            }
            cover.set_visible(false);
            cover.imp().playing.set(false);
            // Its picture is of no more use.
            cover.imp().name.take();
            if let Some(window) = window.as_ref().and_then(|w| w.upgrade()) {
                window.remove_controller(&keys);
            }
            crate::ui::byitself::soon();
            glib::ControlFlow::Break
        });
    }

    /// The next frame; whether there is more to come.
    fn step(&self, now_us: i64) -> bool {
        let imp = self.imp();
        let ms = imp.pace.borrow_mut().at(now_us);
        imp.now_ms.set(ms);
        self.show_at(ms)
    }

    fn show_at(&self, ms: f64) -> bool {
        let imp = self.imp();
        let mut now = opening::moment(ms, imp.moves.get());
        if let (Some(m), Some((since, cover))) = (&mut now, imp.ended.get()) {
            match opening::left(ms - since) {
                Some(left) => m.cover = cover * left,
                None => now = None,
            }
        }
        if let Some(m) = &now {
            self.set_opacity(m.cover);
        }
        if imp.moment.replace(now) != now {
            self.queue_draw();
        }
        now.is_some()
    }

    /// Fades it away from how it is now.
    fn end(&self) {
        let imp = self.imp();
        if let (Some(m), None) = (imp.moment.get(), imp.ended.get()) {
            imp.ended.set(Some((imp.now_ms.get(), m.cover)));
            imp.pace.borrow_mut().hurry();
            // What is pressed from now on is the window's.
            self.set_can_target(false);
        }
    }
}
