# ADR-0049: The mini player's layouts, shapes and sizes, and hiding at the screen's edge

* Status: **Accepted** (the owner's v0.1.2 request)
* Date: 2026-12-28
* Amends: ADR-0026 §4 (the mini player: one layout of one size)
* Adds: the crate `jf-window`, the token group `mini-window`, fields of
  `Settings::mini_player`, `LookSnapshot::mini_window`

## Context

For v0.1.2 the owner asked: "add function to adjust the shape and size of the
small preview window when putting the app background, add more layout options
for the small window", and "allow hide the small window to the side of the
screen for pro users". Asked which layouts, the owner chose **Cover** and
**Bar** beside today's card.

The five mini players had one layout each, with their own numbers: the Mac's
panel of 340 × 122, Linux's window, the web's picture-in-picture window of
420 × 148, Windows' main window in its compact overlay, and Android's
picture-in-picture.

## Decision

### 1. The core lays the window out

`Settings::mini_player` gains `layout`, `shape`, `size`, `width`, `height` and
`hide_at_edge`. The `Look` slice has `mini_window`: every length of the window
resolved from them, the look's corners and text size, and Show Lyrics Line.
The crate `jf-window` works it out, for the core and for Jellyfesh Web; the
apps draw what it says and have no numbers of their own.

* **Layout**: **Card** (the cover with the lines and the buttons beside it;
  the default), **Cover** (the cover alone; the lines and the buttons show over
  it while the pointer is on the window or it has the keyboard's focus), **Bar**
  (one thin row).
* **Shape**: **Rounded** (the default; the look's corners), **Square**, and
  **Capsule** (round ends; a circle with the Cover layout, with the song's
  progress as a ring).
* **Size**: **Small**, **Medium** (the default), **Large**, or **Custom**
  once the person dragged the window's edge:

  | | Small | Medium | Large | Dragged |
  | --- | --- | --- | --- | --- |
  | Card | 288 × 100 | 340 × 122 | 424 × 152 | 260 × 92 to 720 × 220 |
  | Cover | 168 | 224 | 320 | 120 to 640, square |
  | Bar | 320 × 44 | 400 × 52 | 520 × 64 | 260 × 40 to 960 × 88 |

  While it is dragged the app shows `mini_window_sized` (the nearest size the
  layout can have, with every part of it), and saves the size when the person
  lets go.

These are free, and apply at once: they are not tried looks (ADR-0046), since
the mini player is not on the page that would show the bar.

### 2. Hide at the Screen's Edge (Jellyfesh Pro)

Dropped within 8 px of the left, right or top edge of the screen, the window
is kept there: when the pointer leaves it, it slides past the edge after
600 ms, and a small tab stays (12 × 72 px). The pointer on the tab, or a click
or tap on it, brings the window back.

`mini_window_dock` answers where the window shows, hides and leaves its tab,
from its place and the displays; the apps ask it when the window was moved,
was resized or the displays changed. It is `None` clear of the edges, at an
edge where the desktop has something of its own (a taskbar, the Dock, the menu
bar), and where another display goes on past the edge. The bottom edge is not
one of them: the taskbar and the Dock are there.

* It does not hide while a menu of it is open, while it has the keyboard's
  focus, or while it is dragged. Dragging it away from the edge ends it.
* With Reduce Motion it does not slide: it fades (dur-1).
* The setting is on by default; without Pro it does nothing, and its row in
  Settings shows off with the Pro badge and opens the Pro sheet.
  `MiniWindow::hide_at_edge` is what the apps follow.

### 3. The mini player's own menu

A secondary click on the window (and a long press) opens: **Layout**,
**Shape**, **Size** (each with its choices, the one in use checked), then
**Keep on Top**, **Show Lyrics Line**, **Hide at the Screen's Edge**, then
**Open Jellyfesh** and **Close Mini Player**. The same settings as Settings ›
Appearance › Mini Player. On Wayland, where only the desktop can keep a window on
top, **Keep on Top…** comes first and opens the desktop's own window menu, and
Settings has no such row.

### 4. The platforms

| | Layout | Shape | Size | Hides at the edge |
| --- | --- | --- | --- | --- |
| macOS | yes | yes | yes, dragged | yes |
| Windows | yes | yes | yes, dragged | yes |
| Linux on X11 | yes | yes | yes, dragged | yes |
| Linux on Wayland | yes | yes | yes, dragged | no: an app cannot place its windows |
| Jellyfesh Web | yes | no: the window is the browser's | yes | no |
| Android | Card and Cover, as the picture-in-picture window's proportions; the system allows none wider than 2.39 to 1, so no Bar | no: the window is the system's | no: the system's sizes, and the person's fingers | no: the system does it |

A row an app cannot offer is not shown. Windows' mini player becomes a window
of its own (without a title bar, always on top while Keep on Top is on) in
place of the main window's compact overlay, which has no other shape and a
smallest size of its own.

Each app keeps the window's place itself: a place belongs to a computer's
displays, not to the settings. `mini_window_first_place` is where it opens
first (the top corner at the end), `mini_window_resized` where it goes when
its layout or size changes (it grows into the screen).

## Consequences

* One set of numbers, tested once: a property test makes windows of every
  layout, shape, size, corner and text size, and checks that each part has its
  room and no corner is larger than half the height.
* The Mac's card is what it was, but for its buttons (31 and 29 px, once 34 and
  32), which leave the line being sung 4 px of room; Linux's, Windows' and the
  web's become that card.

## Not chosen

* The layouts Lyrics (a window of lyrics) and Disc (a turning record): offered,
  not chosen by the owner. Desktop Lyrics (v0.0.8) is the window of lyrics.
* A docked window that reserves its strip of the screen: the mini player is
  small and comes and goes.
