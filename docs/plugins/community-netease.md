# NetEase Cloud Music (Unofficial)

**NetEase Cloud Music (Unofficial)** (`community.unofficial.netease`) is a
**community plugin** that comes with every Jellyfesh app from v0.0.6 on, and
with Jellyfesh Web, where it needs your own relay
([web-relay.md](../web-relay.md)). You sign in with your own NetEase Cloud Music
account by scanning a QR code, or from version 0.1.8 with a cookie from your
browser: no API key and no developer registration.
It is **not made, endorsed or supported by NetEase or by Jellyfesh**. It
uses the music.163.com web player's own interface, which NetEase may change
or close to other clients at any time. How it works, what it stores and
where: `plugins/community/netease/README.md`.

The official NetEase Cloud Music plugin (`org.jellyfesh.netease`) is a
different plugin, on NetEase's open platform with your own developer
credentials: [netease.md](netease.md). Both can be installed at once.

## Before you turn it on

* **A community plugin.** It is not signed with the Jellyfesh release key
  and shows as **Community · unofficial**. The apps come with it, installed
  and off until you turn on **Allow Unofficial Plugins** (ADR-0033); the
  app-store versions leave it out.
* **It may break or be blocked at any time**, and **using it may go against
  NetEase's terms of service.** Personal use only, at your own risk.
* You need a NetEase Cloud Music account (VIP for VIP songs) and the NetEase
  Cloud Music app on your phone to scan the code.

## Turn it on

1. Open **Settings › Sources › Unofficial Plugins** and turn on **Allow
   Unofficial Plugins**. Read and accept its one warning: unofficial plugins
   may break the terms of the service they connect to, may stop working at
   any time, are for personal use only, and downloading from them breaks the
   service's terms (download only songs your account can already play, and
   keep them for yourself). Every unofficial plugin turns on with it.
2. Under **Installed**, **NetEase Cloud Music (Unofficial)** is now on;
   nothing more asks.
3. Choose **Sign In with QR Code** and scan the code with the NetEase Cloud
   Music app (the scan button on its home screen), then confirm on your
   phone. If the code expires, start again for a new one. If NetEase does not
   accept the code, use Paste Cookies, below.

From version 0.1.5 (Jellyfesh v0.1.1) the sign-in follows what the web
player does today, as far as public clients report it: it opens the web
player's page first, sends the cookies a browser keeps for music.163.com,
and puts the web player's `chainId` in the QR code. Since autumn 2026
NetEase's risk check has turned away many sign-ins from apps other than its
own after the confirmation (code 8821); whether 0.1.5 gets through is not
known yet (the plugin's README has the research).

### NetEase's own check

From version 0.1.8: when NetEase wants to check something before it lets you
sign in, its page opens in your browser. Do what it asks there and come back;
the sign-in goes on by itself.

### Paste Cookies

From version 0.1.8, in the apps, for when the QR code is turned away, as happens
more often outside mainland China:

1. On a computer, open `music.163.com` in a browser and sign in there, however
   NetEase lets you.
2. Open the browser's developer tools (F12, or ⌥⌘I on a Mac), then
   **Application › Cookies** in Chrome and Edge, or **Storage › Cookies** in
   Firefox and Safari, choose `https://music.163.com`, and copy the value of
   **MUSIC_U**.
3. In Jellyfesh choose **Paste Cookies** and paste it. The whole row does too,
   and so does a `Cookie` header or what a cookie extension exports; only
   `MUSIC_U` is read.

Whoever has this value can use your account, so paste it nowhere else.
Signing out in the browser may end Jellyfesh's sign-in as well.

Turning **Allow Unofficial Plugins** off again stops every unofficial plugin
and keeps it installed, with its sign-in and settings; turning it on again
asks nothing.

## What it does

* **Search** songs, albums, artists and playlists.
* **Your library**: Liked Songs, My Playlists, Saved Playlists, Saved
  Albums and Followed Artists (the last two from version 0.1.4); the tracks
  of a playlist or album, an artist's albums. From version 0.1.3 (Jellyfesh
  v0.0.8) Favourites shows the liked songs and Playlists shows your
  playlists, then the saved ones; from 0.1.4 Favourites also shows your
  saved albums and followed artists. From 0.1.7 Liked Songs are in the order
  you liked them, the latest first.
* **Plays** whole tracks at the streaming quality chosen in Jellyfesh, as
  far as your account allows; from version 0.1.4 (Jellyfesh v0.0.10) also
  at Hi-Res and Master (NetEase's Hi-Res and 超清母带), where your account
  may play them (VIP, SVIP for the master).
* **Downloads** (version 0.1.4, with Jellyfesh v0.0.10, which first warns
  that downloading from NetEase may break its terms): the same whole file a
  stream would play, for the download quality chosen in Settings ›
  Downloads (Original asks for lossless). Only songs your account may play
  in full; nothing is decrypted.
* **Lyrics**: synced lyrics, with NetEase's translation when it has one;
  instrumentals have none. From version 0.1.4 the translation and NetEase's
  romanisation (for example romaji) come as tracks of their own, which
  **Show Translations** and **Show Romanization** in Settings › Appearance
  show or hide. **Word by word** (version 0.1.2, with
  Jellyfesh v0.0.7) when NetEase's answer has its word timing (YRC), so the
  lyrics bar and Desktop Lyrics follow each word; from version 0.1.7 these
  too have their translation and romanisation as tracks of their own. Whether
  the web interface sends word timing is not confirmed; without it you get
  synced lines as before.
* **For You** (version 0.1.4): your Daily Picks.
* **Discover** (0.1.2): your Daily Picks when signed in, Recommended
  Playlists (yours when signed in, everyone's otherwise), from 0.1.4 New
  Songs, and the Charts, each with See All.
* **Get Info** (0.1.2) on a song (release date, cover), an album (notes,
  release date, label, kind, comment count), an artist (short biography,
  other names, photo) or a playlist or chart (description, plays, tags,
  how often it changes, creation date, comment count).
* **Comments** (0.1.2) on songs, albums and playlists: the hot ones first,
  then the latest, page by page, read-only, as NetEase's users wrote them.
* **Artwork** for its own items and, matched by title, artist and length,
  for songs and albums from your other sources (the same matching finds
  lyrics for them).
* **Radio** (Jellyfesh v0.1.0) mixes in your Liked Songs from it, but asks
  it for no songs like a song: the web endpoints it uses have daily
  recommendations and recommended playlists, nothing for one song.

## Long lists, and when NetEase is busy

NetEase counts requests, and answers "too frequent" after too many. From
version 0.1.7 (Jellyfesh v0.1.2) the plugin asks for far less than before,
and Jellyfesh waits for NetEase instead of giving up:

* A long list starts to play with its first songs, and goes on loading behind
  the music. While NetEase is busy, the notice about the loading says so.
* A song waits instead of being skipped.
* Lists you opened are kept for a few minutes. Something you changed in
  NetEase's own app shows after two minutes (your playlists, saved albums and
  followed artists) or ten (the songs of a list), or at once with
  **Refresh**.

## Settings

| Setting | Values | What it does |
| --- | --- | --- |
| Translated Lyrics | on (default), off | NetEase's translation under each line of the lyrics |

The streaming quality is Jellyfesh's own (Settings › Playback › Streaming,
or the quality menu in the player bar, from v0.0.8). Version 0.1.3 of the
plugin no longer has a quality setting of its own; a quality you had set
there is kept once, as Jellyfesh's.

| Quality | NetEase is asked for |
| --- | --- |
| low | `standard`, 128 kbit/s MP3 |
| normal | `higher`, 192 kbit/s |
| high | `exhigh`, 320 kbit/s |
| lossless | `lossless`, FLAC |

Your account decides what you get: without VIP, NetEase may give a lower
quality or nothing.

## What plays and what does not

The plugin plays only what your account may play. It never gets around a
paywall, a region lock or DRM, and never plays a preview in place of the
song.

| The song | In Jellyfesh |
| --- | --- |
| Free, or yours to play | plays |
| Needs VIP or an album purchase | not playable, "needs a purchase", with NetEase's reason |
| NetEase offers only a preview | not played: Jellyfesh does not play previews |
| Not offered in your region | not playable, "not in your region" (from 0.1.7, where NetEase says so) |
| No rights | unavailable |

Downloads follow the same table: a song that does not play is not
downloaded, and Jellyfesh says why.

## What is not verified

* **Tested only against a mock service.** The plugin was written and tested
  where music.163.com could not be reached: every test runs against a local
  mock built from the author's understanding of the web player's interface,
  with invented data. Whether NetEase accepts its requests, its QR sign-in
  and its stream requests today is not known.
* **NetEase's private web interface may change or forbid this** at any time.
  NetEase may also want a check done on its own page (from 0.1.8 it opens in
  your browser) or not trust your network (the message says so).
* **Outside mainland China.** NetEase sends the web player's search results
  scrambled there. From 0.1.8 the plugin asks NetEase's older search instead;
  where that one is scrambled too, it says so. Songs NetEase does not offer in
  your region stay unavailable.
* **No paywall bypass**, as above: a song your account may not play stays
  unplayable.
* **In Jellyfesh Web only through a relay**: music.163.com's web interface
  does not let a web page on another site call it (CORS). A page cannot take
  cookies from you either, so Paste Cookies is in the apps only.

## When something goes wrong

| Message | What to do |
| --- | --- |
| NetEase Cloud Music does not accept this way of signing in right now (code 8821: …). | NetEase refused the QR sign-in after you confirmed it (its words follow the code). Use [Paste Cookies](#paste-cookies), or the official NetEase Cloud Music plugin ([netease.md](netease.md)). |
| NetEase Cloud Music does not trust this network (code -460) … | It happens with many VPNs and data centres. Turn the VPN off or use another network. |
| NetEase Cloud Music sees a risk for your account (code 10004). … | Open NetEase's app or music.163.com and do what it asks there, then start again. |
| NetEase Cloud Music does not know this cookie, or it has ended. … | The pasted `MUSIC_U` signs nobody in: sign in at music.163.com again and copy it once more, the whole value. |
| There is no MUSIC_U cookie in what you pasted. … | Copy the value of `MUSIC_U` for `https://music.163.com`, not another cookie's. |
| Cannot reach NetEase Cloud Music: … Check the connection and start again. | Three checks in a row on the sign-in got no answer (each one alone keeps the code on screen). Check the connection, and that nothing blocks `music.163.com`, then start again. |
| NetEase Cloud Music stopped the sign-in (code …). | NetEase refused the sign-in with this code and these words. Start again; send the log if it repeats. |
| Signed in, but NetEase Cloud Music did not say which account: … | NetEase accepted the code but would not name the account. Start again; send the log if it repeats. |
| Jellyfesh could not keep the sign-in in your system's keystore: … | Make sure the keystore is unlocked (Credential Manager, the Keychain, the Secret Service) and start again. |
| NetEase Cloud Music is busy. Start again in a minute. | NetEase said three times in a row that it is asked too often. Wait a little, then start again. |
| NetEase Cloud Music (Unofficial) is busy. Try again in a minute. | The same on a page. Jellyfesh asked again by itself for a few seconds; **Refresh** or **Try Again** asks once more. |
| The QR code expired. Start again for a new one. | Scan within the code's time, then confirm on your phone. |

**The sign-in's log.** From version 0.1.5 each check on the sign-in writes
NetEase's code to the log at debug level, as `QR sign-in poll: NetEase
answered code 801` (802, 803, 8821, …) or `QR sign-in: no answer (1 of 3 in a
row): …`, with the key request's and the account request's codes;
never the key, a cookie or a value. On Windows, set the environment
variable `JF_LOG` to `info,jf_plugin=debug` before Jellyfesh starts, and the
core writes `core.log` beside the app's `app.log` (Settings › About › Open
Log Folder); on Linux, start the app with `JELLYFESH_LOG=info,jf_plugin=debug`.

## What is stored where

| What | Where |
| --- | --- |
| The session cookie and the other cookies NetEase sets | the plugin's cookie jar, encrypted on disk |
| Your account id, its name and the `__csrf` value | your system's keystore |
| The cookies a browser keeps for music.163.com (a random device id, NetEase's visitor ids), from version 0.1.5, one set per account | the plugin's own storage |
| The translation setting | the plugin's settings |

**Sign Out** ends the session on NetEase; Jellyfesh then deletes the
keystore entry and the cookies.
