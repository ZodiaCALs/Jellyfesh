# ADR-0050: Page layouts: the top bar with the search field, the icon rail, and a compact Home

* Status: **Accepted** (the owner's v0.1.2 request)
* Date: 2026-12-28
* Amends: ADR-0023 (one layout in every app: the sidebar)
* Extends: ADR-0046 (two more looks to try)

## Context

For v0.1.2 the owner asked: "make more main page layout options, for example
make the nav bar at the top with the search bar in it". Asked which others, the
owner chose the **icon rail** and the **compact Home**.

## Decision

### 1. Navigation: Sidebar, Top Bar or Icon Rail

`Settings::navigation` says where the places are in a window 761 px (or dp) and
wider. Narrower windows and phones keep their tabs (ADR-0023), whatever it says.
All three show the same places in the same order: the look's `sidebar`
(Customize can choose and order them).

* **Sidebar** (the default): the floating panel at the side, as it was.
* **Top Bar**: a floating bar along the top, 56 px high, with the same glass
  and corners as the sidebar. In it, from the start: the app's mark (the
  jellyfish, without the name), the places as capsule buttons with icon and
  name, the **search field**, and at the end Open Files… and Settings as icon
  buttons. The place shown is a filled capsule.
  * The search field takes Search's place among the places, and shows while
    Search is one of them. Typing in it opens Search with the results, whose
    own field is then gone: there is one search field. The key for Search puts
    the focus in it; Esc clears it, and again goes back.
  * The bar has room for what it can: the names of the places fold away, all at
    once, when they no longer fit (icons with tooltips); the field is 320 px wide
    and gives up to 200 px of it first.
  * On the Mac the window's three buttons are at the bar's start; on Windows the
    window's buttons at its end. The rest of the bar moves the window.
* **Icon Rail**: the sidebar's panel, 68 px wide, with the places as icons in
  44 px targets and their names as tooltips (and for screen readers); the mark on top,
  Open Files… and Settings at its foot.

Pages do not change: each keeps its title, its buttons and its own scrolling, and
gets the room the panel leaves. The player stays where it is.

### 2. Home: Shelves or Compact

`Settings::home_layout`. The sections and their order are the look's `home` in both.

* **Shelves** (the default): as it was.
* **Compact**: every section is columns of small rows: a cover of 44 px, the title
  over the artist, and a song's length at the end. As many columns as fit, each at
  least 260 px wide, and four rows at most, so a section is one glance high. A row
  does what the shelf's card does (a song plays, an album opens), has the same
  menu, and shows Play over its cover while the pointer is on it. "See All" is where it
  was. The library's size and For You keep their form.
  It applies to phones too, in one column.

### 3. They are looks, and free

Both are tried on the whole app, with Keep and Undo (ADR-0046 §4):
`TrialChange::Navigation` and `TrialChange::HomeLayout`. Neither needs Pro.

They are a new group of Settings › Appearance, **Layout**, after Transparency:
**Navigation** with a small picture of each layout, as Theme has, and **Home**.
Navigation is not offered where a window is never wide enough (phones).

## Consequences

* Each app has one description of its places and three views of it; a new place
  is added once.
* The sidebar stays the default, so nothing changes for anyone who does not
  choose it.

## Not chosen

* Spotlight, a Home with one large album: offered, not chosen by the owner.
* A search field in the sidebar and the rail: Search is a place there.
