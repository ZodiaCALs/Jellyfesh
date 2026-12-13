# Subsonic for Jellyfesh

Plays the music on your own Subsonic or OpenSubsonic server: Navidrome,
Gonic, Airsonic, LMS, Ampache and others. The plugin
(`org.jellyfesh.subsonic`) ships inside every Jellyfesh app and is also
published as a separate `.jfpkg`, signed with the Jellyfesh release key.
Setup, server preparation and troubleshooting: `docs/plugins/subsonic.md`.

## What it does

* **Search** artists, albums and tracks (`search3`).
* **Browse** artists → albums → tracks, album lists (recently added, recently
  played, most played, random, A to Z, by artist), playlists and starred
  songs, albums and artists.
* **Play** at the streaming quality chosen in Jellyfesh: the original file
  when Jellyfesh can play its format within the quality's bit-rate limit
  (lossless: any bit rate), otherwise converted by the server to MP3, Opus
  or AAC at 320, 192 or 96 kbit/s.
* **Cover art** at the size the screen needs, **lyrics** (synced lyrics from
  OpenSubsonic servers as timed lines, plain lyrics otherwise) and
  **similar songs** when the server offers them.
* **Radio** (plugin API 1.5, from 0.0.9): songs like one of your liked
  songs. A server that offers the OpenSubsonic extension
  `sonicSimilarity` (Navidrome with a sonic-analysis plugin) finds songs
  that sound alike (`getSonicSimilarTracks`); otherwise the plugin asks
  `getSimilarSongs` with the song, then `getSimilarSongs2` with its artist
  when that finds nothing. Navidrome finds these through the agents its
  administrator set up (Deezer and ListenBrainz by default, Last.fm with
  the operator's key).
* **Discover** (plugin API 1.2): Recently Added, Most Played, Recently
  Played and Random Albums (`getAlbumList2`). **Details**: album notes,
  artist biographies (`getAlbumInfo2`, `getArtistInfo2`, usually from
  Last.fm through the server), version, genres, release date, label and the
  people on a song (OpenSubsonic fields), playlist descriptions.
* **Library** (plugin API 1.3): your starred songs, albums and artists on
  Favourites, newest first, and your playlists (and other accounts' public
  ones) on Playlists.
* **Download** (plugin API 1.3) when your account has the download role:
  the original file, or on Navidrome a conversion for the lower download
  qualities. Always through the server's `download` call, which keeps its
  download permission.

It works with servers that speak the Subsonic API 1.13.0 or newer. Your
server may be on your home network; Jellyfesh lets this plugin reach that one
address and nothing else.

## Signing in

First enter your server's address in the source's settings (the address you
open the server at, such as `http://192.168.1.20:4533`). Then:

* **API key** (servers with the OpenSubsonic API-key extension,
  `apiKeyAuthentication`, such as Navidrome 0.65.0 and later): create a key
  in the server's settings (on Navidrome, under Players & API keys) and
  paste it. This is the safer choice: it comes first, and it is the
  recommended way when the server supports keys. The key goes in each
  request as `apiKey`, never with a user name. When the server refuses it,
  Jellyfesh says why in words: the key is not valid (error 44), the server
  does not take keys (42), or it received two kinds of sign-in at once (43),
  with the server's own help address when it gives one.
* **User name and password**: Jellyfesh turns your password into one token
  (`md5(password + salt)`) on your device, checks it with the server and
  forgets the password. The token works like a password for this server
  only. On a server that offers API keys too (from 0.0.9), the form says the
  key is the recommended way; the password works where the server still
  takes tokens, as Navidrome 0.65 does, and a server that does not says so.

Subsonic servers have no QR code or code-on-another-device sign-in: the
OpenSubsonic API defines none, so Jellyfesh offers none (ADR-0036).

## What is stored where

| What | Where |
| --- | --- |
| The API key, or your user name with the salt and token, tied to the server address | your system's keystore (Keychain, Credential Manager, Secret Service, Android Keystore) |
| What the server supports, and whether your account may stream and download (checked daily) | the plugin's small private storage in Jellyfesh's data folder |
| Server address, conversion format | the plugin's settings |

Your password is never stored, by the plugin or by Jellyfesh. A sign-in is
only ever sent to the address it was made for. Subsonic has no other way to
sign in a stream or cover request, so those URLs carry the API key or token
in their query; they are handed to the player in memory and are not written
to disk.

Signing out deletes the stored sign-in. A Subsonic sign-in is not a session
on the server; to make a key stop working everywhere, revoke it in the
server's settings.
