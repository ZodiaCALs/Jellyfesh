# ADR-0056: Movement: Lively, Calm or Off, in the whole app

* Status: **Accepted** (the owner's v0.2.0 request and answers)
* Date: 2026-12-31
* Extends: ADR-0045 (quick switches), ADR-0013; amends `docs/design-controls.md` ("Motion")

## Context

The owner asked: "make animation of transition session on panels, make full animation of the app", and chose
"in all five apps, pages, lists, covers, buttons, sheets and Now Playing get smooth transitions", with "a setting with
Lively, Calm and Off. It starts on Lively."

For v0.1.1 they asked for the opposite of slow: "optimize the animations switching panels and windows". ADR-0045
made every switch short and small, and several apps change some things without any movement at all: the
sections of Settings, Now Playing's panes, rows that come and go, a heart.

Both hold. What makes movement feel slow is waiting: a curve that starts late, a view that takes no clicks until it is
there, a long tail. What makes it feel alive is a quick start, a direction that says where things went, and a soft end.

## Decision

### 1. The setting

**Settings › Appearance › Animations**: **Lively** (the default), **Calm**, **Off**. "Lively is springy, Calm is soft and
short, and Off changes everything at once." `Settings::animations`, applied at once (not a tried look).

What an app does follows from it and from two things that are there already, the system's own setting for less
movement and Reduce Motion and Transparency:

| Animations | The system or Reduce Motion asks for less | What moves |
| --- | --- | --- |
| Off | either way | nothing: every change shows at once |
| Lively or Calm | yes | short fades only, at most dur-1 (ADR-0045's rule) |
| Lively | no | the Lively column below |
| Calm | no | the Calm column below: what v0.1.2 did, and the same soft way for what had none |

With the system's animations turned off altogether (Linux) it is Off. `tests/contract/movement.json` holds this table and
the springs, and every app's own rule is tested against it.

### 2. Springs

Lively moves on springs, which start at once and can be turned round at any moment without a jump. A spring is
written as Apple writes it, a **response** (ms) and a **bounce** (0 to 1); with a mass of 1 its stiffness is
`(2π / response)²` and its damping ratio `1 − bounce`. Two are enough:

* **the standard one** (`movement.response` 340 ms, `movement.bounce` 0.16) for pages, panels, sheets, rows and
  everything that travels;
* **the snappy one** (`movement.snappy-response` 260 ms, `movement.snappy-bounce` 0.34) for small things under a finger:
  buttons, hearts, switches, the play button on a cover.

Fades beside them are short (`movement.fade`, 140 ms) and always reach full opacity before the movement has settled.
Toolkits without springs take the samples of the contract. Calm keeps Misty's curves and the `switching` lengths.

### 3. What moves

The movements are listed in `docs/ui.md`, "Movement", with both columns; the values are the token group `movement`.
In short:

* **Places and pages** come from where they are: down the list of places from below, up from above; a page that is
  opened comes from its cover, which grows into the page's own; Back is the same the other way.
* **Sections of a panel** (Settings, Now Playing's panes, the phone's Library, Search's kinds, guides, the control
  panel) slide a little towards the side of the section chosen, and the mark of the choice glides there.
* **Lists and covers** come in one after another the first time a page shows them, the first screenful only.
* **Rows** that are added, removed, sorted or dragged glide to their new places.
* **Buttons, covers, switches, hearts** answer the pointer and the finger.
* **Sheets, menus, popovers, notices** grow from what opened them and go back there.
* **Now Playing** grows out of the player, its parts one after another; the next song comes from the side it
  is on; the artwork rests while paused.
* **Lyrics** glide line after line; words are ADR-0059's.

### 4. Rules that keep it quick

1. **It starts in the frame after the click**, and nothing waits for it: the new view is there and takes clicks, keys
   and scrolling from its first frame. A second click during a movement acts at once and turns it round.
2. **Most of the way is done in 200 ms**, all of it in 500.
3. **Only opacity and transforms** (ADR-0045 §2). Never blur, material, shadow, size or layout. A row that makes room
   moves its neighbours by transforms over a layout that is already the new one.
4. **Once, and only what is seen.** A list comes in the first time; not on Back, not after a refresh, not while
   scrolling; rows below the first screen are simply there.
5. **Nothing moves by itself**: no loops and no idle movement but what shows that music plays (the level glyph,
   Vinyl, Fluid, the lyrics).
6. **Nothing hidden animates**, and nothing animates a window that is not seen.
7. Long lists scroll as fast as without it: no movement is attached to a row while it scrolls.

### 5. The opening animation

Its own switch stays (ADR-0047). With Off it does not play.

## Consequences

* Two columns to test in every app; the tests look at the plan (what moves, how far, how long), and pictures are taken at
  rest.
* Lively takes a little longer to settle than v0.1.2's switches, and shows the new page as early.

## Not chosen

* One slider for speed: people know what they like, not how many milliseconds.
* Bounce on pages in Calm; blur between pages; parallax; anything that follows the pointer.
