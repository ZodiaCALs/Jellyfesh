# Subsonic and OpenSubsonic servers

The Subsonic plugin plays your music from your own server: Navidrome, Gonic,
Airsonic, LMS, Ampache and the other servers that speak the Subsonic API.
It comes with every Jellyfesh app and updates with it; the same plugin is
also published as a separate download (`org.jellyfesh.subsonic`, signed with
the Jellyfesh release key). What it stores and where: `plugins/subsonic/README.md`.

## Which servers

* Any server with the **Subsonic API 1.13.0 or newer** (the version that
  introduced token sign-in) and JSON answers.
* On **OpenSubsonic** servers the plugin also uses, when the server offers
  them: **API keys** (`apiKeyAuthentication`), **form POST** (requests in the
  body, so your sign-in stays out of web-server logs) and **structured
  lyrics** (`songLyrics`, synced lyrics by song).
* Navidrome offers form POST and structured lyrics since 0.51, and API keys
  since 0.65.0 (2026-11-29): one key per player, made under **Players & API
  keys**.

The plugin was tested against a mock server written from the OpenSubsonic
documentation, not yet against a live server.

## Before you start

You need the address you open your server at, for example
`http://192.168.1.20:4533` (Navidrome's usual port) or
`https://music.example.com`. If the server runs under a path behind a
reverse proxy, include it (`https://example.com/navidrome`), but not a page
of its web app. From Jellyfesh v0.2.0 the address may be without its beginning:
`192.168.1.20:4533` or `nas.local` is taken as http, `music.example.com` as
https. A server on your home network works: Jellyfesh lets the plugin reach
that one address, always directly, never through a proxy.

If your server offers API keys, create one for Jellyfesh in your server's
settings (see its documentation for where; on Navidrome, open **Players &
API keys**, choose or create a player and generate a key); you can revoke it
there at any time.

There is no QR code or code to approve on another device for Subsonic
servers: the OpenSubsonic API has no such sign-in (ADR-0036). The API key is
the sign-in that keeps your password off this device.

## Set it up

1. In Jellyfesh's Sources settings, open **Subsonic** and enter the server
   address.
2. Sign in:
   * **API key** (**Enter API Key**, the first way offered): paste the key.
     If your server offers API keys, this is the recommended way, as the
     OpenSubsonic API recommends. Jellyfesh sends it as `apiKey`, never with
     a user name (`u`), checks it with `ping` and reads the account's name
     with `tokenInfo`. A server that does not list `apiKeyAuthentication` is
     told to use the user name and password instead.
   * **User name and password** (**Sign In**): Jellyfesh makes one token
     from your password on your device, checks it with the server and keeps
     only the token. It works like a password for this server, so it stays
     in your system's keystore. From Jellyfesh v0.1.0 it is offered beside
     the API key on servers that offer keys too (Navidrome 0.65 still takes
     tokens), and its form says the key is the recommended way; a server
     that no longer takes tokens says so.

If the address uses plain `http` and is not on your local network, the form
says so: your sign-in would travel unencrypted, so use `https` if the
server offers it.

## Settings

| Setting | Values | What it does |
| --- | --- | --- |
| Server address | a URL | where your server is |
| Format when the server converts | `mp3` (default), `opus`, `aac` | what the server converts to when it has to |

The streaming quality is Jellyfesh's own (Settings › Playback › Streaming,
or the quality menu in the player bar, from v0.0.8). Version 0.0.8 of the
plugin no longer has a quality setting of its own; a quality you had set
there is kept once, as Jellyfesh's.

| Quality | Limit | You get |
| --- | --- | --- |
| lossless | none | the original file, if Jellyfesh plays its format; otherwise a 320 kbit/s conversion |
| high | 320 kbit/s | the original file if Jellyfesh plays its format and it is within the limit; otherwise a conversion at the limit |
| normal | 192 kbit/s | the same |
| low | 96 kbit/s | the same |

Jellyfesh plays FLAC, MP3, AAC and ALAC (M4A, MP4), Ogg Vorbis and Opus, WAV,
AIFF, CAF and Matroska audio. Anything else, such as WMA, is converted.

## What you can do

* **Search** artists, albums and tracks.
* **Browse** artists → albums → tracks; album lists (recently added, recently
  played, most played, random, A to Z, by artist); playlists; starred songs,
  albums and artists.
* **Lyrics** come from the server: synced lyrics need a server with
  structured lyrics; otherwise plain lyrics are looked up by artist and
  title. Lyrics for tracks from other sources are found by title, artist and
  length.
* **Favourites and Playlists** (Jellyfesh v0.0.8) show your starred songs,
  albums and artists, newest first, and the playlists your server lists for
  you: your own, and other accounts' public playlists, which count as ones
  you follow.
* **Download** (Jellyfesh v0.0.8, not in Jellyfesh Web's queue) needs the
  download role on your account; on Navidrome, downloads must be turned on
  (`EnableDownloads`, on by default). Jellyfesh always downloads through the
  server's `download` call:
  * **Original** is the file exactly as the server keeps it.
  * **High**, **Normal** and **Low** are converted by Navidrome, to Opus if
    your conversion format is Opus and to MP3 otherwise, at 320, 192 or
    128 kbit/s, when the file is above that or in a format Jellyfesh cannot
    play. Other servers' `download` only sends original files, so they
    download the original at every quality.
* **Similar songs** need a server that finds them (often through an external
  service it is configured with); otherwise the list is empty. From
  Jellyfesh v0.1.0, **Radio** uses them: `getSonicSimilarTracks` where the
  server offers `sonicSimilarity`, else `getSimilarSongs` for the song,
  then `getSimilarSongs2` for its artist. When a server finds none, Radio
  plays your liked songs instead.
* **Discover** (Jellyfesh v0.0.7): shelves of the server's album lists,
  Recently Added, Most Played, Recently Played and Random Albums (twenty
  each; **See All** opens the whole list). A list that is empty, such as
  Most Played on a new server, is left out.
* **Get Info** (v0.0.7) on an album shows its notes, version, genres,
  release date and label; on an artist, the biography; on a song, its genre,
  year, composer, lyricist, arranger and producer; on a playlist, its
  description. Notes and biographies come from your server, which usually
  gets them from Last.fm (`getAlbumInfo2`, `getArtistInfo2`); the version,
  label, release date and the people are OpenSubsonic fields that not every
  server fills in.
* **Covers** in lists, Discover and Get Info come from your server. Items
  carry no cover address, because Subsonic puts the sign-in into it: the app
  asks the plugin for the covers it shows, and the plugin answers from what
  it listed without another request.

## Signing out

Signing out deletes the stored API key or token on this device. A Subsonic
sign-in is not a session on the server; to make an API key stop working
everywhere, revoke it in your server's settings.

## When something goes wrong

| Message | What to do |
| --- | --- |
| Cannot reach the server at … | Check the address and port, that the server runs, and that this device can reach it (same network, VPN). |
| … If your server has no https, write http:// before its address. | An address typed without its beginning counts as https when the server is not on your home network, so that no password travels in the open by accident. If yours answers only http, type `http://` yourself; the sign-in then warns that it is unencrypted. |
| … this device does not trust the certificate of … | The server has a certificate of its own, or something on the way (a company, a school, a security program) reads the connection. Add the server's certificate, or the one that signed it, to those your system trusts: Jellyfesh trusts what the system does, on Android the ones you add in its settings too. |
| … the certificate of … is not valid today … | This device's date or time is wrong, or the server's certificate has run out. |
| … the proxy … does not answer … | The proxy your system or Jellyfesh's Proxy setting names is off. A server at home never goes through one. |
| No Subsonic server answers at this address (HTTP 404) | Use the address you open the server at, without a page path. |
| The address answered HTTP 401 (or 403) before reaching a Subsonic server | A proxy in front of the server asks for its own sign-in. Let `/rest/` through to the server. |
| Wrong user name or password. | Check them on the server's web page. |
| This server does not accept token sign-in | Common for LDAP accounts. Create an API key on the server. Jellyfesh never keeps your password, so without token sign-in or API keys it cannot sign in. |
| The server speaks Subsonic API 1.12.0; Jellyfesh needs 1.13.0 or newer | Update the server. |
| Your password is part of your user name … | Change the password on the server, or use an API key. |
| Your account on this server is not allowed to stream music | Ask the server's administrator for the streaming permission. |
| Your Subsonic server doesn't allow downloads for this account. | Ask the administrator for the download permission; on Navidrome, downloads must be on (`EnableDownloads`). |
| Videos can't be played in Jellyfesh | Videos in a music library are listed but not played. |
| The server did not accept this API key … | Error 44: the key is mistyped, revoked or deleted. Copy all of it again, or make a new one. "More: …" is the server's own help page, when it names one. |
| The server does not accept API keys for signing in, although it lists them | Error 42: sign in with your user name and password. |
| The server no longer accepts signing in with a password | Error 42 for a password: create an API key and use **Enter API Key**. |
| The server received two kinds of sign-in at once … | Error 43: Jellyfesh sends only the API key or only the user name and token, so something between Jellyfesh and the server (a proxy) adds the other. |
| Sign in again. | The server no longer accepts the stored sign-in (a revoked key, a changed password). Sign in again. |

## Privacy

The plugin talks only to your server. Subsonic has no other way to sign in a
stream or cover request, so those URLs carry your API key or token in their
query; the player keeps them in memory, and they are not written to disk.
Use `https` for a server you reach over the internet.
