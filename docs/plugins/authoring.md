# Writing a Jellyfesh plugin

A Jellyfesh plugin is a WebAssembly component for the
`jellyfesh:plugin@1.5` world `plugin` (`plugins/wit`): the `source` world of
API 1.0, the `remote` interface of 1.1, the imports and exports of 1.2
(making lyrics, the app's look, Discover pages, details and comments), the
`library` and `download` exports of 1.3 (the person's likes and
playlists, and downloads from their own server), the exports and the import
of 1.4 (Hi-Res and Master, grouping songs) and 1.5's `code-link` (a QR code
beside a code to type elsewhere) and `similar` (songs like a song, for
Radio). It
has no WASI at all: no files, sockets, environment or clock of its own. Everything goes through the
host's imports (HTTP limited to the manifest's allowlist, small private
storage, the system keystore, crypto, time, logging), and the host calls its
exports (sign-in, search, browse, streams, lyrics, artwork,
recommendations) under a CPU, memory and time budget. ADR-0003 and ADR-0004
explain why; this guide is about doing it.

You need Rust (the version in `rust-toolchain.toml`) with the
`wasm32-unknown-unknown` target, and three pieces of this repository:

| Piece | What it is |
| --- | --- |
| `plugins/sdk` (`jf-plugin-sdk`) | the guest crate: bindings, the `Plugin` trait, `export_plugin!`, HTTP, kv and secrets, crypto, clock, logging |
| `tools/jf-plugin` (`jf-plugin`) | the tool: `new`, `build`, `pack`, `keygen`, `sign`, `verify`, `inspect` |
| `plugins/testkit` (`jf-plugin-testkit`) | runs your component in the real host against a mock of your service, for `cargo test`; serves a lyrics maker's audio and speech (`TestAccess`) |

The official plugins are complete examples of everything below:
`plugins/subsonic` and `plugins/jellyfin` (servers the person runs),
`plugins/qqmusic` (links only), `plugins/spotify` (remote control, OAuth) and
`plugins/netease` (signed requests, QR sign-in).

Two **community plugins** live here too, in `plugins/community/`: NetEase
Cloud Music (Unofficial) and QQ Music (Unofficial)
(`community.unofficial.netease` and `community.unofficial.qqmusic`, crates
`jf-community-netease` and `jf-community-qqmusic`, with the shared
`jf-community-common` and the test-only `jf-community-testsupport`). They
keep ADR-0012's rules for community plugins (the services' web endpoints
and web QR sign-in only, nothing taken from the services' apps, no paywall
bypass), ship inside the apps but are never signed with the release key, so
the apps install them only once the person allows community plugins
(ADR-0012, amended for v0.0.6), and show how to test a service on fixed
hosts through a `mock-service` cargo feature (`plugins/community/README.md`).
Other community plugins live outside this repository.

Build the tool once from a checkout, or run it through cargo:

```sh
cargo install --path tools/jf-plugin      # then: jf-plugin --help
cargo run -p jf-plugin -- --help          # without installing
```

## 1. Start a crate

```sh
jf-plugin new radio-paradise --id org.example.radio-paradise --author "Ada Lovelace"
```

This writes `radio-paradise/` with `Cargo.toml`, `src/lib.rs` (a working
plugin that searches a JSON API), `manifest.toml`, `settings.schema.json`,
`README.md` and `.gitignore`. The crate is a workspace of its own and finds
the SDK by path (`--sdk <checkout>/plugins/sdk` if the tool cannot find it).
The SDK is not on crates.io; keep a Jellyfesh checkout next to your plugin.

A plugin that lives in this repository is a workspace member instead, with
`jf-plugin-sdk.workspace = true` (see `plugins/subsonic/Cargo.toml`).

## 2. Write it

```rust
use jf_plugin_sdk::prelude::*;

struct Radio;

impl Plugin for Radio {
    fn capabilities() -> Vec<Capability> {
        vec![Capability::Search, Capability::ResolveStream]
    }

    fn search(query: String, _filters: SearchFilters, page: PageRequest) -> Result<ItemPage> {
        // Ask the service with http::Request::get(…).query(…).send_json()?,
        // then map each hit to Item::new(ItemKind::Track, id, title).
        let _ = (query, page);
        Ok(ItemPage::new(Vec::new()))
    }
}

jf_plugin_sdk::export_plugin!(Radio);
```

Every method you leave out answers `unsupported`, and the host only calls
what the manifest declares. Things to know:

* **State.** Methods are associated functions; the host may restart an
  instance at any time (after a trap, a limit, a password sign-in, or when
  the person presses Refresh). Keep caches in `thread_local!` cells: Refresh
  empties them, so an answer kept for a few minutes never makes it stale.
  Keep anything that must last in `kv` (at most
  1 MiB), and credentials in `kv::secret` (the system keystore). Never store
  a password: during a password-exchange sign-in the host refuses to store
  any value that contains it. Tie stored credentials to the server address
  they were made for, so a changed address never receives them (both
  official plugins store a short hash of the address with the secret).
* **Settings.** `settings_changed` receives the person's settings as JSON
  matching `settings.schema.json`, before any other call. The schema is a
  small profile of JSON Schema that the app renders natively
  (`core/jf-plugin-model/src/schema.rs`): flat, scalar properties, `enum`,
  `format: "uri"`, defaults. Secrets do not belong there. An address of
  `format: "uri"` reaches the plugin complete, however it was typed: without a
  scheme the host adds `http://` for this device and the local network and
  `https://` elsewhere, and full-width characters are read as they are meant.
* **Network.** `[network] allow` lists fixed host names (https only) or
  `${settings.<key>}`, the origin the person entered, which may be on the
  local network (`core/jf-plugin-host/src/manifest.rs`). Redirects are
  re-checked; `max_rps` is capped at 20. A plugin may send `max_rps`
  requests at once and that many a second after them; further requests wait
  for their turn inside `send`, up to 10 s a call in addition to its own
  time, and get `timeout` after that.
* **Items.** Ids are yours and opaque to the host: make them stable and tell
  your kinds apart (the official plugins use `tr:`, `al:`, `ar:`, `pl:`, `f:`
  prefixes). Lyrics, artwork and recommendation calls may get items from
  other sources: match those by title, artist and length. Mark tracks the
  account cannot play with `unplayable` and a reason; never work around a
  paywall or region lock.
* **Paging.** `page.cursor` is whatever your previous page put in `next`;
  return `next: None` on the last page and `total` when the service says.
* **Errors.** `auth-required` makes the app offer to sign in again,
  `not-found`, `network`, `service(text)` (shown to the person), `internal`
  for bugs. HTTP failures convert with `?`. Return `rate-limited` when the
  service says it is asked too often, in whatever way it says so (HTTP 429,
  503, a code of its own), and never retry in the plugin: Jellyfesh asks
  again by itself after growing waits, or after the time in the service's
  `Retry-After`, with the same cursor, and says that the service is busy
  only when that takes long (ADR-0053). Keep what a call already read, so
  that asking again costs only the request that failed.
* **Streams and images.** Put credentials in `StreamInfo::headers` (and
  `ImageRef::headers`) rather than in URLs where the service allows it; set
  `expires_at_ms` when the URL stops working. Item artwork may be stored with
  the item, so it must not carry credentials.
* **Sign-in kinds.** `password-exchange` (fields, exchanged for a token in
  `submit`), `api-key`, `qr` (a QR code or, with `show-code`, a code to type
  elsewhere, then `poll`), `oauth` (PKCE in the system browser) and
  `cookie-import`. The WIT `auth` interface documents each flow. For
  `cookie-import` the person may paste whatever their browser copies: a
  `Cookie` header, a row of its table of cookies, a request as cURL, a
  `cookies.txt` file, an extension's JSON, or the value alone when the manifest
  names one cookie. The host keeps only the cookies the manifest names, puts
  them into the plugin's jar and tells the plugin their names.
* **Limits.** About 200 ms of CPU per call (2 s for `auth.begin`) and 100 ms
  more for every MiB the call receives, 10 s of wall time (30 s for sign-in
  steps), 64 MiB of memory, 16 MiB per HTTP response. Waiting for HTTP does
  not count as CPU.
* **Requests.** Ask for as much at once as the service's own clients do, and
  for nothing twice: services count requests. Calls the person waits for run
  before the ones Jellyfesh makes in the background, such as the rest of a
  long list, but a call that has begun is not interrupted: keep them short.

### API 1.1: links and remote control

These need `api_version = "1.1"` in the manifest (ADR-0018); without
them, keep `"1.0"` so the plugin also loads in apps that implement 1.0.

* **Links** open an item in its service. Add a `[links]` table with an
  `https` URL template per item kind, holding `{id}` once after the host;
  the host fills in the item's id (percent-encoded) and the apps offer
  **Open in {Service}**, the main action for items that cannot play here.
  The person's browser opens them, never the plugin, so their host need not
  be in `[network] allow`.

  ```toml
  [links]
  track = "https://music.example.com/song/{id}"
  playlist = "https://music.example.com/playlist?id={id}"
  ```

* **Remote control** is for services that only let an app control the
  person's own players. Declare the `remote` capability with
  `playback_mode = "remote"` (and no `resolve_stream`), then implement the
  `remote_*` methods: `remote_devices`, `remote_state` (`None` when nothing
  plays), `remote_play` (tracks from an index, or an album or playlist as
  `context`), `remote_resume`, `remote_pause`, `remote_next`,
  `remote_previous`, `remote_seek`, `remote_set_volume`, `remote_set_shuffle`,
  `remote_set_repeat` and `remote_transfer`. The host checks every answer:
  devices without an id or name are dropped, volumes cut to 0–100, one
  device at most is active, positions stay within the song. `meta`'s
  `capabilities` cannot report `remote` (its enum is 1.0's); the host lists
  it whenever the manifest declares it. Jellyfesh Web does not run remote
  sources yet.

* **A fixed OAuth redirect port.** An oauth login normally listens on a
  random loopback port. Services where each person registers their own app
  (and with it the exact redirect URI) need it fixed:

  ```toml
  [oauth]
  redirect_port = 29817   # 1024–65535; the redirect URI is http://127.0.0.1:29817/callback
  ```

  `flow.oauth.redirect-uri` then always holds that URI; show it in your
  sign-in help. If another program holds the port, the login ends with a
  message that names it.

* **Signing with a private key.** `crypto::rsa_sign_pkcs1_sha256(secret,
  data)` signs with RSASSA-PKCS1-v1_5 and SHA-256 using the RSA private key
  stored in your secret `secret` (PEM, PKCS #8 or #1, or the DER in base64).
  The host reads the key from the keystore itself: store it once when the
  person enters it and never read it back. A plugin that calls it needs
  `api_version = "1.1"`; Jellyfesh Web cannot sign and answers
  `invalid-input` ("not supported in the browser").

Plugins built with this SDK always export `remote` (answering `unsupported`
unless implemented); a 1.1 host looks it up only when the manifest declares
`remote`. Packages built for 1.0 keep working in 1.1 hosts unchanged.

### API 1.2: lyrics, the look, Discover, details and comments

These need `api_version = "1.2"` (ADR-0019, ADR-0020, ADR-0022). The SDK
always exports the new interfaces (answering `unsupported`), and a host
looks each one up only when the manifest declares its capability; a plugin
that uses none of it may keep an older `api_version` and still loads in
older hosts (imports a plugin never calls are not in its component).

| Capability | Implement | The host |
| --- | --- | --- |
| `make_lyrics` (Pro) | `maker_plan`, `make_lyrics` | calls `plan` whenever the app shows what making lyrics needs, `make` for one song |
| `appearance` (Pro) | `look` | calls it when the plugin loads and after its settings change |
| `discover` | `discover` | at most 12 shelves of 50 items; `more` names a browse node ("See All") |
| `details` | `details` | at most 32 facts; the apps word the known fact keys |
| `comments` | `comments` | at most 50 comments per page (and hot ones on the first), 2 000 characters each, read-only, with the content policy's attribution |

`make_lyrics` and `appearance` are **Jellyfesh Pro** capabilities (ADR-0021):
the plugin installs and its other calls work, but the host answers their
calls itself with `pro-required` while Pro is inactive. Settings forms and
sign-in still work.

**Permissions.** A plugin that uses the new imports declares them, at the
top level of the manifest (before the first table):

```toml
api_version = "1.2"
capabilities = ["auth", "make_lyrics"]
permissions = ["audio", "speech"]
```

An import the manifest does not declare answers `not-declared` (`speech.models`
answers an empty list), and `jf-plugin pack` refuses a component that
imports one without the permission. The install screen lists them.

**Making lyrics** (`plugins/test-plugins/maker` is a small complete
example). `maker_plan` says what `make_lyrics` would do with the current
settings: the mode (`on-device` or `online`), the engine in words ("Whisper
Base on this device"), `upload_to` (the origin audio goes to online, which
must be on your allowlist), what is needed first (`sign-in`, `model(id)`,
`unavailable(why)` or `nothing`) and whether to make lyrics automatically. It
must be cheap: no network; `speech::models()` is fine.

`make_lyrics(song)` gets the song's title, artist, album, length, plain
lyrics to time (when it has them) and a **track handle** for this call only:

* **On the device:** `speech::transcribe(song.track, &Options { model, language, prompt })`
  runs Whisper in the app and returns segments with word times. The time it
  takes never counts against your CPU budget, and the person sees
  "Recognising… 42%".
* **Online:** `audio::wav(song.track, start_ms, length_ms)` returns 16 kHz
  mono 16-bit WAV, at most 8 minutes per call (`audio::parts` reads a long
  song in parts). It answers `no-consent` until the person has allowed
  sending audio to your plan's `upload_to` (the app asks once per plugin and
  origin). **Once a call has read audio, the rest of that call may send
  HTTP requests only to the allowed origins and may not write to `kv`**, so
  put whatever you need (the API key) in `kv` or the keystore before, or
  read it only.
* Return enhanced LRC (`elrc`, word times) or LRC; `plain` is refused.
  `engine` names the engine as the plan does.

`make_lyrics` runs in an instance of its own, so your other calls go on
meanwhile, under its own limits: 30 minutes of wall-clock time (the app's
own recognition does not count), 10 s of plugin CPU (time inside `audio`,
`speech` and `http` does not count) and 128 MiB of memory. The person may
cancel it: imports then answer `cancelled` and your code is stopped at the
next tick. Track handles mean nothing outside their call.

**The look** (`appearance`): return an `appearance-look` (SDK `Look`) with
`None` for everything at its default; the host clamps numbers to their
ranges (corner scale 0–2, glass and aurora 0–1, text scale 0.85–1.30),
drops NaN and duplicates, and keeps at least one library place in the
sidebar. `lyrics-glow` is ignored from Jellyfesh v0.1.1 (lyrics are drawn
crisp, ADR-0038): leave it `none`; a plugin that still sets it loads and
works.

**Settings schema profile 1.2.** Packages for 1.2 may also use, in
`settings.schema.json`:

* `"format": "color"`: a string `#RRGGBB`, shown as a colour well;
* `minimum` and `maximum` on a number make a slider, `multipleOf` its step;
* `"type": "array"`, `"items": { "type": "string", "enum": [...] }` (or
  `oneOf`) and `"uniqueItems": true`: an ordered checklist whose value lists
  the shown items in order;
* `"oneOf": [{ "const": "stage", "title": "Stage" }, ...]`: choices with
  titles;
* `"x-jf-group": "Lyrics"`: consecutive properties with the same group are
  shown under that heading.

A schema has at most 32 properties (64 from profile 1.7, below).

**Translations.** Put `l10n/<language>.json` files next to the manifest
(`l10n/zh-Hans.json`, `l10n/zh-Hant.json`, `l10n/ja.json`); `jf-plugin pack`
adds them. Each is a flat JSON object from `title`, `description`,
`properties.<name>.title`, `properties.<name>.description`,
`properties.<name>.x-jf-group` and `choices.<value>` (the title of the
`oneOf` choice with that `const`) to the language's words; a key that names
nothing in the schema is an error. The app shows the schema in its language,
English where a word is missing. A package holds at most 16 files.

### API 1.3: likes, playlists, downloads and quality levels

These need `api_version = "1.3"` (ADR-0024, ADR-0025, ADR-0026). As with 1.2,
the SDK always exports the new interfaces (answering `unsupported`), and the
host looks each one up only when the manifest declares its capability.

| Capability | Implement | The host |
| --- | --- | --- |
| `library` | `library_likes(kind, page)`, `library_playlists(page)` | asks when the Favourites or Playlists page opens (and again after ten minutes away), then for more with your cursor; keeps only items of the asked kind and playlist entries that are playlists; caches them on the device |
| `download` | `download(item, quality)` | asks where to fetch one song, checks the URL against the allowlist, and fetches and tags the file itself |

**Likes and playlists.** `library_likes` answers the person's liked tracks,
albums or artists on the service, one kind at a time; answer `unsupported`
for a kind the service doesn't keep. `library_playlists` answers
`PlaylistPage` entries: `PlaylistEntry::owned(item)` for the person's own or
collaborative playlists, `PlaylistEntry::followed(item)` for others. Set
`songs_listed` to false for a playlist whose songs the service won't list to
you (Spotify answers 403 for playlists the person neither owns nor
collaborates on); the apps then offer Play and Shuffle by context and
"Open in {Service}" instead of a song list. A playlist's songs still come
from `browse`, page by page. Both calls are read-only: nothing in Jellyfesh
changes the service's likes or playlists.

**Downloads.** An official plugin declares `download` only when the
service's terms let a client keep copies (Jellyfin and Subsonic, from the
person's own server), and with `content_policy.library_storage = "full"`
(the package is refused otherwise). A community plugin may declare
`download` with any `library_storage` (ADR-0029 §3): the core asks the
person once, with a warning that it breaks the service's terms, before the
first download from it, and downloads only songs the plugin lists as
playable for the account. Never decrypt anything and never return a
preview: the core keeps only plain audio files (FLAC, MP3, Ogg, MP4/M4A,
WAV, AIFF, CAF, Matroska, AAC) and refuses a file shorter than half the
song's listed length. `download` answers where the core
fetches the file: `DownloadInfo::original(url, container)` for the file as
the server keeps it, or a converted stream for the `high`, `normal` and
`low` qualities, with any headers it needs. Answer `unsupported` when the
server refuses the account (Jellyfin's `CanDownload` or policy, Subsonic's
download role or error 50), and never use an address that skips the
server's download rules. The core treats 401, 403 or a JSON, XML, HTML or
text body as a refusal too.

**Quality levels.** List the levels your `resolve-stream` honours in the
content policy, best first or in any order:

```toml
api_version = "1.3"
capabilities = ["search", "library", "download"]

[content_policy]
library_storage = "full"
qualities = ["lossless", "high", "normal", "low"]
```

The quality menu offers Auto plus these levels for your songs, and the core
passes the chosen level to `resolve-stream`. Leave `qualities` out when the
service sets quality itself (remote playback) or you stream one level only.
Don't add a quality setting of your own: the app's choice is the one that
plays.

### API 1.4: Hi-Res and Master

Two levels above `lossless` need `api_version = "1.4"` (ADR-0029 §2):
`"hi-res"` (lossless above CD quality, more than 16-bit or 48 kHz) and
`"master"` (the service's best master). `playback.quality` cannot grow
without breaking older plugins, so 1.4 adds the export `streaming`, which
the SDK always exports. Implement `resolve_stream_at(item, level)` with a
`StreamLevel` (`Low`, `Normal`, `High`, `Lossless`, `HiRes`, `Master`):

```toml
api_version = "1.4"

[content_policy]
qualities = ["master", "hi-res", "lossless", "high", "normal", "low"]
```

```rust
fn resolve_stream_at(item: Item, level: StreamLevel) -> Result<StreamInfo> {
    let format = match level {
        StreamLevel::Master => "master",
        StreamLevel::HiRes => "hires",
        other => return Self::resolve_stream(item, other.nearest_quality()),
    };
    // …ask the service for `format`…
}
```

* The host asks `resolve_stream_at` instead of `resolve_stream` only when the
  manifest lists `hi-res` or `master`. It never asks for a level you don't
  list: the core fits the person's choice to your levels.
* By default `resolve_stream_at` calls `resolve_stream` at
  `level.nearest_quality()`: Hi-Res and Master become Lossless.
* Plugins that stay on 1.3 keep working. Asked for Hi-Res or Master, they
  get Lossless, the nearest level they know.
* Never return a file that needs decrypting: the level must be one the
  account may play.

### API 1.4: grouping songs and the text model

AI Sorting (ADR-0030) groups a playlist by language, style and mood. The
capability `sort_songs` (export `sorter`) and the permission `text` (import
`text`) need `api_version = "1.4"`; `sort_songs` is a **Jellyfesh Pro**
capability, answered with `pro-required` while Pro is off:

```toml
api_version = "1.4"
capabilities = ["sort_songs"]
permissions = ["text"]
```

* `sorter_plan()` says, facet by facet (`Language`, `Style`, `Mood`), what
  `sort_songs` needs first (`SortNeed::Model(id)` while the text model is not
  downloaded) and whether it wants lyrics. It must be cheap:
  `text::models()` is fine.
* `sort_songs(facet, songs)` gets at most 64 songs as text only (title,
  artist, album, genres and language as tagged or as the source states them,
  plain lyrics) and answers one `Verdict` per song, in order: the group key,
  its `SortBasis` and a confidence. The core decides Singer itself.
* `text::embed(model, texts)` answers one unit-length vector per text (at
  most 64 texts of 4 KiB, each cut at the model's longest input), only
  inside `sort_songs`; the time it takes never counts against your CPU
  budget. Jellyfesh Web has no model and answers `unavailable`.
* `sort_songs` runs in an instance of its own: 5 minutes of wall-clock time,
  5 s of plugin CPU, 128 MiB of memory. It may be cancelled: return when an
  import answers `cancelled`.
* `jf-plugin pack` refuses a manifest that declares `sort_songs` without the
  `sorter` export of SDK 1.4, and a component that imports `text` without
  the permission.

### API 1.5: a QR code beside a code to type elsewhere

A `qr` sign-in that shows a code with `show-code` (Jellyfin's Quick Connect)
can also give the page where that code goes, with the code filled in, which
the apps draw as a QR code beside the code (ADR-0036; RFC 8628 calls it
`verification_uri_complete`). It needs `api_version = "1.5"`, the `qr` kind
and a `[qr]` table:

```toml
api_version = "1.5"
auth = ["qr"]

[qr]
code_link = true
```

* `code_link(code, state)` answers the page for `code`, the code of the last
  `show-code` step as the app shows it; `state` is what you returned with
  that step. The SDK answers `None` by default.
* The host asks once per code, under the usual limits of a call, and uses
  the page only if it is an `http` or `https` URL of at most 2 KiB on your
  allowlist, without a user name or password. Anything else, an error, a
  trap or a timeout only leaves the QR code out: the sign-in goes on with
  the code.
* Answer `None` where a phone could not open the page, such as an address
  of the device itself (`localhost`): the apps say "Your phone must reach
  {name} at the same address as this device."
* `jf-plugin pack` refuses `[qr] code_link = true` without the `code-link`
  export of SDK 1.5.

### API 1.5: similar songs for Radio, and the AI policy

Radio (ADR-0035) plays songs like the person's liked songs. A source tells
it which ones with the capability `similar` (export `similar`), which needs
`api_version = "1.5"`. It is free, not a Pro capability:

```toml
api_version = "1.5"
capabilities = ["search", "resolve_stream", "library", "similar"]
```

```rust
fn similar(item: Item, count: u32) -> Result<Vec<Item>> {
    // `item` is one of your own tracks: a liked song, or one Radio played.
    let found: Vec<Song> = http::Request::get(format!("{}/similar/{}", server()?, item.id))
        .query(&[("limit", &count.to_string())])
        .send_json()?;
    Ok(found.into_iter().map(track_item).collect())
}
```

* Answer up to `count` (1–50) **playable tracks**, the most similar first
  or in the service's own order. The host leaves out the song itself,
  repeated ids, items that are not tracks and songs that are not playable,
  and keeps at most `count`.
* An empty list says the service knows none for this song: Radio plays one
  of the person's liked songs instead. Answer `unsupported` when the server
  or account has no such feature: Radio stops asking you for the rest of
  the station and mixes your liked songs only.
* The usual limits of a call apply: about 200 ms of CPU, 10 s of
  wall-clock time and 64 MiB of memory. A source that fails or times out is
  skipped for a while (2 minutes, doubling to 30), so a broken server never
  holds Radio up.
* Answer only with what the service offers this account: never a paywalled
  or region-locked song made to look playable. A song without a stream for
  the account is `unplayable`, and the host drops it.
* Radio never asks a source whose content policy forbids mixed queues
  (`mixed_queue = false`, as Spotify's), nor one that cannot play here
  (remote playback, links only).

**The AI policy.** `content_policy.ai_processing = false` (also
`api_version = "1.5"`) says the service's terms forbid passing its content
to AI features. The core then keeps your songs out of AI Sorting (they show
in a Not Sorted group, with the reason) and AI Lyrics (it refuses them).
Spotify's plugin declares it: Spotify's developer policy keeps its content
out of machine learning and AI.

```toml
[content_policy]
ai_processing = false
```

* `jf-plugin pack` refuses a manifest that declares `similar` without the
  `similar` export of SDK 1.5.

### API 1.6: the interface font

API 1.6 (ADR-0039) changes only the settings schema; the WIT package stays
1.5.0, so a plugin built with SDK 1.5 may declare `api_version = "1.6"`.
Settings schema profile 1.6 adds `"format": "font"` on a string: the
interface font. The apps show it as a searchable picker: the property's
choices first (`oneOf` or `enum`), then the fonts installed on the device
(Jellyfesh Web: a list of common font stacks, and the installed fonts where
the browser lets it read them). Its value is one of the choices or a font's
family name (1–128 characters, no control characters).

```json
"typeface": {
  "type": "string",
  "format": "font",
  "oneOf": [{ "const": "system", "title": "System" }, { "const": "serif", "title": "Serif" }],
  "default": "system"
}
```

In an appearance plugin, the host reads the first font setting itself: a
family name becomes the look's `font_family` (the apps fall back to the
system font where that font is missing), and a choice stays the plugin's to
map, as its `look` answers `typeface` (an unknown value should read as
`system`). Customize's Typeface works this way.

### API 1.7: shortcut keys

API 1.7 (ADR-0052) changes only the settings schema as well; the WIT package
stays 1.5.0, so a plugin built with SDK 1.5 may declare
`api_version = "1.7"`. Settings schema profile 1.7 adds
`"format": "shortcut"` on a string: the shortcut key of one of the app's
commands, named by `"x-jf-command"`. The apps show it as key caps with a
recorder: a click, then the key. A schema has each command at most once, and
no `enum`, `oneOf`, `minLength` or `maxLength` on such a setting. A schema of
profile 1.7 may have 64 properties instead of 32.

```json
"shortcut_shuffle": {
  "type": "string",
  "format": "shortcut",
  "x-jf-command": "shuffle",
  "title": "Shuffle",
  "default": "",
  "x-jf-group": "Shortcut Keys"
}
```

The commands, in the order the apps list them:

* Playback: `play_pause`, `stop`, `next`, `previous`, `skip_forward`,
  `skip_back`, `volume_up`, `volume_down`, `mute`, `shuffle`, `repeat`,
  `like`;
* View: `now_playing`, `lyrics`, `queue`, `translations`, `desktop_lyrics`,
  `mini_player`, `refresh`;
* Go: `home`, `for_you`, `albums`, `artists`, `songs`, `playlists`,
  `favourites`, `downloads`, `search`, `sources`, `settings`, `back`.

The value is empty for the key the platform's app has by itself, `none` for
no key, or a key: its modifiers (`Ctrl`, `Cmd`, `Alt`, `Shift`) and one key
with `+` between them, such as `Ctrl+Shift+K`, `Cmd+Alt+M`, `Space`, `F5`,
`Left` or `Ctrl+Plus`. A letter is the one on the person's layout, and a
symbol is what its key types alone (`Ctrl+Shift+1`, not `Ctrl+!`). Other
spellings are read too and stored as these.

In an appearance plugin, the host reads these settings itself, as it reads
the font: the plugin's `look` has nothing to do with them. A key the person
chose wins over another command's own key; a key the platform needs (such as
⌘Q, or Ctrl+T in a browser) is not used, and the command keeps its own.
Phones and tablets show no shortcut settings. Customize's Shortcut Keys work
this way.

### API 1.8: messages in the person's language

API 1.8 changes only the package: its translations here, and the settings
schema [below](#api-18-which-on-device-model). The WIT package stays 1.5.0, so
a plugin built with SDK 1.5 may declare `api_version = "1.8"`.

Write what you tell people in English, as before, and put it into
`l10n/<language>.json` beside the settings' words, under `messages.` and the
English text. What changes in a text stands in braces, by the same names in
both languages and in any order:

```json
{
  "properties.server_url.title": "サーバーのアドレス",
  "messages.The QR code expired. Start again.": "QR コードの期限が切れました。もう一度やり直してください。",
  "messages.Scanned by {name}. Confirm the sign-in on your phone.": "{name} が読み取りました。スマートフォンでサインインを確認してください。",
  "messages.Cannot reach Example: {why}": "Example に接続できません：{why}"
}
```

The host looks a text up as it shows it. So the plugin knows neither the
language nor that there is one, and `format!("Scanned by {name}. …")` is all it
does. The host translates:

* the steps of a sign-in: hints, waiting texts, a form's labels, placeholders
  and help, and why it failed;
* the reason an item does not play (`unplayable`);
* the text of a `service`, `invalid-input` or `network` error, where the app
  shows it.

A text that is not there stays English. Some more rules:

* A gap may hold a message itself: `{why}` above is often the host's own words
  about the network, which it translates. They are what a failed request turns
  into with `?` (`PluginError::Network`): a proxy that does not answer, a
  network that blocks the service, this device's clock. Put them after yours
  as they are.
* A text of several sentences is translated when each of them is a message,
  so put a form's help together from whole sentences.
* The host has the words many plugins say ("User Name", "Wrong user name or
  password.", "The QR code expired. Start again.") and its own; they are in
  `core/jf-plugin-model/l10n/`, and what your package says comes first.
* A gap's name is `a-z` and `_`; both languages must have the same gaps, a
  message says at least four characters outside them, and no gap follows
  another without anything between them. A package that breaks these rules does
  not install.
* A plugin without settings may have translations too.

`jf_plugin_testkit::check_words(dir, &[])` reads your sources for what they say
to people and fails when some of it has no words in Japanese, Simplified or
Traditional Chinese, or when a translation is for a text you no longer say. Each
of the plugins in this repository has it as a test.

### API 1.8: which on-device model

A plugin that works with the app's models (`speech` for `make_lyrics`, `text`
for `sort_songs`) has the one to use in a setting, and the app's own list of
models, **On-Device Models**, is where a person chooses it. Settings schema
profile 1.8 adds `"format": "speech-model"` and `"format": "text-model"` on a
string:

```json
"model": {
  "type": "string",
  "format": "speech-model",
  "title": "Model",
  "default": "base"
}
```

* Its value is a model's id, such as `base` or `granite-107m-multilingual`: 1–64
  of `a-z`, `0-9`, `.`, `_` and `-`. The setting needs a `default` and has no
  `enum`, `oneOf`, `minLength` or `maxLength`: the app knows which models there
  are, and a later version may have others.
* No settings form shows it. The host leaves it out of the schema the apps get,
  and settings sent without it keep the model chosen.
* The app writes it: the model the person chose once it is downloaded, and the
  nearest one that is there when the chosen one is deleted. `settings_changed`
  tells you, as for every setting.
* Use the id as it is, in `speech::transcribe` or `text::embed`. While the model
  is not there (`speech::ready(&id)`, `text::ready(&id)`), your plan's need is
  that model, and the app offers to download it.
* A schema has each of the two at most once. `speech-model` needs the
  permission `speech`, `text-model` the permission `text`.

AI Lyrics and AI Sorting work this way. Jellyfesh Web runs no models: the page
never gets the setting.

## 3. Build

```sh
jf-plugin build                    # target/plugins/<package>.wasm
jf-plugin build --release          # smaller and faster
jf-plugin build --path plugins/subsonic --out /tmp/subsonic.wasm
```

`build` runs `cargo build --target wasm32-unknown-unknown` with
`--cfg getrandom_backend="custom"` (the SDK provides randomness from the
host), wraps the module into a component with `wit-component`, and refuses it
unless it imports only `jellyfesh:plugin/*@1` and exports the whole `source`
world. `pack` and `verify` also check the exports the manifest's
capabilities need (`remote`; `maker`, `appearance`, `discover`, `details`,
`comments` at 1.2; `library` and `download` at 1.3) and that `audio` and
`speech` are imported only with the
manifest's permission. `cargo xtask plugin build <package>` and the plugin tests use the same
code (`tools/jf-plugin/plugin-build`). `opt-level = "s"` in the release
profile gives noticeably smaller components (the official plugins: about
440 KiB).

## 4. Test

The crate compiles for the host too, so plain unit tests work. For the real
thing, `jf-plugin-testkit` builds your component, packs it with your
manifest, schema and icon, signs it with the published test key and installs
it into a real `PluginHost` with production limits, then talks to a mock of
your service on 127.0.0.1 (the host lets the plugin reach it because it is
the configured server). A plugin outside this repository adds it by path,
like the SDK:

```toml
[dev-dependencies]
jf-plugin-testkit = { path = "../jellyfesh/plugins/testkit" }
serde_json = "1.0.154"
```

```rust
use jf_plugin_testkit::*;

#[test]
fn searches() {
    let server = TestServer::start(|request| match request.path() {
        "/api/search" => Response::json(&serde_json::json!([{ "id": "1", "title": "Blue" }])),
        _ => Response::text(404, "not found"),
    });
    let env = Env::new();
    let info = env.install_crate(std::path::Path::new(env!("CARGO_MANIFEST_DIR")), "radio-paradise");
    env.settings(&info.id, serde_json::json!({ "server_url": server.url() }));
    let found = recv(env.host.search(&info.id, "blue", kinds(&[]), page(20))).unwrap();
    assert_eq!(found.items[0].title, "Blue");
}
```

The testkit also drives sign-in flows (`login`, `next_step`, `final_step`,
`fields`), fetches the URLs you hand out the way the engine would (`fetch`),
shows what was requested (`server.requests()`), and finds files containing a
secret (`env.files_containing`). For a service on fixed hosts, the test
package can name a mock instead: `PluginFiles::read(dir)
.with_test_server_setting("test_server")` adds that setting and its origin
to a test copy of the manifest and schema, `env.install_files` installs it,
and your plugin uses the setting when it is present (published packages do
not have it, and the host refuses settings their schema does not name).
Write the mock from the service's official
API documentation, with invented data, never from anyone's account; keep
expected output in golden files. The official plugins' `tests/` folders are
full examples (mock servers, fixtures, golden lyrics).

## 5. Pack

```sh
jf-plugin pack --release                         # target/plugins/<id>-<version>.jfpkg
jf-plugin pack --path plugins/jellyfin --out jellyfin.jfpkg
jf-plugin pack --wasm my.wasm --out my.jfpkg     # an already built component
```

A `.jfpkg` is a zip with `manifest.toml`, `plugin.wasm`, the settings schema
the manifest names, an optional `icon.png` (at most 64 KiB), optional
translations `l10n/<language>.json` (API 1.2) and an optional `SIGNATURE`
(`core/jf-plugin-model/src/package.rs`), at most 16 files. `pack` checks the result
with the host's own package reader, so a package it writes installs: unknown
manifest keys, a schema the allowlist cannot use or a component with WASI
imports are errors here, not in the app.

## 6. Sign and check

```sh
jf-plugin keygen ~/keys/jellyfesh-signing.key    # mode 0600; prints the public key and key id only
jf-plugin sign radio.jfpkg --key ~/keys/jellyfesh-signing.key
JF_PLUGIN_SIGNING_KEY=… jf-plugin sign radio.jfpkg   # in CI, from a secret
jf-plugin verify radio.jfpkg --require-signature
jf-plugin inspect radio.jfpkg                    # or --json
```

A signing key is an ed25519 seed written as 64 hex characters (a trailing
newline is fine), in a file only you can read or in the
`JF_PLUGIN_SIGNING_KEY` environment variable. The tool never prints it.
`sign` replaces any earlier signature; `verify` runs the app's install checks
plus the component check and prints who signed; `inspect` shows the
manifest, capabilities, sign-in kinds, allowlist, settings, signature and key
id, entries and the component's imports and exports, even for a broken
package.

The app shows a package as **Official** only when a key in its trust list
signed it: the Jellyfesh release key (key id `0e446b8fb5b07d74`), whose
private half is kept outside the repository. Any other valid signature makes
a community package, and the app remembers its key on first install. The
published test key (`--trust-test-key`) is for tests only.

## 7. Release packages of the bundled plugins

```sh
plugins/release.sh
```

Run from the repository root, it builds the plugins the apps bundle in
release mode and writes exactly

* `dist/plugins/org.jellyfesh.subsonic.jfpkg`
* `dist/plugins/org.jellyfesh.jellyfin.jfpkg`
* `dist/plugins/org.jellyfesh.qqmusic.jfpkg`
* `dist/plugins/org.jellyfesh.spotify.jfpkg`
* `dist/plugins/org.jellyfesh.netease.jfpkg`
* `dist/plugins/community.unofficial.netease.jfpkg` (community, unsigned)
* `dist/plugins/community.unofficial.qqmusic.jfpkg` (community, unsigned)

When `JF_PLUGIN_SIGNING_KEY` is set and not empty it must hold the Jellyfesh
release key (64 hex characters): the official packages are signed with it
and must then verify as Official, or the script fails and removes the
package, so a wrong secret cannot ship packages the apps refuse.
`JF_PLUGIN_ALLOW_UNTRUSTED_KEY=1` accepts another key (a fork, a dry run).
Without the variable the packages are unsigned. The script says which, never
prints the key, and needs only Rust with the `wasm32-unknown-unknown`
target (it builds `jf-plugin` on the way), so it runs on a plain
`ubuntu-24.04` runner. The release workflow (`.github/workflows/release.yml`)
runs it with the secret; the apps bundle the files from `dist/plugins/`, and
the same packages are published as separate downloads.

The two community packages never get a signature: the script packs them
without `JF_PLUGIN_SIGNING_KEY` in their environment and fails if one comes
out signed, or with the tests' `mock_origin` setting. Every direct download,
Jellyfesh Web too (`platforms/web/scripts/build-plugins.mjs`), bundles them,
off until the person turns on Allow Unofficial Plugins; the store packages
leave them out (ADR-0033). In Jellyfesh Web their services need the
person's relay, as they do not let a web page on another site call their web
interfaces (CORS).

## Command reference

| Command | Does |
| --- | --- |
| `jf-plugin new <name> [--path DIR] [--id ID] [--author NAME] [--sdk DIR]` | a plugin crate from the template |
| `jf-plugin build [--release] [--path DIR] [--out FILE] [--target-dir DIR]` | the crate → a checked component |
| `jf-plugin pack [--release] [--path DIR] [--wasm FILE] [--out FILE] [--key FILE]` | manifest + component + schema + icon → `.jfpkg` |
| `jf-plugin keygen <FILE> [--force]` | a new signing key, mode 0600, never printed |
| `jf-plugin sign <PACKAGE> [--key FILE] [--out FILE]` | signs with the key file or `JF_PLUGIN_SIGNING_KEY` |
| `jf-plugin verify <PACKAGE> [--require-signature] [--require-trusted] [--trust-key HEX] [--trust-test-key]` | the app's install checks; exit status 1 when they fail |
| `jf-plugin inspect <PACKAGE> [--json]` | manifest, capabilities, signature, key id, entries, imports |
