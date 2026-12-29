//! Shortcut keys as the app shows them (docs/shortcut-keys.md; ADR-0052):
//! always from the Look slice, as key caps in Settings › About, in a menu
//! beside its item, and in Customize's rows, where the person records their
//! own. What a key may be, whose it is already and what changes with it are
//! the core's answers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use jf_core::{
    PressedKey, Shortcut, ShortcutAnswer, ShortcutChange, ShortcutChoice, ShortcutChord, ShortcutCommand,
    ShortcutRefusal, ShortcutRow,
};

use crate::logic::schema::Field;
use crate::ui::fields;
use crate::ui::i18n::{tr, trc, trf};
use crate::ui::keys;
use crate::ui::state::{Change, app};
use crate::ui::widgets::buttons::small_pill;
use crate::ui::widgets::wrap::Wrap;

/// A command's name, the same as in Customize.
pub fn name(command: ShortcutCommand) -> String {
    use ShortcutCommand as C;
    match command {
        C::PlayPause => tr("Play or Pause"),
        C::Stop => tr("Stop"),
        C::Next => tr("Next Song"),
        C::Previous => tr("Previous Song"),
        C::SkipForward => tr("Skip Forward 5 Seconds"),
        C::SkipBack => tr("Skip Back 5 Seconds"),
        C::VolumeUp => tr("Volume Up"),
        C::VolumeDown => tr("Volume Down"),
        C::Mute => tr("Mute"),
        C::Shuffle => tr("Shuffle"),
        C::Repeat => tr("Repeat"),
        C::Like => tr("Add to Favourites"),
        C::NowPlaying => tr("Now Playing"),
        C::Lyrics => tr("Lyrics"),
        C::Queue => tr("Queue"),
        C::Translations => tr("Show Translations"),
        C::DesktopLyrics => tr("Desktop Lyrics"),
        C::MiniPlayer => tr("Open Mini Player"),
        C::Refresh => tr("Refresh"),
        C::Home => trc("sidebar", "Home"),
        C::ForYou => trc("sidebar", "For You"),
        C::Albums => trc("sidebar", "Albums"),
        C::Artists => trc("sidebar", "Artists"),
        C::Songs => trc("sidebar", "Songs"),
        C::Playlists => trc("sidebar", "Playlists"),
        C::Favourites => trc("sidebar", "Favourites"),
        C::Downloads => trc("sidebar", "Downloads"),
        C::Search => tr("Search"),
        C::Sources => trc("sidebar", "Sources"),
        C::Settings => tr("Settings"),
        C::Back => tr("Back"),
    }
}

/// The commands that have a key now, in the slice's order.
pub fn with_keys() -> Vec<(ShortcutCommand, ShortcutChord)> {
    app()
        .look
        .borrow()
        .shortcuts
        .iter()
        .filter_map(|s| Some((s.command, s.chords.first()?.clone())))
        .collect()
}

/// What a key cap says: only the space bar's is a word.
fn cap_text(cap: &str) -> String {
    if cap == "Space" {
        tr("Space")
    } else {
        cap.to_owned()
    }
}

/// Key caps side by side.
pub fn caps(caps: &[String]) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    row.set_valign(gtk::Align::Center);
    for cap in caps {
        let label = gtk::Label::new(Some(&cap_text(cap)));
        label.add_css_class("key-cap");
        row.append(&label);
    }
    row
}

/// A chord in a sentence: "Ctrl+Shift+K".
fn sentence(chord: &ShortcutChord) -> String {
    chord
        .caps
        .iter()
        .map(|c| cap_text(c))
        .collect::<Vec<_>>()
        .join("+")
}

/// A command's key beside its menu item, which GTK no longer knows from the
/// action's accelerators.
pub fn accelerator(command: ShortcutCommand) -> Option<String> {
    let look = app().look.borrow().clone();
    let chord = look
        .shortcuts
        .iter()
        .find(|s| s.command == command)?
        .chords
        .first()?;
    let mut held = gdk::ModifierType::empty();
    for (on, modifier) in [
        (chord.ctrl, gdk::ModifierType::CONTROL_MASK),
        (chord.cmd, gdk::ModifierType::SUPER_MASK),
        (chord.alt, gdk::ModifierType::ALT_MASK),
        (chord.shift, gdk::ModifierType::SHIFT_MASK),
    ] {
        if on {
            held |= modifier;
        }
    }
    Some(gtk::accelerator_name(key_of(&chord.key)?, held).to_string())
}

/// GDK's key for the core's name of it, or for the character it types.
fn key_of(name: &str) -> Option<gdk::Key> {
    let mut characters = name.chars();
    if let (Some(c), None) = (characters.next(), characters.next()) {
        let small = c.to_lowercase().next()?;
        return gdk::unicode_to_keyval(u32::from(small)).to_value().get().ok();
    }
    gdk::Key::from_name(match name {
        "Space" => "space",
        "Enter" => "Return",
        "Backspace" => "BackSpace",
        "PageUp" => "Page_Up",
        "PageDown" => "Page_Down",
        other => other,
    })
}

/// The core's last answer for a plugin's form.
struct Asked {
    plugin: String,
    settings: String,
    rows: Rc<Vec<ShortcutRow>>,
}

/// The rows of a plugin's shortcut settings, with the keys its form gives
/// them now. Every row asks after every change, so the last answer is kept.
fn rows_of(plugin: &str) -> Rc<Vec<ShortcutRow>> {
    thread_local! {
        static LAST: RefCell<Option<Asked>> = const { RefCell::new(None) };
    }
    let settings = fields::settings_now(plugin);
    LAST.with(|last| {
        if let Some(asked) = &*last.borrow()
            && asked.plugin == plugin
            && asked.settings == settings
        {
            return asked.rows.clone();
        }
        let rows = app()
            .core()
            .map(|core| core.plugin_shortcuts(plugin, &settings))
            .unwrap_or_default();
        let rows = Rc::new(rows);
        *last.borrow_mut() = Some(Asked {
            plugin: plugin.to_owned(),
            settings,
            rows: rows.clone(),
        });
        rows
    })
}

/// Whether the plugin's setting has a row on this platform.
pub fn has_row(plugin: &str, setting: &str) -> bool {
    rows_of(plugin).iter().any(|r| r.setting == setting)
}

/// What a row is doing.
#[derive(Debug, Clone, Default)]
enum Doing {
    #[default]
    Rest,
    /// Listening, with what it says under its title.
    Listens(String),
    /// Another command has the key: Replace makes the changes.
    Asks(String, Vec<ShortcutChange>),
}

/// One command's row: its key, which a click records anew.
struct Row {
    plugin: String,
    setting: String,
    /// The settings' titles, by their names: another command's in "… is used
    /// for …".
    titles: Rc<HashMap<String, String>>,
    doing: RefCell<Doing>,
    /// Weak: what follows the changes for the row must not keep it.
    row: glib::WeakRef<adw::PreferencesRow>,
    button: gtk::Button,
    reset: gtk::Button,
    line: gtk::Label,
    replace: gtk::Button,
    cancel: gtk::Button,
}

/// The row for a shortcut setting (`"format": "shortcut"`).
pub fn row(plugin: &str, field: &Field, titles: &Rc<HashMap<String, String>>) -> gtk::Widget {
    let label = |text: &str, class: &str| {
        let l = gtk::Label::builder()
            .label(text)
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .build();
        l.add_css_class(class);
        l
    };
    let title = label(&field.title, "title");
    let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
    texts.add_css_class("title");
    texts.append(&title);
    if let Some(description) = &field.description {
        texts.append(&label(description, "subtitle"));
    }
    // What the row says while it listens or asks, under its description.
    let line = label("", "key-line");
    texts.append(&line);
    let button = gtk::Button::builder().valign(gtk::Align::Center).build();
    button.add_css_class("key-button");
    let reset = small_pill(&tr("Use Default"));
    // While it asks, the answers stand where the key was.
    let (cancel, replace) = (small_pill(&tr("Cancel")), small_pill(&tr("Replace")));
    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    for control in [&reset, &cancel, &replace, &button] {
        controls.append(control);
    }
    let header = Wrap::new(&texts, &controls);
    header.add_css_class("header");
    let widget = adw::PreferencesRow::builder()
        .title(&field.title)
        .activatable(false)
        .focusable(false)
        .child(&header)
        .build();
    let row = Rc::new(Row {
        plugin: plugin.to_owned(),
        setting: field.key.clone(),
        titles: titles.clone(),
        doing: RefCell::default(),
        row: widget.downgrade(),
        button,
        reset,
        line,
        replace,
        cancel,
    });
    button_starts(&row);
    let r = Rc::downgrade(&row);
    row.reset.connect_clicked(move |_| {
        if let Some(r) = r.upgrade() {
            r.choose(&ShortcutChoice::Reset);
        }
    });
    let r = Rc::downgrade(&row);
    row.cancel.connect_clicked(move |_| {
        if let Some(r) = r.upgrade() {
            r.rest();
            r.button.grab_focus();
        }
    });
    let r = Rc::downgrade(&row);
    row.replace.connect_clicked(move |_| {
        let Some(r) = r.upgrade() else { return };
        let doing = r.doing.replace(Doing::Rest);
        if let Doing::Asks(_, changes) = doing {
            fields::send_all(&r.plugin, &changes);
        }
        r.show();
        r.button.grab_focus();
    });
    // Escape is Cancel while it asks, and not the page's Back.
    let keys = gtk::EventControllerKey::new();
    let r = Rc::downgrade(&row);
    keys.connect_key_pressed(move |_, key, _, _| {
        let Some(r) = r.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let asks = matches!(&*r.doing.borrow(), Doing::Asks(..));
        if key != gdk::Key::Escape || !asks {
            return glib::Propagation::Proceed;
        }
        r.cancel.emit_clicked();
        glib::Propagation::Stop
    });
    widget.add_controller(keys);
    row.show();
    let r = Rc::downgrade(&row);
    widget.connect_unmap(move |_| {
        if let Some(r) = r.upgrade()
            && matches!(&*r.doing.borrow(), Doing::Listens(_))
        {
            keys::stop_recording();
        }
    });
    // A key given to one command changes another's row; Undo and Reset to
    // Defaults change them all. This keeps the row as long as its widget.
    app().listen_for(&widget, move |change| {
        if matches!(change, Change::Sources | Change::Trial) {
            row.show();
        }
    });
    widget.upcast()
}

fn button_starts(row: &Rc<Row>) {
    let r = Rc::downgrade(row);
    row.button.connect_clicked(move |button| {
        let Some(r) = r.upgrade() else { return };
        if matches!(&*r.doing.borrow(), Doing::Listens(_)) {
            keys::stop_recording();
            return;
        }
        let (press, stop) = (Rc::downgrade(&r), Rc::downgrade(&r));
        keys::record(
            button,
            move |key: &PressedKey| {
                if let Some(r) = press.upgrade() {
                    r.choose(&ShortcutChoice::Press { key: key.clone() });
                }
            },
            move || {
                if let Some(r) = stop.upgrade()
                    && matches!(&*r.doing.borrow(), Doing::Listens(_))
                {
                    r.doing.replace(Doing::Rest);
                    r.show();
                }
            },
        );
        r.doing.replace(Doing::Listens(trf(
            "Esc cancels, {backspace} removes the key.",
            &[("backspace", "Backspace")],
        )));
        r.show();
        r.say(&tr("Press the keys…"));
    });
    // The focus leaves: it stops, with nothing changed.
    let focus = gtk::EventControllerFocus::new();
    let r = Rc::downgrade(row);
    focus.connect_leave(move |_| {
        if let Some(r) = r.upgrade()
            && matches!(&*r.doing.borrow(), Doing::Listens(_))
        {
            keys::stop_recording();
        }
    });
    row.button.add_controller(focus);
}

impl Row {
    fn shortcut(&self) -> Option<Shortcut> {
        rows_of(&self.plugin)
            .iter()
            .find(|r| r.setting == self.setting)
            .map(|r| r.shortcut.clone())
    }

    /// Tells a screen reader what the row says now.
    fn say(&self, line: &str) {
        if let Some(row) = self.row.upgrade() {
            row.announce(line, gtk::AccessibleAnnouncementPriority::Medium);
        }
    }

    /// Back to showing the key, whatever it was doing.
    fn rest(&self) {
        self.doing.replace(Doing::Rest);
        self.show();
    }

    /// Asks the core what comes of a key pressed here, or of Use Default.
    fn choose(self: &Rc<Self>, choice: &ShortcutChoice) {
        let (Some(core), Some(shortcut)) = (app().core(), self.shortcut()) else {
            return;
        };
        let settings = fields::settings_now(&self.plugin);
        let next = match core.choose_shortcut(&self.plugin, &settings, shortcut.command, choice) {
            ShortcutAnswer::Waiting => return,
            ShortcutAnswer::Cancelled => Doing::Rest,
            ShortcutAnswer::Done { changes } => {
                fields::send_all(&self.plugin, &changes);
                Doing::Rest
            }
            ShortcutAnswer::InUse { chord, by, changes } => {
                let other = rows_of(&self.plugin)
                    .iter()
                    .find(|r| r.shortcut.command == by)
                    .and_then(|r| self.titles.get(&r.setting).cloned())
                    .unwrap_or_else(|| name(by));
                Doing::Asks(
                    trf(
                        "{keys} is used for {command}.",
                        &[("keys", &sentence(&chord)), ("command", &other)],
                    ),
                    changes,
                )
            }
            ShortcutAnswer::Refused { chord, reason } => Doing::Listens(refusal(chord.as_ref(), reason)),
        };
        if let Doing::Listens(line) | Doing::Asks(line, _) = &next {
            self.say(line);
        }
        let listens = matches!(next, Doing::Listens(_));
        let asks = matches!(next, Doing::Asks(..));
        self.doing.replace(next);
        if !listens {
            keys::stop_recording();
        }
        self.show();
        if asks {
            self.replace.grab_focus();
        }
    }

    fn show(&self) {
        let Some(shortcut) = self.shortcut() else { return };
        let doing = self.doing.borrow().clone();
        let listens = matches!(doing, Doing::Listens(_));
        let keys = if listens {
            let words = gtk::Label::new(Some(&tr("Press the keys…")));
            words.add_css_class("key-words");
            words.upcast::<gtk::Widget>()
        } else if shortcut.chords.is_empty() {
            let words = gtk::Label::new(Some(&tr("No Key")));
            words.add_css_class("key-words");
            words.add_css_class("none");
            words.upcast()
        } else {
            let all = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            for chord in &shortcut.chords {
                all.append(&caps(&chord.caps));
            }
            all.upcast()
        };
        keys.set_halign(gtk::Align::Center);
        self.button.set_child(Some(&keys));
        if listens {
            self.button.add_css_class("listens");
        } else {
            self.button.remove_css_class("listens");
        }
        let (line, asks) = match &doing {
            Doing::Rest => (None, false),
            Doing::Listens(line) => (Some(line), false),
            Doing::Asks(line, _) => (Some(line), true),
        };
        self.line.set_label(line.map_or("", String::as_str));
        self.line.set_visible(line.is_some());
        self.reset.set_visible(shortcut.changed && !listens && !asks);
        self.button.set_visible(!asks);
        self.cancel.set_visible(asks);
        self.replace.set_visible(asks);
        let value = if shortcut.chords.is_empty() {
            tr("No Key")
        } else {
            shortcut
                .chords
                .iter()
                .map(sentence)
                .collect::<Vec<_>>()
                .join(", ")
        };
        let title = self.titles.get(&self.setting).cloned().unwrap_or_default();
        self.button.update_property(&[
            gtk::accessible::Property::Label(&title),
            gtk::accessible::Property::ValueText(&value),
            gtk::accessible::Property::Description(&tr("Changes the shortcut key.")),
        ]);
    }
}

/// Why the command cannot have the key.
fn refusal(chord: Option<&ShortcutChord>, reason: ShortcutRefusal) -> String {
    let keys = chord.map(sentence).unwrap_or_default();
    let keys: &[(&str, &str)] = &[("keys", &keys)];
    match reason {
        ShortcutRefusal::UnknownKey => tr("Jellyfesh can’t use this key."),
        ShortcutRefusal::TextEditing => trf("{keys} is for editing text.", keys),
        ShortcutRefusal::Navigation => trf("{keys} is for moving around in Jellyfesh.", keys),
        // No browser here: the system's words stand for it.
        ShortcutRefusal::System | ShortcutRefusal::Browser => trf("Your system uses {keys}.", keys),
        ShortcutRefusal::App => trf("Jellyfesh uses {keys} for something else.", keys),
    }
}
