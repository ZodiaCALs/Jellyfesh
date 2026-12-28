use std::collections::BTreeSet;

use proptest::prelude::*;

use super::*;

const PLATFORMS: [Platform; 5] = [
    Platform::MacOs,
    Platform::Windows,
    Platform::Linux,
    Platform::WebMac,
    Platform::Web,
];

fn chord(text: &str) -> Chord {
    text.parse().unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// Choices from `command text` pairs.
fn chosen(pairs: &[(ShortcutCommand, &str)]) -> ChosenShortcuts {
    let mut chosen = ChosenShortcuts::default();
    for (command, text) in pairs {
        chosen.set(*command, text.parse().unwrap());
    }
    chosen
}

/// The texts of the keys `command` has.
fn keys(shortcuts: &[Shortcut], command: ShortcutCommand) -> Vec<&str> {
    let shortcut = shortcuts.iter().find(|s| s.command == command).unwrap();
    shortcut.chords.iter().map(|c| c.text.as_str()).collect()
}

fn changed(shortcuts: &[Shortcut], command: ShortcutCommand) -> bool {
    shortcuts.iter().find(|s| s.command == command).unwrap().changed
}

// ---- commands ----

#[test]
fn commands_keep_their_ids_their_order_and_their_groups() {
    let listed: Vec<String> = ShortcutCommand::ALL
        .into_iter()
        .map(|command| format!("{:?} {}", command.group(), command.id()))
        .collect();
    assert_eq!(
        listed,
        [
            "Playback play_pause",
            "Playback stop",
            "Playback next",
            "Playback previous",
            "Playback skip_forward",
            "Playback skip_back",
            "Playback volume_up",
            "Playback volume_down",
            "Playback mute",
            "Playback shuffle",
            "Playback repeat",
            "Playback like",
            "View now_playing",
            "View lyrics",
            "View queue",
            "View translations",
            "View desktop_lyrics",
            "View mini_player",
            "View refresh",
            "Go home",
            "Go for_you",
            "Go albums",
            "Go artists",
            "Go songs",
            "Go playlists",
            "Go favourites",
            "Go downloads",
            "Go search",
            "Go sources",
            "Go settings",
            "Go back",
        ]
    );
    for command in ShortcutCommand::ALL {
        assert_eq!(ShortcutCommand::from_id(command.id()), Some(command));
        assert_eq!(serde_json::to_value(command).unwrap(), command.id());
    }
    assert_eq!(ShortcutCommand::from_id("quit"), None);
    // Jellyfesh Web has no Downloads place; every other app has every command.
    for platform in PLATFORMS {
        let web = matches!(platform, Platform::Web | Platform::WebMac);
        let has = platform.commands().any(|c| c == ShortcutCommand::Downloads);
        assert_eq!(has, !web, "{platform:?}");
        assert_eq!(platform.commands().count(), if web { 30 } else { 31 });
    }
}

// ---- chords ----

#[test]
fn chords_are_read_by_every_name_and_stored_by_one() {
    for (text, stored) in [
        ("Ctrl+Shift+K", "Ctrl+Shift+K"),
        ("shift+ctrl+k", "Ctrl+Shift+K"),
        ("SHIFT + CONTROL + k", "Ctrl+Shift+K"),
        ("Alt+Cmd+m", "Cmd+Alt+M"),
        ("option+command+M", "Cmd+Alt+M"),
        ("⌥+⌘+M", "Cmd+Alt+M"),
        ("⇧+⌃+⌘+⌥+x", "Ctrl+Cmd+Alt+Shift+X"),
        ("Win+E", "Cmd+E"),
        ("super+e", "Cmd+E"),
        ("space", "Space"),
        ("Spacebar", "Space"),
        ("  F5 ", "F5"),
        ("f24", "F24"),
        ("Left", "Left"),
        ("ctrl+arrowleft", "Ctrl+Left"),
        ("Escape", "Esc"),
        ("Return", "Enter"),
        ("ctrl+pgup", "Ctrl+PageUp"),
        ("Ctrl+,", "Ctrl+,"),
        ("Ctrl+-", "Ctrl+-"),
        ("+", "Plus"),
        ("Ctrl++", "Ctrl+Plus"),
        ("ctrl+plus", "Ctrl+Plus"),
        ("Ctrl+Shift++", "Ctrl+Shift+Plus"),
        // Letters mean the person's letter, whichever script and keyboard it is on.
        ("cmd+ö", "Cmd+Ö"),
        ("cmd+Ñ", "Cmd+Ñ"),
        ("Ctrl+ß", "Ctrl+ß"),
        ("Ctrl+ẞ", "Ctrl+ß"),
        ("Ctrl+ı", "Ctrl+ı"),
        ("Ctrl+i", "Ctrl+I"),
        ("Ctrl+ф", "Ctrl+Ф"),
        // An input method's full-width letters are the plain ones.
        ("Ctrl+ｋ", "Ctrl+K"),
        ("１", "1"),
        ("7", "7"),
    ] {
        assert_eq!(
            text.parse::<Chord>().map(|c| c.to_string()).as_deref(),
            Ok(stored)
        );
        assert_eq!(chord(stored).to_string(), stored);
    }
}

#[test]
fn texts_that_are_no_chord_are_refused() {
    use ChordError::*;
    for (text, error) in [
        ("", NoKey),
        ("   ", NoKey),
        ("Ctrl", NoKey),
        ("Ctrl+", NoKey),
        ("Ctrl+Shift", NoKey),
        ("⌘", NoKey),
        ("Ctrl+ +", NoKey),
        ("CapsLock", NoKey),
        ("+K", UnknownModifier),
        ("++", UnknownModifier),
        ("K+Ctrl+S", UnknownModifier),
        ("Ctrl++K", UnknownModifier),
        ("Ctrl-K", UnknownKey),
        ("Ctrl+Ctrl+K", RepeatedModifier),
        ("Ctrl+Control+K", RepeatedModifier),
        ("Cmd+Win+K", RepeatedModifier),
        ("Ctrl+KK", UnknownKey),
        ("F0", UnknownKey),
        ("F05", UnknownKey),
        ("F25", UnknownKey),
        ("F-1", UnknownKey),
        ("F999", UnknownKey),
        ("MediaPlayPause", UnknownKey),
        ("Dead", UnknownKey),
        ("Ctrl+\u{7}", UnknownKey),
        ("Ctrl+\u{200b}", UnknownKey),
        ("Ctrl+\u{301}", UnknownKey),
        // How AppKit writes the up arrow.
        ("Ctrl+\u{f700}", UnknownKey),
        ("Ctrl+🎵", UnknownKey),
    ] {
        assert_eq!(text.parse::<Chord>(), Err(error), "{text:?}");
    }
    assert_eq!("Ctrl+".repeat(20).parse::<Chord>(), Err(TooLong));
    assert_eq!(Chord::new(Modifiers::default(), Key::F(25)), None);
    assert_eq!(Chord::new(Modifiers::default(), Key::Char('\n')), None);
    assert_eq!(
        Chord::new(Modifiers::default(), Key::Char(' ')).map(Chord::key),
        Some(Key::Space)
    );
}

fn any_key() -> impl Strategy<Value = Key> {
    prop_oneof![
        any::<char>().prop_filter_map("a key types it", Key::typing),
        prop::char::range('!', '~').prop_filter_map("a key types it", Key::typing),
        (1_u8..=24).prop_map(Key::F),
        prop::sample::select(vec![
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
        ]),
    ]
}

fn any_chord() -> impl Strategy<Value = Chord> {
    (any::<[bool; 4]>(), any_key()).prop_map(|([ctrl, cmd, alt, shift], key)| {
        let held = Modifiers {
            ctrl,
            cmd,
            alt,
            shift,
        };
        Chord::new(held, key).unwrap()
    })
}

proptest! {
    #[test]
    fn any_text_is_read_without_a_panic(text in any::<String>()) {
        if let Ok(chord) = text.parse::<Chord>() {
            prop_assert_eq!(chord.to_string().parse::<Chord>(), Ok(chord));
        }
        if let Ok(choice) = text.parse::<Chosen>() {
            prop_assert_eq!(choice.to_string().parse::<Chosen>(), Ok(choice));
        }
    }

    #[test]
    fn texts_like_chords_are_read_without_a_panic(text in "([A-Za-z⌘⇧]{0,8} ?\\+ ?){0,4}.{0,6}") {
        if let Ok(chord) = text.parse::<Chord>() {
            prop_assert_eq!(chord.to_string().parse::<Chord>(), Ok(chord));
        }
    }

    #[test]
    fn a_chord_comes_back_from_its_text(chord in any_chord()) {
        let text = chord.to_string();
        prop_assert!(text.len() <= MAX_CHORD_TEXT);
        prop_assert_eq!(text.parse::<Chord>(), Ok(chord), "{}", text);
        prop_assert_eq!(text.to_lowercase().parse::<Chord>().map(|c| c.key()), Ok(chord.key()));
    }

    #[test]
    fn modifiers_are_read_in_any_order_and_by_any_name(
        chord in any_chord(),
        order in Just([0, 1, 2, 3]).prop_shuffle(),
        alias in 0_usize..3,
    ) {
        let held = chord.modifiers();
        let names = [
            (held.ctrl, ["Ctrl", "CONTROL", "⌃"]),
            (held.cmd, ["Cmd", "command", "⌘"]),
            (held.alt, ["Alt", "Option", "⌥"]),
            (held.shift, ["Shift", "shift", "⇧"]),
        ];
        let mut parts: Vec<String> = order
            .into_iter()
            .filter(|i| names[*i].0)
            .map(|i| names[i].1[alias].to_owned())
            .collect();
        parts.push(chord.key().to_string());
        prop_assert_eq!(parts.join(" + ").parse::<Chord>(), Ok(chord));
    }

    #[test]
    fn a_key_has_one_character_however_it_is_typed(c in any::<char>()) {
        if let Some(Key::Char(stored)) = Key::typing(c) {
            prop_assert_eq!(Key::typing(stored), Some(Key::Char(stored)));
        }
    }
}

// ---- defaults ----

/// The keys as each app had them in its own code before v0.1.2 (macOS: AppCommands.swift and
/// SharedKeyMonitor; Windows: MainWindow's accelerators and OnRootPreviewKeyDown; Linux:
/// install_actions and ui/keys.rs; the web: App.svelte). They change only when the owner says so.
#[test]
fn the_defaults_are_the_keys_the_apps_had() {
    let golden = |platform: Platform| -> Vec<String> {
        resolve(platform, &ChosenShortcuts::default())
            .into_iter()
            .filter(|shortcut| !shortcut.chords.is_empty())
            .map(|shortcut| {
                assert!(!shortcut.changed);
                let texts: Vec<&str> = shortcut.chords.iter().map(|c| c.text.as_str()).collect();
                format!("{}: {}", shortcut.command.id(), texts.join(" | "))
            })
            .collect()
    };
    assert_eq!(
        golden(Platform::MacOs),
        [
            "play_pause: Space",
            "stop: Cmd+.",
            "next: Cmd+Right",
            "previous: Cmd+Left",
            "skip_forward: Shift+Right | Cmd+Alt+Right",
            "skip_back: Shift+Left | Cmd+Alt+Left",
            "volume_up: Cmd+Up",
            "volume_down: Cmd+Down",
            "mute: Cmd+Alt+Down",
            "now_playing: Cmd+L",
            "lyrics: Cmd+Alt+L",
            "queue: Cmd+Alt+U",
            "translations: Cmd+Alt+T",
            "mini_player: Cmd+Alt+M",
            "refresh: Cmd+R",
            "home: Cmd+1",
            "albums: Cmd+2",
            "artists: Cmd+3",
            "songs: Cmd+4",
            "playlists: Cmd+5",
            "favourites: Cmd+6",
            "downloads: Cmd+7",
            "search: Cmd+F",
            "sources: Cmd+8",
            "settings: Cmd+,",
            "back: Esc",
        ]
    );
    assert_eq!(
        golden(Platform::Windows),
        [
            "play_pause: Space | Ctrl+P",
            "next: Ctrl+Right",
            "previous: Ctrl+Left | Ctrl+B",
            "skip_forward: Shift+Right",
            "skip_back: Shift+Left",
            "volume_up: Ctrl+Up | F10",
            "volume_down: Ctrl+Down | F9",
            "mute: F8",
            "shuffle: Ctrl+H",
            "repeat: Ctrl+T",
            "now_playing: Ctrl+L",
            "translations: Ctrl+Shift+T",
            "mini_player: Ctrl+M",
            "refresh: Ctrl+R | F5",
            "search: Ctrl+F | Ctrl+E",
            "settings: Ctrl+,",
            "back: Esc | Alt+Left",
        ]
    );
    assert_eq!(
        golden(Platform::Linux),
        [
            "play_pause: Space",
            "next: Ctrl+Right",
            "previous: Ctrl+Left",
            "skip_forward: Shift+Right",
            "skip_back: Shift+Left",
            "volume_up: Ctrl+Up",
            "volume_down: Ctrl+Down",
            "shuffle: Ctrl+S",
            "repeat: Ctrl+R",
            "now_playing: Ctrl+P",
            "lyrics: Ctrl+L",
            "queue: Ctrl+U",
            "translations: Ctrl+T",
            "mini_player: Ctrl+M",
            "refresh: F5",
            "search: Ctrl+F",
            "settings: Ctrl+,",
            "back: Esc",
        ]
    );
    let web = [
        "play_pause: Space",
        "next: Ctrl+Right",
        "previous: Ctrl+Left",
        "skip_forward: Shift+Right",
        "skip_back: Shift+Left",
        "volume_up: Ctrl+Up",
        "volume_down: Ctrl+Down",
        "shuffle: Ctrl+S",
        "repeat: Ctrl+R",
        "now_playing: Ctrl+P",
        "lyrics: Ctrl+L",
        "queue: Ctrl+U",
        "translations: T",
        "mini_player: Ctrl+M",
        "refresh: Shift+R",
        "search: Ctrl+F",
        "settings: Ctrl+,",
        "back: Esc",
    ];
    assert_eq!(golden(Platform::Web), web);
    // A page in a Mac's browser takes ⌘ and Ctrl alike, and ⌥ with them for the mini player.
    let web_mac = web.map(|line| match line.split_once(": ") {
        Some(("mini_player", _)) => "mini_player: Cmd+Alt+M | Ctrl+Alt+M".to_owned(),
        Some((command, key)) if key.starts_with("Ctrl+") => {
            format!("{command}: {} | {key}", key.replace("Ctrl", "Cmd"))
        }
        _ => line.to_owned(),
    });
    assert_eq!(golden(Platform::WebMac), web_mac);
}

/// While a text field has the focus: ⌘ and its key and the F keys on a Mac, Ctrl with a letter and
/// the F keys on Windows, Ctrl with a character and the F keys on Linux, Esc alone on the web.
#[test]
fn a_text_field_keeps_the_keys_it_types_and_moves_with() {
    let while_typing = |platform: Platform, choices: &ChosenShortcuts| -> Vec<String> {
        resolve(platform, choices)
            .into_iter()
            .flat_map(|shortcut| shortcut.chords)
            .filter(|chord| chord.while_typing)
            .map(|chord| chord.text)
            .collect()
    };
    let none = ChosenShortcuts::default();
    let mac = while_typing(Platform::MacOs, &none);
    assert_eq!(mac.len(), 24, "{mac:?}");
    assert!(mac.iter().all(|text| text.starts_with("Cmd+")));
    assert_eq!(
        while_typing(Platform::Windows, &none).join(" "),
        "Ctrl+P Ctrl+B F10 F9 F8 Ctrl+H Ctrl+T Ctrl+L Ctrl+Shift+T Ctrl+M Ctrl+R F5 Ctrl+F Ctrl+E"
    );
    assert_eq!(
        while_typing(Platform::Linux, &none).join(" "),
        "Ctrl+S Ctrl+R Ctrl+P Ctrl+L Ctrl+U Ctrl+T Ctrl+M F5 Ctrl+F Ctrl+,"
    );
    assert_eq!(while_typing(Platform::Web, &none), ["Esc"]);
    assert_eq!(while_typing(Platform::WebMac, &none), ["Esc"]);
    // Keys that type wait everywhere: a plain letter, and Alt with Ctrl (AltGr) or alone.
    for (platform, text) in [
        (Platform::MacOs, "S"),
        (Platform::MacOs, "Alt+S"),
        (Platform::MacOs, "Ctrl+S"),
        (Platform::Windows, "S"),
        (Platform::Windows, "Shift+S"),
        (Platform::Windows, "Ctrl+Alt+S"),
        (Platform::Linux, "S"),
        (Platform::Linux, "Alt+S"),
        (Platform::Linux, "Ctrl+Alt+S"),
        (Platform::Web, "S"),
        (Platform::Web, "Ctrl+Shift+S"),
    ] {
        assert!(!platform.works_while_typing(chord(text)), "{platform:?} {text}");
        assert_eq!(
            platform.refusal(chord(text), ShortcutCommand::Like),
            None,
            "{text}"
        );
    }
}

// ---- labels ----

#[test]
fn a_chord_is_shown_as_the_platform_writes_it() {
    let caps = |platform: Platform, text: &str| platform.caps(chord(text)).join(" ");
    for (text, mac, windows, linux) in [
        ("Ctrl+Shift+K", "⌃ ⇧ K", "Ctrl Shift K", "Ctrl Shift K"),
        ("Cmd+Alt+M", "⌥ ⌘ M", "Win Alt M", "Super Alt M"),
        (
            "Ctrl+Cmd+Alt+Shift+F5",
            "⌃ ⌥ ⇧ ⌘ F5",
            "Win Ctrl Alt Shift F5",
            "Super Ctrl Alt Shift F5",
        ),
        ("Cmd+Left", "⌘ ←", "Win ←", "Super ←"),
        ("Right", "→", "→", "→"),
        ("Up", "↑", "↑", "↑"),
        ("Down", "↓", "↓", "↓"),
        ("Space", "Space", "Space", "Space"),
        ("Esc", "Esc", "Esc", "Esc"),
        ("Cmd+Plus", "⌘ +", "Win +", "Super +"),
        ("Ctrl+,", "⌃ ,", "Ctrl ,", "Ctrl ,"),
        ("Ctrl+Enter", "⌃ ↩", "Ctrl Enter", "Ctrl Enter"),
        ("Ctrl+PageUp", "⌃ ⇞", "Ctrl Page Up", "Ctrl Page Up"),
        ("Ctrl+PageDown", "⌃ ⇟", "Ctrl Page Down", "Ctrl Page Down"),
        ("Ctrl+Home", "⌃ ↖", "Ctrl Home", "Ctrl Home"),
        ("Ctrl+End", "⌃ ↘", "Ctrl End", "Ctrl End"),
        ("Ctrl+Backspace", "⌃ ⌫", "Ctrl Backspace", "Ctrl Backspace"),
        ("Ctrl+Delete", "⌃ ⌦", "Ctrl Delete", "Ctrl Delete"),
        ("Ctrl+Tab", "⌃ ⇥", "Ctrl Tab", "Ctrl Tab"),
    ] {
        assert_eq!(caps(Platform::MacOs, text), mac);
        assert_eq!(caps(Platform::WebMac, text), mac);
        assert_eq!(caps(Platform::Windows, text), windows);
        assert_eq!(caps(Platform::Web, text), windows);
        assert_eq!(caps(Platform::Linux, text), linux);
    }
}

#[test]
fn an_app_gets_a_chord_in_parts() {
    let shortcuts = resolve(
        Platform::Windows,
        &chosen(&[(ShortcutCommand::Like, "Ctrl+Shift+Plus")]),
    );
    let like = shortcuts
        .iter()
        .find(|s| s.command == ShortcutCommand::Like)
        .unwrap();
    assert_eq!(
        serde_json::to_value(like).unwrap(),
        serde_json::json!({
            "command": "like",
            "group": "playback",
            "chords": [{
                "text": "Ctrl+Shift+Plus",
                "caps": ["Ctrl", "Shift", "+"],
                "ctrl": true,
                "cmd": false,
                "alt": false,
                "shift": true,
                "key": "+",
                "while_typing": false
            }],
            "changed": true
        })
    );
}

// ---- rules ----

#[test]
fn keys_that_are_needed_elsewhere_are_refused_with_the_reason() {
    use ShortcutRefusal::*;
    let refusal = |platform: Platform, text: &str| platform.refusal(chord(text), ShortcutCommand::Like);
    for (platform, reason, texts) in [
        (
            Platform::MacOs,
            System,
            "Cmd+Q Cmd+W Cmd+H Cmd+Alt+H Cmd+M Cmd+Tab Cmd+Shift+Tab Cmd+Space Ctrl+Space Cmd+` \
             Cmd+Shift+3 Cmd+Shift+4 Cmd+Shift+5 Ctrl+Up Ctrl+Left Cmd+Alt+Esc Ctrl+Cmd+Q Ctrl+F2 F11",
        ),
        (
            Platform::MacOs,
            TextEditing,
            "Cmd+C Cmd+V Cmd+X Cmd+A Cmd+Z Cmd+Shift+Z Cmd+Alt+Shift+V Cmd+Backspace Alt+Backspace \
             Delete Backspace",
        ),
        (
            Platform::MacOs,
            Navigation,
            "Tab Shift+Tab Ctrl+Tab Enter Shift+Enter Esc Left Up PageDown Home",
        ),
        (Platform::MacOs, App, "Cmd+O Cmd+Shift+O Cmd+N Cmd+J"),
        (
            Platform::Windows,
            System,
            "Alt+F4 Alt+Tab Alt+Shift+Tab Alt+Space Ctrl+Esc Ctrl+Shift+Esc Alt+Esc Cmd+K Cmd+Shift+S \
             Ctrl+Alt+Delete Ctrl+Space",
        ),
        (
            Platform::Windows,
            TextEditing,
            "Ctrl+C Ctrl+V Ctrl+X Ctrl+A Ctrl+Z Ctrl+Y Ctrl+Shift+Z Ctrl+Shift+V Ctrl+Backspace \
             Shift+Insert Ctrl+Insert Shift+Delete",
        ),
        (Platform::Windows, Navigation, "Tab Enter Esc Left Shift+F10"),
        (Platform::Windows, App, "Alt+Up Alt+Down"),
        (
            Platform::Linux,
            System,
            "Alt+F4 Alt+F2 Alt+Tab Alt+Space Cmd+L Ctrl+Alt+T Ctrl+Alt+Left Ctrl+Alt+F1 Ctrl+Alt+F12 \
             Ctrl+Alt+Delete Ctrl+Space",
        ),
        (Platform::Linux, App, "Ctrl+Q Ctrl+W Ctrl+Shift+/"),
        (
            Platform::Web,
            Browser,
            "Ctrl+W Ctrl+T Ctrl+N Ctrl+Shift+N Ctrl+Shift+T Ctrl+Shift+P Ctrl+Tab Ctrl+Shift+Tab \
             Ctrl+PageUp Ctrl+PageDown Ctrl+0 Ctrl+Plus Ctrl+- F5 F11 Alt+Left",
        ),
        (
            Platform::Web,
            System,
            "Alt+F4 Alt+Tab Cmd+K Ctrl+Alt+T Ctrl+Alt+F3 Ctrl+Esc",
        ),
        (Platform::Web, TextEditing, "Ctrl+C Ctrl+V Ctrl+A Ctrl+Z"),
        (Platform::Web, Navigation, "Tab Enter Esc Down"),
        (
            Platform::WebMac,
            Browser,
            "Cmd+W Cmd+T Cmd+N Cmd+Shift+N Cmd+Shift+T Cmd+Alt+Left Cmd+Shift+[ Ctrl+Tab Ctrl+PageUp \
             Cmd+0 Cmd+Plus Cmd+-",
        ),
        (
            Platform::WebMac,
            System,
            "Cmd+Q Cmd+H Cmd+M Cmd+Tab Cmd+Space Ctrl+Left Cmd+Shift+4",
        ),
        (Platform::WebMac, TextEditing, "Cmd+C Cmd+V Cmd+A Cmd+Z"),
    ] {
        for text in texts.split_whitespace() {
            assert_eq!(refusal(platform, text), Some(reason), "{platform:?} {text}");
        }
    }
    // Keys that nobody needs are anyone's: plain letters and digits too, which do nothing while
    // the person types.
    for (platform, texts) in [
        (
            Platform::MacOs,
            "K 7 / Shift+K Alt+K Ctrl+K Cmd+K Cmd+Shift+K Ctrl+Alt+K F6 Shift+Up Ctrl+C Cmd+9 Cmd+Enter",
        ),
        (
            Platform::Windows,
            "K 7 / Shift+K Alt+K Ctrl+K Ctrl+Shift+K Ctrl+Alt+K F6 F11 Shift+Up Ctrl+1 Ctrl+Enter Ctrl+W",
        ),
        (
            Platform::Linux,
            "K 7 / Shift+K Alt+K Ctrl+K Ctrl+Alt+K F6 F10 Ctrl+1 Alt+Left",
        ),
        (
            Platform::Web,
            "K 7 / Shift+K Alt+K Ctrl+K Ctrl+Shift+K Ctrl+1 F8 Shift+Up",
        ),
        (Platform::WebMac, "K 7 / Cmd+K Ctrl+K Ctrl+W Cmd+Shift+K Cmd+1 F8"),
    ] {
        for text in texts.split_whitespace() {
            assert_eq!(refusal(platform, text), None, "{platform:?} {text}");
        }
    }
}

#[test]
fn a_command_can_always_have_its_own_default() {
    for platform in PLATFORMS {
        for command in platform.commands() {
            for default in platform.defaults(command) {
                assert_eq!(platform.refusal(default, command), None, "{platform:?} {default}");
            }
        }
    }
    // Esc is Back's, and nobody else's.
    let esc = chord("Esc");
    assert_eq!(Platform::Linux.refusal(esc, ShortcutCommand::Back), None);
    assert_eq!(
        Platform::Linux.refusal(esc, ShortcutCommand::Stop),
        Some(ShortcutRefusal::Navigation)
    );
}

// ---- resolution ----

#[test]
fn a_chosen_key_replaces_the_default_and_wins_over_another_ones() {
    use ShortcutCommand::*;
    let shortcuts = resolve(Platform::Linux, &chosen(&[(Shuffle, "Ctrl+Right"), (Like, "k")]));
    assert_eq!(keys(&shortcuts, Shuffle), ["Ctrl+Right"]);
    assert_eq!(keys(&shortcuts, Like), ["K"]);
    // Next has nothing left, and Shuffle's own default is free.
    assert_eq!(keys(&shortcuts, Next), Vec::<&str>::new());
    assert!(changed(&shortcuts, Shuffle) && changed(&shortcuts, Like) && changed(&shortcuts, Next));
    assert!(!changed(&shortcuts, Previous));

    // A command with two keys loses only the one that was taken.
    let shortcuts = resolve(Platform::Windows, &chosen(&[(Like, "F5")]));
    assert_eq!(keys(&shortcuts, Refresh), ["Ctrl+R"]);
    assert!(changed(&shortcuts, Refresh));

    // Chosen again, one of two defaults is the only key.
    let shortcuts = resolve(Platform::Windows, &chosen(&[(Refresh, "F5")]));
    assert_eq!(keys(&shortcuts, Refresh), ["F5"]);
    assert!(changed(&shortcuts, Refresh));

    // Swapped keys are no conflict.
    let shortcuts = resolve(
        Platform::Linux,
        &chosen(&[(Next, "Ctrl+Left"), (Previous, "Ctrl+Right")]),
    );
    assert_eq!(keys(&shortcuts, Next), ["Ctrl+Left"]);
    assert_eq!(keys(&shortcuts, Previous), ["Ctrl+Right"]);
}

#[test]
fn no_key_is_a_choice_and_frees_the_default() {
    use ShortcutCommand::*;
    let shortcuts = resolve(Platform::Linux, &chosen(&[(Search, "none")]));
    assert!(keys(&shortcuts, Search).is_empty());
    assert!(changed(&shortcuts, Search));
    // It has none to begin with.
    let shortcuts = resolve(Platform::Linux, &chosen(&[(Stop, "none")]));
    assert!(!changed(&shortcuts, Stop));
}

#[test]
fn a_choice_the_platform_refuses_leaves_the_default() {
    use ShortcutCommand::*;
    // Recorded on a Mac, read on Windows: the Windows key is not the apps'.
    let choices = chosen(&[(Next, "Cmd+K"), (Previous, "Ctrl+J")]);
    let mac = resolve(Platform::MacOs, &choices);
    assert_eq!(keys(&mac, Next), ["Cmd+K"]);
    let windows = resolve(Platform::Windows, &choices);
    assert_eq!(keys(&windows, Next), ["Ctrl+Right"]);
    assert!(!changed(&windows, Next));
    assert_eq!(keys(&windows, Previous), ["Ctrl+J"]);
}

#[test]
fn of_two_equal_choices_the_first_command_has_the_key() {
    use ShortcutCommand::*;
    let shortcuts = resolve(
        Platform::Linux,
        &chosen(&[(Repeat, "Ctrl+K"), (Shuffle, "Ctrl+K")]),
    );
    assert_eq!(keys(&shortcuts, Shuffle), ["Ctrl+K"]);
    assert_eq!(keys(&shortcuts, Repeat), ["Ctrl+R"]);
}

fn any_choice() -> impl Strategy<Value = Chosen> {
    // Keys people press, so that choices meet each other and the defaults.
    let defaults: Vec<Chord> = PLATFORMS
        .into_iter()
        .flat_map(|platform| platform.commands().map(move |c| platform.defaults(c)))
        .flatten()
        .collect();
    prop_oneof![
        1 => Just(Chosen::Default),
        1 => Just(Chosen::NoKey),
        4 => prop::sample::select(defaults).prop_map(Chosen::Chord),
        2 => any_chord().prop_map(Chosen::Chord),
    ]
}

fn any_choices() -> impl Strategy<Value = ChosenShortcuts> {
    let one = (prop::sample::select(ShortcutCommand::ALL.to_vec()), any_choice());
    prop::collection::vec(one, 0..20).prop_map(|choices| {
        let mut chosen = ChosenShortcuts::default();
        for (command, choice) in choices {
            chosen.set(command, choice);
        }
        chosen
    })
}

fn any_platform() -> impl Strategy<Value = Platform> {
    prop::sample::select(PLATFORMS.to_vec())
}

proptest! {
    #[test]
    fn every_key_is_for_one_command(platform in any_platform(), choices in any_choices()) {
        let shortcuts = resolve(platform, &choices);
        let commands: Vec<ShortcutCommand> = shortcuts.iter().map(|s| s.command).collect();
        prop_assert_eq!(commands, platform.commands().collect::<Vec<_>>());
        let mut seen = BTreeSet::new();
        for shortcut in &shortcuts {
            let defaults: Vec<String> =
                platform.defaults(shortcut.command).iter().map(Chord::to_string).collect();
            let texts: Vec<&str> = shortcut.chords.iter().map(|c| c.text.as_str()).collect();
            prop_assert_eq!(shortcut.changed, texts != defaults);
            for chord in &shortcut.chords {
                prop_assert!(seen.insert(chord.text.clone()), "{} twice", chord.text);
                let read = chord.text.parse::<Chord>().unwrap();
                prop_assert_eq!(platform.refusal(read, shortcut.command), None);
            }
            // A choice is kept whenever it can be: only an equal choice before it wins.
            if let Chosen::Chord(own) = choices.get(shortcut.command)
                && platform.refusal(own, shortcut.command).is_none()
            {
                let before = shortcuts.iter().any(|s| {
                    s.command < shortcut.command && s.chords.iter().any(|c| c.text == own.to_string())
                });
                prop_assert!(before || texts == [own.to_string()]);
            }
        }
    }

    #[test]
    fn choices_survive_being_stored(choices in any_choices()) {
        let stored = serde_json::to_string(&choices).unwrap();
        prop_assert_eq!(serde_json::from_str::<ChosenShortcuts>(&stored).unwrap(), choices);
    }
}

// ---- presses ----

fn press(modifiers: &str, key: &str, shifted: &str, latin: &str) -> PressedKey {
    let has = |name: &str| modifiers.split('+').any(|m| m == name);
    PressedKey {
        ctrl: has("Ctrl"),
        cmd: has("Cmd"),
        alt: has("Alt"),
        shift: has("Shift"),
        key: key.to_owned(),
        shifted: shifted.to_owned(),
        latin: latin.to_owned(),
    }
}

#[test]
fn a_press_is_the_key_on_the_persons_layout() {
    for (modifiers, key, shifted, latin, expected) in [
        // US.
        ("Ctrl", "k", "K", "", "Ctrl+K"),
        ("Ctrl+Shift", "K", "", "", "Ctrl+Shift+K"),
        ("Ctrl+Shift", "1", "!", "", "Ctrl+Shift+1"),
        ("Ctrl+Shift", "/", "?", "", "Ctrl+Shift+/"),
        ("Ctrl+Shift", "=", "+", "", "Ctrl+Shift+="),
        ("", " ", " ", "", "Space"),
        ("", "Space", "", "", "Space"),
        ("Shift", "ArrowLeft", "", "", "Shift+Left"),
        ("", "f5", "", "", "F5"),
        ("Cmd", ",", "<", "", "Cmd+,"),
        // French: the number row types its digits with Shift, and A is where the US has Q.
        ("Cmd", "&", "1", "", "Cmd+1"),
        ("Cmd", "é", "2", "", "Cmd+2"),
        ("Cmd", "a", "A", "q", "Cmd+A"),
        ("Cmd", "ù", "%", "", "Cmd+Ù"),
        // German: Z and Y change places, and letters of its own.
        ("Ctrl", "z", "Z", "y", "Ctrl+Z"),
        ("Ctrl", "ö", "Ö", ";", "Ctrl+Ö"),
        ("Ctrl+Shift", "ß", "?", "-", "Ctrl+Shift+ß"),
        ("Ctrl", "+", "*", "", "Ctrl+Plus"),
        // Dvorak: ; is where the US has Z.
        ("Ctrl", ";", ":", "z", "Ctrl+;"),
        // Letters of other scripts are the Latin letter of the key, as in the systems' own keys.
        ("Ctrl", "л", "Л", "k", "Ctrl+K"),
        ("Cmd", "κ", "Κ", "k", "Cmd+K"),
        ("Cmd", "ל", "", "K", "Cmd+K"),
        ("Ctrl", "の", "", "k", "Ctrl+K"),
        ("Ctrl", "٣", "#", "3", "Ctrl+3"),
        // Unless the app cannot say which.
        ("Ctrl", "л", "", "", "Ctrl+Л"),
        ("Ctrl", "ｋ", "", "", "Ctrl+K"),
    ] {
        let press = press(modifiers, key, shifted, latin);
        assert_eq!(press.read(), Pressed::Chord(chord(expected)), "{press:?}");
    }
    for key in ["Shift", "Control", "Meta", "Alt", "AltGraph", "CapsLock", "⌘"] {
        assert_eq!(press("Shift", key, "", "").read(), Pressed::Modifiers, "{key}");
    }
    for key in [
        "",
        "Dead",
        "Process",
        "Unidentified",
        "MediaPlayPause",
        "\u{f704}",
        "\u{0}",
    ] {
        assert_eq!(press("Ctrl", key, "", "").read(), Pressed::Unknown, "{key:?}");
    }
}

#[test]
fn a_press_finds_its_command() {
    use ShortcutCommand::*;
    let shortcuts = resolve(Platform::Linux, &chosen(&[(Shuffle, "S"), (Like, "Ctrl+Right")]));
    let command = |modifiers: &str, key: &str, typing: bool| {
        command_for(&shortcuts, &press(modifiers, key, "", ""), typing)
    };
    assert_eq!(command("", " ", false), Some(PlayPause));
    assert_eq!(command("", "s", false), Some(Shuffle));
    assert_eq!(command("Ctrl", "Right", false), Some(Like));
    assert_eq!(command("Ctrl", "Left", false), Some(Previous));
    assert_eq!(command("Ctrl", "f", false), Some(Search));
    assert_eq!(command("", "Escape", false), Some(Back));
    // Shuffle left Ctrl+S, and other modifiers make another key.
    assert_eq!(command("Ctrl", "s", false), None);
    assert_eq!(command("Shift", "s", false), None);
    assert_eq!(command("Shift", " ", false), None);
    assert_eq!(command("", "Shift", false), None);
    assert_eq!(command("", "MediaPlayPause", false), None);
    // A text field has the focus.
    assert_eq!(command("", "s", true), None);
    assert_eq!(command("", " ", true), None);
    assert_eq!(command("Ctrl", "Left", true), None);
    assert_eq!(command("Ctrl", "f", true), Some(Search));
    assert_eq!(command("", "F5", true), Some(Refresh));
}

proptest! {
    #[test]
    fn any_press_is_read_without_a_panic(
        held in any::<[bool; 4]>(),
        key in any::<String>(),
        shifted in any::<String>(),
        latin in any::<String>(),
    ) {
        let [ctrl, cmd, alt, shift] = held;
        let press = PressedKey { ctrl, cmd, alt, shift, key, shifted, latin };
        if let Pressed::Chord(chord) = press.read() {
            prop_assert_eq!(chord.to_string().parse::<Chord>(), Ok(chord));
        }
    }

    #[test]
    fn the_keys_in_force_are_the_ones_that_work(
        platform in any_platform(),
        choices in any_choices(),
        typing in any::<bool>(),
    ) {
        let shortcuts = resolve(platform, &choices);
        for shortcut in &shortcuts {
            for chord in &shortcut.chords {
                let press = PressedKey {
                    ctrl: chord.ctrl,
                    cmd: chord.cmd,
                    alt: chord.alt,
                    shift: chord.shift,
                    key: chord.key.clone(),
                    ..PressedKey::default()
                };
                let works = chord.while_typing || !typing;
                prop_assert_eq!(
                    command_for(&shortcuts, &press, typing),
                    works.then_some(shortcut.command)
                );
            }
        }
    }
}
