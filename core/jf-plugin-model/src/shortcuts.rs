//! Shortcut keys (ADR-0052): what a key can do, the keys each app has for it, and the ones a person
//! records in an appearance plugin's settings (Customize's Shortcut Keys, `"format": "shortcut"`
//! in [`crate::schema`]).
//!
//! The core and Jellyfesh Web work them out here, so every app has the same commands, refuses the
//! same keys and settles conflicts the same way:
//!
//! * [`ShortcutCommand`]: the commands, in the order the settings list them;
//! * [`Chord`]: modifiers and one key, with the text that is stored (`Ctrl+Shift+K`);
//! * [`Platform`]: the defaults, how a chord looks, and the keys nobody can have there;
//! * [`resolve`]: the keys in force. A key the person chose wins over another command's default,
//!   which comes back as soon as the key is free again;
//! * [`PressedKey`] and [`command_for`]: a key as an app reports it, and the command it is for;
//! * [`rows`] and [`choose`]: the settings form's rows, and what comes of a key pressed to record
//!   it: it is fine, refused with a reason, or in use by another command.
//!
//! Whatever an app has to say comes as a kind ([`ShortcutRefusal`], [`ShortcutCommand`]) that it
//! puts into words itself.

mod chord;
mod platform;
mod record;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

pub use chord::{Chord, ChordError, Key, MAX_CHORD_TEXT, Modifiers};
pub use platform::Platform;
pub use record::{ShortcutAnswer, ShortcutChange, ShortcutChoice, ShortcutRow, choose, rows};

/// Something a key can do: what every desktop app does with a key, and what each can do without.
/// The names are stable; settings schemas write them as [`ShortcutCommand::id`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutCommand {
    PlayPause,
    Stop,
    Next,
    Previous,
    /// 5 seconds on.
    SkipForward,
    /// 5 seconds back.
    SkipBack,
    VolumeUp,
    VolumeDown,
    Mute,
    Shuffle,
    /// The next repeat mode.
    Repeat,
    /// The heart of the song playing: add it to Favourites, or take it out.
    Like,
    /// Show Now Playing, or hide it.
    NowPlaying,
    /// Now Playing's lyrics.
    Lyrics,
    /// Now Playing's queue (Up Next).
    Queue,
    /// Show Translations.
    Translations,
    DesktopLyrics,
    MiniPlayer,
    /// Refresh the page shown.
    Refresh,
    Home,
    ForYou,
    Albums,
    Artists,
    Songs,
    Playlists,
    Favourites,
    Downloads,
    Search,
    Sources,
    Settings,
    Back,
}

/// Where a command belongs in a list of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutGroup {
    Playback,
    View,
    Go,
}

impl ShortcutCommand {
    /// Every command, in the order lists and settings show them.
    pub const ALL: [ShortcutCommand; 31] = [
        ShortcutCommand::PlayPause,
        ShortcutCommand::Stop,
        ShortcutCommand::Next,
        ShortcutCommand::Previous,
        ShortcutCommand::SkipForward,
        ShortcutCommand::SkipBack,
        ShortcutCommand::VolumeUp,
        ShortcutCommand::VolumeDown,
        ShortcutCommand::Mute,
        ShortcutCommand::Shuffle,
        ShortcutCommand::Repeat,
        ShortcutCommand::Like,
        ShortcutCommand::NowPlaying,
        ShortcutCommand::Lyrics,
        ShortcutCommand::Queue,
        ShortcutCommand::Translations,
        ShortcutCommand::DesktopLyrics,
        ShortcutCommand::MiniPlayer,
        ShortcutCommand::Refresh,
        ShortcutCommand::Home,
        ShortcutCommand::ForYou,
        ShortcutCommand::Albums,
        ShortcutCommand::Artists,
        ShortcutCommand::Songs,
        ShortcutCommand::Playlists,
        ShortcutCommand::Favourites,
        ShortcutCommand::Downloads,
        ShortcutCommand::Search,
        ShortcutCommand::Sources,
        ShortcutCommand::Settings,
        ShortcutCommand::Back,
    ];

    /// The name in settings schemas (`x-jf-command`) and in the browser: `play_pause`.
    pub fn id(self) -> &'static str {
        match self {
            ShortcutCommand::PlayPause => "play_pause",
            ShortcutCommand::Stop => "stop",
            ShortcutCommand::Next => "next",
            ShortcutCommand::Previous => "previous",
            ShortcutCommand::SkipForward => "skip_forward",
            ShortcutCommand::SkipBack => "skip_back",
            ShortcutCommand::VolumeUp => "volume_up",
            ShortcutCommand::VolumeDown => "volume_down",
            ShortcutCommand::Mute => "mute",
            ShortcutCommand::Shuffle => "shuffle",
            ShortcutCommand::Repeat => "repeat",
            ShortcutCommand::Like => "like",
            ShortcutCommand::NowPlaying => "now_playing",
            ShortcutCommand::Lyrics => "lyrics",
            ShortcutCommand::Queue => "queue",
            ShortcutCommand::Translations => "translations",
            ShortcutCommand::DesktopLyrics => "desktop_lyrics",
            ShortcutCommand::MiniPlayer => "mini_player",
            ShortcutCommand::Refresh => "refresh",
            ShortcutCommand::Home => "home",
            ShortcutCommand::ForYou => "for_you",
            ShortcutCommand::Albums => "albums",
            ShortcutCommand::Artists => "artists",
            ShortcutCommand::Songs => "songs",
            ShortcutCommand::Playlists => "playlists",
            ShortcutCommand::Favourites => "favourites",
            ShortcutCommand::Downloads => "downloads",
            ShortcutCommand::Search => "search",
            ShortcutCommand::Sources => "sources",
            ShortcutCommand::Settings => "settings",
            ShortcutCommand::Back => "back",
        }
    }

    /// The command with this [`ShortcutCommand::id`].
    pub fn from_id(id: &str) -> Option<ShortcutCommand> {
        ShortcutCommand::ALL
            .into_iter()
            .find(|command| command.id() == id)
    }

    /// The heading it is listed under.
    pub fn group(self) -> ShortcutGroup {
        match self {
            ShortcutCommand::PlayPause
            | ShortcutCommand::Stop
            | ShortcutCommand::Next
            | ShortcutCommand::Previous
            | ShortcutCommand::SkipForward
            | ShortcutCommand::SkipBack
            | ShortcutCommand::VolumeUp
            | ShortcutCommand::VolumeDown
            | ShortcutCommand::Mute
            | ShortcutCommand::Shuffle
            | ShortcutCommand::Repeat
            | ShortcutCommand::Like => ShortcutGroup::Playback,
            ShortcutCommand::NowPlaying
            | ShortcutCommand::Lyrics
            | ShortcutCommand::Queue
            | ShortcutCommand::Translations
            | ShortcutCommand::DesktopLyrics
            | ShortcutCommand::MiniPlayer
            | ShortcutCommand::Refresh => ShortcutGroup::View,
            ShortcutCommand::Home
            | ShortcutCommand::ForYou
            | ShortcutCommand::Albums
            | ShortcutCommand::Artists
            | ShortcutCommand::Songs
            | ShortcutCommand::Playlists
            | ShortcutCommand::Favourites
            | ShortcutCommand::Downloads
            | ShortcutCommand::Search
            | ShortcutCommand::Sources
            | ShortcutCommand::Settings
            | ShortcutCommand::Back => ShortcutGroup::Go,
        }
    }
}

/// What a `"format": "shortcut"` setting holds: the person's choice for one command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Chosen {
    /// The platform's keys (stored as an empty text).
    #[default]
    Default,
    /// No key (`none`).
    NoKey,
    /// This key instead of the platform's.
    Chord(Chord),
}

impl FromStr for Chosen {
    type Err = ChordError;

    fn from_str(text: &str) -> Result<Chosen, ChordError> {
        match text.trim() {
            "" => Ok(Chosen::Default),
            none if none.eq_ignore_ascii_case("none") => Ok(Chosen::NoKey),
            chord => chord.parse().map(Chosen::Chord),
        }
    }
}

impl fmt::Display for Chosen {
    /// The text that is stored.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Chosen::Default => Ok(()),
            Chosen::NoKey => f.write_str("none"),
            Chosen::Chord(chord) => chord.fmt(f),
        }
    }
}

/// The person's choices, as their settings hold them: a command without one has the default. Read
/// from a plugin's settings by [`SettingsSchema::shortcuts`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChosenShortcuts(BTreeMap<ShortcutCommand, String>);

impl ChosenShortcuts {
    /// What was chosen for `command`; a text that is no key counts as the default.
    pub fn get(&self, command: ShortcutCommand) -> Chosen {
        self.0
            .get(&command)
            .and_then(|text| text.parse().ok())
            .unwrap_or_default()
    }

    pub fn set(&mut self, command: ShortcutCommand, chosen: Chosen) {
        if chosen == Chosen::Default {
            self.0.remove(&command);
        } else {
            self.0.insert(command, chosen.to_string());
        }
    }

    /// Nothing was chosen: every command has its default.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A chord as an app shows and matches it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutChord {
    /// The text that is stored (`Ctrl+Shift+K`), the same on every platform.
    pub text: String,
    /// The key caps to show, in order (`⇧` `⌘` `K`, or `Ctrl` `Shift` `K`). Only `Space` is a word
    /// to translate.
    pub caps: Vec<String>,
    pub ctrl: bool,
    /// ⌘ on a Mac.
    pub cmd: bool,
    /// ⌥ on a Mac.
    pub alt: bool,
    pub shift: bool,
    /// The key without its modifiers: the character it types (a capital letter, `,`), or its name
    /// (`Space`, `Left`, `F5`).
    pub key: String,
    /// The app acts on it while a text field has the focus too ([`Platform::works_while_typing`]).
    pub while_typing: bool,
}

impl ShortcutChord {
    fn new(chord: Chord, platform: Platform) -> ShortcutChord {
        let held = chord.modifiers();
        ShortcutChord {
            text: chord.to_string(),
            caps: platform.caps(chord),
            ctrl: held.ctrl,
            cmd: held.cmd,
            alt: held.alt,
            shift: held.shift,
            key: match chord.key() {
                Key::Char(c) => c.to_string(),
                named => named.to_string(),
            },
            while_typing: platform.works_while_typing(chord),
        }
    }
}

/// A command and the keys it has now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    pub command: ShortcutCommand,
    pub group: ShortcutGroup,
    /// The keys, the one to show first; empty when it has none. No key is in two commands.
    pub chords: Vec<ShortcutChord>,
    /// They are not the platform's own: the person chose another key or none, or gave one of them
    /// to another command.
    pub changed: bool,
}

/// The keys in force on `platform`: every command it has, in order.
///
/// A key the person chose is that command's, whoever has it by default: the other goes without it
/// until it is free again. A choice counts only if the platform lets the command have it
/// ([`Platform::refusal`]) and no command before it chose the same key; else the default stays.
pub fn resolve(platform: Platform, chosen: &ChosenShortcuts) -> Vec<Shortcut> {
    held(platform, chosen)
        .into_iter()
        .map(|(command, chords)| Shortcut {
            command,
            group: command.group(),
            changed: chords != platform.defaults(command),
            chords: chords
                .into_iter()
                .map(|chord| ShortcutChord::new(chord, platform))
                .collect(),
        })
        .collect()
}

/// The keys each command has.
fn held(platform: Platform, chosen: &ChosenShortcuts) -> Vec<(ShortcutCommand, Vec<Chord>)> {
    let mut own: Vec<(ShortcutCommand, Chosen)> = Vec::new();
    for command in platform.commands() {
        let choice = match chosen.get(command) {
            Chosen::Chord(chord)
                if platform.refusal(chord, command).is_some()
                    || own.iter().any(|(_, before)| *before == Chosen::Chord(chord)) =>
            {
                Chosen::Default
            }
            choice => choice,
        };
        own.push((command, choice));
    }
    own.iter()
        .map(|(command, choice)| {
            let chords = match choice {
                Chosen::NoKey => Vec::new(),
                Chosen::Chord(chord) => vec![*chord],
                Chosen::Default => platform
                    .defaults(*command)
                    .into_iter()
                    .filter(|chord| !own.iter().any(|(_, other)| *other == Chosen::Chord(*chord)))
                    .collect(),
            };
            (*command, chords)
        })
        .collect()
}

/// A key press as an app reports it. The app says what the key is, not what it means; the rules for
/// layouts are here, so every app reads a key the same way.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PressedKey {
    pub ctrl: bool,
    /// ⌘, or the Windows or Super key.
    pub cmd: bool,
    /// ⌥ on a Mac.
    pub alt: bool,
    pub shift: bool,
    /// The key: the character it types on the person's layout without any modifier (`k`, `ö`,
    /// `,`), or its name (`Space`, `Left`, `F5`, `Escape`; also a modifier's, `Shift`).
    pub key: String,
    /// The character it types with Shift, or nothing when the app cannot tell. Some layouts have
    /// the digits there (AZERTY's `&` key is `1`), and such a key is its digit.
    pub shifted: String,
    /// The character it types on a layout with Latin letters, or nothing: what a key is whose own
    /// letter is not Latin (Cyrillic, Greek, Hebrew), as the systems' own shortcuts read it.
    pub latin: String,
}

/// What a [`PressedKey`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pressed {
    /// Only keys that are held with another so far.
    Modifiers,
    Chord(Chord),
    /// A key without a name here: a dead key, a media key, an input method at work.
    Unknown,
}

impl PressedKey {
    fn read(&self) -> Pressed {
        // The space bar types a space, which is all of its text.
        let name = if self.key == " " { "Space" } else { self.key.trim() };
        if chord::is_modifier(name) {
            return Pressed::Modifiers;
        }
        let key = match chord::single(name.chars()) {
            Some(alone) => self.typing(alone),
            None => Key::named(name),
        };
        let modifiers = Modifiers {
            ctrl: self.ctrl,
            cmd: self.cmd,
            alt: self.alt,
            shift: self.shift,
        };
        key.and_then(|key| Chord::new(modifiers, key))
            .map_or(Pressed::Unknown, Pressed::Chord)
    }

    /// The key that types `alone` without a modifier: a digit if it types one with Shift, the
    /// Latin letter for a letter of another script, else that character.
    fn typing(&self, alone: char) -> Option<Key> {
        let shifted = chord::single(self.shifted.chars());
        let digit = [Some(alone), shifted]
            .into_iter()
            .flatten()
            .find(char::is_ascii_digit);
        let latin = chord::single(self.latin.chars()).filter(|_| !is_latin(alone));
        [digit, latin, Some(alone)]
            .into_iter()
            .flatten()
            .find_map(Key::typing)
    }
}

/// What keyboards with Latin letters type: everything but the letters and digits of other scripts.
fn is_latin(c: char) -> bool {
    !c.is_alphanumeric()
        || matches!(c, '\0'..='\u{24f}' | '\u{1e00}'..='\u{1eff}' | '\u{ff21}'..='\u{ff3a}' | '\u{ff41}'..='\u{ff5a}')
}

/// The command `press` is for, with the keys in force (`shortcuts`, from [`resolve`]). While a text
/// field has the focus (`typing`), only for a key that works there too.
pub fn command_for(shortcuts: &[Shortcut], press: &PressedKey, typing: bool) -> Option<ShortcutCommand> {
    let Pressed::Chord(chord) = press.read() else {
        return None;
    };
    let text = chord.to_string();
    shortcuts
        .iter()
        .find(|shortcut| {
            shortcut
                .chords
                .iter()
                .any(|chord| chord.text == text && (chord.while_typing || !typing))
        })
        .map(|shortcut| shortcut.command)
}

/// Why a command cannot have a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutRefusal {
    /// Not a key that can be told from others.
    UnknownKey,
    /// Text fields copy, paste, select, undo or delete with it.
    TextEditing,
    /// It moves around in the app: Tab, Enter, Esc, the arrows and the page keys alone.
    Navigation,
    /// The system uses it: ⌘Q, Alt+F4, screenshots.
    System,
    /// The browser uses it: its tabs and windows, reloading, the size of the page.
    Browser,
    /// The app has it for something that keeps its key.
    App,
}
