# NetEase Cloud Music (Unofficial)

A community source plugin for Jellyfesh (`community.unofficial.netease`).
**Not made, endorsed or supported by NetEase or by Jellyfesh.** It uses the
music.163.com web player's own interface, may break or be blocked at any
time, may conflict with NetEase's terms, and plays only what your account
may play. Read the [community plugins' README](../README.md) first. The
apps bundle it unsigned, off until you turn on Allow Unofficial Plugins; how
to turn it on: [`docs/plugins/community-netease.md`](../../../docs/plugins/community-netease.md).

> **Not tested against the live service.** music.163.com could not be
> reached from where this plugin was written. Everything below is tested
> against a local mock built from the author's understanding of the
> endpoints, with invented data. See [What to check first](#what-to-check-first).

## What it does

* **Sign in** with the web player's QR code: scan it with the NetEase Cloud
  Music app (the scan button on its home screen) and confirm on your phone. Or,
  from 0.1.8, with **Paste Cookies**: sign in at music.163.com in a browser and
  paste its session cookie, `MUSIC_U`.
* **Search** songs, albums, artists and playlists.
* **Library**: Liked Songs (from 0.1.7 in the order you liked them), My
  Playlists, Saved Playlists, Saved Albums
  (`/album/sublist`) and Followed Artists (`/artist/sublist`, both paged by
  NetEase, from 0.1.4); a playlist's and an album's tracks, an artist's
  albums. With plugin API 1.3 the same lists fill Jellyfesh's Favourites
  (songs, albums, artists) and Playlists pages.
* **Play** at the streaming quality chosen in Jellyfesh: Low → `standard` (128 kbit/s MP3),
  Normal → `higher` (192), High → `exhigh` (320), Lossless → `lossless`
  (FLAC), and from 0.1.4 (plugin API 1.4) Hi-Res → `hires` and Master →
  `jymaster` (超清母带), both FLAC. Your account decides what you get:
  without VIP (SVIP for the master) NetEase gives less. The older
  `/song/enhance/player/url` fallback knows nothing above lossless.
* **Download** (plugin API 1.3, from 0.1.4 with Jellyfesh v0.0.10, which
  first warns that this may break NetEase's terms): the very file a stream
  would play, by the same rules, for Jellyfesh's download quality (Original
  asks for `jymaster`, so the best file the account gets; High, Normal and
  Low for the streaming levels of the same names), with its container from the answer's `type` (`mp3`, `flac`,
  `m4a`) and its `size`. Only songs your account may play in full; anything
  else is refused in words, as for streams, and a file of another type
  (such as the app's encrypted `.ncm`) is never taken.
* **Lyrics**: synced lines; credits at the top become timed lines (from
  0.1.6 also those without a time, `"t":-1`, at the start of the song in
  their order, a millisecond apart); instrumentals, and answers with nothing
  but credits, give no lyrics. From 0.1.4, lyrics with NetEase's
  translation (setting **Translated Lyrics**) or its romanisation
  (`romalrc`, asked for with `rv`) come as TTML (`src/ttml.rs`): each line a
  `<p>`, the translation in an `x-translation` span and the romanisation in
  an `x-roman` one, which Jellyfesh reads as tracks of their own (Show
  Translations, Show Romanization), whatever the scripts; a Japanese song
  with a Chinese translation was two same-time lines in bilingual LRC.
  Without either, plain LRC. **Word-timed lyrics**
  (NetEase's YRC, asked for with `yv`/`ytv`/`yrv` on `/song/lyric/v1`; the
  older `/song/lyric` when that fails) are read in `src/yrc.rs`. With a
  translation (`ytlrc`) or a romanisation (`yromalrc`, else `romalrc`) they
  come as TTML too, a span with its times for every word (from 0.1.7; the
  translation was a second line with the same time before, and the
  romanisation was left out); without either as enhanced LRC. Golden tests in
  `tests/golden/yrc/`.
* **For You** (from 0.1.4, `recommendations.for-user`): your Daily Picks
  (`/v3/discovery/recommend/songs`), in NetEase's order, with what your
  account may play.
* **Discover** (plugin API 1.2): Daily Picks (`/v3/discovery/recommend/songs`,
  signed in), Recommended Playlists (`/v1/discovery/recommend/resource`
  signed in, `/personalized/playlist` otherwise), from 0.1.4 New Songs
  (`/personalized/newsong`; songs that come without their privileges are read
  through `/v3/song/detail`), and Charts (`/toplist`), with See All
  (`ncm:f:daily`, `ncm:f:recommended`, `ncm:f:new_songs`, `ncm:f:charts`).
* **Details** of songs, albums, artists and playlists (the detail answers the
  plugin already reads: release dates, notes, label, kind, biography, other
  names, plays, tags, comment counts) and **comments** on songs, albums and
  playlists (`/v1/resource/comments/<thread>`: `R_SO_4_`, `R_AL_3_`,
  `A_PL_0_`), hot ones on the first page.
* **Artwork** at the size the screen needs, for its own items and, matched by
  title, artist and length, for tracks and albums from other sources (the
  same matching finds lyrics for them).

* **Ask for little** (from 0.1.7, ADR-0053). NetEase counts requests and
  answers "too frequent" (405, 406, HTTP 429) after too many. A playlist comes
  with its first thousand songs and the rest a thousand at a time; what
  NetEase answered stays in the plugin's memory for a while (`src/kept.rs`: a
  playlist until your playlists say that its songs changed, ten minutes at
  most; your own lists two minutes; Discover half an hour; songs and lyrics
  an hour). `tests/requests/` counts what everyday use asks for. Refresh in
  Jellyfesh asks NetEase again; signing in or out forgets it all, and nothing
  of it is written to disk.

### What it never does

* Decrypt anything: it takes only the plain files NetEase serves the web
  player, for streams and downloads alike.
* Play or download a preview in place of the song. NetEase offers non-subscribers clips
  of VIP songs; a stream marked as a preview (`freeTrialInfo`) or much
  shorter than the song is refused: "NetEase Cloud Music offers your account
  only a preview of this track…".
* Get around a paywall, a region lock or DRM. Tracks the account may not play
  are listed as unplayable with NetEase's reason (from the `privilege` NetEase
  sends with every listing: a VIP subscription or an album purchase needed,
  or no rights).
* Use anything from NetEase's apps: the `eapi`/`linuxapi` schemes and their
  keys and app-only stream endpoints are not implemented. Word-timed lyrics
  come only if the web interface's own lyric answer carries them.
* Reach any host but `music.163.com` (the API) and `*.music.126.net`
  (streams and pictures). A stream on any other host is refused.
  `st.music.163.com` is on the list only so that the browser may open the page
  of NetEase's own check; the plugin asks it for nothing.
* Get past NetEase's checks. What NetEase wants checked, the person does on
  NetEase's own page in their own browser, or the sign-in ends.
* Look as if from another country (no forged `X-Real-IP` or
  `X-Forwarded-For`), or undo the scrambled form of NetEase's search results.

## How it talks to NetEase

Every request is `POST https://music.163.com/weapi/<path>?csrf_token=…` with
a form of two fields, encoded the way the web player encodes them
(`src/weapi.rs`, written from the protocol):

1. the parameters as JSON, with `csrf_token`;
2. AES-128-CBC under the web client's fixed key and IV, then base64;
3. AES-128-CBC again under a fresh random 16-character key, then base64:
   `params`;
4. that key, reversed, raised to 65537 modulo the web client's 1024-bit
   public modulus without padding, as 256 hex digits: `encSecKey`. The
   host's crypto import only does padded RSA, so this step is done in the
   plugin (`src/rsa_raw.rs`, Montgomery multiplication), checked against
   reference values computed independently.

Requests carry the web player's `Referer` and `Origin` and a desktop
browser's `User-Agent`.

| What | Endpoint (`/weapi…`) |
| --- | --- |
| QR sign-in | `/login/qrcode/unikey` (`type` 1), `/login/qrcode/client/login` (801 waiting, 802 scanned, 803 signed in, 800 expired, -462 NetEase's own check with the page in `data.url`), then `/nuser/account/get` |
| Paste Cookies | `/nuser/account/get` with the pasted `MUSIC_U` and an empty `csrf_token` |
| Sign out | `/logout` |
| Search | `/cloudsearch/get/web` (`type` 1 songs, 10 albums, 100 artists, 1000 playlists); where its `result` is scrambled text, `POST https://music.163.com/api/search/get` (a plain form: `s`, `type`, `limit`, `offset`, `total`), then `/v3/song/detail` for the songs' rights and covers |
| Liked songs | the playlist with `specialType` 5 in `/user/playlist`; for an account without one `/song/like/get` (ids, in no order) |
| Own and saved playlists | `/user/playlist` (`trackUpdateTime` says when a playlist's songs changed) |
| A playlist | `/v6/playlist/detail` (`n` 1000: all its `trackIds`, its first songs in `tracks` with their `privileges`), then `/v3/song/detail` for the others, at most 1,000 at a time |
| An album, an artist | `/v1/album/<id>`, `/artist/albums/<id>`, `/v1/artist/<id>` |
| Stream | `/song/enhance/player/url/v1` (`level`), else `/song/enhance/player/url` (`br`) |
| Lyrics | `/song/lyric/v1` (`lv`, `tv`, `rv`, `yv`, `ytv`, `yrv`), else `/song/lyric` (`lv`, `tv`, `rv`) |
| Pictures | the picture's URL with `?param=<size>y<size>` |

### What is stored where

| What | Where |
| --- | --- |
| The session cookie (`MUSIC_U`) and the other cookies NetEase sets | the host's cookie jar for this plugin, encrypted on disk |
| Your account id, its name and the `__csrf` value | your system's keystore |
| The translation setting | the plugin's settings |

Signing out ends the session on NetEase (`/logout`); Jellyfesh then deletes
the keystore entry and the cookies.

## The QR sign-in today (research, December 2026)

music.163.com could not be reached from where this was written, so the QR
sign-in follows what public clients and their issue trackers report (read
for the protocol only; no code was taken):

* **8821 after the confirmation.** From October 2026, clients that sent the
  bare web QR flow saw 801 and 802 as usual, then code 8821 ("请切换其他登录方式或升级新版本再试",
  with `captchaId` and a `redirectUrl` to NetEase's "安全环境风险" page) once
  the phone confirmed: backspace135/musicunlock #20, #23 and #25 (Windows and
  macOS), murongruolan/music-player-mobile #40, Mofan2020/ncm #1,
  kuaiyidian123/astrbot_plugin_netease_music v2.0.2 and
  emacs-eaf/eaf-music-player #119 (13 December 2026, which says clients
  without NetEase's captcha SDK no longer get through).
* **chainId.** Clients that stay on the web interface add
  `chainId=v1_<device>_web_login_<ms>` to the QR payload, the device being
  the browser's `sDeviceId` cookie (52 hex digits when they make one):
  go-musicfox's netease-music 1.7.0 (27 November 2026, with
  `noCheckToken: true` on both weapi calls), chaunsin/netease-cloud-music
  0.8.1, NeteaseCloudMusicApi 4.34.1 and its Enhanced fork 4.42.0 (for
  their web platform). Clients that moved to the desktop app's interface
  (eapi, `os=pc`, a `_pc_login_` chainId) pose as NetEase's own app, which
  this plugin does not do.
* **Device cookies.** Persisting `NMTID` and `_ntes_nuid` is reported to
  cut 8821 (LeiDian-FW/salt-player-ncm-helper 1.10.5); the web player's
  page sets `NMTID` and its scripts the visitor and page cookies.
* **Never poll a code after 803**: polling it again gets 8821
  (Dmawa/netease-music-dylib 0.4.1). The plugin stops at 803.

So 0.1.5 opens the web player's page first, sends the browser's device
cookies with every request, adds the chainId, and ends the sign-in with a
clear message on 8821. Whether that is enough is not known until someone
tries it against the live service.

## Signing in from everywhere (research, December 2026)

From the issue trackers of public clients, read for the protocol only:

* **-462** ("请完成验证操作") may answer the key request or a poll, with a page of
  `st.music.163.com/encrypt-pages` in `data.url`. After people had opened that
  page and done what it asked, the same sign-in went on. So the plugin opens it
  in the browser, once, and goes on asking.
* **8821 and 8810** end the QR sign-in of clients like this one, however the
  code is made, more often outside mainland China. The maintained clients read
  for this have a second way for it: the `MUSIC_U` cookie of a browser that is
  signed in, with an empty `csrf_token`.
* **-460** goes with VPNs, data centres and foreign addresses, **10004** with
  the account.
* **Search** answers `{"abroad": true, "result": "<hex>"}` outside mainland
  China. The older `api/search/get` is reported to answer in the clear (one
  report says not always). A GPL-licensed client has code that undoes the
  scrambling; none of it was taken, and ADR-0012 asks for a legal check before
  writing one's own.

## What to check first

In this order, against the live service with a real account (a free one and,
if possible, a VIP one), before anyone relies on the plugin:

1. **The request encoding.** Does `/weapi/login/qrcode/unikey` answer
   `code: 200` with a `unikey`? If NetEase cannot decrypt a request it
   answers an error or nothing: compare the fixed key, IV and modulus in
   `src/weapi.rs` with what the web player sends.
2. **QR sign-in** (as changed in 0.1.5, from public clients' sources and
   issue trackers read in December 2026, below). The plugin first opens
   `https://music.163.com/` (whether NetEase sets `NMTID` there), then asks
   `/login/qrcode/unikey` with `type: 1` and `noCheckToken: true`. The QR
   payload `https://music.163.com/login?codekey=<key>&chainId=v1_<sDeviceId>_web_login_<ms>`
   scans in the app; the poll codes are 801/802/803/800; the 803 answer sets
   `MUSIC_U` and `__csrf` cookies (the plugin reads `__csrf` from
   `set-cookie`); `/nuser/account/get` answers `profile.userId` and
   `nickname`. Whether NetEase still answers 8821 after the confirmation with
   the chainId and the device cookies (`sDeviceId`, `_ntes_nuid`,
   `_ntes_nnid`, `WEVNSM`, `WNMCID`); and whether the official web page's
   `http://` payload (one client's finding) matters. NetEase may answer
   8821 (the plugin names Paste Cookies) or -462 (the plugin opens NetEase's
   page: whether the sign-in goes on once the person is through).
   **Paste Cookies**: whether `MUSIC_U` alone, copied from a browser, answers
   `/nuser/account/get`, and the library after it, with an empty `csrf_token`.
3. **Streams.** Whether the weapi stream endpoints still give URLs at all
   (the Jellyfesh sources report could not confirm it); the level names; that
   the URLs are on `*.music.126.net` and work over https (the plugin upgrades
   `http` and refuses other hosts).
4. **What a free account gets for a VIP song**: a URL with `freeTrialInfo`
   (refused as a preview), or `url: null` (refused with the reason). And how
   `privilege` looks for it (`pl: 0`, `fee: 1`): listings rely on that. How a
   region-locked song looks: with `privilege.toast` it says "not in your
   region" (from 0.1.7, from public documentation), without it "unavailable".
5. **Search** with all four `type`s and their result keys. From outside
   mainland China (`abroad: true`): whether `/api/search/get` answers in the
   clear with the web player's cookies, in the older shape (`artists`, `album`,
   `duration`); where it does not, the plugin says so.
6. **The library calls**: `/v3/song/detail` with the `c` parameter (whether it
   gives 1,000 songs at once; if not, the plugin asks for a page's own),
   `/user/playlist` (`specialType` 5 for the liked songs, `trackUpdateTime`,
   `limit` 1000), `/song/like/get`, `/v6/playlist/detail` (`trackIds`, and how
   many `tracks` and `privileges` come with them), `/v1/album/<id>` (whether its songs
   carry `privilege`; if not, the plugin asks `/v3/song/detail`),
   `/artist/albums/<id>`, `/v1/artist/<id>`, `/album/sublist` and
   `/artist/sublist` (`data`, `count`, `hasMore`).
7. **Lyrics**: `/song/lyric/v1` with `lv`/`tv`/`rv`/`yv`/`ytv`/`yrv` (whether
   weapi answers it, and with `yrc`, `ytlrc` and `yromalrc`; the plugin falls back to
   `/song/lyric`), the YRC line and word stamps (absolute milliseconds; the
   converter reads stamps more than a second before their line as
   relative), the JSON credit lines, the instrumental marker
   (`纯音乐，请欣赏` at 99:00), and `romalrc` (LRC with the original's
   stamps, as the plugin assumes).
8. **Discover, details and comments**: `/v3/discovery/recommend/songs`
   (`data.dailySongs`, with or without `privilege`),
   `/v1/discovery/recommend/resource` (`recommend`, `picUrl`),
   `/personalized/playlist` (`result`), `/toplist` (`list`), the detail
   fields (`description`, `company`, `subType`, `info.commentCount`,
   `briefDesc`, `alias`, `tags`, `playCount`, `commentCount`,
   `updateFrequency`) and `/v1/resource/comments/<thread>` (`rid`, `offset`,
   `limit`; `hotComments`, `comments`, `total`, `more`, `commentId`,
   `user.nickname`, `user.avatarUrl`, `likedCount`, `time`).
9. **Rate**: whether 3 requests a second are accepted, and which codes say
   "too many" (the plugin takes 405, 406 and -447, HTTP 429 and 503).

## Tests

`cargo test -p jf-community-netease`: 58 unit tests (among them the YRC golden
cases in `tests/golden/yrc/`) and 60 integration tests
that run the plugin's component in a real Jellyfesh plugin host, installed
unsigned as a community plugin, against the mock in `tests/mock` (it opens
every request, so a wrongly encoded one fails). The mock and its data are
invented; see the [community plugins' README](../README.md#test) for how
the test build reaches it.
