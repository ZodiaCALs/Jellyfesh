# ADR-0059: A menu for the lyrics on the lyrics page, and words that light one by one

* Status: **Accepted** (the owner's v0.2.0 requests and answer)
* Date: 2026-12-31
* Extends: ADR-0051 (lyrics that stay still), ADR-0038 §1 (crisp lyrics); amends ADR-0020 (Customize's Lyrics group moves)

## Context

The owner asked: "allow customize font and size of lyrics in the rolling page, add a button and menu there", and "also
allow word by word lyrics rolling, just like apple music, allow customize(switch of the function, color, etc)". Asked
what is free: "All but colour and weight": "Font, any size and the word by word effect are free for everyone. Colour
and weight stay in Jellyfesh Pro, as today."

What was there: three sizes in Settings (Small, Medium, Large), the weight and the colour of the sung words in
Customize (Pro), and a fill of the word being sung, for lyrics whose words have times, that cannot be turned off.

Apple Music's lyrics, word by word: a word fills from dim to bright as it is sung and rises a little; a word that is
held swells letter by letter; when a line is done the lines glide up one after another, the ones further down a little
later.

## Decision

### 1. The menu

A button **Lyrics Look** ("Aa") in Now Playing's top bar, beside Show Translations, while the lyrics show (the Lyrics pane, the
Lyrics layout). It opens a menu over the lyrics, which stay in sight beside it and follow every change at once; nothing asks to
be kept, everything is saved as it is chosen. In this order:

1. **Size**: a slider from 60 % to 200 % in steps of 5, with a small and a large A at its ends and the value; 100 % is
   today's Medium.
2. **Font**: Same as the App, System, Rounded, Serif, Monospaced, then the fonts on this device (as Customize's Typeface
   lists them, ADR-0039).
3. **Weight** (Pro): Regular, Medium, Semibold, Bold, Heavy.
4. **Colour** (Pro): of the words already sung: Artwork, Accent Colour, eight colours, any colour.
5. **Word by Word**, and while it is on **Words Rise**, **Long Notes Grow** and **Estimate the Words**.
6. **Alignment**: Start, Centre. **Show Translations**, **Show Romanization**, **Gradual Change**.
7. **Reset** while anything differs from the start.

The same settings are in Settings › Appearance › Lyrics, as looks that are tried (ADR-0046). Without Pro, choosing a weight or a colour in the
menu opens the Pro sheet, as Vinyl's button does.

### 2. Where they are kept

`Settings`, not Customize: `lyrics_scale` (0.6 to 2.0, in place of `lyrics_size`; 0.8 and 1.2 for who had Small and Large),
`lyrics_font`, `lyrics_weight`, `lyrics_colour`, `word_by_word`, `word_rise`, `word_grow`, `word_estimate`. Customize's Lyrics group (Weight,
Highlight, Highlight Colour) goes; what someone had chosen there moves into the settings once. The look an appearance plugin
gives still counts where the person has chosen nothing.

`LookSnapshot` says what to draw: `lyrics_typeface` and `lyrics_font_family` (the lyrics' own, or the app's), `lyrics_weight` and
`lyrics_highlight` (the person's while Pro is active or they are tried, else the look's).

The font, weight, colour and the words' effects hold in Now Playing, the line under the cover, the lyrics bar, the mini player and Desktop
Lyrics; the size only in Now Playing.

### 3. Word by word

* **Word by Word** (on). Off: the whole line lights when it begins.
* **Fill**: as before, from the word's start to its end, with the soft edge of Gradual Change.
* **Words Rise** (on): a word goes up by 6 % of the text's size as it begins, over its own length but at least 300 ms, on Misty's Fluid; it
  stays there while the line is the current one and comes down with the line's colour.
* **Long Notes Grow** (on): a word held for 900 ms or more, of at most 12 letters or 3 characters of Chinese or Japanese (Korean: 4), swells while it is
  sung: each letter to 108 % and back, one after another along the word. The core says which words (`word_held`).
* No blur and no glow: the owner had them removed (ADR-0038).
* **The lines glide**: with Lively each line further down starts 40 ms later (`lyrics.stagger`), on the standard spring; with Calm all together, on
  Fluid over dur-3.
* All of it is colour and transforms over one layout that never changes (ADR-0051 §1): a word that rises or swells moves no other.
* With Calm only the fill; with less movement asked for, the whole line lights at once, as before; with Animations Off a word lights when it begins,
  without a fill.

### 4. Lyrics whose lines have times but whose words have none

Most .lrc files. **Estimate the Words** (off): the core spreads the words over the line by their syllables, never slower than 520 ms each, so that a line with
a pause after it is not stretched. "For lyrics with times for lines only. The words may not match the singing." The menu says so when the song's lyrics
are such: "This song’s lyrics have times for lines only." Estimated words never grow. Now Playing › Info goes on saying "Line by line", and nothing
estimated is saved, exported or given to a plugin. AI Lyrics (Pro) times the words by listening to the song.

## Consequences

* Who used Customize for the lyrics finds the same choices in the menu, with what they had chosen.
* Drawing a word apart from its line costs a little more; only the current line's words are drawn so.

## Not chosen

* Estimated words by default: they are a guess, and look like one when the singer waits.
* Line spacing, colours for the words to come, shadows: more choices than the menu can hold without hiding the ones asked for.
