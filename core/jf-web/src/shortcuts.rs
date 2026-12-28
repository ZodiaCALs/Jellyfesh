//! Shortcut keys (ADR-0052) in the browser. The commands, the keys each has, the rules and the
//! recorder's answers are `jf_plugin_model::shortcuts`, which every app shares; what is the
//! browser's own is how a `keydown` event says which key was pressed. With Shift, or with ⌥ on a
//! Mac, its `key` is another character than the key types alone, and only some browsers tell the
//! layout.

use jf_plugin_model::schema::{Profile, SettingsSchema};
use jf_plugin_model::shortcuts::{
    self, ChosenShortcuts, Platform, PressedKey, ShortcutAnswer, ShortcutChoice, ShortcutCommand, ShortcutRow,
};
use serde::Deserialize;
use serde_json::Value;

/// A `keydown` event, by its properties.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct KeyEvent {
    pub key: String,
    pub code: String,
    /// `ctrlKey`, `metaKey`, `altKey` and `shiftKey`.
    pub ctrl: bool,
    pub meta: bool,
    pub alt: bool,
    pub shift: bool,
    /// `getModifierState('AltGraph')`.
    pub alt_graph: bool,
    /// What the key types alone: the entry for `code` in `navigator.keyboard.getLayoutMap()`, or
    /// nothing where the browser has no such map (Firefox, Safari).
    pub layout: String,
}

/// The key `event` is, as [`shortcuts::command_for`] and [`ShortcutChoice::Press`] take it.
///
/// Where the browser does not tell the layout, a symbol typed with Shift is read as on a US
/// keyboard if it is the one that keyboard has there, and with ⌥ on a Mac a key is what a US
/// keyboard has in its place. Such a key may show the wrong character on another layout, and still
/// works, as the recorder and the page read it the same way.
pub fn pressed(event: &KeyEvent, mac: bool) -> PressedKey {
    let place = us_key(&event.code);
    let place_alone = place.map(|(alone, _)| alone);
    let typed = single(&event.key);
    let layout = single(&event.layout);
    // ⌥ gives keys other characters on a Mac. Elsewhere Alt changes nothing, and AltGr does: what
    // it types is text. (On a Mac some browsers call ⌥ AltGraph.)
    let option = mac && event.alt;
    let text = event.alt_graph && !mac;
    let named = || event.key.clone();
    let key = match typed {
        _ if event.code == "Space" => "Space".to_owned(),
        // Whatever is held, a Latin letter or a digit is the key's own.
        Some(c) if c.is_ascii_alphanumeric() => c.to_string(),
        Some(_) if text => String::new(),
        Some(c) => layout
            .or_else(|| place_alone.filter(|_| option))
            .or_else(|| {
                place
                    .filter(|(alone, shifted)| event.shift && (*shifted == c || alone.is_ascii_digit()))
                    .map(|(alone, _)| alone)
            })
            .unwrap_or(c)
            .to_string(),
        // A key that waits for the next one to type a letter with an accent, as ⌥E on a Mac.
        None if event.key == "Dead" => layout
            .or_else(|| place_alone.filter(|_| option))
            .map_or_else(named, String::from),
        None => named(),
    };
    // The number row has its digits alone or with Shift, whatever else it types (AZERTY).
    let digit = place_alone.filter(char::is_ascii_digit);
    let shifted = typed.filter(|_| event.shift && !option).or(digit);
    PressedKey {
        ctrl: event.ctrl,
        cmd: event.meta,
        alt: event.alt,
        shift: event.shift,
        key,
        shifted: shifted.map(String::from).unwrap_or_default(),
        latin: place_alone.map(String::from).unwrap_or_default(),
    }
}

/// The only character of `text`, if it is one.
fn single(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

/// What the key at `code` types on a US keyboard, alone and with Shift.
fn us_key(code: &str) -> Option<(char, char)> {
    if let Some(letter) = code.strip_prefix("Key").and_then(single) {
        return Some((letter.to_ascii_lowercase(), letter));
    }
    let digit = code.strip_prefix("Digit").and_then(single);
    if let Some(digit) = digit {
        let shifted = ")!@#$%^&*(".chars().nth(digit.to_digit(10)? as usize)?;
        return Some((digit, shifted));
    }
    Some(match code {
        "Backquote" => ('`', '~'),
        "Minus" => ('-', '_'),
        "Equal" => ('=', '+'),
        "BracketLeft" => ('[', '{'),
        "BracketRight" => (']', '}'),
        "Backslash" => ('\\', '|'),
        "Semicolon" => (';', ':'),
        "Quote" => ('\'', '"'),
        "Comma" => (',', '<'),
        "Period" => ('.', '>'),
        "Slash" => ('/', '?'),
        _ => return None,
    })
}

/// The keys a plugin's shortcut settings choose (`"format": "shortcut"`, plugin API 1.7): its
/// schema as the package wrote it, and its settings.
pub fn chosen(schema: &str, settings: &Value) -> ChosenShortcuts {
    SettingsSchema::parse_with(schema, Profile::LATEST)
        .map(|schema| schema.shortcuts(settings))
        .unwrap_or_default()
}

/// The rows of a plugin's shortcut settings in its form (the core's `plugin_shortcuts`).
pub fn rows(schema: &str, settings: &Value, mac: bool) -> Vec<ShortcutRow> {
    SettingsSchema::parse_with(schema, Profile::LATEST)
        .map(|schema| shortcuts::rows(&schema, settings, Platform::web(mac)))
        .unwrap_or_default()
}

/// What comes of `choice` for `command` in that form (the core's `choose_shortcut`).
pub fn choose(
    schema: &str,
    settings: &Value,
    mac: bool,
    command: ShortcutCommand,
    choice: &ShortcutChoice,
) -> ShortcutAnswer {
    SettingsSchema::parse_with(schema, Profile::LATEST).map_or(ShortcutAnswer::Cancelled, |schema| {
        shortcuts::choose(&schema, settings, Platform::web(mac), command, choice)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SCHEMA: &str = r#"{ "type": "object", "properties": {
        "like_key": { "type": "string", "format": "shortcut", "x-jf-command": "like", "default": "" },
        "downloads_key": { "type": "string", "format": "shortcut", "x-jf-command": "downloads", "default": "" },
        "play_key": { "type": "string", "format": "shortcut", "x-jf-command": "play_pause", "default": "" }
    } }"#;

    /// An event of `key` at `code`; `held` has a letter for each modifier (Ctrl, Meta, Alt, Shift
    /// and AltGraph), and `layout` is what the layout map says, or nothing.
    fn event(held: &str, key: &str, code: &str, layout: &str) -> KeyEvent {
        KeyEvent {
            key: key.into(),
            code: code.into(),
            ctrl: held.contains('c'),
            meta: held.contains('m'),
            alt: held.contains('a'),
            shift: held.contains('s'),
            alt_graph: held.contains('g'),
            layout: layout.into(),
        }
    }

    /// The key that is stored when `event` is recorded for Like.
    fn recorded(event: &KeyEvent, mac: bool) -> String {
        let choice = ShortcutChoice::Press {
            key: pressed(event, mac),
        };
        match choose(SCHEMA, &json!({}), mac, ShortcutCommand::Like, &choice) {
            ShortcutAnswer::Done { changes } => changes[0].value.clone(),
            ShortcutAnswer::Refused { chord, reason } => {
                format!("{reason:?} {}", chord.map(|c| c.text).unwrap_or_default())
            }
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn a_keydown_event_says_which_key_it_is() {
        for (held, key, code, layout, expected) in [
            // The same key with and without the layout map.
            ("", "k", "KeyK", "k", "K"),
            ("", "K", "KeyK", "", "K"),
            ("s", "K", "KeyK", "k", "Shift+K"),
            ("s", "K", "KeyK", "", "Shift+K"),
            ("s", "!", "Digit1", "1", "Shift+1"),
            ("s", "!", "Digit1", "", "Shift+1"),
            ("s", "<", "Comma", ",", "Shift+,"),
            ("s", "<", "Comma", "", "Shift+,"),
            ("s", " ", "Space", "", "Shift+Space"),
            ("c", "F8", "F8", "", "Ctrl+F8"),
            ("s", "1", "Numpad1", "", "Shift+1"),
            // A German keyboard: Shift+7 types /, and its - is where a US keyboard has /.
            ("s", "/", "Digit7", "7", "Shift+7"),
            ("s", "/", "Digit7", "", "Shift+7"),
            ("s", "_", "Slash", "-", "Shift+-"),
            ("s", "_", "Slash", "", "Shift+_"),
            ("", "ö", "Semicolon", "ö", "Ö"),
            ("a", "ö", "Semicolon", "", "Alt+Ö"),
            // A French one: the digits need Shift, and A is where a US keyboard has Q.
            ("", "&", "Digit1", "&", "1"),
            ("", "&", "Digit1", "", "1"),
            ("s", "1", "Digit1", "&", "Shift+1"),
            ("s", "1", "Digit1", "", "Shift+1"),
            ("", "a", "KeyQ", "a", "A"),
            // A Russian one: the Latin letter of the key, as in the systems' own shortcuts.
            ("a", "л", "KeyK", "л", "Alt+K"),
            ("as", "Л", "KeyK", "", "Alt+Shift+K"),
            // AltGr types text; the browser may say it for Ctrl+Alt too.
            ("cag", "€", "KeyE", "e", "UnknownKey "),
            ("g", "@", "KeyQ", "q", "UnknownKey "),
            ("cag", "k", "KeyK", "k", "Ctrl+Alt+K"),
            // A dead key and an input method at work are no keys to record.
            ("", "Dead", "BracketLeft", "", "UnknownKey "),
            ("", "Process", "KeyK", "k", "UnknownKey "),
            ("", "", "", "", "UnknownKey "),
            // Only modifiers so far.
            ("s", "Shift", "ShiftLeft", "", "Waiting"),
            ("c", "Control", "ControlLeft", "", "Waiting"),
            ("cag", "AltGraph", "AltRight", "", "Waiting"),
        ] {
            let event = event(held, key, code, layout);
            assert_eq!(recorded(&event, false), expected, "{event:?}");
        }
    }

    /// ⌥ gives keys other characters on a Mac: the layout map says what they are, or the key's
    /// place where there is none.
    #[test]
    fn option_on_a_mac_changes_no_key() {
        for (held, key, code, layout, expected) in [
            ("a", "˚", "KeyK", "k", "Alt+K"),
            ("a", "˚", "KeyK", "", "Alt+K"),
            ("as", "\u{f8ff}", "KeyK", "", "Alt+Shift+K"),
            ("mag", "˚", "KeyK", "k", "Cmd+Alt+K"),
            ("a", "Dead", "KeyE", "e", "Alt+E"),
            ("a", "Dead", "KeyE", "", "Alt+E"),
            ("a", "¡", "Digit1", "1", "Alt+1"),
            ("as", "⁄", "Digit1", "", "Alt+Shift+1"),
            ("as", "\u{a0}", "Space", "", "Alt+Shift+Space"),
            // A French keyboard, whose A is where a US keyboard has Q.
            ("a", "æ", "KeyQ", "a", "Alt+A"),
            ("a", "\u{f8ff}", "Digit1", "&", "Alt+1"),
            // With ⌘ held the system gives the Latin letter of a Russian keyboard itself.
            ("ma", "л", "KeyK", "л", "Cmd+Alt+K"),
            ("ms", "k", "KeyK", "л", "Cmd+Shift+K"),
            ("", "Dead", "BracketLeft", "", "UnknownKey "),
            ("m", "Meta", "MetaLeft", "", "Waiting"),
        ] {
            let event = event(held, key, code, layout);
            assert_eq!(recorded(&event, true), expected, "{event:?}");
        }
    }

    #[test]
    fn a_keydown_event_gives_its_command() {
        let command = |mac, event: &KeyEvent, typing| {
            let keys = shortcuts::resolve(Platform::web(mac), &ChosenShortcuts::default());
            shortcuts::command_for(&keys, &pressed(event, mac), typing)
        };
        let mini = event("ma", "µ", "KeyM", "");
        assert_eq!(command(true, &mini, false), Some(ShortcutCommand::MiniPlayer));
        let mini = event("c", "m", "KeyM", "m");
        assert_eq!(command(false, &mini, false), Some(ShortcutCommand::MiniPlayer));
        // With Caps Lock on, T is still Show Translations; in a text field it is a letter.
        let t = event("", "T", "KeyT", "");
        assert_eq!(command(false, &t, false), Some(ShortcutCommand::Translations));
        assert_eq!(command(false, &t, true), None);
        let esc = event("", "Escape", "Escape", "");
        assert_eq!(command(false, &esc, true), Some(ShortcutCommand::Back));
        // An event as the page passes it, with only what it knows.
        let event: KeyEvent = serde_json::from_str(r#"{ "key": "ArrowRight", "ctrl": true }"#).unwrap();
        assert_eq!(command(false, &event, false), Some(ShortcutCommand::Next));
    }

    #[test]
    fn a_plugins_form_has_a_row_for_each_command_of_the_page() {
        let settings = json!({ "like_key": "Space", "downloads_key": "D" });
        let rows = rows(SCHEMA, &settings, false);
        let settings_of: Vec<_> = rows.iter().map(|r| r.setting.as_str()).collect();
        assert_eq!(settings_of, ["play_key", "like_key"], "the page has no Downloads");
        assert!(
            rows[0].shortcut.chords.is_empty(),
            "Like has the space bar: {rows:?}"
        );
        assert_eq!(rows[1].shortcut.chords[0].text, "Space");
        assert_eq!(
            chosen(SCHEMA, &settings)
                .get(ShortcutCommand::Downloads)
                .to_string(),
            "D"
        );
        // A schema that cannot be read has no keys, no rows and no recorder.
        assert!(chosen("{", &settings).is_empty());
        assert!(super::rows("{", &settings, false).is_empty());
        assert_eq!(
            choose(
                "{",
                &settings,
                false,
                ShortcutCommand::Like,
                &ShortcutChoice::NoKey
            ),
            ShortcutAnswer::Cancelled
        );
    }
}
