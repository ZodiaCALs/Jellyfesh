# Changelog: NetEase Cloud Music (Unofficial) plugin

## 0.1.8 (Jellyfesh v0.2.0, 2027-01-02)

* **A second way to sign in: Paste Cookies.** NetEase turns the QR code away on
  some networks and for some accounts (code 8821), more often outside mainland
  China. Then sign in at music.163.com in a browser, however NetEase lets you,
  and paste `MUSIC_U`, the cookie that keeps the browser signed in. The value
  alone will do, or anything a browser copies that has it. Only this one cookie
  is read; it stays in Jellyfesh's encrypted cookie jar.
* **NetEase's own check opens in your browser.** When NetEase wants to check
  something before it lets you sign in (code -462), its page opens once, you do
  what it asks, and the sign-in goes on by itself. It ended with an error before.
* **Search outside mainland China.** NetEase scrambles the results of the web
  player's search there. The plugin asks the site's older search instead, which
  public clients report to answer in the clear, and reads the songs once more
  for what your account may play. It does not undo the scrambling.
* **Refusals say what helps**: a network NetEase does not trust, as with many
  VPNs (-460), a risk it sees for the account (10004), a way of signing in it
  does not accept (8821, 8810). A search that needs a sign-in (50000005) asks
  for one.
* **In your language.** Plugin API 1.8 (the package needs Jellyfesh v0.2.0):
  the steps of the sign-in, what the plugin says when something fails, why a
  song does not play, and the settings are in Japanese, Simplified and
  Traditional Chinese beside English.
* With Jellyfesh v0.2.0 the plugin goes through the proxy your system or
  Jellyfesh's Proxy setting names, and works beside VPN programs that answer
  names with addresses of their own.
* Not yet tested against the live service.

## 0.1.7 (Jellyfesh v0.1.2, 2026-12-30)

* **Far fewer requests** (the owner's report: a long list ended with
  "…: the service asked to slow down"; ADR-0053). NetEase counts requests and
  answers "too frequent" (405, 406) after too many.
  * A playlist comes with its first thousand songs, as the web player asks
    for them, and the rest a thousand at a time (200 before): a playlist of a
    thousand songs is opened, scrolled and played with 1 request instead of 17.
    Where NetEase gives fewer songs at once, a page asks for its own only.
  * What NetEase answered stays in the plugin's memory for a while: a playlist
    until your playlists say that its songs changed (ten minutes at most),
    your own lists for two minutes, Discover for half an hour, songs and
    lyrics for an hour. Refresh in Jellyfesh asks NetEase again; signing in or
    out forgets it all.
  * Songs that come with what your account may do with them are not asked for
    again (albums, new songs, daily picks, search).
  * Three requests a second at most instead of five.
* **Liked Songs in the order you liked them**, the latest first: they come from
  their playlist. The list of liked ids that was read before has no order.
* **A busy sign-in waits.** "Too frequent" keeps the QR code on screen instead
  of ending the sign-in, and once you confirmed, only who signed in is asked
  again; three in a row end it with "NetEase Cloud Music is busy. Start again
  in a minute."
* **Word-timed lyrics keep the translation and the romanisation apart**: both
  come as tracks of their own (TTML), as the line-timed ones do since 0.1.4.
  Before, a translation in Chinese under a Japanese song was a second line of
  the song, and the romanisation was left out. The romanisation NetEase times
  for the words (`yromalrc`) is asked for too.
* **Songs that play are not greyed out** because of a hint that NetEase has no
  rights to them (your own uploads have it): what NetEase says about your
  account counts first. A song NetEase does not offer in your region says so.
* With Jellyfesh v0.1.2, lists, songs and pages wait for a busy NetEase and go
  on by themselves instead of ending with an error.
* Not yet tested against the live service.

## 0.1.6 (Jellyfesh v0.1.1 hotfix)

* **Credits without a time** (the owner's report: Now Playing showed
  `{"t":-1,"c":[{"tx":"作曲: "},{"tx":"Alexander Hansen"}]}` as the only
  lyric line). NetEase sends a credit without a time as `"t":-1`, which the
  plugin did not read, so the line stayed raw text. Credits now become lines
  wherever they come (the lyrics, the word timing): with a time at that
  time, without one at the start of the song in their order, a millisecond
  apart and never on a sung line's stamp, so the app never reads two of them
  as a line and its translation. Translations and romanisations leave their
  credits out.
* **Nothing but credits is no lyrics**: an answer whose only lines are
  credits, with or without NetEase's instrumental line (纯音乐，请欣赏), gives
  no lyrics, as an instrumental does, instead of a credit as the song's only
  line.
* Golden cases with the reported line (`tests/golden/yrc/credits_without_time`).
* Not yet tested against the live service.

## 0.1.5 (Jellyfesh v0.1.1, 2026-12-19)

* **QR sign-in as the web player does it today** (the owner's report that
  signing in never finishes after the confirmation; public clients' sources
  and issue trackers, read in December 2026, report NetEase's risk check
  turning such sign-ins away with code 8821, see the README):
  * the web player's page first (`https://music.163.com/`), so NetEase sets
    its own cookies (`NMTID`) in the cookie jar;
  * every request carries the device cookies the web player's scripts set in
    a browser (`sDeviceId`, `_ntes_nuid`, `_ntes_nnid`, `WEVNSM`, `WNMCID`),
    made once per account with random values and kept in the plugin's
    storage; never a NetEase app's identity;
  * the QR code carries the web player's `chainId`
    (`v1_<sDeviceId>_web_login_<ms>`), and both QR requests send
    `noCheckToken: true`.
* **The sign-in never waits silently.** A poll that gets no answer keeps the
  code (or the wait for the confirmation) on screen; three in a row end the
  sign-in with "Cannot reach NetEase Cloud Music: …". Code 8821 ends it with
  "NetEase Cloud Music turned the sign-in away with a security check that
  Jellyfesh cannot show (code 8821: …)". Any other code ends it with
  NetEase's code and words, as before.
* Each poll's code goes to the log at debug level, with the key request's
  and the account request's codes; never the key, a cookie or a value.
* Not yet tested against the live service.

## 0.1.4 (Jellyfesh v0.0.10, 2026-12-06)

* With Jellyfesh v0.0.10: plugin API 1.4 (the package needs Jellyfesh
  v0.0.10). **Hi-Res and Master** in the quality menu: NetEase's `hires`
  and `jymaster` (超清母带), FLAC, where the account may play them; the
  account gets the best level it may have below. Downloads at Original take
  the best file the account gets, the master included.
* **Downloads** (the owner allowed them for the
  community plugins; Jellyfesh first warns that they may break NetEase's
  terms): the same whole, plain file a stream would play (MP3, FLAC or AAC,
  with its size), only for songs the account may play in full. Previews,
  clips, songs to buy and files on other hosts are refused in words; nothing
  is decrypted. The manifest declares `download` with
  `library_storage = "full"`.
* **Library**: Saved Albums and Followed Artists, for Favourites and as
  browse folders, paged by NetEase.
* **For You** (`recommendations.for-user`): your Daily Picks, in NetEase's
  order.
* **Discover**: a New Songs shelf (`personalized/newsong`), with See All.
* **Lyrics**: NetEase's romanisation (`romalrc`), and the translation, now
  come as TTML tracks of their own, so Show Translations and Show
  Romanization work whatever the scripts (a Japanese song's Chinese
  translation no longer shows as a second line). Without either, LRC as
  before; word-timed lyrics stay enhanced LRC.

## 0.1.3 (Jellyfesh v0.0.8, 2026-11-27)

* With Jellyfesh v0.0.8: plugin API 1.3 (the package needs Jellyfesh
  v0.0.8).
* The **Streaming Quality** setting is gone: streams use the level
  Jellyfesh asks for (ADR-0026), from the levels the manifest lists for the
  quality menu (Low → `standard`, Normal → `higher`, High → `exhigh`, Lossless → `lossless`). Jellyfesh keeps a quality set here once, as
  its own. Translated Lyrics stays.
* **Library** (ADR-0024): Liked Songs for Favourites, and My Playlists, then Saved Playlists as followed, for Playlists. A first page of liked songs asks
  NetEase again; liked albums and artists are not offered yet.

## 0.1.2 — 2026-11-20

* With Jellyfesh v0.0.7: plugin API 1.2 (the package needs Jellyfesh
  v0.0.7). Its own version line continues (0.1.x), not Jellyfesh's.
* **Word-by-word lyrics**: lyrics come from `/song/lyric/v1`, asking for
  NetEase's word timing (`yv`, `ytv`; `/song/lyric` when that fails); YRC
  becomes enhanced LRC (`src/yrc.rs`) with the YRC translation under each
  line, checked by golden tests (`tests/golden/yrc/`). Not confirmed against
  the live service.
* **Discover**: Daily Picks (signed in), Recommended Playlists and Charts.
  **Details** of songs, albums, artists and playlists. **Comments** on
  songs, albums and playlists, hot ones first. Recommended playlists' covers
  (`picUrl`).

## 0.1.1 — 2026-11-17

* Bundled with Jellyfesh v0.0.6 as a community plugin: unsigned (never
  signed with the Jellyfesh release key), installed only once community
  plugins are allowed, and off until its disclosure is accepted. Moved
  from its own repository into the Jellyfesh repository
  (`plugins/community/netease`); the plugin works as in 0.1.0. Still not
  tested against the live service.

## 0.1.0 — 2026-11-16

* First version, in a separate repository, installed from a file: sign-in
  with the web player's QR code (scanned with the NetEase Cloud Music
  app), search, liked songs, playlists, albums and artists, streams at the
  chosen quality (whole tracks only: no previews, no paywall or region
  bypass), synced lyrics with translations, and artwork. Tested only
  against a mock service with invented data.
