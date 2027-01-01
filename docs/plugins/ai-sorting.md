# AI Sorting

AI Sorting groups a playlist's songs by **language**, **singer**, **style**
or **mood**, from their tags, titles and lyrics. Everything happens on your
device: no song, title, lyric or group leaves it. AI Sorting is part of
**Jellyfesh Pro** and comes with every Jellyfesh app
(`org.jellyfesh.ai-sorting`). How it works inside: ADR-0030 and
`plugins/ai-sorting/README.md`.

## What it does

* **Language:** from a language tag or what the source says, else the
  lyrics, else the title, album and artist name. Instrumentals have a group
  of their own, and so does Cantonese when its lyrics are written in
  Cantonese.
* **Singer:** the song's primary artist ("A feat. B" is A).
* **Style:** the song's genre tag or the genre its source gives, in sixteen
  styles (Pop, Rock, Hip-Hop, Jazz, Classical, Soundtrack…); a tag that fits
  none stays a group as it is written. Songs without a genre get a guess
  from the text model, marked as a guess.
* **Mood:** Calm, Upbeat, Sad or Romantic, from the lyrics, with a text model
  on the device. Lyrics that fit none clearly go to **Unclear**, songs
  without lyrics to **No Lyrics**, instrumentals to **Instrumental**.

Mood comes from words, not sound: lyrics tell sad or romantic songs better
than calm or upbeat ones, so expect those groups to be rougher.

Songs from a source whose terms keep its content out of AI (Spotify) are
never sorted, whatever you group by: nothing of theirs reaches the plugin or
the text model. They come last in **Not Sorted**, which says why ("Spotify
doesn't allow its songs to be used with AI."). From Jellyfesh v0.1.0.

## Before you start

* **Jellyfesh Pro.** Sorting is a Pro feature; without Pro, Sort… opens the
  Pro sheet.
* **The text model** (about 70 MB) is needed for Mood and for style guesses.
  Jellyfesh offers to download it the first time you sort by mood, and checks
  it before using it. Language, Singer and tagged styles need no model.
* **Lyrics** come from the song's lyrics file or tags, the lyrics its source
  gives, or the lyrics AI Lyrics made. Sorting a source's playlist by
  language or mood asks that source for each song's lyrics, as playing it
  would, so a long playlist takes a while.

## Sorting a playlist

1. On a playlist, open its More menu and choose **Sort…**.
2. Under **Group By**, choose Language, Singer, Style or Mood. While AI
   Sorting works you see "Sorting… 42%" and can **Cancel**.
3. The groups appear, each with its name and number of songs. Then:
   * **Sort Playlist** puts the playlist's songs in group order (Jellyfesh
     playlists only: Jellyfesh never changes a service's playlists);
   * **Make a Playlist for Each Group** makes one playlist per group, named
     "{playlist} – {group}", and leaves the playlist as it was.

Results are remembered per song, so sorting again is quick; a song is looked
at again when it, its lyrics or the settings change.

## Settings

| Setting | What it does |
| --- | --- |
| Moods | the moods songs are grouped into (all four by default) |
| Use Lyrics | read the songs' lyrics (on); off uses titles and tags only |
| Guess Missing Styles | guess a style for songs without one (on) |
| Cantonese | group Cantonese apart from Mandarin (on) |

The settings are in English, Simplified Chinese, Traditional Chinese and
Japanese. Settings › Extensions › AI Sorting also shows **On-Device Models**
and **Clear Sorting Results**, which deletes the remembered groups.

**On-Device Models** lists the text models this device can run, with
**Download** or **Delete…**; the round mark is on the one songs are sorted
with. So far there is one, Granite Multilingual (70 MB, IBM's Granite
Embedding, Apache License 2.0), which understands twelve languages and needs
70 MB of memory. When another model is chosen, songs are sorted by mood again:
each song keeps the verdict of the model in use. Language does not depend on
the model.

## Privacy

| What | Where it goes |
| --- | --- |
| Titles, tags, lyrics and groups | nowhere: the plugin has no network access at all |
| The text model | downloaded once from Jellyfesh's release on GitHub, when you ask |
| Remembered groups | your device (`ai-sorting/verdicts.json`); Clear Sorting Results deletes them |

## When something goes wrong

| Message | What to do |
| --- | --- |
| Jellyfesh Pro is needed | Get Pro. |
| The model is not downloaded | Download it when asked. |
| Many songs in No Lyrics or Unclear | Mood needs lyrics; add lyrics files, or sort by another facet. |
| A song in the wrong language | Short titles say little (a kanji-only title reads as Chinese); a language tag on the file decides. |

Jellyfesh Web has no text model yet: there, Mood and style guesses are not
available.
