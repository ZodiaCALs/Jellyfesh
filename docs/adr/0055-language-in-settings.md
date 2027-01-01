# ADR-0055: The language is chosen in Settings, in every app

* Status: **Accepted** (the owner's v0.2.0 request)
* Date: 2026-12-31

## Context

The owner asked: "allow language choose in settings". Jellyfesh Web has had the choice since v0.0.3; the four
apps follow the system's language only. The words exist in English, Simplified Chinese, Traditional Chinese and
Japanese.

macOS and Android each keep a language for each app themselves (System Settings › General › Language &
Region › Applications, which writes `AppleLanguages` into the app's defaults; Settings › Apps › Language,
`LocaleManager`, from Android 13). Windows and Linux have nothing of the kind for an app that is not from a
store.

## Decision

* **Settings › Appearance › Language**: **System**, **English**, **简体中文**, **繁體中文**, **日本語**, each in its own
  language and script, in this order. "The language Jellyfesh is shown in." The group's heading has a globe and, when
  the app is not in English, the word "Language" after its own ("言語 · Language"), so that who cannot read the
  language it is in finds it.
* **The app keeps the choice, not the core.** It is needed before the core starts, and on macOS and Android the
  system keeps it: the app reads and writes that one place, so the system's page and Jellyfesh's never disagree.
  Windows and Linux keep it with their other settings of the app (beside the copy for the opening animation).
* **System** means what the system says, as before.
* **It applies at once where the app can do that well**: Android (the activity is made again, the place, the scroll
  positions and playback stay), Jellyfesh Web, and any other app whose helper makes it work without a flaw. Where it
  cannot, the row says "Jellyfesh changes its language when it starts again." with **Restart Now**, which closes Jellyfesh
  and opens it again where it was; music goes on from its place when Resume Playback is on.
* **Everything follows**: menus, dialogs of the app, dates, numbers and sorting, screen-reader names, the names plugins
  translate, and what sources say (`set_language(tag)`: the app tells the core the language in use, one of `en`, `zh-Hans`,
  `zh-Hant`, `ja`, at the start and after a change). What the system draws (file panels, share sheets) follows where the
  system lets it.
* It is not a tried look: it applies without Keep.

## Consequences

* A person who chose a language in the system's page for Jellyfesh sees it in Settings, and the other way round.
* The Setup of Windows keeps its own language; the app does not take it over.

## Not chosen

* The choice in the core's settings: two truths on macOS and Android, and too late on Windows and Linux.
