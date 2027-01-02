<p align="center">
  <img src="website/assets/icon-opening.svg" width="112" height="112" alt="The Jellyfesh app icon, a jellyfish that draws itself">
</p>

<h1 align="center">Jellyfesh</h1>

<p align="center">
  <strong>An elegant, lightweight music player for macOS, Windows, Linux, Android and the web.</strong><br>
  Your own music and the services you use, with lyrics that follow every word.
</p>

<p align="center">
  <a href="https://github.com/ZodiaCALs/Jellyfesh/actions/workflows/ci.yml"><img src="https://github.com/ZodiaCALs/Jellyfesh/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/ZodiaCALs/Jellyfesh/actions/workflows/web.yml"><img src="https://github.com/ZodiaCALs/Jellyfesh/actions/workflows/web.yml/badge.svg?branch=main" alt="Jellyfesh Web status"></a>
</p>

> **v0.2.0 "Movement".** The whole app moves, Lively, Calm or not at all;
> lyrics light up word by word, and a menu beside them has their font, size,
> weight and colour; your language is a choice in Settings; you sign in to
> Jellyfesh Pro with an account instead of a code, and its server runs on a
> NAS too; sources work behind a proxy or a VPN; AI Lyrics has ten models to
> choose from; and on Windows the window's corners match the app in it and
> the app's folder is tidy. Read the
> [release notes](docs/releases/v0.2.0.md) for what is new, what has been
> tested and what is known not to work yet.

<p align="center">
  <a href="https://zodiacals.github.io/Jellyfesh/#new"><img src="website/assets/lyrics-sing.svg" width="100%" alt="Lyrics that light up word by word: each word fills as it is sung and rises a little, the last one swells letter by letter, and the lines glide up"></a><br>
  <sub>Lyrics as Jellyfesh draws them, with an invented song. Try their size and colour on <a href="https://zodiacals.github.io/Jellyfesh/#new">the website</a>.</sub>
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <picture><source media="(prefers-color-scheme: dark)" srcset="website/assets/shots/lyrics-look-dark-desktop-mock-server.webp"><img src="website/assets/shots/lyrics-look-light-desktop-mock-server.webp" alt="Now Playing with Lyrics Look open beside the lyrics: size, font, weight, colour and the switches for the words"></picture>
      <p><strong>Lyrics Look.</strong> Any font and any size, beside the lyrics it changes; with Jellyfesh Pro their weight and colour too.</p>
    </td>
    <td width="50%" valign="top">
      <picture><source media="(prefers-color-scheme: dark)" srcset="website/assets/shots/your-account-dark-desktop-mock-server.webp"><img src="website/assets/shots/your-account-light-desktop-mock-server.webp" alt="Your Account: the name, how Pro stands, and the devices that are signed in, each with Sign Out"></picture>
      <p><strong>Your account.</strong> Sign in to Jellyfesh Pro with a name and a password instead of a code, and see every device that is.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/linux/on-device-models-light.png" alt="The on-device models of AI Lyrics on Linux: ten, from Tiny to Large, each with its size, what it is good at and the memory it needs">
      <p><strong>Ten models</strong> for AI Lyrics on your own device (Jellyfesh Pro), from a small quick one to the most accurate.</p>
    </td>
    <td width="50%" valign="top">
      <picture><source media="(prefers-color-scheme: dark)" srcset="website/assets/shots/home-top-bar-compact-dark-desktop-mock-server.webp"><img src="website/assets/shots/home-top-bar-compact-light-desktop-mock-server.webp" alt="Home under the Top Bar: the places and the search field in one bar, and small rows in columns"></picture>
      <p><strong>Your layout, your language.</strong> The places in a sidebar, a top bar or a rail of icons, in English, 简体中文, 繁體中文 or 日本語, whatever your system's language is.</p>
    </td>
  </tr>
</table>

<p align="center"><sub>Jellyfesh Web and the Linux app, with invented sample music, names and devices.</sub></p>

<p align="center">
  <a href="https://zodiacals.github.io/Jellyfesh/#film"><img src="website/assets/video/jellyfesh-v0.1.1-refrain-play.jpg" width="720" alt="Play the Jellyfesh film, v0.1.1 Refrain, on the website"></a><br>
  <sub><a href="https://zodiacals.github.io/Jellyfesh/#film">Watch the film</a> (2:56) on <a href="https://zodiacals.github.io/Jellyfesh/">the website</a>, or download it as an <a href="website/assets/video/jellyfesh-v0.1.1-refrain.mp4">MP4</a>. Simulated screens with sample content, made for v0.1.1.<br>
  <a href="https://zodiacals.github.io/Jellyfesh/films.html">Earlier films</a>: <a href="https://zodiacals.github.io/Jellyfesh/films.html#v0.1.0">v0.1.0 Overture</a> (2:29) and <a href="https://zodiacals.github.io/Jellyfesh/films.html#v0.0.7">v0.0.7 Verse</a> (1:10).</sub>
</p>

## Highlights

- **Your music, beautifully.** A library of your own folders, with albums,
  artists, songs, playlists, favourites and play history, fast search
  (including short Chinese and Japanese queries) and folders that stay up to
  date by themselves. Playlists import from other services' CSV exports and
  export to CSV.
- **Radio.** Songs like your liked songs, a few at a time, from your
  library and your sources: your liked artists' other songs, songs like the
  songs it found, a liked song now and then and never one you just heard.
  **Explore** sets how far it reaches, from Familiar to Adventurous.
- **Lyrics that follow every word.** Word-timed lyrics from LRC, enhanced
  LRC, TTML and WebVTT, with translations (shown or hidden from Now Playing)
  and romanization, synchronised to within about 10 ms of what you hear. Each
  word fills as it is sung and rises a little, and a long note swells letter
  by letter. **Lyrics Look**, a menu beside them, has any font and any size
  and, with Pro, their weight and colour. They show in Now Playing, a lyrics
  bar and a floating Desktop Lyrics window; click a line to play from there.
- **AI Lyrics** (Pro). Synced lyrics for songs that have none, and timing
  for plain lyrics: on your device with one of ten open Whisper models, from
  a small quick one to the most accurate, or online with your own OpenAI,
  Groq or self-hosted key, only after you agree.
- **AI Sorting** (Pro). Group a playlist by language, singer, style or
  mood on your device, then sort it or make a playlist for each group.
- **Customize** (Pro). Corners, glass and its styles, aurora, any font on
  your device, text size, density and layout, the Fluid backdrop and a
  turning vinyl record, applied live in every app, and shortcut keys of your
  own on computers.
- **Servers and services in one place.** Jellyfin, Navidrome and other
  Subsonic servers; QQ Music, Spotify and NetEase Cloud Music through
  official plugins; Apple Music on macOS. Sign in to Jellyfin from your
  phone with a QR code, or to Navidrome with an API key. Every source opens
  on its own Discover page; Get Info shows the sound's real quality; your
  library and servers answer one search together, with a tab for each
  source; your sources' likes, albums, artists and playlists sit beside
  your own; For You gathers their recommendations; each source can hold
  several accounts; each service keeps its own view where its terms ask
  for it. Refresh loads any page again from your sources, and Shuffle
  gathers a source's whole album, playlist or liked songs. They go through
  your system's proxy, one you enter, or your VPN, as your browser does, and
  say in your language what is in the way when a service can't be reached.
- **Offline and in your control.** Download albums and playlists from your
  own Jellyfin or Navidrome server to play offline, and songs your account
  can already play from the unofficial plugins, with the folder, quality and
  tags you choose at each download or once in Settings, file names put
  together part by part, and the cover and lyrics saved beside each song.
  Pick the streaming quality from the player bar, up to Master and Hi-Res
  where a source offers them.
- **Your layout, your mini player.** The places in a sidebar, along the top
  with the search field or in a narrow rail; Home in rows of covers or
  compact. A mini player above your other windows as a card, a cover or a
  bar, rounded, square or round, at any size; with Pro it hides at the
  screen's edge until you point at it.
- **Luminous design.** The colour of the cover fills the room: an aurora at
  the artwork's hue, glass where it helps, a Now Playing stage with large
  lyrics, artist and album names that open their pages and every control
  in one floating dock. Light and dark, with Reduce Motion and Transparency
  honoured everywhere.
- **It moves.** Covers grow into their pages, panels slide to the side you
  choose, rows glide to their places and the next song comes from its own
  side: Lively, Calm or Off. Nothing waits for it; a page takes clicks from
  its first frame.
- **Careful playback.** Gapless playback, crossfade that keeps albums
  continuous, ReplayGain, a ten-band equalizer with presets, and output
  device switching while playing.
- **Private and contained.** No account needed, no analytics and no
  tracking, and nothing about you is sent anywhere unless you sign this
  device in to Jellyfesh Pro, with a code or an account. Every online source
  is a sandboxed WebAssembly plugin that can reach only the servers its
  manifest names, within strict CPU, memory and time limits; sign-ins are
  kept in your system's keychain.
- **One app, one layout, five platforms.** The same places, words, steps
  and layout in every app, Jellyfesh Web's, each drawn natively over one
  Rust core ([`docs/ui.md`](docs/ui.md), ADR-0023). English, Simplified
  Chinese, Traditional Chinese and Japanese: choose yours in Settings,
  whatever your system's is.

## Platforms

| App | Requirements | Status in v0.2.0 |
| --- | --- | --- |
| **macOS** (SwiftUI) | macOS 14.2 or later, Apple silicon or Intel | Released. A disk image, or an installer package for you or for all users; built and tested by CI; signed and notarized when the release has the Apple signing secrets (the installer package also needs its Developer ID Installer secrets). |
| **Windows** (WinUI 3, .NET 10) | Windows 10 version 1809 or later, x64 or Arm64 | Released. One installer, for you or for all users, in the folder you choose; built, tested and started by CI on every change; signed when the release has the Windows signing secrets. |
| **Linux** (GTK 4, libadwaita) | x86_64, with Flatpak; the tarball needs GTK 4.14 and libadwaita 1.5 or later (Ubuntu 24.04, Debian 13, Fedora 40 and later) | Released. Flatpak (with its GNOME runtime from Flathub), or a tarball whose `install.sh` asks where to install. |
| **Android** (Jetpack Compose) | Android 8 or later | Released, as an unofficial APK unless the release has Jellyfesh's Android signing key. Built and tested by CI; asks for Local Network access on Android 17. |
| **Jellyfesh Web** (Svelte, WebAssembly) | A current Chromium-based browser (others untested) | Released. Online at [the website's `/app/`](https://zodiacals.github.io/Jellyfesh/app/) and as a static folder to host yourself. |

The macOS, Windows and Android apps are built and tested by continuous
integration on every change (the Windows app is also started there), but
this release's builds have not been run on physical devices; see the
release notes' known limitations. Jellyfesh is free, Radio, downloads and
QR sign-in included; **Jellyfesh Pro** adds AI Lyrics, AI Sorting,
Customize and the lyrics' weight and colour, and lets the mini player hide at
the screen's edge. It is unlocked in Settings › Extensions › Jellyfesh Pro,
with a code or, when the seller uses the Jellyfesh Pro server, with an
account of your own: a name and a password, which never leaves your device.
A code can have an expiry date and, with the server, a device limit;
Jellyfesh asks before it signs a device in with a code entered earlier
([ADR-0021](docs/adr/0021-jellyfesh-pro.md),
[ADR-0032](docs/adr/0032-pro-codes.md),
[ADR-0043](docs/adr/0043-pro-devices-limits-expiry-review.md),
[ADR-0054](docs/adr/0054-pro-sessions-and-the-control-panel.md),
[ADR-0057](docs/adr/0057-accounts.md)). The server runs for free on
Cloudflare, or on a NAS or any computer with Docker
([`docs/pro-server.md`](docs/pro-server.md)).

## Sources

| Source | What you get | What you need |
| --- | --- | --- |
| **Your music folders** | The full library: playback, lyrics, playlists, favourites | Nothing |
| **Jellyfin** | Browse, search and stream your server | Your Jellyfin server |
| **Navidrome, Subsonic, OpenSubsonic** | Browse, search and stream your server | Your server (Navidrome, Airsonic, Gonic, Ampache and others) |
| **QQ Music** (official API, beta) | Search, charts, daily picks and playlists; songs open in QQ Music | Your own personal QQ Music API key |
| **Spotify** (remote control, beta) | Search and browse your library, then play on your own Spotify devices with Jellyfesh as the remote | Spotify Premium; sign in with your Spotify account (or use your own Spotify developer app) |
| **NetEase Cloud Music** (official open platform, beta) | Your playlists, streamed in Jellyfesh | Your own NetEase open-platform App ID and key |
| **Apple Music** (macOS, beta) | Search and play the Apple Music catalogue through MusicKit | An Apple Music subscription, and a build signed with Jellyfesh's MusicKit identity (not yet available) |
| **NetEase Cloud Music** (unofficial, community) | Search, your liked songs and playlists, streaming and synced lyrics | Sign in by QR code with your NetEase Cloud Music account, or paste the cookies of a browser that is signed in; turn on Allow Unofficial Plugins first |
| **QQ Music** (unofficial, community) | Search, your liked songs and playlists, streaming and synced lyrics | Sign in by QR code with WeChat or QQ; turn on Allow Unofficial Plugins first |
| **Other unofficial plugins** | Plugins you install from a file, off until you allow them | Allow Unofficial Plugins |

Official plugins are bundled with the apps and signed with the Jellyfesh
release key (see the release notes' "Signing and trust"); each uses the
service's own official interface. The two **unofficial community plugins**
let you sign in to NetEase Cloud Music or QQ Music with just your account
and a QR code. Every download includes them, installed but off; the
app-store versions leave them out (ADR-0033). They use the services' private
web interfaces and are not signed by Jellyfesh. **Settings › Sources ›
Allow Unofficial Plugins** turns them all on after one warning: they may
break the service's terms and stop working at any time, they are for
personal use only, and downloading from them breaks the service's terms. No
plugin works around a paywall, region lock or other restriction. All
service plugins have so far been tested against mock services only. Plugin
pages: [`docs/plugins/`](docs/plugins/).

## Download

Releases are published on the
[GitHub releases page](https://github.com/ZodiaCALs/Jellyfesh/releases)
with downloads for each platform: `Jellyfesh-<version>-macOS.dmg` (drag
Jellyfesh into any folder) and `-macOS.pkg` (an installer, for you or for all
users), `-Windows-Setup.exe` (x64 and Arm64: for you without administrator
rights, or for all users, in a folder you choose), `-Linux.flatpak` and
`-Linux-x86_64.tar.gz` (its `install.sh` asks where), `-Android.apk`
(`-Android-Unofficial.apk` when the release is built without Jellyfesh's
Android signing key: a later version can't install over it, so uninstall it
first) and `-Web.zip`, plus `-Community-Plugins.zip` with the unofficial
plugins as files (the apps include them; the zip is for installing one
again after uninstalling it), `-Pro-Server.zip` for sellers who run the
Jellyfesh Pro server themselves, and `SHA256SUMS.txt`. Each release's text
says how to install each file, and the
[installation guide](docs/install.md) has each platform's steps, where
Jellyfesh goes and how to choose another folder, and how to uninstall. A
build that is not signed yet says so in the release's text: macOS then asks
you to allow the app once in System Settings › Privacy & Security, and
Windows SmartScreen may ask you to confirm. Each installer shows a short
guide first, and every app opens a welcome guide at its first launch.

## Building from source

Jellyfesh is a Rust workspace (the toolchain is pinned in
`rust-toolchain.toml`) with one app per platform under
[`platforms/`](platforms/).

```bash
cargo test --workspace                                  # the core, plugin host, CLI and the Linux app
cargo run --release -p jellyfesh-gtk                    # the Linux app (needs GTK 4.14+ and libadwaita 1.5+)
cargo run --release -p jf-cli -- scan ~/Music           # jf, the command-line player
cargo run --release -p jf-cli -- play "an album" --lyrics
```

Each app's build is described in [`docs/macos.md`](docs/macos.md),
[`docs/windows.md`](docs/windows.md), [`docs/android.md`](docs/android.md)
and [`docs/web.md`](docs/web.md); the Linux packaging is in
[`platforms/linux/packaging/`](platforms/linux/packaging/). Plugins are
built with [`tools/jf-plugin`](tools/jf-plugin/) and the SDK in
[`plugins/sdk`](plugins/sdk/) ([`docs/plugins/authoring.md`](docs/plugins/authoring.md)).

## Documentation

| Topic | Where |
| --- | --- |
| Release notes and version history | [`docs/releases/`](docs/releases/), [`CHANGELOG.md`](CHANGELOG.md) |
| Installing, where each app goes and how to uninstall | [`docs/install.md`](docs/install.md) |
| One UI in every app (places, words, settings, keys, Luminous) | [`docs/ui.md`](docs/ui.md) |
| Shortcut keys: the commands, each platform's keys, and how an app reads and records one | [`docs/shortcut-keys.md`](docs/shortcut-keys.md) |
| Accounts for Jellyfesh Pro: what the apps show and say, what is sent and what is kept | [`docs/accounts.md`](docs/accounts.md) |
| The Jellyfesh Pro server, step by step: on Cloudflare, or on a NAS with a free tunnel, Cloudflare's or your own address | [`docs/pro-server.md`](docs/pro-server.md) |
| Signing a device in with a Jellyfesh Pro code: when the apps ask, and the words | [`docs/sign-in-this-device.md`](docs/sign-in-this-device.md) |
| Proxies and VPN programs: the setting, and what each app asks its system | [`docs/proxy.md`](docs/proxy.md) |
| The AI models on your device: each one's size, what it needs, and the list to choose from | [`docs/models.md`](docs/models.md) |
| Busy sources: what an app shows while a long list waits, and the words | [`docs/busy-sources.md`](docs/busy-sources.md) |
| The core API and the FFI | [`docs/core-api.md`](docs/core-api.md), [`docs/ffi.md`](docs/ffi.md) |
| Plugins: SDK, authoring, official plugins | [`docs/plugins/`](docs/plugins/) |
| Architecture and decision records | [`docs/architecture.md`](docs/architecture.md), [`docs/adr/`](docs/adr/) |
| Testing | [`docs/testing.md`](docs/testing.md) |
| Publishing (CI, releases, the website) | [`docs/github.md`](docs/github.md) |
| Design tokens and controls | [`design/tokens.json`](design/tokens.json), [`docs/design-tokens.md`](docs/design-tokens.md), [`docs/design-controls.md`](docs/design-controls.md) |
| Repository layout | [`docs/repo-layout.md`](docs/repo-layout.md) |

## Feedback and security

Please report bugs and ideas through
[GitHub Issues](https://github.com/ZodiaCALs/Jellyfesh/issues). Report
security problems privately through the repository's **Security** tab
(Report a vulnerability) rather than in a public issue.

## Legal

Copyright © 2026 ZodiaCALs. All rights reserved. No licence has been
granted yet (see [ADR-0016](docs/adr/0016-distribution-licence-versions.md));
third-party components keep their own licences, listed in
`THIRD_PARTY_NOTICES.md` inside every app. Drafts of the licence agreement,
privacy policy and terms of sale for Jellyfesh Pro are in
[`legal/`](legal/README.md); they are not in force until a lawyer has
reviewed them.

QQ Music is a trademark of Tencent; Spotify is a trademark of Spotify AB;
NetEase Cloud Music is a trademark of NetEase, Inc.; Apple Music is a
trademark of Apple Inc.; Jellyfin, Navidrome and Subsonic belong to their
respective owners. Jellyfesh is an independent project and is not
affiliated with, endorsed by or sponsored by any of them.
