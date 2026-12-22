# ADR-0046: Trying looks before keeping them: Settings › Appearance and Customize try a look on the whole app, with Keep and Undo

* Status: **Accepted** (the owner's v0.1.1 hotfix request)
* Date: 2026-12-22
* Amends: ADR-0039 §1 (choosing a Pro look without Pro opened the Pro
  sheet; it is now tried, and keeping it opens the sheet), ADR-0020
  (Customize's settings applied as they changed; they are now tried first),
  [`../core-api.md`](../core-api.md) ("Settings", "The look", the new
  "Trying looks"), [`../ffi.md`](../ffi.md)

## Context

The owner asked to "add appearance change preview at the page", as a hotfix
that does not change the version number (0.1.1 stays). Asked how, the owner
chose:

* **Both pages:** Settings › Appearance, and Customize's settings
  (Settings › Extensions › Customize: corners, glass, aurora, typeface, text
  size, density, lyrics weight and highlight, the sidebar and the other
  layout lists), in all five apps.
* **"Try on the whole app":** choosing an option changes the whole app for
  a moment, with **Keep** and **Undo**, rather than a separate picture.
* **Without Pro, preview only:** a Pro look (a glass style, the Fluid
  backdrop, Customize's settings) can be chosen and seen; keeping it needs
  Jellyfesh Pro, and the Pro sheet opens.

Before, every choice on Appearance was saved at once (`SetSettings`), and
Customize's settings were stored as they changed (Windows and Jellyfesh Web
behind a Save button). Choosing a Pro look without Pro opened the Pro sheet
and the choice in use stayed (ADR-0039 §1).

## Decision

### 1. The core holds the trial

A **trial** is an overlay over the saved settings, in the core's memory
only:

* `Command::TrySettings { settings }`: a modified copy of the `Settings`
  slice, like `SetSettings`, of which only the looks are read (below).
* `Command::TryPluginSettings { id, settings_json }`: an appearance plugin's
  settings, checked against its schema as `SetPluginSettings` checks them.
  Any other plugin's fail: "{name} does not change the look, so its settings
  are saved, not tried".
* `Command::KeepTrial` and `Command::UndoTrial`.
* The **`Trial`** slice (`Snapshot::trial`, `Event::Trial`): `TrialSnapshot
  { version, active, changes, plugin, plugin_settings_json, needs_pro,
  keeping }`.

The **looks** are `Settings`' `appearance`, `hue_source` (Follow Artwork,
the swatches and the custom hue), `transparency`, `glass_style`,
`panel_material`, `now_playing_background` (with the older `style` kept in
step), `fluid_motion`, `lyrics_size`, `lyrics_align`, `show_translation`,
`show_romanization` and `show_lyrics_bar`, and the appearance plugin's
settings. Everything else applies at once as before: Reduce Motion and
Transparency, the app icon, the language, the mini player, Desktop Lyrics,
the vinyl record and every setting that is not about looks. A test fails
when `Settings` gains a field that is not named a look or not.

While a trial is on, the `Settings` slice shows the saved settings with the
tried looks, and the `Theme` and `Look` slices resolve from them, so every
window and every surface shows the trial. Several tries make one trial; a
try that brings every look back to the saved one ends it. During a trial,
`SetSettings` saves its other fields with the saved looks and adds its
looks to the trial; `SetPluginSettings` or `ResetPluginSettings` of the
tried plugin stores its settings and ends that part of the trial (the
`Sources` slice goes out first). Nothing tried is written: quitting or a
crash leaves the saved look.

### 2. A plugin's look for settings that are not stored

`PluginHost::appearance_look_for(id, settings_json)` checks the settings
(`check_settings`, the check `set_settings` makes), then, in one job on the
plugin's worker, calls `meta.settings-changed` with them, `appearance.look`,
and `meta.settings-changed` with the stored settings again (the instance
starts afresh if that fails). Nothing is written and Pro is not asked: the
core decides what shows. The core asks one call at a time; a try made while
one is asked is asked once it answers, so a dragged slider costs a few
calls, and the last tried look shows until the next one comes.

### 3. Pro: a preview, kept with Pro

A trial **tries a Pro look** when it changes the glass style to one other
than Standard, changes the backdrop or Fluid Motion while the tried backdrop
is Fluid, or tries the appearance plugin's settings (Customize is Pro).
`needs_pro` is set while it tries a Pro look and Pro is off.

Without Pro, the tried glass style, the tried backdrop with its motion and
the tried plugin's look show anyway (the preview); looks the trial leaves
alone follow Pro as before. Choosing a Pro look without Pro no longer opens
the Pro sheet; the Pro badges stay.

**Keep** saves the tried looks and stores the plugin's settings (the
plugin's first: if they cannot be stored, the trial stays). While
`needs_pro`, Keep saves nothing: the trial waits (`keeping`) and the apps
open the Pro sheet. When a code or a purchase turns Pro on, the core keeps
the trial itself, so the apps carry nothing across the sheet. Another try,
or Undo, ends the wait. **Undo** drops the overlay.

### 4. The pages

* **Settings › Appearance:** every look is tried. The hue and transparency
  sliders try while they move (most apps limit how often: at most every 60
  to 100 ms, or once a frame). Fluid Motion shows while the `Look` slice's
  backdrop is Fluid: with Pro, or while Fluid is tried.
* **Customize's settings:** every change is tried, sliders while they are
  dragged, and the form shows the tried settings
  (`TrialSnapshot::plugin_settings_json`). There is no Save for an appearance
  plugin (Windows and Jellyfesh Web had one), and Reset to Defaults is tried
  too (`{}`, every default). Other plugins' settings are saved as before.
* **The bar:** "Trying a new look." with "Keep it, or Undo to go back." (or
  "Keeping it needs Jellyfesh Pro."), **Undo** and **Keep**. macOS shows it
  under Settings' tabs, Windows under the section pills, Linux under
  Settings' header bar, Android floating above the player and the tab bar,
  Jellyfesh Web at the top of Settings and of the Customize sheet. VoiceOver, Narrator and Orca are told when it comes; on Android
  and the web its words are a polite live region.
* **Leaving undoes:** another Settings section, another page, closing
  Customize's row or sheet, or closing the window undoes what was not kept
  (Android: not a rotation or another configuration change).
* The words are in English, Japanese, Simplified and Traditional Chinese in
  each app's string tables.

### 5. Jellyfesh Web

Jellyfesh Web has no core actor: `jf_web::trial` (`LookTrial` in the
browser) keeps the same overlay and rules, and a test runs the same tries
through it and through jf-core and compares what they show. The tried
plugin's look comes from its worker (`appearance.lookFor`), without storing
anything.

## Consequences

* A look can be seen everywhere before it is kept, and nothing is saved by
  trying.
* Pro looks can be tried without Pro; only keeping them needs it.
* The FFI changes add types, commands, a slice and an event; `Snapshot`'s
  `trial` has a default in every language and in JSON, so stand-ins that
  build a snapshot need no change. No version number changes.
* A Customize try costs three plugin calls, coalesced while a slider moves.

## Tests

* jf-core: the overlay (every look tried and named; settings that are not
  looks are never tried; every field of `Settings` named; a trial back at
  the saved looks is empty; tried values kept in range; which trials need
  Pro), the look resolved without Pro for a tried glass style or backdrop,
  and end to end: a tried look shows and Undo brings the saved one back;
  Keep saves and nothing tried survives a restart; settings that are not
  looks apply at once during a trial; a Pro look shows without Pro and
  Keep waits for a code; Undo takes the preview away; an appearance
  plugin's settings are tried without being stored (a dragged slider ends
  at its last value; a restart leaves the stored settings; Keep with Pro
  stores them); only appearance plugins' settings are tried.
* jf-plugin-host: a look for settings that are not stored, which stay as
  they were.
* jf-ffi: the golden types (`tests/contract/ffi-types.json`); the Kotlin
  and C# bindings.
* Each app: its rules (what a change sends, what the bar says, what Keep
  does, what a form shows, leaving), its slice and conversions; Linux under
  Xvfb and Jellyfesh Web end to end (Playwright) with the bar.

## Not done (open questions)

* The macOS, Windows and Android apps could not be run here; CI builds them
  and runs their tests.
