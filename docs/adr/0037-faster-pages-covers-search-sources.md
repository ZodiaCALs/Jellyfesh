# ADR-0037: Faster pages, covers, search and sources

* Status: **Accepted**, except §4 (compiled plugins kept on disk), which is
  **Proposed** until the owner confirms it: it lifts the reason ADR-0031 §3
  gave for not caching compiled code (`Component::deserialize` is `unsafe`).
* Date: 2026-12-12
* Amends: ADR-0003 §3 (done, as designed there), ADR-0024 §4 and ADR-0031 §3
  (how search publishes a source), ADR-0022 §2 (Discover answers)

## Context

For v0.1.0 the owner asked (2026-12-07): "optimize the performance and
loading speed", and chose two areas: **opening pages and covers** (albums,
artists, playlists, artwork while browsing) and **search and sources**
(search results, Discover and For You appearing). The rule: measure, fix the
biggest costs, measure again; behaviour stays the same apart from speed.

**How it was measured.** Everything below ran in this repository's cloud
container (Linux, 4 vCPUs shared with two other agents, so absolute times
are loose), never on anyone's real library or service:

* **Library:** `jf-library` `tests/library/scale.rs` generates a catalogue
  of 50,000 tracks (invented names; 3,816 albums by 2,500 artists, skewed,
  with compilations, featured artists, covers, 20 playlists and play
  statistics) and times the queries behind the apps' pages: release build,
  median of 7 runs. `songs_pages_before_and_after` times the old page query
  on a copy without the new indexes beside the new one.
* **Thumbnails:** `thumbnails_at_scale` makes thumbnails of generated noisy
  JPEG covers of 600, 1400 and 3000 px (release).
* **Search and Discover:** `jf-core` `tests/sources.rs`
  `search_timings_with_slow_sources` (three copies of the catalogue test
  plugin) and `tests/discover.rs` `discover_timings_with_a_slow_source`
  (one, whose root lists six folders): debug builds, against local mock
  servers that wait 150 ms per answer.
* **Plugin host:** `jf-plugin-host` `plugin_costs` with the release packages
  `plugins/release.sh` builds (unsigned), in a dev-profile host (wasmtime and
  Cranelift at opt-level 2).

**What we found** (the biggest costs first):

| Where | What | Cost |
| --- | --- | --- |
| Songs list | every page sorted by artist, album, year or length sorted the whole table (no index; `?1 IS NULL OR` filters) | 6–140 ms a page, deeper pages slower |
| Plugins | each plugin compiled again on its first call after every start | 0.13–0.6 s per plugin |
| Search | a source's section went out once all four kinds had answered, one after another (a plugin runs one call at a time) | first rows after 4 round trips |
| Search | an older search's waiting calls ran before a newer search's | a search typed after a pause waited for them |
| Covers | `Core::artwork_thumbnail` decoded the cover while holding the query connection's lock; macOS ran covers and page queries on one serial queue | other queries waited 20–90 ms per large cover |
| Discover | every visit waited for all of a source's plugin calls | the page waited for up to 8 calls |
| Playlists | one `is_favorite` query per entry; lengths summed through a path lookup per entry | 0.5 ms per 100 entries; 10 ms for 5,000 |
| An artist's songs | filtered by scanning the table | 4 ms for 17 songs |

Already fine: album, artist and playlist lists (0.1–5 ms), album pages
(0.06 ms), library search (0.5–11 ms), per-call plugin overhead (6–45 µs),
instance reuse (one live instance per plugin since v0.0.3), every app's cover
loading off the UI thread with a memory cache (below).

## Decision

### 1. Library pages

* **Read indexes** (`schema::READ_INDEXES`): one per Songs order, each
  starting with the "unknown last" expression (`artist IS NULL`, …). They are
  created when the library opens if missing, without a schema version, so an
  older app still opens the database; SQLite keeps them up to date whoever
  writes. 50,000 tracks: about 160 ms once, 7 MB (+13 %).
* **`tracks()`** reads the known tracks and then the unknown ones as two
  ranges of the index, in either direction; the count of known tracks is
  needed only for a page entirely past them. A filtered list (an album's, an
  artist's) has only its own filters, so it searches an index.
* **Playlists:** `Library::playlist_favorites` gives a page's hearts in one
  query; a playlist's length finds each entry's track by the id it last saw
  (checking the path), by path only when that fails.
* `Core::artist(id)`, so Linux's artist page no longer reads every artist.

### 2. Covers

* `Library::thumbnail_job` finds what a thumbnail needs under the library;
  `ThumbnailJob::make` decodes, scales and writes it without it.
  `Core::artwork_thumbnail` lets go of the query connection in between.
* Requests for the same thumbnail at once make it once (the others wait for
  the file); a smaller size is made from the smallest larger thumbnail
  already made, falling back to the cover.
* macOS asks for covers on a queue of their own, two at a time.
* A library item's details page makes its 1024 px thumbnail on a helper
  thread, no longer on the core's actor.
* **A source picture's original** is kept as fetched: `original` for a
  picture listed with one size (Jellyfin's), `original-<px>` for one a
  plugin's `artwork` gave for a size (Subsonic's `getCoverArt`). A size up
  to it is made from it; a larger size is fetched again at that size and
  kept in its place. Before, the first size asked (a 64 px row's) was the
  original of every size, and the album header was that picture enlarged.
  A plain original an earlier version kept for an item reference is not
  used; Now Playing's is kept as the 600 px it was asked at.

**Per app** (audited; only macOS changed):

| App | Size asked | Memory | Disk | Decoding | Near the screen | Same picture twice |
| --- | --- | --- | --- | --- | --- | --- |
| macOS | smallest of 64–1024 ≥ the drawn pixels | `NSCache`, 64 MB by cost | the core's thumbnails | detached task, ImageIO downsampling | on appear | one task per key |
| Windows | the same | paths cached; XAML's image cache | the core's | `BitmapImage` with `DecodePixelWidth`, off the UI thread | on appear; dropped when scrolled away before it starts | one task per key |
| Linux | the same | LRU, 64 MB | the core's | worker thread, newest first | on bind | one wait list per key |
| Android | the same | `LruCache` by memory class | the core's | IO dispatcher, two at a time, `inSampleSize` | on composition; cancelled when scrolled away | not coalesced: at most one extra decode while two run |
| Web | `min(1024, size × devicePixelRatio)` | blob URLs (300) and the browser's | the browser's HTTP cache | `<img decoding="async">` | IntersectionObserver, 200 px margin | one promise per key |

Servers are asked for: Jellyfin list items at `fillWidth`/`fillHeight` 300,
`quality` 90 (the plugin's `artwork` at the asked size); Subsonic
`getCoverArt` at the asked size. Source pictures are fetched once by the core
and cut to size there, four at a time, newest first, in a 256 MB cache.

### 3. Search

* A source's section goes out as each kind answers (the songs first) and
  grows; every other section a kind changes goes out again just before.
  Nothing new to show sends nothing until the search's last update.
* A newer search cancels the waiting calls of the one before
  (`PluginHost::search_unless` with a `Cancel`); a call already running
  finishes, and a dropped call is no strike against the plugin.
* **Recent answers:** a search of the same words within a minute shows each
  source's last answers at once, while every source is asked again; each
  fresh answer replaces its kind's, so the search ends exactly as without
  them. In memory only, never longer than the source's `metadata_ttl`, and
  none for a source whose version, settings or active account changed.
* Jellyfesh Web does the same: `SearchResults.partial` and a `stale` check
  on plugin calls.
* The 100 ms wait for a newer search (typing) and the 8-second deadline stay.

### 4. Compiled plugins kept on disk (Proposed)

ADR-0003 §3 decided this; it waited for the `unsafe_code` lint. Now:

* `PluginHost::keep_compiled_components` (the core turns it on; plugin tests
  do not) writes each compiled component to `<cache>/plugins/compiled/<plugin>-<component
  hash>-<engine hash>.cwasm`, one per plugin, deleted when it is uninstalled.
* Each file carries an HMAC-SHA256 tag over the plugin's id, the SHA-256 of
  its component, the engine's compatibility hash and the code, under a key
  kept in the secret store (`jellyfesh/~host/~compiled-code-key`; `~host` is
  no plugin id). Only a file that verifies is loaded; one changed, swapped
  in from another plugin, or made under another key is compiled again;
  without the key nothing is kept. wasmtime refuses an artifact of another
  version or configuration itself.
* The one `unsafe` call (`Component::deserialize`) is allowed on that
  function alone, with its reasoning beside it.

If the owner prefers to keep the workspace free of `unsafe` in the host, the
alternative is compiling the ready plugins in the background after a start
(about 0.5 s of CPU per plugin at every launch) or wasmtime's own `cache`
feature (a C dependency, zstd, that ADR-0003 left out).

### 5. What the core keeps of sources that keep nothing

For You (`for-you.json`) and the sources' kept likes and playlists
(`source-library/`) wrote everything to disk, also for sources whose
content policy says `library_storage = "none"` (Spotify, the official QQ
Music plugin), and kept it without regard to `metadata_ttl`. Now, with one
rule for both and the Discover pages (`keep::Keep`):

* a source that keeps nothing has its shelf, its items on Because You
  Played, and its lists in memory only: shown in this run, never written;
* what an earlier version wrote for such a source goes at the next start
  (For You rewrites its file without it; the lists' files are deleted);
* nothing of a source is shown past its `metadata_ttl`, and a shelf past it
  counts as stale, so it is asked for again.

### 6. Discover

* The core keeps each source's last page per account (`discover::KeptPages`)
  and answers `Discover` with it at once, then fetches the page again and
  answers a second time, with the same `request`, only when it differs. A
  refresh that fails leaves the last page showing.
* As content policies ask: in memory, and on disk
  (`<cache>/discover/<plugin>/<account>.json`) unless `library_storage =
  "none"`; never older than `metadata_ttl`; gone when the account signs out
  or the source is uninstalled. The raw items are kept, so playing a kept item
  still hands the plugin its record.
* Linux, Windows and Android already show every answer to their request;
  macOS now keeps listening after the first.
* **Shelves in parallel:** a plugin answers one call at a time and its HTTP
  import is synchronous, so one source's shelves cannot load side by side
  without a plugin API change (a batched `http.send`, or several instances
  per plugin, which would break plugins' in-memory state and token
  refreshes). Different sources already load side by side (ADR-0031 §3).
  For You already shows its kept shelves at once and refreshes after 30
  minutes; unchanged.

## Results

| What | Before | After |
| --- | --- | --- |
| Songs page by artist, album, year or length, first page | 5.9–9.5 ms | 0.15–0.18 ms |
| The same from 25,000 / 49,900 | 68–110 / 80–140 ms | 0.75–1.2 / 1.4–3.1 ms |
| Songs by title, date added, path | 0.13–1.5 ms | unchanged |
| An artist's songs (17 / 1,000) | 3.95 / 8.4 ms | 0.065 / 4.3 ms |
| A playlist page of 100 with its hearts | 0.51 ms | 0.31 ms |
| A 5,000-entry playlist's summary; 20 playlists | 10.4; 24.6 ms | 6.7; 14.7 ms |
| All the harness's pages, one after another (medians summed; after: two more rows) | 1.03 s | 0.15 s |
| A cover's thumbnail (1400 / 3000 px cover) | 18–44 / 80–96 ms, holding the library | the same, without holding it |
| A smaller thumbnail after a larger one | a decode of the cover | a decode of the larger thumbnail (about 4 ms for a 600 px source) |
| Three sources at 150 ms: every source's first rows | 717 ms | 255 ms |
| A search typed 250 ms after another: first rows; done | 1,077; 1,077 ms | 258; 717 ms |
| A plugin's first call after a start | 133–606 ms | 1.3–4.1 ms |
| A source's Discover page, visited again (root and six folders at 150 ms each) | 1.07 s, every visit | 0.9 ms, refreshed after |

The library and thumbnail numbers are release builds on the synthetic
catalogue and generated covers; the search numbers come from debug test
plugins and local mock servers with the added 150 ms; the plugin numbers from
the release packages in a dev-profile host. None are real-world numbers.

## Consequences

* **Core API** (docs/core-api.md): `Core::artist`; a source's search section
  comes once per kind; `Discover` can answer twice; `artwork_thumbnail`
  holds no lock while making a thumbnail. No FFI type changes.
* **Crates:** `jf-library` `Library::thumbnail_job`, `ThumbnailJob`,
  `Library::playlist_favorites`; `jf-plugin-host` `Cancel`,
  `PluginHost::search_unless`, `PluginHost::keep_compiled_components`;
  `jf-web` `SearchResults.partial`; the web's `CallOptions.stale`.
* **Disk:** about 13 % more library database (indexes); one compiled file
  per plugin (2–4 MB each); one small JSON file per source and account for
  Discover.
* **Not done** (noted for later): a batched HTTP import for shelves in
  parallel.

## Tests

* `jf-library`: every page of every order, direction and filter equals the
  old query's (`pages_hold_what_they_held_before_the_read_indexes`); query
  plans read an index and never sort the library, and filtered lists search
  (unit tests); thumbnails: four requests at once decode once, a smaller size
  decodes the larger thumbnail, an unreadable one falls back to the cover;
  `playlist_favorites` equals `is_favorite` for every kind of entry.
* `jf-plugin-host`: a cancelled search's waiting calls never reach the
  service and are no strike; a loaded component still stops at its CPU
  budget; changed, swapped and foreign-key files are compiled again;
  uninstalling deletes the file (hostile suite).
* `jf-core`: a source's songs arrive while its albums are held; a newer
  search's only call to the service of the older search is the one that was
  running; Discover's kept page arrives while the source is held, the fresh
  one follows only when it differs, a failing refresh sends nothing, the page
  survives a restart, and `library_storage = "none"` and `metadata_ttl` hold.
* `jf-web`: partial answers keep the source's place and grow.
