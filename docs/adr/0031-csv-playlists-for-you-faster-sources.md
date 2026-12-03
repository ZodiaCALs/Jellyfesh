# ADR-0031: CSV playlists, For You, and sources that answer side by side

* Status: **Accepted**
* Date: 2026-11-30
* Amends: ADR-0024 §2 and §4 (how the sources' calls are run), ADR-0022 §2
  (the library's Discover rows, now shared with For You)

## Context

For v0.0.10 the owner asked (2026-11-29) for:
* **CSV playlists.** Import Playlist… and Export Playlist… take CSV as well
  as M3U8 (docs/ui.md, "CSV playlists").
* **For You.** The sources' recommendations and the person's own listening
  on one page (docs/ui.md, "For You").
* **Speed.** "Improve the speed of fetching data and searching function."

**What we found:**
* **M3U8** has no ADR. `jf_library::playlist` reads a file's lines as
  paths; `jf_web::m3u` matches them to library songs by the end of their
  paths. Neither suits a playlist from another service, which names songs,
  not files.
* **Links.** Only QQ Music (official) and Spotify declare link templates
  (API 1.1). Jellyfin and Subsonic can't (each server has its own address),
  and NetEase's link ids differ from its API ids. So a link finds few
  songs, and a CSV playlist needs search to find the rest.
* **Other services' exports** (checked 2026-11-30):
  * Exportify (Spotify): `Track URI`, `Track Name`, `Artist URI(s)`,
    `Artist Name(s)`, `Album URI`, `Album Name`, … `Track Duration (ms)`,
    … `ISRC`, `Added By`, `Added At`
    (`watsonbox/exportify`, `src/i18n/locales/en/translation.json`). Several
    artists are joined with `, `, and a comma inside a name is written `\,`
    (`src/components/data/TracksBaseData.ts`).
  * TuneMyMusic: `Track name,Artist name,Album,Playlist name,Type,ISRC`,
    then a column for a service's ids (`Spotify - id`, `Apple - id`). A
    real export on GitHub (`KirisameLonnet/AND`, `playlist.csv`) has CRLF
    line ends, no byte-order mark and no newline at the end. TuneMyMusic
    documents no header; several importers on GitHub expect this one.
  * Soundiiz: `title,artist,album,isrc,platform,trackId,duration,addedDate,addedBy,url`,
    UTF-8 with a byte-order mark. That is its sample file
    (`soundiiz.com/data/fileExamples/playlistExport.csv`) as two projects
    on GitHub quote it; the file itself was not reachable from here.
* **Excel** opens a CSV file as UTF-8 only when the file starts with a
  byte-order mark. Without one it uses the system's ANSI code page, and the
  person has to import the file through Power Query or the Text Import
  Wizard instead (Microsoft Support, "Opening CSV UTF-8 files correctly in
  Excel"). Its own "CSV UTF-8" format writes the mark. Numbers, Google
  Sheets and LibreOffice read UTF-8 either way.
* **Spreadsheets run formulas.** A cell that starts with `=`, `+`, `-` or
  `@` is taken as a formula, and song titles come from services where
  anyone can name an upload. OWASP ("CSV Injection") advises a leading `'`.
* **Recommendations.** `recommendations.for-user` returns one untitled page.
  Today only QQ Music (official) implements it (Daily 30, then Guess You
  Like). Jellyfin and Subsonic declare `recommendations` but implement only
  `for-item`. The plugins agent is adding `for-user` where a service has
  one (community NetEase's daily picks, community QQ Music, Jellyfin's
  suggestions).
* **Plays.** `item_stats` keeps each item's last play: library songs and
  files, and source songs with the data they were listed with (artist,
  artist id).
* **Speed** (measured; §3 has the numbers):
  * The library's search is fast: FTS5 word and trigram indexes since
    v0.0.1.
  * The plugin host runs every plugin's calls on **two workers**. A plugin
    runs one call at a time, so a search of everything (four kinds per
    source) or a refresh of several sources' lists waits in line for a
    worker once three sources are signed in. A source that is slow, or a
    long AI call, holds one of the two.
  * Instances and HTTP connections are already reused: each plugin keeps
    one live instance and its own `ureq` agent (connection pool).
  * The search already publishes each source when it answers, and the
    library at once; `SourceLibrary` already shows its kept lists at once.

## Decision

### 1. CSV playlists

* **The codec** is `jf_session::playlist_csv`. Both the core and
  `jf-web` (which uses `jf-session` without SQLite) depend on that crate,
  so no new crate or dependency is needed.
* **Writing:**
  * UTF-8 with a byte-order mark, for Excel (see Context);
  * the header `Title,Artist,Album,Duration,ISRC,Source,Link`, then one row
    per song, every line ending in CRLF (RFC 4180);
  * fields holding `,` `"` CR or LF are quoted, with quotes doubled;
  * a field starting with `=`, `+`, `-`, `@`, a tab or CR gets a leading
    `'` (OWASP). Reading takes it off again, so a round trip loses nothing;
  * the duration as `m:ss`, or `h:mm:ss` from an hour.
* **Reading:**
  * UTF-8 with or without a byte-order mark, or UTF-16 with one; at most
    16 MiB;
  * the delimiter is whichever of `,` `;` and tab the header row uses most:
    spreadsheets in decimal-comma countries save `;`;
  * RFC 4180 quoting, with delimiters, quotes and line breaks inside
    quoted fields; CRLF, LF or CR line ends; blank lines skipped;
  * the header names match without regard to case, spaces, `_` or `-`:

    | Field | Names |
    | --- | --- |
    | Title | title, track name, track title, track, name, song, song name, song title |
    | Artist | artist, artists, artist name, artist names, artist name(s), artist(s), track artist |
    | Album | album, album name, album title |
    | Duration | duration, length, time, track duration (`m:ss`, `h:mm:ss` or seconds); duration (ms), track duration (ms), duration ms, length (ms) (milliseconds); duration (s), duration (seconds), length (seconds), seconds (seconds) |
    | ISRC | isrc, track isrc |
    | Source | source, platform, service |
    | Link | link, url, track url, song url |

  * the first column naming a field fills it. A file with neither a Title
    nor a Link column is refused ("The file has no header row with a Title
    column.");
  * Exportify's `\,` inside artist names is undone;
  * a row with neither a title nor a link is skipped. A file with no rows
    fails ("The file lists no songs.").
* **Export** (`Core::export_playlist(id, path)`): a path ending `.csv`
  writes CSV, any other path M3U8, as before.
  * Every entry is written, in order.
  * A library song gives its tags. A file outside the library gives its
    name.
  * A source's song gives the data it was listed with, the source's name
    and its link (when the plugin has a template). A song from an
    uninstalled source gets its plugin id and no link.
  * Library songs and files leave Source and Link empty: a CSV is for
    sharing, and paths would show folder and user names. M3U8 stays the
    format for files.
* **Import** (`ImportPlaylist { path }` with a `.csv` file) runs on a thread
  of its own, with its own library connection. Each row is looked for, best
  first:
  1. **its link:** first in the source its Source column names (by name or
     plugin id, without regard to case), then in every other source,
     through the link templates (`Links::id_for`, the inverse of
     `url_for`). The song keeps the row's title, artist, album, length and
     ISRC;
  2. **its ISRC,** in the library (canonical form);
  3. **its title and artist, in the library:** the same normalised title and
     primary artist (`merge::SongKey`, the rules search merging uses), and
     lengths within 3 s when both are known. Among several matches it takes
     the one on the same album, then the closest in length, then the first
     added;
  4. **a search of the sources:**
     * four rows at a time, songs only, 5 results from each source;
     * 8 s for each row and 3 minutes for all of them; rows not reached in
       time count as not found;
     * a result is taken by the same rule: first from the source the row
       names, then in the `Sources` order, playable before unplayable.

  More about matching:
  * Only ready sources (on, allowed, signed in) that play in Jellyfesh are
    used. A remote source's songs (Spotify) cannot join a playlist
    (ADR-0028).
  * A row without an artist is found only by its link or ISRC: a title
    alone ("Intro") would find someone else's song.
* **Progress and the result.**
  * `Event::PlaylistImport(PlaylistImportUpdate)` reports `done` of `total`
    rows and `found`. While `searching`, the apps show "Finding Songs…
    {done} of {total}" with Cancel (`Command::CancelPlaylistImport {
    request }`). Cancel stops the search and keeps what was found.
  * At the end (`finished`), the core makes the playlist, named after the
    file, of the songs found in the file's order. Source songs have been
    allowed in playlists since v0.0.9. It sends `PlaylistCreated` as for
    M3U, then the result with `playlist` and `missing` (title and artist,
    in the file's order). The apps show "{found} of {total} songs found",
    the songs not found, and Done.
  * When no song is found, no empty playlist is made (`playlist` is
    `None`).
* **Jellyfesh Web** imports and exports through the browser. `jf_web::playlist_csv`:
  * reads a file and finds rows by ISRC and by title and artist in the
    browser's library (the same rules);
  * gives the query and the pick for each row it searches through its
    plugin workers, with the same bounds;
  * writes a playlist's rows.
  * The page asks first: M3U8 or CSV.

### 2. For You

* **The `ForYou` slice** (`Event::ForYou`, sent in answer to every
  `RefreshForYou` and when its sources change once it has been asked for):
  * `sources`: one shelf for each source that is ready and declares
    `recommendations`, in the `Sources` order. Each holds the first page of
    its `for-user` (at most 20 items, in its order) and is titled with the
    source's name (`name`, with `plugin` for its icon and `attribution`). It
    also has `refreshed_at_ms` ("Updated {time} ago"), `loading`, and
    `error` with Try Again (`RefreshForYou { plugin: Some(id) }`);
  * `because`: the **Because You Played {artist}** shelves (`artist`,
    `items`), with `because_loading` and `because_refreshed_at_ms`.
* **A source whose `for-user` answers `unsupported`** gets no shelf; this
  is remembered per account until the plugin's version changes. Jellyfin
  and Subsonic declare `recommendations` for `for-item` only. Other errors
  keep their shelf with Try Again.
* **Because You Played**, from what we have and nothing else:
  * The artists of the latest 50 plays, newest first (at most 8 tried),
    one shelf each, at most 4. The artist is the primary one, as the play
    names it.
  * Each shelf holds:
    * the library's albums by that artist, newest first;
    * then the artist's library songs that are on none of those albums;
    * then, when the song played came from a source that can browse an
      artist (it gave the artist's id), that artist's page in the source,
      less what the library already showed.
  * The song played itself is left out.
  * A shelf with fewer than 3 items is not shown. There are fewer shelves,
    never padded ones.
* **Kept on disk** in `<data_dir>/for-you.json`:
  * the sources' shelves per account (switching accounts shows that
    account's at once);
  * library items by id, looked up again when shown; gone ones are left
    out;
  * signing out drops that account's shelf.
* **Refreshing** (`Command::RefreshForYou { plugin: Option<String> }`):
  * The apps send it when the page, or the phone's Home section, appears.
  * A source's shelf older than 30 minutes, never loaded, or failed is
    loaded again. Because You Played is made again when there have been
    plays since it was made, or after 30 minutes.
  * `plugin: Some(id)` (Try Again) loads that source at once.
  * Switching accounts loads the new account's shelf.
  * There is no polling.
* **Placeholders** are the apps' job. While a source has `loading` and no
  items, they show a placeholder shelf. While `because_loading` holds and
  there are no Because shelves, they show two placeholder shelves.
* **Empty:** with no items anywhere and nothing loading, the apps show
  "Nothing for You Yet".
* **Free**, not Pro.
* **Jellyfesh Web** builds the same page with `jf_web::for_you`, from its
  plugin workers' answers, its library and its play history, by the same
  rules and limits.

### 3. Sources answer side by side

* **Measured** (2026-11-30, this container; debug test builds unless
  noted):

  | What | Before | After |
  | --- | --- | --- |
  | Library search, 50,000 tracks (release): typical queries | 0.5–2 ms | unchanged |
  | Library search, 50,000 tracks (release): worst (a short miss, a full scan) | 31 ms | unchanged |
  | Four sources, four searches each, 150 ms per request (host, debug) | 1.24 s | 0.63 s |
  | Two fast sources' searches beside one that takes 1.5 s per call (host, debug) | 1.23 s | 0.62 s |

  * The library was 50,000 generated tracks
    (`jf-library` `search_stays_fast_on_50k_tracks`, release).
  * The sources are copies of the echo test plugin answering from a local
    server that waits 150 ms per request, four kinds each, as a search of
    everything asks them (`jf-plugin-host` `sources_answer_side_by_side`).
    One source's four round trips take about 0.6 s, so with eight workers
    four sources answer in about the time one does.

* **The plugin host's pool grows from 2 to 8 workers** (`WORKERS`).
  * A plugin still runs one call at a time, on one worker at most. Each
    instance is bound to one account (ADR-0029), so one plugin's calls stay
    in order.
  * Up to eight plugins now run side by side: searches, `SourceLibrary`
    refreshes, For You and import searches of several sources no longer
    wait for each other.
  * A spinning or slow plugin still holds only one worker, stopped by its
    CPU budget and deadline.
  * Threads waiting on the network cost no CPU. Memory does not grow,
    since instances are per plugin, not per worker.
* **What stays:**
  * The library's search is left as it is: its slowest query (a short miss
    on 50,000 songs) takes 31 ms.
  * Search keeps its per-source sections and its 8-second deadline. A slow
    source never held back the others' sections, but before this change it
    could hold back their workers.
  * Instances and HTTP connections were already reused. Compiled code is
    still not cached on disk: `Component::deserialize` is `unsafe`, and the
    workspace denies `unsafe_code` (ADR-0003).
  * Within one source, its lists load one after another, since a plugin
    runs one call at a time. Across sources they now load side by side.

## Consequences

* **FFI contract change:**
  * new commands: `CancelPlaylistImport` and `RefreshForYou`;
  * new events: `PlaylistImport` and `ForYou`;
  * new types: `PlaylistImportUpdate`, `MissingSong`, `ForYouSnapshot`,
    `ForYouSource` and `BecauseYouPlayed`;
  * `export_playlist` writes CSV for a `.csv` path;
  * the JSON golden and the C# contract tests change with them.
* **Apps** need:
  * CSV in the import and export dialogs;
  * the import's progress sheet with Cancel, and its result sheet;
  * the For You page (desktops: in the sidebar after Home; phones: a section
    on Home).
* **Plugins** fill For You as they implement `for-user`.
* **Privacy:** CSV exports carry no paths. For You's shelves stay on the
  device, as the sources' lists do.

## Tests

* **Codec (golden, `jf-session/tests/playlist_csv.rs`):**
  * fixtures in, the expected songs out: an Exportify export, a TuneMyMusic
    export, Soundiiz's header, a semicolon spreadsheet, UTF-16 tab text,
    and a messy file (odd headers, duplicate columns, quoted line breaks,
    CR line ends, short and long rows);
  * the writer's bytes pinned, read back to the same songs;
  * unit tests for headers, durations, quoting and formula guards.
* **Links:** `id_for` gives back every id `url_for` fills in, and refuses
  other hosts and paths.
* **Matching:** `SongKey` (title, primary artist, 3 s); the import's link,
  ISRC, library and search steps; the named source first; playable first.
* **Core:**
  * a CSV import end to end with a test plugin: progress, Cancel, the
    playlist and the missing rows;
  * export of library, file and source entries;
  * For You's refresh, staleness, cache per account, and Because You Played
    from real plays only.
* **Host:** the sandbox and limit tests still pass, and a new timing test
  shows four sources' searches taking about as long as one source's.
* **FFI:** both directions, JSON round trips, the golden and the C# JSON
  contract tests.
