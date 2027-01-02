# Changelog: QQ Music (Unofficial) plugin

## 0.1.5 (Jellyfesh v0.2.0, 2027-01-02)

* **Sign in with a QQ account.** The QR code was WeChat's alone. Choose **QQ**
  under **Sign In with** in the source's settings, and Sign In with QR Code
  shows QQ's, to scan with QQ on your phone. It is QQ's web sign-in, as the
  y.qq.com web player opens it: three more hosts in the allowlist
  (`ssl.ptlogin2.qq.com`, `ssl.ptlogin2.graph.qq.com`, `graph.qq.com`). QQ hands
  its code out only as a picture; the plugin reads the text in it, so Jellyfesh
  draws it as it draws every code.
* **Refusals say what helps**: no QQ Music account behind the sign-in yet
  (20272, 20274), a check QQ Music wants first (20276), a restricted or blocked
  account (20277, 20278, 20450), too many devices (20279). Too many requests
  (2001, 104604) wait and are asked again, and an ended session (104400,
  104401) asks for a new sign-in.
* A session's key is renewed with what public clients send for it (`openid`,
  `unionid`, and QQ's `access_token`), for sign-ins from this version on.
* **In your language.** Plugin API 1.8 (the package needs Jellyfesh v0.2.0):
  the steps of the sign-in, what the plugin says when something fails, why a
  song does not play, and the settings are in Japanese, Simplified and
  Traditional Chinese beside English.
* With Jellyfesh v0.2.0 the plugin goes through the proxy your system or
  Jellyfesh's Proxy setting names, and works beside VPN programs that answer
  names with addresses of their own.
* Not yet tested against the live services.

## 0.1.4 (Jellyfesh v0.0.10, 2026-12-06)

* With Jellyfesh v0.0.10: plugin API 1.4 (the package needs Jellyfesh
  v0.0.10). **Hi-Res and Master** in the quality menu: the master
  (臻品母带, `AI00`) and Hi-Res (`RS01`) FLAC files, plain, where QQ Music
  grants them to the account; otherwise the best file below. Downloads at
  Original take the best file the account gets, the master included.
* **Downloads** (the owner allowed them for the
  community plugins; Jellyfesh first warns that they may break QQ Music's
  terms): the same whole, plain file a stream would play (FLAC, MP3 or AAC,
  with its size), only for songs the account may play in full. Previews,
  VIP-only songs without VIP and songs without audio are refused in words.
  Nothing is decrypted: the apps' encrypted files are never asked for. The
  manifest declares `download` with `library_storage = "full"`.
* **Library**: Saved Playlists (in Playlists, after your own), Saved Albums
  and Followed Singers (in Favourites), also as browse folders. The saved
  albums and playlists come from the web profile on `c.y.qq.com`, a
  seventh host in the allowlist; the followed singers need the account's
  encrypted number, which the sign-in now keeps (older sessions get it when
  the key renews).
* **For You** (`recommendations.for-user`): your daily 30, the playlist
  the recommend feed names, in QQ Music's order.
* **Discover**: New Songs and New Albums shelves, with See All.
  **Details** of singers (biography, genre, other name, birthday, region).
  **Comments** on songs, albums and charts: the hot ones first, then the
  latest, page by page (capability `comments`).
* **Lyrics**: the translation now comes as a TTML track of its own, so
  Show Translations works whatever the scripts (a Japanese song's Chinese
  translation no longer shows as a second line). Without a translation,
  LRC as before.

## 0.1.3 (Jellyfesh v0.0.8, 2026-11-27)

* With Jellyfesh v0.0.8: plugin API 1.3 (the package needs Jellyfesh
  v0.0.8).
* The **Streaming Quality** setting is gone: streams use the level
  Jellyfesh asks for (ADR-0026), from the levels the manifest lists for the
  quality menu (FLAC, 320 and 128 kbit/s MP3, 96 kbit/s AAC, best first down from the level). Jellyfesh keeps a quality set here once, as
  its own. Translated Lyrics stays.
* **Library** (ADR-0024): Liked Songs (folder 201) for Favourites, and My Playlists for Playlists. A first page of liked songs asks
  QQ Music again; liked albums and artists are not offered yet.

## 0.1.2 — 2026-11-20

* With Jellyfesh v0.0.7: plugin API 1.2 (the package needs Jellyfesh
  v0.0.7). Its own version line continues (0.1.x), not Jellyfesh's.
* **Discover**: Recommended Playlists and Charts (a chart lists its songs
  for its current period). **Details** of songs, albums, playlists and
  charts. No singer details, no comments and no word-timed lyrics (QQ Music
  encrypts those; the plugin does not decrypt them). Not yet tested against
  the live service.

## 0.1.1 — 2026-11-17

* Bundled with Jellyfesh v0.0.6 as a community plugin: unsigned (never
  signed with the Jellyfesh release key), installed only once community
  plugins are allowed, and off until its disclosure is accepted. Moved
  from its own repository into the Jellyfesh repository
  (`plugins/community/qqmusic`); the plugin works as in 0.1.0. Still not
  tested against the live service.

## 0.1.0 — 2026-11-16

* First version, in a separate repository, installed from a file: sign-in
  with WeChat's web QR code, search, liked songs, playlists, albums and
  singers, streams at the chosen quality or below (whole tracks only: no
  previews, no paywall or region bypass), synced lyrics with translations,
  and artwork. Tested only against mock services with invented data.
