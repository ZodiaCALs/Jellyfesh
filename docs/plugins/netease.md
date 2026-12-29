# NetEase Cloud Music

The NetEase Cloud Music plugin plays your NetEase Cloud Music playlists in
Jellyfesh, through NetEase's open platform and with your own developer
credentials. It comes with every Jellyfesh app and updates with it; the same
plugin is also published as a separate download (`org.jellyfesh.netease`,
signed with the Jellyfesh release key). What it stores and where:
`plugins/netease/README.md`.

## What it is, and what it is not yet

NetEase's open-platform documentation was not reachable when the plugin was
written. It follows what NetEase's official command-line client
(`@music163/ncm-cli` 0.1.7) was found to send, and was tested against a mock
server built from that, **not yet against the live service**. Search follows
what independent public clients of the open platform send.

* **Yes**: sign-in with your App ID, private key and a QR code; your
  created and collected playlists and your liked songs (NetEase's red-heart
  playlist); streams by quality; NetEase's rules on what your account may
  play. From Jellyfesh v0.0.7: a **Discover** page of those lists (Liked
  Songs, Created Playlists, Collected Playlists, with covers) and **Get
  Info** on a playlist (its description, picture, plays, tags and creation
  date). From Jellyfesh v0.0.9: **search** of songs, albums, artists and
  playlists. From Jellyfesh v0.0.10: **lyrics** (synced where NetEase has
  timings, without a translation), on the path independent clients of the
  open platform use (`song/lyric/get/v2`; not yet tested live).
  Also from v0.0.10: **For You** shows your daily recommended songs. From
  Jellyfesh v0.1.0: **Radio** finds songs like your liked songs through
  NetEase's heartbeat mode (`song/play/intelligence/get`; not yet tested
  live: NetEase may refuse it, and its answer's shape is a guess).
* **Not yet**: comments: their path was not in what could be read (the
  official client gets it from a list of commands on NetEase's server). Get Info on an album or an
  artist is not there either.
* **Add a Source** offers NetEase Cloud Music ("Your NetEase Cloud Music
  account"; ADR-0028). Signing in still needs your own developer App ID and
  private key.
* **No Open in NetEase Cloud Music**: a song has an encrypted id for the API
  and a numeric one for NetEase's links, and Jellyfesh's link templates take
  one id.

## Before you start

* A NetEase Cloud Music account (VIP for VIP songs).
* **Your own individual developer registration** on NetEase Cloud Music's
  open platform: apply at
  <https://developer.music.163.com/st/developer/apply/account?type=INDIVIDUAL>
  with the same account. When it is approved, the console shows your **App
  ID** and an RSA **private key**. Every request is signed with that key, so
  Jellyfesh cannot ship one of its own, and NetEase lets only the account
  that registered sign in with it.

Whether NetEase's developer terms allow using personal credentials in a
player like Jellyfesh could not be checked.

## Set it up

1. In Sources, open **NetEase Cloud Music** among the installed plugins and
   sign in.
2. Enter the **App ID** and paste the **private key**, with or without its
   `BEGIN` and `END` lines. Jellyfesh checks that it can sign with it.
3. Scan the QR code with the NetEase Cloud Music app (signed in to the
   registered account) and confirm in the app. The code works for five
   minutes.

On Windows, Jellyfesh v0.1.0 could not keep a 2048-bit private key, or long
tokens, in Credential Manager, which holds about 1,280 characters in one
entry; from v0.1.1 such a secret takes several entries (ADR-0027,
amendment 1), so signing in works the same as on the Mac and Linux.

## Streaming quality

The plugin has no settings. The streaming quality is Jellyfesh's own
(Settings › Playback › Streaming, or the quality menu in the player bar,
from v0.0.8); a quality you had set in version 0.0.7 of the plugin is kept
once, as Jellyfesh's.

| Quality | NetEase is asked for |
| --- | --- |
| low, normal | 128 kbit/s |
| high | 320 kbit/s |
| lossless | its lossless files (999), where your account may play them |

## Search

From Jellyfesh v0.0.9, a search asks NetEase Cloud Music for songs, albums,
artists and playlists, each on its own, and shows them with the library's
results and other sources'. NetEase's own client documents only
`ncm-cli search song --keyword`; the paths are the ones that independent
public clients of the open platform call:

| Results | Path (`/openapi/music/basic/…`) |
| --- | --- |
| songs | `search/song/get/v3` |
| albums | `search/album/get/v2` |
| artists | `search/artists/get/v2` |
| playlists | `search/playlist/get/v2` |

An album opens to its songs (`album/song/list/get/v2`), and an artist to
their popular songs (`artists/hotsong/list/get/v2`, one list); Go to Album
and Go to Artist on a song lead there when NetEase names its album and
artist. The songs found follow NetEase's rules below.

NetEase's terms for the open platform could not be read, so nothing known in
them keeps its results apart: they mix with the others, as Jellyfesh does by
default.

## Favourites and Playlists

From version 0.0.14 (Jellyfesh v0.1.2) lists are read once and kept for a few
minutes, so opening, playing and opening them again ask NetEase for nothing
twice. Something you changed in NetEase's own app shows after two minutes
(your playlists and liked songs) or ten (the songs of a list), or at once
with **Refresh**.

From Jellyfesh v0.0.8, Favourites shows your liked songs (the red-heart
playlist, newest first, as NetEase keeps it) and Playlists shows your
created playlists, then the ones you collected. The open platform offers no
liked albums or artists. When NetEase's answer does not let Jellyfesh find or
read your liked songs, Favourites says so instead of showing nothing.

## What plays and what does not

| The song | In Jellyfesh |
| --- | --- |
| Free, or yours to play | plays |
| A free full listen NetEase offers | plays in full |
| VIP song | "needs a purchase", with NetEase's reason |
| From a digital album | "needs a purchase", with NetEase's reason |
| Only a preview is free | not played: Jellyfesh does not play previews |
| No rights on this client | unavailable |

## Signing out

Signing out deletes the tokens, the App ID and the private key on this
device. The next sign-in asks for them again.

## When something goes wrong

| Message | What to do |
| --- | --- |
| Jellyfesh cannot use that private key … | Paste the whole private key from the console (an encrypted key is not supported). |
| Jellyfesh could not keep your private key (your App ID, the sign-in) in your system's keystore (…), so the sign-in stopped. | The system's keystore refused it; its own words are in the brackets. On Windows, Jellyfesh v0.1.0 said "plugin error: storage unavailable: Value of 'password encoded as UTF-16' is longer than the platform limit of 2560 chars" for a 2048-bit key: update to v0.1.1 or later. Otherwise make sure the keystore is unlocked (Credential Manager, the Keychain, the Secret Service) and start again; if it happens again, send the log (below). |
| Cannot reach NetEase Cloud Music: … Check the connection and start again. | Three checks in a row on the sign-in got no answer from NetEase (each one alone keeps the code on screen). Check the connection, and that nothing blocks `openncm.music.163.com`, then start again. |
| NetEase Cloud Music stopped the sign-in: … (code …). | NetEase refused the sign-in with this code and these words. Check the App ID and key, and that you scan with the registered account; then start again. Send the log if the code is new to you. |
| NetEase Cloud Music answered an unknown sign-in status (…). | NetEase answered a status the research never saw (its words follow the number). Send the log (below). |
| … the account that signs in must be the one that registered the App ID … | Scan with the account that registered, or use your own registration. |
| The QR code expired. | Start again and scan within five minutes. |
| NetEase Cloud Music did not give a sign-in code (…). Other developers report that NetEase's open platform may answer only NetEase's own command-line client … | Check the App ID and key first. If they are right, NetEase may be refusing apps other than its own client, as other developers' live tests report (not verified here). Jellyfesh does not pose as NetEase's client, so it cannot sign in until NetEase allows other apps. |
| NetEase Cloud Music's daily play limit is reached … (今日播放次数已达上限…) | Try again tomorrow. |
| NetEase Cloud Music is busy. … | NetEase says that it is asked too often. Jellyfesh waits and asks again by itself: a long list goes on loading while its songs play, and a song waits instead of being skipped. If a page still says so after a few seconds, try again in a minute. |
| Jellyfesh cannot sign with your private key … | Sign out and sign in again with the key from the console. |
| Sign in again. | The sign-in expired and could not be renewed. |
| NetEase Cloud Music didn't say which playlist holds your liked songs. | NetEase's answer named no playlist Jellyfesh could find. Report it with the log line "NetEase's liked-songs answer names no playlist". |
| NetEase Cloud Music sent … in a form Jellyfesh cannot read. | The answer differs from what the research found. Report it with the log line "cannot read NetEase's answer with …". |

Those log lines show only the answer's field names and the types of their
values, never the values.

**The sign-in's log.** From version 0.0.12 each check on the sign-in writes
its status to the log at debug level, as `QR sign-in poll: status 801` (802,
803, 800 or another), `QR sign-in poll: NetEase answered code …`, or
`QR sign-in poll: no answer (1 of 3 in a row): …`; never a key or a token.
Where the log is: on Windows, set the environment variable `JF_LOG` to
`info,jf_plugin=debug` before Jellyfesh starts, and the core writes
`core.log` beside the app's `app.log` (Settings › About › Open Log Folder;
docs/windows.md); on Linux, start the app with
`JELLYFESH_LOG=info,jf_plugin=debug`; with the `jf` command-line player,
`JF_LOG=info,jf_plugin=debug jf plugin login org.jellyfesh.netease`.

## Privacy

Requests go only to `openncm.music.163.com`; audio and pictures come from
NetEase's servers (`*.music.126.net`). The private key is stored once, in
your system's keystore, and Jellyfesh signs with it there; the plugin never
reads it back. Jellyfesh sends `127.0.0.1` as your address instead of
looking up your public IP with outside services, and does not report plays.
