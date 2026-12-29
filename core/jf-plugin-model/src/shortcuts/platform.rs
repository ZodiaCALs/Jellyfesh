//! What each platform has of its own: the keys its app has when nobody chose any, the keys nobody
//! can have there, and how a chord looks.

use super::ShortcutCommand::{self, *};
use super::ShortcutRefusal;
use super::chord::{Chord, Key};

/// Where the keys are pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    MacOs,
    Windows,
    Linux,
    /// Jellyfesh Web in a browser on a Mac.
    WebMac,
    /// Jellyfesh Web in a browser anywhere else.
    Web,
}

/// Every command and the keys each app has for it (docs/ui.md, "Keyboard", and each platform's
/// conventions) on macOS, Windows, Linux, the web on a Mac and the web elsewhere. The first key is
/// the one lists show; an empty cell is a command without one.
///
/// On a Mac, Jellyfesh Web takes Ctrl as well as ⌘, and its mini player needs ⌥ too, as ⌘M is the
/// system's Minimize.
const DEFAULTS: [(ShortcutCommand, [&str; 5]); 31] = [
    (PlayPause, ["Space", "Space Ctrl+P", "Space", "Space", "Space"]),
    (Stop, ["Cmd+.", "", "", "", ""]),
    (
        Next,
        [
            "Cmd+Right",
            "Ctrl+Right",
            "Ctrl+Right",
            "Cmd+Right Ctrl+Right",
            "Ctrl+Right",
        ],
    ),
    (
        Previous,
        [
            "Cmd+Left",
            "Ctrl+Left Ctrl+B",
            "Ctrl+Left",
            "Cmd+Left Ctrl+Left",
            "Ctrl+Left",
        ],
    ),
    (
        SkipForward,
        [
            "Shift+Right Cmd+Alt+Right",
            "Shift+Right",
            "Shift+Right",
            "Shift+Right",
            "Shift+Right",
        ],
    ),
    (
        SkipBack,
        [
            "Shift+Left Cmd+Alt+Left",
            "Shift+Left",
            "Shift+Left",
            "Shift+Left",
            "Shift+Left",
        ],
    ),
    (
        VolumeUp,
        ["Cmd+Up", "Ctrl+Up F10", "Ctrl+Up", "Cmd+Up Ctrl+Up", "Ctrl+Up"],
    ),
    (
        VolumeDown,
        [
            "Cmd+Down",
            "Ctrl+Down F9",
            "Ctrl+Down",
            "Cmd+Down Ctrl+Down",
            "Ctrl+Down",
        ],
    ),
    (Mute, ["Cmd+Alt+Down", "F8", "", "", ""]),
    (Shuffle, ["", "Ctrl+H", "Ctrl+S", "Cmd+S Ctrl+S", "Ctrl+S"]),
    (Repeat, ["", "Ctrl+T", "Ctrl+R", "Cmd+R Ctrl+R", "Ctrl+R"]),
    (Like, ["", "", "", "", ""]),
    (
        NowPlaying,
        ["Cmd+L", "Ctrl+L", "Ctrl+P", "Cmd+P Ctrl+P", "Ctrl+P"],
    ),
    (Lyrics, ["Cmd+Alt+L", "", "Ctrl+L", "Cmd+L Ctrl+L", "Ctrl+L"]),
    (Queue, ["Cmd+Alt+U", "", "Ctrl+U", "Cmd+U Ctrl+U", "Ctrl+U"]),
    (Translations, ["Cmd+Alt+T", "Ctrl+Shift+T", "Ctrl+T", "T", "T"]),
    (DesktopLyrics, ["", "", "", "", ""]),
    (
        MiniPlayer,
        ["Cmd+Alt+M", "Ctrl+M", "Ctrl+M", "Cmd+Alt+M Ctrl+Alt+M", "Ctrl+M"],
    ),
    (Refresh, ["Cmd+R", "Ctrl+R F5", "F5", "Shift+R", "Shift+R"]),
    (Home, ["Cmd+1", "", "", "", ""]),
    (ForYou, ["", "", "", "", ""]),
    (Albums, ["Cmd+2", "", "", "", ""]),
    (Artists, ["Cmd+3", "", "", "", ""]),
    (Songs, ["Cmd+4", "", "", "", ""]),
    (Playlists, ["Cmd+5", "", "", "", ""]),
    (Favourites, ["Cmd+6", "", "", "", ""]),
    (Downloads, ["Cmd+7", "", "", "", ""]),
    (
        Search,
        ["Cmd+F", "Ctrl+F Ctrl+E", "Ctrl+F", "Cmd+F Ctrl+F", "Ctrl+F"],
    ),
    (Sources, ["Cmd+8", "", "", "", ""]),
    (Settings, ["Cmd+,", "Ctrl+,", "Ctrl+,", "Cmd+, Ctrl+,", "Ctrl+,"]),
    (Back, ["Esc", "Esc Alt+Left", "Esc", "Esc", "Esc"]),
];

/// What macOS and its menus keep: quitting, closing, hiding, minimising, switching windows,
/// Spotlight, input sources, screenshots, Mission Control, full screen, the Dock, Help, reaching the
/// menu bar and VoiceOver.
const MAC_SYSTEM: &str = "Cmd+Q Cmd+Alt+Q Cmd+Shift+Q Cmd+Alt+Shift+Q Ctrl+Cmd+Q \
    Cmd+W Cmd+Alt+W Cmd+H Cmd+Alt+H Cmd+M Cmd+` Cmd+Shift+` \
    Cmd+Space Cmd+Alt+Space Ctrl+Alt+Space Ctrl+Cmd+Space \
    Cmd+Shift+3 Cmd+Shift+4 Cmd+Shift+5 Cmd+Shift+6 Ctrl+Cmd+Shift+3 Ctrl+Cmd+Shift+4 \
    Ctrl+Left Ctrl+Right Ctrl+Up Ctrl+Down F11 Ctrl+Cmd+F Cmd+Alt+D Cmd+Shift+/ \
    Ctrl+F1 Ctrl+F2 Ctrl+F3 Ctrl+F4 Ctrl+F5 Ctrl+F6 Ctrl+F7 Ctrl+F8 Cmd+F5 Cmd+Alt+F5";

/// What Windows keeps besides everything with its own key: closing and moving a window.
const WINDOWS_SYSTEM: &str = "Alt+F4 Alt+Space Ctrl+Alt+Delete";

/// What Linux desktops keep besides everything with Super: closing and moving a window, running a
/// command, the terminal, locking the screen, showing the desktop and changing workspaces.
const LINUX_SYSTEM: &str = "Alt+F1 Alt+F2 Alt+F3 Alt+F4 Alt+F7 Alt+F8 Alt+F10 Alt+Space Alt+` \
    Ctrl+Alt+Delete Ctrl+Alt+T Ctrl+Alt+L Ctrl+Alt+D \
    Ctrl+Alt+Left Ctrl+Alt+Right Ctrl+Alt+Up Ctrl+Alt+Down \
    Ctrl+Alt+Shift+Left Ctrl+Alt+Shift+Right Ctrl+Alt+Shift+Up Ctrl+Alt+Shift+Down";

/// What browsers on a Mac keep: the keys Chromium and Firefox never give a page (windows and
/// tabs), and the ones people need there (Back and Forward, reloading and the size of the page).
const MAC_BROWSER: &str = "Cmd+N Cmd+T Cmd+W Cmd+Shift+N Cmd+Shift+T Cmd+Shift+W Cmd+Alt+W Cmd+Shift+P \
    Cmd+Shift+[ Cmd+Shift+] Cmd+Alt+Left Cmd+Alt+Right Ctrl+PageUp Ctrl+PageDown \
    Cmd+[ Cmd+] F5 Cmd+Shift+R F6 \
    Cmd+0 Cmd+- Cmd+= Cmd+Plus Cmd+Shift+- Cmd+Shift+= Cmd+Shift+Plus";

/// What browsers elsewhere keep: the same with Ctrl, quitting, and full screen.
const BROWSER: &str = "Ctrl+N Ctrl+T Ctrl+W Ctrl+Shift+N Ctrl+Shift+T Ctrl+Shift+W Ctrl+Shift+P \
    Ctrl+Q Ctrl+Shift+Q Ctrl+F4 Ctrl+PageUp Ctrl+PageDown Ctrl+Shift+PageUp Ctrl+Shift+PageDown \
    Alt+Left Alt+Right F5 Ctrl+F5 Shift+F5 Ctrl+Shift+R F6 F11 \
    Ctrl+0 Ctrl+- Ctrl+= Ctrl+Plus Ctrl+Shift+- Ctrl+Shift+= Ctrl+Shift+Plus";

/// The Mac app's menu keys that are no command here: Open Files…, Add Music Folder…, New Playlist…
/// and Go to Current Song.
const MAC_APP: &str = "Cmd+O Cmd+Shift+O Cmd+N Cmd+J";

/// The Windows app's keys for moving a song in the queue and in a playlist.
const WINDOWS_APP: &str = "Alt+Up Alt+Down";

/// The Linux app's keys for Quit, Close Window and Keyboard Shortcuts (Ctrl+?).
const LINUX_APP: &str = "Ctrl+Q Ctrl+W Ctrl+? Ctrl+Shift+/";

/// Whether `list` (chords' texts with spaces between them) has `chord`.
fn has(list: &str, chord: &str) -> bool {
    list.split(' ').any(|text| text == chord)
}

impl Platform {
    /// The platform this build runs on. `None` on phones, whose app has no keys, and in
    /// WebAssembly, which cannot tell: Jellyfesh Web says so itself ([`Platform::web`]).
    pub fn current() -> Option<Platform> {
        if cfg!(target_os = "macos") {
            Some(Platform::MacOs)
        } else if cfg!(target_os = "windows") {
            Some(Platform::Windows)
        } else if cfg!(any(
            target_os = "android",
            target_os = "ios",
            target_family = "wasm"
        )) {
            None
        } else {
            Some(Platform::Linux)
        }
    }

    /// Jellyfesh Web, in a browser on a Mac or elsewhere.
    pub fn web(mac: bool) -> Platform {
        if mac { Platform::WebMac } else { Platform::Web }
    }

    /// The keyboard is a Mac's, with ⌘.
    fn is_mac(self) -> bool {
        matches!(self, Platform::MacOs | Platform::WebMac)
    }

    fn is_web(self) -> bool {
        matches!(self, Platform::WebMac | Platform::Web)
    }

    /// What its app can do, in the order the settings list it. Jellyfesh Web has no Downloads.
    pub fn commands(self) -> impl Iterator<Item = ShortcutCommand> {
        ShortcutCommand::ALL
            .into_iter()
            .filter(move |command| !(self.is_web() && *command == Downloads))
    }

    /// The keys `command` has when the person chose none, the one to show first.
    pub fn defaults(self, command: ShortcutCommand) -> Vec<Chord> {
        let column = match self {
            Platform::MacOs => 0,
            Platform::Windows => 1,
            Platform::Linux => 2,
            Platform::WebMac => 3,
            Platform::Web => 4,
        };
        DEFAULTS
            .iter()
            .filter(|(of, _)| *of == command)
            .flat_map(|(_, keys)| keys[column].split(' '))
            .filter_map(|text| text.parse().ok())
            .collect()
    }

    /// Why `command` cannot have `chord` here, or `None` when it can. A command can always have
    /// its own default, such as Esc for Back.
    pub fn refusal(self, chord: Chord, command: ShortcutCommand) -> Option<ShortcutRefusal> {
        if self.defaults(command).contains(&chord) {
            return None;
        }
        let text = chord.to_string();
        let held = chord.modifiers();
        let plain = !(held.ctrl || held.cmd || held.alt || held.shift);
        let (browser, system, app) = match self {
            Platform::MacOs => ("", MAC_SYSTEM, MAC_APP),
            Platform::Windows => ("", WINDOWS_SYSTEM, WINDOWS_APP),
            Platform::Linux => ("", LINUX_SYSTEM, LINUX_APP),
            Platform::WebMac => (MAC_BROWSER, MAC_SYSTEM, ""),
            Platform::Web => (BROWSER, WINDOWS_SYSTEM, ""),
        };
        if has(browser, &text) || (self.is_web() && chord.key() == Key::Tab && held.ctrl) {
            return Some(ShortcutRefusal::Browser);
        }
        let consoles = held.ctrl && held.alt && matches!(chord.key(), Key::F(_));
        let system_key = match chord.key() {
            Key::Esc => !plain,
            Key::Tab => held.alt || held.cmd,
            // Input methods are switched with it.
            Key::Space => held.ctrl,
            _ => false,
        };
        if has(system, &text)
            || system_key
            || (held.cmd && !self.is_mac())
            // A browser may run on either.
            || (self == Platform::Web && has(LINUX_SYSTEM, &text))
            || (consoles && matches!(self, Platform::Linux | Platform::Web))
        {
            return Some(ShortcutRefusal::System);
        }
        if has(app, &text) {
            return Some(ShortcutRefusal::App);
        }
        if self.edits_text(chord) {
            return Some(ShortcutRefusal::TextEditing);
        }
        let navigates = match chord.key() {
            Key::Tab => true,
            Key::Enter => !(held.ctrl || held.cmd || held.alt),
            Key::Esc
            | Key::Left
            | Key::Right
            | Key::Up
            | Key::Down
            | Key::Home
            | Key::End
            | Key::PageUp
            | Key::PageDown => plain,
            // The menu a right click opens.
            Key::F(10) => text == "Shift+F10" && !self.is_mac(),
            _ => false,
        };
        navigates.then_some(ShortcutRefusal::Navigation)
    }

    /// Copying, pasting, selecting, undoing and deleting, which every text field does with keys.
    fn edits_text(self, chord: Chord) -> bool {
        let held = chord.modifiers();
        let (primary, other) = if self.is_mac() {
            (held.cmd, held.ctrl)
        } else {
            (held.ctrl, held.cmd)
        };
        match chord.key() {
            Key::Backspace | Key::Delete => true,
            Key::Insert => !self.is_mac() && (held.ctrl || held.shift),
            Key::Char('A' | 'C' | 'X') => primary && !other && !held.alt && !held.shift,
            Key::Char('Y') => primary && !other && !held.alt && !held.shift && !self.is_mac(),
            // With Shift, Z does again and V pastes plain text (with ⌥ too on a Mac).
            Key::Char('Z') => primary && !other && !held.alt,
            Key::Char('V') => primary && !other && (!held.alt || (held.shift && self.is_mac())),
            _ => false,
        }
    }

    /// Whether the app also acts on `chord` while a text field has the focus. Keys that type, and
    /// the ones a text field moves its caret with, wait until it has not. As the apps have always
    /// done: ⌘ and its key come from the Mac's menus wherever the focus is, and a page takes only
    /// Esc from a text field.
    pub fn works_while_typing(self, chord: Chord) -> bool {
        let held = chord.modifiers();
        if self.is_web() {
            return chord.key() == Key::Esc;
        }
        match (self, chord.key()) {
            (_, Key::F(_)) => true,
            (Platform::MacOs, _) => held.cmd,
            // Ctrl with Alt is AltGr, which types.
            (Platform::Windows, Key::Char(c)) => held.ctrl && !held.alt && c.is_alphanumeric(),
            (_, Key::Char(_)) => held.ctrl && !held.alt,
            _ => false,
        }
    }

    /// `chord` as key caps, in the platform's order: `⇧` `⌘` `K` on a Mac, `Ctrl` `Shift` `K`
    /// elsewhere. Apps show `Space` in their language; the rest is the same in all of them.
    pub fn caps(self, chord: Chord) -> Vec<String> {
        let held = chord.modifiers();
        let modifiers = if self.is_mac() {
            [
                (held.ctrl, "⌃"),
                (held.alt, "⌥"),
                (held.shift, "⇧"),
                (held.cmd, "⌘"),
            ]
        } else {
            let logo = if self == Platform::Linux { "Super" } else { "Win" };
            [
                (held.cmd, logo),
                (held.ctrl, "Ctrl"),
                (held.alt, "Alt"),
                (held.shift, "Shift"),
            ]
        };
        modifiers
            .into_iter()
            .filter(|(held, _)| *held)
            .map(|(_, cap)| cap.to_owned())
            .chain([self.key_cap(chord.key())])
            .collect()
    }

    fn key_cap(self, key: Key) -> String {
        let cap = match key {
            Key::Char(c) => return c.to_string(),
            Key::Left => "←",
            Key::Right => "→",
            Key::Up => "↑",
            Key::Down => "↓",
            Key::Enter if self.is_mac() => "↩",
            Key::Tab if self.is_mac() => "⇥",
            Key::Backspace if self.is_mac() => "⌫",
            Key::Delete if self.is_mac() => "⌦",
            Key::Home if self.is_mac() => "↖",
            Key::End if self.is_mac() => "↘",
            Key::PageUp if self.is_mac() => "⇞",
            Key::PageDown if self.is_mac() => "⇟",
            Key::PageUp => "Page Up",
            Key::PageDown => "Page Down",
            named => return named.to_string(),
        };
        cap.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const LISTS: [&str; 8] = [
        MAC_SYSTEM,
        WINDOWS_SYSTEM,
        LINUX_SYSTEM,
        MAC_BROWSER,
        BROWSER,
        MAC_APP,
        WINDOWS_APP,
        LINUX_APP,
    ];

    /// The lists are compared as text, so a key written another way would never be found.
    #[test]
    fn the_tables_write_every_key_as_it_is_stored() {
        for list in LISTS {
            let mut seen = BTreeSet::new();
            for text in list.split(' ') {
                assert_eq!(text.parse::<Chord>().map(|c| c.to_string()).as_deref(), Ok(text));
                assert!(seen.insert(text), "{text} twice");
            }
        }
        for (command, cells) in DEFAULTS {
            for text in cells
                .iter()
                .flat_map(|cell| cell.split(' '))
                .filter(|t| !t.is_empty())
            {
                let read = text.parse::<Chord>().map(|c| c.to_string());
                assert_eq!(read.as_deref(), Ok(text), "{command:?}");
            }
        }
    }

    #[test]
    fn the_defaults_have_every_command_once_and_every_key_once() {
        assert_eq!(DEFAULTS.map(|(command, _)| command), ShortcutCommand::ALL);
        for column in 0..5 {
            let mut seen = BTreeSet::new();
            for (command, cells) in DEFAULTS {
                for text in cells[column].split(' ').filter(|t| !t.is_empty()) {
                    assert!(seen.insert(text), "{text} for {command:?} too");
                }
            }
        }
        // No Downloads on the web, so no key for it either.
        assert!(Platform::Web.defaults(Downloads).is_empty());
        assert!(Platform::WebMac.defaults(Downloads).is_empty());
    }

    #[test]
    fn a_build_knows_its_own_platform() {
        let expected = match std::env::consts::OS {
            "macos" => Some(Platform::MacOs),
            "windows" => Some(Platform::Windows),
            "linux" => Some(Platform::Linux),
            _ => Platform::current(),
        };
        assert_eq!(Platform::current(), expected);
        assert_eq!(Platform::web(true), Platform::WebMac);
        assert_eq!(Platform::web(false), Platform::Web);
    }
}
