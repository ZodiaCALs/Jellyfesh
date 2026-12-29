# ADR-0053: Long lists and busy services: fewer requests, waits instead of errors, and lists that go on loading behind the music

* Status: **Accepted** (the owner's v0.1.2 "optimize the netease experience" request)
* Date: 2026-12-29
* Amends: ADR-0044 §3 (a page that fails part way no longer ends the list),
  ADR-0004 (the sandbox's CPU and request limits), ADR-0037 (a search waits
  300 ms for the next key, not 100); [`../ui.md`](../ui.md) (the notice of a
  list that loads), [`../core-api.md`](../core-api.md) ("Whole lists"),
  [`../ffi.md`](../ffi.md)

## Context

For v0.1.2 the owner asked to "optimize the netease experience", with a
picture of the Windows app: an alert titled "Playback Problem" that says "Only
part of the list could be loaded from NetEase Cloud Music (Unofficial): the
service asked to slow down". The music had started; the alert was about the
rest of a long playlist.

Three things came together there:

1. The plugins asked NetEase for the same things again and again, 200 songs or
   fewer at a time. NetEase counts requests, and answers "too frequent" after
   too many.
2. One such answer ended the list, at once and for good. For a song it was
   worse: the song was skipped, the next one asked for at once, and so on
   through the whole queue, one error a song.
3. The app had one kind of error for things that happen while music plays, and
   shows it as an alert with the title "Playback Problem".

### Facts checked in December 2026

Read in public clients' documentation and sources, for the protocol only (no
code was taken); music.163.com and the open platform cannot be reached from
where this was written.

* `/v3/song/detail` gives at most 1,000 songs at once (the community's API
  documentation; go-musicfox asks for 500). `/v6/playlist/detail` always has
  the ids of all songs (`trackIds`); the web player asks it for 1,000 songs
  (`n`), and it gives them with what the account may do with each
  (`privileges`) when someone is signed in, ten otherwise.
* `/song/like/get` gives the liked ids in no order. The order they were liked
  in is that of the playlist with `specialType` 5.
* `/user/playlist` has `trackUpdateTime` for each playlist: when its songs
  last changed.
* The songs of an album, of the daily picks and of a search carry their
  `privilege`.
* The best-known server for this interface keeps every answer for two
  minutes, "because without it NetEase answers too frequent".
* NetEase says "too frequent" as code 405, 406 or -447 in an ordinary answer,
  or as HTTP 429 or 503. The open platform's codes are -444, -446 and -447.
* `Retry-After` (RFC 9110) is a number of seconds or a date.
* A plugin's own error for "too frequent" (`rate-limited`) has no room for a
  time, and a plugin call may take 200 ms of CPU. Reading an answer with a
  thousand songs (2 MB of JSON) took 32 to 37 ms on the machine this was
  written on, and a slow phone is up to ten times slower.

## Decision

### 1. Ask for little *(the NetEase plugins)*

* Songs in the largest batches the service's own clients use: a playlist with
  its first thousand, the rest a thousand at a time. Where NetEase gives
  fewer, or refuses, a page asks for its own songs only.
* Nothing twice: what NetEase answered stays in the plugin's memory. A
  playlist stays until the account's playlists say that its songs changed, ten
  minutes at most; the account's own lists two minutes; Discover half an
  hour; songs, their rights and lyrics an hour. Nothing of it is written to
  disk. Signing in or out forgets it all.
* No call for what an answer already holds, and none that the service's own
  clients would not make.

The requests that everyday use makes, counted against the mock services
(`tests/requests` of both plugins holds every number; a change that raises one
has to say why):

| With a playlist and liked songs of 1,000 songs | Unofficial before | now | Official before | now |
| --- | ---: | ---: | ---: | ---: |
| Open the playlist | 3 | 1 | 2 | 2 |
| Scroll to its end | 9 | 0 | 9 | 9 |
| Then play or shuffle it | 5 | 0 | 10 | 0 |
| Play or shuffle it without opening it | 6 | 1 | 10 | 10 |
| Liked songs, listed whole | 11 | 2 | 20 | 11 |
| Then play them | 6 | 0 | 20 | 0 |
| Favourites and Playlists | 5 | 4 | 4 | 4 |
| The same pages again | 5 | 0 | 4 | 0 |
| Discover and For You, after those pages | 8 | 4 | 5 | 1 |
| The same pages again | 6 | 0 | 5 | 0 |
| A search (each of the four kinds) | 4 | 4 | 4 | 4 |
| Open an album, then play it | 5 | 1 | 2 | 1 |
| Open an artist, then play it (two albums; the open platform: its popular songs) | 7 | 4 | 2 | 1 |
| Three songs in a row, one of them again: streams and lyrics | 6 | 4 | 6 | 5 |
| Lyrics and cover for a song from another source, twice | 6 | 2 | n/a | n/a |
| Signing in, with three checks of the code | 6 | 6 | 5 | 5 |

The open platform's own client reads a hundred songs at a time, so the
official plugin still makes ten requests for a thousand. The stream saved in
"three songs in a row" is the core's doing: it keeps a stream's address for the
song, not for its place in the queue, while the address is good (the open
platform does not say how long that is, so its songs are asked for each time).
Songs passed over with Next are not asked for any more, and only the next
song's address is fetched ahead.

### 2. A plugin's own pace is no error *(plugin host)*

* A request that waits for its turn (`max_rps`) no longer uses up the call's
  time, up to ten seconds a call; a call that needs more gets a timeout. The
  host never says that the service is busy: it was not asked.
* Both NetEase plugins now send at most **three** requests a second, three at
  once. A page is one or two requests, so nothing a person waits for is
  slower; five a second let a list or a search spend in a moment what the
  service allows in a minute.
* Calls that someone waits for go before the ones made in the background
  (`PluginHost::in_background`): the rest of a list, the next song's address, a
  download. A plugin runs one call at a time, and a call that has begun is not
  interrupted.
* `Retry-After` of a 429 or 503 is noted beside the plugin's answer
  (`PluginHost::retry_after`), as seconds; a date is not read.
* A call's CPU grows by 100 ms for every MiB it receives, up to the limit of
  64 MiB a call: reading a long list takes CPU in step with its size.
* `PluginHost::refresh` starts a plugin anew. Refresh in the app does so, so
  that nothing a plugin keeps in its memory makes it stale.

### 3. Waits instead of errors *(core, `jf_plugin_model::patience`)*

A source that is busy (`rate-limited`) or out of reach (`network`) is asked for
the same thing again after 2, 5, 15 and 30 seconds, and for the rest of a list
whose songs play after 1, 2 and 5 minutes more; each wait is up to a fifth
longer by chance. The service's `Retry-After` counts when it is longer, and
nothing is asked again when it is longer than the patience lasts. Every other
error stands as before. A call that broke the plugin's limits is never made
again by itself: three in a row turn the plugin off.

How long depends on what waits:

| What | Asked again for | Then |
| --- | --- | --- |
| The rest of a list whose songs play | about nine minutes | kept; asked for with the next song, on Refresh, or when the network is back |
| The first songs of a list; Play Last, a playlist to save, AI Sorting | about a minute | the command fails: "{Service} is busy. Try again in a minute." |
| A song that is to play, and its next address | about a minute, for a busy service only | the next entry from elsewhere plays, else the music stops and says why; Play asks again |
| A page, a source's lists, its shelves | seven seconds | the page says why; **Try Again** or Refresh |
| Lyrics | about a minute, while the song plays | none are shown |
| A download | about nine minutes | it fails |
| A search | not at all: the source's other kinds are dropped | its section says why |

A song does not wait for a service that cannot be *reached*: offline, a song
from the device may come next.

After a busy spell the pages of a list come a second apart.

### 4. Lists go on loading behind the music *(core)*

* **Play** starts with the page that holds the chosen song, as before. The rest
  joins the queue whenever it comes; playback is never touched by it.
* **Shuffle** still has the whole list first (ADR-0044). When its source keeps
  it waiting for more than three seconds, the songs that came play, shuffled,
  and the others are shuffled in as they come.
* What is left when the patience ends is kept with the queue: the place in the
  list, not only the fact that it ended. The next song, or the network coming
  back, asks for it once and quietly; when that works, the list goes on to its
  end. **Load the Rest** in the notice (any Refresh does the same) asks at once,
  says how it goes, and waits a minute.
* A list whose page broke the plugin's limits goes on only when the person says
  so.
* Cancel, and anything that replaces the queue, stops it at once. A list whose
  first page comes after something else plays no longer replaces that.

### 5. The person hears of it where the loading is shown *(core, FFI)*

`CollectionLoadingUpdate` has one new field, `notice: Option<ListNotice>`:
`Busy { service }`, `Unreachable { service }` or `Failed { service, error }`.
While the list loads it says what the list waits for; with `done`, why the list
is not whole. A list that plays from its first page says how far it is only once
it was kept waiting. None of this is an `Event::Error` any more, so no app shows
it as "Playback Problem"; errors that stop the music keep that title.

While it loads: "Loading Songs… {loaded} of {total}" as before, and under it
"{service} is busy. Jellyfesh goes on by itself." or "{service} can't be
reached. Jellyfesh goes on by itself." When it ended early: "{loaded} of {total}
songs are in the queue." and "Jellyfesh asks {service} for the rest with the
next song.", with **Load the Rest**. That one goes away by itself. No words name a
code. [`../busy-sources.md`](../busy-sources.md) has them in four languages, with
what each app shows and the calls.

### 6. Jellyfesh Web

`gather.ts` waits by the same rules, through jf-web's `Patience`. It has no
`Retry-After`: a browser shows that header to no page of another site unless
the server allows it. The web's list is not kept for the next song.

## Consequences

* A long list from a busy service takes longer and arrives whole, without a
  word that sounds like a fault. A long list from a service that is not busy
  is one request for each thousand songs.
* Something changed in NetEase's own app shows a little later: after two
  minutes for the account's lists, ten for a list's songs, at once with
  Refresh.
* Every source gains the waits, also one that says HTTP 429 through the plugin
  SDK's `error_for_status`. Plugins must not wait by themselves
  (docs/plugins/authoring.md).
* The unofficial plugin keeps up to 6,000 songs in its memory, the official one
  70 pages of a hundred: more than the 5,000 a Shuffle gathers.
* Not done: the host reads answers uncompressed, though a thousand songs are 2
  to 3 MB as text and a tenth of that as gzip. That needs the interface's
  promise about `accept-encoding` to change, and is worth it for phones.
* **Not tested against the live services.** The numbers are the mocks'. How
  often NetEase says "too frequent" at three requests a second is not known.
