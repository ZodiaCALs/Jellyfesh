# The core API (v0.1.0)

Every UI (the Linux app in Rust, the macOS, Windows and Android apps through
the FFI bindings, and the `jf` CLI) talks to `jf-core` the same way, and
only this way (ADR-0001). Shells keep no business logic: no sorting,
filtering, matching, persistence or networking.

Source of truth: `core/jf-core/src/types.rs` (types), `core/jf-core/src/lib.rs`
(the `Core` facade), `core/jf-core/src/timing.rs` (drawing helpers).

## Lifecycle

```rust
let core = Core::start(Config::new(data_dir, cache_dir))?; // opens the library and session
let events = core.subscribe();                             // crossbeam Receiver<Event>
let snapshot = core.snapshot();                            // every slice, now
let id = core.send(Command::PlayCollection { collection: Collection::Album { id }, start: 0, shuffle: false });
// failures come back as Event::CommandFailed { id, error }
core.shutdown();                                           // saves the session
```

Subscribe before sending commands whose events you need. Events arrive on
any thread; UIs hop to their main thread. Commands are fire-and-forget.
`shutdown` lets plugin installs, uninstalls and logouts already sent finish
first (at most a minute) and still reports their results.

`Config` also carries `sources: SourcesConfig` (the plugin host on or off,
the app's `SecretStore`, the host's trust list and limits for tests, the
per-source search deadline, 8 s), `bundled_plugins: Vec<PathBuf>` (see
"Online sources"), `distribution: Distribution` (how this build reached the
person: `Direct`, `AppStore`, `MicrosoftStore`, `GooglePlay`, `Web` or
`Source`, the default; it decides which stores sell Pro and whether the core
checks for updates) and `speech: Option<Arc<dyn jf_speech::Recognizer>>`
(on-device recognition for AI Lyrics: `jf_speech::recognizer()` in builds with
Whisper; `None` makes the on-device mode unavailable).

## Slices (in `Snapshot`, and as events when they change)

| Slice | Event | Holds |
| --- | --- | --- |
| `playback: PlaybackSnapshot` | `Playback` | status, **anchor**, volume, eq, ReplayGain |
| `queue: QueueSnapshot` | `Queue` | length, position, current, shuffle, repeat, next 50 entries (`queue_window` pages the rest); each entry's `link` opens a source song in its service (ADR-0028) |
| `now_playing` | `NowPlaying` | uid, track, title, artist, album, duration, artwork (`ArtworkRef::File` or `Url`), stream format, `link` (opens a source track in its service); from v0.1.1 `artists` and `album_page`, where the names lead (see "Now Playing's names") |
| `lyrics` | `Lyrics` | `LyricDoc` + `LyricTimeline` for the current track, or none |
| `theme` | `Theme` | hue, light and dark Misty themes, baked backdrops (light, dark), from v0.0.10 the Blurred Cover (light, dark; ADR-0029 §6), and from v0.1.1 the Fluid backdrop's colours (`fluid_light`, `fluid_dark`; ADR-0039) |
| `settings: Settings` | `Settings` | all preferences (below) |
| `devices: DevicesSnapshot` | `Devices` | output devices and the selected one (`None` = system default) |
| `sources: SourcesSnapshot` | `Sources` | installed plugins (badge, signing key, capabilities, sign-in methods, accounts and the active one's name, settings schema and values, icon, why one is off, vendor or remote playback), the services offered in Add a Source (`presets`), community allowed, where sign-ins are kept, why sources are unavailable |
| `remote: RemoteSnapshot` | `Remote` | the remote session (ADR-0018): source and its name, status, the track and its album or playlist (as `SourceItem`s), **anchor**, shuffle, repeat, the playing device, every device, the last error, and from v0.1.1 the track's `artists` and `album_page` (see "Now Playing's names"); `source` is `None` without a session |
| `muted`, `scanning`, `library_revision` | `LibraryChanged`, `Scan` | `LibraryChanged` after any catalogue, playlist, favourite or play-count change: lists query again, those the change is about ("Long lists") |
| `ai_lyrics: AiLyricsSnapshot` | `AiLyrics` | AI Lyrics (ADR-0019): whether to offer it, the plugin, its plan, what is needed first, the jobs, the speech models, the consents; see "AI Lyrics" |
| `look: LookSnapshot` | `Look` | the look, every value resolved (ADR-0020); see "The look" |
| `pro: ProSnapshot` | `Pro` | Jellyfesh Pro (ADR-0021, ADR-0032); see "Jellyfesh Pro" |
| `update: UpdateSnapshot` | `Update` | update checks for direct downloads; see "Updates" |
| `source_library: SourceLibrarySnapshot` | `SourceLibrary` | each signed-in source's likes and playlists (ADR-0024); see "Sources' likes and playlists" |
| `downloads: DownloadsSnapshot` | `Downloads` | the downloads folder, downloads in progress and finished, why they wait (ADR-0025); see "Downloads" |
| `ai_sorting: AiSortingSnapshot` | `AiSorting` | AI Sorting (ADR-0030): whether to offer Sort…, what each of Language, Singer, Style and Mood needs, the text models, the current grouping; see "AI Sorting" |
| `radio: RadioSnapshot` | `Radio` | Radio (v0.1.0, ADR-0035): whether it plays, the liked songs it can start from, whether it is finding songs; see "Radio" |
| `trial: TrialSnapshot` | `Trial` | looks being tried from Settings › Appearance or Customize (v0.1.1 hotfix, ADR-0046): whether a trial is on, what it changes, the appearance plugin's tried settings, whether keeping it needs Pro; see "Trying looks" |

Other events: `PlaylistCreated { request, id }` (after `CreatePlaylist` and
`ImportPlaylist`), `Auth(AuthUpdate)` (sign-in steps),
`SearchResults(SearchUpdate)` (one per source per search, see below; `done`
on the last), `BrowsePage`, `Buffering`, `CommandFailed`, `Error`; and from
v0.0.7 `Discover(DiscoverPage)`, `Details(DetailsPage)`,
`Comments(CommentsPage)` (answers to the commands of those names, each with
the `request` id `send` returned) and `Artwork(ArtworkReady)` (a source
picture is cached, see "Covers"); and from v0.0.8 `SearchPage(SearchPage)`
(Show More, see "Search by source") and `SourceLibraryPage(SourceLibraryPage)`
(more of a source's list).

## Commands

* **Transport:** `Play`, `Pause`, `TogglePlayPause`, `Stop`, `Next`, `Previous`
  (restarts after 3 s), `Seek`, `SetVolume`, `SetMuted`.
* **Queue:** `PlayTracks`, `PlayCollection` (album, artist, playlist,
  favourites, every library song (`Collection::Songs { sort, descending }`,
  the Songs page's order with `TrackQuery`'s sort keys: Play and Shuffle for
  all songs, with no paging), a track list, or a source container; optional
  shuffle), `Enqueue`, `EnqueueCollection` (Play Next / Play Last),
  `RemoveFromQueue`, `MoveInQueue`, `JumpTo`, `ClearQueue`, `SetShuffle`,
  `SetRepeat`.
* **Settings and output:** `SetSettings` (send back a modified copy of the
  slice), `SetEq`, `SetReplayGain`, `SetCrossfade`, `SetOutputDevice`,
  `RefreshDevices` (send on OS device notifications; the core never polls).
* **Library:** `AddRoot` (adds and scans the folder), `RemoveRoot`, `Rescan`
  (checks every folder); playlists (`CreatePlaylist`, `RenamePlaylist`,
  `DeletePlaylist`, `AddToPlaylist`, `AddCollectionToPlaylist` (a whole
  album, artist or playlist, a source's too: ADR-0028), `RemoveFromPlaylist`,
  `MovePlaylistEntry`, `ImportPlaylist`); `SetFavorite`. While `Settings::watch_folders` is on (and
  `Config::watch_folders`), changed folders are scanned by themselves.
* **Sources:** `InstallPlugin`, `UninstallPlugin`, `SetPluginEnabled`,
  `SetPluginSettings`, `AllowCommunityPlugins` (Allow Unofficial Plugins,
  after its one warning: ADR-0033, "Online sources" below),
  `BeginLogin`, `ConnectSource` (a service from `presets`), `SubmitLogin`,
  `CancelLogin`, `Logout`, from v0.0.10 `AddAccount`, `SwitchAccount` and
  `SignOutAccount` (see "Accounts"), `Search` (library and
  sources, merged and de-duplicated; a search of everything asks the sources
  whose `PluginSummary::searchable` is true), `Browse`; `PlayCollection` and
  `EnqueueCollection` with `Collection::Source`; `Remote { action }`
  (`Refresh`, `Transfer { device }`, `SetVolume { percent }`, `End`);
  `ResetPluginSettings { plugin }` (Reset to Defaults: the schema's
  defaults). See "Online sources".
* **AI Lyrics:** `MakeLyrics { song }`, `CancelLyrics { job }`,
  `DeleteMadeLyrics { song }`, `AllowAudioUpload { plugin, origin }`,
  `RevokeAudioUpload { plugin, origin }`, `DownloadSpeechModel { id }`,
  `CancelSpeechModelDownload { id }`, `DeleteSpeechModel { id }` and, from
  v0.2.0, `ChooseSpeechModel { id }` (AI Sorting has the same four for its text
  models, `…TextModel…`). See "AI Lyrics".
* **Pro and updates:** `EnterCode { code }`, `RemoveCode`, `CheckCode`
  (Check Again), `CheckForUpdates`.
* **Pro accounts** (v0.2.0; [`accounts.md`](accounts.md)): `LookForAccounts`,
  `SignInAccount { name, password, instead_of }`, `MakeAccount { name,
  password, code }`, `LeaveAccount`, `ChangeAccountPassword { current, new }`,
  `LoadAccountDevices`, `SignOutAccountDevices { device }`, `DeleteAccount {
  password }`, `ForgetAccountError`.
* **Discover, details, comments:** `Discover { source }`, `Details { item }`,
  `Comments { item, page }`.
* **v0.0.8:** `SetNetworkState { online, metered }` (see "Streaming quality"),
  `SearchMore { plugin, kind, cursor }`, `RefreshSourceLibrary { plugin }`,
  `SourceLibraryMore { plugin, part, cursor }`, `SavePlaylistCopy { plugin, id,
  name }`, `Download { target }` (from v0.1.1 `Download { target, choices }`),
  `CancelDownload { id }`, `RetryDownload { id }`, `RemoveDownload { id }`,
  `RemoveAllDownloads`.
* **CSV playlists and For You (ADR-0031):** `CancelPlaylistImport { request }`,
  `RefreshForYou { plugin }`. See "CSV playlists" and "For You".
* **Radio (v0.1.0, ADR-0035):** `StartRadio`, `StopRadio`. See "Radio".
* **Refresh and whole lists (v0.1.1, ADR-0044):** `Refresh { page }`,
  `CancelCollectionLoading { request }`; `PlayCollection` and
  `EnqueueCollection` with `Collection::LikedSongs { plugin }`. See "Refresh"
  and "Whole lists".
* **Trying looks (v0.1.1 hotfix, ADR-0046):** `TrySettings { settings }`,
  `TryPluginSettings { id, settings_json }`, `KeepTrial`, `UndoTrial`. See
  "Trying looks".

## Queries (synchronous, on the caller's thread)

`track`, `tracks(TrackQuery)`, `albums`, `albums_sorted`, `artists`,
`album_tracks`, `artist_albums`, `search` (library only, fast),
`recently_added`, `recently_played`, `most_played`, `playlists`, `playlist`,
`playlist_entries` (with each entry's favourite state, read in one query from
v0.1.0), `favorites`, `is_favorite`, `artwork_thumbnail(hash, size)` (made on
the caller's thread without holding the library, so other queries go on
meanwhile; requests for the same thumbnail at once make it once), from v0.1.0
`artist(id)`,
`export_playlist(id, path)`, `roots`, `stats`, `queue_window`, `history`,
`tracks_for_query`, `localized_settings_schema(plugin, language)` and
`source_artwork(url, size_px)` (see "Covers"); free functions
`output_devices()`, `eq_presets()`, `lyrics_bar(timeline, t_ms)` (see
"Drawing time"), and from v0.0.8 `address_is_local(address)` (see "The local
network"), `download_preview(template)` (see "Downloads"), from v0.1.0
`download_template(template)` and `edit_download_template(template, edit)`
(see "Downloads") and `audio_extensions()` (the extensions of the audio files the core plays and
the library scans, lowercase without the dot, for file pickers and drag and
drop). They are cheap enough for list views but are not for
per-frame use; call them off the UI thread. `set_store_entitlement(entitlement)`
reports a store purchase (see "Jellyfesh Pro").

Track lists (playlists, favourites, history) come as `TrackRow`s: what to
show, and the `TrackRef` to queue. Library rows carry `artwork_hash` for
`artwork_thumbnail`; source rows carry an artwork URL. A row is `missing`
when its file is gone; `PlayCollection` leaves such entries out, and its
`start` names the entry in the list as shown.

Play statistics: a play counts when the track plays to its end, or when it
is left after half of it (at most 4 minutes); earlier it counts as a skip.

## Settings (`Settings`)

appearance (system/light/dark), style (artwork/misty backdrop), app_icon
(`automatic` or one of the ten, ADR-0017), hue_source (artwork or a fixed
hue), reduce_effects, transparency (0 solid … 1 clearest, default 0.5;
the core keeps it within 0–1), lyrics_scale (0.6–2.0, v0.2.0; `lyrics_size` until then),
lyrics_align (start/center), show_translation, show_romanization, crossfade
(enabled, 1–12 s, album continuity), replaygain_mode, preamp_db, eq,
output_device, resume_on_launch (the core resumes the restored queue at its
saved position when it starts, when session restore is on and
`Config::resume_on_start` allows it: apps started without their window clear
it), watch_folders,
allow_community_plugins (Allow Unofficial Plugins: on only once its warning
was accepted, see "Online sources"), check_for_updates (direct downloads: at most one
check a day; on by default), show_lyrics_bar (Show Lyrics Bar in Settings ›
Appearance › Lyrics: the one-line lyrics bar, on by default) and
desktop_lyrics (Desktop Lyrics: the current line in a window of its own
above other apps, off by default), and from v0.0.8 streaming_quality (`Auto`,
from v0.0.10 `Master` and `HiRes`, then `Lossless`, `High`, `Normal`, `Low`;
see "Streaming quality"), downloads
(`DownloadSettings`: `folder` (`None`: the default, which the `Downloads`
slice names), `quality` (`Original` by default, `High`, `Normal`, `Low`),
`name_template` (default `{album_artist}/{album}/{track} {title}`; a blank
one is saved as the default), `add_missing_tags` (off; read from v0.0.10's
`add_missing_cover_and_lyrics`), `tags` (`DownloadTags`: `title`, `artist`,
`album`, `album_artist`, `track`, `disc`, `year`, `genre`, `cover`, `lyrics`,
all on; v0.0.10's `lyrics_in_tags` off reads as `lyrics` off),
`save_lrc_files` (off), `save_cover_image` (off, v0.1.0), `wifi_only` (on),
`at_once` (1–4, 2; the core keeps it within them), `ask_each_time` (on,
v0.1.1, also for settings saved before it: the apps open the Download sheet
before each download; see "Downloads"))
mini_player (`MiniPlayerSettings`: `keep_on_top` (on),
`open_when_window_closed` (off), `show_lyrics_line` (on), `android_pip`
(off), and from v0.1.2 `layout` (`Card`, `Cover`, `Bar`), `shape`
(`Rounded`, `Square`, `Capsule`), `size` (`Small`, `Medium`, `Large`,
`Custom`), `width` and `height` (the size with `Custom`; the core fits it to
the layout) and `hide_at_edge` (on; Jellyfesh Pro); the apps draw
`LookSnapshot::mini_window`, "The mini player's window"), and from v0.0.10
now_playing_background
(`Artwork`, the default: the baked backdrop; `BlurredCover`: draw
`ThemeSnapshot::blurred_cover_light`/`blurred_cover_dark`, the cover at
96 px blurred under the smallest scrim that keeps ink-90 at 4.5:1, scaled up
smoothly; `Misty`: the field. `style` is kept in step: Misty is Misty,
Artwork and Blurred Cover are Artwork; ADR-0029 §6), panel_material
(`Solid`, the default: settings panels on Cloud; `Frosted`: a 90% fill,
`jf_tokens::panel::FROSTED_ALPHA`, over the toolbar's blur; Misty 1.2
MAT-05), and from v0.1.1 radio_explore (`RadioExplore`: `Familiar`,
`Balanced`, the default, or `Adventurous`: how far Radio reaches, applied
from its next refill; see "Radio"), `Fluid` among the now_playing_backgrounds
(Jellyfesh Pro; draw `LookSnapshot.backdrop`, which reads Fluid as Artwork
while Pro is off; `style` stays Artwork), glass_style (`Standard`, the
default, `Clear`, `Frosted`, `Smoked`, `Milky`, `Deep`; Jellyfesh Pro: draw
`LookSnapshot.glass_recipe`), fluid_motion (`Calm`, `Flowing`, the
default, `Lively`; ADR-0039), vinyl (Now Playing's Vinyl button, off by
default: the artwork as a turning record, shown through
`LookSnapshot::vinyl` while Pro is active; ADR-0038 §4) and welcome_seen
(the first-launch welcome guide has been seen: off by default, also in
settings saved before it, so every app shows the guide once and then
sends it on; once on, the core keeps it on whatever a later `SetSettings`
says; ADR-0042), and from v0.1.2 plugin_guide_seen (the plugin guide, in the
same way; ADR-0048), opening_animation (on; each app keeps a copy for its next
start, before the core is up; ADR-0047), navigation (`Sidebar`, the default,
`TopBar`, `Rail`: where the places are in a wide window) and home_layout
(`Shelves`, the default, `Compact`; ADR-0050), and lyrics_gradual (Gradual
Change, on; ADR-0051), and from v0.2.0 the lyrics' look (`lyrics_font`,
`lyrics_weight`, `lyrics_colour`, `word_by_word`, `word_rise`, `word_grow`,
`word_estimate`: "The lyrics' look" below), animations (`Lively`, the default, `Calm`,
`Off`: how much the app moves; each app keeps a copy beside that of
opening_animation; ADR-0056) and proxy ([`proxy.md`](proxy.md)). The core applies playback, library, source and
download settings; shells apply the appearance ones, the lyrics bar, Desktop
Lyrics and the mini player among them. Settings saved before a field existed
read with its default (nested objects field by field). While looks are tried
(ADR-0046), the slice shows the saved settings with the tried looks; see
"Trying looks".

Transparency scales the alpha of the glass grades: `jf_palette::glass_alpha`
(token alpha at 0.5, opaque at 0, half the token alpha at 1) or
`Theme::with_transparency` for a whole theme. Shells in other languages port
the function and must pass `tests/contract/glass-alpha.json`; shells whose
platform materials have no alpha map it to material thickness or tint
opacity (`docs/design-controls.md`, "v0.0.4").

## Drawing time

Never ask the core per frame. Feed every `PlaybackSnapshot.anchor` into a
`DisplayClock` and draw from `position_us(now)`. Redraw only when something
visible changes: `next_second_us`, `next_step_us` (progress bars),
`LyricTimeline::next_change` (lyrics) and `DisplayClock::wait_until` turn
those into sleeps. Shells in other languages port `DisplayClock`,
`LyricTimeline::cursor`, `next_change` and, from v0.1.2, `place` (where the
lyrics stay and whether that line is the current one, pauses included:
`lyrics-model.md`, "The current line") and must pass
`tests/contract/lyrics-cursor.json`. Monotonic time: `monotonic_now_ns()`.

**The lyrics bar** (ADR-0022 §6): `lyrics_bar(timeline, t_ms) -> LyricsBar`
says what the one-line lyrics bar (player bar, mini-player) and Desktop
Lyrics show at a time: `line` (where the lyrics stay: the line being sung,
and in a pause the one sung last; `None` before the first line), `next` (the
next line with words to start; before the first line, the first one), `words`
(each word of `line` from 0, still to come, to 1, sung: the share of the
word's time for the word being sung), `line_progress` (0–1 through `line`,
for lines without word timing: to its end, or the next line's start; 1 in the
pause after it) and, from v0.1.2, `current` (false once the line has dimmed
in a long pause) and `dots` (an instrumental, shown as dots). Draw the sung part
of each word by its value. Shells that draw every frame port it (it is a
binary search and one pass over a line's words) and must pass
`tests/contract/lyrics-bar.json`; the FFI also exports it.

## Playback output

`SetCrossfade` (or `Settings::crossfade`) crossfades automatic transitions
(1–12 s; with album continuity, tracks of one album join gaplessly);
manual skips never crossfade. `SetOutputDevice` moves playback to another
device where it is; when that device is gone, playback opens on the system
default and an `Error` says so. Shells send `RefreshDevices` on the OS's
device notifications, which also lets playback follow a new system default.
When the output fails and cannot be reopened, playback pauses where it was
with an `Error`; the next `Play` reopens it. `Buffering` marks a stream
waiting for data (anchors have rate 0 meanwhile). `NowPlaying.format`
carries codec, rate, channels, bit rate and whether joins are gapless.

## Online sources

Plugins (ADR-0003, ADR-0004) run inside the core: the plugin host keeps
packages in `<data>/plugins` and every call off the actor thread, so a slow
or hanging plugin never holds up a command or a snapshot.

* **Installing.** `InstallPlugin { path }` checks the package and its
  signature like the host always does. Packages signed by a trusted key are
  **Official** and start on. Anything else is **Community**, unofficial
  (ADR-0012): from a file it installs only while Allow Unofficial Plugins
  (`Settings::allow_community_plugins`) is on, and starts on with it.
  `UninstallPlugin` removes a plugin with its settings, data, sign-in and
  secrets.
* **Allow Unofficial Plugins** (ADR-0033): one switch for every community
  plugin, bundled or from a file; the rule is
  `jf_plugin_host::community::Switch`, which Jellyfesh Web follows too.
  * Off by default. Community plugins stay installed but cannot be used or
    turned on; `disabled_reason` is "Unofficial plugins are turned off".
  * Turning it on shows one warning first while
    `SourcesSnapshot::community_warning` is true (the words are in
    [`ui.md`](ui.md), "Steps that ask first": may break the service's terms,
    may stop working at any time, personal use only, and what downloading
    from them means), then sends `AllowCommunityPlugins`. The core remembers
    the warning as accepted for good (`<data>/plugins/consent.json`), so
    `community_warning` turns false; without it due, apps send
    `AllowCommunityPlugins` at once.
  * On, every community plugin turns on with it, whichever was off (one
    turned off by hand, or by the host after it broke its limits), and one
    installed while it is on starts on. No question per plugin, none before
    a download. `SetPluginEnabled` still turns one off and on again.
  * `SetSettings` turns it off: every community plugin stops, keeping its
    accounts, sign-ins and settings. `SetSettings` turns it on only once the
    warning was accepted; before that it stays off.
  * A switch an earlier version left on comes back off at start until the
    warning is accepted (its per-plugin questions did not cover downloads).
  * Gone with the questions they asked: `AcknowledgeUnofficial`,
    `AcknowledgeDownloads`, `PluginSummary::needs_disclosure` and
    `PluginSummary::download_warning`; the per-plugin consents an earlier
    version kept in `consent.json` are read no more.
* **Bundled plugins.** `Config::bundled_plugins` names `.jfpkg` files the
  app ships. At start the core installs each that is missing and updates one
  whose bundled version is newer, checked like any package (failures arrive
  as `Error`). One the person uninstalls is remembered in the settings store
  and not installed again until they install it themselves. A bundled
  **community** package (not signed by a trusted key) is installed too,
  while Allow Unofficial Plugins is off as well, and stays off until it is
  on (ADR-0033); store builds install none.
* **The slice.** `Sources` is published at start and after every change:
  install, uninstall, on/off, settings, the switch, sign-in and sign-out, and
  when the host turns a plugin off after it broke its limits three times in
  a row. `PluginSummary.icon` is the package's `icon.png` copied to
  `<cache>/plugin-icons/` under a name taken from its content, so an update
  gets a new path; load it like any image file.
* **Settings.** `SetPluginSettings { id, settings_json }` takes JSON that
  matches `settings_schema_json` (a flat JSON Schema subset: strings, numbers,
  booleans, enums); the core validates it. `settings_schema_json` is the
  package's own text, so forms list the settings in the plugin's order.
* **Adding a service.** `SourcesSnapshot::presets` lists the services the
  apps offer in Sources → Add a Source (`jf_plugin_model::presets`: Jellyfin,
  Navidrome, Subsonic for now), each only while its plugin is installed and
  signed by Jellyfesh: id, name, plugin, sign-in methods, whether a server
  address is needed (with the one set now and an example), the account.
  `ConnectSource { preset, address, method }` sets the address, turns the
  plugin on and starts a sign-in exactly as `BeginLogin` does; a missing
  address or a service that is not offered fails the command.
* **Signing in.** `BeginLogin { plugin, method }` starts a flow; every step
  arrives as `Auth(AuthUpdate { plugin, flow, step })`. The flow number,
  which `SubmitLogin` and `CancelLogin` take, is the id of the command that
  started the flow (`BeginLogin`, `AddAccount` or `ConnectSource`; from
  v0.1.1's hotfix, before it a number of its own that the first step
  carried): a sign-in sheet knows it as soon as it sends the command, follows
  only that flow's steps, and cancels it when it closes, even before the
  first step has come. Steps of any other flow are not the sheet's, such as
  the `Failed { message: "cancelled" }` that ends a login a newer one to the
  same source replaced. Steps: `ShowQr { data,
  hint }` (the UI draws the QR code from `data`, usually a URL),
  `ShowCode { code, hint, qr }` (show it large, to type on another device, as
  with Jellyfin Quick Connect; from v0.1.0 `qr`, when set, is the page where
  the code goes with the code filled in, drawn as a QR code under the code
  with "Scan with your phone, sign in to {name} there, then approve." and
  "Your phone must reach {name} at the same address as this device.";
  plugin API 1.5's `code-link`, ADR-0036), `OpenUrl { url }` (open the system browser;
  the core catches the redirect), `AskFields { fields }` (`kind`, `secret`,
  `required`, `placeholder`, `help` per field; answer with `SubmitLogin`),
  `Waiting { message }`, then `Done { account }` or `Failed { message }`.
  The core polls the plugin meanwhile; a new login to the same source
  cancels the one in progress. `Logout` signs out of the active account,
  deleting its secrets, cookies and storage even when the plugin is off.
* **Accounts** (ADR-0029 §1). A source keeps several signed-in accounts,
  one active: `PluginSummary::accounts` lists `SourceAccount { id, name,
  active }` in the order they were added, and `account` is the active one's
  name. `AddAccount { plugin, method }` starts a login (the same `Auth`
  steps) that adds an account; the active one stays usable meanwhile, and on
  `Done` the new one becomes active (signing in to an account already listed
  replaces it). `BeginLogin` signs in to the active account again, or adds
  the first. `SwitchAccount { plugin, account }` makes another account active
  (its likes and playlists show at once and refresh), and
  `SignOutAccount { plugin, account }` signs out of one; the first account
  left becomes active. A plugin sees only the active account's secrets and
  storage. The single account of earlier versions is the first account,
  `a1`.
* **Secrets** (ADR-0015). Tokens, API keys and cookie-jar keys go to a
  `SecretStore`, under `jellyfesh/<plugin>/<account>/<name>` (ADR-0029;
  `jellyfesh/<plugin>/<name>` for a plugin without accounts): the one the app passes in `SourcesConfig::secrets` (the FFI
  shells pass Keychain, Credential Manager or Android Keystore
  implementations), otherwise the system keystore through `keyring` (Keychain
  on macOS, in one item; Credential Manager on Windows, where a secret longer
  than one entry's 2,560 bytes of UTF-16 takes several, ADR-0027 amendment 1;
  the Secret Service on Linux). The
  store is checked once at start, off the actor. When it cannot be reached,
  sign-ins stay in memory until the app quits: `SourcesSnapshot::secret_storage`
  is `SessionOnly` and an `Error` says so (once a plugin that signs in is
  installed). Passwords are never stored anywhere.
* **Search.** `Search { query, scope }` with `SearchScope::All` answers with
  the library at once, then asks every enabled source that can search in
  parallel, each within the search deadline (v0.0.8: sources whose terms
  forbid merging too, in sections of their own; see "Search by source").
  Each `SearchUpdate` is one source's section: its results less those an
  earlier source shows (same ISRC, else the same normalised title, primary
  artist and duration within 2 s), in its own order. Such an item appears
  once, in the section of its first playable copy (the library's when the
  library has it), with the other sources in `also_in`. When an answer
  changes an earlier section (a library track gains `also_in`), that
  section is sent again right before; show the latest update per `source`,
  library first. A source that fails or misses the deadline sends an empty
  section with `error`. `SearchScope::Plugin { id }` asks one source,
  `Library` only the library. A newer search supersedes older ones: their
  late answers are dropped.
* **Browsing.** `Browse { plugin, node, page }`: `node` `None` is the
  source's root, otherwise the `id` of an item the core listed for that
  plugin; pages count from 0 and `BrowseUpdate::next_page` names the next.
  `PlayCollection`/`EnqueueCollection` with `Collection::Source { plugin, id,
  item_kind }` (a `SourceItem`'s `source`, `id` and `kind`: the kind travels
  with the id, since an id alone is ambiguous) fetch the pages of an album or
  playlist (an artist plays its albums) and queue the playable tracks. To
  enqueue, the queue changes once every page is in; to play, it starts as
  soon as the page holding `start` is in, and later pages (an artist's later
  albums) join the queue as they arrive, shuffled in when shuffle is on. With
  `shuffle` and `start` 0 (a Shuffle button) any song can come first, also
  on a remote source's device.
* **Playing.** A `TrackRef::Source` resolves its stream URL on a worker; the
  entry shows as starting with `Buffering { uid, buffering: true }` until
  the audio flows. The entry after it is resolved ahead, so gapless joins
  and crossfades work between source tracks, and the engine asks the plugin
  for a fresh URL when one expires or is refused. `NowPlaying` shows the
  track's own metadata with `ArtworkRef::Url`; the core fetches the artwork
  through the plugin for the theme and backdrops, and lyrics through the
  plugin (`LyricsSource::Plugin(id)`; the attribution is in
  `LyricDoc::source.origin`; unsynced when the source's terms say so).
  Items the service will not play here (`playable: false`, region,
  paywall) never reach the queue: their `unplayable_reason` is shown, never
  bypassed.
* **What a source offers** (ADR-0029 §4). `PluginSummary::offers` lists
  what it gives Jellyfesh, in this order: `Search`, `LikedSongs`,
  `LikedAlbums`, `LikedArtists`, `Playlists`, `Recommendations`, `Discover`,
  `Lyrics`, `Comments`, `Details`, `Downloads`, `QualityLevels`,
  `RemotePlayback`: from its manifest, less the lists of likes and playlists
  it answered `unsupported` for (its active account's). For "What {Service}
  gives Jellyfesh".
* **Community plugin updates** (ADR-0029 §5). The build knows the version of
  each community plugin it ships. `PluginSummary::update` is the newer
  version when an installed community plugin is older; say "A newer version
  ({update}) is in Jellyfesh's Community Plugins." and link to
  `SourcesSnapshot::community_plugins_url` (this release's Community Plugins
  download; `None` when the build checks for updates somewhere other than
  GitHub's releases). Builds that bundle the community plugins replace an
  older copy at the next start, so the notice shows only until then
  (ADR-0033 §4).
* **Links** (API 1.1). `SourceItem::link` and `NowPlaying::link` are
  `https` links that open the item in its service, filled in from the
  plugin's `[links]` templates. Offer **Open in {Service}** (the plugin's
  name) wherever an item has one, as the main action for items that cannot
  play here.
* **Remote sources** (API 1.1, ADR-0018). A plugin with
  `PluginSummary::remote_playback` plays on the person's own devices (its
  items still carry `track`). `PlayTracks`, or `PlayCollection` with its
  tracks or containers, pauses the engine and starts a **remote session**:
  the core sends the service the command, then asks for its state every
  second while it plays, every five while paused, every fifteen while
  nothing plays (less often after errors), and publishes the `Remote`
  slice. While a session runs, `Play`, `Pause`, `TogglePlayPause`, `Next`,
  `Previous` (restarts after 3 s), `Seek`, `SetShuffle` and `SetRepeat`
  control the service's player, and `Stop` pauses it and ends the session;
  `Remote { Refresh }` asks for the devices again (open the device picker
  with it), `Transfer { device }` moves playback, `SetVolume { percent }`
  sets the playing device's volume, `End` stops controlling it (it keeps
  playing). Starting local playback ends the session too, and so do ten
  minutes without playing and a service that wants a new sign-in (`error`
  then says so). Remote sources' tracks never join the queue: `Enqueue`
  and `EnqueueCollection` with them fail.
* **Players an app provides** (ADR-0018 item 5). `Core::register_external_player(id, name,
  player)` registers an `ExternalPlayer` (devices, state, play, the
  transport, volume, shuffle, repeat, transfer) under a source id without
  dots (`apple-music`). `PlayTracks` with `TrackRef::Source` tracks whose
  `plugin` is that id, or `PlayCollection` with `Collection::Source { plugin:
  id, .. }`, starts a remote session on it, and everything above applies.
  The core calls it from the session's thread; its errors show as the
  slice's `error`. `unregister_external_player(id)` removes it.

## Playing and showing quality

`NowPlaying::quality: Option<AudioFormat>` is what is playing as decoded:
`codec`, `sample_rate_hz`, `bit_depth`, `channels`, `bitrate_kbps`,
`lossless` and `quality`, a `QualityLabel` the core decides (apps word it,
never compute it): `HiResLossless` (lossless above 16-bit or above 48 kHz),
`Lossless`, `High` (lossy at 256 kbit/s or more), `Standard`. It is `None`
until the engine has opened the track, and a new `NowPlaying` event carries
it then and on every track change. `NowPlaying::format` (`TrackInfo`) keeps
the engine's raw facts and gains `bits_per_sample` (PCM, FLAC, ALAC).

## Details and comments (ADR-0022)

`Details { item: ItemRef }` answers with `Event::Details(DetailsPage)`:
`item` and `request` (match them to what you asked), `title`, `subtitle`
(artist), `description` (album notes, an artist's biography), `image` (a
large cover or an artist photo: `ArtworkRef::File` to load, or
`ArtworkRef::Url` to fetch with `source_artwork`), `facts` (`Fact { key:
FactKey, value }`: the apps word the known keys `Version`, `Genre`,
`Language`, `Released`, `Label`, `Composer`, `Lyricist`, `Arranger`,
`Producer`, `Popularity`, `Quality`, `Isrc`, `Disc` ("1 of 2"), `Track` ("3
of 12"); `Other { label }` carries the service's own label), `technical`
(`TechnicalInfo`: `format` as above, `container`, `file_size_bytes`,
`duration_ms`, `replaygain`, `path`), `comment_count`, `attribution` and
`error`. `ItemRef` names a library `Track`, `Album` or `Artist` by id, a
`File` outside the library, or `Source { plugin, item_kind, id }` (an item a
source listed: its `SourceItem::source`, `kind` and `id`). Library items come
from the tags and the file; source items from the plugin's `details` (when
`PluginSummary::details`) and, for tracks that played, what the stream said.

`Comments { item, page }` (sources with `PluginSummary::comments`) answers
with `Event::Comments(CommentsPage)`: `hot` (first page only), `comments`,
`total`, `next` (send `Comments { item, page: next }` for more),
`attribution` (show it with the comments) and `error`. Comments are
read-only and never stored.

**Artist and album pages for source items.** `SourceItem::artist_id` and
`album_id` are the source's ids of a track's or album's artist and album.
Go to Artist: `Browse { plugin: source, node: Some(artist_id) }` lists the
artist's albums (or tracks) and `Details { item: ItemRef::Source { plugin,
item_kind: Artist, id: artist_id } }` gives the photo, biography and facts.
Go to Album: the same with `album_id` and `ItemKind::Album`; the album's
tracks come from `Browse`, its cover and facts from `Details`, and
`PlayCollection { collection: Collection::Source { plugin, id: album_id } }`
plays it. Library items keep using the library queries.

## Discover (ADR-0022)

`Discover { source }` answers with `Event::Discover(DiscoverPage { request,
source, shelves, error })`. Each `Shelf` has an `id`, a `title`, a `style`
(`Row`: one scrolling row of covers; `Grid`; `Chart`: a numbered list),
`items` (`SourceItem`s, at most 50) and `more` (a node for See All: `Browse
{ plugin: source, node: Some(more) }`). A plugin with `PluginSummary::discover`
makes its own shelves (at most 12, in its words); for other sources the core
makes them from the service's suggestions ("For You", id `for_you`, while
signed in) and the top level of `Browse`: each of the first six folders and
playlists there becomes a shelf of its first items (its id is the node's, and
`more` browses it), and the other items at the top level share one grid
(`browse`, titled with the source's name). Each page holds only its source's
items, as content policies ask, and its items are remembered, so playing them
and See All pass them back whole. From v0.1.0 (ADR-0037) a source's page can
answer twice: the page it showed last comes at once (kept per account, on disk
unless the source keeps nothing, never older than its `metadata_ttl`), then the
fresh page with the same `request` when it differs; a refresh that fails sends
nothing more. Show the latest page for your request. `source: "library"` gives the library's
page: Recently Added (`recently_added`: the albums of the newest songs),
Most Played (`most_played`, a chart by plays) and Rediscover (`rediscover`:
songs played at least twice, but not in the last two months). Shelves the
core makes have stable ids; word their titles by id.

## Long lists

A song played, a heart and a scan all change the library, and every one of
them comes as `Event::LibraryChanged`. What a list does about it, and what its
rows ask for, decides how a library of thousands of songs scrolls:

* **Read again only what changed.** `library_revisions()` gives, for each part,
  the revision of its last change: `songs` (songs, albums, artists, covers, the
  folders), `playlists`, `favorites`, `plays` (play and skip counts), and `all`,
  the newest of them, which `library_revision` and the event have too. Keep the
  parts a list was read at and read it again when one it shows has moved: Songs
  looks at `songs`, Most Played at `songs` and `plays`. A song played changes
  `plays` alone. It is answered at once, also on the main thread.
* **Only the page that shows.** A page behind it reads once, when it shows
  again.
* **A page at a time**, as it comes into view (`tracks`, `albums_sorted`,
  `playlist_entries` and the others take `offset` and `limit`). The albums'
  orders are kept for the next page.
* **The hearts of a page in one question**: `favorites_among(tracks)`, in their
  order, together with the page and again for the rows that show when
  `favorites` moved; not `is_favorite` for each row as it appears.
* **Covers that were scrolled past are not worth fetching**:
  `forget_source_artwork(url, size_px)` takes a `source_artwork` request back
  while it waits its turn. True: it is not fetched, no `Event::Artwork` comes
  for it, and a row that shows again asks again. False: it is being fetched or
  done, and its event comes as usual.

## Covers (ADR-0022 §5)

Source pictures (`ArtworkRef::Url` of source items, Now Playing, shelves,
details and comment avatars) are fetched by the core, never by the apps: the
plugin's allowlist decides, the picture's own headers go with the request
(some services need them), and `http` links move to `https` where only that
is allowed. For each one shown:

1. call `source_artwork(url, size_px)` (`size_px` about the size drawn: 64,
   128, 256, 512 or 1024);
2. a path means the picture is in the cache: load the file;
3. `None` means the core is fetching it: show the placeholder, and when
   `Event::Artwork(ArtworkReady { url, size_px, path })` arrives for that
   `url`, load `path` (or keep the placeholder when it is `None`: the
   picture cannot be had, so stop asking for it in this view).

Calling it for every list row as it appears is fine: requests for the same
picture are made once, a few run at a time, and the newest requests go first
while scrolling; take back those of rows that were scrolled past with
`forget_source_artwork` ("Long lists"); the cache (`<cache>/source-artwork/`) is bounded and evicts
the least recently used files. Library rows keep `artwork_hash` and
`artwork_thumbnail`, and from v0.0.10 so do the library's `SourceItem`s
(`source: "library"`: its search results, its Discover page and For You's
Because You Played shelves): `artwork_hash` is the album's or song's cover,
`None` without one. Prefer it to `artwork`, which a library song in merged
search results can have from a source's copy.

Items a source lists without a picture, from a plugin that answers
`artwork`, carry a reference of the core's own instead,
`jellyfesh-artwork://item?plugin=…&kind=…&id=…` (Subsonic's covers come only
this way: their URLs would hold the sign-in). Treat it like any other source
picture URL: `source_artwork` asks the plugin's `artwork` for the item and
fetches what it gives, with its headers, into the same cache. Never load
these URLs yourself.

Now Playing for a source track starts with the picture it was listed with
(`ArtworkRef::Url`, or none); once the core has fetched the song's picture
through its plugin (its `artwork` answer, else the listed one), `NowPlaying`
comes again with `ArtworkRef::File` of a large JPEG in the cache.

Rows of lists the library keeps (Recently Played, playlists, favourites)
show a source song with the picture URL it was listed with, from any earlier
run, or the core's item reference when it had none and its plugin answers
`artwork`. `source_artwork` fetches a stored URL through the plugin (its
`artwork` answer for the song, else the URL itself while the plugin's
allowlist covers it), so these rows show covers after a restart too.

Library songs without a picture of their own get their folder's cover
(`cover`, `folder`, `front`, `album` or `artwork`, as JPEG, PNG, WebP or
GIF) when they are scanned, so rows, albums and Now Playing show the same
picture; songs catalogued before keep theirs and gain the folder's on the
next scan.

## AI Lyrics (ADR-0019)

The `AiLyrics` slice: `available` (an AI Lyrics plugin, the first enabled
plugin with `make_lyrics`, is installed and on: offer Create Synced Lyrics),
`plugin`, `plan` (`AiLyricsPlan { mode: OnDevice | Online, engine,
upload_to, automatic }`, `None` until the plugin answered or while Pro is
inactive), `need`, `jobs`, `models` and `consents`.

`need` is what must happen before `MakeLyrics` works, re-read whenever the
plugin's settings, its sign-in, Pro, the consents or the models change:

| `need` | Show |
| --- | --- |
| `Nothing` | Create Synced Lyrics works |
| `Pro` | the Pro sheet |
| `SignIn` | "Add your API key to make lyrics online." and Open AI Lyrics Settings (its Sign In) |
| `Consent { origin }` | "Send This Song to {origin}?" (ui.md); Allow sends `AllowAudioUpload { plugin, origin }` |
| `Model { id, name, bytes }` | "Download the {name} model ({bytes}) to make lyrics on this device." and Download (`DownloadSpeechModel { id }`) |
| `Unavailable { reason }` | the reason |

The plugin's plan is asked for again whenever the plugin, its settings or its
sign-in change, Pro starts or stops, or a model arrives or goes. Recognition
on this device uses `Config::speech` (`jf_speech::recognizer()` in apps built
with Whisper; without one the on-device mode is `Unavailable`), with models
in `<data>/speech-models/` (`Config::speech_store` replaces the store). The
consents are kept in `<data>/ai-lyrics-consents.json`. When the plan says
`automatic`, each song that starts without synced lyrics of its own (and
without made ones) gets a job, once per queue entry.

`MakeLyrics { song: SongRef::Current | SongRef::Library { id } }` queues a job
(it fails with the reason while `need` is not `Nothing`, for songs that
play elsewhere or only open in another app, and, from v0.1.0, for songs of a
source whose content policy sets `ai_processing = false`: "{Service} doesn't
allow AI features to use its songs"; the automatic mode skips them). `jobs`
lists waiting and running
jobs and the newest finished ones, oldest first: `LyricsJob { id, title,
artist, uid (the queue entry, when made for the song playing), library_id,
stage }`. One runs at a time. `stage`: `Waiting`, `ReadingAudio`, `Sending {
origin }`, `Recognising { fraction }` (0–1), `TimingWords`, then `Done`,
`Failed { message }` ("Couldn't make lyrics: {message}", Try Again sends
`MakeLyrics` again) or `Cancelled`. `CancelLyrics { job }` stops one.

Made lyrics are kept in `<data>/made-lyrics/` and used whenever the song's
own lyrics are missing or unsynced: the `Lyrics` slice then has `source:
LyricsSource::Made { plugin, engine }` ("Made by AI Lyrics · {engine}").
`DeleteMadeLyrics { song }` deletes them (ask first, ui.md).

`models` lists the on-device models (`SpeechModelState { id, name, bytes,
state }`, `state`: `NotDownloaded`, `Downloading { fraction }`, `Ready`,
`Failed { message }`); `DownloadSpeechModel { id }`,
`CancelSpeechModelDownload { id }` (keeps what came, to resume) and
`DeleteSpeechModel { id }`. From v0.2.0 the list is also where a model is
chosen (`ChooseSpeechModel { id }`), and each row says what it is good at, what
it needs, whether it suits this device (`Config::computer`, which the FFI fills
in) and whether it is in use: [`models.md`](models.md). `consents` lists `AudioConsent { plugin, origin
}`; `RevokeAudioUpload { plugin, origin }` is Stop Allowing.

## The look (ADR-0020)

The `Look` slice holds resolved values, so apps apply one thing:
`corner_scale` (radii ×, 0–2), `glass` (glass alpha and blur ×, 0–1;
Reduce Transparency and the Transparency setting still win), `aurora` (the
field's strength, 0–1), `typeface` (`System`, `Rounded`, `Serif`, `Mono`: the
platform's own faces), `text_scale` (every type size ×, 0.85–1.30),
`density` (spacing × 0.8, 1.0, 1.2), `lyrics_weight`,
`lyrics_highlight` (`Artwork`, `Accent`, `Custom { rgb }` as `0xRRGGBB`),
`sidebar` (the places shown, in order; Settings is never listed and always
shown), `home` (Home's sections, in order), `now_playing` (`Stage`,
`Artwork`, `Lyrics`), `mini_player` (`Bar`, `Compact`, `Floating`),
`vinyl` (v0.1.1), `customized` and `plugin`. With `customized` false every
value but `vinyl` is the Luminous default (`LookSnapshot::defaults`): 1, 1,
the token `field.aurora-strength` (0.75), System, 1, Standard, Bold,
Artwork, all eight places in the ui.md order, Summary, Recently Added,
Recently Played, Most Played, Stage, Bar. The core asks the active
appearance plugin (the first enabled one) when it loads and after its
settings change, checks the answer, and returns to the defaults while Pro
is off.

* **No glow** (v0.1.1, ADR-0038 §1): `lyrics_glow` is gone. The host drops
  a plugin's `lyrics-glow` (the WIT record keeps the field so plugins for
  API 1.2–1.7 still load); lyrics are drawn crisp, with no glow, blur,
  shadow or scale.
* **`vinyl`** (v0.1.1, ADR-0038 §4): `Settings::vinyl` while Pro is active,
  false without Pro, with or without an appearance plugin, so it is the one
  value that may be true while `customized` is false. A change of the
  setting or of Pro sends a new `Look`.
* **`mini_window`** (v0.1.2, ADR-0049): the mini player's window, below. It
  follows the settings with or without an appearance plugin, and the look's
  corners and text size.

* **`shortcuts`** (v0.1.2, ADR-0052): the platform's commands with the keys they
  have now, below.

* **`lyrics_weight`, `lyrics_highlight`, `lyrics_typeface`, `lyrics_font_family`** (v0.2.0,
  ADR-0059): what to draw lyrics with, below.

### The lyrics' look (v0.2.0, ADR-0059)

`Settings` has what the person chose in the lyrics' menu or in Settings, and the `Look` slice what to
draw:

| `Settings` | | Draw |
| --- | --- | --- |
| `lyrics_scale` | 0.6 to 2.0 in steps of 0.05 (the core keeps it there), 1 by default | Now Playing's line, translation and romanization sizes × it |
| `lyrics_font` | `None`: the app's own; `system`, `rounded`, `serif`, `mono`, or a family on the device (1–128 characters) | `LookSnapshot::lyrics_font_family`, else `lyrics_typeface` |
| `lyrics_weight` (Pro) | `None`: as the look says | `LookSnapshot::lyrics_weight` |
| `lyrics_colour` (Pro) | `None`, or `Artwork`, `Accent`, `Custom { rgb }` | `LookSnapshot::lyrics_highlight` |
| `word_by_word`, `word_rise`, `word_grow` | on | the effects on a word being sung (ui.md); `LyricTimeline::word_held` marks the words that grow |
| `word_estimate` | off | nothing: the `Lyrics` slice comes again with words in lines that had none, `LyricsSnapshot::estimated` set |

They are looks: `TrySettings` tries them, a weight or a colour as a Pro look. The lyrics' menu sends `SetSettings`
at once instead. Until v0.1.2 the weight and the colour were Customize's settings; the core reads what it had once, at the
first start of v0.2.0, and makes it the app's.

### Shortcut keys (v0.1.2, ADR-0052)

`LookSnapshot::shortcuts` lists the platform's commands (`ShortcutCommand`) in the
order to show them, each with its `group`, its `chords` (the first is the one to
show) and whether they were `changed`: 31 on desktops, 30 on the web, none on
phones. It is always filled: the platform's own keys, or with Pro and Customize
the ones the person recorded, also while they are tried. Three queries go with it:

* `shortcut_for(press, typing)`: the command a key press is for, or none. An app
  asks it for every key press and has no table of keys of its own.
* `plugin_shortcuts(plugin, settings_json)`: the rows of a plugin's shortcut
  settings, with the keys those settings give.
* `choose_shortcut(plugin, settings_json, command, choice)`: what comes of a key
  pressed in such a row (`Waiting`, `Done` or `InUse` with the settings to change,
  `Refused` with the reason, `Cancelled`), and of Use Default. It stores nothing.

Schema profile 1.7 adds `"format": "shortcut"` with `x-jf-command`, and 64
properties in a schema instead of 32. The guide for the apps is
[`shortcut-keys.md`](shortcut-keys.md).

### The mini player's window (v0.1.2, ADR-0049)

`LookSnapshot::mini_window` (`MiniWindow`) is the small window with every
length resolved, in points (Windows and the web: px at 100 %): `width`,
`height` and the `limits` for dragging it (`square`: both stay equal);
`corner`, `padding`, `end_padding`, `inset`, `cover`, `cover_corner`, `gap`;
`lines` (`One`: "Title · Artist"; `Two`: the line being sung takes the
artist's place while there is one; `Three`: it has its own) and `lyrics` (it
has a place); the text sizes `title`, `second` and `lyric`, before
`text_scale`; the buttons `play`, `skip`, `glyph` and `close`, and `close_at`
(`Corner`, `End`, `Top`); `progress` (`Line` along the bottom, `Ring` along a
circle's edge), `progress_width` and `progress_inset`; and `hide_at_edge`
(the setting, with Pro active). An app has no number of its own for this
window.

Four pure functions of the FFI (and `mini_window_sized` of the web core) do
the rest, on `WindowRect { x, y, width, height }`, y downwards, and
`WindowScreen { bounds, work }` (`work` without the menu bar, the Dock or the
taskbar); macOS turns its coordinates over before and after:

* `mini_window_sized(window, width, height)`: the window at the nearest size
  its layout can have, with every part of it. Draw it while the person drags
  the window's edge; when they let go, save `size: Custom` with its `width`
  and `height` (`SetSettings`).
* `mini_window_dock(window, screens)`: whether a window dropped there hides
  at an edge, and then `WindowDock`: the `edge` (`Left`, `Right`, `Top`), and
  where the window is `shown`, `hidden` and leaves its `tab`. Ask it when a
  move ends, the size changes or the displays do, and only while
  `mini_window.hide_at_edge`. Never the bottom, an edge with something of the
  desktop's own, or one another display goes on past.
* `mini_window_first_place(width, height, screen)`: where it opens the first
  time (the top corner at the end). Later the app opens it where it was, a
  place each app keeps itself.
* `mini_window_resized(window, width, height, screens)`: where it goes when
  its layout or size changes: the sides nearest to the screen's stay.

From v0.1.1 (ADR-0039) the slice also carries:

* `font_family`: the font for the whole interface, lyrics included: the
  family the appearance plugin's font setting names (Customize's Typeface,
  schema profile 1.6, read with `SettingsSchema::font_family`), or none for
  `typeface`. Draw it where the device has it, with the system's font in its
  place where it is missing; `typeface` stays the preset (System for a
  family).
* `glass_style` and `glass_recipe`: `Settings.glass_style` while Pro is
  active, else Standard, and how it draws Misty's grades
  (`jf_palette::glass_recipe`): `alpha` (each grade's tint alpha ×, at most
  1, before the Transparency setting: `jf_palette::styled_alpha`), `blur`
  (each grade's blur radius ×), `saturation` (behind the glass; Misty's is
  1.75), `tint` (the theme colour `glass-styles.smoke`, `.milk` or `.deep`
  whose colour tints every grade, or none) and `thickness` (steps thicker or
  thinner, for materials that come in thicknesses). Settings, not the
  plugin's: they apply whether or not the look is customized.
* `backdrop`: the Now Playing backdrop to draw (Fluid reads as Artwork while
  Pro is off), and `fluid` while it is Fluid: the motion and four glows, each
  with its colour (an index into `ThemeSnapshot.fluid_*`, 0 the base), rest
  (`x`, `y`), `radius`, `period_ms`, `travel_x`, `travel_y`, `pulse`,
  `phase_x`, `phase_y` and `path` (eight keyframes of the curve). At `t` ms a
  glow moves by `dx = travel_x · cos(2π·t/period_ms + phase_x)`,
  `dy = travel_y · sin(4π·t/period_ms + phase_y)` (shares of the longer side)
  and scales by `1 + pulse · sin(2π·t/period_ms + phase_y)`; the stops
  (`jf_core::FLUID_STOPS`) are the colour's alpha × 1, 0.78 at 35 %, 0.26 at
  70 % and 0 at the edge. `jf_core::fluid_offset` evaluates it.

The core publishes the slice again when Pro, the glass style, the backdrop,
the Fluid motion or the vinyl choice change. JSON from an app built before
these fields reads with no font, Standard glass, the Artwork backdrop, no
Fluid and no vinyl record. While looks are tried (ADR-0046) the slice
resolves from the tried settings and the tried plugin's look, and shows a
tried glass style, backdrop or plugin look without Pro; see "Trying looks".

**Plugin settings in the app's language** (API 1.2):
`localized_settings_schema(plugin, language)` returns the plugin's schema
text with its translations for a BCP 47 tag (`zh-Hans`, `zh-TW`, `ja-JP`;
English where a word is missing), the settings in the plugin's order. Render
forms from it rather than from `settings_schema_json` once the app has a
language other than English. Schema profile 1.2 adds `"format": "color"`
(`#RRGGBB`, a colour well), sliders (`minimum` and `maximum`, `multipleOf`
the step), ordered checklists (`"type": "array"` with `items` and
`uniqueItems`; the value lists the shown items in order), `oneOf` choices
with titles, and `x-jf-group` headings (consecutive properties with the same
group together); profile 1.6 (plugin API 1.6, v0.1.1) adds `"format":
"font"` (one of the `oneOf` presets or an installed font's family name, at
most 128 characters; render it as a searchable list of the presets and the
device's families); `docs/plugins/authoring.md` has the details.

## Now Playing's names (v0.1.1, ADR-0038 §3)

`NowPlaying::artists` (and `RemoteSnapshot::artists`) is the artist line in
pieces, `ArtistLink { text, page: Option<ItemRef> }`: joined, the texts are
the line as shown; a piece with a `page` is a link. `album_page:
Option<ItemRef>` is the album's page.

* **Library songs:** each of the track's artists (as the scan split the
  tag: `;`, ` / `, `feat.`…; `jf_library::rules::artist_pieces`) links to
  `ItemRef::Artist { id }`, the words between them plain; `album_page` is
  `ItemRef::Album { id }`.
* **Source songs:** the primary artist (the name before the first separator
  merging knows) links to `ItemRef::Source { item_kind: Artist }` when the
  plugin gave `artist-id`, the other names are plain; the album links to
  `ItemRef::Source { item_kind: Album }` when it gave `album-id`.
* **Files**, and a song without ids: plain text (one piece, or none without
  an artist).

Apps draw the pieces and open each page with their own navigation, closing
Now Playing.

## Jellyfesh Pro (ADR-0021, ADR-0032, ADR-0043, ADR-0054)

The `Pro` slice: `active`, `source` (`None`; `Preview`: "Pro features are
free in this preview build."; `Store { store }`: "Jellyfesh Pro ·
Purchased"; `Code { suffix }`: a code from the owner's list), `preview` (a
Pro Preview build), `stores` (where this build can sell Pro: show Buy and
Restore Purchases only for these), `codes` (show Enter Code… only when true:
App Store and Google Play builds sell Pro only through their store, and
`EnterCode` fails there), `code` (the code kept on this device, below),
`entering` (Enter Code is reading the list: Activate reads "Checking…"),
`code_error` (why the last code entered was refused: `Malformed`,
`NotListed`, `Offline`, `Unavailable`, `Invalid`, and from v0.1.1 `Limit`
(the Pro server has the code signed in on as many devices as it allows;
`devices_in_use` says how many) and `Expired`; the apps word them, ui.md)
and `signs_in` (v0.1.1: a code signs this device in with a Pro server, so
Settings says what entering a code sends; from v0.1.2 it follows the owner's
list and may change while the app runs) and `sign_in` (v0.1.2, ADR-0054: the
offer to sign this device in, below). Sources, strongest first: a Preview build,
an active store entitlement, a code that is on.

**Store builds** (`Distribution::AppStore`, `MicrosoftStore`, `GooglePlay`;
ADR-0021 §4): `SourcesSnapshot::can_install_plugins` is false, so hide
Install from File… and Allow Unofficial Plugins; the core refuses
`InstallPlugin` and `AllowCommunityPlugins` and keeps
`Settings::allow_community_plugins` off (bundled official plugins still
install and update; bundled community ones never install). They have no update check (`UpdateSnapshot::supported` is false).

* **Codes** are 20 Crockford base32 characters, shown
  `XXXXX-XXXXX-XXXXX-XXXXX`; case, spaces, dashes and their look-alikes do
  not matter, and `O`, `I` and `L` read as `0`, `1` and `1`. The owner
  lists them, as SHA-256 hashes only, in a signed list on the repository's
  `pro-codes` branch (the controller, `website/admin/`; ADR-0032 §2).
  `EnterCode { code }` reads the list and keeps the code only when it is
  listed (`entering` meanwhile); a refusal sets `code_error`, fails the
  command and leaves any earlier code as it was. The code goes to the
  keystore (`jellyfesh/~pro-code`, which no plugin can name) and what its
  checks said to `<data>/pro-code.json` (its hash and last group, never the
  code). `RemoveCode` forgets both. `CheckCode` checks now (Check Again).
* `code: Option<ProCodeStatus { suffix, state, checked_at_ms, until_ms,
  problem, check_at_launch, expires_ms, signed_in }>`. `state` is `On`
  (listed at the last check, or the controller's switch is off), `Checking`
  (a check is running and the code isn't On), `Unchecked` (the last check
  failed: Pro stays on until `until_ms`, 14 days after the last successful
  check, `checked_at_ms`, never past the expiry), `Paused` (checks have
  failed for 14 days: Pro is off until one succeeds), `Removed` (no longer
  listed: Pro is off, and comes back if the code is listed again), and from
  v0.1.1 `Expired` (past `expires_ms`: Pro is off, offline or not, and
  comes back if the owner extends it) or `SignedOut` (the owner signed this
  device out, or the server no longer knows it: Pro is off until the code
  is entered again). `expires_ms` is
  when the code stops working, if it has an expiry; `signed_in` says the Pro
  server signed this device in. `problem` says why a check failed: `Offline`, `Unavailable`
  (no list, or one older than a list already read) or `Invalid` (it didn't
  verify). `check_at_launch` is the switch as the newest list said.
* **The launch check** (ADR-0032 §3): while the switch is on, every start of
  the core checks the code in the background; start-up never waits. After a
  failed check the core tries again when `SetNetworkState` reports the
  network back, at most every 6 hours while it runs, and on `CheckCode`; a
  grace period that ends while it runs pauses Pro then. While the switch is
  off nothing is checked or revoked and the last answer holds, with no
  14-day limit; the list is read at most once a day, only for the switch.
  Without a code the core never reads the list. The request is a plain GET
  with no code, hash or identifier (`User-Agent: jellyfesh/<version>`).
* **The Pro server** (v0.1.1, ADR-0043), in builds made with
  `JF_PRO_SERVER_URL` and `JF_PRO_SERVER_KEYS`: `EnterCode` signs this
  device in with `POST /v1/activate`, the launch check is `POST /v1/check`
  and `RemoveCode` sends `POST /v1/leave` (best effort). Each sends the
  code's hash and proof (never the code), this installation's random ID
  (kept in `pro-code.json`), a nonce, and `Config::device`; the answer is
  signed by the server's key and must repeat the nonce, hash and ID. While
  the switch is off the core reads only the list, once a day, and sends
  the server nothing. Builds without the two variables read the list as in
  v0.1.0 and send nothing about the device.
* **The list names the server** (v0.1.2, ADR-0054): a format 2 list may hold
  `server { url, keys }`, covered by its signature. The newest list's server wins
  over the one built in, which is the fallback while no list names one, so the
  owner sets a server up, moves it or stops it without a release. Only a
  signed-in device asks it, every other one asks the list. A server that does not
  answer is looked up in the list first.
* **`sign_in: Option<ProSignIn { until_ms, needed, prompt, signing_in, error,
  devices_in_use, code_needed }>`** (v0.1.2): a code entered before there was a
  server works on, and the core offers to sign the device in; it never does it by
  itself. `prompt`: show the offer once, now. `SignInDevice` signs in,
  `PutOffSignIn` is Not Now. Pro pauses at `until_ms`, 14 days after this device
  first read a list that names a server; from then on `needed`. What an app shows,
  when, and the words: [`sign-in-this-device.md`](sign-in-this-device.md).
* `Config::pro` (Rust) holds Preview, the public keys, the list's address,
  the Pro server's address and keys (`server_url`, `server_keys`) and the
  clock the check reads (tests set their own);
  `ProConfig::for_this_build()` is what the release was built with
  (`JF_PRO_PREVIEW=1`, `JF_LICENCE_PUBLIC_KEYS`, and `JF_PRO_CODES_URL`, else
  `https://raw.githubusercontent.com/$GITHUB_REPOSITORY/pro-codes/pro-codes.json`;
  `JF_PRO_SERVER_URL` and `JF_PRO_SERVER_KEYS`, both or neither).
* `Config::device` (`CoreConfig.device` over FFI, optional):
  `DeviceDetails { platform, os, model }`, what the Pro server is told
  about this device: the platform (`macos`, `windows`, `linux`, `android`,
  `web`), the system and version ("macOS 15.2", "Windows 11 (10.0.26100)")
  and the model ("Mac14,2", "Microsoft Surface Laptop 7"), never the name
  the person gave the device. Texts are cut to 64 characters; the core adds
  the Jellyfesh version.
  A licence key kept by a beta (`pro_licence_key`) is forgotten at start.
* Store builds report what their store says with
  `Core::set_store_entitlement(StoreEntitlement { store, product, active,
  transaction })` (product `org.jellyfesh.pro`, `pro` on Google Play) at
  start and on every change.
* While Pro is inactive, Pro plugins (`PluginSummary::requires_pro`) stay
  installed, their settings and sign-in work, and their Pro calls answer
  "needs Jellyfesh Pro": AI Lyrics' `need` is `Pro` and the look is the
  default. Turning Pro off stops lyrics jobs; nothing is deleted.

`PluginSummary::kind` is `Source` or `Extension` (plugins that make lyrics or
change the look and offer no music: Settings › Extensions, not Sources);
`permissions` lists the host imports the manifest declares (`audio`,
`speech`) for the install screen; `discover`, `details` and `comments` say
which Discover, details and comments the source offers.

## Updates (ADR-0021 §5)

The `Update` slice: `supported` (direct downloads: show Check for Updates
and its setting), `checking`, `available` (`UpdateInfo { version, url }`:
"Jellyfesh {version} Is Available" and View Release opening `url`),
`last_checked_ms`, `auto` (checks run by themselves: supported and
`Settings::check_for_updates` on) and `error`. The core checks GitHub's
releases at most once a day while `auto` (the time of the last check is kept
in `<data>/update.json`, so restarts do not check again within the day; a
failed check counts too), and on `CheckForUpdates`, which other builds refuse.
A full release (0.1.0 or later, with no pre-release part) is offered only
newer full releases: GitHub pre-releases and versions with a pre-release part
(`0.1.1-beta.1`) don't count. A pre-release (a version with a pre-release
part, or any 0.0.x) is offered pre-releases and full releases alike. Drafts
never count. Nothing is downloaded or installed, and the request carries
nothing about the person.

## Streaming quality (ADR-0026)

`Settings::streaming_quality` is the level asked of sources: `Auto` (Lossless,
or High while the network is metered), `Master` and `HiRes` (v0.0.10, plugin
API 1.4; ADR-0029 §2), `Lossless`, `High`, `Normal`, `Low`.
Apps report the network with `SetNetworkState { online, metered }` at start
and on every change (Android always; Windows when it says a connection is
metered; the others may send `online` alone); until then the core takes the
network as online and not metered.

The core passes the level to the plugin's `resolve-stream`, fitted to the
levels the plugin offers (`content_policy.qualities`: the level itself, else
the best one below it, else the lowest offered). A plugin built before API
1.4 knows four levels: the host asks it for Lossless instead of Hi-Res or
Master. Changing the setting
reopens the playing source song where it is, at the new level (the listen
goes on: no new play or history entry), and the next song is resolved again;
a network change under `Auto` applies from the next song. A URL refreshed
while a song plays keeps the level it started with.

The plugins' own Streaming Quality settings went in v0.0.8 (Jellyfin,
Subsonic, NetEase and the community NetEase and QQ Music plugins). On the
first start of v0.0.8 the core reads them before the new plugin versions drop
them: when every plugin that set a fixed level agrees, that level becomes
`streaming_quality`; otherwise it stays `Auto`. This happens once.

`NowPlaying` carries the quality menu:

* `qualities`: the levels to offer for what plays, in the menu's order:
  `Auto`, then the source's levels best first (the plugin's
  `content_policy.qualities`: `Master`, `HiRes`, `Lossless`, `High`,
  `Normal`, `Low`). Check `Settings::streaming_quality`.
* `quality_note` when `qualities` is empty: `FilesPlayAsTheyAre` ("Files play
  as they are.": library songs, files, downloads) or `SetInService { service
  }` ("Quality is set in {service}.": a source that offers no levels).
  `RemoteSnapshot::quality_note` is `SetInService` while a remote session
  runs (Spotify).
* `quality_level`: the level the playing stream was asked for (`Auto`
  resolved and fitted to the source's levels); `None` for files.
* `quality` (`AudioFormat`) has the format line's facts ("FLAC · 24-bit · 96
  kHz", "AAC · 256 kbit/s"): what the decoder found, with the plugin's codec
  and bitrate hints filling in what it does not say.

`PluginSummary::qualities` lists a source's levels for Settings.

## Search by source (ADR-0024 §4)

Every `SearchUpdate` is one source's section: `items` (the All tab's rows),
`merged` and `groups`.

* `merged` true: the library and the sources whose terms allow merging, as
  before (From Your Sources): `items` less what an earlier section shows, with
  `also_in`.
* `merged` false: a source whose terms forbid merging (Spotify, QQ Music),
  searched with `SearchScope::All` too: `items` are all its results, never
  de-duplicated and never shown beside other rows. The All tab links to its
  own tab ("Results from Spotify").
* `groups`: the source's own results kind by kind (`SearchGroup { kind,
  items, next, total }`: Songs, Albums, Artists, Playlists), for its tab.
  Each kind is asked of the source on its own, 20 at first, so every group
  has its own `next` and `total`. From v0.1.0 (ADR-0037) the section comes as
  each kind answers, the songs first, and grows as the others do (or with
  what came by the deadline); a kind that fails leaves the others. Show the
  latest update per `source`: a section can come several times before `done`.
  A newer search drops the calls of the one before that have not started,
  and a search of the same words within a minute shows the sources' last
  answers at once, then their fresh ones.
  `next` is Show More's cursor: `SearchMore { plugin: source, kind, cursor }`
  answers with `Event::SearchPage(SearchPage { request, query, source, kind,
  items, next, error })`; add `items` to the group and keep `next`. Show More
  continues the newest search.

## Sources' likes and playlists (ADR-0024 §2)

The `SourceLibrary` slice lists every enabled, signed-in source with the
`library` capability (`PluginSummary::library`): `SourceLibrary { plugin,
name, attribution, lists }`, each `SourceLibraryList { part, entries, total,
next, refreshed_at_ms, loading, error }` in the order `LikedSongs`,
`LikedAlbums`, `LikedArtists`, `Playlists` (lists a source does not keep are
left out). An entry is `SourceLibraryEntry { item, owned, songs_listed }`:
play and browse `item` like any source item; a playlist with `songs_listed`
false shows "{Service} lists this playlist's songs only in {Service}." and
plays as a whole.

* `RefreshSourceLibrary { plugin }` (`None`: every source) when Favourites or
  Playlists opens, or is returned to after ten minutes; the core never polls.
  The lists come from a cache on disk at once, with `refreshed_at_ms` ("Updated
  5 minutes ago"), and show `loading` until each list's first page (up to
  100) is in; a list that fails keeps the cached entries with its `error`.
  The cache (`<data_dir>/source-library/<plugin>/<account>.json`) holds each
  list's first page as the plugin gave it, per account; a source's lists go
  when it signs out or is uninstalled, an account's when it signs out.
  Switching accounts shows that account's kept lists at once and refreshes
  them. From v0.1.0 (ADR-0037) a source that keeps nothing (`library_storage
  = "none"`) has its lists in memory only (none after a restart; a file an
  earlier version wrote for it is deleted at start), and no list shows past
  its source's `metadata_ttl`.
* `SourceLibraryMore { plugin, part, cursor: next }` answers with
  `Event::SourceLibraryPage { request, plugin, part, entries, next, error }`.
* `SavePlaylistCopy { plugin, id, name }` makes a Jellyfesh playlist of the
  source playlist's songs (as the source's items), answered by
  `PlaylistCreated`.

## Downloads (ADR-0025)

Sources with `PluginSummary::download` (Jellyfin, Subsonic/Navidrome, and
community plugins that declare it) offer Download. A community plugin
downloads while Allow Unofficial Plugins is on, with no question of its own:
the switch's one warning covers downloads (ADR-0033, amending ADR-0029 §3).
Only songs
the source lists as playable download; a community file that is not plain
audio fails with `DownloadError::Protected { service }`, and one shorter
than half the song's listed length with `Preview { service }`.
`DownloadItem::source` names the source each download came from.
`Download { target, choices }` takes `DownloadTarget::Track { track }` (a
`TrackRef::Source`) or `DownloadTarget::Collection { plugin, id, item_kind }`
(an album or playlist), and from v0.1.1 the Download sheet's `choices`
(ADR-0041; `None`, or a command without them, downloads with the settings
as they are when it starts). `DownloadChoices { folder, quality,
add_missing_tags, tags, save_lrc_files, save_cover_image, use_next_time,
dont_ask_again }` is one download's folder (`None` keeps the settings'), its
quality and what it includes; `DownloadChoices::from_settings` gives the
sheet's first choices, `applied_to(settings)` what one download uses (the
name template, `wifi_only` and `at_once` stay the settings'), and
`settings_after(settings)` the settings that `use_next_time` or
`dont_ask_again` keeps (`dont_ask_again` also turns `ask_each_time` off).
The core keeps them once the source can download, saved and published as
`SetSettings` would. Each download keeps its choices in `downloads.json`
until it finishes (Try Again uses them); a failed download asked again
takes the new ones. A folder chosen this way becomes a library root, as the
downloads folder does. In Rust `choices` is an `Option<Box<DownloadChoices>>`,
which keeps `Command` small; the FFI carries a plain optional record.
The `Downloads` slice: `folder` (the person's folder,
else `Config::downloads_dir`, the app's default `Jellyfesh` folder in Music,
else one the core works out), `items` (in progress in queue order, then the
finished ones by album), `bytes_used` and `paused` (`Offline`, or `Metered`
with Wi-Fi Only on). A `DownloadItem` has `id`, `track` (`SourceTrack`),
`state` (`Queued`, `Downloading`, `Done`, `Failed { error }`), `bytes_done`,
`bytes_total`, `path`, `library_id` and `original`. `DownloadError`:
`NotAllowed { service }` ("Your {service} server doesn't allow downloads for
this account."), `NotOffered { service }`, `Network`, `Storage`, `Other`
(with a `message`), and from v0.0.10 `Preview { service }` ("{service} only
lets your account play a preview of this song.") and `Protected { service }`
("{service} sent a protected file, which Jellyfesh doesn't download."). `CancelDownload`, `RetryDownload`, `RemoveDownload`
(deletes the file; ask first) and `RemoveAllDownloads` (ask first) take an
item's `id`. `SourceItem::downloaded` and `TrackRow::downloaded` mark source
songs with a finished download (they play the file, offline too).

The queue runs at most `DownloadSettings::at_once` downloads together. It is
kept in `<data_dir>/downloads.json` and goes on after a restart; downloads
resume with HTTP ranges (a `.part` file beside the song), retry network
errors with backoff, and wait while `paused`. A refusal is `NotAllowed`: the
plugin's `unsupported`, an HTTP 401 or 403, or a JSON or text answer where
audio should be (Subsonic answers its error 50 that way). A finished file
joins the library: the downloads folder becomes a library root, and the
item's `library_id` follows once it is scanned.

Tags (ADR-0034 §3): converted files get the checked `DownloadSettings::tags`
(the song's title, artist, album, album artist, track, disc and year, the
genre from the source's `details`, the cover at 600 px, the lyrics, synced
ones as LRC text), written over the server's own, and lose the unchecked
ones. Originals stay byte for byte unless `add_missing_tags` is on; then
they gain only the checked tags they lack. A file nothing changes in is not
written. `save_lrc_files` writes the lyrics beside the song as an `.lrc`;
`save_cover_image` saves the source's cover (asked at 1200 px, never
re-encoded) as `cover.<ext>` in the album's folder, or named after the song
when the template gives albums no folder, and never replaces a file there
(a folder's own `cover`, `folder`, `front`, `album` or `artwork` image
counts). A download remembers the files it saved beside its song:
`RemoveDownload` deletes them with it (an album's cover goes with the last
download in its folder) and `RemoveAllDownloads` deletes them all.

File names follow `DownloadSettings::name_template`; `download_preview(template)`
gives the live preview ("Album Artist/Album/01 Title.flac"). The template and
the safe-name rules are `jf_plugin_model::filenames` (`render`, `safe_part`,
`file_name`, `unique_file_name`), shared with Jellyfesh Web. From v0.1.0 the
name picker (ADR-0034 §1) draws `download_template(template)`: a
`DownloadTemplate { parts, issues, valid, preview }`, its `TemplatePart`s
(`Field { field: TemplateField }`, `Folder`, `Separator { separator:
TemplateSeparator }` (`Space`, `Dash` " - ", `Dot`), `Text { text }`) and
`TemplateIssue`s, errors first (`Empty`, `UnknownField { name }`,
`Unclosed`, `EmptyFolder`, `EndsWithFolder`; `NoTitle` is a warning). Apps
save a template only while `valid`. `edit_download_template(template,
edit)` applies a `TemplateEdit` (`Add { part }` at the end, `Remove {
index }`, `Move { from, to }`) and returns the new template.

## The local network (Android SDK 37)

`PluginSummary::local_network` says a source's server (the address the person
typed) is on the local network, so Android apps targeting SDK 37 ask for
`ACCESS_LOCAL_NETWORK` before using it; `address_is_local(address)` answers
the same for an address not saved yet (Add a Source). The rule is Android's:
IPv4 10/8, 172.16/12, 192.168/16, 100.64/10 and link-local 169.254/16; IPv6
link-local fe80::/10 and unique local fc00::/7; multicast and broadcast;
`.local` names. Loopback is not local; other host names count as not local
(they would need a DNS lookup).

## Status in this release's development

v0.2.0: the types and commands of the sections above are the contract. New: the lyrics' look and words one by one (ADR-0059),
`animations` (ADR-0056), `proxy` and `set_system_proxies` ([`proxy.md`](proxy.md)), `set_language` (ADR-0055), accounts
([`accounts.md`](accounts.md), ADR-0057) and more on-device models ([`models.md`](models.md)). `lyrics_size` is gone.

v0.1.2: the types and commands of the sections above are the contract. New in
v0.1.2: where the lyrics stay (`LyricTimeline::place`, `LyricsBar::current`
and `dots`; ADR-0051); the settings `opening_animation` (ADR-0047),
`plugin_guide_seen` (ADR-0048), `navigation` and `home_layout` (ADR-0050) and
`lyrics_gradual` (ADR-0051); the mini player's layout, shape, size and
edge (`LookSnapshot::mini_window` and its functions; ADR-0049); and the
shortcut keys (`LookSnapshot::shortcuts`, `shortcut_for`, `plugin_shortcuts`,
`choose_shortcut`, plugin API 1.7; ADR-0052); and the Pro server the list names
(`ProSnapshot::sign_in`, `SignInDevice`, `PutOffSignIn`; ADR-0054); and waits
instead of errors when a source is busy (`CollectionLoadingUpdate::notice`;
ADR-0053).

v0.1.1: the types and commands of the sections above are the contract, and
all of them are implemented. New in v0.1.1: Now Playing's names
(`NowPlaying::artists` as `ArtistLink`s, `album_page`; ADR-0038 §3), the
record (`Settings::vinyl`, `LookSnapshot::vinyl`; ADR-0038 §4) and lyrics
without a glow (ADR-0038 §1); the looks (`LookSnapshot::font_family`,
`glass_style` and `glass_recipe`, the `Fluid` background with
`fluid_motion`; ADR-0039); Radio's reach (`Settings::radio_explore`,
`RadioExplore`, and the second hop; ADR-0040); the Download sheet's choices
(`Command::Download`'s `choices`, `DownloadChoices`) and
`DownloadSettings::ask_each_time` (ADR-0041); the welcome guide's
`welcome_seen` (ADR-0042); the Pro server, expiry dates and device limits
(`Config::device`, `ProConfig::server_url` and `server_keys`,
`ProCodeStatus::expires_ms` and `signed_in`, `CodeState::Expired` and
`SignedOut`, `CodeError::Limit` and `Expired`, `ProSnapshot::devices_in_use`
and `signs_in`; ADR-0043); and `Refresh` with `RefreshPage` and
`Event::Refreshed`, `Collection::LikedSongs`, and a Shuffle's gathering with
`Event::CollectionLoading` and `CancelCollectionLoading` (ADR-0044).

v0.1.0: the types and commands of the sections above are the contract, and
all of them are implemented: Jellyfesh Pro codes in place of licence keys
(`EnterCode`, `RemoveCode`, `CheckCode`, the `Pro` slice's `codes`, `code`,
`entering` and `code_error`; ADR-0032), Allow Unofficial Plugins
(`AllowCommunityPlugins`, `SourcesSnapshot::community_warning`; ADR-0033),
the download settings (`add_missing_tags`, `tags`, `save_cover_image`,
`download_template` and `edit_download_template`; ADR-0034), Radio
(`StartRadio`, `StopRadio`, the `Radio` slice; ADR-0035), AI Sorting and AI
Lyrics leaving out songs whose source sets `content_policy.ai_processing =
false` (plugin API 1.5), the QR code beside a code (`AuthStep::ShowCode`'s
`qr`; ADR-0036), and the `artist(id)` query, search sections sent as each
kind answers and `Discover` answering twice (ADR-0037).

v0.0.10: the types and commands of the sections above are
the contract, and all of them are implemented: several accounts per source,
Master and Hi-Res (plugin API 1.4), downloads from community plugins after
their warning, Blurred Cover and Panel Material, the community plugin update
notice, library rows' `artwork_hash`, CSV playlists, For You and AI Sorting.

v0.0.8: the settings, `SetNetworkState`, `Collection::Source`
with its kind, search sections (`merged`, `groups` with
per-kind cursors from 20-per-kind queries), `SearchMore`, the quality menu's fields and the
level asked of sources, the local-network flag and the downloads folder.
The sources' likes and playlists work (the cache, paging and Save as
Playlist), and so do downloads (the queue, the library link and offline
playback).

New in v0.0.7: AI Lyrics, the look, Jellyfesh Pro and store builds, the
update check, Discover, details and comments, source pictures through the
core, the quality label and resuming playback on launch, as described above.

Available since v0.0.6: everything from v0.0.2, `PlayCollection`/`EnqueueCollection`
for albums, artists, playlists, favourites, track lists and source
containers, playlists, favourites, play statistics, artist pages,
thumbnails, folder watching, crossfade, output-device switching,
`SetSettings`, `SetMuted`, `RefreshDevices`, and every source command
(plugins, sign-ins, unified search, browsing, playing source tracks).
Code UIs against the behaviour described here.

## CSV playlists

ADR-0031 §1. `ImportPlaylist { path }` with a `.csv` file, and
`export_playlist(id, path)` with a path ending `.csv`.

* **Export** writes UTF-8 with a byte-order mark (Excel needs it to read
  UTF-8) and CRLF line ends: `Title,Artist,Album,Duration,ISRC,Source,Link`,
  then every entry in order. A source's song fills Source (the source's
  name) and Link (when the plugin has a link template). Library songs and
  files leave both empty: no paths. Any other extension writes M3U8 as
  before.
* **Import** reads files from other apps too (Exportify, TuneMyMusic,
  Soundiiz, spreadsheets saving `;`, UTF-16 text). Each row is found by its
  link, then its ISRC in the library, then its title and artist in the
  library, then by searching the ready sources that play in Jellyfesh (not
  remote ones). A found song matches the title and the main artist, and the
  length within 3 s when both are known. A row without an artist is found
  only by link or ISRC.
* **Events.** `Event::PlaylistImport(PlaylistImportUpdate { request, name,
  total, done, found, searching, finished, playlist, missing })`:
  * one at once (`done` 0);
  * while `searching`: "Finding Songs… {done} of {total}" with Cancel
    (`CancelPlaylistImport { request }`; the songs found so far are kept);
  * once `finished`: "{found} of {total} songs found", `missing` (title and
    artist, in the file's order) and Done. `playlist` is the new playlist
    (also named by `PlaylistCreated`), or `None` when nothing was found.
  A file without a Title (or Link) column, or without rows, fails at once
  (`CommandFailed`).

## For You

ADR-0031 §2. `Event::ForYou(ForYouSnapshot { version, sources, because,
because_loading, because_refreshed_at_ms })`.

* Send `RefreshForYou { plugin: None }` whenever the page (desktops: the
  sidebar after Home) or the phone's Home section appears. The slice comes
  back at once with what is kept on disk, then again as each part loads.
  From v0.1.0 (ADR-0037) what a source that keeps nothing (`library_storage =
  "none"`) gave is kept in memory only (and what an earlier version wrote
  for it goes at start), and nothing shows past its source's `metadata_ttl`.
  `RefreshForYou { plugin: Some(id) }` is Try Again for one source. The core
  never polls; staleness is 30 minutes.
* `sources`: one `ForYouSource { plugin, name, attribution, items,
  refreshed_at_ms, loading, error }` per ready source that recommends, in the
  `Sources` order. Title the shelf with `name`; show the source's icon and
  any `attribution`; "Updated {time} ago" from `refreshed_at_ms`; with
  `loading` and no items, a placeholder shelf; with `error`, its text and Try
  Again.
* `because`: "Because You Played {artist}" shelves, `BecauseYouPlayed {
  artist, items }`, newest artist first. While `because_loading` and there
  are none, show two placeholder shelves.
* Items are `SourceItem`s: play and browse them like Discover's.
* No items anywhere and nothing loading: "Nothing for You Yet", "Play some
  music or sign in to a source to see recommendations here."
* Switching a source's account shows that account's kept shelf and loads
  it; signing out drops it. For You is free, not Pro.

## Refresh (ADR-0044)

`Command::Refresh { page: RefreshPage }` reloads a page from the library and
the sources, past the core's caches (Discover's kept page, For You's 30
minutes, search's recent answers, kept cursors). The core answers with the
page's usual events, carrying the Refresh's id where they carry one, then
`Event::Refreshed { request, error }`: `request` is the Refresh's id, `error`
the first part that could not be reloaded (show it; the page keeps what it
showed). A command the core refuses comes back as `CommandFailed`. Send one
at a time per page; the apps show it running until `Refreshed`.

* `Songs`, `Home { for_you: false }`, `Playlist { id }`, `Album { id }`,
  `Artist { id }`: the library's own lists. `Refreshed` comes at once (a
  missing playlist, album or artist fails the command); read the page's
  lists again.
* `Albums`, `Artists`, `Playlists`, `Favourites`: read the library's lists
  again; the core fetches every signed-in source's lists (the
  `SourceLibrary` slice follows) and sends `Refreshed` when each answered.
* `ForYou`, `Home { for_you: true }` (Home showing For You, on phones):
  every shelf and Because You Played however new, and the liked songs Radio
  needs; `Refreshed` when For You loads nothing more.
* `Search { query, scope }`: a search with the Refresh's id that asks every
  source again (`SearchResults` as for `Search`). Keep the sections shown
  until each source's answer replaces its own; one that does not answer
  again goes when the last (`done`) comes.
* `Discover { source }`: one `Discover` answer with the Refresh's id, fetched
  afresh (no kept page first). When it fails, the kept shelves come back
  with `error`.
* `Source { plugin, node, item_kind }` (`node` None: the source's top level):
  the first page afresh as a `BrowsePage` with the Refresh's id; it replaces
  the rows (one with `error` keeps them). The cursors kept for later pages
  are dropped: Load More follows the new first page.

## Whole lists (ADR-0044)

`Collection::LikedSongs { plugin }` is a source's liked songs, every page
(Favourites' Play and Shuffle; refused for a remote source). A Shuffle with
no song chosen (`PlayCollection { start: 0, shuffle: true }`) of a
`Collection::Source` or `LikedSongs` gathers every page before the queue
changes, then shuffles the whole list (`jf_plugin_model::gather`): 200 items
a page, one after another through the plugin host (its pace and budgets
apply), at most 250 pages, a repeated cursor ends the list, at most 5,000
songs. Play, and a Shuffle from a chosen song, start from the first page and
grow as before.

* `Event::CollectionLoading(CollectionLoadingUpdate { request, loaded, total,
  limit, done, capped })`: sent while more pages are to come, and once more
  with `done` when the list is in (just before the queue changes) or the
  gathering stopped. Show "Loading Songs… {loaded}", or "Loading Songs…
  {loaded} of {total}" when `total` is known (at most `limit`), with
  **Cancel**; hide it on `done`. `capped`: the list had more than `limit`
  songs and its first `limit` play ("Shuffling the first {n} songs.").
* `Command::CancelCollectionLoading { request }` stops it; the queue stays.
  Any other command that replaces the queue (`PlayTracks`, `PlayCollection`,
  `ClearQueue`, `StartRadio`) stops it too (`done` comes at once).
* A source that is busy or out of reach is asked again (v0.1.2, ADR-0053).
  `CollectionLoadingUpdate::notice` (`ListNotice`: `Busy`, `Unreachable`,
  `Failed`) says what a list waits for, or with `done` why it ended early; no
  `Event::Error` is sent. The rest is asked for with the next song, or at once by
  any `Refresh`. Every list a command loads sends these updates once it is kept
  waiting, and `CancelCollectionLoading` stops any of them. What the apps show and
  the words: [`busy-sources.md`](busy-sources.md).

## Radio (ADR-0035, ADR-0040)

Songs like the person's liked songs, from the library and the sources, a
few at a time; the words and places are in docs/ui.md, "Radio". Free, not
Pro. `Event::Radio(RadioSnapshot { version, on, seeds, finding })`.
`Settings::radio_explore` sets how far it reaches (below).

* `StartRadio` replaces the queue with one of the liked songs, playing (shuffle
  and repeat off), and fills it up. It fails with "Like a few songs, then
  start Radio." when `seeds` is 0, and offline with "You're offline, and none
  of your liked songs is on this device." when no liked song plays without
  the network. Show either in the app's words.
* `seeds`: the liked songs Radio starts from: the library's favourites (songs
  whose file is gone left out) and the liked songs of each signed-in source
  whose content policy allows a mixed queue and that plays through
  Jellyfesh (not Spotify, not QQ Music's official plugin), as kept for the
  active account. With 0, the apps say "Like a few songs, then start Radio."
  instead of offering Start Radio.
* While `on`, the player and the queue say "Playing from Radio" and offer
  `StopRadio`: the songs Radio queued after the one playing leave the queue;
  the one playing plays on. Playing anything else (`PlayTracks`,
  `PlayCollection`, `ClearQueue`, a remote session) ends Radio too.
* The core keeps five songs after the one playing and adds more when fewer
  than three are left. Each song a refill adds is a liked song; one of a
  liked song's artists' other songs (the library's songs by its artists, or
  the other songs of a source song's album, through `browse`); a song like a
  liked song (the library's songs by the same artists or with the same
  genres for a library song, the source's `similar`, plugin API 1.5, for a
  source's song); or, from v0.1.1, a song like a song Radio found that way
  (a second hop). Seeds not asked lately come first. How often each comes,
  and how long one artist waits before it comes again, is the Explore step
  (ADR-0040 §2): `Familiar` (a liked song one time in three, the artists'
  songs often, no second hop, two songs between one artist's), `Balanced`
  (one in four, a second hop for a third of the songs like a song, four
  songs), `Adventurous` (one in six, a second hop for half, eight songs,
  other artists first). No song (by identity, or by title and main artist)
  comes back among the latest ones: all but one of the songs Radio has seen,
  and of the songs that may play then (the liked songs and every answer kept
  for its seeds), at most 50; a refill plans no more liked songs than may
  play. A refill makes at most three source calls (`similar` and album pages
  together), and only sources that declare `similar` are asked. Answers are
  kept for 30 minutes; a source that fails rests for 2 minutes, doubling to
  30; one whose `similar` answers `unsupported` is not asked for it again. A
  refill that finds nothing waits for the next song to start.
* Offline, only songs on the device play (library songs, files, downloads).
* Skipping and moving entries work as in any queue; removing Radio's songs
  makes it refill. Radio comes back with the queue after a restart.
* `finding`: Radio is asking the sources (no app shows it today).

## Trying looks (v0.1.1 hotfix, ADR-0046)

Settings › Appearance and Customize's settings try a look on the whole app
before it is kept. The core holds the trial, in memory only: nothing tried is
saved until `KeepTrial`, and quitting or a crash leaves the saved look.

* `TrySettings { settings }`: a modified copy of the `Settings` slice, like
  `SetSettings`; only its looks are read: `appearance`, `hue_source`,
  `transparency` (kept within 0–1), `glass_style`, `panel_material`,
  `now_playing_background` (with `style` kept in step), `fluid_motion`,
  `lyrics_scale`, `lyrics_align`, `show_translation`, `show_romanization`,
  `show_lyrics_bar`, from v0.1.2 `lyrics_gradual`, `navigation` and
  `home_layout`, and from v0.2.0 `lyrics_font`, `lyrics_weight`, `lyrics_colour`
  and the four `word_…`. Everything else (Reduce Motion and Transparency, Animations, the app
  icon, the mini player, Desktop Lyrics, vinyl and every other setting) is
  saved with `SetSettings` as before.
* `TryPluginSettings { id, settings_json }`: an appearance plugin's settings
  (JSON matching its schema, checked as `SetPluginSettings` checks it; `{}`
  is every default, for Reset to Defaults). The core asks the plugin for its
  look with them without storing them (`PluginHost::appearance_look_for`:
  the settings, `look`, then the stored settings again, in one job on the
  plugin's worker), one call at a time: a try made while one is asked is
  asked once it answers, and the last tried look shows meanwhile. Another
  plugin's settings fail ("{name} does not change the look, so its settings
  are saved, not tried").
* While a trial is on, the `Settings` slice shows the saved settings with
  the tried looks, and `Theme` and `Look` resolve from them. Several tries
  make one trial; a try that brings everything back to the saved values
  ends it. During a trial `SetSettings` saves its other fields with the
  saved looks and adds its looks to the trial; `SetPluginSettings` or
  `ResetPluginSettings` of the tried plugin stores its settings (the
  `Sources` slice goes out first) and ends that part of the trial.
* **Pro:** a trial tries a Pro look when it changes the glass style to one
  other than Standard, the backdrop or Fluid Motion while the tried backdrop
  is Fluid, the lyrics' weight or colour to one, or the appearance plugin's settings. Without Pro the
  tried glass style, backdrop (with its motion), lyrics' weight and colour and plugin look show anyway; the looks it
  leaves alone follow Pro as before.
* `KeepTrial` saves the tried looks and stores the plugin's settings (the
  plugin's first; if they cannot be stored the trial stays and the command
  fails). While `needs_pro`, it saves nothing and sets `keeping`: open the
  Pro sheet; once a code or a purchase turns Pro on, the core keeps the
  trial itself. Another try or `UndoTrial` ends the wait. `UndoTrial`: the
  saved looks again. `KeepTrial` and `UndoTrial` without a trial do nothing.

`Event::Trial(TrialSnapshot { version, active, changes, plugin,
plugin_settings_json, needs_pro, keeping })`: `changes` lists what the trial
changes in the pages' order (`Theme`, `Accent`, `Transparency`,
`GlassStyle`, `PanelMaterial`, `Backdrop`, `FluidMotion`, `LyricsSize`,
`LyricsAlign`, `Translation`, `Romanization`, `LyricsBar`, `LyricsGradual`,
`LyricsFont`, `LyricsWeight`, `LyricsColour`, `WordByWord`, `Navigation`, `HomeLayout`, `Plugin`); `plugin` and `plugin_settings_json` are the appearance plugin whose settings
are tried and those settings, defaults filled in, which its form shows in
place of `PluginSummary.settings_json`. While `active`, show the bar
("Trying a new look." with Undo and Keep; docs/ui.md, "Settings"), and send
`UndoTrial` when the page that tried is left.

## AI Sorting (ADR-0030)

Sort… groups a collection's songs by Language, Singer, Style or Mood, on
the device, through the AI Sorting plugin; the sheet and its words are in
docs/ui.md, "AI Sorting". `Event::AiSorting(AiSortingSnapshot { version,
available, plugin, engine, facets, models, grouping })`.

* `available`: offer Sort… (in the More menu of a Jellyfesh playlist and of
  a source's playlist). The plugin is installed and on; Pro may still be
  needed, which `facets` says.
* `engine`: what runs the text model ("Granite Multilingual on this
  device").
* `facets`: one `AiSortingFacet { by, need }` for each `GroupBy` (`Language`,
  `Singer`, `Style`, `Mood`). `need` is `Nothing`; `Pro` (Jellyfesh Pro is
  inactive: open the Pro sheet); `Model { id, name, bytes }` (offer to
  download that text model first); or `Unavailable { reason }` (that
  choice can't run here, and `reason` says why).
* `models`: `TextModelState { id, name, bytes, state }` with `state`
  `NotDownloaded`, `Downloading { fraction }`, `Ready` or `Failed { message
  }`. `DownloadTextModel { id }`, `CancelTextModelDownload { id }` and
  `DeleteTextModel { id }` act on them; a download is verified before it is
  used.
* `GroupSongs { collection, by }` starts a grouping (a source's collection
  is fetched through its plugin first) and replaces a running one;
  `CancelGrouping` stops it. Refused without Pro ("AI Sorting needs
  Jellyfesh Pro").
* `grouping`: the current `Grouping { id, collection, by, state,
  can_sort_playlist, can_make_playlists, groups }`. `state` is `Running {
  progress }` ("Sorting… 42%"), `Done`, `Failed { message }` or `Cancelled`.
  `groups` are largest first with the special groups last, and grow while it
  runs. Closing the sheet cancels (docs/ui.md); the songs already sorted are
  remembered, so sorting again is quicker.
* A `SongGroup { key, name, songs }`'s `key` is worded by the app: a BCP 47
  language (`zxx` Instrumental, `und` Unknown Language), a style key (`und`
  Unknown Style), a mood (`calm`, `upbeat`, `sad`, `romantic`, `unclear`,
  `zxx`, `no-lyrics`), or a singer (empty: Unknown Singer); singers and tags
  as written come with `name`. For any grouping, `not-sorted` comes last:
  the songs whose source sets `content_policy.ai_processing = false`
  (Spotify), never read, sent or remembered; `name` is the sources' names,
  and the apps show Not Sorted with "{name} doesn't allow its songs to be
  used with AI." (ADR-0035 §5). Each `GroupedSong { position, track, entry,
  basis, confidence }` says what decided its group: `Tag`, `Source`,
  `Lyrics`, `Title`, `Model` (show it as a guess), `Artist` (the same
  singer's other songs) or `Metadata`.
* Once `Done`: `SortPlaylistByGroups { id }` (Sort Playlist, while
  `can_sort_playlist`: a Jellyfesh playlist, refused when it changed after
  it was grouped) and `MakeGroupPlaylists { names }` (Make a Playlist for
  Each Group, while `can_make_playlists`: not for remote sources). The app
  words each `GroupName { group, name }` ("{name} – {group}"), and each new
  playlist is answered by `PlaylistCreated`. Both are refused without Pro.
* `ClearSortingResults` forgets every remembered group (Settings ›
  Extensions › AI Sorting). Groups are remembered on the device only.
