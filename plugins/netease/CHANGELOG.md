# Changelog: NetEase Cloud Music plugin

## 0.0.15 (Jellyfesh v0.2.0, 2027-01-02)

* **NetEase's own words stand in brackets with its code**: "NetEase Cloud Music
  stopped the sign-in (code -1: 签名错误)."
* **In your language.** Plugin API 1.8 (the package needs Jellyfesh v0.2.0):
  the steps of the sign-in, what the plugin says when something fails, why a
  song does not play, and the settings are in Japanese, Simplified and
  Traditional Chinese beside English.
* With Jellyfesh v0.2.0 the plugin goes through the proxy your system or
  Jellyfesh's Proxy setting names, as your browser does, and works beside VPN
  programs that answer names with addresses of their own. When a proxy, the
  network or this device's clock is in the way, the message says so.
* Not yet tested against the live service.

## 0.0.14 (Jellyfesh v0.1.2, 2026-12-30)

* **Far fewer requests** (ADR-0053). What NetEase answered stays in the
  plugin's memory for a while: the songs of a list, an album or an artist for
  ten minutes, the account's lists of playlists for two, the daily songs for
  half an hour, a song's lyrics for an hour. Reading a thousand liked songs
  asked which playlist holds them ten times and now asks once; playing the
  list then asked for everything again and now asks for nothing. Discover
  shows the first of the playlists the Playlists page read. Refresh in
  Jellyfesh asks NetEase again; signing in or out forgets it all.
* **Three requests a second** at most instead of five.
* **A busy sign-in waits.** NetEase's "too fast" (-444, -446, -447, HTTP 429 or
  503) keeps the QR code on screen, as a poll without an answer does; three
  in a row end the sign-in with "NetEase Cloud Music is busy. Start again in
  a minute."
* With Jellyfesh v0.1.2, lists, songs and pages wait for a busy NetEase and go
  on by themselves instead of ending with an error.
* Not yet tested against the live service.

## 0.0.13 (Jellyfesh v0.1.1 hotfix)

* **Credit lines are lines** (the owner's report: Now Playing showed
  `{"t":-1,"c":[{"tx":"作曲: "},{"tx":"Alexander Hansen"}]}` as the only
  lyric line). The lyrics' JSON credit lines were passed on as they came; they
  now become lines of their text: in synced lyrics at their time, those
  without one (`"t":-1`) at the start of the song in their order, a
  millisecond apart and never on a sung line's stamp; in unsynced lyrics,
  plain lines before the rest.
* **Nothing but credits is no lyrics**: an answer with only credits (and
  NetEase's instrumental line, 纯音乐，请欣赏) gives no lyrics, as an
  instrumental does.
* Not yet tested against the live service.

## 0.0.12 (Jellyfesh v0.1.1, 2026-12-19)

* **Signing in on Windows** (the owner's report): Jellyfesh v0.1.1 keeps a
  secret longer than one Credential Manager entry in several, so a 2048-bit
  private key and long tokens are kept (ADR-0027, amendment 1). When a
  keystore still will not keep the key, the App ID or the tokens, the
  sign-in ends at once with "Jellyfesh could not keep … in your system's
  keystore (…), so the sign-in stopped." instead of a bare storage error.
* **The sign-in never waits silently.** A poll that gets no answer keeps the
  QR code (or the wait for the confirmation) on screen; three in a row end
  the sign-in with "Cannot reach NetEase Cloud Music: …". A code instead of
  an answer ends it with NetEase's code and words ("NetEase Cloud Music
  stopped the sign-in: … (code …)."), and an unknown status with the status
  and NetEase's words. The statuses stay those the official client reads:
  801, 802, 803 and 800.
* Each poll's status goes to the log at debug level; never a key or a
  token.

## 0.0.11 (Jellyfesh v0.1.0, 2026-12-14)

* With Jellyfesh v0.1.0: plugin API 1.5 (the package needs Jellyfesh
  v0.1.0).
* When NetEase gives no QR code for signing in, the message keeps
  NetEase's own words and adds why it may not be the person's fault: other
  developers' live tests report that the open platform answers only
  NetEase's own command-line client (`ncmcli`).
  Jellyfesh signs in as itself and does not pretend to be that client
  (ADR-0036), so signing in may not work until NetEase allows other apps.
  The README's known limits say the same. Not verified here.
* **Similar songs** for Radio (ADR-0035): heartbeat mode
  (`song/play/intelligence/get`, `recommend.heartbeat` in the open
  platform's method list), with the liked songs' playlist, the song, `type`
  `fromPlayOne` and `count` (one more than wanted, in case the song itself
  comes back; it is left out). The method list names it a POST, so the
  plugin sends its usual signed parameters as a JSON body, with its own
  device fields (never another client's). The answer's shape is not
  documented anywhere we could read: it is read as the daily
  recommendations' list. **Not yet tried against the live service**;
  NetEase's quotas apply, and songs the account may not play are left
  out.

## 0.0.10 (Jellyfesh v0.0.10, 2026-12-06)

* **Lyrics**: a song's LRC from the open platform's `song/lyric/get/v2`
  (`songId`), the path independent clients use; synced where it has time
  stamps, nothing for instrumentals, no translation (its field is not
  known). Not yet tested against the live service.
* **For You** (`recommendations.for-user`): the daily recommended songs
  from `recommend/songlist/get/v2`, at most 20, in NetEase's order. Not
  yet tested against the live service.
* The tests find secrets under whichever keystore key the host gives them,
  so they hold with per-account keys (ADR-0029).

## 0.0.9 (Jellyfesh v0.0.9, 2026-11-29)

* **Search** (ADR-0027 §5): songs, albums, artists and playlists, each kind
  on the path that independent public clients of the open platform call
  (`search/song/get/v3`, `search/album/get/v2`, `search/artists/get/v2`,
  `search/playlist/get/v2`) with `keyword`, `limit` and `offset`; the cursor
  is the offset. NetEase's terms could not be read, so `unified_search`
  keeps its default. An album opens to its songs (`album/song/list/get/v2`),
  an artist to their popular songs (`artists/hotsong/list/get/v2`; its
  parameter `artistId` is inferred from the artist detail's). Songs keep
  their album and first artist (`al:` and `ar:` before NetEase's ids) for Go
  to Album and Go to Artist.
* **Liked songs**: an answer that names no playlist is the error "NetEase
  Cloud Music didn't say which playlist holds your liked songs." instead of
  an empty Favourites, and so are songs NetEase says are there but does not
  send in a form the plugin can read. The playlist needs only its id (`id`,
  `playlistId` or `encryptedId`, also under `playlist` or first in a list).
* Every list the plugin cannot read is an error in plain words, logged with
  the answer's shape (field names and value types, never values); Discover
  leaves such a shelf out. Pages end where NetEase's `recordCount` says.
* Not yet tested against the live service.

## 0.0.8 (Jellyfesh v0.0.8, 2026-11-27)

* With Jellyfesh v0.0.8: plugin API 1.3 (the package needs Jellyfesh
  v0.0.8).
* The **Streaming Quality** setting is gone (it was the only setting):
  streams use the level Jellyfesh asks for (ADR-0026), and the manifest
  lists the levels the quality menu offers. Low and Normal both ask NetEase
  for 128 kbit/s, its lowest; High for 320, Lossless for 999. Jellyfesh
  keeps a quality set here once, as its own.
* **Library** (ADR-0024): the liked songs (the red-heart playlist) for
  Favourites, and the created playlists, then the collected ones as
  followed, for Playlists, with one cursor across both lists. The open
  platform has no liked albums or artists.

## 0.0.7 — 2026-11-20

* With Jellyfesh v0.0.7: plugin API 1.2 (the package needs Jellyfesh
  v0.0.7). **Discover**: Liked Songs, Created Playlists and Collected
  Playlists. **Details** of playlists (`playlist/detail/get/v2`:
  `describe`, `coverImgUrl`, `playCount`, `tags`, `createTime`).
* Liked songs: `playlist/star/get/v2` answers with one playlist (the
  red-heart playlist), not a list, as NetEase's official client reads it;
  the folder Starred Playlists is now Liked Songs and lists its songs.
* Lists read `recordCount` for their size and `creatorNickName` for the
  creator, as the official client does; songs carry a cover where a list
  names one (`al.picUrl`, `album.picUrl` or `coverImgUrl`); NetEase's code
  404 is "not found".

## 0.0.6 — 2026-11-16

* First release, with Jellyfesh v0.0.6 (plugin API 1.1): sign-in with your
  own open-platform App ID and RSA private key (requests signed by Jellyfesh
  from your system's keystore) and a QR code for the NetEase Cloud Music
  app; your created, collected and starred playlists; streams at 128 or
  320 kbit/s or lossless, with VIP songs and digital albums marked as
  needing a purchase and previews not played. No search yet. Not yet tested
  against the live service.
