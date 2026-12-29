# Busy sources in the apps (v0.1.2)

For whoever works on one of the apps: what the core says while a source's long list
waits for a busy service, when an app shows what and where, its words in four
languages, and the calls. Why it is so:
[ADR-0053](adr/0053-long-lists-and-rate-limits.md).

A service that is asked too often says so. Until v0.1.1 one such answer ended a long
list, and the apps showed an alert titled "Playback Problem" while the music played.
Now the core waits, asks again by itself, and the songs that came play meanwhile. The
rules, the waits and the counting are the core's. An app shows what
`CollectionLoadingUpdate` says in the notice it has for "Loading Songs…", and has one
new button there.

## What the core says

`Event::CollectionLoading(CollectionLoadingUpdate)` has one new field, `notice`. It is
`None`/`nil`/`null` most of the time.

| `CollectionLoadingUpdate` | |
|---|---|
| `request` | the command that loads the list, as `CancelCollectionLoading` takes it. New: also a plain Play, Play Next and Play Last, Add to Playlist…, Save as Playlist…, Download and AI Sorting of a source's list, but only once it is kept waiting |
| `loaded` | songs loaded so far; 0 while nothing came yet |
| `total` | how many the list has, when the source says; show at most `limit` |
| `limit` | 5,000 for a Shuffle, 10,000 for the others |
| `done` | the list is in, or loading it stopped |
| `capped` | as before: "Shuffling the first {n} songs." |
| `notice` | why the list is not whole yet (below) |

| `ListNotice` | |
|---|---|
| `Busy { service }` | the service says that it is asked too often |
| `Unreachable { service }` | the service cannot be reached |
| `Failed { service, error }` | something that waiting does not mend, in the source's words (English), such as "you need to log in" |

`service` is the source's name as the person knows it.

What an app no longer gets for a list is `Event::Error`: "Only part of the list could be
loaded from …" is gone. `Event::Error` keeps its title "Playback Problem", for what
stops the music.

## When to show what, and where

All of it goes into **the notice that says "Loading Songs…" today**, in its place at
the window's top (Android and Linux: at the bottom). Never a dialog, never an alert,
and never one of the messages for errors. It takes no focus; a screen reader hears it
politely, once per change of its words, not at every count.

| | The update | The notice |
|---|---|---|
| 1 | `done` false, no `notice` | as today: the count and **Cancel** |
| 2 | `done` false, `Busy` or `Unreachable` | the count and **Cancel**, and under the count the line for it. With `loaded` 0 only that line |
| 3 | `done` true, no `notice` | it goes, as today |
| 4 | `done` true with a `notice` | "{loaded} of {total} songs are in the queue.", the line for it, the button **Load the Rest**, and a small close button. No Cancel and no spinner |

* **State 4 closes by itself** after 10 seconds, not while the pointer or the focus is
  on it. Closing it changes nothing: after `Busy` and `Unreachable` the core asks for
  the rest with the next song, quietly.
* **State 4 may come first**: a list that fails on its second page was never shown to
  be loading. So "hide on `done`" is for updates without a `notice` only.
* **Load the Rest** sends `Refresh { page: Songs }`. Any Refresh goes on with a list
  that was left; this one asks for nothing else. The core answers at once with state 1
  for the same `request`, then goes on through this table. When a song has just started
  and the core is asking by itself, state 1 comes only if that did not help; if it did,
  the songs simply join the queue. Its `Refreshed` event needs no handling.
* **Cancel** works as before, for every list: the songs that came stay.
* An update for another `request` replaces the one shown. A `done` for a request that
  is not shown changes nothing, unless it has a `notice`.

**Nothing else changes in the apps**, but is good to know:

* A song whose service is busy is not skipped any more. `Event::Buffering` stays on for
  up to a minute; then the next song from elsewhere plays, or the music stops with
  `Event::Error` ("… did not start. {Service} is busy. Try again in a minute.").
* A source's page, its lists and Discover ask again for seven seconds, then their
  `error` says "{Service} is busy. Try again in a minute." Show it with **Try Again**
  as any error of a page.
* `CommandFailed` says the same when nothing of a list to play came within a minute, or,
  for Play Last, a download, a playlist or AI Sorting, not all of it: nothing is done with
  a part of a list there.
* Lyrics may come up to a minute after the song has started. Until then the lyrics slice
  has the last song's (its `uid` is another): don't say that a song has none before the
  slice has its `uid`.

## The words

New texts. `{loaded}`, `{total}` and `{service}` as above; the counts in the person's
language. The first line of states 1 and 2 is the one there already ("Loading Songs…
{loaded} of {total}").

| | English | 日本語 | 简体中文 | 繁體中文 |
|---|---|---|---|---|
| State 2, `Busy` | {service} is busy. The rest will load by itself. | {service} が混み合っています。続きは自動で読み込みます。 | {service} 当前繁忙，Jellyfesh 会自动继续加载。 | {service} 目前忙碌，Jellyfesh 會自動繼續載入。 |
| State 2, `Unreachable` | {service} can’t be reached. The rest will load by itself. | {service} に接続できません。続きは自動で読み込みます。 | 无法连接到 {service}，Jellyfesh 会自动继续加载。 | 無法連線到 {service}，Jellyfesh 會自動繼續載入。 |
| State 4, first line | {loaded} of {total} songs are in the queue. | {total} 曲中 {loaded} 曲がキューにあります。 | {total} 首歌曲中的 {loaded} 首已加入播放队列。 | {total} 首歌曲中的 {loaded} 首已加入播放佇列。 |
| The same without `total` | {loaded} songs are in the queue. (1: “1 song is in the queue.”) | {loaded} 曲がキューにあります。 | {loaded} 首歌曲已加入播放队列。 | {loaded} 首歌曲已加入播放佇列。 |
| State 4, `Busy` and `Unreachable` | The rest will load when the next song starts. | 残りは、次の曲が始まるときに読み込みます。 | 下一首开始播放时会加载其余歌曲。 | 下一首開始播放時會載入其餘歌曲。 |
| State 4, `Failed` (nothing to translate) | {service}: {error} | {service}: {error} | {service}: {error} | {service}: {error} |
| State 4, button | Load the Rest | 残りを読み込む | 加载其余歌曲 | 載入其餘歌曲 |

The close button has the words the app's other close buttons have.

## The calls

**Rust** (Linux; `jf_core`):

```rust
match (&loading.notice, loading.done) {
    (None, _) => {}                                        // as today
    (Some(ListNotice::Busy { service }), false) => {}      // state 2
    (Some(ListNotice::Unreachable { service }), false) => {}
    (Some(ListNotice::Failed { service, error }), _) => {} // state 4: only ever with `done`
    (Some(_), true) => {}                                  // state 4
}
core.send(Command::Refresh { page: RefreshPage::Songs });  // Load the Rest
core.send(Command::CancelCollectionLoading { request: loading.request });
```

**Swift** (`JellyfeshFFI`): `CollectionLoadingUpdate.notice: ListNotice?` (`.busy(service:)`,
`.unreachable(service:)`, `.failed(service:error:)`), nil by default in the initialiser;
`.refresh(page: .songs)`.

**C#** (`Jellyfesh.Ffi`): `CollectionLoadingUpdate.Notice` (`ListNotice.Busy(Service)`,
`.Unreachable(Service)`, `.Failed(Service, Error)`), null by default;
`new Command.Refresh(new RefreshPage.Songs())`.

**Kotlin** (`org.jellyfesh.ffi`): `CollectionLoadingUpdate.notice: ListNotice?` (`ListNotice.Busy`,
`.Unreachable`, `.Failed`), null by default; `Command.Refresh(RefreshPage.Songs)`.

**The web** gathers by itself (`lib/gather.ts`, with the core's waits):

```ts
const gathered = await gatherAll(app.jf, pages, albumPages, shuffle, (items, error) => {
  // Pages that came after the songs that play already. `error` comes with the last call, when the
  // list ends early.
});
// gathered.more: the rest is on its way (only with the function above)
```

* A gathering's `run` (`gathering.begin()`) may have `waiting(hold: 'Busy' | 'Unreachable')`:
  what the list waits for, until the next `progress`. That is state 2.
* `app.core.extend_arriving(JSON.stringify(entries))` puts songs that came late into the
  queue, shuffled in with shuffle on, and returns their uids as `append` does.
* There is no next song that asks for the rest: with an `error`, state 4 without the line
  "The rest will load …" and without the button.

## What each app touches

Tests in the last column hold the words and the states.

| | The model and its mapping | The notice | The words | Tests |
|---|---|---|---|---|
| **Windows** (`platforms/windows/`) | `src/Jellyfesh.Shared/Core/Refresh.cs`, `src/Jellyfesh.Interop/FfiMapping.cs` (`F.Event.CollectionLoading`) | `src/Jellyfesh.Shared/ViewModels/GatheringViewModel.cs`; `src/Jellyfesh.App/MainWindow.xaml.cs` (`ShowGathering`), `src/Jellyfesh.App/Views/NoticePanel.xaml` and `.xaml.cs` | `src/Jellyfesh.App/Strings/*/Resources.resw`, beside `Gather_Loading` | `tests/Jellyfesh.Shared.Tests/RefreshTests.cs`, `FfiMappingTests.cs` |
| **macOS** (`platforms/macos/`) | `Jellyfesh/Sources/CoreClient/CoreModels.swift` (`CollectionLoadingProgress`), `FFIConversions.swift` | `Jellyfesh/Sources/Stores/RefreshStore.swift` (`GatheringStore`, `GatheringText`), `Views/Common/RefreshViews.swift` (`GatheringNotice`), `Views/Common/ToastOverlay.swift` | `Jellyfesh/Resources/Localizable.xcstrings` | `Tests/`, as `V011Tests.swift` does |
| **Linux** (`platforms/linux/`) | none: it reads `jf_core`'s types | `src/logic/refresh.rs` (`Gathering`), `src/ui/gathering.rs` | `po/` | `src/logic/refresh.rs` |
| **Android** (`platforms/android/`) | `logic/…/logic/core/ModelRefresh.kt`, `app/src/ffi/…/FfiMappingV11.kt` | `logic/…/logic/library/Refresh.kt` (`GatherNotice`), `app/…/ui/components/Gathering.kt`, `Overlays.kt` (`showProgress`) | `app/src/main/res/values*/strings.xml`, beside `gather_loading` | `logic/…/logic/library/RefreshTest.kt` |
| **Web** (`platforms/web/`) | `lib/items.ts` (`playWhole`: the fifth argument of `gatherAll`), `lib/state/player.svelte.ts` (songs that come late) | `lib/state/gathering.svelte.ts` (`waiting`, state 4), `App.svelte` | `lib/i18n/*.json` | `tests/unit/`; `gather.test.ts` has the waiting itself |

The web has two more places, for words and rules the core has changed:

* `lib/plugins/convert.ts`, `pluginErrorText`: `RateLimited` reads "the service is busy; try
  again in a minute".
* `lib/plugins/imports.ts`, twice: a request that waits for the plugin's own rate (`max_rps`)
  fails with `timeout`, not `rate-limited`, when the wait passes the call's deadline: the
  service was not asked, so it is not busy.

## Tests

* **Stand-ins for the notice**: `tests/contract/ffi-types.json` has updates with each `notice`
  (requests 36 to 38: `Busy` with 340 of 1,200, `Unreachable` with nothing yet, `Failed` with
  `done`). In a view model's test send them one after another; for a picture, one each.
* **What to hold**: state 2 keeps Cancel, and Cancel sends the update's `request`; state 4
  shows although nothing was shown before, and sends `Refresh { page: Songs }` once; it goes by
  itself; a `done` without a `notice` hides; nothing of this reaches the messages titled
  "Playback Problem"; the words are there in four languages.
* **The whole way**: `core/jf-core/tests/busy/mod.rs` has a source that answers HTTP 429 for a
  while, and a clock that the test moves (`Waits::manual()`), so that nothing waits.
* The rules themselves are tested there, in `core/jf-plugin-model/src/patience.rs`, and for the
  web in `core/jf-web/tests/gather.rs` and `platforms/web/tests/unit/gather.test.ts`.
