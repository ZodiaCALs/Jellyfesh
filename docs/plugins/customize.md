# Customize

The Customize plugin changes how Jellyfesh looks and is laid out: corners,
glass, the aurora behind the artwork, the typeface and text size, how
lyrics are highlighted, and which places the sidebar and Home show, in what
order. On a computer it also gives the app's commands shortcut keys of your
own. It comes with every Jellyfesh app from v0.0.7 and updates with it;
the same plugin is also published as a separate download
(`org.jellyfesh.customize`, signed with the Jellyfesh release key).
Customize is part of **Jellyfesh Pro**. How it works inside:
`plugins/customize/README.md` and ADR-0020; how the apps read, show and
record its shortcut keys: [`docs/shortcut-keys.md`](../shortcut-keys.md).

## What it is

The plugin is only its settings: it never uses the network and keeps
nothing else. When you change a setting, every Jellyfesh window tries the
new look at once, and a bar says "Trying a new look." with **Undo** and
**Keep**: Keep keeps it, Undo (or leaving the page) puts the look you had
back (ADR-0046). What you leave at its default stays as the app has it
(the Luminous look of v0.0.6).

## Set it up

1. In Jellyfesh's settings, open the plugin **Customize** (among the
   extensions) and change what you like: the whole app shows it as you go.
   **Reset to Defaults** tries every default.
2. Press **Keep**. Keeping a look needs **Jellyfesh Pro**: without it you
   can try every setting, and Keep opens the Pro sheet; once a code turns
   Pro on, the look you tried is kept. Without Pro the app keeps its own
   look.

## Settings

| Group | Setting | Choices (default first) |
| --- | --- | --- |
| Look | Corners | 1; from 0 (square) to 2 (very round) |
| Look | Glass | 1; from 0 (solid panels) to 1 |
| Look | Aurora | 0.75; from 0 (none) to 1 |
| Look | Typeface | System, Rounded, Serif, Monospaced (your system's own fonts) |
| Look | Text Size | 100%; from 85% to 130% |
| Look | Density | Standard, Compact, Roomy |
| Lyrics | Weight | Bold, Regular, Medium, Semibold, Heavy |
| Lyrics | Highlight | Artwork (colours from the cover), Accent Colour, Custom Colour |
| Lyrics | Highlight Colour | #FF8A3D, for Custom Colour |
| Layout | Sidebar | which of Home, Albums, Artists, Songs, Playlists, Favourites, Search and Sources show, in your order |
| Layout | Home | which of Library Summary, Recently Added, Recently Played, Most Played and Favourites show, in your order |
| Layout | Now Playing | Stage, Artwork or Lyrics |
| Layout | Player Bar | Bar, Compact or Floating |
| Shortcut Keys | one for each command | the key the app has; one you record; or none |

The settings are in English, Simplified Chinese, Traditional Chinese and
Japanese.

Customize 0.0.8 (Jellyfesh v0.1.1) has no **Glow**: lyrics are drawn crisp
(ADR-0038). A glow chosen before is dropped the next time Jellyfesh starts;
your other choices stay. **Vinyl**, the turning record on Now Playing, is
part of Customize too, but its button is on Now Playing itself and the app
keeps the choice, so it works without changing anything here (with Pro).

## Shortcut keys

From Customize 0.0.9 (Jellyfesh v0.1.2), on macOS, Windows and Linux and in
Jellyfesh Web, every command of the app has a row under **Shortcut Keys**, with
the key it has now:

* **Playback:** Play or Pause, Stop, Next Song, Previous Song, Skip Forward and
  Skip Back 5 Seconds, Volume Up and Down, Mute, Shuffle, Repeat, Add to
  Favourites;
* **the window:** Now Playing, Lyrics, Queue, Show Translations, Desktop Lyrics,
  Open Mini Player, Refresh;
* **the places:** Home, For You, Albums, Artists, Songs, Playlists, Favourites,
  Downloads (not on the web), Search, Sources, Settings, and Back.

Click the key and press the new one, alone or with Ctrl, Alt and Shift (⌃, ⌥, ⇧
and ⌘ on a Mac). **Esc** leaves it as it was, **Backspace** takes the key away,
and **Use Default** brings back the app's own. The new key works at once, while you try
it; **Keep** keeps it, as with a look.

* **A key another command has:** Jellyfesh says which, and **Replace** gives the
  key to this command and takes it from the other.
* **Keys it does not take:** the ones text fields, your system or your browser
  need, such as ⌘C, Alt+F4 or Ctrl+T in a browser. It says why.
* **A letter alone** (K for Shuffle) works too, but not while you type in a text
  field.
* A letter is the one on your keyboard's layout, not a place on the keyboard.

Media keys go on working as before. Android has no shortcut keys, so it does not
show these rows.

## What the app keeps in its own hands

* Settings is always in the sidebar, and at least one place of your library
  stays there; a place listed twice shows once.
* Numbers stay within their ranges whatever the plugin says.
* **Reduce Transparency** and **Reduce Motion** in your system settings
  still win over Glass and the aurora.
* Each app uses its platform's own fonts for the typeface (no fonts are
  bundled). Android keeps its four bottom tabs and orders the Library
  switcher by your sidebar order.
* One appearance plugin is active at a time: the first one turned on.

## Privacy

Customize sends nothing anywhere. Its settings are stored with Jellyfesh's
other settings on this device.
