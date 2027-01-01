//! The mini player (ADR-0026 §4, ADR-0049; docs/ui.md, "The mini player"): a
//! small window of its own with the cover, the title and the artist (or the
//! line being sung), previous, play and next, and the song's progress. It
//! opens with the player bar's mini player button or Open Mini Player
//! (Ctrl+M) and closes from its own button. The cover brings back the main
//! window; the rest of it moves the window, and its edge changes its size.
//!
//! The window is as the core lays it out for the person's layout, shape and
//! size (`LookSnapshot::mini_window`); `widgets::miniview` draws it, and
//! `logic::miniwindow` has the rules. A secondary click, a long press or the
//! menu key opens its menu, which has the same settings as Settings ›
//! Appearance › Mini Player.
//!
//! X11 lets the app place the window (`ui::x11`): it opens where it was, stays
//! above other windows with Keep on Top, can be dragged by every edge, and
//! hides at the screen's edge (`ui::miniedge`). Wayland does not: there it is
//! a normal window whose right and bottom edges can be dragged, and Keep on
//! Top…, beside Close and in its menu, opens the desktop's window menu, where
//! Always on Top may be offered (docs/ui.md, "Allowed differences"). A desktop
//! without such a menu has neither (`logic::miniwindow::on_top`).
//!
//! With Open When the Window Is Closed, closing the main window while
//! music plays hides it and leaves the mini player (`window.rs`); closing
//! the mini player then quits.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use jf_core::{Command, MiniPlayerLayout, MiniPlayerShape, MiniPlayerSize, MiniWindow, WindowRect};

use crate::logic::format;
use crate::logic::miniwindow::{Edge, OnTop, on_top, row_inset, still_there};
use crate::ui::convert;
use crate::ui::i18n::tr;
use crate::ui::lyricsbar::{LyricsBarView, Mode};
use crate::ui::miniedge::AtEdge;
use crate::ui::state::{Change, app, try_app};
use crate::ui::widgets::art::Art;
use crate::ui::widgets::buttons::{self, Circle};
use crate::ui::widgets::miniview::{MiniView, Parts};
use crate::ui::widgets::motion::{MotionBin, grow_where_it_stands};
use crate::ui::widgets::playpause::PlayPause;
use crate::ui::widgets::progressline::ProgressLine;
use crate::ui::{keys, window, x11};

/// How long the window's size has to stay as it is before it counts as let go
/// where the desktop changes it (Wayland says nothing of the kind).
const SETTLED: Duration = Duration::from_millis(250);
/// How often the app looks whether the button that moves the window is up.
const WATCH: Duration = Duration::from_millis(60);
/// How often, and how many times, the app looks whether the pointer is back on
/// the window once its menu is gone.
const MENU_WATCH: (Duration, u32) = (Duration::from_millis(30), 10);
/// How far above the pointer the menu begins where its first choice needs the
/// pointer to stay on the window (`open_menu`): that choice is beside it then.
const MENU_ABOVE: i32 = 22;

/// The window's edge being dragged, and where that began.
#[derive(Clone, Copy)]
struct Resize {
    edge: Edge,
    from: WindowRect,
    pointer: (f32, f32),
}

pub struct Mini {
    pub window: gtk::Window,
    pub view: MiniView,
    /// The sizes of the text and the corners.
    sizes: gtk::CssProvider,
    art: Art,
    play_glyph: PlayPause,
    /// Where the window is, on X11.
    pub place: Cell<Option<WindowRect>>,
    resize: Cell<Option<Resize>>,
    /// Hide at the Screen's Edge.
    pub edge: AtEdge,
    menu_open: Cell<bool>,
    pointed: Cell<bool>,
    settling: RefCell<Option<glib::SourceId>>,
    /// The presses the window listens for.
    presses: RefCell<Vec<gtk::EventController>>,
    /// Told when a compositor comes or goes: without one the window is cut to
    /// its outline.
    composited: RefCell<Option<glib::SignalHandlerId>>,
    /// Kept for as long as the window.
    _bar: Rc<LyricsBarView>,
}

impl std::fmt::Debug for Mini {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mini").finish_non_exhaustive()
    }
}

thread_local! {
    static MINI: RefCell<Option<Rc<Mini>>> = const { RefCell::new(None) };
}

fn mini() -> Option<Rc<Mini>> {
    MINI.with(|m| m.borrow().clone())
}

/// Whether the mini player is open.
pub fn shown() -> bool {
    mini().is_some()
}

/// Open Mini Player, or closes it when it is open.
pub fn toggle() {
    if shown() { close() } else { open() }
}

fn label(class: &str) -> gtk::Label {
    let l = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .single_line_mode(true)
        // A press on the words moves the window.
        .can_target(false)
        .build();
    l.add_css_class(class);
    l
}

/// The window the settings ask for now.
fn asked() -> MiniWindow {
    app().look.borrow().mini_window
}

pub fn open() {
    if let Some(m) = mini() {
        m.edge.come_back(&m);
        m.window.present();
        return;
    }
    let spec = asked();
    let window = gtk::Window::builder()
        .title(tr("Mini Player"))
        .decorated(false)
        .default_width(spec.width as i32)
        .default_height(spec.height as i32)
        .build();
    window.add_css_class("mini-window");
    // Previous and Next are the app's actions. The window is none of the
    // application's own, or it would keep it running once the main window
    // has closed.
    if let Some(application) = gio::Application::default() {
        window.insert_action_group("app", Some(&application));
    }

    // The cover, which brings back the main window, and the lines.
    let art = Art::new(spec.cover.ceil() as i32, 0.0);
    let cover = gtk::Button::builder()
        .child(&art)
        .overflow(gtk::Overflow::Hidden)
        .tooltip_text(tr("Open Jellyfesh"))
        .build();
    cover.add_css_class("mini-cover");
    cover.update_property(&[gtk::accessible::Property::Label(&tr("Open Jellyfesh"))]);
    cover.connect_clicked(|_| window::present());
    let title = label("mini-window-title");
    let artist = label("mini-window-artist");
    let bar = LyricsBarView::new(Mode::Mini);
    bar.root.set_can_target(false);

    // Previous, play and next.
    let previous = buttons::icon(Circle::Heart, "previous", &tr("Previous"));
    previous.set_action_name(Some("app.previous"));
    let next = buttons::icon(Circle::Heart, "next", &tr("Next"));
    next.set_action_name(Some("app.next"));
    let play_glyph = PlayPause::new(18);
    let play = buttons::icon_with(Circle::Heart, &play_glyph, &tr("Play"));
    play.add_css_class("mini-window-play");
    play.connect_clicked(|_| {
        app().send(Command::TogglePlayPause);
    });
    let pin = buttons::icon(Circle::Small, "pin", &tr("Keep on Top…"));
    pin.set_visible(false);
    // The desktop's window menu needs the press that asks for it: a finger's
    // while it is down, a mouse button's once that is up again, or KDE would
    // close its menu with it.
    let pressed: Rc<RefCell<Option<gdk::Event>>> = Rc::default();
    let press = gtk::GestureClick::new();
    let down = pressed.clone();
    press.connect_pressed(move |gesture, _, _, _| {
        let event = gesture.current_event();
        let finger = event
            .as_ref()
            .is_some_and(|e| e.event_type() == gdk::EventType::TouchBegin);
        if !finger {
            *down.borrow_mut() = event;
        } else if let (Some(toplevel), Some(event)) = (toplevel_of(gesture), event) {
            toplevel.show_window_menu(event);
            gesture.reset();
        }
    });
    pin.add_controller(press.clone());
    pin.connect_clicked(move |_| {
        if let (Some(toplevel), Some(event)) = (toplevel_of(&press), pressed.take()) {
            toplevel.show_window_menu(event);
        }
        // The desktop's menu takes the pointer, and the gesture hears of no
        // release: it would miss the next press.
        press.reset();
    });
    let close_button = buttons::icon(Circle::Small, "close", &tr("Close Mini Player"));
    close_button.connect_clicked(|_| close());
    for button in [&previous, &play, &next, &pin, &close_button] {
        // As large as the core has them (`widgets::miniview`).
        button.add_css_class("mini-button");
        button.set_halign(gtk::Align::Fill);
        button.set_valign(gtk::Align::Fill);
    }
    for button in [&previous, &next] {
        button.add_css_class("prominent");
    }
    let progress = ProgressLine::new(0.0);
    let view = MiniView::new(
        Parts {
            cover,
            title: title.clone(),
            second: artist.clone(),
            sung: bar.root.clone().upcast(),
            previous,
            play: play.clone(),
            next,
            pin,
            close: close_button,
            progress: progress.clone(),
        },
        spec,
    );
    view.update_property(&[gtk::accessible::Property::Label(&tr("Mini Player"))]);
    let singing = view.downgrade();
    bar.connect_showing(move |showing| {
        if let Some(view) = singing.upgrade() {
            view.set_singing(showing);
        }
    });
    let bin = MotionBin::new(&view);
    window.set_child(Some(&bin));

    let sizes = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &WidgetExt::display(&window),
        &sizes,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
    );
    let m = Rc::new(Mini {
        window: window.clone(),
        view: view.clone(),
        sizes,
        art: art.clone(),
        play_glyph: play_glyph.clone(),
        place: Cell::new(None),
        resize: Cell::new(None),
        edge: AtEdge::default(),
        menu_open: Cell::new(false),
        pointed: Cell::new(false),
        settling: RefCell::new(None),
        presses: RefCell::new(Vec::new()),
        composited: RefCell::new(None),
        _bar: bar,
    });
    let weak = Rc::downgrade(&m);
    let id = WidgetExt::display(&window).connect_composited_notify(move |_| {
        if let Some(m) = weak.upgrade()
            && let Some(spec) = m.view.window()
        {
            cut_out(&m, spec);
        }
    });
    *m.composited.borrow_mut() = Some(id);
    MINI.with(|slot| *slot.borrow_mut() = Some(m.clone()));
    lay_out(&m, spec);

    // Closed by the window manager: the same as Close.
    window.connect_close_request(|_| {
        close();
        glib::Propagation::Stop
    });
    // While it shows, the clock keeps time for it even with the main
    // window hidden or minimised.
    let opened = Rc::downgrade(&m);
    window.connect_map(move |w| {
        if let Some(a) = try_app() {
            a.scheduler.set_extra_window(true);
        }
        // Out of sight until it is in its place.
        let placed = x11::places_windows(w);
        if placed {
            w.set_opacity(0.0);
        }
        if let Some(surface) = w.surface() {
            // What the desktop can do comes later (`window_menu`).
            let opened = opened.clone();
            surface.connect_notify_local(Some("capabilities"), move |_, _| {
                if let Some(m) = opened.upgrade() {
                    apply_keep_on_top(&m);
                }
            });
        }
        let opened = opened.clone();
        glib::idle_add_local_once(move || {
            if let Some(m) = opened.upgrade() {
                put_where_it_was(&m);
                apply_keep_on_top(&m);
                m.window.set_opacity(1.0);
                grow_where_it_stands(&m.window);
            }
        });
    });
    window.connect_unmap(|_| {
        if let Some(a) = try_app() {
            a.scheduler.set_extra_window(false);
        }
    });

    let update = {
        let (title, artist, art, play, play_glyph) = (
            title.downgrade(),
            artist.downgrade(),
            art.downgrade(),
            play.downgrade(),
            play_glyph.downgrade(),
        );
        move || {
            let (Some(title), Some(artist), Some(art), Some(play), Some(play_glyph)) = (
                title.upgrade(),
                artist.upgrade(),
                art.upgrade(),
                play.upgrade(),
                play_glyph.upgrade(),
            ) else {
                return;
            };
            let a = app();
            let now = a.now.borrow().clone();
            let (name, second, artwork, any) = match (a.remote_view(), now) {
                (Some(view), _) => {
                    let (name, playing_on) = convert::remote_lines(&view);
                    (name, playing_on, convert::art_of(view.artwork.as_ref()), true)
                }
                (None, Some(np)) => (
                    np.title.clone(),
                    np.artist.clone().unwrap_or_else(convert::unknown_artist),
                    convert::art_of(np.artwork.as_ref()),
                    true,
                ),
                (None, None) => (tr("Nothing Playing"), String::new(), None, false),
            };
            // One line has both names.
            let one = a.look.borrow().mini_window.lines == jf_core::MiniWindowLines::One;
            title.set_label(&if one {
                format::dot_join([Some(name.as_str()), Some(second.as_str())])
            } else {
                name
            });
            artist.set_label(&second);
            art.set_art(artwork);
            if any {
                title.remove_css_class("quiet");
            } else {
                title.add_css_class("quiet");
            }
            let playing = a.is_playing();
            play_glyph.set_playing(playing);
            let name = if playing { tr("Pause") } else { tr("Play") };
            play.set_sensitive(any || a.queue.borrow().current.is_some());
            play.set_tooltip_text(Some(&name));
            play.update_property(&[gtk::accessible::Property::Label(&name)]);
        }
    };
    update();
    let a = app();
    let weak = Rc::downgrade(&m);
    a.listen_for(&window, move |change| {
        let Some(m) = weak.upgrade() else { return };
        match change {
            Change::NowPlaying | Change::Playback | Change::Queue | Change::Remote => update(),
            Change::Settings => apply_keep_on_top(&m),
            Change::Look => {
                update();
                follow_the_look(&m);
            }
            Change::Theme => m.view.queue_draw(),
            _ => {}
        }
    });
    a.scheduler.add(
        &progress,
        |line, pos, _running| line.set_position(pos, app().duration_us()),
        |line, pos| line.next_change(pos),
    );
    follow_the_pointer(&m);
    follow_the_keyboard(&m);
    set_action_state(true);
    window.present();
}

/// The toplevel whose content a gesture is on.
fn toplevel_of(gesture: &impl IsA<gtk::EventController>) -> Option<gdk::Toplevel> {
    gesture
        .widget()
        .and_then(|w| w.native())
        .and_then(|n| n.surface())
        .and_downcast::<gdk::Toplevel>()
}

/// Gives every part its size and the window its outline.
fn lay_out(m: &Mini, spec: MiniWindow) {
    let px = |size: f32| size * spec.text_scale;
    m.sizes.load_from_string(&format!(
        "window.mini-window .mini-window-title {{ font-size: {}px; }}\n\
         window.mini-window .mini-window-artist {{ font-size: {}px; }}\n\
         window.mini-window .lyrics-bar-text {{ font-size: {}px; }}\n\
         window.mini-window button.mini-cover {{ border-radius: {}px; }}\n",
        px(spec.title),
        px(spec.second),
        px(spec.lyric),
        spec.cover_corner,
    ));
    // A glyph fills 18 of its box's 24 units.
    let glyph = |size: f32| (size * 24.0 / 18.0).round() as i32;
    m.play_glyph.set_pixel_size(glyph(spec.glyph));
    m.view
        .set_glyphs(glyph(spec.glyph), glyph((spec.close * 0.45).round()));
    m.art.set_size(spec.cover.ceil() as i32);
    m.view.set_window(spec);
    cut_out(m, spec);
}

/// The window is its outline alone: what is beyond the corners takes no
/// clicks.
pub fn cut_out(m: &Mini, spec: MiniWindow) {
    x11::cut(&m.window, spec.width as i32, spec.height as i32, |y| {
        row_inset(y as f32, spec.height, spec.corner) as i32
    });
}

/// The look has another window: another layout, shape, size or text size.
fn follow_the_look(m: &Rc<Mini>) {
    let spec = asked();
    let was = m.view.window();
    if m.resize.get().is_some() || was == Some(spec) {
        m.edge.follow(m);
        return;
    }
    lay_out(m, spec);
    let resized = was.is_none_or(|w| (w.width, w.height) != (spec.width, spec.height));
    if resized {
        m.edge.come_back(m);
        match m.place.get() {
            Some(place) => {
                let screens = x11::screens(&m.window);
                put(
                    m,
                    jf_core::resized_window(place, spec.width, spec.height, &screens),
                );
                keep_place(m);
            }
            None => m.window.set_default_size(spec.width as i32, spec.height as i32),
        }
    }
    m.edge.follow(m);
}

/// Puts the window at `rect` (X11).
pub fn put(m: &Rc<Mini>, rect: WindowRect) {
    m.place.set(Some(rect));
    x11::put(&m.window, &rect, true);
    // The window manager still has the smallest size of the layout before:
    // asked again once GTK has told it the new one, it gives the window its
    // size.
    let weak = Rc::downgrade(m);
    let tries = Cell::new(0);
    glib::timeout_add_local(WATCH, move || {
        let Some(m) = weak.upgrade().filter(|m| m.place.get() == Some(rect)) else {
            return glib::ControlFlow::Break;
        };
        let done = x11::place(&m.window)
            .is_some_and(|is| (is.width - rect.width).abs() + (is.height - rect.height).abs() < 1.0);
        tries.set(tries.get() + 1);
        if done || tries.get() > 5 {
            return glib::ControlFlow::Break;
        }
        x11::put(&m.window, &rect, true);
        glib::ControlFlow::Continue
    });
}

/// Where the window opened last, kept beside the library: a place belongs to
/// this computer's displays, not to the settings.
fn place_file() -> Option<std::path::PathBuf> {
    jf_core::paths::default_data_dir().map(|d| d.join("mini-player-place"))
}

fn kept_place() -> Option<(f32, f32)> {
    let kept = std::fs::read_to_string(place_file()?).ok()?;
    let mut numbers = kept.split_whitespace().map(str::parse::<f32>);
    match (numbers.next(), numbers.next()) {
        (Some(Ok(x)), Some(Ok(y))) if x.is_finite() && y.is_finite() => Some((x, y)),
        _ => None,
    }
}

/// Remembers where the window is.
pub fn keep_place(m: &Mini) {
    let (Some(file), Some(place)) = (place_file(), m.place.get()) else {
        return;
    };
    if let Err(e) = std::fs::write(&file, format!("{} {}\n", place.x, place.y)) {
        tracing::warn!("cannot keep the mini player's place: {e}");
    }
}

/// Where it was the last time, all of it on a screen, or in the top corner at
/// the end the first time and when that place is on no screen any more.
fn put_where_it_was(m: &Rc<Mini>) {
    if !x11::places_windows(&m.window) {
        return;
    }
    let spec = asked();
    let screens = x11::screens(&m.window);
    let was = kept_place()
        .map(|(x, y)| WindowRect::new(x, y, spec.width, spec.height))
        .filter(|was| still_there(was, &screens));
    let place = match (was, screens.first()) {
        (Some(was), _) => jf_core::resized_window(was, spec.width, spec.height, &screens),
        (None, Some(screen)) => jf_core::first_window_place(spec.width, spec.height, screen),
        (None, None) => return,
    };
    put(m, place);
    cut_out(m, spec);
    m.edge.dropped(m);
}

/// The displays changed: a window on one that is gone goes to where it opens
/// the first time.
pub fn keep_on_a_screen(m: &Rc<Mini>) {
    let screens = x11::screens(&m.window);
    if let (Some(place), Some(screen)) = (m.place.get(), screens.first())
        && !still_there(&place, &screens)
    {
        put(m, jf_core::first_window_place(place.width, place.height, screen));
        keep_place(m);
    }
}

/// The pointer on the window: it shows Close and, over a cover, the lines and
/// the buttons; it moves the window, drags its edge, opens the main window
/// and the menu.
fn follow_the_pointer(m: &Rc<Mini>) {
    let on_x11 = x11::places_windows(&m.window);
    let edge_at = move |m: &Mini, x: f64, y: f64| {
        let spec = m.view.window()?;
        Edge::at(x as f32, y as f32, spec.width, spec.height, spec.corner)
            .filter(|e| on_x11 || e.keeps_the_origin())
    };
    let hover = gtk::EventControllerMotion::new();
    let weak = Rc::downgrade(m);
    let enter = weak.clone();
    hover.connect_enter(move |_, _, _| {
        if let Some(m) = enter.upgrade() {
            point(&m, true);
        }
    });
    let motion = weak.clone();
    hover.connect_motion(move |_, x, y| {
        if let Some(m) = motion.upgrade() {
            let cursor = edge_at(&m, x, y).map(Edge::cursor);
            m.view.set_cursor_from_name(cursor);
            point(&m, true);
        }
    });
    let leave = weak.clone();
    hover.connect_leave(move |_| {
        if let Some(m) = leave.upgrade() {
            point(&m, false);
        }
    });
    m.view.add_controller(hover);

    // The edge, ahead of what is under it.
    let drag = gtk::GestureDrag::new();
    drag.set_propagation_phase(gtk::PropagationPhase::Capture);
    let begin = weak.clone();
    drag.connect_drag_begin(move |drag, x, y| {
        let Some(m) = begin.upgrade() else { return };
        let Some(edge) = edge_at(&m, x, y) else {
            drag.set_state(gtk::EventSequenceState::Denied);
            return;
        };
        drag.set_state(gtk::EventSequenceState::Claimed);
        match (x11::place(&m.window), x11::pointer(&m.window)) {
            (Some(from), Some((px, py, _))) => {
                m.edge.come_back(&m);
                m.edge.dragged(&m, true);
                m.resize.set(Some(Resize {
                    edge,
                    from,
                    pointer: (px, py),
                }));
            }
            // The desktop changes the size; `settle` follows it.
            _ => {
                if let (Some(toplevel), Some(event)) = (toplevel_of(drag), drag.current_event()) {
                    let side = match (edge.across, edge.down) {
                        (1, 1) => gdk::SurfaceEdge::SouthEast,
                        (1, _) => gdk::SurfaceEdge::East,
                        _ => gdk::SurfaceEdge::South,
                    };
                    toplevel.begin_resize(side, event.device().as_ref(), 1, x, y, event.time());
                    forget_press(&m);
                }
            }
        }
    });
    let update = weak.clone();
    drag.connect_drag_update(move |_, _, _| {
        if let Some(m) = update.upgrade() {
            drag_edge(&m);
        }
    });
    let end = weak.clone();
    drag.connect_drag_end(move |_, _, _| {
        let Some(m) = end.upgrade() else { return };
        drag_edge(&m);
        if m.resize.take().is_some() {
            keep_size(&m);
            keep_place(&m);
            m.edge.dragged(&m, false);
            m.edge.dropped(&m);
        }
    });
    m.view.add_controller(drag.clone());

    // Anywhere else a press that moves takes the window with it.
    let mover = gtk::GestureDrag::new();
    let weak_move = weak.clone();
    mover.connect_drag_update(move |mover, dx, dy| {
        let Some(m) = weak_move.upgrade() else { return };
        if !m.view.drag_check_threshold(0, 0, dx as i32, dy as i32) {
            return;
        }
        let (Some(toplevel), Some(event), Some((x, y))) =
            (toplevel_of(mover), mover.current_event(), mover.start_point())
        else {
            return;
        };
        let Some(device) = event.device() else { return };
        m.edge.dragged(&m, true);
        toplevel.begin_move(&device, 1, x, y, event.time());
        forget_press(&m);
        watch_move(&m);
    });
    m.view.add_controller(mover.clone());

    // A double click on the cover alone.
    let click = gtk::GestureClick::builder().button(gdk::BUTTON_PRIMARY).build();
    let weak_click = weak.clone();
    click.connect_pressed(move |_, presses, _, _| {
        let over_cover = weak_click
            .upgrade()
            .and_then(|m| m.view.window())
            .is_some_and(|w| w.layout == MiniPlayerLayout::Cover);
        if presses == 2 && over_cover {
            window::present();
        }
    });
    m.view.add_controller(click.clone());

    let secondary = gtk::GestureClick::builder()
        .button(gdk::BUTTON_SECONDARY)
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let weak_menu = weak.clone();
    secondary.connect_released(move |click, _, x, y| {
        click.set_state(gtk::EventSequenceState::Claimed);
        if let Some(m) = weak_menu.upgrade() {
            open_menu(&m, x, y, click.current_event());
        }
    });
    m.view.add_controller(secondary.clone());
    let press = gtk::GestureLongPress::builder().touch_only(true).build();
    let weak_press = weak.clone();
    press.connect_pressed(move |press, x, y| {
        if let Some(m) = weak_press.upgrade() {
            open_menu(&m, x, y, press.last_event(press.current_sequence().as_ref()));
        }
    });
    m.view.add_controller(press.clone());
    *m.presses.borrow_mut() = vec![
        drag.upcast(),
        mover.upcast(),
        click.upcast(),
        secondary.upcast(),
        press.upcast(),
    ];

    // Where the desktop changes the size, the window takes the nearest one its
    // layout can have once the person lets go.
    if !on_x11 {
        let settle = move |_: &gtk::Window| {
            if let Some(m) = weak.upgrade() {
                settle(&m);
            }
        };
        m.window.connect_default_width_notify(settle.clone());
        m.window.connect_default_height_notify(settle);
    }
}

/// The window manager took the press: its button comes up unheard, so every
/// gesture forgets it, or none would hear the next one.
fn forget_press(m: &Mini) {
    let presses = m.presses.borrow().clone();
    for press in presses {
        press.reset();
    }
}

/// The pointer came to the window or left it.
fn point(m: &Rc<Mini>, on: bool) {
    if m.pointed.replace(on) != on {
        show_controls(m);
        m.edge.pointed(m, on);
    }
}

/// Close, and over a cover the lines and the buttons, show while the window
/// is pointed at, its menu is open or the keyboard is used in it.
fn show_controls(m: &Mini) {
    m.view
        .show_controls(m.pointed.get() || m.menu_open.get() || keyboard_in(m));
}

fn keyboard_in(m: &Mini) -> bool {
    m.window.is_active() && m.window.gets_focus_visible()
}

/// The keyboard: the music's shortcut keys, Tab through the buttons, and the
/// menu key.
fn follow_the_keyboard(m: &Rc<Mini>) {
    keys::attach(&m.window, keys::Reach::Music);
    let weak = Rc::downgrade(m);
    let changed = move |_: &gtk::Window| {
        if let Some(m) = weak.upgrade() {
            show_controls(&m);
            m.edge.focused(&m, keyboard_in(&m));
        }
    };
    m.window.connect_is_active_notify(changed.clone());
    m.window.connect_focus_visible_notify(changed);
    let menu_key = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(m);
    menu_key.connect_key_pressed(move |_, key, _, modifiers| {
        let menu = key == gdk::Key::Menu
            || (key == gdk::Key::F10 && modifiers.contains(gdk::ModifierType::SHIFT_MASK));
        match weak.upgrade() {
            Some(m) if menu => {
                let (width, height) = (m.view.width(), m.view.height());
                open_menu(&m, f64::from(width) / 2.0, f64::from(height) / 2.0, None);
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    m.window.add_controller(menu_key);
}

/// The window as large as the pointer that drags its edge asks for, or the
/// nearest size its layout can have.
fn drag_edge(m: &Rc<Mini>) {
    let (Some(resize), Some(spec), Some((x, y, _))) =
        (m.resize.get(), m.view.window(), x11::pointer(&m.window))
    else {
        return;
    };
    let (dx, dy) = (x - resize.pointer.0, y - resize.pointer.1);
    let (width, height) = resize.edge.size(&resize.from, dx, dy, spec.limits.square);
    let sized = spec.sized(width, height);
    if (sized.width, sized.height) != (spec.width, spec.height) {
        lay_out(m, sized);
        put(m, resize.edge.frame(&resize.from, sized.width, sized.height));
    }
}

/// Saves the size the window was dragged to, which Size then shows as Custom.
fn keep_size(m: &Mini) {
    let Some(spec) = m.view.window() else { return };
    let now = asked();
    // A press on the edge that moved nothing changes nothing.
    if (spec.width, spec.height) == (now.width, now.height) {
        return;
    }
    app().update_settings(|s| {
        let mini = &mut s.mini_player;
        mini.size = MiniPlayerSize::Custom;
        (mini.width, mini.height) = (spec.width as u32, spec.height as u32);
    });
}

/// After the desktop changed the window's size: the parts follow at once, and
/// once it rests the window takes the size they have.
fn settle(m: &Rc<Mini>) {
    let Some(spec) = m.view.window() else { return };
    let (width, height) = m.window.default_size();
    let sized = spec.sized(width as f32, height as f32);
    if (sized.width, sized.height) == (spec.width, spec.height) && (width, height) == rounded(&spec) {
        return;
    }
    lay_out(m, sized);
    if let Some(id) = m.settling.borrow_mut().take() {
        id.remove();
    }
    let weak = Rc::downgrade(m);
    let id = glib::timeout_add_local_once(SETTLED, move || {
        let Some(m) = weak.upgrade() else { return };
        m.settling.borrow_mut().take();
        if let Some(spec) = m.view.window() {
            let (width, height) = rounded(&spec);
            m.window.set_default_size(width, height);
            keep_size(&m);
        }
    });
    *m.settling.borrow_mut() = Some(id);
}

fn rounded(spec: &MiniWindow) -> (i32, i32) {
    (spec.width.round() as i32, spec.height.round() as i32)
}

/// Waits for the button that moves the window to come up: the window manager
/// has the pointer meanwhile and says nothing.
fn watch_move(m: &Rc<Mini>) {
    if !x11::places_windows(&m.window) {
        m.edge.dragged(m, false);
        return;
    }
    let weak = Rc::downgrade(m);
    glib::timeout_add_local(WATCH, move || {
        let Some(m) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if x11::pointer(&m.window).is_some_and(|(_, _, down)| down) {
            return glib::ControlFlow::Continue;
        }
        if let Some(place) = x11::place(&m.window) {
            m.place.set(Some(place));
            keep_place(&m);
        }
        m.edge.dragged(&m, false);
        m.edge.dropped(&m);
        glib::ControlFlow::Break
    });
}

/// The window's menu: the settings of Settings › Appearance › Mini Player,
/// Open Jellyfesh and Close Mini Player. `press` is what asked for it, none
/// from the keyboard.
fn open_menu(m: &Rc<Mini>, x: f64, y: f64, press: Option<gdk::Event>) {
    let top = keeps_on_top(m);
    let actions = menu_actions(top);
    if top == OnTop::Desktop {
        // The desktop needs the press that asks for its menu.
        let ask = gio::SimpleAction::new("desktop-menu", None);
        ask.set_enabled(press.is_some());
        let weak = Rc::downgrade(m);
        ask.connect_activate(move |_, _| {
            if let (Some(m), Some(press)) = (weak.upgrade(), press.clone()) {
                ask_the_desktop(&m, press);
            }
        });
        actions.add_action(&ask);
    }
    m.window.insert_action_group("mini", Some(&actions));
    let menu = gtk::PopoverMenu::from_model(Some(&menu_model(top)));
    crate::ui::popups::grows(&menu);
    menu.set_parent(&m.view);
    if top == OnTop::Desktop {
        menu.set_offset(0, -MENU_ABOVE);
    }
    menu.set_has_arrow(false);
    menu.set_halign(gtk::Align::Start);
    menu.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    let weak = Rc::downgrade(m);
    menu.connect_closed(move |menu| {
        if let Some(m) = weak.upgrade() {
            m.menu_open.set(false);
            show_controls(&m);
            m.edge.menu(&m, false);
        }
        let menu = menu.clone();
        glib::idle_add_local_once(move || menu.unparent());
    });
    m.menu_open.set(true);
    show_controls(m);
    m.edge.menu(m, true);
    menu.popup();
}

/// The layouts, shapes and sizes, by the names their settings have in the
/// menu's actions, and the words for them.
pub fn layouts() -> [(MiniPlayerLayout, &'static str, String); 3] {
    use crate::ui::i18n::trc;
    [
        (MiniPlayerLayout::Card, "card", trc("mini player", "Card")),
        (MiniPlayerLayout::Cover, "cover", trc("mini player", "Cover")),
        (MiniPlayerLayout::Bar, "bar", trc("mini player", "Bar")),
    ]
}

pub fn shapes() -> [(MiniPlayerShape, &'static str, String); 3] {
    [
        (MiniPlayerShape::Rounded, "rounded", tr("Rounded")),
        (MiniPlayerShape::Square, "square", tr("Square")),
        (MiniPlayerShape::Capsule, "capsule", tr("Capsule")),
    ]
}

/// Small, Medium and Large, and Custom, which is offered once the window was
/// dragged to a size of its own.
pub fn sizes() -> [(MiniPlayerSize, &'static str, String); 4] {
    use crate::ui::i18n::trc;
    [
        (MiniPlayerSize::Small, "small", tr("Small")),
        (MiniPlayerSize::Medium, "medium", tr("Medium")),
        (MiniPlayerSize::Large, "large", tr("Large")),
        (MiniPlayerSize::Custom, "custom", trc("mini player", "Custom")),
    ]
}

fn menu_model(top: OnTop) -> gio::Menu {
    let set = app().settings.borrow().mini_player;
    let choices = |action: &str, items: Vec<(&'static str, String)>| {
        let menu = gio::Menu::new();
        for (id, name) in items {
            let item = gio::MenuItem::new(Some(&name), None);
            item.set_action_and_target_value(Some(action), Some(&id.to_variant()));
            menu.append_item(&item);
        }
        menu
    };
    let looks = gio::Menu::new();
    looks.append_submenu(
        Some(&tr("Layout")),
        &choices(
            "mini.layout",
            layouts().into_iter().map(|(_, id, name)| (id, name)).collect(),
        ),
    );
    looks.append_submenu(
        Some(&tr("Shape")),
        &choices(
            "mini.shape",
            shapes().into_iter().map(|(_, id, name)| (id, name)).collect(),
        ),
    );
    let custom = set.size == MiniPlayerSize::Custom;
    looks.append_submenu(
        Some(&crate::ui::i18n::trc("mini player", "Size")),
        &choices(
            "mini.size",
            sizes()
                .into_iter()
                .filter(|(size, ..)| custom || *size != MiniPlayerSize::Custom)
                .map(|(_, id, name)| (id, name))
                .collect(),
        ),
    );
    let ways = gio::Menu::new();
    if top == OnTop::App {
        ways.append(Some(&tr("Keep on Top")), Some("mini.keep-on-top"));
    }
    ways.append(Some(&tr("Show Lyrics Line")), Some("mini.lyrics-line"));
    if top == OnTop::App {
        ways.append(Some(&tr("Hide at the Screen’s Edge")), Some("mini.hide-at-edge"));
    }
    let end = gio::Menu::new();
    end.append(Some(&tr("Open Jellyfesh")), Some("mini.open"));
    end.append(Some(&tr("Close Mini Player")), Some("mini.close"));
    let menu = gio::Menu::new();
    if top == OnTop::Desktop {
        // First, beside the pointer: GNOME opens its menu only while that is on
        // the window, and most of this one lies outside it.
        let ask = gio::Menu::new();
        ask.append(Some(&tr("Keep on Top…")), Some("mini.desktop-menu"));
        menu.append_section(None, &ask);
    }
    for section in [looks, ways, end] {
        menu.append_section(None, &section);
    }
    menu
}

fn menu_actions(top: OnTop) -> gio::SimpleActionGroup {
    let on_x11 = top == OnTop::App;
    let set = app().settings.borrow().mini_player;
    let pro = app().pro.borrow().active;
    let group = gio::SimpleActionGroup::new();
    let choice = |name: &str, now: Option<&'static str>| {
        let action = gio::SimpleAction::new_stateful(
            name,
            Some(glib::VariantTy::STRING),
            &now.unwrap_or_default().to_variant(),
        );
        action.connect_activate(move |_, chosen| {
            if let Some(chosen) = chosen.and_then(|c| c.get::<String>()) {
                app().update_settings(|s| choose(&mut s.mini_player, &chosen));
            }
        });
        group.add_action(&action);
    };
    choice(
        "layout",
        layouts()
            .iter()
            .find(|(l, ..)| *l == set.layout)
            .map(|(_, id, _)| *id),
    );
    choice(
        "shape",
        shapes()
            .iter()
            .find(|(s, ..)| *s == set.shape)
            .map(|(_, id, _)| *id),
    );
    choice(
        "size",
        sizes()
            .iter()
            .find(|(s, ..)| *s == set.size)
            .map(|(_, id, _)| *id),
    );
    let switch = |name: &str, on: bool, change: fn(&mut jf_core::MiniPlayerSettings, bool)| {
        let action = gio::SimpleAction::new_stateful(name, None, &on.to_variant());
        action.connect_activate(move |action, _| {
            let on = !action.state().and_then(|s| s.get::<bool>()).unwrap_or_default();
            action.set_state(&on.to_variant());
            app().update_settings(|s| change(&mut s.mini_player, on));
        });
        group.add_action(&action);
    };
    switch("keep-on-top", set.keep_on_top, |mini, on| mini.keep_on_top = on);
    switch("lyrics-line", set.show_lyrics_line, |mini, on| {
        mini.show_lyrics_line = on;
    });
    if on_x11 && pro {
        switch("hide-at-edge", set.hide_at_edge, |mini, on| {
            mini.hide_at_edge = on
        });
    } else if on_x11 {
        // Jellyfesh Pro: the choice opens its sheet, as the row in Settings.
        let action = gio::SimpleAction::new_stateful("hide-at-edge", None, &false.to_variant());
        action.connect_activate(|_, _| {
            window::present();
            crate::ui::pro::present_sheet();
        });
        group.add_action(&action);
    }
    let plain = |name: &str, run: fn()| {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(move |_, _| run());
        group.add_action(&action);
    };
    plain("open", window::present);
    plain("close", close);
    group
}

/// Chooses a layout, a shape or a size by its name in the menu's actions.
pub fn choose(mini: &mut jf_core::MiniPlayerSettings, name: &str) {
    if let Some((layout, ..)) = layouts().iter().find(|(_, id, _)| *id == name) {
        choose_layout(mini, *layout);
    } else if let Some((shape, ..)) = shapes().iter().find(|(_, id, _)| *id == name) {
        mini.shape = *shape;
    } else if let Some((size, ..)) = sizes().iter().find(|(_, id, _)| *id == name) {
        mini.size = *size;
    }
}

/// Another layout: a size it was dragged to belongs to the layout it was
/// dragged in, so the new one begins at Medium.
pub fn choose_layout(mini: &mut jf_core::MiniPlayerSettings, layout: MiniPlayerLayout) {
    if mini.layout != layout && mini.size == MiniPlayerSize::Custom {
        mini.size = MiniPlayerSize::Medium;
    }
    mini.layout = layout;
}

/// Keep on Top: above other windows on X11; on Wayland Keep on Top… stands
/// beside Close where the desktop has a menu for it.
fn apply_keep_on_top(m: &Mini) {
    let on = try_app().is_some_and(|a| a.settings.borrow().mini_player.keep_on_top);
    x11::keep_above(&m.window, on);
    m.view.show_pin(keeps_on_top(m) == OnTop::Desktop);
}

fn keeps_on_top(m: &Mini) -> OnTop {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    on_top(x11::places_windows(&m.window), window_menu(&m.window), &desktop)
}

/// Whether the desktop has a window menu, where GTK knows (4.20 and later; the
/// bindings are 4.14's).
fn window_menu(window: &gtk::Window) -> Option<bool> {
    let surface = window.surface()?;
    surface.find_property("capabilities")?;
    has_flag(&surface.property_value("capabilities"), "window-menu")
}

/// Whether the flags in `value` have the one of this name.
fn has_flag(value: &glib::Value, name: &str) -> Option<bool> {
    Some(glib::FlagsClass::with_type(value.type_())?.is_set_by_nick(value, name))
}

/// Opens the desktop's window menu where this window's own was asked for with
/// `press`. This window's is gone first: GNOME opens its menu only while the
/// pointer is on the window itself, KDE in any case.
fn ask_the_desktop(m: &Rc<Mini>, press: gdk::Event) {
    let weak = Rc::downgrade(m);
    let (every, times) = MENU_WATCH;
    let looked = Cell::new(0);
    glib::timeout_add_local(every, move || {
        let Some(m) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        looked.set(looked.get() + 1);
        let back = m.pointed.get() && !m.menu_open.get();
        if !back && looked.get() < times {
            return glib::ControlFlow::Continue;
        }
        if let Some(toplevel) = m.window.surface().and_downcast::<gdk::Toplevel>() {
            toplevel.show_window_menu(&press);
        }
        glib::ControlFlow::Break
    });
}

pub fn close() {
    if let Some(m) = MINI.with(|m| m.borrow_mut().take()) {
        m.edge.close();
        if let Some(id) = m.settling.borrow_mut().take() {
            id.remove();
        }
        let display = WidgetExt::display(&m.window);
        if let Some(id) = m.composited.borrow_mut().take() {
            display.disconnect(id);
        }
        gtk::style_context_remove_provider_for_display(&display, &m.sizes);
        m.window.destroy();
    }
    set_action_state(false);
    // The main window hidden by Open When the Window Is Closed: nothing is
    // left on screen, so Jellyfesh quits.
    if window::shell().is_some_and(|s| !s.window.is_visible())
        && let Some(application) = gio::Application::default()
    {
        application.quit();
    }
}

/// The app's `mini-player` action carries whether it is open (the player
/// bar's button shows it pressed).
fn set_action_state(open: bool) {
    if let Some(application) = gio::Application::default()
        && let Some(action) = application
            .lookup_action("mini-player")
            .and_downcast::<gio::SimpleAction>()
    {
        action.set_state(&open.to_variant());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_is_read_by_its_name() {
        // As a window's `capabilities` are, which GTK here does not have yet.
        let state = (gdk::ToplevelState::FOCUSED | gdk::ToplevelState::TILED).to_value();
        assert_eq!(has_flag(&state, "focused"), Some(true));
        assert_eq!(has_flag(&state, "minimized"), Some(false));
        assert_eq!(has_flag(&1.to_value(), "focused"), None);
    }
}
