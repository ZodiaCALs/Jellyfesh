//! The Fluid backdrop on Now Playing (ADR-0039, Jellyfesh Pro): the base
//! colour and four soft glows in the artwork's colours, each a GSK radial
//! gradient where the core's formula puts it (`logic::fluid`). GTK has no
//! compositor-driven animation, so the widget redraws from its frame clock,
//! at most about 30 times a second (`logic::fluid::FRAME_MS`); building the
//! snapshot is four gradient nodes and a colour, and the GL or Vulkan
//! renderer paints them on the GPU. The tick runs only while the widget is
//! mapped (Now Playing open) and the window is not hidden or minimized, and
//! not at all under reduced motion, where the glows rest. A new song's
//! colours crossfade over dur-4.

use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};
use jf_core::FluidSpec;

use crate::logic::fluid;
use crate::logic::motion::Allowed;

/// Draws `spec`'s glows in `palette` at `t_ms` (at rest when `still`) over
/// the base colour, filling `w` × `h`.
pub fn draw(
    snapshot: &gtk::Snapshot,
    spec: &FluidSpec,
    palette: &[[u8; 4]; 4],
    w: f32,
    h: f32,
    t_ms: f64,
    still: bool,
) {
    let full = graphene::Rect::new(0.0, 0.0, w, h);
    snapshot.append_color(&rgba(palette[0]), &full);
    for glow in fluid::glows(spec, palette, w, h, t_ms, still) {
        let stops =
            fluid::stops(glow.color).map(|(offset, colour)| gsk::ColorStop::new(offset, rgba(colour)));
        let bounds = graphene::Rect::new(
            glow.x - glow.radius,
            glow.y - glow.radius,
            glow.radius * 2.0,
            glow.radius * 2.0,
        );
        let Some(visible) = bounds.intersection(&full) else {
            continue;
        };
        snapshot.append_radial_gradient(
            &visible,
            &graphene::Point::new(glow.x, glow.y),
            glow.radius,
            glow.radius,
            0.0,
            1.0,
            &stops,
        );
    }
}

/// The Flowing backdrop at rest, for the pictures in Settings.
pub fn draw_still(snapshot: &gtk::Snapshot, palette: &[[u8; 4]; 4], w: f32, h: f32) {
    draw(
        snapshot,
        &jf_core::fluid_spec(jf_core::FluidMotion::Flowing),
        palette,
        w,
        h,
        0.0,
        true,
    );
}

fn rgba([r, g, b, a]: [u8; 4]) -> gdk::RGBA {
    gdk::RGBA::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        f32::from(a) / 255.0,
    )
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct FluidView {
        pub spec: RefCell<Option<FluidSpec>>,
        /// The colours shown, and the crossfade between two palettes.
        pub from: Cell<[[u8; 4]; 4]>,
        pub to: Cell<[[u8; 4]; 4]>,
        /// When the crossfade started (frame clock µs), while it runs.
        pub fade_start: Cell<Option<i64>>,
        /// The first frame's time: the motion's zero.
        pub epoch: Cell<Option<i64>>,
        /// The frame clock's time now, and of the last frame drawn.
        pub now: Cell<i64>,
        pub last: Cell<Option<i64>>,
        pub tick: RefCell<Option<gtk::TickCallbackId>>,
        pub still: Cell<bool>,
    }

    impl std::fmt::Debug for FluidView {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("FluidView")
                .field("spec", &self.spec.borrow().as_ref().map(|s| s.motion))
                .field("still", &self.still.get())
                .field("ticking", &self.tick.borrow().is_some())
                .finish_non_exhaustive()
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for FluidView {
        const NAME: &'static str = "JfFluidView";
        type Type = super::FluidView;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for FluidView {}

    impl WidgetImpl for FluidView {
        fn map(&self) {
            self.parent_map();
            self.obj().follow_motion();
        }

        fn unmap(&self) {
            self.obj().stop();
            self.parent_unmap();
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let Some(spec) = self.spec.borrow().clone() else {
                return;
            };
            let widget = self.obj();
            let (w, h) = (widget.width() as f32, widget.height() as f32);
            if w < 1.0 || h < 1.0 {
                return;
            }
            let now = self.now.get();
            let palette = match self.fade_start.get() {
                Some(start) => {
                    let t = (now - start) as f64 / 1000.0 / f64::from(jf_tokens::motion::DUR_4_MS);
                    if t >= 1.0 {
                        self.fade_start.set(None);
                        self.from.set(self.to.get());
                        self.to.get()
                    } else {
                        fluid::mix(&self.from.get(), &self.to.get(), crate::ui::style::FLUID.ease(t))
                    }
                }
                None => self.to.get(),
            };
            let t_ms = self
                .epoch
                .get()
                .map_or(0.0, |epoch| (now - epoch) as f64 / 1000.0);
            draw(snapshot, &spec, &palette, w, h, t_ms, self.still.get());
            self.last.set(Some(now));
        }
    }
}

glib::wrapper! {
    /// The Fluid backdrop, filling its allocation.
    pub struct FluidView(ObjectSubclass<imp::FluidView>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for FluidView {
    fn default() -> Self {
        Self::new()
    }
}

impl FluidView {
    pub fn new() -> FluidView {
        let view: FluidView = glib::Object::new();
        view.set_can_target(false);
        view.set_hexpand(true);
        view.set_vexpand(true);
        view
    }

    /// How the glows move (the look's `fluid`); `None` draws nothing.
    pub fn set_spec(&self, spec: Option<FluidSpec>) {
        let imp = self.imp();
        if *imp.spec.borrow() == spec {
            return;
        }
        *imp.spec.borrow_mut() = spec;
        self.queue_draw();
    }

    /// The colours (`ThemeSnapshot::fluid` for the appearance): crossfaded
    /// over dur-4 when `animate`, else at once.
    pub fn set_palette(&self, palette: [[u8; 4]; 4], animate: bool) {
        let imp = self.imp();
        if imp.to.get() == palette {
            return;
        }
        let first = imp.last.get().is_none();
        imp.from.set(if first { palette } else { imp.to.get() });
        imp.to.set(palette);
        imp.fade_start.set((animate && !first).then(|| imp.now.get()));
        if imp.fade_start.get().is_some() && imp.tick.borrow().is_none() {
            // Under reduced motion the colours still fade, on a short tick.
            self.start();
        }
        self.queue_draw();
    }

    /// Starts or stops the motion for the motion setting now.
    pub fn follow_motion(&self) {
        let still = crate::ui::style::allowed() != Allowed::Full;
        self.imp().still.set(still);
        if still {
            self.stop();
            self.queue_draw();
        } else if self.is_mapped() {
            self.start();
        }
    }

    fn start(&self) {
        let imp = self.imp();
        if imp.tick.borrow().is_some() {
            return;
        }
        let id = self.add_tick_callback(|view, clock| {
            let imp = view.imp();
            let now = clock.frame_time();
            imp.now.set(now);
            if imp.epoch.get().is_none() {
                imp.epoch.set(Some(now));
            }
            let fading = imp.fade_start.get().is_some();
            // A hidden or minimized window draws nothing: the clock stops there.
            let shown = view
                .root()
                .and_downcast::<gtk::Window>()
                .is_none_or(|w| w.is_visible() && !w.is_suspended());
            if shown && (fading || (!imp.still.get() && fluid::due(imp.last.get(), now))) {
                view.queue_draw();
            }
            if imp.still.get() && !fading {
                // Still and settled: no more frames until something changes.
                imp.tick.borrow_mut().take();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        *imp.tick.borrow_mut() = Some(id);
    }

    fn stop(&self) {
        if let Some(id) = self.imp().tick.borrow_mut().take() {
            id.remove();
        }
    }
}
