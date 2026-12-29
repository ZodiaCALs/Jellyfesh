# ADR-0047: The opening animation: the app icon draws itself while Jellyfesh loads

* Status: **Accepted** (the owner's v0.1.2 request)
* Date: 2026-12-28
* Adds: the token group `opening` ([`../design-tokens.md`](../design-tokens.md)),
  `Settings::opening_animation` ([`../core-api.md`](../core-api.md))

## Context

For v0.1.2 the owner asked: "make a opening animation for jellyfesh icon
when starting the app, add switch in the setting".

Until now a window opened on its empty field, then the pages came in as the
core answered. The icon is a jellyfish on a tile: two arcs and a half disc
for its bell, five tentacles, all of one stroke width; ten palettes of it
exist (App Icon; Automatic is Ice in the light appearance and Steel in the
dark one).

## Decision

### 1. What it shows

A cover over the whole window, in the window's field colour, with the icon
in its middle and the name under it. In 1.5 seconds:

| From | For | What |
| ---: | ---: | --- |
| 0 ms | 280 | the tile fades in and grows from 90 %; its glow comes with it, over twice as long |
| 120 | 320 | the half disc grows from the middle of its base, with a little spring |
| 220 | 360 | the inner arc is drawn from its top down both sides at once |
| 320 | 400 | the outer arc, the same way |
| 460 | 380 | the middle tentacle is drawn from its top down; each pair further out follows 50 ms later |
| 640 | 340 | the name fades in and rises 10 px |
| 820 | 480 | the jellyfish takes one stroke: the bell is drawn in to 95 % of its width (at 35 %) and rises by 3.3 % of the icon (at 55 %), and settles; the tentacles follow it, the middle one 40 ms after it and each pair further out another 30 ms later |
| 1,240 | 260 | the cover fades while the icon and the name grow to 106 %: the window is there |

The numbers, the drawing's geometry and the ten palettes are the token group
`opening`; no app writes one down again. Every app draws the same vectors
itself (no film, no picture sequence), so it is sharp at every scale. The
name is the wordmark's artwork.

### 2. It never holds Jellyfesh up

* The app loads underneath from the first moment, as it did. The cover goes
  at its time whether or not the app is ready; the app then shows its own
  loading state.
* A click, a tap or a key ends it (a fade of 140 ms). A click that ends it
  reaches nothing underneath; a key also does what it does in the app.
* It animates opacity, scale, position and how much of a stroke is drawn, on
  the platform's compositor or render thread where it has one, so that
  loading does not make it stutter.
* It plays at a **cold start** only: not when a window is opened again, the
  app comes back from the background, or a phone is turned.
* Assistive technology does not see it: the focus and what is read are the
  window's from the start.

### 3. Reduce Motion

With the system's Reduce Motion, or Reduce Motion and Transparency in
Settings, nothing moves: the finished icon and name fade in over dur-1 and,
from 800 ms, out over dur-1.

### 4. The switch

**Settings › Appearance › Opening Animation**, on by default: "The Jellyfesh
icon draws itself when the app opens." It is `Settings::opening_animation`,
applied at once (not a tried look). Turning it on plays it once over the
window, so the person sees what they turned on.

The cover is up before the core is, so each app keeps a copy of
`opening_animation`, `app_icon` and `reduce_effects` in a small store of its
own (its preferences; the page's local storage) each time the settings
change, and reads that at the next start. Without a copy (the first start) it
plays, with Automatic's palette for the window's appearance.

### 5. Not in test runs

XCTest, Windows' `--smoke-test`, Jellyfesh Web's `?e2e` and the screenshot
tests run without it unless they ask for it (`?e2e&opening`, a step of the
smoke test), as with the welcome guide (ADR-0042 §1).

## Consequences

* The first second shows Jellyfesh rather than an empty window, and loading
  is as fast as before.
* Android shows its own splash screen before an app draws anything. It has
  the icon's tile; the cover starts from that tile, in the same place and
  size, so the two are one movement.

## Not chosen

* Holding the window back until the animation ends: it would make every start
  slower.
* A film or a picture sequence: large, blurred at some scales, and one per
  palette.
* Sound.
