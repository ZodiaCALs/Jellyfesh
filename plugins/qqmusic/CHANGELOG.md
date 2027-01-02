# Changelog: QQ Music plugin

## 0.0.8 (Jellyfesh v0.2.0, 2027-01-02)

* **A blocked network is no longer called a wrong key.** An answer 403 that does
  not come from QQ Music's API itself (a network or a country it does not serve)
  says so, and leaves you signed in; before, Jellyfesh asked for the key again.
* **In your language.** Plugin API 1.8 (the package needs Jellyfesh v0.2.0):
  the steps of the sign-in, what the plugin says when something fails, why a
  song does not play, and the settings are in Japanese, Simplified and
  Traditional Chinese beside English.
* With Jellyfesh v0.2.0 the plugin goes through the proxy your system or
  Jellyfesh's Proxy setting names, as your browser does, and works beside VPN
  programs that answer names with addresses of their own. When a proxy, the
  network or this device's clock is in the way, the message says so.
* Not yet tested against the live service.

## 0.0.7 — 2026-11-20

* With Jellyfesh v0.0.7: plugin API 1.2 (the package needs Jellyfesh
  v0.0.7). **Discover**: Daily 30 (`/discover/daily-mix`), Guess You Like
  (`/discover/radio`), AI Playlists (`/discover/ai-playlists`), the first
  chart's songs and the charts (`/charts`), each with See All. **Details**
  of playlists (`/playlists/detail`: description, cover) and charts
  (`/charts/detail`: description, header picture, listens, last update).
  Pictures load from `y.gtimg.cn` and `qpic.y.qq.com`, as https.

## 0.0.6 — 2026-11-16

* First release, with Jellyfesh v0.0.6 (plugin API 1.1): sign-in with your
  own QQ Music API key (`qmk-…`), search (songs, singers, albums,
  playlists), browse (Daily 30, Guess You Like, AI playlists, charts,
  playlists) and personal recommendations through QQ Music's open API
  (`qqmusic-skills` protocol 0.0.3). Nothing plays in Jellyfesh: the API has
  no audio, and every item opens in QQ Music. Not yet tested against the
  live service.
