# ADR-0044: Refresh on every page, a Shuffle that gathers the whole list, and rows that round with their card

* Status: **Accepted** (the owner's v0.1.1 requests)
* Date: 2026-12-17
* Amends: ADR-0037 §3 and §4 (search's recent answers, Discover's kept
  page and For You's staleness: a Refresh goes past them), ADR-0024 §2 (the
  sources' liked songs on Favourites); [`../ui.md`](../ui.md) (Refresh,
  Keyboard, Favourites, the cards), [`../core-api.md`](../core-api.md)
  ("Refresh", "Whole lists")

## Context

For v0.1.1 the owner asked for three things:

1. "Add refresh button for each page." Pages are kept fast by caches
   (ADR-0037): Discover answers with the page shown last and only then with
   a fresh one when it differs, For You asks only for what is older than
   thirty minutes, a search answered a minute ago is answered again from
   memory, and the sources' lists are kept between launches. Nothing let a
   person say "ask again now".
2. "Load all the playlist (especially in the favorite page (data from the
   source)) when shuffle the songs." A source hands its lists over a page at
   a time. Shuffle on a long source playlist, and on a source's liked songs,
   shuffled only the first page (and Favourites had no Shuffle for a
   source's liked songs at all), so most of a long list never played.
3. "Fix the layout problems in the corner." A screenshot from the Mac shows
   a song row's hover fill at the top-right corner of a rounded card: the
   row's corner is a tighter curve than the card's and draws past it, so
   two curves meet.

### Facts checked on 2026-12-17

* **The caches** (`core/jf-core`): Discover's kept pages
  (`discover::KeptPages`, ADR-0037 §4), For You's thirty minutes
  (`for_you::STALE_MS`), search's recent answers (one minute,
  `sources::search::Recent`), the browse cursors kept per container, and
  the kept SourceLibrary lists. The library's own lists have no cache: the
  apps query the core, and `LibraryChanged` makes them query again.
* **Pages from sources**: a plugin answers at most 200 items a call
  (`jf_plugin_model::sanitize::MAX_PAGE`), one call at a time per plugin; the
  host paces calls by the manifest's `max_rps` (a token bucket) and gives
  each call a time and fuel budget. A plugin that answers with the cursor it
  was asked with would be asked forever.
* **What Shuffle played**: `Collection::Source` streamed its first page into
  the queue and appended the rest as they came (v0.0.9), shuffling only what
  had come; the library's lists (`Songs`, `Favorites`, albums, artists,
  playlists) were already read whole by the core before shuffling.
* **Keys in use**: macOS has no ⌘R; Windows has no Ctrl+R or F5; Linux uses
  Ctrl+R for Repeat; Jellyfesh Web uses Ctrl+R (⌘R) for Repeat, and the
  browser keeps F5 and Ctrl+Shift+R for its own reload.
* **The corners**: macOS cards are `r-2xl` (24 pt) and a hovered or playing
  row fills to the card's edges with `r-md` (8 pt) corners; libadwaita 1.5
  rounds a boxed list's first and last rows by 12 px while Jellyfesh's
  lists are `r-xl` (16 px); the web's song and item lists inset their rows
  by 4 and 8 px inside a 24 px card. Windows' rows sit on the page with the
  system's inset hover, and Android's playing fill is inset 6 dp, neither
  in a rounded card.

## Decision

### 1. Refresh, one command per page kind *(core)*

`Command::Refresh { page: RefreshPage }` reloads a page from the library and
the sources, past the caches above. The core answers with the page's usual
events, carrying the Refresh's id where they carry one, then
`Event::Refreshed { request, error }`; `error` is the first part that could
not be reloaded, and the page keeps what it showed. `RefreshPage`:

* `Songs`, `Home { for_you: false }`, `Playlist { id }`, `Album { id }`,
  `Artist { id }`: the library's own lists. The core checks the item exists
  and says the Refresh ended at once; the app reads its lists again.
* `Albums`, `Artists`, `Playlists`, `Favourites`: the library's lists (read
  again by the app), and every signed-in source's lists fetched again. It
  ends when each list has answered.
* `ForYou`, `Home { for_you: true }` (phones, where Home shows For You):
  every shelf and Because You Played, however new, and the sources' liked
  songs Radio needs. It ends when For You loads nothing more.
* `Search { query, scope }`: every source asked again (no recent answer),
  answered as a search with the Refresh's id; it ends with the last source.
* `Discover { source }`: the page fetched afresh and sent once (no kept page
  first). When it fails, the kept shelves come back with the error.
* `Source { plugin, node, item_kind }`: a source's top level or an item it
  listed: its first page afresh (the cursors kept for its later pages are
  dropped), as a `BrowsePage` with the Refresh's id.

### 2. Where each app shows it

* **macOS:** a Refresh button in each page's header (a spinner while it
  runs) and **View › Refresh** (⌘R) for the page shown.
* **Windows:** a Refresh button at the end of the title bar for the page
  shown (a ring while it runs); **Ctrl+R** and **F5**.
* **Linux:** a Refresh button in each page's header bar; **F5** (Ctrl+R stays
  Repeat).
* **Android:** pull to refresh on every page with a list; **Refresh** in More
  on album, artist, playlist and source pages.
* **Jellyfesh Web:** a Refresh button by each page's title; **Shift+R**
  (Ctrl+R is Repeat, and the browser's own reload keeps F5 and
  Ctrl+Shift+R).

Pages whose answers come to the Refresh's id (a source's page, Discover,
Search) keep what they show until the fresh answer replaces it; a source
that does not answer a search's Refresh again loses its section. Refresh is
none of the shared keys (ui.md "Keyboard"): each platform uses its own
convention.

### 3. A Shuffle gathers the whole list *(core)*

* `Collection::LikedSongs { plugin }`: a source's liked songs, every page.
  Favourites has **Play** and **Shuffle** for them, except for a remote
  source, whose songs never join the queue.
* A Shuffle with no song chosen (`PlayCollection` with `start` 0 and
  `shuffle`) of a source's album, playlist or liked songs gathers every page
  first, then shuffles them all (`jf_plugin_model::gather`): 200 items a
  page, one page after another through the plugin host, so its pace and
  budgets apply; at most 250 pages; a plugin that repeats its cursor ends
  the list; at most **5,000** songs. Play, and a song chosen, still start at
  once from the first page and grow as before.
* While more pages are to come the core sends `Event::CollectionLoading`
  (`loaded`, the source's `total` when it says, `limit`), and once more when
  it is done. The apps show "Loading Songs… {loaded}" ("… {loaded} of
  {total}") with **Cancel** (`Command::CancelCollectionLoading`); anything
  else that replaces the queue stops it too. A longer list shuffles its
  first 5,000 songs and the apps say "Shuffling the first 5,000 songs.". A
  page that fails part way plays what came and says "Only part of the list
  could be loaded from {Service}: {error}".
* The library's lists already shuffle whole; Jellyfesh Web gathers by the
  same rules (`Gather`, from `core/jf-web`).

### 4. Rows round with their card

A row that fills to its card's edge takes the card's corner: the card clips
its rows (macOS), or the first and last rows take the list's radius (Linux:
`r-xl`), or rows are inset equally and the first and last take the card's
radius less the inset (web: concentric corners). Windows and Android need
nothing: their rows are not in rounded cards.

## Consequences

* A Refresh costs what a first visit costs: it asks every source of the page
  again. Repeated presses while one runs send nothing.
* A Shuffle of a long source list starts after its pages come (seconds for a
  few thousand songs), with its progress and Cancel shown; Play is as fast
  as before.
* New strings in every app and four languages: Refresh; Loading Songs…
  {loaded}; Loading Songs… {loaded} of {total}; Shuffling the first {n}
  songs. ([`../translations.md`](../translations.md)).
* The FFI gains `RefreshPage`, `Command::Refresh`,
  `Command::CancelCollectionLoading`, `Collection::LikedSongs`,
  `Event::Refreshed` and `Event::CollectionLoading` with
  `CollectionLoadingUpdate` (the golden and the C#, Kotlin and Swift
  mappings follow).
