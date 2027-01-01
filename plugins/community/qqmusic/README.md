# QQ Music (Unofficial)

A community source plugin for Jellyfesh (`community.unofficial.qqmusic`).
**Not made, endorsed or supported by Tencent or by Jellyfesh.** It uses the
y.qq.com web player's own interface, may break or be blocked at any time,
may conflict with Tencent's terms, and plays only what your account may
play. Read the [community plugins' README](../README.md) first. The apps
bundle it unsigned, off until you turn on Allow Unofficial Plugins; how to
turn it on: [`docs/plugins/community-qqmusic.md`](../../../docs/plugins/community-qqmusic.md).

> **Not tested against the live service.** y.qq.com, u.y.qq.com, WeChat and QQ
> could not be reached from where this plugin was written. Everything below
> is tested against a local mock built from the author's understanding of
> the endpoints, with invented data. See [What to check first](#what-to-check-first).

## What it does

* **Sign in** with WeChat or, from 0.1.5, with QQ, as the setting **Sign In
  with** says: scan the QR code with that app on your phone and confirm the
  sign-in to QQ Music there. The account must already be known to QQ Music.
* **Search** songs, singers, albums and playlists.
* **Library**: Liked Songs, My Playlists, and from 0.1.4 Saved Playlists,
  Saved Albums and Followed Singers; a playlist's and an album's tracks, a
  singer's albums. With plugin API 1.3 the same lists fill Jellyfesh's
  Favourites (songs, albums, singers) and Playlists (yours, then the saved
  ones) pages. The saved albums and playlists come from the web profile's
  older interface on `c.y.qq.com`
  (`fcg_get_profile_order_asset.fcg`, `reqtype` 2 and 3, by the account's
  number): the web player's own `AlbumFavRead` call is reported to answer
  nothing useful. The followed singers come from
  `music.concern.RelationList` `GetFollowSingerList`, which wants the
  account's encrypted number (`encryptUin`) from the sign-in: a session kept
  by 0.1.3 or earlier gets it when the key next renews, or by signing in
  again, and until then the list says so.
* **Play** at the streaming quality chosen in Jellyfesh or below: the plugin asks for, from
  0.1.4 (plugin API 1.4), the master (臻品母带, `AI00…flac`, its size in
  `size_new[0]`) and the Hi-Res FLAC (`RS01…flac`, `size_hires`), then
  FLAC, 320 and 128 kbit/s MP3 and 96 kbit/s AAC, best first down from the
  chosen quality (Master, Hi-Res, Lossless, High, Normal, Low), and plays
  the first file QQ Music grants your account; without VIP (or the master's
  tier) that may be a lower quality, or nothing. The prefixes are the ones
  public clients agree on; the encrypted forms (`AIM0`, `RSM1`, `F0M0`, …)
  are never asked for.
* **Download** (plugin API 1.3, from 0.1.4 with Jellyfesh v0.0.10, which
  first warns that this may break QQ Music's terms): the very file a stream
  would play, by the same rules, for Jellyfesh's download quality (Original
  takes the best file granted: the master, else Hi-Res, else FLAC, when the
  account may have them; High,
  Normal and Low take the streaming levels of the same names), with its
  container (`flac`, `mp3`, `m4a`) and size from the song's `file.size_*`.
  Only songs your account may play in full; anything else is refused in
  words, as for streams.
* **Lyrics**: synced lines; from 0.1.4, with QQ Music's translation
  (setting **Translated Lyrics**) as TTML (`src/ttml.rs`, the NetEase
  plugin's module): each line a `<p>` with the translation in an
  `x-translation` span, which Jellyfesh reads as a track of its own (Show
  Translations), whatever the scripts; a Japanese song with a Chinese
  translation was two same-time lines in bilingual LRC. Without a
  translation, plain LRC. No romanisation: QQ Music sends it (`roma`) only
  in its word-timed QRC form, which the plugin does not ask for.
* **Artwork** from QQ Music's picture service at the nearest size (90 to
  800 px), for its own items and, matched by title, artist and length, for
  tracks and albums from other sources (the same matching finds lyrics).
* **For You** (from 0.1.4, `recommendations.for-user`): your daily 30
  (每日30首), the playlist QQ Music makes for you every day, which the
  recommend feed names (`music.recommend.RecommendFeed`
  `get_recommend_feed`, the card with subtype 510), read like any playlist
  and in QQ Music's order.
* **Discover** (plugin API 1.2): Recommended Playlists
  (`playlist.HotRecommendServer` `get_hot_recommend`), from 0.1.4 New Songs
  (`newsong.NewSongServer` `get_new_song_info`, the latest of every region)
  and New Albums (`newalbum.NewAlbumServer` `get_new_album_info`, mainland
  releases), and Charts (`musicToplist.ToplistInfoServer` `GetAll`; a
  chart, `qqm:top:<id>`, lists its songs through `GetDetail` for the period
  `GetAll` names), each with See All (`qqm:f:recommended`,
  `qqm:f:new_songs`, `qqm:f:new_albums`, `qqm:f:charts`).
* **Details** of songs (the `info` of `get_song_detail_yqq` by `type`:
  `lan`, `genre`, `pub_time`, `lyric`, `composer`, `company`, `intro`),
  albums (`music.musichallAlbum.AlbumInfoServer` `GetAlbumDetail`),
  playlists (`uniform_get_Dissinfo` with `tag`), charts, and from 0.1.4
  singers (`music.musichallSinger.SingerInfoInter` `GetSingerDetail`, as
  the web singer page asks: biography, genre, other name, birthday,
  region). No word-timed lyrics: QQ Music sends them only as the app's
  encrypted QRC.
* **Comments** (from 0.1.4) on songs, albums and charts, read-only:
  `music.globalComment.CommentRead` `GetHotCommentList` with the first page,
  then `GetNewCommentList` page by page (`BizType` 1, 2 and 4 with the
  item's numeric id), as the web player asks. QQ Music's emoji codes are
  left out. Not for playlists or singers, whose threads could not be
  checked.

### What it never does

* Decrypt anything. It asks only for the plain FLAC, MP3 and AAC files
  (`F000`, `M800`, `M500`, `C400`), never the encrypted ones of QQ Music's
  apps, for streams and downloads alike.
* Play or download a preview in place of the song. It takes only the file it asked for
  by name: the stream answer's preview files (`testfile2g`, `testfilewifi`)
  are never read, and a path for another file than the one named is refused
  as a preview.
* Get around a paywall, a region lock or DRM. When QQ Music grants nothing,
  the track is refused with the reason (a VIP subscription or purchase
  needed when the song says so; otherwise unavailable, possibly regional,
  with QQ Music's code), and later listings show it as unplayable.
* Use anything from QQ Music's apps: no QIMEI device keys, no app sign-in,
  and no QRC word-timed lyrics (encrypted with an app key; an encrypted
  answer means no lyrics).
* Reach any host but the ten in its manifest: `u.y.qq.com` (the API),
  `c.y.qq.com` (the saved albums and playlists),
  `open.weixin.qq.com` and `lp.open.weixin.qq.com` (WeChat sign-in),
  `ssl.ptlogin2.qq.com`, `ssl.ptlogin2.graph.qq.com` and `graph.qq.com` (QQ
  sign-in),
  `*.stream.qqmusic.qq.com` (streams), `y.gtimg.cn` and `qpic.y.qq.com`
  (pictures). A stream host outside that list is never used.

**QQ's QR code comes as a picture**, and Jellyfesh draws QR codes itself from
their text. So `src/qr.rs` reads the text back (from 0.1.5): not a scanner, only
the modules of a clean picture where they are, checked by the code's own check
words, written from ISO/IEC 18004. The PNG is read by the `png` crate.

## How it talks to QQ Music

Every call is `POST https://u.y.qq.com/cgi-bin/musics.fcg?_=<ms>&sign=<sign>`
with a JSON body `{"comm": {…}, "req_1": {"module": …, "method": …,
"param": …}}`. The `sign` is the web player's "zzb" signature over the exact
body (`src/sign.rs`, written from the protocol, not from Tencent's
JavaScript): the MD5 of the body as uppercase hex, eight digits at fixed
positions, the sixteen digest bytes mixed with sixteen fixed bytes in base64
without `/`, `+` and `=`, eight more digits, all after `zzb` in lowercase.
`comm` carries `g_tk` (the web player's hash of the session key) and, when
signed in, `uin` (the account's `musicid`), `authst` (its `musickey`) and
`tmeLoginType` (1 WeChat, 2 QQ); the key also goes in the cookies the web player sends
(`uin`, `qqmusic_key`, `qm_keyst`).

| What | Call |
| --- | --- |
| WeChat sign-in | `GET open.weixin.qq.com/connect/qrconnect` (app id `wx48db31d50e334801`, the uuid in the page), QR payload `https://open.weixin.qq.com/connect/confirm?uuid=…`, long poll `lp.open.weixin.qq.com/connect/l/qrconnect` (408 waiting, 404 scanned, 405 confirmed with the code, 403 cancelled, 402 expired) |
| QQ sign-in | `GET ssl.ptlogin2.qq.com/ptqrshow` (`appid` 716027609, `daid` 383, `pt_3rd_aid` 100497308: a PNG and the cookie `qrsig`), `GET ssl.ptlogin2.qq.com/ptqrlogin` with `ptqrtoken`, the `g_tk` hash of `qrsig` from 0 (`ptuiCB`: 66 waiting, 67 scanned, 68 refused, 65 expired, 0 done with an address), that address (`ssl.ptlogin2.graph.qq.com/check_sig`: the cookie `p_skey`), `POST graph.qq.com/oauth2.0/authorize` (`client_id` 100497308, `g_tk` of `p_skey`: a `Location` with the code) |
| Session from the code; renewing the key | `music.login.LoginServer` `Login` (`code`, `strAppid`), `QQConnectLogin.LoginServer` `QQLogin` (`code`) for QQ; for both `music.login.LoginServer` `Login` (`refresh_key`, `refresh_token`, `openid`, `unionid`, `access_token`) |
| Account name | `music.UserInfo.userInfoServer` `GetLoginUserInfo` (best effort) |
| Search | `music.search.SearchCgiService` `DoSearchForQQMusicDesktop` (`search_type` 0 songs, 1 singers, 2 albums, 3 playlists) |
| Own playlists, liked songs (folder 201) | `music.musicasset.PlaylistBaseRead` `GetPlaylistByUin` |
| A playlist | `music.srfDissInfo.aiDissInfo` `uniform_get_Dissinfo` |
| An album, a singer | `music.musichallAlbum.AlbumSongList` `GetAlbumSongList`, `music.musichallAlbum.AlbumListServer` `GetAlbumList` |
| A song | `music.pf_song_detail_svr` `get_song_detail_yqq` |
| Stream | `vkey.GetVkeyServer` `CgiGetVkey` (file names `F000`/`M800`/`M500`/`C400` + media id) |
| Lyrics | `music.musichallSong.PlayLyricInfo` `GetPlayLyricInfo` (`qrc` 0, `crypt` 0) |
| Pictures | `y.gtimg.cn/music/photo_new/T002R<size>x<size>M000<album mid>.jpg` (albums), `T001…` (singers) |

### What is stored where

| What | Where |
| --- | --- |
| Your `musicid`, its encrypted form, `musickey`, what renews the key (WeChat's or QQ's ids for your account among it), and your name | your system's keystore |
| A random 10-digit player id (`guid`) for the stream service | the plugin's small private storage |
| Cookies QQ Music, WeChat or QQ set | the host's cookie jar for this plugin, encrypted on disk |
| The two settings | the plugin's settings |

The web player has no sign-out call; signing out forgets the session and
Jellyfesh deletes the keystore entry and the cookies.

## What to check first

In this order, against the live service with a real account (a free one and,
if possible, a VIP one), before anyone relies on the plugin:

1. **The signature.** Does `musics.fcg` accept the zzb `sign`? QQ Music has
   changed its web signature before and may use a newer scheme now; if calls
   are refused, compare the plugin's `sign` with the browser's for the same
   body, and update `src/sign.rs` (after the legal check the community
   plugins' README mentions). Also check the body's content type (the
   plugin sends the JSON as `application/x-www-form-urlencoded`, as it
   understands the web player does) and the `comm` fields (`cv` 4747474,
   `ct` 24, `platform` `yqq.json`).
2. **WeChat sign-in.** The app id, the `redirect_uri`, where the uuid is in
   WeChat's page, the long poll's answers and its `last` parameter, and that
   WeChat scans the payload `https://open.weixin.qq.com/connect/confirm?uuid=…`.
   **QQ sign-in** (from 0.1.5, from public clients' sources read in December
   2026 for the protocol only; no code was taken): the ids, whether the picture
   is still a clean PNG without a frame, the `ptuiCB` codes, the host of the
   address after 0, `p_skey` among the cookies of `check_sig`, and whether
   `authorize` answers with a `Location` that has the code. Whether an account
   from outside mainland China is asked for more.
3. **The session.** `Login` with `code`, `strAppid` and `tmeLoginType` 1, and
   `QQLogin` with `code` and `tmeLoginType` 2:
   the field names (`musicid`, `musickey`, `refresh_key`, `refresh_token`,
   `keyExpiresIn`), which of `comm.authst` or the cookies the service reads,
   the "not signed in" codes (the plugin takes 1000, 1001, 104400 and 104401),
   and the renewal parameters.
4. **Streams.** `CgiGetVkey`: the file name prefixes, `purl`, the `sip`
   hosts over https, what a free account gets for VIP songs and for
   region-locked ones (and their `result` codes: today both show as
   unplayable; map a clear region code to `region` in `src/stream.rs`).
5. **Search** `search_type` numbers and the field names of each kind
   (`src/items.rs` tries several).
6. **The library calls**: `GetPlaylistByUin` (folder 201 for the liked
   songs, field names), `uniform_get_Dissinfo` paging, `GetAlbumSongList`,
   `GetAlbumList`, `get_song_detail_yqq`; `fcg_get_profile_order_asset.fcg`
   on `c.y.qq.com` (whether `ein` is inclusive, the fields of `albumlist`
   and `cdlist`, the "not signed in" code); `GetFollowSingerList`
   (`HostUin` as `encryptUin`, `List`, `Total`, `HasMore`) and whether
   `Login` still answers `encryptUin`.
7. **Lyrics**: `GetPlayLyricInfo` answers base64 `lyric` and `trans` with
   `crypt` 0 when `qrc` is 0.
8. **Pictures**: the `T002`/`T001` sizes, and `qpic.y.qq.com` covers over
   https.
9. **The account name** from `GetLoginUserInfo` (otherwise the plugin shows
   "QQ Music user <number>").
10. **Discover and details**: `get_hot_recommend` (`cmd` 2; `v_hot` with
    `content_id`, `title`, `cover`, `username`), `GetAll` (`group[].toplist[]`
    with `topId`, `period`, `frontPicUrl`, `intro`, `listenNum`,
    `updateTime`), `GetDetail` (`topId`, `offset`, `num`, `period`;
    `songInfoList`, `data.totalNum`), the `info` list of song details,
    `GetAlbumDetail` (`basicInfo`, `company.name`) and `dirinfo`'s `desc`,
    `listennum` and `tag`.
11. **From 0.1.4**: `get_new_song_info` (`type` 5; `songlist`),
    `get_new_album_info` (`area` 1; `albums[]` with `mid`, `name`,
    `singers`, `release_time`), `GetSingerDetail` (`singer_list[0].ex_info`:
    `desc`, `genre`, `foreign_name`, `birthday`, `area`), and the comments:
    `CommentRead` `GetNewCommentList` and `GetHotCommentList` (`BizType` 1
    songs, 2 albums, 4 charts, with the numeric id as text;
    `CommentList.Comments[]` with `CmId`, `SeqNo`, `Nick`, `Content`,
    `PraiseNum`, `PubTime` in seconds, `HasMore`; `TotalCmNum`), and
    whether the next page wants `LastCommentSeqNo`, `PageNum` or both.

## Tests

`cargo test -p jf-community-qqmusic`: 38 unit tests (the QR reader's against
codes another encoder draws) and 30 integration tests
that run the plugin's component in a real Jellyfesh plugin host, installed
unsigned as a community plugin, against the mock in `tests/mock` (it checks
every request's signature with its own implementation of the scheme). The
mock and its data are invented; see the [community plugins'
README](../README.md#test) for how the test build reaches it.
