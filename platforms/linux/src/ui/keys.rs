//! Keyboard (docs/ui.md, "Keyboard"; docs/shortcut-keys.md, ADR-0052): the
//! app reports each key press to the core, does the command it answers with
//! and has no table of keys of its own, so a key the person recorded in
//! Customize works at once.
//!
//! Keys with Ctrl, Alt or Super, F keys and the arrows with Shift are the
//! app's before the focused control's; the others (Escape, a letter) only
//! when the control left them. Space is the control's when the keyboard moved
//! the focus there, not when a click did, and not on a row of a long list
//! (`logic::keys`). While a row of Customize listens for a key, every press is
//! its alone.
//!
//! The application's accelerators are what nobody records: Keyboard
//! Shortcuts, Close Window, Quit and the media keys (`ui::mod`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gdk::{self, ModifierType};
use gtk::{gio, glib};
use jf_core::{PressedKey, ShortcutCommand};

use crate::logic::keys::{Focus, before_the_control, moves_the_focus, presses_a_button};
use crate::ui::state::{app, try_app};
use crate::ui::window::{self, Section};
use crate::ui::{nowplaying, songheart};

/// What listens for a key: the button that shows it, and what a press does.
struct Recorder {
    button: glib::WeakRef<gtk::Widget>,
    press: Rc<dyn Fn(&PressedKey)>,
    stop: Rc<dyn Fn()>,
}

thread_local! {
    /// The keys being held, by their codes, and whether the app did a command
    /// for them: GTK does not say that a press repeats.
    static HELD: RefCell<HashMap<u32, bool>> = RefCell::new(HashMap::new());
    /// The press on its way through the window repeats one before.
    static REPEATS: Cell<bool> = const { Cell::new(false) };
    /// The app sees that press before the focused control does.
    static AHEAD: Cell<bool> = const { Cell::new(false) };
    static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
}

/// Where the keyboard moved a window's focus. Each window has its own: one
/// that opens has the focus on a control nobody chose.
#[derive(Debug, Default)]
struct Moves {
    /// Tab or an arrow is down.
    moving: Cell<bool>,
    /// The control the focus went to with it, until a click.
    to: glib::WeakRef<gtk::Widget>,
}

/// Which commands a window's keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Every one: the main window.
    Everything,
    /// What the music does, and closing the mini player again: its window.
    Music,
}

/// Lets the window's keys do the app's commands.
pub fn attach(window: &(impl IsA<gtk::Window> + IsA<gtk::Widget>), reach: Reach) {
    let moves = Rc::new(Moves::default());
    for phase in [gtk::PropagationPhase::Capture, gtk::PropagationPhase::Bubble] {
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(phase);
        let weak = window.upcast_ref::<gtk::Window>().downgrade();
        let moved = moves.clone();
        keys.connect_key_pressed(move |keys, _, _, _| {
            let event = keys
                .current_event()
                .and_then(|e| e.downcast::<gdk::KeyEvent>().ok());
            match (event, weak.upgrade()) {
                (Some(event), Some(window)) => press(&event, phase, &window, &moved, reach),
                _ => glib::Propagation::Proceed,
            }
        });
        let moved = moves.clone();
        keys.connect_key_released(move |_, _, code, _| {
            HELD.with(|h| h.borrow_mut().remove(&code));
            moved.moving.set(false);
        });
        window.add_controller(keys);
    }
    let moved = moves.clone();
    window.connect_focus_widget_notify(move |w| {
        if moved.moving.get() {
            moved.to.set(gtk::prelude::GtkWindowExt::focus(w).as_ref());
        }
    });
    // A key let go of in another window is not heard; and what listens for one
    // stops with the focus.
    let moved = moves.clone();
    window.connect_is_active_notify(move |w| {
        if !w.is_active() {
            HELD.with(|h| h.borrow_mut().clear());
            moved.moving.set(false);
            stop_recording();
        }
    });
    // So does it with a click elsewhere.
    let click = gtk::GestureClick::builder()
        .button(0)
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let weak = window.upcast_ref::<gtk::Widget>().downgrade();
    click.connect_pressed(move |_, _, x, y| {
        moves.to.set(None);
        let button = RECORDER.with(|r| r.borrow().as_ref().and_then(|r| r.button.upgrade()));
        let (Some(button), Some(window)) = (button, weak.upgrade()) else {
            return;
        };
        let on_it = window
            .pick(x, y, gtk::PickFlags::DEFAULT)
            .is_some_and(|w| w == button || w.is_ancestor(&button));
        if !on_it {
            stop_recording();
        }
    });
    window.add_controller(click);
}

/// Gives every key press to `press` until [`stop_recording`], which calls
/// `stop`. Only one thing listens at a time.
pub fn record(
    button: &impl IsA<gtk::Widget>,
    press: impl Fn(&PressedKey) + 'static,
    stop: impl Fn() + 'static,
) {
    stop_recording();
    let recorder = Recorder {
        button: button.as_ref().downgrade(),
        press: Rc::new(press),
        stop: Rc::new(stop),
    };
    RECORDER.with(|r| *r.borrow_mut() = Some(recorder));
}

pub fn stop_recording() {
    // Taken out first: `stop` may ask for another.
    if let Some(recorder) = RECORDER.with(|r| r.borrow_mut().take()) {
        (recorder.stop)();
    }
}

fn press(
    event: &gdk::KeyEvent,
    phase: gtk::PropagationPhase,
    window: &gtk::Window,
    moves: &Moves,
    reach: Reach,
) -> glib::Propagation {
    let ahead = phase == gtk::PropagationPhase::Capture;
    let code = event.keycode();
    if ahead {
        let repeats = HELD.with(|h| h.borrow().contains_key(&code));
        REPEATS.set(repeats);
        if !repeats {
            HELD.with(|h| h.borrow_mut().insert(code, false));
        }
    }
    let press = pressed(event);
    if ahead && let Some(listens) = RECORDER.with(|r| r.borrow().as_ref().map(|r| r.press.clone())) {
        if !REPEATS.get() {
            listens(&press);
        }
        return glib::Propagation::Stop;
    }
    let typing = reach == Reach::Everything && typing();
    if ahead && REPEATS.get() && !typing && presses_a_button(&press) {
        // Held down, a button is pressed once: Space on Play must not start
        // and stop the song over and over.
        return glib::Propagation::Stop;
    }
    if ahead {
        AHEAD.set(before_the_control(&press, focus(window, moves)));
        moves.moving.set(moves_the_focus(&press));
    }
    if AHEAD.get() != ahead {
        return glib::Propagation::Proceed;
    }
    let Some(core) = try_app().and_then(|a| a.core()) else {
        return glib::Propagation::Proceed;
    };
    let command = core
        .shortcut_for(&press, typing)
        .filter(|c| reach == Reach::Everything || is_music(*c));
    let Some(command) = command else {
        return glib::Propagation::Proceed;
    };
    if REPEATS.get() {
        let did = HELD.with(|h| h.borrow().get(&code).copied().unwrap_or(false));
        if !did || !goes_on(command) {
            return glib::Propagation::Stop;
        }
    }
    if !run(command) {
        return glib::Propagation::Proceed;
    }
    HELD.with(|h| h.borrow_mut().insert(code, true));
    glib::Propagation::Stop
}

/// What has the window's focus, for `before_the_control`.
fn focus(window: &gtk::Window, moves: &Moves) -> Focus {
    let focused = gtk::prelude::GtkWindowExt::focus(window);
    let in_popover = focused
        .as_ref()
        .is_some_and(|f| f.ancestor(gtk::Popover::static_type()).is_some());
    let in_dialog = window
        .downcast_ref::<adw::ApplicationWindow>()
        .is_some_and(|w| w.visible_dialog().is_some());
    Focus {
        by_keyboard: focused.is_some() && moves.to.upgrade() == focused,
        in_menu: in_popover || in_dialog,
        on_a_list_row: focused
            .and_then(|f| f.parent())
            .is_some_and(|p| p.is::<gtk::ListView>() || p.is::<gtk::GridView>()),
    }
}

/// Whether a text field has the focus: only some keys are the app's there.
fn typing() -> bool {
    window::shell()
        .and_then(|s| gtk::prelude::GtkWindowExt::focus(&s.window))
        .is_some_and(|f| f.is::<gtk::Text>() || f.is::<gtk::TextView>())
}

/// The commands the mini player's window has keys for.
fn is_music(command: ShortcutCommand) -> bool {
    use ShortcutCommand as C;
    matches!(
        command,
        C::PlayPause
            | C::Stop
            | C::Next
            | C::Previous
            | C::SkipForward
            | C::SkipBack
            | C::VolumeUp
            | C::VolumeDown
            | C::Mute
            | C::Shuffle
            | C::Repeat
            | C::Like
            | C::DesktopLyrics
            | C::MiniPlayer
    )
}

/// The commands a held key repeats.
fn goes_on(command: ShortcutCommand) -> bool {
    use ShortcutCommand as C;
    matches!(
        command,
        C::SkipForward | C::SkipBack | C::VolumeUp | C::VolumeDown
    )
}

/// What a key press is, for the core (docs/shortcut-keys.md, "Linux").
fn pressed(event: &gdk::KeyEvent) -> PressedKey {
    let held = event.modifier_state();
    let mut press = PressedKey {
        ctrl: held.contains(ModifierType::CONTROL_MASK),
        cmd: held.contains(ModifierType::SUPER_MASK),
        alt: held.contains(ModifierType::ALT_MASK),
        shift: held.contains(ModifierType::SHIFT_MASK),
        ..PressedKey::default()
    };
    let name = event.keyval().name().unwrap_or_default();
    // GDK does not count AltGr and the keys that change the layout as
    // modifiers.
    if event.is_modifier() || (name.starts_with("ISO_") && name != "ISO_Left_Tab") {
        press.key = "Shift".into();
        return press;
    }
    let typed = character(event.keyval());
    if let Some(name) = name.strip_prefix("KP_") {
        // What a key of the keypad is depends on Num Lock, which only the
        // event knows.
        press.key = typed.map_or_else(|| name.replace('_', ""), String::from);
        return press;
    }
    let Some(display) = event.display() else {
        return press;
    };
    let types = |held| {
        display
            .translate_key(event.keycode(), held, event.layout() as i32)
            .map(|(key, ..)| key)
    };
    let alone = types(ModifierType::empty());
    let shifted = types(ModifierType::SHIFT_MASK).and_then(character);
    let same = |c: char| typed.is_some_and(|t| t.to_lowercase().eq(c.to_lowercase()));
    if typed.is_some() && !alone.and_then(character).is_some_and(same) && !shifted.is_some_and(same) {
        // Typed with AltGr: text, and no shortcut key.
        return press;
    }
    press.key = match alone.and_then(character) {
        Some(c) => c.to_string(),
        None => alone
            .and_then(|key| key.name())
            .unwrap_or_default()
            .replace('_', ""),
    };
    press.shifted = shifted.map(String::from).unwrap_or_default();
    // What the key types on any of the person's layouts with Latin letters.
    press.latin = display
        .map_keycode(event.keycode())
        .into_iter()
        .flatten()
        .find_map(|(_, key)| character(key).filter(char::is_ascii))
        .map(String::from)
        .unwrap_or_default();
    press
}

/// The character `key` types; none for a dead key and for one with a name
/// only.
fn character(key: gdk::Key) -> Option<char> {
    key.to_unicode().filter(|c| !c.is_control())
}

/// Does a command; false when there was nothing to do, which leaves the key
/// to whatever else wants it.
fn run(command: ShortcutCommand) -> bool {
    use ShortcutCommand as C;
    // Under a dialog nothing turns to another page: Back closes it, wherever
    // the focus is.
    if let Some(dialog) = window::shell().and_then(|s| s.window.visible_dialog()) {
        match command {
            C::Back => return dialog.close(),
            C::NowPlaying
            | C::Lyrics
            | C::Queue
            | C::Refresh
            | C::Home
            | C::ForYou
            | C::Albums
            | C::Artists
            | C::Songs
            | C::Playlists
            | C::Favourites
            | C::Downloads
            | C::Search
            | C::Sources
            | C::Settings => return false,
            _ => {}
        }
    }
    // The application's actions, which menus and the desktop use too.
    let action = |name: &str| {
        if let Some(application) = gio::Application::default() {
            application.activate_action(name, None);
        }
        true
    };
    let place = |section: Section| {
        window::close_now_playing();
        window::show_section(section);
        true
    };
    match command {
        C::PlayPause => action("play-pause"),
        C::Stop => action("stop"),
        C::Next => action("next"),
        C::Previous => action("previous"),
        C::SkipForward => action("seek-forward"),
        C::SkipBack => action("seek-back"),
        C::VolumeUp => action("volume-up"),
        C::VolumeDown => action("volume-down"),
        C::Mute => action("mute"),
        C::Shuffle => action("shuffle"),
        C::Repeat => action("repeat"),
        C::Like => songheart::toggle(),
        C::NowPlaying => action("now-playing"),
        C::Lyrics => action("lyrics"),
        C::Queue => action("queue"),
        C::Translations => nowplaying::toggle_translations(),
        C::DesktopLyrics => {
            app().update_settings(|s| s.desktop_lyrics = !s.desktop_lyrics);
            true
        }
        C::MiniPlayer => action("mini-player"),
        C::Refresh => action("refresh"),
        C::Home => place(Section::Home),
        C::ForYou => place(Section::ForYou),
        C::Albums => place(Section::Albums),
        C::Artists => place(Section::Artists),
        C::Songs => place(Section::Songs),
        C::Playlists => place(Section::Playlists),
        C::Favourites => place(Section::Favourites),
        C::Downloads => place(Section::Downloads),
        C::Search => action("search"),
        C::Sources => place(Section::Sources),
        C::Settings => action("settings"),
        C::Back => {
            if window::now_playing_open() {
                window::close_now_playing();
                return true;
            }
            window::go_back()
        }
    }
}
