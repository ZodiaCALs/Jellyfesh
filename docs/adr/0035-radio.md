# ADR-0035: Radio, similar songs (API 1.5), and sources kept out of AI

* Status: **Accepted**
* Date: 2026-12-10
* Amends: ADR-0004 (plugin API 1.5: the `similar` export and
  `content_policy.ai_processing`), ADR-0019 (AI Lyrics refuses songs whose
  source forbids AI), ADR-0030 (AI Sorting leaves those songs out)
* Amended by: [ADR-0040](0040-radio-range-and-explore.md) (v0.1.1): the
  picks reach a liked song's artists' other songs (a source's album) and
  songs like the songs Radio found (a second hop), seeds are asked in turn,
  one artist waits for others, and Settings › Playback › Radio › Explore
  (Familiar, Balanced by default, Adventurous) sets how far. §2's picks and
  calls below are v0.1.0's; the budget, the window and who is asked stay.

## Context

The owner asked for v0.1.0: "add radio function which is the songs
recommendation randomly based on the liked music in the favorites(including
the ones from the sources)". On 2026-12-07 the owner decided that **Radio is
free**, not Pro.

What we found (research report of 2026-12-07; V = read in a primary source,
U = secondary):

| Source | Songs like a song |
| --- | --- |
| Jellyfin | `GET /Items/{id}/InstantMix`: random songs sharing a genre with the seed, the seed first, up to 200; a seed without genres gives random songs of the whole library (V, Jellyfin 12.4's `InstantMixController` and `MusicManager`). |
| Subsonic, Navidrome | `getSimilarSongs` (song, album or artist id) and `getSimilarSongs2` (an artist's id, ID3), API 1.11, count 50 by default; Navidrome finds them through its agents (Deezer and ListenBrainz by default, Last.fm with the operator's key) and caps at 500. With the OpenSubsonic extension `sonicSimilarity`, `getSonicSimilarTracks?id=&count=` answers `sonicMatch: [{entry, similarity}]`, and an HTTP 404 without it (V, Navidrome's sources, `server/subsonic/sonic_similarity.go`, `responses.go`). The OpenSubsonic documentation site could not be reached from here. |
| NetEase (official) | Heartbeat mode, `recommend.heartbeat`: `POST /openapi/music/basic/song/play/intelligence/get` with `playlistId` (the encrypted liked-songs playlist), `songId`, `type` (`fromPlayOne` or `fromPlayAll`) and `count` (at most 150). From the open platform's method list as the official client downloads it; the answer's shape is not documented; quotas apply and many songs have no stream for an account (U). |
| QQ Music (official) | "Guess You Like" gives links only (song mid, names, an H5 page). Nothing plays in Jellyfesh (V). |
| Spotify | Its recommendations and related artists are closed to new apps since 2024-11-27. Its developer terms forbid mixing its content with other services' and feeding it to machine learning and AI (clause 14) (U). The plugin already declares `mixed_queue = false`. |
| Community NetEase, QQ Music | Their web endpoints give daily recommendations and recommended playlists for the account, nothing for one song. |

What Jellyfesh had:
* **Liked songs:** the library's Favourites (`item_stats`: library songs,
  files and source songs), and each signed-in source's liked songs, the first
  100, kept per account on disk (`SourceLibrary`, ADR-0024).
* `recommendations.for-item` (API 1.0): a paged page of items of any kind
  for an item, which nothing in the core asks (For You uses `for-user`).
* AI Sorting kept Spotify's songs' verdicts in memory only
  (`library_storage = "none"`), but still sent their titles to the text
  model. AI Lyrics refuses songs that play elsewhere, so Spotify's never
  reached it; a stream source with the same terms would have.

## Decision

### 1. Plugin API 1.5

* **`similar`** (export `similar`, capability `similar`; world
  `similar-part`): `similar(item, count) -> result<list<item>,
  plugin-error>`, songs like one of the plugin's own tracks.
  * The host asks for 1–50 songs (`sanitize::similar_count`) under the
    usual limits of a call (200 ms of CPU, 10 s, 64 MiB).
  * It keeps at most `count` playable tracks other than the song itself,
    each id once, from the first 200 items of an answer
    (`sanitize::similar`), with images only from the allowlist.
  * An empty list: the service knows none. `unsupported`: no such feature
    for this account or server.
  * Not `recommendations.for-item`: that is paged and mixes kinds. One call
    with a count fits Radio and gives the host a bound to check.
* **`content_policy.ai_processing`** (default `true`): `false` keeps the
  source's songs out of AI features (§5). Spotify's manifest sets it.
* Both need `api_version = "1.5"`. Nothing earlier changed: 1.0–1.4
  plugins load unchanged (a frozen WIT 1.4 test plugin proves it). A
  manifest that declares `similar` for a component without the export is
  refused; `jf-plugin pack` checks it too.
* Hostile tests: a loop stops at the CPU budget, endless waiting at the
  deadline, an endless answer at the memory limit, and ten thousand songs
  are cut to the count.
* **One API 1.5 with QR sign-in.** API 1.5 also carries the `code-link`
  export and `[qr] code_link` (ADR-0036). Both add exports and manifest keys
  only, so v0.1.0's API 1.5 has both. The plugin versions that bring
  `similar` (Jellyfin 0.0.9, Subsonic 0.0.9, NetEase 0.0.11) are the ones
  that bring ADR-0036's sign-in changes.

### 2. The station: `jf-radio`

The rules live in a new crate, `core/jf-radio`, plain data with no I/O,
clock or threads, so the core and Jellyfesh Web use the same code. It
builds for `wasm32-unknown-unknown`.

* **Seeds** (`jf_radio::seeds`): the library's favourites, then each
  source's liked songs in the `Sources` order, each song once, at most
  2,000.
  * A source counts only when it is ready (on, signed in) and **mixes**:
    `content_policy.mixed_queue`, stream playback and `resolve_stream`
    (`source_mixes`). So Spotify (no mixed queues, remote playback) and QQ
    Music's official plugin (links only) never join Radio, as seeds or as
    picks.
  * A favourite whose file is gone, or whose source does not mix, is left
    out.
  * A source's liked songs are those kept for its **active** account: a
    plugin sees only its active account's sign-in, so another account's
    likes could not play.
* **Picks** (`Station::plan`, `Station::pick`), for each song a refill adds
  (v0.1.0; ADR-0040 adds an artist's songs, second hops, seeds in turn and
  the artist gap, by Explore step):
  * One time in four (`LIKED_ONE_IN`), a random liked song; a refill plans
    no more of them than liked songs that may be picked (usable, not among
    the latest), and past them the slot asks for similar songs.
  * Otherwise a random seed, and a random one of the songs like it:
    * a library song or a file: from the library (its artists' other songs
      and the songs sharing a genre, split at `;` `/` `,` `|`; at most 50 of
      each, chosen at random, `Library::tracks_like`);
    * a source's song: from its source's `similar`, asked for 20 songs.
  * Up to three seeds are tried (`TRIES`). When none gives a song that may
    play, a liked song takes its place; when none may play either, a song of
    any answer the station has for its seeds (this refill's, or one kept
    from an earlier refill); and when there is none, the song is left out.
* **No repeats:**
  * A song is not picked while it is among the station's latest songs,
    queued or played: by identity, and by its title and main artist as
    search merges them (the same song from two sources is one song).
  * The window is 50 songs (`RECENT`), or all but one of the songs the
    station has seen when it has seen fewer, and while a refill picks, all
    but one of the songs that may play then (the liked songs and the songs
    of every answer the station has for them); at least one. A song never
    follows itself, a few songs take turns (each back only after all the
    others), a small library or offline Radio never runs dry, and while
    songs the station knows have not played, none comes back within the
    window.
* **Calls and failures:**
  * At most three `similar` calls per refill (`CALLS`; from v0.1.1, album
    pages included, ADR-0040); later tries in the
    refill reuse the seeds already asked. Each answer is kept for half an
    hour (`ANSWER_KEPT_MS`) and used instead of asking again.
  * A source that answers `unsupported` is not asked again by the station.
    Its liked songs still play.
  * A source that fails (an error, a timeout, a broken limit), or whose song
    will not start, **rests**: 2 minutes after the first failure, doubling
    with each failure in a row, at most 30 minutes. A refill's failures of
    one source count once. While it rests, its songs are not picked (a
    downloaded one still plays). A success ends the rest.
* **Offline:** only songs that play without the network: library songs,
  files and downloaded source songs. Sources are not asked.
* **Randomness** comes from the station's seed and a draw counter, as the
  queue's shuffle does. A station kept with the session goes on where it
  was, and the core and the web pick the same songs from the same answers.

### 3. In the core

* **Commands:** `StartRadio` and `StopRadio`.
  * `StartRadio` replaces the queue with one liked song (shuffle and repeat
    off), plays it and refills at once. It fails with "Like a few songs,
    then start Radio." without liked songs, and offline with "You're
    offline, and none of your liked songs is on this device." when none
    plays without the network. It also loads the liked songs of sources
    whose lists were never loaded; `RefreshForYou` does the same, since For
    You shows Radio.
  * `StopRadio` removes the songs Radio queued after the one playing; that
    one plays on.
* **The queue:** Radio keeps five songs after the one playing (`AHEAD`) and
  refills once fewer than three are left (`REFILL_BELOW`). The person's own
  Play Next and Play Last count as songs ahead. One refill runs at a time,
  and after one that found nothing, none until the next song starts. Library
  answers come at once; sources' come on a `jf-radio` thread, so the actor
  never waits. When the queue runs out while a refill is on its way, its
  first song starts as it arrives.
* **What ends Radio:** playing anything else (`PlayTracks`,
  `PlayCollection`, a source's collection when it starts), Clear Queue, a
  remote session starting, and the queue running out with nothing found.
  Next, Previous, jumping in the queue, removing, moving and enqueueing keep
  it on.
* **Failures:** a Radio song whose stream cannot be had makes its source
  rest and removes Radio's other songs from that source still to play, so
  one broken server costs one "skipping" error, not one per song. Going
  offline removes Radio's songs that need the network; back online, the
  sources may be asked again.
* **The `Radio` slice** (`Snapshot::radio`, `Event::Radio`): `on` ("Playing
  from Radio", Stop Radio), `seeds` (how many liked songs Radio starts from;
  0: "Like a few songs, then start Radio.") and `finding` (a refill is
  asking the sources). It follows favourites, the sources' lists and the
  sources.
* **Kept with the session:** while Radio is on, the station and its queue
  entries are kept in the session store (`radio`). A restart that restores
  the queue keeps Radio on, and it refills as songs play.
* `Config::radio_seed` fixes the stations' seeds for tests.

### 4. Sources

* **Jellyfin** (0.0.9): a song's instant mix, asking for one more than
  wanted since the song comes first.
* **Subsonic** (0.0.9): `getSonicSimilarTracks` when the server offers
  `sonicSimilarity`, else `getSimilarSongs` with the song's id, then
  `getSimilarSongs2` with its artist's id when that finds nothing; servers
  before API 1.11 answer `unsupported`.
* **NetEase official** (0.0.11): heartbeat mode with the liked songs'
  playlist, the song, `fromPlayOne` and the count. The method list names it
  a POST, so the plugin sends its usual signed parameter set as a JSON
  body, with its own device fields; it never poses as NetEase's own client.
  **Not tried against the live service**; the README says so.
* **QQ Music official:** nothing plays, so it is not in Radio at all.
* **Spotify:** not in Radio (its terms, §2), and no `similar`.
* **Community NetEase and QQ Music:** their web endpoints have no songs like
  a song, so they get no `similar`. Their liked songs still seed Radio once
  the person allows them, and Radio mixes in their songs as liked songs.

### 5. AI features and content policies

* **AI Sorting** leaves out songs whose source declares `ai_processing =
  false`, for every grouping, Singer included: nothing of theirs reaches the
  plugin or the text model, and no verdict is kept. They come last in a
  **Not Sorted** group (`SongGroup.key` `not-sorted`, `name` the sources'
  names), and the apps say why: "{name} doesn't allow its songs to be used
  with AI." Sort Playlist puts them last. Their `basis` is `Source`.
* **AI Lyrics** refuses such a song ("{Service} doesn't allow AI features to
  use its songs"), and the automatic mode skips it.
* Spotify's plugin (0.0.9) declares `ai_processing = false`.

### 6. The apps (docs/ui.md, "Radio")

* A **Radio** button on Favourites; a Radio card at the top of For You
  (desktops: the For You page; phones: Home's For You section) with Start
  Radio or Stop Radio; "Like a few songs, then start Radio." when `seeds` is
  0.
* "Playing from Radio" in the player bar and over Now Playing's queue, with
  **Stop Radio**.
* The words in English, Japanese, Simplified and Traditional Chinese.

### 7. Jellyfesh Web

`jf_web::radio` drives the same station: its seeds from the page's
favourites and kept likes, the library's answers from its library (the same
artist and genre rules, the genres split as `jf-library` splits them), and
the sources' `similar` through its plugin workers, checked by
`sanitize::similar`. A comparison test starts Radio in the core and in the
page over the same tagged files and favourites with the same seed: the
first song and the first refill are the same songs in the same order.

## Consequences

* **FFI contract change:** commands `StartRadio` and `StopRadio`; event
  `Radio`; type `RadioSnapshot`; `Snapshot::radio`. The JSON golden and the
  C# mirror follow.
* **Plugin API 1.5:** plugins that declare `similar` need Jellyfesh v0.1.0.
* NetEase's heartbeat mode may not work live; Radio then rests NetEase and
  plays its liked songs.
* Radio sends nothing anywhere but the sources' own `similar` calls; the
  station stays on the device.

## What would make us revisit

* A source that offers a radio of its own for an account (a stream of
  songs), rather than songs like one song.
* Owners asking for Radio from one source only, or from a playlist or an
  artist (the station takes any seeds).
* NetEase's heartbeat mode answering differently live.
