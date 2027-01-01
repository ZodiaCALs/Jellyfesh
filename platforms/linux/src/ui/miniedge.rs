//! Hide at the Screen's Edge (Jellyfesh Pro, ADR-0049 §2; X11 alone, where an
//! app can place its windows): dropped at the left, right or top edge of the
//! screen the mini player stays there, slides out of sight once it is let be,
//! and leaves a small tab that brings it back.
//!
//! The core says at which edge and where (`jf_core::dock_window`), and
//! `logic::miniwindow::EdgeHiding` when; this slides the window and shows the
//! tab. Out of sight the window is still there, clear and taking no clicks:
//! some window managers do not let one go all the way past the edge.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use jf_core::{WindowDock, WindowRect};
use jf_tokens::mini_window as tokens;

use crate::logic::miniwindow::{EdgeHiding, Step, on_docked, row_inset};
use crate::logic::motion::{EXIT, FLUID, Movement};
use crate::ui::i18n::tr;
use crate::ui::miniwindow::{Mini, cut_out, keep_on_a_screen, keep_place, put};
use crate::ui::state::try_app;
use crate::ui::{style, x11};

/// As good as clear. At 0 GTK draws nothing, not even over what was there.
const CLEAR: f64 = 0.002;

/// The mini player at the screen's edge.
#[derive(Default)]
pub struct AtEdge {
    rule: Cell<EdgeHiding>,
    dock: Cell<Option<WindowDock>>,
    timer: RefCell<Option<glib::SourceId>>,
    slide: RefCell<Option<adw::TimedAnimation>>,
    tab: RefCell<Option<gtk::Window>>,
    /// The displays, watched while the window is open, and each one's size.
    displays: RefCell<Option<(gio::ListModel, glib::SignalHandlerId)>>,
    sizes: RefCell<Vec<(gdk::Monitor, glib::SignalHandlerId)>>,
}

impl std::fmt::Debug for AtEdge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AtEdge").finish_non_exhaustive()
    }
}

impl AtEdge {
    /// The pointer came to the window or left it.
    pub fn pointed(&self, m: &Rc<Mini>, on: bool) {
        // Hidden, only its tab counts.
        if !self.rule.get().hidden {
            self.change(m, |rule| rule.pointed = on);
        }
    }

    pub fn menu(&self, m: &Rc<Mini>, open: bool) {
        self.change(m, |rule| rule.menu_open = open);
    }

    /// The keyboard is used in the window, or no longer.
    pub fn focused(&self, m: &Rc<Mini>, on: bool) {
        self.change(m, |rule| rule.focused = on);
    }

    /// The person moves the window or drags its edge, or let go of it.
    pub fn dragged(&self, m: &Rc<Mini>, on: bool) {
        self.change(m, |rule| rule.dragged = on);
    }

    /// The window was put down, its size changed or the displays did: at an
    /// edge that can hide it, it stays there.
    pub fn dropped(&self, m: &Rc<Mini>) {
        self.watch_displays(m);
        let hides = m.view.window().is_some_and(|w| w.hide_at_edge);
        let dock = m
            .place
            .get()
            .filter(|_| hides)
            .and_then(|place| jf_core::dock_window(place, &x11::screens(&m.window)));
        self.dock.set(dock);
        if let Some(dock) = dock
            && !self.rule.get().hidden
        {
            put(m, dock.shown);
            keep_place(m);
        }
        self.change(m, |rule| rule.docked = dock.is_some());
    }

    /// The setting, or Pro, changed.
    pub fn follow(&self, m: &Rc<Mini>) {
        let hides = m.view.window().is_some_and(|w| w.hide_at_edge);
        if hides != self.dock.get().is_some() {
            self.dropped(m);
        }
    }

    /// Shows the window at once.
    pub fn come_back(&self, m: &Rc<Mini>) {
        if self.rule.get().hidden {
            self.stop();
            self.take(Step::Show);
            self.in_sight(m, true);
            if let Some(place) = m.place.get() {
                put(m, place);
            }
            self.arm(m);
        }
    }

    pub fn close(&self) {
        self.stop();
        if let Some(tab) = self.tab.borrow_mut().take() {
            tab.destroy();
        }
        if let Some((displays, id)) = self.displays.borrow_mut().take() {
            displays.disconnect(id);
        }
        self.forget_sizes();
    }

    fn change(&self, m: &Rc<Mini>, change: impl FnOnce(&mut EdgeHiding)) {
        let mut rule = self.rule.get();
        change(&mut rule);
        if self.rule.replace(rule) != rule {
            self.arm(m);
        }
    }

    fn take(&self, step: Step) {
        let mut rule = self.rule.get();
        rule.take(step);
        self.rule.set(rule);
    }

    /// Waits as long as the rule says for the next step, from now.
    fn arm(&self, m: &Rc<Mini>) {
        if let Some(id) = self.timer.borrow_mut().take() {
            id.remove();
        }
        let Some((step, ms)) = self.rule.get().due() else {
            return;
        };
        let weak = Rc::downgrade(m);
        let id = glib::timeout_add_local_once(Duration::from_millis(u64::from(ms)), move || {
            if let Some(m) = weak.upgrade() {
                m.edge.timer.borrow_mut().take();
                m.edge.go(&m, step);
            }
        });
        *self.timer.borrow_mut() = Some(id);
    }

    fn stop(&self) {
        if let Some(id) = self.timer.borrow_mut().take() {
            id.remove();
        }
        if let Some(slide) = self.slide.borrow_mut().take() {
            slide.pause();
        }
    }

    /// Slides the window past the edge or back, or fades it while motion is
    /// reduced.
    fn go(&self, m: &Rc<Mini>, step: Step) {
        let shown = self.dock.get().map(|d| d.shown).or(m.place.get());
        let hidden = self.dock.get().map(|d| d.hidden).or(shown);
        let (Some(shown), Some(hidden)) = (shown, hidden) else {
            return;
        };
        let hide = step == Step::Hide;
        // The pointer may rest between the window and the edge, where nothing
        // says so.
        if hide
            && let (Some(dock), Some((x, y, _))) = (self.dock.get(), x11::pointer(&m.window))
            && on_docked(&dock, x, y)
        {
            self.arm(m);
            return;
        }
        self.take(step);
        if !hide {
            self.in_sight(m, true);
        }
        let movement = style::movement();
        let ms = match (movement, hide) {
            (Movement::Lively | Movement::Calm, true) => tokens::SLIDE_OUT_MS,
            (Movement::Lively | Movement::Calm, false) => tokens::SLIDE_IN_MS,
            (Movement::Fades, _) => jf_tokens::motion::DUR_1_MS,
            (Movement::None, _) => 0,
        };
        let slides = movement.travels();
        let curve = if hide { EXIT } else { FLUID };
        let weak = Rc::downgrade(m);
        let at = move |t: f64| {
            let Some(m) = weak.upgrade() else { return };
            // How much of the window is in sight.
            let seen = if hide { 1.0 - curve.ease(t) } else { curve.ease(t) };
            if slides {
                let seen = seen as f32;
                let between = WindowRect {
                    x: hidden.x + (shown.x - hidden.x) * seen,
                    y: hidden.y + (shown.y - hidden.y) * seen,
                    ..shown
                };
                x11::put(&m.window, &between, false);
            } else {
                x11::put(&m.window, &shown, false);
                m.window.set_opacity(seen.max(CLEAR));
            }
            if t >= 1.0 {
                x11::put(&m.window, if hide { &hidden } else { &shown }, false);
                if hide {
                    m.edge.in_sight(&m, false);
                }
                m.edge.arm(&m);
            }
        };
        if ms == 0 {
            at(1.0);
            return;
        }
        at(0.0);
        let slide = adw::TimedAnimation::new(&m.window, 0.0, 1.0, ms, adw::CallbackAnimationTarget::new(at));
        slide.set_easing(adw::Easing::Linear);
        slide.play();
        *self.slide.borrow_mut() = Some(slide);
    }

    /// Out of sight the window is clear, takes no clicks and draws nothing,
    /// and its tab is at the edge.
    fn in_sight(&self, m: &Rc<Mini>, on: bool) {
        if let Some(tab) = self.tab.borrow_mut().take() {
            tab.destroy();
        }
        m.window.set_opacity(if on { 1.0 } else { CLEAR });
        if on {
            if let Some(spec) = m.view.window() {
                cut_out(m, spec);
            }
        } else {
            x11::cut(&m.window, 0, 0, |_| 0);
            if let Some(dock) = self.dock.get() {
                *self.tab.borrow_mut() = Some(open_tab(m, dock.tab));
            }
        }
        if let Some(a) = try_app() {
            a.scheduler.set_extra_window(on);
        }
    }

    fn watch_displays(&self, m: &Rc<Mini>) {
        if self.displays.borrow().is_some() {
            return;
        }
        let displays = WidgetExt::display(&m.window).monitors();
        let weak = Rc::downgrade(m);
        let id = displays.connect_items_changed(move |_, _, _, _| displays_changed(&weak));
        *self.displays.borrow_mut() = Some((displays, id));
        self.watch_sizes(m);
    }

    /// A display with another resolution, or in another place beside the
    /// others, is the same one in the list.
    fn watch_sizes(&self, m: &Rc<Mini>) {
        self.forget_sizes();
        let displays = WidgetExt::display(&m.window).monitors();
        *self.sizes.borrow_mut() = (0..displays.n_items())
            .filter_map(|i| displays.item(i).and_downcast::<gdk::Monitor>())
            .map(|monitor| {
                let weak = Rc::downgrade(m);
                let id = monitor.connect_geometry_notify(move |_| displays_changed(&weak));
                (monitor, id)
            })
            .collect();
    }

    fn forget_sizes(&self) {
        for (monitor, id) in self.sizes.take() {
            monitor.disconnect(id);
        }
    }
}

/// Has the window find its place again, once GTK has the displays' sizes.
fn displays_changed(m: &Weak<Mini>) {
    let weak = m.clone();
    glib::idle_add_local_once(move || {
        if let Some(m) = weak.upgrade() {
            m.edge.watch_sizes(&m);
            keep_on_a_screen(&m);
            m.edge.dropped(&m);
        }
    });
}

/// The tab that stays at the edge: the pointer on it, or a click, brings the
/// window back.
fn open_tab(m: &Rc<Mini>, at: WindowRect) -> gtk::Window {
    let upright = at.height > at.width;
    let grip = gtk::Box::builder()
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .width_request(if upright { 3 } else { 28 })
        .height_request(if upright { 28 } else { 3 })
        .build();
    grip.add_css_class("mini-tab-grip");
    let face = gtk::Button::builder().child(&grip).focus_on_click(false).build();
    face.add_css_class("mini-tab-face");
    let name = tr("Show Mini Player");
    face.set_tooltip_text(Some(&name));
    face.update_property(&[gtk::accessible::Property::Label(&name)]);
    let weak = Rc::downgrade(m);
    face.connect_clicked(move |_| {
        if let Some(m) = weak.upgrade() {
            m.edge.stop();
            m.edge.go(&m, Step::Show);
        }
    });
    let hover = gtk::EventControllerMotion::new();
    let weak = Rc::downgrade(m);
    let enter = weak.clone();
    hover.connect_enter(move |_, _, _| {
        if let Some(m) = enter.upgrade() {
            m.edge.change(&m, |rule| rule.pointed = true);
        }
    });
    hover.connect_leave(move |_| {
        if let Some(m) = weak.upgrade()
            && m.edge.rule.get().hidden
        {
            m.edge.change(&m, |rule| rule.pointed = false);
        }
    });
    face.add_controller(hover);
    let tab = gtk::Window::builder()
        .title(&name)
        .decorated(false)
        .resizable(false)
        .default_width(at.width as i32)
        .default_height(at.height as i32)
        .child(&face)
        .build();
    face.set_size_request(at.width as i32, at.height as i32);
    tab.add_css_class("mini-tab");
    // It takes no focus from what the person works in.
    tab.connect_realize(|tab| {
        x11::leave_out_of_lists(tab);
        x11::map_without_focus(tab);
    });
    tab.set_opacity(CLEAR);
    tab.connect_map(move |tab| {
        let tab = tab.clone();
        glib::idle_add_local_once(move || {
            x11::put(&tab, &at, true);
            x11::keep_above(&tab, true);
            let round = at.width.min(at.height) / 2.0;
            x11::cut(&tab, at.width as i32, at.height as i32, |y| {
                row_inset(y as f32, at.height, round) as i32
            });
            tab.set_opacity(1.0);
        });
    });
    tab.set_visible(true);
    tab
}
