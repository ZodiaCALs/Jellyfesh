//! A key and the modifiers held with it, and the text it is stored as.
//!
//! The text names the modifiers, then the key, with `+` between them: `Ctrl+Shift+K`,
//! `Cmd+Alt+M`, `Space`, `F5`, `Left`. It says the same on every platform; how a chord looks on one
//! is [`super::Platform::caps`].

use std::fmt;
use std::str::FromStr;

/// Longest text read as a chord, in bytes: every chord there is fits several times over.
pub const MAX_CHORD_TEXT: usize = 64;

/// The keys held down with a chord's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    /// ⌘ on a Mac, the Windows or Super key elsewhere.
    pub cmd: bool,
    /// ⌥ on a Mac.
    pub alt: bool,
    pub shift: bool,
}

/// A chord's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// A key that types a character: the one it types alone on the person's layout, with letters
    /// as capitals.
    Char(char),
    /// F1 to F24.
    F(u8),
    Space,
    Enter,
    Tab,
    Esc,
    Backspace,
    Delete,
    Insert,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

impl Key {
    /// The keys read by a name.
    const NAMED: [Key; 16] = [
        Key::Space,
        Key::Enter,
        Key::Tab,
        Key::Esc,
        Key::Backspace,
        Key::Delete,
        Key::Insert,
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Char('+'),
    ];

    /// The name that is stored, then the others it is read by; none for a key that is stored as
    /// its character or its number.
    fn names(self) -> &'static [&'static str] {
        match self {
            Key::Space => &["Space", "Spacebar"],
            Key::Enter => &["Enter", "Return"],
            Key::Tab => &["Tab"],
            Key::Esc => &["Esc", "Escape"],
            Key::Backspace => &["Backspace"],
            Key::Delete => &["Delete", "Del"],
            Key::Insert => &["Insert", "Ins"],
            Key::Left => &["Left", "ArrowLeft"],
            Key::Right => &["Right", "ArrowRight"],
            Key::Up => &["Up", "ArrowUp"],
            Key::Down => &["Down", "ArrowDown"],
            Key::Home => &["Home"],
            Key::End => &["End"],
            Key::PageUp => &["PageUp", "PgUp"],
            Key::PageDown => &["PageDown", "PgDn"],
            // `+` separates, so the key has a name too.
            Key::Char('+') => &["Plus"],
            Key::Char(_) | Key::F(_) => &[],
        }
    }

    /// The key called `name` (`Space`, `Left`, `F5`), in any letter case.
    pub fn named(name: &str) -> Option<Key> {
        let known = Key::NAMED
            .into_iter()
            .find(|key| key.names().iter().any(|n| n.eq_ignore_ascii_case(name)));
        if known.is_some() {
            return known;
        }
        let number = name.strip_prefix(['F', 'f'])?;
        if number.starts_with('0') || !number.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        number.parse().ok().map(Key::F).filter(|key| key.exists())
    }

    /// The key that types `c` alone, if a key does: a letter (as a capital), a digit, a symbol or
    /// a space. Full-width characters, which some input methods type, are read as the plain ones.
    pub fn typing(c: char) -> Option<Key> {
        let c = match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(c) - 0xfee0)?,
            '\u{3000}' => ' ',
            c => c,
        };
        match c {
            ' ' => Some(Key::Space),
            c => is_typed(c).then(|| Key::Char(capital(c))),
        }
    }

    /// Whether keyboards have it: F1 to F24 are all the F keys there are.
    fn exists(self) -> bool {
        !matches!(self, Key::F(number) if !(1..=24).contains(&number))
    }
}

impl fmt::Display for Key {
    /// The name it is stored by.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.names().first(), self) {
            (Some(name), _) => f.write_str(name),
            (None, Key::F(number)) => write!(f, "F{number}"),
            (None, Key::Char(c)) => write!(f, "{c}"),
            (None, key) => write!(f, "{key:?}"),
        }
    }
}

/// Whether some keyboard has a key that types `c`: letters and digits of every script, ASCII's
/// symbols, and the ones other layouts add. Nothing invisible, no accent that waits for its
/// letter, and no private character (AppKit gives the arrow keys such ones).
fn is_typed(c: char) -> bool {
    let unseen = matches!(
        c,
        '\u{300}'..='\u{36f}' | '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{ffa0}'
    );
    (c.is_alphanumeric() && !unseen)
        || c.is_ascii_punctuation()
        || matches!(c, '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{bf}' | '×' | '÷')
        || matches!(c, '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205e}' | '\u{20a0}'..='\u{20c0}')
        || matches!(c, '\u{3001}' | '\u{3002}' | '\u{300c}' | '\u{300d}')
}

/// `c` as a capital letter, when that is one character for the same letter: `k` is `K`, while `ß`,
/// `ı` and `ς`, which have keys of their own on German, Turkish and Greek layouts, stay as they are.
fn capital(c: char) -> char {
    let small = single(c.to_lowercase()).unwrap_or(c);
    single(small.to_uppercase())
        .filter(|capital| single(capital.to_lowercase()) == Some(small))
        .unwrap_or(small)
}

/// The only character of `chars`, if it is one.
pub(super) fn single(mut chars: impl Iterator<Item = char>) -> Option<char> {
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

/// The modifier with this name, in any letter case.
fn modifier(name: &str) -> Option<fn(&mut Modifiers) -> &mut bool> {
    let named = |names: &[&str]| names.iter().any(|n| n.eq_ignore_ascii_case(name));
    if named(&["Ctrl", "Control", "⌃"]) {
        Some(|held| &mut held.ctrl)
    } else if named(&["Cmd", "Command", "⌘", "Meta", "Super", "Win", "Windows"]) {
        Some(|held| &mut held.cmd)
    } else if named(&["Alt", "Option", "Opt", "⌥"]) {
        Some(|held| &mut held.alt)
    } else if named(&["Shift", "⇧"]) {
        Some(|held| &mut held.shift)
    } else {
        None
    }
}

/// Whether `name` is a key that is only held with others, by the names toolkits give it: pressing
/// it starts a chord and is none itself.
pub(super) fn is_modifier(name: &str) -> bool {
    const LOCKS: [&str; 9] = [
        "AltGraph",
        "AltGr",
        "OS",
        "Hyper",
        "Fn",
        "FnLock",
        "CapsLock",
        "NumLock",
        "ScrollLock",
    ];
    modifier(name).is_some() || LOCKS.iter().any(|lock| lock.eq_ignore_ascii_case(name))
}

/// Modifiers and one key: what a shortcut key is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chord {
    modifiers: Modifiers,
    key: Key,
}

impl Chord {
    /// `key` with `modifiers`, a character as [`Key::typing`] has it. `None` for a character no
    /// key types and an F key no keyboard has.
    pub fn new(modifiers: Modifiers, key: Key) -> Option<Chord> {
        let key = match key {
            Key::Char(c) => Key::typing(c)?,
            key => key,
        };
        key.exists().then_some(Chord { modifiers, key })
    }

    pub fn modifiers(self) -> Modifiers {
        self.modifiers
    }

    pub fn key(self) -> Key {
        self.key
    }
}

impl fmt::Display for Chord {
    /// The stored text: Ctrl, Cmd, Alt and Shift in this order, then the key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.modifiers.ctrl, "Ctrl+"),
            (self.modifiers.cmd, "Cmd+"),
            (self.modifiers.alt, "Alt+"),
            (self.modifiers.shift, "Shift+"),
        ] {
            if held {
                f.write_str(name)?;
            }
        }
        self.key.fmt(f)
    }
}

/// Why a text is no chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ChordError {
    #[error("it is longer than a key's name can be")]
    TooLong,
    #[error("it names no key")]
    NoKey,
    #[error("it names a modifier nobody knows")]
    UnknownModifier,
    #[error("it names a modifier twice")]
    RepeatedModifier,
    #[error("it names a key nobody knows")]
    UnknownKey,
}

impl FromStr for Chord {
    type Err = ChordError;

    /// Reads a chord: its modifiers in any order, by any of their names (`Control`, `Option`, `⌘`)
    /// and at most once each, then one key. Letter case does not matter.
    fn from_str(text: &str) -> Result<Chord, ChordError> {
        if text.len() > MAX_CHORD_TEXT {
            return Err(ChordError::TooLong);
        }
        let text = text.trim();
        // A `+` at the end is the key itself: `+`, `Ctrl++`.
        let (held, key) = match text.strip_suffix('+') {
            Some("") => (None, "+"),
            Some(rest) => (Some(rest.strip_suffix('+').ok_or(ChordError::NoKey)?), "+"),
            None => match text.rsplit_once('+') {
                Some((held, key)) => (Some(held), key.trim()),
                None => (None, text),
            },
        };
        let mut modifiers = Modifiers::default();
        for name in held.into_iter().flat_map(|held| held.split('+')) {
            let held = modifier(name.trim()).ok_or(ChordError::UnknownModifier)?;
            if std::mem::replace(held(&mut modifiers), true) {
                return Err(ChordError::RepeatedModifier);
            }
        }
        if key.is_empty() || is_modifier(key) {
            return Err(ChordError::NoKey);
        }
        let key = match single(key.chars()) {
            Some(c) => Key::typing(c),
            None => Key::named(key),
        };
        Ok(Chord {
            modifiers,
            key: key.ok_or(ChordError::UnknownKey)?,
        })
    }
}
