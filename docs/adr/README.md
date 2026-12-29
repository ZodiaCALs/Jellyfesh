# Architecture decision records

Each record states the context, the options, the decision, what was
verified and where, and what would make us revisit it. Status values:
**Proposed** (awaiting your approval), **Accepted**, **Superseded**.
Facts carry a check date because library and platform facts drift; ADR-0014
holds the pinned versions.

| ADR | Title | Verify item from the brief | Status |
| --- | --- | --- | --- |
| [0001](0001-headless-core-and-data-flow.md) | Headless core, unidirectional data flow, playback anchor | | Proposed |
| [0002](0002-ffi-bindings.md) | FFI: UniFFI for Swift and Kotlin; C# over a C ABI | "Verify current maturity" (uniffi-bindgen-cs) | Accepted (updated) |
| [0003](0003-plugin-runtime.md) | Plugin runtime: wasmtime (wasmi cannot host WIT components) | "Benchmark both" | Proposed |
| [0004](0004-plugin-packaging-and-sandbox.md) | Plugin package, WIT world, permissions, signing | | Proposed |
| [0005](0005-android-glass.md) | Android glass: Cloudy behind `GlassSurface` | "Pin its version, backdrop API may be alpha"; Cloudy licence | Proposed |
| [0006](0006-linux-glass.md) | Linux glass: GTK blur render nodes | "GTK blur render nodes (verify)" | Proposed |
| [0007](0007-macos-windows-glass.md) | macOS and Windows materials | | Proposed |
| [0008](0008-codecs-and-gapless.md) | Codec coverage and gapless playback | "Check current docs and versions" (symphonia) | Proposed |
| [0009](0009-audio-output.md) | Audio output and device switching | AAudio/Oboe on Android (cpal) | Proposed |
| [0010](0010-apple-music.md) | Apple Music vendor adapters | Service API and terms | Deferred (commercial) |
| [0011](0011-spotify.md) | Spotify: Remote mode and Web API only | Service API and terms | Deferred (commercial) |
| [0012](0012-community-plugins.md) | Community plugins: distribution and limits | Wrapper licences; signing components | Proposed |
| [0013](0013-design-language.md) | Misty design language, tokens and deviations | | Proposed |
| [0014](0014-dependency-baseline.md) | Dependency baseline (checked 2026-11-05) | "Check current docs and versions" | Proposed |
| [0015](0015-secrets-and-credentials.md) | Secrets and credentials | OS keystores; no stored passwords | Proposed |
| [0016](0016-distribution-licence-versions.md) | Distribution, licence and versions | Your answers 2, 3, 9, 14 | Accepted |
| [0017](0017-app-icon-defaults-and-picker.md) | App icon defaults and the icon picker | Your icon decision | Accepted |
| [0018](0018-plugin-api-1-1.md) | Plugin API 1.1: links and remote sessions | Service APIs (v0.0.6) | Accepted |
| [0019](0019-ai-lyrics.md) | AI Lyrics: plugin API 1.2 audio and speech, Whisper on the device | Your AI lyrics answers (v0.0.7) | Accepted |
| [0020](0020-customize.md) | Customize: appearance plugins and the Look slice | Your Customize answer (v0.0.7) | Accepted |
| [0021](0021-jellyfesh-pro.md) | Jellyfesh Pro, editions and commercial readiness | Your Free + Pro answer (v0.0.7) | Accepted |
| [0022](0022-discover-details-comments.md) | Discover, details, comments, covers and the lyrics bar | Your v0.0.7 additions | Accepted |
| [0023](0023-one-layout-web-reference.md) | One layout in every app: Jellyfesh Web's | Your v0.0.8 UI answer | Accepted |
| [0024](0024-source-library-search-by-source.md) | Sources' likes and playlists, and search by source (API 1.3) | Your v0.0.8 import answer | Accepted |
| [0025](0025-downloads.md) | Downloads from your own servers | Your v0.0.8 download request | Accepted |
| [0026](0026-quality-menu-mini-player.md) | Streaming quality in the bar, and the mini player window | Your v0.0.8 bar and window requests | Accepted |
| [0027](0027-source-rows-ready-search-one-keychain-item.md) | Source songs keep their album, artist and link; search asks ready sources; one Keychain item on macOS | Your v0.0.8 screenshots | Accepted |
| [0028](0028-add-collections-searchable-netease-preset.md) | Whole collections join playlists, the core says which sources a search asks, NetEase in Add a Source | The v0.0.9 round's gaps | Accepted |
| [0029](0029-accounts-quality-levels-community-downloads.md) | Several accounts per source, Hi-Res and Master (API 1.4), downloads from community plugins, what a source offers, the Blurred Cover, Misty 1.2 | Your v0.0.10 list | Accepted |
| [0030](0030-ai-sorting.md) | AI Sorting: groups by language, singer, style and mood, with a text model on the device | Your AI Sorting answers (v0.0.10) | Accepted |
| [0031](0031-csv-playlists-for-you-faster-sources.md) | CSV playlists, For You, and sources that answer side by side | Your v0.0.10 list (CSV, For You, speed) | Accepted |
| [0032](0032-pro-codes.md) | Pro codes, a signed list on GitHub, and the owner's controller | Your v0.1.0 Pro codes request | Accepted |
| [0033](0033-allow-unofficial-plugins.md) | Allow Unofficial Plugins: the apps include them again, and one switch allows them all | Your "Include and allow all" answer (v0.1.0) | Accepted |
| [0034](0034-download-customization.md) | Download customization: name parts, lyrics and cover files, the tags written, and Downloads on the web | Your v0.1.0 download choices (2026-12-07) | Accepted |
| [0035](0035-radio.md) | Radio, similar songs (API 1.5), and sources kept out of AI | Your v0.1.0 Radio request | Accepted |
| [0036](0036-qr-and-key-sign-in.md) | QR and key sign-in: a QR code beside Jellyfin's Quick Connect code (plugin API 1.5), API keys for Subsonic, and where no QR code is possible | Your "QR code sign-in for every service" request (v0.1.0) | Accepted |
| [0037](0037-faster-pages-covers-search-sources.md) | Faster pages, covers, search and sources: read indexes, thumbnails off the library's lock, search kind by kind, compiled plugins kept, Discover's last page at once | Your v0.1.0 speed request (2026-12-07) | Accepted (§4 Proposed) |
| [0038](0038-now-playing-crisp-lyrics-translation-links-vinyl.md) | Now Playing: crisp lyrics (no glow, no inactive-line depth), the translation button, artist and album links, the vinyl record (Pro) | Your v0.1.1 Now Playing requests (2026-12-14) | Accepted |
| [0039](0039-customize-looks.md) | Customize looks: the interface font (plugin API 1.6), glass styles and the Fluid backdrop, all Jellyfesh Pro | Your v0.1.1 "fonts, blur presets, fluid background" request | Accepted |
| [0040](0040-radio-range-and-explore.md) | Radio's range: a second hop, the artists' songs, the liked songs in turn, one artist at a time, and Explore (Familiar, Balanced, Adventurous) | Your v0.1.1 "allow radio to reach songs in a wider range" request: both wider by default and Explore | Accepted |
| [0041](0041-choose-at-each-download.md) | Choose at each download: the Download sheet, Ask Each Time, and the Flatpak's downloads folder | Your v0.1.1 download request ("Choose at each download") | Accepted |
| [0042](0042-installers-guide-welcome.md) | Installers that let you choose where, an installation guide, and a first-launch welcome | Your v0.1.1 installation path and guide request | Accepted |
| [0043](0043-pro-devices-limits-expiry-review.md) | Pro devices, device limits, expiry dates and reviewing codes: a Pro server on the owner's Cloudflare account, list format 2, and the controller's details | Your v0.1.1 devices, expiry and review request | Accepted |
| [0044](0044-refresh-whole-lists-and-card-corners.md) | Refresh on every page (one command per page kind, past the caches), a Shuffle that gathers a source's whole list (5,000 songs at most, with Cancel), and rows that round with their card | Your v0.1.1 "refresh button for each page", "load all the playlist when shuffle" and "layout problems in the corner" requests | Accepted |
| [0045](0045-faster-switching.md) | Faster switching: shorter switching tokens, opacity and transforms only, pages kept, nothing animating out of sight | Your v0.1.1 "optimize the animations switching panels and windows" request | Accepted (token values Proposed) |
| [0046](0046-try-looks-before-keeping.md) | Trying looks before keeping them: Settings › Appearance and Customize try a look on the whole app, with Keep and Undo; Pro looks are a preview, kept with Pro | Your v0.1.1 hotfix "appearance change preview" request: both pages, try on the whole app, preview only without Pro | Accepted |
| [0047](0047-opening-animation.md) | The opening animation: the app icon draws itself over the window while Jellyfesh loads, with a switch in Settings | Your v0.1.2 "opening animation for jellyfesh icon" request | Accepted |
| [0048](0048-plugin-guide.md) | The plugin guide, "Managing Plugins": five short pages with the real controls, shown once after the welcome guide | Your v0.1.2 "tutorial of managing plugins for the first startup" request | Accepted |
| [0049](0049-mini-player-window.md) | The mini player's layouts (Card, Cover, Bar), shapes and sizes, resolved by the core, and Hide at the Screen's Edge (Pro) | Your v0.1.2 "adjust the shape and size of the small preview window", "more layout options for the small window" and "hide the small window to the side of the screen for pro users" requests: Cover and Bar | Accepted |
| [0050](0050-page-layouts.md) | Page layouts: the top bar with the search field, the icon rail, and a compact Home | Your v0.1.2 "more main page layout options" request: the top bar, the icon rail and the compact Home | Accepted |
| [0051](0051-lyrics-stay-still.md) | Lyrics that stay still: one layout for each line, one rule for pauses, a click to jump, and Gradual Change | Your v0.1.2 lyrics requests: the layout fix, jumping on a click, and "everything softly" as one switch | Accepted |
| [0052](0052-shortcut-keys.md) | Shortcut keys: the person's own, recorded in Customize | Your v0.1.2 "allow customize Shortcut key in the plugin" request | Accepted |
| [0053](0053-long-lists-and-rate-limits.md) | Long lists and busy services: far fewer requests to NetEase, waits instead of errors, and lists that go on loading behind the music, with a notice in their place instead of "Playback Problem" | Your v0.1.2 "optimize the netease experience" request | Accepted |
| [0054](0054-pro-sessions-and-the-control-panel.md) | Sessions of every Pro code, a server the signed list names, asking before a device signs in, and the control panel as an app | Your v0.1.2 "i want to know the loggin session of each code" and "make the control panel more beautiful" requests; the server on your Cloudflare account | Accepted |

The service-by-service findings behind 0010–0012 are in
[`../sources-report.md`](../sources-report.md).
