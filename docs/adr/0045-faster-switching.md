# ADR-0045: Faster switching: shorter switching tokens, opacity and transforms only, pages kept, nothing animating out of sight

* Status: **Accepted** (the owner's v0.1.1 request); the `switching`
  token values are **proposed** (⚑) for the owner to approve or tune
* Date: 2026-12-18
* Amends: [`../design-tokens.md`](../design-tokens.md) (Motion, Player),
  [`../design-controls.md`](../design-controls.md) ("Motion"),
  [`../ui.md`](../ui.md) (Switching), ADR-0023 §2 (the player under Now
  Playing keeps its room)

## Context

For v0.1.1 the owner asked: "optimize the speed of the app (optimize the
animations switching panels and windows)". The owner uses the macOS app day
to day, and Windows too. Switching means: places and pages; opening and
closing Now Playing and its panes (Lyrics, Queue, Info); sheets, menus and
popovers; Settings; the mini player and Desktop Lyrics.

Every app was read for what makes a switch feel slow: long or overlapping
movements, animating expensive things (blur, materials, shadows, layout),
views torn down and built again on every switch, main-thread work in the
first frame of a movement, and animations that run where nobody can see
them.

### How it was measured

* **Linux:** the app under Xvfb (1600 × 1000) with an invented library
  (414 songs in 46 albums: the screenshot run's six albums and 40 filler
  albums of one-second tones), driven through its `show` action.
  `JELLYFESH_FRAME_TIMES=1` (new, `src/ui/frametimes.rs`) writes each frame
  of the main window (how long GTK took, from `before-paint` to
  `after-paint`) and marks where each switch starts. Debug build, GTK 4.14
  drawing with software GL (llvmpipe), on 4 vCPUs shared with other builds:
  absolute times are loose and single frames vary by ±30 ms, so builds were
  run interleaved (before, after, before, after) and medians compared.
  "Settled" is when the last frame of the switch ends (its movement over);
  "first" is when the first frame after the click ends.
* **Jellyfesh Web:** Playwright 1.63 with headless Chromium against the
  mock servers; the new end-to-end test (`tests/e2e/switching.spec.ts`)
  measures in the page from the click until the new view has finished
  arriving. The base build (7966cc1a) ran the same test through the same
  mocks.
* **macOS, Windows, Android** cannot run here. The findings below come from
  the code and the platforms' documented behaviour (checked 2026-12-18:
  Apple's documentation data for `withAnimation(_:completionCriteria:_:completion:)`,
  macOS 14; MicrosoftDocs/winrt-api for `Frame.CacheSize`,
  `NavigationCacheMode`, `ItemsControl.ItemContainerTransitions` and
  `ConnectedAnimationService.DefaultDuration`; libadwaita 1.5's and GTK
  4.14's GIR documentation for `AdwNavigationView.add` and tick callbacks;
  learn.microsoft.com could not be reached from this session). CI builds
  each app and runs its tests and screenshots.

### What was slow

| App | What | Why it cost |
| --- | --- | --- |
| All | Pages 240 ms (dur-2), back 160 ms, Now Playing 320 ms open and 300 ms close on Exit, sheets 240 ms, morphs 380 ms | Exit starts slowly: a third into a 300 ms close Now Playing had moved 16 %, so the library showed late |
| macOS | Opening Now Playing took the player out of the pages' bottom inset | The page under Now Playing was laid out again and the fade above the player redrawn on every frame of the movement, and again on closing |
| Android | Opening Now Playing took the bar's height out of the pages' bottom padding and fade | The page under Now Playing was laid out again in the first frame of the movement, and again on closing |
| Android | The playing row's level glyph read its bars' heights while composing | Every frame of their movement composed it again, during switches too |
| macOS | Now Playing scaled in from 96 % | The window-sized stage's materials and shadow-3 were redrawn every frame |
| macOS, Web | Now Playing's backdrop faded in over 600 ms after Now Playing opened | macOS loaded the picture only after the view appeared; the web's first layer always ran its crossfade |
| macOS | The pages' level glyph and the player's progress kept running under Now Playing | Updates and commits nobody could see |
| Windows | The frame cached 8 pages for 11 places; Settings was never cached | From the ninth place on, pages were evicted and built again; Settings (1,484 lines of XAML and a new view model) was built on every visit |
| Windows | ListView and GridView kept their default `ItemContainerTransitions` | Every row slid in (Entrance) after the page's own rise, and faded in again as its content arrived (Content, AddDelete) |
| Linux | An `np-open` class was added to and removed from the window around Now Playing; no stylesheet uses it | A class change on the window makes GTK work out the style of every widget under it, in the first frame |
| Linux | Places' pages were kept as objects but replaced out of the navigation view | Every visit took the page out of the window and back in: realized, styled, laid out, its rows bound again (Songs: 359 ms to the first frame) |
| Web | A list's first 16 rows and covers rose 24 to 30 ms apart over dur-3 | The page settled about 0.8 s after the click |
| Web | Opening an album, artist or playlist from its cover waited up to 160 ms for the page's pictures before the morph | The page's cover is asked for once it nears the screen, which cannot happen while the view transition holds the frames: it always waited the full 160 ms, the page held still |

Fine already: Windows and the web ran page movements on the compositor
(composition animations, Web Animations); every app's covers come from
memory or off the main thread (ADR-0037); the web's page switches had no
long tasks; Linux's pages move by transform only (`MotionBin`); the glass
never animates its blur (MAT-10).

## Decision

### 1. Switching tokens

A `switching` group in `design/tokens.json`, generated for every app, on
Misty's curves (Fluid in, Exit out):

| Token | Value | Replaces |
| --- | --- | --- |
| `page-in` | 180 ms | dur-2 (240) |
| `page-back` | 120 ms | dur-1 (160) |
| `now-playing-open` | 240 ms | Deeper 320 ms |
| `now-playing-close` | 200 ms | Back 300 ms |
| `morph` | 240 ms | dur-3 (380): a cover growing into its page, the player's artwork into Now Playing's |
| `popup` | 180 ms | dur-2: sheets, menus and popovers the app animates |
| `pane` | 120 ms | Linux's pane crossfade (dur-2) |
| `cascade-step`, `cascade-rows` | 16 ms, 8 | the web's 24 or 30 ms, 16 rows |

`player.open-now-playing` and `close-now-playing` read "Deeper 240 ms" and
"Back 200 ms". Tests in every app check that each switch is shorter than
what it replaces and that closing is quicker than opening. Misty's dur-0 to
dur-4 are unchanged.

### 2. What may move during a switch

Opacity and transforms (translation, and scale for small objects) only.
Blur, materials, shadows and layout never animate during a switch; a view
under a moving one keeps its layout. Under Reduce Motion (the system's, or
Reduce Motion and Transparency) a switch is a fade of its own length, at
most dur-1, and nothing moves; with the system's animations off (Linux)
nothing animates.

### 3. Per app

* **macOS:** the switching tokens; Now Playing moves by opacity and an
  offset (32 pt in, 24 out), without the scale; the pages keep the player's
  room while something plays, and the player only fades under Now Playing
  (not drawn there, ADR-0023 §2); Now Playing's backdrop shows from memory
  in its first frame; once Now Playing has finished opening, the pages under
  it draw nothing time-driven until it has finished closing
  (`Router.pagesCovered`, `Effects.unseen`); the mini player's and Desktop
  Lyrics' hover on `Motion.hover`, and the mini player's material makes its
  mask once.
* **Windows:** the switching tokens (`SwitchMotion` in Jellyfesh.Shared);
  the frame caches a page per place and Settings is cached too, its view
  model catching up on what changed while it was hidden; lists and grids
  keep only `ReorderThemeTransition`; the artwork's connected animation takes
  `switching.morph`.
* **Linux:** the switching tokens; no `np-open` class; places' pages are
  static pages of the navigation view, unmapped while another place shows
  (their level glyph stops on unmap); panes crossfade over `switching.pane`,
  popovers fade in over `switching.popup`.
* **Android:** the switching tokens (`SwitchMotion` in `:logic`) for pages
  (the page left fades out over `page-back`), Now Playing, sheets and
  dialogs; the pages keep the bar's room while something plays, so opening
  and closing Now Playing lays nothing out again under it; the level glyph
  reads its bars' heights while drawing.
* **Jellyfesh Web:** the switching tokens for pages, Now Playing, sheets,
  menus and popovers; the view transitions take `switching.morph`; a list's
  first 8 rows and covers rise 16 ms apart over `page-in`; Now Playing's
  first backdrop layer comes with it; a cover's morph waits for the page's
  pictures only while one is loading, not for one that cannot come yet.

### 4. Measuring

`JELLYFESH_FRAME_TIMES=1` on Linux, and the web's end-to-end time budget
(each place within 1.5 s, Now Playing within 2 s: generous, so a busy CI
machine never fails them; the entrance's length and the cascade's end are
checked exactly).

## Results

**Linux** (medians, debug build, software GL; ms):

| Switch | Settled, before | Settled, after |
| --- | --- | --- |
| Places (Albums, Artists, Home, Search, Settings, …) | 270–355 | 207–283 |
| Now Playing opens | 405 | 294 |
| Now Playing closes | 531 | 418 |
| A pane (Lyrics, Queue, Info) | 283–294 | 184–185 |

Static pages (both builds with the shorter tokens): the first frame after
switching to Songs came 359 ms after the click, now 58; over all eleven
places the first frames together took 0.83 s, now 0.49 s. Without the
`np-open` class, the first frame of Now Playing opening was 16 to 39 ms
shorter in each measured pair. Frame times of closing Now Playing varied too
much here to show a difference.

**Jellyfesh Web** (headless Chromium, mock servers; two runs each; ms):

| Switch | Before | After |
| --- | --- | --- |
| A place, until it has arrived | 258–268 | 186–205 |
| Albums, with its covers' cascade | 393–395 | 197–198 |
| Now Playing opens (view transition) | 558–567 | 433–434 |
| Now Playing closes | 370–376 | 258 |
| An album opened from its cover: the morph starts | 172–185 | 22–23 |
| An album opened from its cover: arrived | 574–588 | 304–341 |

The new page's heading showed about 10 ms after the click in both builds,
with no long tasks.

**macOS, Windows, Android:** no measurements here; CI builds them and runs
their tests and screenshots.

## Consequences

* Every switch is quicker by its token, and the look stays: the same
  movements, curves and distances, without the 4 % scale of Now Playing on
  the Mac and without the Windows rows' own fly-in.
* Windows and Linux keep every visited place's page in memory (the pages
  were already kept as objects on Linux, and up to eight on Windows).
* Changing a switch's length is a token change.

## Not done (open questions)

* **macOS places** are still built anew on every switch (`SectionPage`
  under `.id(router.selection)`). Keeping them alive needs each page to
  handle being hidden (its `onAppear` refresh, `.task`s, keyboard shortcuts
  and VoiceOver), which cannot be tested here.
* **Android** still draws the library under an open Now Playing; not
  drawing it interacts with the glass's capture of the page (ADR-0005) and
  needs a device.
* **Linux** shows the library again (mapped and laid out) in the first
  frame of closing Now Playing; hiding it while Now Playing is open keeps
  Now Playing's own frames cheap.
* **Jellyfesh Web** spends about 50 ms in the view transition's two
  captures before Now Playing starts moving; without the morph it would move
  at once, but the artwork would no longer grow from the player's.
* The token values are proposals.
