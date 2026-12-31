# QQ Music (Unofficial)

**QQ Music (Unofficial)** (`community.unofficial.qqmusic`) is a **community
plugin** that comes with every Jellyfesh app from v0.0.6 on, and with
Jellyfesh Web, where it needs your own relay ([web-relay.md](../web-relay.md)).
You sign in with your own QQ Music account by scanning
WeChat's QR code, or from version 0.1.5 QQ's: no API key and no developer
registration. It is **not made,
endorsed or supported by Tencent or by Jellyfesh**. It uses the y.qq.com
web player's own interface, which Tencent may change or close to other
clients at any time. How it works, what it stores and where:
`plugins/community/qqmusic/README.md`.

The official QQ Music plugin (`org.jellyfesh.qqmusic`) is a different
plugin, on QQ Music's official API with your own personal API key, whose
songs open in QQ Music: [qqmusic.md](qqmusic.md). Both can be installed at
once.

## Before you turn it on

* **A community plugin.** It is not signed with the Jellyfesh release key
  and shows as **Community · unofficial**. The apps come with it, installed
  and off until you turn on **Allow Unofficial Plugins** (ADR-0033); the
  app-store versions leave it out.
* **It may break or be blocked at any time**, and **using it may go against
  Tencent's terms of service.** Personal use only, at your own risk.
* You need a QQ Music account (VIP for VIP songs) that goes with your
  **WeChat** or, from version 0.1.5, your **QQ** account, and that app on your
  phone to scan the code. Both apps are on phones outside mainland China too.

## Turn it on

1. Open **Settings › Sources › Unofficial Plugins** and turn on **Allow
   Unofficial Plugins**. Read and accept its one warning: unofficial plugins
   may break the terms of the service they connect to, may stop working at
   any time, are for personal use only, and downloading from them breaks the
   service's terms (download only songs your account can already play, and
   keep them for yourself). Every unofficial plugin turns on with it.
2. Under **Installed**, **QQ Music (Unofficial)** is now on; nothing more
   asks.
3. For a QQ account, choose **QQ** under **Sign In with** in the source's
   settings first; it starts on WeChat.
4. Choose **Sign In with QR Code**, scan the code with WeChat or QQ and confirm
   the sign-in to QQ Music on your phone. If Jellyfesh says QQ Music did not
   accept the account, sign in with it in the QQ Music app first. If the code
   expires, start again for a new one.

Turning **Allow Unofficial Plugins** off again stops every unofficial plugin
and keeps it installed, with its sign-in and settings; turning it on again
asks nothing.

## What it does

* **Search** songs, singers, albums and playlists.
* **Your library**: Liked Songs, My Playlists, and from version 0.1.4 Saved
  Playlists, Saved Albums and Followed Singers; the tracks of a playlist or
  album, a singer's albums. From version 0.1.3 (Jellyfesh v0.0.8)
  Favourites shows the liked songs and Playlists shows your playlists; from
  0.1.4 Favourites also shows your saved albums and followed singers, and
  Playlists your saved playlists. If you signed in before 0.1.4, the
  followed singers appear once the sign-in renews itself, or after you sign
  in again.
* **Plays** whole tracks at the streaming quality chosen in Jellyfesh: it asks QQ Music for
  that file and the ones below it, best first, and plays the first one QQ
  Music grants your account. From version 0.1.4 (Jellyfesh v0.0.10) the
  levels include Hi-Res and Master (臻品母带), where your account may have
  them.
* **Downloads** (version 0.1.4, with Jellyfesh v0.0.10, which first warns
  that downloading from QQ Music may break its terms): the same whole file
  a stream would play, for the download quality chosen in Settings ›
  Downloads (Original is the best file QQ Music grants your account). Only
  songs your account may play in full; nothing is decrypted.
* **Lyrics**: synced lyrics, with QQ Music's translation when it has one;
  from version 0.1.4 the translation is a track of its own, which **Show
  Translations** in Settings › Appearance shows or hides. No romanisation,
  and no word-by-word lyrics (QQ Music encrypts them with an
  app key, which this plugin does not use).
* **Artwork** from QQ Music's picture service, for its own items and,
  matched by title, artist and length, for songs and albums from your other
  sources (the same matching finds lyrics for them).
* **For You** (version 0.1.4): your daily 30 (每日30首), the playlist QQ
  Music makes for you every day.
* **Discover** (version 0.1.2, with Jellyfesh v0.0.7): Recommended Playlists
  and the Charts, and from 0.1.4 New Songs and New Albums, each with See
  All; a chart opens to its current songs.
* **Get Info** (0.1.2) on a song (language, genre, release date, lyricist,
  composer, notes), an album (notes, release date, genre, language, kind,
  company), a playlist (description, listens, tags), a chart
  (introduction, listens, last update), and from 0.1.4 a singer
  (biography, genre, other name, birthday, region).
* **Comments** (0.1.4) on songs, albums and charts: the popular ones first,
  then the latest, read-only. Not on playlists or singers.
* **Radio** (Jellyfesh v0.1.0) mixes in your Liked Songs from it, but asks
  it for no songs like a song: the web endpoints it uses have daily
  recommendations and recommended playlists, nothing for one song.

## Settings

| Setting | Values | What it does |
| --- | --- | --- |
| Sign In with (0.1.5) | WeChat (default), QQ | whose QR code Sign In with QR Code shows |
| Translated Lyrics | on (default), off | QQ Music's translation under each line of the lyrics |

The streaming quality is Jellyfesh's own (Settings › Playback › Streaming,
or the quality menu in the player bar, from v0.0.8). Version 0.1.3 of the
plugin no longer has a quality setting of its own; a quality you had set
there is kept once, as Jellyfesh's.

| Quality | QQ Music is asked for, in this order |
| --- | --- |
| lossless | FLAC, 320 kbit/s MP3, 128 kbit/s MP3, 96 kbit/s AAC |
| high | 320 kbit/s MP3, 128 kbit/s MP3, 96 kbit/s AAC |
| normal | 128 kbit/s MP3, 96 kbit/s AAC |
| low | 96 kbit/s AAC, 128 kbit/s MP3 |

Your account decides what you get: without VIP, QQ Music may give a lower
quality or nothing.

## What plays and what does not

The plugin plays only what your account may play. It never gets around a
paywall, a region lock or DRM, and never plays a preview in place of the
song.

| The song | In Jellyfesh |
| --- | --- |
| Free, or yours to play | plays |
| Needs VIP or a purchase (when QQ Music says so) | not playable, "needs a purchase" |
| QQ Music grants no file for your account | unavailable, possibly regional, with QQ Music's code |
| Only a preview file | not played: Jellyfesh does not play previews |

Downloads follow the same table: a song that does not play is not
downloaded, and Jellyfesh says why.

## What is not verified

* **Tested only against mock services.** The plugin was written and tested
  where y.qq.com, u.y.qq.com, WeChat and QQ could not be reached: every test
  runs against local mocks built from the author's understanding of the web
  player's interface and of WeChat's and QQ's web sign-ins, with invented data.
  Whether QQ Music accepts its signed requests and WeChat and QQ their
  sign-ins today is not known; QQ Music has changed its web request signature
  before.
* **Tencent's private web interfaces may change or forbid this** at any
  time, as may WeChat's and QQ's web sign-ins.
* **No paywall bypass**, as above: a song your account may not play stays
  unplayable.
* **In Jellyfesh Web only through a relay**: QQ Music's, WeChat's and QQ's web
  interfaces do not let a web page on another site call them (CORS).

## When something goes wrong

| Message | What to do |
| --- | --- |
| QQ Music did not accept this WeChat account. … / … this QQ account. … | Sign in with the same account in the QQ Music app once, then start again. If you use the other kind of account, change **Sign In with**. |
| QQ Music has no account for this sign-in yet (code …). … | The same: QQ Music does not know the account yet. |
| QQ Music wants to check something first (code 20276). … | Sign in at y.qq.com in the browser on this device and do what it asks, then try again. |
| This account is signed in to QQ Music on too many devices (code 20279). … | Sign one of them out in the QQ Music app. |
| QQ Music has restricted this account (code …). … / … blocked … | QQ Music's app says why. |
| QQ's sign-in has changed; this plugin cannot read its QR code. / WeChat's sign-in page has changed; … | The plugin needs an update. Use the other kind of account until then, if you have one. |
| Cannot reach QQ: … / Cannot reach WeChat: … | What follows says why: a proxy, the network, or this device's clock. |

## What is stored where

| What | Where |
| --- | --- |
| Your account number and its encrypted form, its session key, what renews the key (WeChat's or QQ's ids for your account among it), and your name | your system's keystore |
| A random 10-digit player id for the stream service | the plugin's small private storage |
| Cookies QQ Music, WeChat or QQ set | the plugin's cookie jar, encrypted on disk |
| The two settings | the plugin's settings |

The web player has no sign-out call: **Sign Out** forgets the session, and
Jellyfesh deletes the keystore entry and the cookies.
