# The FFI layer (v0.2.0)

How the macOS (Swift), Android (Kotlin) and Windows (C#) shells reach
`jf-core`: one crate, `core/jf-ffi`, exposes the core API of
[`core-api.md`](core-api.md) to all three. Decision record:
[ADR-0002](adr/0002-ffi-bindings.md); what changed against it is at the end.

* **Swift and Kotlin:** UniFFI 0.32.2 (proc-macro, library mode, namespace
  `jellyfesh`), generated from the built library.
* **C#:** a C ABI in jf-ffi that exchanges the same types as UTF-8 JSON, and a
  hand-written C# library, `Jellyfesh.Ffi`, with the same API names.

Both sides wrap the same Rust object (`JellyfeshCore`) and the same mirror
types (`core/jf-ffi/src/types.rs`), so the three bindings cannot drift apart
in behaviour; contract files in `tests/contract/` keep their shapes and the
ported drawing helpers in step.

## Build and generate

```bash
cargo xtask bindings                      # all three; or --lang swift|kotlin|csharp
cargo xtask bindings --release            # release build of the native library
cargo xtask tokens --target all           # Rust module + Swift, Kotlin and C# tokens
cargo xtask tokens --target kotlin        # one platform (swift|kotlin|csharp|rust)
```

`bindings` builds `jf-ffi` for the host (`libjf_ffi.so`, `libjf_ffi.dylib` or
`jf_ffi.dll` in `target/<profile>/`) and writes:

| Shell | Folder (git-ignored) | Files |
| --- | --- | --- |
| macOS | `platforms/macos/Generated/` | `JellyfeshFFI.swift`, `JellyfeshFFIFFI.h`, `JellyfeshFFIFFI.modulemap`, `Tokens.swift` |
| Android | `platforms/android/core-bindings/src/main/kotlin/` | `org/jellyfesh/ffi/jellyfesh.kt`, `org/jellyfesh/ffi/AndroidContext.kt`, `org/jellyfesh/tokens/Tokens.kt` |
| Windows | `platforms/windows/Generated/` | `Jellyfesh.Ffi/` (the C# project), `native/<library>`, `Tokens.cs` |

UniFFI runs through `jf-ffi-bindgen` (`core/jf-ffi/bindgen`), the documented
`uniffi-bindgen` binary built from the crates.io `uniffi` release the
scaffolding uses, with `--no-format` so the output does not depend on ktlint
or swiftformat. Library mode reads `core/jf-ffi/uniffi.toml` (Kotlin package,
Swift module). Never edit generated files; regenerate them.

`jf-ffi` is a `cdylib` (Android, Windows, desktop tests), a `staticlib` (the
XCFramework for macOS and iOS) and an `rlib` (Rust tests). Building it for a
device target needs that target's Rust standard library and a C toolchain:
the core compiles libopus with CMake (`opusic-sys`), SQLite and ring with
`cc`; Android needs the NDK (for example through `cargo-ndk`, from crates.io).
Packaging (XCFramework, AAR with `jniLibs/`, MSIX) is not part of xtask yet.

Since v0.0.7 `jf-ffi` also builds whisper.cpp for AI Lyrics on this device
(`core/jf-speech`, feature `whisper`) on every target except Windows on Arm
(`aarch64-pc-windows-msvc`), and hands its recogniser to the core
(`Config::speech`). That needs CMake and libclang (bindgen) on the build
machine; on Windows the static C runtime flags of `.cargo/config.toml` and
CI's `CMAKE_*` variables apply. On Android whisper.cpp links the NDK's
`libc++_shared.so`, which the app packages next to `libjf_ffi.so`. Without
whisper (Windows on Arm), AI Lyrics offers its online mode only: the
on-device `need` is `Unavailable`.

From v0.1.0 Jellyfesh Pro takes codes (ADR-0032; `core-api.md`, "Jellyfesh
Pro"): `Command::EnterCode { code }`, `RemoveCode` and `CheckCode` replace
`ActivateLicence` and `RemoveLicence`; `ProSnapshot` has `codes`, `code`
(`ProCodeStatus { suffix, state: CodeState, checked_at_ms, until_ms, problem:
CodeProblem, check_at_launch }`), `entering` and `code_error` (`CodeError`)
where it had `licence_keys` and `licence_error`; and `ProSource::Code {
suffix }` replaces `Licence`. The core keeps the code through the app's
`SecretStore` (account `jellyfesh/~pro-code`); with the store locked, checks
go on, since they need only the hash the core keeps in its data folder. The
list's address and public keys are built into the core (`JF_PRO_CODES_URL`,
`JF_LICENCE_PUBLIC_KEYS`), not passed in `CoreConfig`. The C# mirror and
`tests/contract/ffi-types.json` follow.

Also from v0.1.0, Radio (ADR-0035; `core-api.md`, "Radio"): `Command::StartRadio`
and `StopRadio`; `Snapshot::radio` and `Event::Radio { snapshot }`, both a
`RadioSnapshot { version, on, seeds, finding }`. A `SongGroup` of AI Sorting
may have the key `not-sorted` (songs whose source keeps them out of AI), its
`name` the sources' names. The C# mirror (`RadioSnapshot? Radio = null` in
`Snapshot`, `Command.StartRadio`, `Command.StopRadio`, `Event.Radio`) and
`tests/contract/ffi-types.json` follow; the apps' mirrors give `radio` a
default (off), so stand-ins that build a snapshot need no change.

From v0.1.1, the Download sheet (ADR-0041; `core-api.md`, "Downloads"):
`Command::Download { target, choices }`, where `choices: Option<DownloadChoices>`
defaults to `None` (Swift `nil`, Kotlin `null`, C# `Choices = null`, and JSON
without the field), which downloads with Settings › Downloads as before.
`DownloadChoices { folder, quality, add_missing_tags, tags, save_lrc_files,
save_cover_image, use_next_time, dont_ask_again }` is one download's folder
(`None` keeps the settings'), quality and what to include, and whether the
choices also become the settings. `DownloadSettings` gains `ask_each_time`
(on by default, and for settings saved without it). The C# mirror
(`DownloadChoices`, null `Tags` all on; `DownloadSettings.AskEachTime = true`)
and `tests/contract/ffi-types.json` follow.

From v0.1.1, Now Playing (ADR-0038; `core-api.md`, "The look" and "Now
Playing's names"): `LookSnapshot` loses `lyrics_glow` and gains `vinyl`;
`Settings` gains `vinyl`; `NowPlaying` and `RemoteSnapshot` gain `artists`
(`Vec<ArtistLink>`, `ArtistLink { text, page: Option<ItemRef> }`) and
`album_page` (`Option<ItemRef>`). The new fields have UniFFI defaults
(`[]`, `None`, `false`), so Swift and Kotlin code that builds these records
needs no change beyond the glow; the C# mirror (`ArtistLink`,
`IReadOnlyList<ArtistLink>? Artists = null`, `ItemRef? AlbumPage = null`,
`bool Vinyl = false`) and `tests/contract/ffi-types.json` follow.

From v0.1.1, the Pro server (ADR-0043; `core-api.md`, "Jellyfesh Pro"):
`CoreConfig.device: Option<DeviceDetails { platform, os, model }>` (default
`None`, left out of JSON when `None`) describes this device for the server,
which a code signs it in with; `CodeState` gains `Expired` and `SignedOut`,
`CodeError` gains `Limit` and `Expired`; `ProCodeStatus` gains `expires_ms`
and `signed_in`, and `ProSnapshot` gains `devices_in_use` (with `Limit`) and
`signs_in` (the build has a server: Settings says what is sent). Each new
field has a default in Swift, Kotlin and C# constructors and in JSON, so
stand-ins and older readers keep working. The server's address and keys are
built into the core (`JF_PRO_SERVER_URL`, `JF_PRO_SERVER_KEYS`), not passed in
`CoreConfig`. The C# mirror and `tests/contract/ffi-types.json` follow.

From the v0.1.1 hotfix, trying looks (ADR-0046; `core-api.md`, "Trying
looks"): `Command::TrySettings { settings }`, `TryPluginSettings { id,
settings_json }`, `KeepTrial` and `UndoTrial`; `Snapshot::trial` and
`Event::Trial { snapshot }`, both a `TrialSnapshot { version, active,
changes, plugin, plugin_settings_json, needs_pro, keeping }`, with `changes`
a list of `TrialChange` (`Theme`, `Accent`, `Transparency`, `GlassStyle`,
`PanelMaterial`, `Backdrop`, `FluidMotion`, `LyricsSize`, `LyricsAlign`,
`Translation`, `Romanization`, `LyricsBar`, `Plugin`). `Snapshot::trial` has
a default (nothing tried) in JSON and in the C# mirror (`TrialSnapshot? Trial
= null`, `Command.TrySettings`, `Command.TryPluginSettings`,
`Command.KeepTrial`, `Command.UndoTrial`, `Event.Trial`, `TrialChange` as
strings); the apps' mirrors give `trial` a default too, so stand-ins that
build a snapshot need no change. `tests/contract/ffi-types.json` follows.

From v0.1.2, where the lyrics stay (ADR-0051; `lyrics-model.md`, "The current
line"): `LyricTimeline` gains `line_kinds` (`LyricLineKind`: `Words`, `Dots`,
`End`), `place_starts`, `place_lines` and `place_current`, which the ports
below read as `place`; `LyricsBar` gains `current` and `dots`.

From v0.1.2, layouts and the mini player (ADR-0047 to 0050; `core-api.md`,
"The mini player's window"): `Settings` gains `plugin_guide_seen`,
`opening_animation` (on), `navigation` (`Navigation`: `Sidebar`, `TopBar`,
`Rail`), `home_layout` (`HomeLayout`: `Shelves`, `Compact`) and
`lyrics_gradual` (on); `MiniPlayerSettings` gains `layout`
(`MiniPlayerLayout`), `shape` (`MiniPlayerShape`), `size` (`MiniPlayerSize`),
`width`, `height` and `hide_at_edge` (on); `LookSnapshot` gains `mini_window`
(`MiniWindow`); `TrialChange` gains `LyricsGradual`, `Navigation` and
`HomeLayout`. New functions, pure as `lyrics_bar` is: `mini_window_sized`,
`mini_window_dock`, `mini_window_first_place` and `mini_window_resized`
(Swift and Kotlin `miniWindowSized(window:width:height:)` and so on; C#
`JellyfeshMethods.MiniWindowSized`, `MiniWindowDock`, `MiniWindowFirstPlace`,
`MiniWindowResized`; C ABI `jf_mini_window_*` with JSON in and out). Every new
field reads with its default from JSON written before it. UniFFI gives the
bools and numbers their defaults; the enums and `mini_window` have none, so
Swift and Kotlin stand-ins that build `Settings`, `MiniPlayerSettings` or
`LookSnapshot` name them. The C# mirror's new parameters are optional
(`LookSnapshot.MiniWindow` null in a stand-in). `tests/contract/ffi-types.json`
follows.

From v0.1.2, shortcut keys (ADR-0052; `core-api.md`, "Shortcut keys"):
`LookSnapshot.shortcuts`, and the calls `shortcut_for`, `plugin_shortcuts` and
`choose_shortcut`: in Swift and Kotlin `shortcutFor(press:typing:)`,
`pluginShortcuts(plugin:settingsJson:)` and
`chooseShortcut(plugin:settingsJson:command:choice:)`, in C# `ShortcutFor`,
`PluginShortcuts` and `ChooseShortcut`, over the C ABI `jf_core_shortcut_for`
`{press, typing}`, `jf_core_plugin_shortcuts` `{plugin, settings_json}` and
`jf_core_choose_shortcut` `{plugin, settings_json, command, choice}`. Examples in
each language are in [`shortcut-keys.md`](shortcut-keys.md).

From v0.1.2, signing a device in later (ADR-0054; `core-api.md`, "Jellyfesh
Pro"): `Command::SignInDevice` and `PutOffSignIn`, and `ProSnapshot.sign_in`
(`ProSignIn { until_ms, needed, prompt, signing_in, error, devices_in_use,
code_needed }`), none by default in every language and in JSON, so stand-ins need
no change.

From v0.1.2, busy sources (ADR-0053; `core-api.md`, "Whole lists"): one field,
`CollectionLoadingUpdate.notice` (`ListNotice`: `Busy { service }`,
`Unreachable { service }`, `Failed { service, error }`), none by default.

From v0.2.0, the lyrics' menu, words one by one and movement (ADR-0056, ADR-0059; `core-api.md`, "The
lyrics' look"): `Settings` loses `lyrics_size` and gains `lyrics_scale` (1.0), `lyrics_font` (none),
`lyrics_weight` and `lyrics_colour` (none; Pro), `word_by_word`, `word_rise`, `word_grow` (on), `word_estimate` (off)
and `animations` (`Animations`: `Lively`, `Calm`, `Off`; the enum has no default in Swift and Kotlin, so stand-ins name
it); `LookSnapshot` gains `lyrics_typeface` (no default there either) and `lyrics_font_family`; `LyricTimeline` gains
`word_held`, `LyricsSnapshot` `estimated`; `TrialChange` gains `LyricsFont`, `LyricsWeight`, `LyricsColour` and
`WordByWord`. The type `LyricsSize` is gone; JSON from before, with `lyrics_size`, reads as 0.8, 1 or 1.2 in the core's own
settings. `tests/contract/movement.json` is new: what each level of Animations comes to, and the two springs.

From v0.2.0, the network and the language ([`proxy.md`](proxy.md), ADR-0055): `Settings.proxy`, `Command.SetProxyPassword`,
`proxy_address_ok`; `set_system_proxies` with the foreign trait `SystemProxies` (`proxies_for(url)`; C ABI
`jf_core_set_system_proxies`, C# `SetSystemProxies`), registered right after the core starts; and `set_language(language)` (C ABI
`jf_core_set_language`, C# `SetLanguage`), at the start and after a change, with the language in use when the setting is System.

From v0.2.0, Jellyfesh Pro accounts ([`accounts.md`](accounts.md), ADR-0057): the commands `LookForAccounts`, `SignInAccount`,
`MakeAccount`, `LeaveAccount`, `ChangeAccountPassword`, `LoadAccountDevices`, `SignOutAccountDevices`, `DeleteAccount` and
`ForgetAccountError`; `ProSource.Account { name }`; in `ProSnapshot` `accounts`, `account` (`ProAccount` with its
`AccountState`), `account_task`, `account_error`, `account_wait_ms`, `account_devices` (`AccountDevice`) and `sign_up`, all with
defaults; `CodeError.Taken`. Passwords cross as plain text and are wiped in the core.

From v0.2.0, the on-device models ([`models.md`](models.md)): the commands `ChooseSpeechModel` and `ChooseTextModel`;
`SpeechModelState` and `TextModelState` gain `kept_bytes`, `note` (`ModelNote`), `memory_bytes`, `languages`, `language`,
`recommended`, `in_use` and `next`.

From v0.2.0, long lists (`core-api.md`, "Long lists"): `library_revisions() -> LibraryRevisions { all, songs, playlists,
favorites, plays }`, `favorites_among(tracks) -> [bool]` and `forget_source_artwork(url, size_px) -> bool` (C ABI
`jf_core_library_revisions`, `jf_core_favorites_among` with `{"tracks"}`, `jf_core_forget_source_artwork` with `{"url",
"size_px"}`; C# `LibraryRevisions`, `FavoritesAmong`, `ForgetSourceArtwork`).

## Names

The shells code against these names; they follow the Rust ones.

| Rust | Swift | Kotlin | C# |
| --- | --- | --- | --- |
| crate `jf-ffi`, namespace `jellyfesh` | module `JellyfeshFFI` | package `org.jellyfesh.ffi` | namespace `Jellyfesh.Ffi` |
| `JellyfeshCore::new(config)` | `try JellyfeshCore(config:)` | `JellyfeshCore(config)` | `new JellyfeshCore(config)` |
| `JellyfeshCore::with_secret_store(config, secrets)` | `try JellyfeshCore.withSecretStore(config:secrets:)` | `JellyfeshCore.withSecretStore(config, secrets)` | `new JellyfeshCore(config, secrets)` |
| `SecretStore` (foreign trait: `get`, `set`, `delete`) | protocol `SecretStore` | interface `SecretStore` | interface `SecretStore` (C ABI callback) |
| `SecretStoreError::Unavailable { reason }` | `SecretStoreError.Unavailable(reason:)` | `SecretStoreException.Unavailable(reason)` | `SecretStoreException` (any exception) |
| `send(command) -> u64` | `send(command:) -> UInt64` | `send(command): ULong` | `Send(Command) -> ulong` |
| `snapshot()` | `snapshot()` | `snapshot()` | `Snapshot()` |
| `set_listener(Option<CoreListener>)` | `setListener(listener:)` | `setListener(listener)` | `SetListener(CoreListener?)` |
| `CoreListener::on_event(event)` | protocol `CoreListener`, `onEvent(event:)` | interface `CoreListener`, `onEvent(event)` | interface `CoreListener`, `OnEvent(Event)` |
| queries (below) | `throws` | `@Throws(CoreFfiException::class)` | throw `CoreFfiException` |
| `CoreFfiError` | `enum CoreFfiError: Error` | `sealed class CoreFfiException` | `CoreFfiException` + `CoreFfiErrorKind` |
| free functions | global functions | top-level functions | static class `JellyfeshMethods` |

**Queries** (all return `Result<_, CoreFfiError>`): `albums(offset, limit)`,
`albums_sorted(sort, descending, offset, limit)`, `artists(offset, limit)`,
`tracks(query: TrackQuery)`, `track(id)`, `album_tracks(album_id)`,
`artist_albums(artist_id)`, `search_library(text, limit) -> SearchResults`,
`tracks_for_query(text, limit)`, `recently_added(limit)`,
`recently_played(limit)`, `most_played(limit)`, `playlists()`,
`playlist(id)`, `playlist_entries(id, offset, limit)`,
`export_playlist(id, path)`, `favorites(offset, limit)`, `is_favorite(track)`,
`artwork_thumbnail(hash, size_px) -> Option<String>`,
`queue_window(offset, limit)`, `history()`, `roots()`, `stats()`,
`localized_settings_schema(plugin, language) -> Option<String>`,
`source_artwork(url, size_px) -> Option<String>` (a cached file, or `None`
and an `Event::Artwork` follows: `core-api.md`, "Covers") and
`set_store_entitlement(entitlement)` (`core-api.md`, "Jellyfesh Pro"); and
`shutdown()`. Swift and Kotlin use lowerCamelCase (`searchLibrary`,
`artworkThumbnail(hash:sizePx:)`), C# PascalCase (`SearchLibrary`).

**Free functions:** `output_devices()` (throws), `eq_presets()` (the equalizer
presets every app lists: `flat`, `bass_boost`, `vocal`, `treble`, shown as
"Flat", "Bass Boost", "Vocal", "Treble"), `monotonic_now_ns()`,
`default_data_dir()`, `default_cache_dir()`, `library_version()`,
`lyrics_bar(timeline, t_ms) -> LyricsBar` (the lyrics bar at a time; views
that draw every frame port it instead, see "Drawing-time ports"); from v0.0.8
`address_is_local(address) -> bool` (whether a server address is on the
local network by Android's definition; Android apps ask for
`ACCESS_LOCAL_NETWORK` first; `core-api.md`, "The local network"),
`audio_extensions() -> [String]` (the extensions of the audio files Jellyfesh
plays and its library scans, lowercase without the dot: what file pickers and
drag and drop accept) and
`download_preview(template) -> String` (the File Names setting's live preview,
"Album Artist/Album/01 Title.flac"), and from v0.1.0
`download_template(template) -> DownloadTemplate` (the name picker's parts,
issues, whether the template can be saved, and the preview) and
`edit_download_template(template, edit: TemplateEdit) -> String` (a part
added at the end, removed or moved; `core-api.md`, "Downloads").

**Config:** `CoreConfig { data_dir, cache_dir, output: OutputKind, buffer_ms
(200), restore_session (true), persist_session (true), watch_folders (true),
bundled_plugins ([]), distribution: Distribution, resume_on_start (true),
downloads_dir (None), device (None) }` (defaults in Swift, Kotlin and C# constructors; in
JSON `bundled_plugins`, `distribution`, `resume_on_start` and `downloads_dir`
may be left out, and `distribution` is then `Source`). `downloads_dir` is the
platform's default downloads folder, `Jellyfesh` in the person's Music folder
(Android: `Music/Jellyfesh` in shared storage); `None` lets the core work one
out (ADR-0025 §2). `resume_on_start` lets the person's Resume on Launch start
playback when the core starts: an app started without its window (Android:
a media button, or the system restarting the process) passes false, so no
audio starts before its media session exists, and sends `Play` itself when it
wants. Swift and Kotlin pass `distribution`:
`Direct` for the release page's downloads, `AppStore`, `MicrosoftStore` or
`GooglePlay` for store builds). The on-device recogniser for AI Lyrics is
built into `jf-ffi` where whisper.cpp builds and set by the core itself, on processors
that have the instructions whisper.cpp was built for (on x86: SSE 4.2, AVX, AVX2, BMI2, FMA
and F16C; elsewhere the on-device mode is unavailable rather than crashing). `bundled_plugins` lists the `.jfpkg`
files the app ships (`core-api.md`, "Online sources"). The core's other
source options keep their defaults; the secret store goes to
`with_secret_store`.

**Types.** Every type of `core-api.md` and `jf-core`'s `types.rs` is mirrored
with the same type and field names (`Command`, `Event`, `Snapshot`,
`PlaybackSnapshot`, `TrackRef`, `Collection`, `Settings`, `LyricDoc`,
`LyricTimeline`, …), with these rules:

| In jf-core | Across the FFI |
| --- | --- |
| `PathBuf` | `String` (non-UTF-8 paths are converted lossily; the library skips such files) |
| `Arc<T>` | `T` |
| `CommandId` | `u64` (the value `send` returned) |
| `usize` (counts, indices, limits) | `u32` (larger values saturate) |
| tuple variants | named fields: `TrackRef::Library { id }`, `File { path }`, `Source { track }`; `ArtworkRef::File { path }`, `Url { url }`; `LyricsSource::Sidecar { path }`, `Plugin { id }`; `ScanStatus::Progress { progress }`, `Finished { report }`, `Failed { message }` |
| `Event` tuple variants | slice events carry `snapshot` (`Playback`, `Queue`, `NowPlaying`, `Lyrics`, `Theme`, `Settings`, `Devices`, `Sources`, `Remote`, `AiLyrics`, `Look`, `Pro`, `Update`, `SourceLibrary`, `Downloads`); `Scan { status }`; `Auth`, `SearchResults`, `BrowsePage` carry `update`; `Discover`, `Details`, `Comments`, `SearchPage`, `SourceLibraryPage` carry `page`; `Artwork` carries `ready` |
| `LyricsSource::Made { plugin, engine }` | the same, named fields |
| `LyricsBar.line`, `next` (`usize`) | `u32` |
| `ScanReport.errors: Vec<(PathBuf, String)>` | `Vec<ScanError { path, message }>` |
| `SubmitLogin.fields: Vec<(String, String)>` | `HashMap<String, String>` |
| `Theme.colors: BTreeMap<String, [u8; 4]>` | `Vec<ThemeColor { name, rgba: u32 }>`, sorted by name, `rgba` = `0xRRGGBBAA` |
| `BTreeMap` (`LyricDoc.metadata`, `AuxTrack.lines`) | `HashMap` |

Language mappings: `u32`/`u64` are `UInt32`/`UInt64` (Swift), `UInt`/`ULong`
(Kotlin), `uint`/`ulong` (C#). Records are Swift structs with `var` fields,
Kotlin data classes and C# positional records. Enums without data are Swift
enums (`.playing`), Kotlin enum classes (`Status.PLAYING`) and C# enums
(`Status.Playing`). Enums with data are Swift enums with associated values
(`.playback(snapshot:)`), Kotlin sealed classes (`Event.Playback`) and C#
abstract records with one nested record per variant (`TrackRef.Library`,
`Command.PlayCollection`, `Event.Playback`), with PascalCase members.

**C# exceptions to the names**, because C# forbids a member named like its
type: `Collection.Tracks.Value`, `ArtworkRef.Url.Value`,
`ScanStatus.Progress.Value`, `Event.Buffering.Value`, `ProSource.Store.Value`,
`DownloadTarget.Track.Value` (Rust `track`);
`Event.UpdateStatus` (Rust `Event::Update`, whose name `Update` is a member of
`Event.Auth`, `SearchResults` and `BrowsePage`), `LyricsSource.Made.PluginId`
(Rust `plugin`) and `FactKey.Other.Text` (Rust `label`), whose names are
sibling records; and
`Event.CommandFailed.Message` (Rust `error`), because `Event.Error` is a member
of every `Event` record; from v0.1.1 (ADR-0044) also `Event.Refreshed.Message`
(Rust `error`), `RefreshPage.Home.WithForYou` (Rust `for_you`, the name of the
sibling record `RefreshPage.ForYou`) and `RefreshPage.Discover.SourceId` (Rust
`source`, the sibling record `RefreshPage.Source`). `Event::CollectionLoading`
carries `update` (a `CollectionLoadingUpdate`) in every language. The JSON
keeps the Rust names. In the C# tokens,
`Tokens.Accent.Accent` and `Tokens.Line.Line` are `AccentColor` and
`LineColor`.

## Behaviour

* **Listener.** One core thread (`jf-ffi-events`) calls the listener, one
  event at a time, in order. Hop to the UI thread to update views. When
  `set_listener` returns, the previous listener is no longer called (unless
  `set_listener` was called from inside its own `on_event`), so it can be
  released; with `None`/`null` the events are dropped. Never block inside
  `on_event` waiting for a thread that is calling `set_listener`, `shutdown`
  or (C#) `Dispose`: they wait for a call in progress. A listener that throws
  or panics loses that one event; the stream continues (C# reports it
  through `JellyfeshCore.ListenerFailed`). Set the listener, then read
  `snapshot()` for the state so far.
* **Shutdown.** `shutdown()` saves the session, lets plugin installs,
  uninstalls and logouts already sent finish (at most a minute), stops
  playback and the event thread, and releases the listener; no event
  arrives after it returns.
  Afterwards queries fail with `ShutDown`, `send` returns 0 and `snapshot()`
  returns the last state. Dropping the last reference (Swift `deinit`,
  Kotlin `close()`, C# `Dispose()`) shuts the core down too. A listener that
  holds the core keeps both alive: call `shutdown()` (or `close()`/`Dispose()`).
* **Errors.** `CoreFfiError` kinds: `Core` (library, session, audio or file;
  the message says which), `NotAvailable` (a feature not in this build; no
  v0.0.3 feature uses it any more), `ShutDown`, `InvalidArgument` (unreadable
  JSON over the C ABI). Command failures arrive as
  `Event::CommandFailed { id, error }` with the id `send` returned.
* **Secret store** (ADR-0015). Pass the platform keystore to
  `with_secret_store` (C#: `new JellyfeshCore(config, secrets)`): Keychain on
  macOS, Android Keystore on Android, Credential Manager on Windows. The core
  keeps the sign-in tokens, API keys and cookie-jar keys of online sources
  there under keys `jellyfesh/<plugin-id>/<account>/<name>` (ADR-0029; a
  plugin without accounts: `jellyfesh/<plugin-id>/<name>`); passwords never
  reach it.
  It calls the store from its own threads, possibly several at once, and
  reads one entry no plugin can name at start: if that call throws, sign-ins
  stay in memory for this run and `SourcesSnapshot.secret_storage` is
  `SessionOnly`. Without a store, `new` uses the system keystore the core
  reaches itself (macOS, Windows, Linux; none on Android and iOS, so pass
  one there). After `shutdown` returns the store is never called again
  (C# frees its handle with the core).
* **Time.** `monotonic_now_ns()` is the clock anchors are stamped with, in the
  same process. Draw with the ported `DisplayClock`, never by asking the core
  per frame (`core-api.md`, "Drawing time").

## Drawing-time ports

Reference ports of `LyricTimeline::cursor`, `LyricTimeline::next_change`,
`LyricTimeline::place` (v0.1.2: where the lyrics stay, pauses included),
`DisplayClock` (same behaviour as `core/jf-core/src/timing.rs`, including
`PlaybackAnchor::position_at`), `next_second_us` and `next_step_us`, on the
generated types:

| Language | Files | API |
| --- | --- | --- |
| Swift | `platforms/shared/swift/Sources/` | `timeline.cursor(t)`, `timeline.nextChange(t)`, `timeline.place(t)`, `LyricCursor`, `LyricPlace`, `DisplayClock` (struct), `anchor.positionAt(now)`, `nextSecond(_:)`, `nextStep(_:step:)`, `glassAlpha(_:transparency:)` |
| Kotlin | `platforms/shared/kotlin/src/main/kotlin/org/jellyfesh/shared/` | `timeline.cursor(t)`, `timeline.nextChange(t)`, `timeline.place(t)`, `LyricCursor`, `LyricPlace`, `DisplayClock`, `anchor.positionAt(now)`, `nextSecond`, `nextStep`, `glassAlpha` |
| C# | `platforms/shared/csharp/Jellyfesh.Shared/` (namespace `Jellyfesh.Shared`) | `timeline.Cursor(t)`, `timeline.NextChange(t)`, `timeline.Place(t)`, `LyricCursor`, `LyricPlace`, `DisplayClock`, `anchor.PositionAt(now)`, `DrawingTime.NextSecond`, `DrawingTime.NextStep`, `Glass.Alpha` |

`waitUntil` returns a `Duration` (Kotlin; Swift on macOS 13, plus
`waitUntilUs` in microseconds) or a `TimeSpan` (C#). Each port replays
`tests/contract/lyrics-cursor.json` and `tests/contract/display-clock.json`
(and, from v0.0.7, `tests/contract/lyrics-bar.json`, recorded from
`jf_core::lyrics_bar` by `core/jf-ffi/tests/drawing_contract.rs`: the lyrics
bar's line, next line, word progress and line progress at each time);
the second is recorded from the Rust `DisplayClock` itself
(`core/jf-ffi/tests/drawing_contract.rs`). Next to them, each language ports
`jf_palette::glass_alpha` (the transparency setting's glass alpha, which needs
no generated type) and replays `tests/contract/glass-alpha.json`.

## Tokens

`cargo xtask tokens --target swift|kotlin|csharp` writes the Misty tokens
from `design/tokens.json` as constants: `Tokens.swift` (`enum Tokens`),
Kotlin `org.jellyfesh.tokens.Tokens` and C# `Jellyfesh.Design.Tokens`. One
nested type per group (`type` is `TypeScale`), dimensions as density-
independent units (pt, dp, epx) from the token file's px, durations in
milliseconds (`dur0Ms`), curves as `CubicBezier`, type roles as `Typography`,
shadows and glass grades as small records. Colours are not baked (Misty
PLT-03): a colour token is a `ThemeColorKey`, the name of that colour in the
core's theme snapshot (`ThemeSnapshot.light.colors` and `.dark.colors`), which
resolves every colour from one hue at run time.

## Per-language notes

### Swift (macOS)

* Compile `JellyfeshFFI.swift` as the module `JellyfeshFFI` in **Swift 5
  language mode** (or with `@preconcurrency import`): UniFFI's Swift 6
  support is partial (ADR-0002). The C declarations are the module
  `JellyfeshFFIFFI` (`JellyfeshFFIFFI.h` and `.modulemap`, UniFFI's default
  name); link the static library or wrap both in an XCFramework.
* `CoreListener` is `AnyObject & Sendable`: implement it with a `final
  class` whose state is immutable or synchronised (or mark it
  `@unchecked Sendable`), and hop to the main actor in `onEvent`.
  `SecretStore` likewise (over the Keychain, `SecItemCopyMatching` and
  friends); throw `SecretStoreError.Unavailable(reason:)` when it cannot
  answer.
* The mirror `Collection` shadows `Swift.Collection` in files that import
  `JellyfeshFFI`; write `Swift.Collection` for the protocol.
* The ports in `platforms/shared/swift/` use `#if canImport(JellyfeshFFI)`, so
  they build in the same target as the generated file or beside it.
* **Unverified:** no Swift toolchain was available; the generated bindings,
  the ports and `Tests/DrawingContractTests.swift` have not been compiled.
  The contract files and the Kotlin and C# ports, which pass, are the
  reference.

### Kotlin (Android and JVM)

* The bindings use **JNA** (direct mapping). Android apps depend on
  `net.java.dev.jna:jna:5.19.1@aar` and ship `libjf_ffi.so` per ABI in
  `jniLibs/`; JNA loads `jf_ffi` (the system property
  `uniffi.component.jellyfesh.libraryOverride` overrides the name or path).
* **Initialise `ndk-context` before the first playback:**
  `AndroidContext.initialize(applicationContext)`, for example in
  `Application.onCreate`. The audio output (cpal's AAudio host) reads the
  Java VM and a `Context` from `ndk-context` when it opens a stream and
  panics without them; JNA loads the library without telling Rust about the
  VM. `AndroidContext` (copied next to the bindings) loads the same library
  through `System.loadLibrary` and calls the JNI function
  `Java_org_jellyfesh_ffi_AndroidContext_nativeInitialize`, which stores the
  VM and a global reference to the context once. The JVM tests run this path.
* The generated file uses the JVM cleaner variant (`java.lang.ref.Cleaner`,
  falling back to JNA's cleaner), which works on Android too; objects are
  `AutoCloseable` (`close()` frees the Rust side).
* JNA attaches the core's event thread to the VM afresh for each callback,
  so `Thread.currentThread()` differs between calls; post to the main
  thread (`Handler`, coroutines) rather than relying on thread identity.
* Unsigned types are Kotlin's (`UInt`, `ULong`); `CoreFfiException` subclasses
  are `Core`, `NotAvailable`, `ShutDown`, `InvalidArgument`.
* Implement `SecretStore` over the Android Keystore (for example values
  encrypted with a Keystore key in the app's private storage) and throw
  `SecretStoreException.Unavailable(reason)` when it cannot answer; Android
  has no keystore the core reaches itself, so without one sign-ins last
  only while the app runs.
* Importing `org.jellyfesh.ffi.Collection` shadows
  `kotlin.collections.Collection` in that file.

### C# (Windows)

* `Jellyfesh.Ffi` (net10.0) calls the C ABI with `LibraryImport` (explicit
  cdecl), receives events through an `[UnmanagedCallersOnly]` callback whose
  exceptions never cross into Rust, and (de)serialises with System.Text.Json
  source generation (`JellyfeshJsonContext`, public; snake_case names, enum
  tags written first). `IsAotCompatible` turns on the trimming and NativeAOT
  analyzers, and the library builds with them as errors. A `SafeHandle` owns
  the core and frees the listener's GC handle only after the core has stopped
  calling it.
* **NativeAOT is spike S8** (ADR-0002): publish the WinUI 3 app with
  NativeAOT on Windows, run the listener callback under it, push 10 000
  events/s without leaks and check cold start. Nothing here has been
  published with NativeAOT yet.
* The app references `Generated/Jellyfesh.Ffi/Jellyfesh.Ffi.csproj`; the
  native library in `Generated/native/` is copied to the app's output by
  that project. The ports: compile `platforms/shared/csharp/Jellyfesh.Shared/*.cs`
  into the app, or reference `Jellyfesh.Shared.csproj` with `JfFfiProject`
  pointing at the generated `Jellyfesh.Ffi.csproj`.
* Records compare lists by reference (C# record semantics): compare JSON or
  elements when testing equality of snapshots.
* The listener interface is `CoreListener` (the shared name, without an `I`);
  `DelegateListener` wraps a lambda. The secret store interface is
  `SecretStore` likewise; whatever it throws becomes a failed call, and
  `CoreConfig.BundledPlugins` is left out of the JSON when null.

### Players the apps provide

`ExternalPlayer` is a foreign trait (like `SecretStore`): the macOS app
implements it over MusicKit and passes it to
`JellyfeshCore.registerExternalPlayer(id:name:player:)`. The core calls it on
a remote session's own thread and each call may block until the player
answers, so a Swift implementation may wait for its `async` MusicKit calls
there; it must never call back into the core synchronously from inside a
call. Throw `ExternalPlayerError.Failed(reason:)` with a sentence the person
can read. The C ABI has no external players (the Windows app has none).

## The C ABI (`core/jf-ffi/src/c_api.rs`)

```c
typedef struct JellyfeshCore JellyfeshCore;                  /* opaque */
typedef void (*JfEventCallback)(void *user_data, const char *event_json);

JellyfeshCore *jf_core_new(const char *config_json, char **error_json);  /* NULL on failure */
typedef void (*JfSecretReply)(void *reply_context, const char *reply_json);
typedef void (*JfSecretCallback)(void *user_data, const char *request_json,
                                 JfSecretReply reply, void *reply_context);
JellyfeshCore *jf_core_new_with_secret_store(const char *config_json, JfSecretCallback secrets,
                                             void *secrets_user_data, char **error_json);
uint64_t jf_core_send(const JellyfeshCore *core, const char *command_json); /* 0: not sent */
char *jf_core_snapshot(const JellyfeshCore *core);
void jf_core_set_listener(const JellyfeshCore *core, JfEventCallback callback, void *user_data);
char *jf_core_<query>(const JellyfeshCore *core, const char *args_json);    /* one per query, below */
void jf_core_shutdown(const JellyfeshCore *core);
void jf_core_free(JellyfeshCore *core);                      /* shuts down if needed */
char *jf_output_devices(void);                               /* {"ok"} or {"error"} */
char *jf_eq_presets(void);                                   /* {"ok": [EqPreset]} */
char *jf_audio_extensions(void);                             /* {"ok": ["mp3", "flac", ...]} */
uint64_t jf_monotonic_now_ns(void);
char *jf_default_data_dir(void);  char *jf_default_cache_dir(void);  char *jf_library_version(void);
char *jf_lyrics_bar(const char *args_json);  /* {"timeline", "t_ms"} -> {"ok": LyricsBar} */
char *jf_address_is_local(const char *args_json);  /* {"address"} -> {"ok": bool} */
char *jf_download_preview(const char *args_json);  /* {"template"} -> {"ok": string} */
char *jf_download_template(const char *args_json);  /* {"template"} -> {"ok": DownloadTemplate} */
char *jf_edit_download_template(const char *args_json);  /* {"template", "edit"} -> {"ok": string} */
void jf_string_free(char *s);
```

* Every `char *` returned belongs to the caller: free it with
  `jf_string_free`. `event_json` is valid only during the callback.
* Query arguments are one JSON object named like the UniFFI parameters
  (`{"offset": 0, "limit": 50}`, `{"query": {...}}`, `{"id": 5, "path": "..."}`;
  NULL or `{}` when there are none). v0.0.7 adds
  `jf_core_set_store_entitlement` (`{"entitlement": StoreEntitlement}` →
  null), `jf_core_localized_settings_schema` (`{"plugin", "language"}` →
  text or null) and `jf_core_source_artwork` (`{"url", "size_px"}` → path or
  null). v0.0.8 adds the free functions `jf_address_is_local`
  (`{"address"}` → `{"ok": bool}`; C# `JellyfeshMethods.AddressIsLocal`) and
  `jf_download_preview` (`{"template"}` → `{"ok": "…"}`; C#
  `JellyfeshMethods.DownloadPreview`), and `jf_audio_extensions` (no
  arguments → `{"ok": ["mp3", …]}`; C# `JellyfeshMethods.AudioExtensions`).
  v0.1.0 adds `jf_download_template` (`{"template"}` →
  `{"ok": DownloadTemplate}`; C# `JellyfeshMethods.DownloadTemplate`) and
  `jf_edit_download_template` (`{"template", "edit": TemplateEdit}` →
  `{"ok": "…"}`; C# `JellyfeshMethods.EditDownloadTemplate`). In C#, a
  `TemplatePart`'s field, separator and text are each its `Value` (the JSON
  keeps `field`, `separator` and `text`). Results are `{"ok": <value>}` or
  `{"error": {"kind": "...", "message": "..."}}`; `jf_core_new` writes the
  error object to `*error_json`.
* The handle may be used from any thread at once, but `jf_core_free` must not
  race with another call on it. The callback runs on the core's event thread
  and must be callable from any thread with `user_data` until it is replaced
  or the core is shut down; the replacement rules are those of the listener.
* The secret store callback receives `{"op": "get", "key": "..."}`,
  `{"op": "set", "key": "...", "value": "..."}` or `{"op": "delete", "key": "..."}`
  and answers before it returns by calling `reply(reply_context, json)` once:
  `{"ok": null}` (done, or no value), `{"ok": "<value>"}` or
  `{"error": "<message>"}`. Both strings are valid only during the call. It is
  called from core threads, possibly several at once, until
  `jf_core_shutdown` or `jf_core_free` returns, never afterwards; those wait
  for a call in progress, so never block in the callback waiting for the
  thread that calls them.
* A panic in the core never unwinds into the caller: it becomes an error
  result, 0 or NULL.

**JSON.** Each value is a mirror type serialised with serde: field names as in
Rust; enums without data as their variant name (`"Playing"`); enums with data
as objects tagged by `"type"` with the variant name, **always as the first
key** (System.Text.Json's polymorphic reader requires it), for example
`{"type":"Library","id":42}` and `{"type":"PlayCollection","collection":{"type":"Playlist","id":5},"start":0,"shuffle":false}`.
Maps with integer keys (`AuxTrack.lines`) use string keys; map entries are
sorted. `tests/contract/ffi-types.json` holds one sample of every root type.

## Tests

| What | Command | Here |
| --- | --- | --- |
| Rust: conversions both ways (every v0.0.8 command, event and slice included), JSON round trips, the JSON contract, the lyrics-bar contract, the listener's guarantees, the C ABI (JSON, callback, freeing, the v0.0.7 queries), the app's secret store (UniFFI and C callback, working and locked), the shared scenario twice | `cargo test -p jf-ffi` | see `cargo test` |
| Kotlin on the JVM: the ports against the three contracts, the UniFFI bindings against the shared scenario, a Kotlin `SecretStore`, the Android-context JNI path, the generated tokens | `cargo xtask bindings --lang kotlin && cargo xtask tokens --target kotlin && gradle -p platforms/shared/kotlin test` | 8 pass |
| C# on .NET 10: the ports against the three contracts, every `ffi-types.json` sample, the binding against the shared scenario, listener errors, a C# `SecretStore` (working and locked), the generated tokens | `cargo build -p jf-ffi && cargo xtask tokens --target csharp && dotnet test --project platforms/shared/csharp/Jellyfesh.Tests` | 11 pass |
| Swift: the ports against the three contracts | add `platforms/shared/swift/Tests` to an Xcode test target | not run |
| Token generators | `cargo test -p xtask` | pass |

Contract files in `tests/contract/`:

* `lyrics-cursor.json` (from jf-lyrics) and `display-clock.json` (recorded from
  `jf_core::DisplayClock`; `UPDATE_GOLDEN=1 cargo test -p jf-ffi --test
  drawing_contract`): the drawing-time ports.
* `glass-alpha.json` (recorded from `jf_palette::glass_alpha` by
  `core/jf-palette/tests/glass_contract.rs`): the glass-alpha ports.
* `ffi-types.json`: one JSON sample per mirror root type, read back by C#
  (`UPDATE_GOLDEN=1 cargo test -p jf-ffi --test types`).
* `core-scenario.json`: the end-to-end run every binding replays — generated
  WAV tones, temporary folders, `OutputKind::Null { realtime: false }`, scan,
  queries, a playlist (`PlaylistCreated`), a favourite, export, playing the
  playlist with `NowPlaying`, `Playback` and `Queue` events matching
  `snapshot()`, play statistics, shutdown. (Before v0.0.3's release an output
  faster than real time could make the core announce one entry twice; the
  scenario still counts consecutive repeats once.)

Gradle needs Maven Central and the plugin portal; behind a rate-limited proxy
add `-Dorg.gradle.internal.repository.max.retries=12
-Dorg.gradle.internal.repository.initial.backoff=3000 --max-workers=1`. The
repository's `global.json` opts `dotnet test` into the Microsoft.Testing.Platform
runner that xunit v3 needs on the .NET 10 SDK (`dotnet test --project <dir>`
or `--solution <file>`).

## Versions (checked 2026-11-07)

UniFFI 0.32.2 (crates.io), jni-sys 0.4.1 and ndk-context 0.1.1 (the versions
cpal's Android backend uses); Kotlin 2.4.21, JNA 5.19.1, JUnit 6.1.3,
kotlinx-serialization-json 1.12.0 (tests), Gradle 8.14.3; .NET 10 SDK (10.0.114), xunit.v3
4.0.2, xunit.runner.visualstudio 4.0.1, Microsoft.NET.Test.Sdk 18.11.0.

## Changes against ADR-0002

* **UniFFI 0.32.2**, not the 0.31 pin: the pin only served uniffi-bindgen-cs,
  which is not on crates.io and cannot be installed here.
* **C# goes through the fallback from the start** (ADR-0002's update): the C
  ABI lives in `jf-ffi` itself rather than a separate `jf-ffi-c` crate, and
  covers the whole API (one function per query) rather than five facade
  functions. The C# side is hand-written (`LibraryImport`, source-generated
  System.Text.Json) instead of cbindgen + csbindgen with types generated from
  JSON Schema; `tests/contract/ffi-types.json` checks it against the Rust
  types instead. No C header is generated; the signatures are above.
* **One set of mirror types** serves UniFFI and the JSON ABI (UniFFI and serde
  derives on the same types), so the two cannot drift.
* The listener is a UniFFI 0.32 **foreign trait** (`#[uniffi::export(foreign)]`),
  which replaces `with_foreign`/callback interfaces.
* **Contract tests** run Kotlin on the JVM (not yet on an emulator) and C# on
  .NET 10 on Linux and Windows; Swift runs in the macOS app's CI job. They replay shared JSON scenarios as planned.
* **Added beyond the plan:** the Android `ndk-context` entry point, queries the
  facade gained in v0.0.3 (`albums_sorted`, `playlist`, `export_playlist`,
  `track`, `history`, `tracks_for_query`), token generation for the three
  shells, and the app's secret store as a foreign trait (UniFFI) and a JSON
  callback (C ABI).
