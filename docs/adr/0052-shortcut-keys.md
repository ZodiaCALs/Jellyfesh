# ADR-0052: Shortcut keys: the person's own, recorded in Customize

* Status: **Accepted** (the owner's v0.1.2 request)
* Date: 2026-12-28
* Extends: ADR-0020 (Customize), ADR-0046 (one more thing to try)
* Adds: plugin API 1.7 (settings schema profile 1.7, `"format": "shortcut"`),
  `LookSnapshot::shortcuts`, the queries `shortcut_for`, `plugin_shortcuts` and
  `choose_shortcut`

## Context

For v0.1.2 the owner asked: "also allow customize Shortcut key in the plugin".
The plugin is Customize, which is part of Jellyfesh Pro.

Until now every app had its keys in its own code: menus and an event monitor on
the Mac, accelerators in the window on Windows, GTK's accelerators on Linux, a
key handler on the web. Android has none. The shared keys (`docs/ui.md`,
Keyboard) were the same; the others followed each platform, and nothing said
which key a command had where.

## Decision

### 1. The core has the commands and their keys

`jf_plugin_model::shortcuts` has one list of **commands**, 31 of them, in three
groups (Playback, View, Go): what every desktop app can do with a key today,
and what it can do and had no key for. A command is an id that never changes
(`play_pause`, `next`, `mini_player`…); the apps carry them out and name them in
their own words. Jellyfesh Web has no Downloads place, so it has 30.

A **key** is modifiers (Ctrl, Cmd, Alt, Shift) and one key, stored as a text
that says the same on every platform: `Ctrl+Shift+K`, `Cmd+Alt+M`, `Space`,
`F5`, `Left`, `Ctrl+Plus`. It is read in any order, letter case and by any usual
name, and stored in one spelling. A letter is **the character on the person's
layout**, not a place on the keyboard: `Ctrl+Z` is the key that types z, on a
French and a German keyboard too. A symbol is what its key types alone, so
Ctrl+Shift+1 is never `Ctrl+!`.

**The defaults are the keys each app had**, for macOS, Windows, Linux, the web on a
Mac and the web elsewhere, in one table that a golden test holds. A command
can have two (Refresh on Windows: Ctrl+R and F5). Nothing changes for anyone who
records none.

### 2. Which keys a command can have

Any key with a name or a character, plain letters too; those do nothing while a
text field has the focus. Refused, each with its reason
(`ShortcutRefusal`), which the apps put into words:

| Reason | For example |
| --- | --- |
| Text editing | ⌘C, Ctrl+V, Backspace, Delete |
| Moving around in the app | Tab, Enter, Esc, the arrows and the page keys alone |
| The system | ⌘Q, ⌘W, ⌘H, Alt+F4, everything with the Windows key, screenshots |
| The browser (web only) | Ctrl+T, Ctrl+W, Ctrl+N, F5, Alt+←, the size of the page |
| The app | keys it has for something that is no command here: ⌘O, Ctrl+Q on Linux |
| Unknown | dead keys, media keys, an input method at work |

A command can always have its own default, whatever the table says (Esc is
Back's). One recorded key takes the place of all the command's defaults; "none"
is a choice too.

### 3. Two commands never share a key

A key the person chose is that command's, whoever has it by default: the
other command goes without it, and has it again as soon as it is free. When two
commands chose the same key (only a file edited by hand can say so), the first
in the list has it. So the resolved keys never have one twice.

### 4. The setting is the plugin's: plugin API 1.7

Settings schema profile 1.7 adds `"format": "shortcut"` to strings, with
`"x-jf-command"` for the command it sets: empty for the platform's own key,
`none`, or a key. A schema has each command once, and may have 64 properties
instead of 32. **API 1.7 is the schema profile only**, as 1.6 was (ADR-0039): the
WIT package stays 1.5.0, and the host reads the keys from the plugin's settings
itself, so older plugins load as before.

Customize 0.0.9 has a **Shortcut Keys** group at the end of its settings, one
setting for each command.

### 5. The Look slice carries the keys in force

`LookSnapshot::shortcuts` lists every command of the platform with its keys:
their text, their key caps in the platform's order (⌃ ⌥ ⇧ ⌘ on a Mac; Ctrl,
Alt, Shift elsewhere), their parts, whether they work while a text field has the
focus, and whether they were changed. It is always filled: without Pro, without
Customize or with nothing recorded it has the defaults. It is empty on phones.

Recorded keys are **Pro** exactly as the rest of Customize is, and they are
**tried** with Keep and Undo (ADR-0046): a key works at once, in every window, and
Undo gives it back.

### 6. An app says which key was pressed, the core which command it is for

`shortcut_for(press, typing)` answers with the command. A `PressedKey` is what
the toolkit knows: the modifiers held, what the key types alone (or its name),
what it types with Shift, and what it types on a layout with Latin letters. The
rules for layouts are the core's:

* a key that types a digit alone or with Shift is that digit, so ⌘1 works on a
  French keyboard, whose digits need Shift;
* a letter of another script (Cyrillic, Greek, Hebrew…) is the Latin letter
  of the same key where the system can say which that is, as in the systems' own
  shortcuts;
* anything else is the character it types.

### 7. Recording a key

A shortcut setting's row shows its key caps. A click on them listens for a key,
and **every key pressed then goes to the core** (`choose_shortcut`), which answers:

| Answer | The app |
| --- | --- |
| Waiting (only modifiers are down) | goes on listening |
| Done, with the settings that change | makes the changes and tries them |
| In use by another command, with the changes Replace makes | asks: Replace or Cancel |
| Refused, with the reason | says why, and goes on listening |
| Cancelled (Esc) | stops |

Backspace and Delete alone mean no key. Replace takes the key from the other
command, which is left with none if it had recorded it. The platform's own key
again (Reset) asks the same question when another command has it. So every app
does the same, and has no rule of its own.

## Consequences

* The apps' own tables of keys go: menus, tooltips and the list in Settings ›
  About show what the Look slice says.
* A few accidents of the old handlers are gone: on Linux, Ctrl+→ and Shift+→ in a
  text field move its caret, as on Windows; on the web the Windows key no longer
  counts as Ctrl, and an extra Shift no longer goes unnoticed.
* Apps before v0.1.2 refuse Customize 0.0.9 (it declares API 1.7) and keep the one
  they have.
* A new command is a line in the core's list with its defaults, a setting in
  Customize with its words, and one more case in each app.

## Tests

Property tests: any text is read without a panic; every key comes back from its
text, its modifiers in any order; whatever was chosen, no key is in two commands,
none is refused, and an answer does what it says. Golden lists hold each
platform's defaults. The plugin host's tests hold the API version, Customize's
that it has a setting for every command, with words in four languages.

## Not chosen

* Keys that work while Jellyfesh is in the background: the systems' media keys do
  that, and a global key needs a permission on most of them.
* Several keys in a row (⌘K, then S), and more than one recorded key for a
  command.
* Keys by their place on the keyboard: a person reads the letter on the key.
