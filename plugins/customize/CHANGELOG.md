# Changelog: Customize plugin

## 0.0.8 — unreleased (Jellyfesh v0.1.1)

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
