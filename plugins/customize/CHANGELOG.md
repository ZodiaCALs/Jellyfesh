# Changelog: Customize plugin

## 0.0.10 (Jellyfesh v0.2.0, 2027-01-02)

* The lyrics' Weight, Highlight and Highlight Colour are the app's own now: in
  the lyrics' menu on the lyrics page, and in Settings › Appearance › Lyrics,
  with their font, their size and how words light (ADR-0059). What you had
  chosen here moves there by itself. Weight and colour stay part of Jellyfesh
  Pro.

## 0.0.9 (Jellyfesh v0.1.2, 2026-12-30)

* Shortcut Keys: a key of your own, or none, for each of the app's commands
  (Play or Pause, Next Song, Lyrics, Open Mini Player, Search…), recorded in
  the desktop apps and in Jellyfesh Web (plugin API 1.7, settings schema
  profile 1.7's `"format": "shortcut"`; ADR-0052). Left alone, each app keeps
  the keys it has.
* The setting for the bar in the window is called Player Bar (it was
  Mini-Player); its choices stay as they were.

## 0.0.8 (Jellyfesh v0.1.1, 2026-12-19)

* Typeface takes any font installed on the device as well as System,
  Rounded, Serif and Monospaced: a searchable picker in every app (plugin API
  1.6, settings schema profile 1.6's `"format": "font"`; ADR-0039). The app
  falls back to the system font where the chosen font is missing. Its
  description says so in every language.
* Lyrics have no glow (ADR-0038): the Glow setting is gone, and a glow kept
  from 0.0.7 is ignored; the other settings stay as they were. The look
  never sets `lyrics-glow`.

## 0.0.7 — 2026-11-18

* First release, with Jellyfesh v0.0.7 (plugin API 1.2, a Jellyfesh Pro
  capability): corners, glass, aurora, typeface, text size and density;
  the lyrics' weight, glow and highlight colour; the order of the sidebar
  and of Home, the Now Playing layout and the mini-player style. Settings in
  English, Chinese (Simplified and Traditional) and Japanese.
