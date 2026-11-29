# ADR-0028: Whole collections join playlists, the core says which sources a search asks, NetEase in Add a Source

* Status: **Accepted**
* Date: 2026-11-29
* Amends: ADR-0024 §2 (the core's playlist commands) and §4 (the sources a
  search asks), ADR-0027 §2 (links on rows) and §3 (search asks ready
  sources)

## Context

The v0.0.9 round left three gaps in the core:
* **Add to Playlist… on a source's album or playlist card.**
  * `AddToPlaylist` takes explicit tracks, and the apps cannot list a source
    container's songs.
  * So macOS, Linux and Android could not offer it there.
  * Windows paged through `Browse` in app code, which is business logic in
    the UI.
* **Which sources a search asks.**
  * The rule (ADR-0027 §3) lived only inside the search.
  * Windows copied it into `SourcesState.Ready` to know which sources get a
    "Searching…" section.
* **NetEase Cloud Music** was left out of Add a Source "until it can search".
  Its official plugin can search since v0.0.9 (ADR-0027 §5).

The coordinator also found a fourth gap: the queue's entries carry no link,
so queue rows can't offer Open in {Service}.

## Decision

1. **`Command::AddCollectionToPlaylist { id, collection }`** appends a
   collection's songs to playlist `id`, in the collection's natural order.
   * **A library collection** (album, artist, playlist, favourites, every
     song, a track list) adds the songs `AddToPlaylist` would get from the
     app (`collection_tracks`).
   * **A source's collection** (`Collection::Source`) is fetched through
     its plugin off the actor, as `PlayCollection` and `EnqueueCollection`
     fetch theirs (`Then::AddToPlaylist`):
     * every page, under that fetch's caps and timeouts;
     * the playable songs only, in order.
   * **A remote source's collection** (ADR-0018) is refused before anything
     is fetched: "Spotify plays on your own devices; its albums and
     playlists cannot be added to a playlist".
   * **A missing playlist** is refused before anything is fetched, with the
     error `AddToPlaylist` gives.
   * **Success** shows through the existing library events
     (`LibraryChanged`).
   * **Failure** is the command's error, in plain words:
     * "nothing to add", or with the service's reason, "nothing to add:
       Needs a subscription or a purchase";
     * "library: no playlist with id 5";
     * the service's own reason, for example "not found".
2. **`PluginSummary::searchable`** is true when a search of everything asks
   the source: it is switched on, allowed (official, or community while
   allowed), has `search`, and is signed in when it needs a sign-in.
   * One predicate, `sources::convert::searchable` (built on `ready`),
     fills the field and chooses the sources the search asks.
   * `SourceLibrary` uses `ready` too, so the rule exists once.
   * The apps show a "Searching…" section for each searchable source,
     instead of keeping their own copy of the rule.
3. **The queue's entries carry their link.**
   * The Queue slice's `QueueItem` (and `queue_window`) gains `link`. The
     core fills it from the plugin's link templates, as for
     `TrackRow::link`.
   * It is `None` for library songs and files, and when the plugin is gone
     or has no template for songs.
   * Links come from templates, not storage. The queue keeps storing
     `jf_session::QueueItem`, and `SourceTrack` gains nothing.
4. **NetEase Cloud Music in Add a Source.**
   * `jf_plugin_model::presets` lists it after Spotify: id `netease`,
     plugin `org.jellyfesh.netease`, no address.
   * Like every preset, it shows only while its official plugin is
     installed.

## Consequences

* **FFI contract change:**
  * `Command::AddCollectionToPlaylist`;
  * `PluginSummary.searchable` (UniFFI default `false`, C#
    `Searchable = false`);
  * `QueueItem.link` (UniFFI default `None`, C# `Link = null`);
  * the JSON golden.
  * Apps that build these records still compile. A new `Command` case
    breaks only exhaustive switches over `Command`.
* **Apps:**
  * Offer Add to Playlist… on album, artist and playlist cards, and hide it
    for remote sources.
  * Windows drops its Browse paging and its copy of the search rule.
  * Every app offers Open in {Service} on queue rows with a link, and needs
    a picture and description for `netease` ("Your NetEase Cloud Music
    account").
* Jellyfesh Web lists NetEase from the same presets.

## Tests

* **Library collections.** A playlist's songs and every song join a
  playlist in order. An empty collection and a missing playlist fail in
  words and change nothing.
* **Source collections** (mock catalogue over three pages of two):
  * The album's playable songs are added with their links. A locked song
    and a folder are left out.
  * An all-locked album, a missing playlist (nothing asked) and an album
    the service can't list fail with the texts above.
  * A remote source's collection is refused.
* **`searchable`:**
  * false while a community plugin waits for its disclosure, while it waits
    for a sign-in, and once community plugins are off;
  * true once it is signed in, and for a source without sign-in;
  * false for a source without `search`.
* **Queue links:** the slice and `queue_window` carry a queued source
  song's link. Library songs, files and plugins without a template carry
  none (unit test).
* **Presets:** `netease` is listed and asks for no address.
* **FFI:** both directions, JSON round trips, the golden and the C# JSON
  contract tests.
