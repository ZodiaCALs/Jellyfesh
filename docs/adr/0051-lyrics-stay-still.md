# ADR-0051: Lyrics that stay still: one layout, one rule for pauses, a click to jump, and Gradual Change

* Status: **Accepted** (the owner's v0.1.2 request)
* Date: 2026-12-28
* Amends: ADR-0038 §1 (the lines' looks), [`../lyrics-model.md`](../lyrics-model.md)
  ("The current line")

## Context

For v0.1.2 the owner asked: "fix the layout problem of the lyrics in the
video, add function of jumping to there when clicking on a lyric, add gradual
change of the lyrics for option". The video shows the Windows app: while a line
is sung its words run together ("Nohaynadiemás"), it wraps differently and
covers its translation; between two lines every line turns bright at once; and
lines are cut hard at the top and the bottom of the pane. Asked what should
change gradually, the owner chose everything: the lines, the words and the
edges, with one switch.

The apps each decided for themselves what is current between two lines.

## Decision

### 1. A line has one layout

A line's text is laid out once, as text, and stays laid out so whatever is
sung: its breaks, its spaces and its height do not change. What is sung is
colour only, painted over that layout. A line that becomes current changes
colour, not size.

### 2. One rule for pauses, in the core

`LyricTimeline::place` says at which line the lyrics stay and whether it is
the current one, between lines too; every lyrics view and the lyrics bar
follow it (docs/lyrics-model.md):

* the line just sung stays current until the next begins;
* in a pause of 8 s or more it dims as soon as it is sung, as the lines before
  it are, and the lyrics stay at it;
* a pause of 4 s or more that the lyrics mark (a timed line without text) shows
  as dots, "• • •", and they are the current line;
* any other line without text is not shown.

The song's end closes the last pause. Sung lines stay dim (`ink-30`): nothing
turns bright but the current line.

### 3. A click jumps there

A click or a tap on a line of synced lyrics plays from its start
(`Command::Seek`), also when paused, and the lyrics follow the music again if
the person had scrolled them away. While the pointer is on a line it brightens a
step over a soft fill, and the pointer is the platform's link pointer. Each line
is a button for the keyboard and for screen readers, "Play from this line". A
press that moves is a scroll or a drag and plays nothing. Lyrics without times
do none of this.

### 4. Gradual Change

`Settings::lyrics_gradual`, **Settings › Appearance › Lyrics › Gradual
Change**, on by default: "Lines brighten and dim gradually, words fill with a
soft edge, and lines fade at the top and bottom."

| | On | Off |
| --- | --- | --- |
| A line becoming the current one, or stopping to be it | its colours change over 600 ms (`lyrics.change-gradual`), on the fluid curve | over dur-2 |
| The sung part of a word | an edge of 0.8 em, from sung to unsung (`lyrics.sweep-edge`) | a sharp edge |
| The pane's top and bottom | lines fade out over 24 % of its height (`lyrics.fade-gradual`) | over 12 % (`lyrics.fade`) |

The soft edge runs a little ahead of the time and a little behind it, so that a
word begins and ends unmarked: at the word's start its middle is half an edge
before the word, at its end half an edge after it.

With Reduce Motion the whole line lights at once, whatever the switch says
(docs/design-tokens.md, `word-sweep`), and its colours change over dur-1. There
is no blur in either (ADR-0038 §1).

It is a look: tried on the whole app with Keep and Undo (ADR-0046),
`TrialChange::LyricsGradual`. It applies to Now Playing; the lyrics bar, the mini
player and Desktop Lyrics have one line, and follow it for the word's edge.

## Consequences

* The three copies of the pause rule that the apps had begun are one, with a
  contract test in each language (`tests/contract/lyrics-cursor.json`,
  `lyrics-bar.json`, version 2).
* A line whose translation is long no longer moves its neighbours when it is
  sung.

## Not chosen

* The current line growing: it moves every line under it, which is what the
  owner's video shows.
* A switch for each of the three changes: the owner chose one.
