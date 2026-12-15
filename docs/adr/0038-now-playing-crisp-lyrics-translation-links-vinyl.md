# ADR-0038: Now Playing: crisp lyrics, the translation button, artist and album links, the vinyl record

* Status: **Accepted**
* Date: 2026-12-14
* Amends: ADR-0020 §1–§4 (the lyrics glow; and ADR-0039's Customize, which
  kept it), ADR-0013 and docs/ui.md
  "Luminous" (inactive lines at 92 %), ADR-0022 §6 (Desktop Lyrics' shadow)

## Context

For v0.1.1 the owner asked four things of Now Playing, with their decisions:

1. **"Delete the blur effect of the lyrics."** The owner's macOS screenshot
   shows the sung line with a dark, blurred halo (Customize's lyrics glow,
   `Look.swift` `lyricsGlow`) and soft inactive lines. Remove the glow and
   any blur or depth on inactive lines in every app, with the Customize
   option and its setting; keep the lyric colours; ignore stored values
   safely. Lines stay crisp: active and inactive differ only by weight,
   opacity or colour.
2. **A translation button**: shown when the playing song's lyrics have a
   translation track, it toggles showing it (`Settings.show_translation`),
   with an accessible label and a desktop shortcut where the app has a
   pattern for one.
3. **Artist and album links**: the artist name(s) and the album title open
   their pages: the library's for library songs, the source's when its
   plugin offers them (plain text otherwise); with several artists, each is
   a link; each app's navigation pattern.
4. **A rotating vinyl**: a button turns the artwork into a record (a dark
   disc with grooves drawn by the app, the cover as its label) that turns
   slowly while playing, stops where it is when paused, stays still under
   Reduce Motion, and is remembered with the look settings in the core. It
   is part of **Customize, so it needs Jellyfesh Pro** (the Pro sheet
   otherwise; Pro Preview builds unlock it). Cheap: GPU transforms, no
   relayout per frame.

## Decision

### 1. Crisp lyrics

* **No glow.** `LookSnapshot.lyrics_glow` is gone from the core, the FFI
  (Swift, Kotlin, C#) and Jellyfesh Web's core. The plugin host drops a
  plugin's `lyrics-glow`; the WIT record keeps the field (documented as
  ignored) so plugins made for API 1.2–1.6 still load. Customize 0.0.8 has
  no Glow setting and its look never sets one.
* **Stored values.** The core never stored the glow. Customize kept it in
  its settings: when the host loads the plugin it fits stored settings to
  the schema (unknown keys dropped, the rest kept), so a 0.0.7 glow
  disappears and nothing else changes; a save never carries it. Apps hold
  no copy of their own: they mirror the Look slice.
* **No depth.** Luminous's inactive-line scale (`lyrics.scale-inactive`,
  92 %) is removed with its token: every line keeps its size. Inactive lines
  differ only by colour (`lyrics.ink-inactive`; sung ones `ink-30`) or
  opacity; the active line by colour and, with the look's weight, weight.
  Nothing in lyrics is blurred, scaled or shadowed: Now Playing's lyrics,
  the sung line under the cover, the lyrics bar and the mini player's line.
* **Desktop Lyrics** read over any desktop without a soft shadow: on macOS
  and Linux they sit on a dark plate (black at 45 %, the window's corner
  radius), as they sit on acrylic on Windows and on the window's own
  background in Jellyfesh Web. Pointing at the unlocked window darkens the
  plate to 60 % and shows Lock and Close.

### 2. The translation button

* Now Playing shows **Show Translations** (the setting's name, a toggle with
  its pressed or checked state) while the playing song's lyrics have a
  translation track with at least one line, and hides it otherwise. It
  sets `Settings.show_translation`, the same switch as Settings › Appearance
  › Lyrics › Show Translations, so the lyrics, the lyrics bar and the line
  under the cover follow. It sits with the vinyl button in Now Playing's top
  bar, before the mini player button.
* Keys, each app's own pattern (docs/ui.md, Keyboard: not the shared keys):
  macOS **⌥⌘T** (View › Show Translations, beside ⌥⌘L Lyrics and ⌥⌘U Up
  Next); Linux **Ctrl+T**, beside Ctrl+L and Ctrl+U; Windows
  **Ctrl+Shift+T** (Ctrl+T is Repeat there, after Media Player); Jellyfesh
  Web **T** (browsers keep Ctrl+T and Ctrl+Shift+T for tabs, and the page
  already answers Space without a modifier). The key does nothing while the
  song has no translation, as the button is hidden then. Android has no key.

### 3. Artist and album links

* The core says where each name leads, so the apps draw and do not decide:
  `NowPlaying.artists` (and `RemoteSnapshot.artists` for a remote
  session's track) is the artist line in pieces, `ArtistLink { text, page:
  Option<ItemRef> }`, whose texts joined are the line; `album_page:
  Option<ItemRef>` is the album's page.
  * **Library songs:** each of the track's artists (the library's
    `track_artists`, as the scan split the tag: `;`, ` / `, `feat.`…) is a
    piece linked to `ItemRef::Artist { id }`; the text between them stays as
    written ("A feat. B"). `album_page` is `ItemRef::Album { id }`.
  * **Source songs:** plugins give one artist id, the primary artist's
    (WIT `item.artist-id`). Its name, the part before the first separator
    merging knows (`,` `&` `;` `feat.` …), links to `ItemRef::Source {
    item_kind: Artist }`; the other names are plain text. The album links to
    `ItemRef::Source { item_kind: Album }` when the plugin gave its id.
    Without ids, plain text.
  * **Files:** plain text.
  * Jellyfesh Web's core (jf-web) gives the same pieces for its library
    (artist ids are normalised names there) and for sources.
* The apps show the pieces in the line under the title (the artist pieces,
  then " · " and the album), each piece with a page as a link: underlined
  while pointed at, a button for keyboards and screen readers with the
  name as its label and Go to Artist or Go to Album as its hint. Choosing
  one closes Now Playing and opens the page with the app's own navigation
  (the player bar's links do the same). The corner cover of the Lyrics
  layout shows the same links.

### 4. The vinyl record

* `Settings.vinyl` (off by default) keeps the choice with the look settings
  in the core; `LookSnapshot.vinyl` is it while Pro is active and false
  without Pro. It needs no appearance plugin, so it is the one look value
  that may be on while `customized` is false. Jellyfesh Web's core resolves
  it the same way.
* **The button** (**Vinyl**, a toggle, in Now Playing's top bar): with Pro
  it switches `Settings.vinyl`; without Pro it opens the Pro sheet. Its
  state is `LookSnapshot.vinyl`.
* **The record**, drawn by each app in place of the artwork (every Now
  Playing layout): a disc of #141416 in both appearances; hairline grooves of
  white at 7 % every 1.2 % of the diameter from the label to the rim
  (`vinyl.groove-step`, `vinyl.groove-alpha`); the cover as a round label of
  42 % of the diameter (`vinyl.label`) with a spindle hole of 3 %
  (`vinyl.hole`); the artwork's shadow. No sheen or reflection.
* **Motion:** one turn every **10 s** (`vinyl.turn`, 6 rpm), linear, while
  playing; when paused or stopped it stops where it is and goes on from
  there; under Reduce Motion (the system's, or Reduce Motion and
  Transparency) it does not turn. Each app turns it on the GPU without
  drawing the record or laying anything out again: a CSS animation with
  `animation-play-state` (web); a compositor animation of the label's
  rotation, stopped at the angle the app reckons and started again from it
  (Windows; the rings look the same at any angle); a rotation of the record,
  drawn once and flattened, from a timeline that pauses while it is still
  (macOS); a `graphicsLayer` rotation read in the draw phase (Android) and a
  widget whose disc is a node recorded once per size under a rotation,
  redrawn on the frame clock without layout (Linux). The paused-artwork
  scale (88 %) applies to the record as to the cover. Grooves are at least
  2 px apart, so a small record's rings do not run together.

## Consequences

* Customize users who chose a glow lose it; their other choices stay. A
  plugin that still sends `lyrics-glow` loads and works; the value is
  ignored.
* The Luminous token `lyrics.scale-inactive` is gone; its tests compare
  nothing now.
* Source songs with several artists link only their primary artist until a
  plugin API names the others' ids.
* Five apps draw the record; its numbers are tokens, so they stay alike.

## Tests

* jf-library: `split_artist_spans`, `artist_pieces` (the tag's text kept,
  names matched as search matches them, the fallbacks) and
  `Library::artist_pieces` on a scanned library.
* jf-core: `names` (library, source, remote, album pages), the look's vinyl
  rule; integration tests for a library song's links, a source song's
  (the catalog test plugin now passes artist and album ids) and the vinyl
  setting with and without Pro.
* Customize: no Glow in the schema and translations, the look never sets a
  glow, a 0.0.7 glow in stored settings dropped at the next start.
* FFI: the contract vectors (`tests/contract/ffi-types.json`) regenerated;
  the C#, Kotlin and Swift mappings follow.
* jf-web: the pieces and the look's vinyl, and mirror tests against
  jf-library's spans and pieces.
* Each app's logic layer: the translation button's rule, the vinyl angle
  (turning, paused, Reduce Motion) and the link pieces' mapping.
