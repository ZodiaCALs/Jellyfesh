# Changelog: Subsonic plugin

## 0.0.10 (Jellyfesh v0.2.0, 2027-01-02)

* **The server address as you type it.** Without `http://` or `https://`
  Jellyfesh v0.2.0 completes it: http on your local network (`192.168.1.20:4533`,
  `nas.local`), https elsewhere. When nothing answers https there, the sign-in
  says what to write for a server that has none. Full-width characters, as
  Chinese and Japanese keyboards write them, are read as they are meant.
* **In your language.** Plugin API 1.8 (the package needs Jellyfesh v0.2.0):
  the steps of the sign-in, what the plugin says when something fails, why a
  song does not play, and the settings are in Japanese, Simplified and
  Traditional Chinese beside English.
* With Jellyfesh v0.2.0 a server outside your network is reached through the
  proxy your system or Jellyfesh's Proxy setting names; one at home always
  directly.

## 0.0.9 (Jellyfesh v0.1.0, 2026-12-14)

* With Jellyfesh v0.1.0: plugin API 1.5 (the package needs Jellyfesh
  v0.1.0).
* **API keys** (OpenSubsonic `apiKeyAuthentication`, in Navidrome since
  0.65.0): the errors the extension adds are told in
  words, each with the server's `helpUrl` when it gives one (an http or
  https address, shown as "More: …"): 42 (the server does not take this way
  of signing in: API keys, or for a password the API key to make instead),
  43 (two kinds of sign-in at once: Jellyfesh sends only `apiKey`, never
  `u`, so a proxy may be adding the other; also after signing in, where it
  was an internal error) and 44 (the key is not valid: mistyped or
  revoked). On Navidrome the API Key field says where keys are made
  (Players & API keys).
* **User name and password beside the API key**: on a server that lists
  API keys, signing in with your user name and password is offered too
  (Navidrome 0.65 still takes tokens), and its form says the API key is
  the recommended way; the key stays first. Before, such a server refused
  the password with a sentence telling you to make a key. A server that
  takes no tokens still says so (41, 42). Tests: the form and a token
  sign-in on a server with keys, its refusal on one without tokens, and a
  form that names no key on a server without keys.
* Unchanged: the API key is offered only when the server lists the
  extension.
* **Similar songs** for Radio (ADR-0035): `getSonicSimilarTracks` on
  servers that offer the OpenSubsonic extension `sonicSimilarity`
  (Navidrome with a sonic-analysis plugin), else `getSimilarSongs` with the
  song's id, then `getSimilarSongs2` with its artist's id when that finds
  nothing. Servers before API 1.11 have neither and answer `unsupported`.

## 0.0.8 (Jellyfesh v0.0.8, 2026-11-27)

* With Jellyfesh v0.0.8: plugin API 1.3 (the package needs Jellyfesh
  v0.0.8).
* The **Streaming Quality** setting is gone: streams use the level
  Jellyfesh asks for (its one streaming quality, ADR-0026), and the manifest
  lists the levels the quality menu offers (lossless, high, normal, low).
  Jellyfesh keeps a quality set here once, as its own. The conversion format
  stays.
* **Library** (ADR-0024): starred songs, albums and artists for Favourites,
  newest star first (`getStarred2`), and the playlists the server lists for
  the account for Playlists: its own, and other accounts' public ones as
  followed (`getPlaylists`).
* **Download** (ADR-0025): always through `download`, never `stream`. The
  original file (`format=raw`, with its size and name), or on Navidrome,
  whose `download` also converts, MP3 or Opus at 320, 192 or 128 kbit/s for
  High, Normal and Low when the file is above that. An account without the
  download role (Navidrome with downloads turned off) is told the server
  does not allow downloads.
* Tests: a golden table of what each level asks of the server for FLAC,
  MP3, AAC and WMA files.

## 0.0.7 — 2026-11-19

* With Jellyfesh v0.0.7: plugin API 1.2 (the package needs Jellyfesh
  v0.0.7). **Discover**: the server's album lists Recently Added, Most
  Played, Recently Played and Random Albums as shelves (`getAlbumList2`).
  **Details**: album notes (`getAlbumInfo2`) with version, genres, release
  date and label; artist biographies (`getArtistInfo2`); a song's genre,
  year and its composer, lyricist, arranger and producer (OpenSubsonic
  contributors); playlist descriptions; each with the server's cover.

## 0.0.6 — 2026-11-17

* With Jellyfesh v0.0.6: built with plugin SDK 1.1. The manifest still
  declares API 1.0, so the package also installs in Jellyfesh v0.0.5. No
  change in behaviour.

## 0.0.5 — 2026-11-15

* With Jellyfesh v0.0.5: the settings and sign-in labels are in Title Case,
  as in every app ("Server Address", "User Name", "API Key"), and the hints
  name the "Enter API Key" button.

## 0.0.3 — 2026-11-09

* First release, with Jellyfesh v0.0.3: sign-in with an OpenSubsonic API key
  or a salt and token pair (never the password), search, browse (artists,
  album lists, playlists, starred), streaming by quality, cover art, synced
  and plain lyrics, similar songs; for servers speaking the Subsonic API
  1.13.0 or newer.
