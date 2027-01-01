# Jellyfin servers

The Jellyfin plugin plays your music from your own Jellyfin server. It
comes with every Jellyfesh app and updates with it; the same plugin is also
published as a separate download (`org.jellyfesh.jellyfin`, signed with the
Jellyfesh release key). What it stores and where: `plugins/jellyfin/README.md`.

## Which servers

* **Jellyfin 10.9 or newer**: 10.9, 10.10, 10.11 and the 12.x releases.
  Version 10.9 brought what the plugin relies on (lyrics, the library views
  and the user taken from the sign-in token). Older servers get a message
  asking for an update.
* Emby is a different server and is not supported.

The plugin was written from Jellyfin's own sources (version 12.4) and tested
against a mock server built from them, not yet against a live server.

## Before you start

You need the address you open Jellyfin at, for example
`http://192.168.1.20:8096` or `https://jellyfin.example.com`, including the
base path if your server has one (`https://example.com/jellyfin`). Pasting
the address of a page of the web app (`…/web/#/home`) works too, and from
Jellyfesh v0.2.0 the address without its beginning: `192.168.1.20:8096` or
`nas.local` is taken as http, `jellyfin.example.com` as https. A server on
your home network works: Jellyfesh lets the plugin reach that one address,
always directly, never through a proxy.

For Quick Connect, it must be turned on in the server's dashboard (General,
Quick Connect).

## Set it up

1. In Jellyfesh's Sources settings, open **Jellyfin** and enter the server
   address.
2. Sign in:
   * **Quick Connect** (no password typed in Jellyfesh): Jellyfesh shows a
     six-digit code. In Jellyfin (the web page or an app where you are signed
     in), open your profile, choose **Quick Connect**, enter the code and
     confirm. Jellyfesh notices within two seconds. The code works for ten
     minutes.
     From Jellyfesh v0.1.0 a **QR code** sits beside the code: scan it with
     your phone, sign in to your Jellyfin server there, then approve. It
     opens `<server>/web/#/quickconnect?code=…`, the server's web client at
     its Quick Connect page with the code filled in (jellyfin-web's own
     behaviour, checked in 12.4; not a documented API), so your phone must
     reach the server at the same address as this device. A server you
     reach only as `localhost`, `127.0.0.1` or `::1` gets no QR code.
   * **User name and password**: sent once to your server, which answers with
     an access token; only the token is kept. Leave the password empty if
     your account has none.

Jellyfin then lists Jellyfesh among its devices (with the device name from
the settings) until you sign out.

## Settings

| Setting | Values | What it does |
| --- | --- | --- |
| Server address | a URL | where your server is |
| Format when the server converts | `aac` (default), `mp3`, `opus` | what Jellyfin converts to when it has to |
| Device name | text, `Jellyfesh` by default | how this device appears in Jellyfin's devices and sessions |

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
AIFF, CAF and Matroska audio. Anything else, such as WMA, is converted by
Jellyfin. The original file arrives with seeking support; conversions are
sent as they are made (progressive HTTP, never HLS). Limits your
administrator sets for remote connections still apply.

## What you can do

* **Search** tracks, albums, artists and playlists.
* **Browse** your music libraries: artists → albums → tracks, all albums, and
  recently added albums. With one music library its sections are at the
  top; with several, each library is a folder. Also your audio playlists and
  your favourite songs, albums and artists.
* **Lyrics** from Jellyfin (embedded lyrics or lyric files next to the music):
  synced lyrics as timed lines, others as plain text. Lyrics for tracks from
  other sources are found by title, artist and length.
* **Instant mix**: suggestions based on a track, album, artist or playlist.
  From Jellyfesh v0.1.0, **Radio** uses a song's instant mix for songs like
  your liked songs (plugin 0.0.9, plugin API 1.5).
* **Favourites and Playlists** (Jellyfesh v0.0.8) show your favourite songs,
  albums and artists (in name order: Jellyfin keeps no date for a
  favourite) and your audio playlists.
* **Download** (Jellyfesh v0.0.8, not in Jellyfesh Web's queue) needs the
  **Allow media downloading** permission on your user (an administrator sets
  it in the user's settings; `EnableContentDownloading`):
  * **Original** is the file exactly as the server keeps it, from
    `/Items/{id}/Download`.
  * **High**, **Normal** and **Low** are converted by Jellyfin to Opus at
    320, 192 or 128 kbit/s when the file is above that or in a format
    Jellyfesh cannot play; a file already within the limit comes as it is.
    Converting also needs the media playback permission.
* **Discover** (Jellyfesh v0.0.7): shelves of Recently Added (the newest
  albums), Continue Listening (what you stopped in the middle of, such as an
  audiobook), Favourites and Suggestions (albums Jellyfin picks at random),
  twenty each; a shelf with nothing in it is left out. **See All** opens the
  whole list where Jellyfin has one.
* **Get Info** (v0.0.7) on an album, artist, song or playlist shows its
  overview from Jellyfin (album notes, a biography, a description) and its
  genres, release date, label and the composers, lyricists, arrangers and
  producers Jellyfin knows, with its picture.
* **Covers**: every item with a picture on the server carries it; Jellyfin
  serves item pictures without a sign-in, so nothing secret is in their
  addresses.

## Signing out

Signing out tells Jellyfin the session ended, so the token stops working on
the server too, and deletes it on this device. The device id stays, so
signing in again shows the same device in Jellyfin.

## When something goes wrong

| Message | What to do |
| --- | --- |
| Cannot reach the server at … | Check the address and port, that Jellyfin runs, and that this device can reach it (same network, VPN). |
| … If your server has no https, write http:// before its address. | An address typed without its beginning counts as https when the server is not on your home network, so that no password travels in the open by accident. If yours answers only http, type `http://` yourself; the sign-in then warns that it is unencrypted. |
| … this device does not trust the certificate of … | The server has a certificate of its own, or something on the way (a company, a school, a security program) reads the connection. Add the server's certificate, or the one that signed it, to those your system trusts: Jellyfesh trusts what the system does, on Android the ones you add in its settings too. |
| … the certificate of … is not valid today … | This device's date or time is wrong, or the server's certificate has run out. |
| … the proxy … does not answer … | The proxy your system or Jellyfesh's Proxy setting names is off. A server at home never goes through one. |
| No Jellyfin server answers at this address (HTTP 404) | Use the address you open Jellyfin at, with its base path if it has one. |
| The server at this address is Emby Server, not Jellyfin | The plugin works with Jellyfin only. |
| This server runs Jellyfin 10.8 …; Jellyfesh needs Jellyfin 10.9 or newer | Update the server. |
| Quick Connect is turned off on this server | Ask an administrator to turn it on (dashboard, General), or sign in with your password. |
| The Quick Connect code expired | Start again for a new code; codes last ten minutes. |
| The QR code opens nothing on the phone | The phone must reach the server at the same address as this device (the same Wi-Fi for a home address such as `192.168.1.20`, or your VPN); type the code in a Jellyfin app instead. |
| The QR code's page asks you to sign in | Sign in to your Jellyfin server there; if the page then opens without the code, scan again or type it. |
| Wrong user name or password. | Check them on Jellyfin's web page. |
| The server refused this sign-in … | The account may be disabled, not allowed on new devices, or at its limit of sessions; an administrator can change that in the user's settings. |
| Your account on this server is not allowed to play media | An administrator can allow media playback for your user. |
| The file of this track is missing on the server | Jellyfin lists the track but has no file for it. |
| Your Jellyfin server doesn't allow downloads for this account. | An administrator can turn on **Allow media downloading** for your user. |
| Sign in again. | The token stopped working (signed out from Jellyfin's dashboard, for example). Sign in again. |

## Privacy

The plugin talks only to your server. The access token travels in the
`Authorization` header of each request, never in a URL; cover art needs no
sign-in on Jellyfin, so cover URLs carry nothing secret. Use `https` for a
server you reach over the internet.
