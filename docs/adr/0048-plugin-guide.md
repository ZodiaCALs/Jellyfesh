# ADR-0048: The plugin guide: how to add, allow, turn off and install plugins, shown once at the first start

* Status: **Accepted** (the owner's v0.1.2 request)
* Date: 2026-12-28
* Extends: ADR-0042 §1 (the welcome guide), ADR-0033 (Allow Unofficial
  Plugins)

## Context

For v0.1.2 the owner asked: "make a tutorial of managing plugins for the
first startup". Jellyfesh is empty until a person adds a folder or a source,
and what plugins are, where they are kept, and why some are off until they
are allowed was only in the documentation.

## Decision

### 1. One guide of five short pages, with the real controls

**Managing Plugins** is a sheet over the window. Each page says one thing in
a sentence or two and has the thing itself under it, not a picture of it:

1. **What Plugins Are**: sources and extensions, and what a plugin can reach.
2. **Add a Source**: the services of Add a Source; choosing one opens its
   sign-in, and the guide goes on after it.
3. **Unofficial Plugins**: why they are off, and Allow Unofficial Plugins
   with its warning.
4. **Turn On, Update and Uninstall**: the installed plugins, each with its
   Enabled switch.
5. **Install from a File**: what a .jfpkg file is, Install from File…, and
   where all of this is afterwards.

The controls are the ones of Settings › Sources and Settings › Extensions:
the same commands, the same warning, the same words. The guide adds no rule
of its own.

### 2. Shown once, never in the way

`Settings::plugin_guide_seen` (off by default, and for settings saved before
v0.1.2) says whether it has been seen. Every app opens the guide while it is
off: at the first start when the welcome guide closes, and for people who
have seen that one already, at the first start after the update. Closing it in any
way (Skip, Done, Esc or Back, the close button) turns the setting on, and
**once on, the core keeps it on**, as `welcome_seen` (ADR-0042 §1).

**Plugin Guide…** opens it again and changes nothing: in Settings › Sources,
in Settings › Extensions, and in Settings › About under Welcome Guide….

It waits for the opening animation, and for a sheet that is already open. It
is not shown in test runs unless they ask for it (`?e2e&plugins`).

### 3. The words

In `docs/ui.md` ("Plugin Guide"), with their translations in
`docs/translations.md`.

## Consequences

* A new person meets two sheets at the first start. Both can be closed at
  once with one key, and neither comes back.
* What a page shows follows the build: a store build without unofficial
  plugins (ADR-0033) has four pages, and Jellyfesh Web shows only what it can
  do.

## Not chosen

* Pointing at the real Settings page with bubbles: it breaks when a page
  scrolls, is hard to use with a screen reader, and would have to be drawn
  five times.
* Putting it into the welcome guide: that one is about the app and the law,
  and would become too long to read.
