# ADR-0040: Radio's range: a second hop, the artists' songs, the liked songs in turn, one artist at a time, and Explore

* Status: **Accepted**
* Date: 2026-12-15
* Amends: ADR-0035 (§2 the station, §3 in the core, §6 the apps, §7
  Jellyfesh Web)

## Context

The owner asked for v0.1.1: "allow radio to reach songs in a wider range",
and chose **both**: Radio reaches wider by default, and an **Explore**
control from Familiar to Adventurous decides how far it reaches.

v0.1.0's Radio (ADR-0035) took every song from one hop:
* a liked song one time in four, otherwise a song like a liked song: the
  library's songs by its artists or sharing a genre, or its source's
  `similar`;
* the seed of each song drawn at random among the liked songs; a drawn
  liked song whose answer was kept cost no call, and once answers expired a
  random draw could ask the same liked song again (with 200 liked songs and
  about a hundred calls, about one call in five);
* nothing kept one artist from following itself: a `similar` answer often
  holds several songs of one artist, and two of them could play in a row;
* a source's song reached only its source's `similar`: nothing of its
  artist's other songs unless `similar` happened to return them.

What must not change: Spotify stays out of Radio and AI (`content_policy`,
ADR-0035 §5); QQ Music's official plugin has no Radio (no streams); the
unofficial plugins only mix in their liked songs (they declare no
`similar`); the plugin host's limits and rate limits, and Radio's own
budget of calls; the no-repeat window as fixed in v0.1.0 (a refill of liked
songs must not shrink it).

## Decision

### 1. Reach

Each song a refill adds has a **reach** (`jf_radio::Reach`):

| Reach | What it is | Asked from |
| --- | --- | --- |
| Liked | one of the liked songs | nothing |
| Artist | one of a liked song's artists' other songs | the library's songs by the song's artists (`Library::tracks_of_artists`; a file: by its artist's name); for a source's song, **the other songs of its album** in that source (`browse` of the album) |
| Like | a song like a liked song (one hop, as in v0.1.0) | the library (its artists and genres) or the source's `similar` |
| Hop | a song like a song Radio found (a **second hop**) | the same, asked about a song Radio picked by Artist or Like reach |

* A source's artist page lists albums in every official plugin (Jellyfin,
  Subsonic, NetEase), so an artist's songs from a source would cost two
  calls; the album a liked song comes from costs one, and its songs are
  that artist's. Liked songs of one album share one call (the answer is
  kept under the album).
* **Second hops** start from the latest 30 songs Radio found by Artist or
  Like reach (`FOUND`), kept with the station. A Hop's own songs start no
  third hop. A refill whose drawn reach has no seed it may ask now (no song
  found yet, the call budget spent, offline) takes another: songs like a
  liked song first.
* **The liked songs in turn.** A refill spends its calls on seeds not asked
  lately before it comes back to one: the station remembers its last 200
  asks (`ASKED`). With 200 liked songs and answers expiring, no liked song
  is asked twice until the others have been.
* **One artist at a time.** A song by the main artist of one of the latest
  songs Radio queued (2, 4 or 8 by step) comes only when no other song may
  (the slot's seeds, then any liked song, then any answer): first among
  songs by other artists, then among all.

### 2. Explore

**Three steps, not a slider:** Familiar, Balanced (the default), Adventurous.
Each step is a set of numbers the tests pin down; in-between positions of a
slider would change little that can be heard, and each would need a name
for screen readers in four languages.

| | Familiar | Balanced (default) | Adventurous |
| --- | --- | --- | --- |
| Liked songs | one in 3 | one in 4 (as v0.1.0) | one in 6 |
| Of the others: an artist's songs | one in 3 | one in 8 | none |
| Of the rest: a second hop | none | one in 3 | one in 2 |
| The same artist again after | 2 songs | 4 songs | 8 songs |
| Leans to (2 times in 3, when both are there) | the liked songs' artists | neither | artists none of the liked songs is by |

* `Settings::radio_explore` (`RadioExplore`; `jf_radio::Explore`), kept with
  the other settings; settings saved before read Balanced. Radio's context
  reads it at each refill, so a change applies from the next refill; the
  songs already queued stay.
* Jellyfesh Web keeps it in its settings with the same name and default.

### 3. What stays

* **Budget:** at most three source calls a refill (`CALLS`), `similar` and
  album pages together; answers kept for half an hour; the library is asked
  at once and costs no call. Tests check every plan at every step.
* **Who is asked:** only sources that declare `similar` (`Context::suggest`)
  are asked anything; an album only from one that also browses
  (`Context::browse`, `jf_radio::source_browses`), for a song with an album.
  Sources that do not mix (Spotify, QQ Music's official plugin) are never
  seeds. The unofficial plugins' liked songs play as liked songs, and
  nothing of theirs becomes a second hop's seed.
* A source whose `similar` answers `unsupported` is silent for the station;
  an album it cannot list (`unsupported`) leaves its `similar` alone, and an
  album it cannot find (`not found`) has no songs and does not make the
  source rest. Failures rest a source as before.
* **The window:** unchanged rules; it counts every answer the station has
  for every seed, the songs found included, so it only grows.
* A station kept by v0.1.0 goes on (the new fields read empty).

### 4. The apps

Settings › Playback gets a **Radio** group after Streaming, in every app and
Jellyfesh Web: **Explore**, a segmented control (Familiar, Balanced,
Adventurous), "How far Radio reaches beyond your liked songs." Radio is
started from Favourites and For You's card, which keep their words; the
setting lives with the playback settings, as Streaming Quality does.

### 5. What the tests show

`jf-radio`'s tests play 12 seeded stations for 150 songs at each step over a
catalogue whose songs like a song are by artists up to six places from its
artist (eight liked artists a hundred places apart):

| | Familiar | Balanced | Adventurous |
| --- | --- | --- | --- |
| Liked songs | 34% | 24% | 16% |
| Artist's songs | 19% | 6% | 0% |
| Second hops | 0% | 20% | 40% |
| Songs by artists none of the liked songs is by | 30% | 66% | 82% |
| Distinct artists in 150 songs | 43.5 | 71.1 | 84.9 |
| Mean distance from the nearest liked artist | 1.08 | 2.59 | 3.35 |

* At Balanced, 94 of 1,800 songs are by artists more than six places from
  every liked artist, which no single hop reaches; one hop alone never does.
* Every refill at every step makes at most three source calls; no song comes
  back within its window; no artist comes back within its step's gap.
* 200 liked songs over 40 refills: 117, 96 and 81 liked songs asked
  (Familiar, Balanced, Adventurous), each once.
* The core: Adventurous asks for songs like a song Radio found and keeps the
  setting over a restart; Familiar lists a liked song's album and takes no
  second hop. Jellyfesh Web: the same through its plugin workers.

## Consequences

* **FFI contract change:** `Settings::radio_explore` and the
  `RadioExplore` enum (JSON golden, C#, Kotlin and Swift mappings).
* `jf_radio` API: `Plan::asks` are `Ask`s (seed and want), `Answer` has a
  `want`, `Station::pick` returns `Pick`s with their reach; `Context` has
  `browse` and `explore` (both default when missing).
* Balanced makes more calls over a session than v0.1.0 (it prefers seeds not
  asked lately to kept answers), never more than three a refill.
* A second hop leans on `similar` answering for songs that are not the
  person's own likes; a source that knows little about them answers
  little, and Radio falls back to songs like the liked songs.

## What would make us revisit

* Sources gaining an export for an artist's top songs: an artist's songs
  from the source in one call, not only its album.
* Owners asking for finer steps, or for Explore on For You's Radio card.
* Long sessions showing the same found songs as second-hop seeds too often.
