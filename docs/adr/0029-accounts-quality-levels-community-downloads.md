# ADR-0029: Several accounts per source, Hi-Res and Master (API 1.4), downloads from community plugins, what a source offers, the Blurred Cover, Misty 1.2

* Status: **Accepted**
* Date: 2026-11-29
* Amends: ADR-0015 §2 (secret keys), ADR-0024 §2 (the `SourceLibrary`
  cache), ADR-0025 §1 (which sources download), ADR-0026 §1–2 (the levels),
  ADR-0027 §1 (the keys in the one Keychain item), ADR-0013 (Misty 1.2)
* Amended by: ADR-0033 (§3: the one warning of Allow Unofficial Plugins
  replaces the warning per plugin before downloads; §5: the update notice and
  the Community Plugins download stay)

## Context

For v0.0.10 the owner asked (2026-11-29) for a long list. The core's part:
* **Accounts.** Several signed-in accounts per source, one active at a time,
  switched in Settings.
* **Quality.** Levels above Lossless: Hi-Res and Master.
* **Community downloads.** Downloads from the unofficial QQ Music and
  NetEase plugins too, only for songs the account can already play, after a
  warning that it breaks those services' terms.
* **What a source offers.** A list the apps can show as "What {Service}
  gives Jellyfesh".
* **Community plugin updates.** The owner's QQ Music (Unofficial) looked
  like an old copy: no quality levels and no likes. Nothing told them a
  newer one exists.
* **Now Playing.** A "Blurred Cover" background.
* **Misty 1.2** (2026-11-22): the tokens and three new recommendations.

**What we found:**
* **Plugins keep state in memory.** Jellyfin, Subsonic, QQ Music and NetEase
  keep the token they read from the keystore in a `thread_local!` cell.
  So an instance must never change accounts while it lives.
* **Login steps survive restarts.** A login keeps its progress in
  `flow.state` (WIT `auth.flow`), so a login can run in a fresh instance.
* **Enums cannot grow.** wasmtime 48 checks component types structurally,
  and an enum must match case for case (`typecheck_enum`). Adding `hi-res`
  to `playback.quality` would stop every 1.0–1.3 plugin from loading. An
  exported interface cannot gain a function either: the host looks up
  every function of the interfaces it binds.
* **Downloads.** The host fetches the URL a plugin's `download` returns. The
  plugin never sees or changes the audio bytes. The manifest rule "`download`
  needs `library_storage = "full"`" was checked before the signature was
  known.
* **Backdrops.** Today's backdrop bake keeps ink-90 at 4.5:1 (WCAG AA) over
  every pixel (`jf_palette::bake_backdrop`).
* **Misty 1.2.** Its token file changes only its version (1.1.0 → 1.2.0).
  The new recommendations:
  * **PRI-04:** keep drafts, selection and playback position when panes
    reflow or open and close.
  * **PRI-05:** honour an explicit hue across media changes; in automatic
    mode, use the default hue when the media has none.
  * **PRI-06:** return keyboard focus to the item last viewed.
  * **MAT-05:** settings panels may use solid Cloud or a 90% frosted fill
    at elevation 2. The reference Appearance panel opens on solid Cloud.

## Decision

### 1. Several accounts per source

* **Accounts.**
  * A plugin with `auth` keeps any number of signed-in accounts. One is
    active.
  * The host gives each an id (`a1`, `a2`, …, never reused while the plugin
    stays installed) and keeps its display name, from the login's
    `Done { account }`.
* **Namespaces.** The host keeps each account's things apart. A plugin sees
  only the active account's:

  | What | Where |
  | --- | --- |
  | secrets | `jellyfesh/<plugin>/<account>/<name>` |
  | the cookie jar's key | `jellyfesh/<plugin>/<account>/~cookie-key` |
  | kv values, the cookie jar | `<data>/plugins/data/<plugin>/accounts/<account>/` |

  * Plugin names for secrets cannot hold `/`, so no account can name
    another's keys.
  * A plugin with no account (never signed in, or without `auth`) keeps
    today's plugin-wide places.
  * Settings stay per source and are shared by its accounts. Several
    accounts on one Jellyfin or Navidrome server work; accounts on
    different servers are not part of this version.
* **One account per instance.**
  * Every plugin instance is bound to one account.
  * A call runs in the active account. When the live instance belongs to
    another account, the host drops it and starts a fresh one.
* **Adding an account.**
  * A login that adds an account runs its steps in a new, empty account.
    The source's other calls keep running in the active account meanwhile.
  * On `Done` the new account joins the list and becomes active.
  * Signing in to an account already listed (the same name) replaces the
    older entry.
  * On `Failed` or cancel, the new account's secrets and files are deleted.
* **Switching** makes another account active. The next call starts a fresh
  instance in that account.
* **Signing out.**
  * One account: the plugin's `auth.logout` runs in that account (so it can
    revoke its tokens), then its secrets, kv and cookie jar are deleted.
  * If it was active, the first remaining account becomes active.
* **Migration.**
  * The single account of earlier versions becomes the first account, `a1`.
  * Its kv file and cookie jar move into its folder when the host starts.
  * Its secrets move the first time each is used: read at the old key,
    written at the new key, then deleted at the old key. Until then, the old
    key still answers.
  * On macOS every key stays inside ADR-0027's single Keychain item, now
    keyed per account, so the move asks nothing.
* **Commands and the slice.**
  * `Command::AddAccount { plugin, method }`: a login that adds an account.
    It answers with the usual `Auth` steps.
  * `Command::SwitchAccount { plugin, account }`.
  * `Command::SignOutAccount { plugin, account }`.
  * `Logout { plugin }` signs out the active account.
  * `BeginLogin` signs in to the active account again, or adds the first
    account.
  * `PluginSummary.accounts: Vec<SourceAccount { id, name, active }>`, in
    the order they were added. `account` stays, as the active account's
    name.
* **`SourceLibrary`.**
  * The cache is kept per account, in
    `<data>/source-library/<plugin>/<account>.json`. The first account
    adopts the old `<plugin>.json`.
  * Switching shows the new account's kept lists at once and refreshes them.
  * Signing out an account deletes its lists.

### 2. Hi-Res and Master: plugin API 1.4

* **WIT `jellyfesh:plugin@1.4.0`.**
  * `playback.quality` cannot grow without breaking every older plugin (see
    Context). So 1.4 adds an export, `streaming`, with
    `enum quality { low, normal, high, lossless, hi-res, master }` and
    `resolve-stream: func(item, quality) -> result<stream-info, plugin-error>`.
  * `stream-info` moves to `types` with the same fields. Types are checked
    structurally, so 1.0–1.3 plugins still load.
  * World `plugin` exports `streaming`. The host looks it up (world
    `streaming-part`) only for plugins whose manifest lists `hi-res` or
    `master`.
* **Manifests.** `content_policy.qualities` may list `"hi-res"` and
  `"master"`, which need `api_version = "1.4"`.
* **The host.**
  * It asks a plugin with `streaming` for the level itself.
  * It asks every other plugin through `playback.resolve-stream`, at the
    nearest lower level that plugin knows: Hi-Res and Master become Lossless.
* **The SDK** (1.4) exports `streaming` from every plugin. It adds
  `StreamLevel` and `Plugin::resolve_stream_at(item, level)`, which by
  default calls `resolve_stream` at the nearest lower `Quality`. Plugins that
  list Hi-Res or Master implement it.
* **The core.**
  * `Settings.streaming_quality` adds `HiRes` and `Master`. Auto is
    unchanged: Lossless, or High on a metered connection.
  * The level asked of a source is still fitted to the levels it offers:
    the level itself, else the best below it, else the lowest it offers.
  * `NowPlaying.qualities` lists Auto, then Master, Hi-Res, Lossless, High,
    Normal and Low, as the source offers them.
  * `PluginSummary.qualities` uses the same order.

### 3. Downloads from community plugins (amends ADR-0025 §1)

*Amended by ADR-0033 (v0.1.0):* there is no warning per plugin any more.
Allow Unofficial Plugins' one warning says what downloading from them means,
and while the switch is on a community plugin that declares `download` may
download; `AcknowledgeDownloads` and `PluginSummary.download_warning` are
gone. What may download, and the checks on the file, are unchanged.

* **Who may.** A community plugin that declares `download` may download
  once the person accepts a one-time warning for it:
  * "Downloading from {Service} breaks its terms. Download only songs your
    account can already play, and keep them for yourself."
  * `Command::AcknowledgeDownloads { plugin }` stores the consent in
    `<data>/plugins/consent.json`.
  * `PluginSummary.download_warning` is true while the warning is due.
    Until then `Download` from that plugin fails with "Accept the warning
    about downloading from {Service} first."
  * The manifest rule that `download` needs `library_storage = "full"` now
    binds official packages. A community package may declare `download`
    with any `library_storage`: the person's consent stands in for the
    service's. It is checked when the package is read, once the signature
    is known.
* **What may download.**
  * Only songs the plugin lists as playable for the account.
  * The core refuses an item with `playable: false` or an unplayable
    reason, and a collection adds its playable songs only.
  * A community download that is shorter than half the song's listed
    length (a preview) is deleted and fails with `DownloadError::Preview`.
* **No decryption.**
  * A plugin only says where the file is; the host fetches it. Plugins never
    touch the audio and must never decrypt anything: no DRM circumvention,
    no paywall bypass.
  * A community download must start like a plain audio file Jellyfesh
    plays (FLAC, MP3, Ogg, MP4/M4A, WAV, AIFF, CAF, Matroska, ADTS AAC).
    Anything else (an encrypted QQ Music or NetEase file, for example) is
    deleted and fails with `DownloadError::Protected`.
* **The slice.** `DownloadItem.source` names the source a download came
  from, kept with the download, so it shows after the plugin is gone.

### 4. What a source offers

`PluginSummary.offers: Vec<SourceOffer>`, for "What {Service} gives
Jellyfesh", in this order:

| `SourceOffer` | When |
| --- | --- |
| `Search` | capability `search` |
| `LikedSongs`, `LikedAlbums`, `LikedArtists`, `Playlists` | capability `library`, less the lists the source answered `unsupported` for (learnt by `SourceLibrary`, for the active account) |
| `Recommendations` | `recommendations` |
| `Discover` | `discover` |
| `Lyrics` | `lyrics` |
| `Comments` | `comments` |
| `Details` | `details` |
| `Downloads` | `download` |
| `QualityLevels` | `content_policy.qualities` is not empty |
| `RemotePlayback` | `playback_mode = "remote"` |

### 5. Community plugin update notice

*Amended by ADR-0033 (v0.1.0):* the apps include the community plugins again
and update them at start, so the notice shows only for an older copy installed
from a file, until the next start replaces it. The notice and the Community
Plugins download stay.

* **The versions in the build.** `jf-plugin-model`'s build script reads
  `plugins/community/*/manifest.toml` and embeds each id and version
  (`jf_plugin_model::community::BUILT`).
* **`PluginSummary.update: Option<String>`.** It is the newer version when
  an installed community plugin is older than this build's copy.
* **`SourcesSnapshot.community_plugins_url: Option<String>`.** It is this
  release's Community Plugins download,
  `…/releases/download/v{version}/Jellyfesh-{version}-Community-Plugins.zip`.
  It is derived from the GitHub releases address the build checks for
  updates, and is `None` for any other address.
* **The apps** say "A newer version ({update}) is in Jellyfesh's Community
  Plugins." and link to that download.

### 6. Now Playing background: Blurred Cover

* **The setting.** `Settings.now_playing_background`:
  * **Artwork:** today's bake, the default;
  * **Blurred Cover;**
  * **Misty:** the field.

  `style` is kept in step for apps that still read it: Misty is Misty;
  Artwork and Blurred Cover are Artwork. Settings saved with `style` Misty
  read as Misty.
* **The bake.** Every cover is baked twice, beside the backdrop, as
  [`../ui.md`](../ui.md) describes it. Steps:
  * downscaled to 96 px on the long edge;
  * a Gaussian blur in OKLab with σ at 8 % of the shorter side (about
    7.7 px at 96 px: the same share of the window once scaled up);
  * saturated 150 % (OKLCH chroma);
  * a uniform layer of the field's `sky` at the cover's hue (it darkens in
    the dark appearance and lightens in the light), at the smallest opacity
    that keeps ink-90 at 4.5:1 (WCAG AA, the backdrop's rule) over every
    pixel.
  * *Amended 2026-12-01:* this replaces a first draft's σ of 12 px and black
    or white scrim, so the apps and Jellyfesh Web show the same picture.
* **Publishing.** `ThemeSnapshot.blurred_cover_light` and
  `blurred_cover_dark` (PNG paths, cached like the backdrop). With Blurred
  Cover the apps draw them under Now Playing, scaled up smoothly (bilinear or
  better). They compute nothing.

### 7. Misty 1.2

* **Tokens.** `design/tokens.json` and `NOTICE` move to Misty 1.2.0, and the
  token outputs are generated again (`cargo xtask tokens`).
* **PRI-04.**
  * The core already keeps playback (queue, position, state) apart from any
    view, and the apps keep unsent text and selection in their view models
    across reflows.
  * Nothing new in the core.
* **PRI-05.**
  * A fixed hue (`hue_source`) holds across tracks.
  * In automatic mode, a cover with no usable hue (none, or chroma under
    0.04) gives the default hue, 250.
  * The core already does both; a test pins it.
* **PRI-06.** App work: lists keep stable item ids, and the apps restore
  focus to the item last viewed.
* **MAT-05.** `Settings.panel_material`:
  * **Solid**, the default: settings panels on Cloud;
  * **Frosted:** a 90% fill over the toolbar's blur
    (`jf_tokens::panel::FROSTED_ALPHA`).

  The apps apply it, as the other appearance settings.

## Consequences

* **FFI contract change:**
  * new commands: `AddAccount`, `SwitchAccount`, `SignOutAccount` and
    `AcknowledgeDownloads`;
  * `PluginSummary` gains `accounts`, `offers`, `download_warning` and
    `update`;
  * `SourcesSnapshot` gains `community_plugins_url`;
  * `StreamingQuality` gains `HiRes` and `Master`;
  * `DownloadError` gains `Preview` and `Protected`;
  * `DownloadItem` gains `source`;
  * `Settings` gains `now_playing_background` and `panel_material`;
  * `ThemeSnapshot` gains `blurred_cover_light` and `blurred_cover_dark`;
  * the JSON golden and the C# contract tests change with them.
  * New fields have defaults (UniFFI and C#), so apps that build these
    records still compile. New enum cases break only exhaustive switches.
* **Plugins** stay 1.3 unless they offer Hi-Res or Master. The community
  plugins may declare `download` (the plugins' work).
* **Apps** need:
  * accounts in Settings › Sources (add, switch, sign out);
  * the downloads warning;
  * "What {Service} gives Jellyfesh";
  * the update notice;
  * the Blurred Cover and Panel Material settings;
  * the new levels in the quality menu.

## Tests

* **Accounts (host):**
  * account A never reads B's secrets or kv;
  * switching changes what the plugin sees, with a fresh instance;
  * a login that adds an account leaves the active one usable until it is
    done, and a cancelled one leaves nothing behind;
  * signing out one account keeps the others;
  * migration of a signed-in plugin: files at once, secrets on first use,
    with macOS's single item.
* **Accounts (core):** the summary's accounts; a switch refreshes
  `SourceLibrary` from that account's cache.
* **API 1.4:**
  * `compat-1-3`, built against a frozen copy of WIT 1.3, still loads, and
    asked for Master it gets Lossless;
  * a 1.4 plugin gets Hi-Res and Master through `streaming`;
  * the manifest requires 1.4 for the new levels;
  * the menu order.
* **Community downloads:**
  * refused before the warning, allowed after;
  * an unplayable song refused;
  * a preview and a protected file deleted with their errors;
  * the official rule for `library_storage` kept;
  * the slice names the source.
* **Offers and updates:** offers from capabilities less the unsupported
  lists; `update` for an older community plugin only; the download address.
* **Blurred Cover:**
  * the bake's size (96 px, aspect kept);
  * its blur (a checkerboard becomes flat away from the edges);
  * its contrast band (every pixel keeps 4.5:1, and the scrim is the
    smallest that does);
  * the settings migration.
* **FFI:** both directions, JSON round trips, the golden and the C# JSON
  contract tests.
