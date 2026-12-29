# Shortcut keys in the apps (v0.1.2)

For whoever works on one of the apps: what the core says about shortcut keys,
how an app reads a key press, acts on it and shows it, and the rows of
Customize's **Shortcut Keys**. Why it is so:
[ADR-0052](adr/0052-shortcut-keys.md). What a person reads about it:
[`plugins/customize.md`](plugins/customize.md).

An app has **no table of keys of its own**. It reports each key press to the
core, does the command the core answers with, and shows the keys the Look slice
lists. The app's part is reading a press from its toolkit, doing the commands
and naming them.

## What the Look slice carries

`LookSnapshot.shortcuts` lists every command the platform has, in the order to
show them: 31 on macOS, Windows and Linux, 30 in Jellyfesh Web (no Downloads) and
**none on Android**. It is always filled: without Pro, without Customize and with
nothing recorded it has the platform's own keys. It comes with the look, so it
changes while a key is tried, when it is kept or undone, and when Pro starts or
ends.

| `Shortcut` | |
|---|---|
| `command` | what the key does (below) |
| `group` | `Playback`, `View` or `Go` |
| `chords` | its keys, the one to show first; empty when it has none. No key is in two commands. |
| `changed` | the keys are not the platform's own |

| `ShortcutChord` | |
|---|---|
| `caps` | the key caps to show, in order: `⇧` `⌘` `K` on a Mac, `Ctrl` `Shift` `K` elsewhere. Only `Space` is a word to translate. |
| `text` | what is stored: `Ctrl+Shift+K`, the same on every platform. Never shown. |
| `ctrl`, `cmd`, `alt`, `shift`, `key` | its parts, for the key of a Mac menu item. `key` is the character it types, letters as capitals, or a name (`Space`, `Left`, `F5`). |
| `while_typing` | it works while a text field has the focus too. `shortcut_for` sees to it. |

The commands, and the keys they have when nobody recorded any (the core's table
is `DEFAULTS` in `core/jf-plugin-model/src/shortcuts/platform.rs`, held by a
golden test):

| Command | Name | macOS | Windows | Linux | Web |
|---|---|---|---|---|---|
| `PlayPause` | Play or Pause | Space | Space, Ctrl+P | Space | Space |
| `Stop` | Stop | ⌘. | – | – | – |
| `Next` | Next Song | ⌘→ | Ctrl+→ | Ctrl+→ | Ctrl+→ |
| `Previous` | Previous Song | ⌘← | Ctrl+←, Ctrl+B | Ctrl+← | Ctrl+← |
| `SkipForward` | Skip Forward 5 Seconds | ⇧→, ⌥⌘→ | Shift+→ | Shift+→ | Shift+→ |
| `SkipBack` | Skip Back 5 Seconds | ⇧←, ⌥⌘← | Shift+← | Shift+← | Shift+← |
| `VolumeUp` | Volume Up | ⌘↑ | Ctrl+↑, F10 | Ctrl+↑ | Ctrl+↑ |
| `VolumeDown` | Volume Down | ⌘↓ | Ctrl+↓, F9 | Ctrl+↓ | Ctrl+↓ |
| `Mute` | Mute | ⌥⌘↓ | F8 | – | – |
| `Shuffle` | Shuffle | – | Ctrl+H | Ctrl+S | Ctrl+S |
| `Repeat` (the next mode) | Repeat | – | Ctrl+T | Ctrl+R | Ctrl+R |
| `Like` (the heart of the song playing) | Add to Favourites | – | – | – | – |
| `NowPlaying` (shows it, or closes it) | Now Playing | ⌘L | Ctrl+L | Ctrl+P | Ctrl+P |
| `Lyrics` (in Now Playing) | Lyrics | ⌥⌘L | – | Ctrl+L | Ctrl+L |
| `Queue` (in Now Playing) | Queue | ⌥⌘U | – | Ctrl+U | Ctrl+U |
| `Translations` | Show Translations | ⌥⌘T | Ctrl+Shift+T | Ctrl+T | T |
| `DesktopLyrics` | Desktop Lyrics | – | – | – | – |
| `MiniPlayer` | Open Mini Player | ⌥⌘M | Ctrl+M | Ctrl+M | Ctrl+M |
| `Refresh` (the page shown) | Refresh | ⌘R | Ctrl+R, F5 | F5 | Shift+R |
| `Home` | Home | ⌘1 | – | – | – |
| `ForYou` | For You | – | – | – | – |
| `Albums` | Albums | ⌘2 | – | – | – |
| `Artists` | Artists | ⌘3 | – | – | – |
| `Songs` | Songs | ⌘4 | – | – | – |
| `Playlists` | Playlists | ⌘5 | – | – | – |
| `Favourites` | Favourites | ⌘6 | – | – | – |
| `Downloads` | Downloads | ⌘7 | – | – | no such place |
| `Search` | Search | ⌘F | Ctrl+F, Ctrl+E | Ctrl+F | Ctrl+F |
| `Sources` | Sources | ⌘8 | – | – | – |
| `Settings` | Settings | ⌘, | Ctrl+, | Ctrl+, | Ctrl+, |
| `Back` (closes Now Playing first) | Back | Esc | Esc, Alt+← | Esc | Esc |

In a browser on a Mac, ⌘ takes the place of Ctrl in the last column, and the same key
with Ctrl works as well; Open Mini Player is ⌥⌘M there, as ⌘M minimises.

Every app carries out **every command of its list**, also the ones that had no
key: a person can give them one.

## The calls

Three questions to the core, all synchronous and cheap (`shortcut_for` is meant
for every key press):

* `shortcut_for(press, typing)`: the command a key press is for, or none. `typing`
  says that a text field has the focus.
* `plugin_shortcuts(plugin, settings_json)`: the rows of a plugin's shortcut
  settings, with the settings **as its form has them now**.
* `choose_shortcut(plugin, settings_json, command, choice)`: what comes of a key
  pressed in such a row, or of Use Default. It stores nothing.

**Rust** (Linux; `jf_core`):

```rust
let command: Option<ShortcutCommand> = core.shortcut_for(&press, typing);
let rows: Vec<ShortcutRow> = core.plugin_shortcuts(plugin, &settings_json);
let choice = ShortcutChoice::Press { key: press }; // or NoKey, Reset
match core.choose_shortcut(plugin, &settings_json, ShortcutCommand::Like, &choice) {
    ShortcutAnswer::Waiting | ShortcutAnswer::Cancelled => {}
    ShortcutAnswer::Done { changes } => {}
    ShortcutAnswer::InUse { chord, by, changes } => {}
    ShortcutAnswer::Refused { chord, reason } => {} // no chord for an unknown key
}
```

**Swift** (`JellyfeshFFI`):

```swift
let command: ShortcutCommand? = try core.shortcutFor(press: press, typing: typing)
let rows: [ShortcutRow] = try core.pluginShortcuts(plugin: id, settingsJson: json)
let answer = try core.chooseShortcut(plugin: id, settingsJson: json, command: .like, choice: .press(key: press))
switch answer {                          // the choice may also be .noKey or .reset
case .waiting, .cancelled: break
case .done(let changes): break           // [ShortcutChange]: setting, value
case .inUse(let chord, let by, let changes): break
case .refused(let chord, let reason): break
}
```

`PressedKey`'s initialiser has a default for each field. `repeat` is a keyword of
Swift: a case of the app's own is declared as `` case `repeat` ``.

**C#** (`Jellyfesh.Ffi`):

```csharp
ShortcutCommand? command = core.ShortcutFor(new PressedKey("K", Ctrl: true), typing);
IReadOnlyList<ShortcutRow> rows = core.PluginShortcuts(id, json);
var answer = core.ChooseShortcut(id, json, ShortcutCommand.Like, new ShortcutChoice.Press(press));
switch (answer)                          // or new ShortcutChoice.NoKey(), .Reset()
{
    case ShortcutAnswer.Done(var changes): break;
    case ShortcutAnswer.InUse(var chord, var by, var changes): break;
    case ShortcutAnswer.Refused(var chord, var reason): break;
    case ShortcutAnswer.Waiting or ShortcutAnswer.Cancelled: break;
}
```

`tests/contract/ffi-types.json` has samples named `ShortcutRow`, `ShortcutChoice`
and `ShortcutAnswer`: `FfiMappingTests.Every_contract_sample_maps_to_the_model`
fails until it maps them.

**Kotlin** has the same (`core.shortcutFor(press, typing)`, `pluginShortcuts`,
`chooseShortcut`), and Android needs none of it.

**The web** (`jf-web`, everything as JSON text; `mac` is `App.svelte`'s `MAC`):

```ts
const press = jf.pressed_key(JSON.stringify(event), mac);          // a keydown event, see below
const command = jf.shortcut_for(JSON.stringify(look.value.shortcuts), press, typing); // 'play_pause' | undefined
const rows = JSON.parse(jf.plugin_shortcuts(schema, settings, mac));
const answer = JSON.parse(
  jf.choose_shortcut(schema, settings, mac, 'like', JSON.stringify({ type: 'press', key: JSON.parse(press) })),
);                                                                 // or { type: 'no_key' }, { type: 'reset' }
```

The names are in snake case there: commands `play_pause`, `mini_player`; answers
`waiting`, `cancelled`, `done`, `in_use`, `refused`; reasons `unknown_key`,
`text_editing`, `navigation`, `system`, `browser`, `app`. The page resolves its own look, so
`lookInputs` (`lib/state/look.svelte.ts`) has two more inputs, `mac` and
`shortcuts`: `JSON.parse(jf.look_shortcuts(schema, settings))`, kept with the
plugin's look exactly as its `font` is, for the look that shows and for the one
being tried. `LookValue` gets `shortcuts`. `schema` is always
`JSON.stringify(plugin.info.settings_schema)`, as `look_font_family` takes it.

## Reading a key press

A `PressedKey` says **what the key is**, not what it means. The core has the rules
for layouts.

| `PressedKey` | |
|---|---|
| `ctrl`, `cmd`, `alt`, `shift` | what is held. `cmd` is ⌘, or the Windows or Super key; `alt` is ⌥ on a Mac |
| `key` | the character the key types **alone** on the person's layout (`k`, `ö`, `&`), or its name: `Space`, `Enter`, `Tab`, `Escape`, `Backspace`, `Delete`, `Insert`, `Left`, `Right`, `Up`, `Down`, `Home`, `End`, `PageUp`, `PageDown`, `F1` to `F24`, in any letter case. |
| `shifted` | the character it types with Shift, or empty. The digits of an AZERTY keyboard are found by it. |
| `latin` | the character it types on a layout with Latin letters, or empty. For Cyrillic, Greek, Hebrew… |

* Never pass the character that came with the keys held: Shift+1 is the key `1`,
  not `!`, and ⌥K on a Mac is the key `k`, not `˚`.
* A key that is only held with others (Shift, Ctrl, Alt, ⌘, AltGr, Caps Lock…) is
  reported as `Shift`, whichever it is. The core then says `Waiting`.
* `key` is empty for what is no key by itself: a dead key, an input method at
  work, a character typed with AltGr. A recorder says it cannot use it; elsewhere
  such a press is left alone.

### macOS (AppKit)

From `NSEvent` in a local monitor of `.keyDown`:

* By `keyCode`: 49 `Space`; 36 and 76 `Enter`; 48 `Tab`; 53 `Escape`; 51
  `Backspace`; 117 `Delete`; 123 `Left`; 124 `Right`; 125 `Down`; 126 `Up`; 115
  `Home`; 119 `End`; 116 `PageUp`; 121 `PageDown`; F1 to F20: 122, 120, 99, 118,
  96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90.
* Every other key by its characters: `key` is `characters(byApplyingModifiers: [])`,
  or with `[.command]` while ⌘ is down, whatever else is held; `shifted` is the same
  with `.shift` added; `latin` is `characters(byApplyingModifiers: [.command])`. A
  layout may have other characters while ⌘ is held (a Russian one its Latin
  letters, "Dvorak – QWERTY ⌘" the QWERTY ones), and the menus go by those.
* `modifierFlags`: only `.control`, `.command`, `.option` and `.shift` count, not
  Caps Lock, the keypad's flag or `.function`.

### Windows (WinUI 3)

From `KeyRoutedEventArgs` in `PreviewKeyDown` and `KeyDown`:

* `VirtualKey.Back` is `Backspace`. `Space`, `Enter`, `Tab`, `Escape`, `Delete`,
  `Insert`, the arrows, `Home`, `End`, `PageUp`, `PageDown` and `F1` to `F24` are
  their own names (`e.Key.ToString()`). `Shift`, `Control` and `Menu` with their
  left and right ones, `LeftWindows`, `RightWindows`, `CapitalLock` and
  `NumberKeyLock` are `Shift`.
* Every other key: `MapVirtualKeyW((uint)e.Key, 2)` (`MAPVK_VK_TO_CHAR`), whose
  low word is the character; 0 is none, and the top bit marks a dead key: `key`
  is empty for both. Windows names letters and digits by what they are on the
  layout (`1` on AZERTY, `K` on a Russian one), so `shifted` and `latin` stay empty.
* The keys held: `InputKeyboardSource.GetKeyStateForCurrentThread`. With
  `RightMenu` and `Control` both down it is AltGr: `key` is empty.
* `(VirtualKey)229` belongs to an input method: leave it alone.

### Linux (GTK 4)

From the `gdk::KeyEvent` of an `EventControllerKey`
(`keys.current_event().and_then(|e| e.downcast::<gdk::KeyEvent>().ok())`):

```rust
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
    // GDK does not count AltGr and the keys that change the layout as modifiers.
    if event.is_modifier() || (name.starts_with("ISO_") && name != "ISO_Left_Tab") {
        press.key = "Shift".into();
        return press;
    }
    let typed = character(event.keyval());
    if let Some(name) = name.strip_prefix("KP_") {
        // What a key of the keypad is depends on Num Lock, which only the event knows.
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
        return press; // typed with AltGr: text, and no shortcut key
    }
    press.key = match alone.and_then(character) {
        Some(c) => c.to_string(),
        None => alone.and_then(|key| key.name()).unwrap_or_default().replace('_', ""),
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

/// The character `key` types; none for a dead key and for one with a name only.
fn character(key: gdk::Key) -> Option<char> {
    key.to_unicode().filter(|c| !c.is_control())
}
```

### The web

`pressed_key` does the reading. The page passes it the event:

```ts
const event = {
  key: e.key, code: e.code, ctrl: e.ctrlKey, meta: e.metaKey, alt: e.altKey, shift: e.shiftKey,
  alt_graph: e.getModifierState('AltGraph'),
  layout: layoutMap?.get(e.code) ?? '',
};
```

`layoutMap` is `await navigator.keyboard.getLayoutMap()`, asked for once and again
when the page gets the focus. Only Chromium has it; without it `pressed_key` goes
by the event alone. Leave an event alone while `isComposing` is true.

## Acting on a key

1. **Who sees it first.** The app does, before the focused control, for keys with
   Ctrl, Alt or ⌘, for F keys, and for the arrows with Shift. The focused control
   does for the rest (Space, Esc, a character alone or with Shift): a button is
   pressed with Space, a menu closes with Esc, a list searches as you type. The app
   takes what it leaves. So one handler before the controls and one after them:
   `PreviewKeyDown` and `KeyDown` on Windows, `Capture` and `Bubble` on Linux; on the
   web the exceptions `App.svelte` has (Space on a button, a link, a slider or a
   switch, Shift with an arrow on a slider). The Mac's monitor sees every key first
   and keeps its exceptions: Space with Full Keyboard Access on, and sheets and
   panels. On Linux Space is the app's after a click, and on the rows of long
   lists: GTK would press the button that was clicked last once more.
2. **`typing`** is true while a text field has the focus: `firstResponder is NSText`
   on the Mac, `IsTextInput` of the focused element on Windows, a `gtk::Text` or
   `gtk::TextView` on Linux, `typing(event.target)` on the web. The core answers
   for the keys that work there too.
3. **Held down**, only Skip Forward, Skip Back, Volume Up and Volume Down go on.
   The app takes the other repeats and does nothing with them, or a held Space
   would start and stop the song over and over. A repeat is `isARepeat`,
   `e.KeyStatus.WasKeyDown` or `e.repeat`; GTK does not say, so remember the key's
   code until `key-released`.
4. **Take the event** when the command did something, and leave it when there was
   nothing to do (Back with no page to go back to, Show Translations for a song
   without one).
5. **Every window** that takes the keys today does it this way, and follows the
   `Look` event.

**What stays the app's own**, outside the list, and nobody can record: on the Mac
⌘O, ⇧⌘O, ⌘N and ⌘J and the system's own; on Windows Alt+↑, Alt+↓ and Delete in the
queue and in playlists, and the keyboard's Back key; on Linux Ctrl+?, Ctrl+Q and
Ctrl+W; the media keys. Esc still closes sheets, menus and dialogs whatever Back's key is.
Now Playing closes with Back's key, so its own handlers of Esc go.

**The Mac's menus.** A key with ⌘ is the menu item's: each item gets the first of
its command's chords that has `cmd`, or none, and is made again when the look
changes. The monitor leaves such a press to the menu, and acts on every other one,
also on a ⌘ key whose command has no menu item (Repeat, Add to Favourites).

```swift
/// The key of a command's menu item: its first with ⌘. The others would be taken from text fields.
func menuKey(_ shortcut: Shortcut) -> KeyboardShortcut? {
    guard let chord = shortcut.chords.first(where: \.cmd), let key = keyEquivalent(chord.key) else { return nil }
    var held: EventModifiers = .command
    if chord.ctrl { held.insert(.control) }
    if chord.alt { held.insert(.option) }
    if chord.shift { held.insert(.shift) }
    // `.custom`: the key is a character of the person's own layout already.
    return KeyboardShortcut(key, modifiers: held, localization: .custom)
}
```

`keyEquivalent` makes a `KeyEquivalent` of `key`: `.space`, `.leftArrow`… for the
names, `Character(UnicodeScalar(0xF703 + n)!)` for Fn, and else the character **in
small letters** (`"k"`): AppKit reads a capital as one with Shift.
`.keyboardShortcut(_:)` takes `nil` for no key.

## Where a key shows

Always from the slice, always as `caps`:

* **Menus:** the command's first chord; on the Mac the menu key above. Windows and
  Linux have one, Open Mini Player in the player's More menu. On Windows it is the
  item's `KeyboardAcceleratorTextOverride`, with the caps joined by `+`, or empty.
  GTK shows the accelerator of the item's action by itself; once the keys no longer
  come from `set_accels_for_action`, give the item the `accel` attribute instead
  (`gtk::accelerator_name` of the chord's key and modifiers).
* **Tooltips** name the control without a key, as they do now.
* **Settings › About › Keyboard Shortcuts:** the commands that have a key, in the
  slice's order, each with its first chord as key caps; then the app's own keys
  that were listed before (Linux: Close Window, Quit). It follows the look, so a
  recorded key shows there at once.
* **In a sentence** (`{keys}` below): the caps with nothing between them on a Mac
  (`⇧⌘K`), with `+` elsewhere (`Ctrl+Shift+K`).

## The rows of Customize's Shortcut Keys

The settings form gets a new kind of property: `"type": "string"`, `"format":
"shortcut"`, with `"x-jf-command"`. An app that does not know it shows a text field
for each of the 31, so **every app needs this before v0.1.2 ships**.

A property of this kind is shown **only when `plugin_shortcuts` has a row for its
name** (`ShortcutRow.setting`). Jellyfesh Web has none for Downloads. Android has
none at all: let its `SettingsSchema.field()` give no field for the format, and the
group's heading goes with them. The heading, the title and the description come from
the localised schema, as for every setting, in the schema's order.

At rest a row has:

* its title and description, on the left;
* on the right, a button with the command's keys as key caps, drawn like the ones
  in Settings › About, or **No Key** in the quieter ink. When it has two keys, both,
  with a gap between them (in a browser on a Mac the first only: the second is the
  same key with Ctrl);
* beside it **Use Default**, while `changed` is true.

Recording one:

1. A click on the button, or Enter or Space on it, starts listening: the button
   says **"Press the keys…"**, and the line under the row "Esc cancels, Backspace
   removes the key." Only one row listens at a time. Until it stops, **the app's
   shortcut keys, its menu keys and its own fixed keys are off**, and every key
   press goes to the row and nowhere else: the Mac's monitor returns `nil`, Windows
   and Linux read it in `PreviewKeyDown` and in `Capture`, the web calls
   `preventDefault()`.
2. Each press goes to `choose_shortcut(…, Press)`, Esc, Backspace, Tab and Enter
   too, with the form's settings:

   | Answer | The row |
   |---|---|
   | `Waiting` | goes on listening |
   | `Done` | stops. For each of `changes`, puts `value` into the form's settings under `setting`, then **tries them as the form tries every change** (`TryPluginSettings`). There are no changes when it was so already. |
   | `InUse` | stops, and the line under it says "{keys} is used for {command}." with **Replace** and **Cancel**. Replace makes `changes`, as above; Cancel makes none. |
   | `Refused` | says why in the line under it (Words, by `reason`), and goes on listening |
   | `Cancelled` | stops. Nothing changed. |

3. A click elsewhere, the window losing the focus and leaving the page stop it,
   with nothing changed. The focus stays on the button.
4. **Use Default** is `choose_shortcut(…, Reset)`. It can answer `InUse` too, when
   another command was given the key meanwhile.
5. After every change of the form's settings (these, Undo, Reset to Defaults), the
   app asks for `plugin_shortcuts` again and shows all its rows anew: a key taken
   from one command changes another's row.

`{command}` is the title of the other command's own setting: the property that
the row with `shortcut.command == by` names.

Trying, **Keep** and **Undo** are the form's (ADR-0046), and so is Pro: without it a
recorded key works while it is tried, and Keep opens the Pro sheet. A new key works
in the whole app at once, as the `Look` event has it.

**Screen readers:** the button's name is the row's title, its value the keys or "No
Key", its hint "Changes the shortcut key."; what the line under the row says is
announced as it changes, and so is "Press the keys…".

## Words

The names and descriptions of the commands are in `plugins/customize`
(`settings.schema.json`, and `l10n/*.json` under
`properties.shortcut_<command>.title`), in four languages. Settings › About, which
also shows them without the plugin, uses the same names.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Press the keys… | キーを押してください… | 请按下按键… | 請按下按鍵… |
| Esc cancels, {backspace} removes the key. | Esc でキャンセル、{backspace} でキーをなしにします。 | 按 Esc 取消，按 {backspace} 移除按键。 | 按 Esc 取消，按 {backspace} 移除按鍵。 |
| No Key | キーなし | 无按键 | 無按鍵 |
| Use Default (as in Downloads) | デフォルトに戻す | 恢复默认 | 恢復預設 |
| {keys} is used for {command}. | {keys} は「{command}」に使われています。 | {keys} 已用于“{command}”。 | {keys} 已用於「{command}」。 |
| Replace | 置き換える | 替换 | 取代 |
| Cancel | キャンセル | 取消 | 取消 |
| Jellyfesh can’t use this key. (`UnknownKey`) | このキーは使えません。 | 无法使用此按键。 | 無法使用此按鍵。 |
| {keys} is for editing text. (`TextEditing`) | {keys} は文字の編集に使うキーです。 | {keys} 用于编辑文字。 | {keys} 用於編輯文字。 |
| {keys} is for moving around in Jellyfesh. (`Navigation`) | {keys} は Jellyfesh の操作に使うキーです。 | {keys} 用于在 Jellyfesh 中导航。 | {keys} 用於在 Jellyfesh 中瀏覽。 |
| Your system uses {keys}. (`System`) | {keys} はシステムが使うキーです。 | {keys} 已被系统使用。 | {keys} 已被系統使用。 |
| Your browser uses {keys}. (`Browser`) | {keys} はブラウザが使うキーです。 | {keys} 已被浏览器使用。 | {keys} 已被瀏覽器使用。 |
| Jellyfesh uses {keys} for something else. (`App`) | {keys} は Jellyfesh のほかの操作に使われています。 | Jellyfesh 已将 {keys} 用于其他操作。 | Jellyfesh 已將 {keys} 用於其他操作。 |
| Changes the shortcut key. (for screen readers) | ショートカットキーを変更します。 | 更改快捷键。 | 更改快捷鍵。 |
| Space (the key cap) | スペース | 空格 | 空格 |

`{backspace}` is ⌫ on a Mac and Backspace elsewhere. The other key caps are the same
in every language.

## What was checked

* **The core:** unit and property tests of reading, rules, conflicts and answers;
  golden lists of each platform's own keys; the calls in Rust, over the C ABI and in
  C#, and jf-web's in Node with Customize's own schema. The Kotlin and Swift
  bindings are generated, and Kotlin's compiled; nothing calls these there yet.
* **Linux:** the reading above, with real key presses in a GTK 4.14 window on a
  virtual X display: US, German, French (AZERTY) and Russian layouts, the keypad with
  Num Lock on and off, AltGr, a dead key, Shift+Tab. That ran as a Python script with
  the same steps; the Rust above is type-checked with gtk4-rs 0.11. Not on Wayland.
* **The web:** `pressed_key` with real key presses in Chromium on Linux, on the same
  four layouts, with and without its layout map; the Mac's ⌥ characters, Firefox
  and Safari only from what they document, in unit tests.
* **macOS and Windows:** from Apple's and Microsoft's documentation only. Try on a
  real one: a letter, Shift+1, a key with ⌥ or AltGr, a dead key, and a layout of
  another script; and in the recorder Alt+F4 and ⌘Q, which must be refused and not
  close the window.
