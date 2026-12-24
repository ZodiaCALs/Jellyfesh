# Jellyfesh promo films

Three films are made here, each as a web page drawn for a time *t*, rendered
frame by frame in Chromium and encoded by `render.mjs`, with original music
composed for it. None has a voice-over.

| Film | Length | Output |
| --- | --- | --- |
| **v0.1.1 "Refrain"**, the second full release's film | 2:56, 1920 × 1080, 60 fps | `build/jellyfesh-v0.1.1-promo.mp4` and `build/jellyfesh-v0.1.1-poster.jpg` |
| **v0.1.0 "Overture"**, the first full release's film | 2:28.8, 1920 × 1080, 60 fps | `build/jellyfesh-v0.1.0-promo.mp4` and `build/jellyfesh-v0.1.0-poster.jpg` |
| **v0.0.7**, the public beta's film | 1:10, 1920 × 1080, 60 fps | `website/assets/video/jellyfesh-v0.0.7-public-beta.mp4` and `.jpg` |

`build/` is ignored by git: the videos, frames and music are made, never
committed. The website has a copy of each film
([The website's copies](#the-websites-copies)): the newest on the home page,
and all of them on its films page.

| Path | What it is |
| --- | --- |
| `scene-v0.1.1/` | The v0.1.1 film: `index.html`, `stage.js` (the timetable and the 3D space), `ribbons.js` (the ribbons' renderer) and `flow.js` (their poses and colours), `ui.js` (screens new in v0.1.1), `scenes-open.js`, `scenes-listen.js`, `scenes-yours.js`, `scenes-find.js`, `scenes-keep.js`, `scenes-night.js`, `scenes-pro.js`, `scenes-end.js` (the scenes, in the film's order), `main.js` (the frame), `refrain.css` and `assets/fluid.json` (the Fluid backdrop's colours). It also loads the v0.1.0 film's `kit.js` and `overture.css` |
| `scene-v0.1.0/` | The v0.1.0 film: `index.html`, `kit.js` (motion, the app's components, the stage), `scenes-listen.js`, `scenes-sources.js`, `scenes-look.js`, `scenes-end.js` (the scenes, in the film's order), `main.js` (the frame) and `overture.css` |
| `scene/index.html`, `scene/scene.css`, `scene/scene.js` | The v0.0.7 film. The later films reuse `scene.css` for the fonts, the tokens and the app's components |
| `scene/content.js` | The invented sample content of all the films: albums, songs, lyric lines, comments, accounts, servers, playlists |
| `assets/covers/` | Abstract gradient covers for the invented albums |
| `assets/themes/`, `assets/backdrops/` | The theme colours and Now Playing backdrops Jellyfesh's core makes from those covers |
| `assets/qr/quick-connect.json` | The QR code on the sign-in sheet: an invented Quick Connect page (`http://192.0.2.10:8096/…`, an address kept for documentation that no server uses), drawn as `core/jf-web/src/qr.rs` draws it, with the qrcode crate the core uses |
| `tools/make_assets.py` | Makes the covers, and the themes and backdrops with `jf theme`; `--only` makes just the albums named |
| `tools/play_button.py` | Makes the main README's picture of a film, its poster with a play button |
| `music/make_music_v0.1.1.py`, `music/samples_v0.1.1.json` | Play the v0.1.1 film's music with recordings of single notes, and the list of those recordings |
| `music/make_music_v0.1.0.py`, `music/make_music.py` | Synthesise the two older films' music (numpy only) |
| `render.mjs` | Renders every frame in Chromium and encodes the video with ffmpeg |
| `fonts/` | Inter (the stand-in for the apps' system font), Open Sans (the v0.1.1 film's own type), the faces the Customize scenes switch between and the languages' names, with their licences |
| `CREDITS.md` | Fonts and licences, and what is original |

## The v0.1.1 film

Microsoft-style, without anything of Microsoft's: soft light, five satin
ribbons that flow from scene to scene, the screens as panes in the same
space, and short, friendly sentences. Five is the motif: the music's five
notes, the five ribbons, the five apps, the five lines of a staff, and at the
end the five tentacles of the app's icon.

The music is a waltz, 90 BPM in 3/4, so a bar is exactly 2 s, after half a
second of silence. Every scene starts on a bar (`K.SCENES` in
`scene-v0.1.1/stage.js`), and each part of the music (`SECTIONS` in
`music/make_music_v0.1.1.py`) starts with a scene; `K.at(bar, beat)` gives a
beat's time.

The ribbons (`ribbons.js`) are drawn with WebGL 2 in the page, in the same
perspective as the screens, with soft shadows, light through the cloth and
depth of field. Chromium draws them in software (`--use-angle=swiftshader`),
so no graphics card is needed, and nothing in them is random: a time always
gives the same picture.

### Beats

| Time | Bars | Beat |
| --- | --- | --- |
| 0:00 | 0–5 | A ribbon for each of the five notes; "Every song has a part you come back to."; Jellyfesh, Refrain · Version 0.1.1 |
| 0:12.5 | 6–17 | **Now Playing** (new): "Crisp, clear lyrics."; Show Translations; "Every name is a link." to the artist and the album; Vinyl (Pro), the artwork leaving the window as a record |
| 0:36.5 | 18–20 | **Any font on your device** (new, Pro), for the whole app, lyrics included |
| 0:42.5 | 21–23 | **Six kinds of glass** (new, Pro): Standard, Clear, Frosted, Smoked, Milky, Deep |
| 0:48.5 | 24–26 | **Fluid** (new, Pro): the cover's colours drifting behind Now Playing, and Fluid Motion |
| 0:54.5 | 27–29 | **Try a look on the whole app** (new): accent colour, corners, typeface; "Trying a new look." with Undo and Keep |
| 1:00.5 | 30–34 | **Radio** (new: it reaches further): songs like your liked songs on five orbits, and Explore from Familiar to Adventurous; "Free, in all five apps." |
| 1:10.5 | 35–37 | For You and Discover, with **Refresh** (new) on every page |
| 1:16.5 | 38–39 | **Shuffle for a whole list** (new), up to 5,000 songs |
| 1:20.5 | 40–42 | "All your music, together.": folders, servers and services, one search, several accounts |
| 1:26.5 | 43–45 | "Sign in your way.": a QR code, an API key, unofficial plugins once they're allowed |
| 1:32.5 | 46–53 | **The Download sheet** (new): the folder, the quality, what to include; the files it leaves; the Downloads page, played offline |
| 1:48.5 | 54–57 | Night. The top ribbon as the equalizer's curve, then Gapless, Crossfade, Volume Levelling, Output devices and True quality |
| 1:56.5 | 58–61 | "Lyrics that stay with you.": the player bar, Desktop Lyrics, the mini player |
| 2:04.5 | 62–64 | AI Lyrics (Pro): Create Synced Lyrics, "Recognising…", "Timing Words…", the lyrics it made |
| 2:10.5 | 65–67 | AI Sorting (Pro): the covers of a playlist moving to the ribbon of their language, then of their mood; a playlist for each group |
| 2:16.5 | 68–69 | One code unlocks Jellyfesh Pro; everything else is free |
| 2:20.5 | 70–73 | One Jellyfesh, five apps; the **welcome guide**, **the folder you choose** (both new) and four languages |
| 2:28.5 | 74–79 | "And so much more.": 57 features as notes on a staff of five ribbons |
| 2:40.5 | 80–87 | "Come back to your music.": the five notes again, one tentacle each, the bell, and the icon on the last chord (2:50.5); the end card; fade to white at 2:56 |

### Coverage

Every user-facing feature of v0.1.1 with its hotfix of 2026-12-22 (the
README, the website, `docs/releases/`, the CHANGELOG and `docs/ui.md`) and
when it is on screen. The notes on the staff slide; their times are while the
whole label is in the frame, 1.4 s at least (`K.scoreTiming` holds the
numbers).

| Feature | Where | Time |
| --- | --- | --- |
| Crisp lyrics, no blur or glow, word by word | Now Playing | 0:12.9–0:24.5 |
| Show Translations | Now Playing | 0:19.8–0:24.5 |
| Artist and album names that open their pages | Now Playing | 0:25.0–0:28.5 |
| Vinyl (Pro) | Now Playing | 0:29.2–0:36.5 |
| Any font on the device for the whole app, lyrics included; Fonts on This Device, Search Fonts (Pro) | Fonts | 0:36.5–0:42.5 |
| Glass Style: Standard, Clear, Frosted, Smoked, Milky, Deep (Pro) | Glass | 0:42.5–0:48.5 |
| The Fluid backdrop, with Fluid Motion (Calm, Flowing, Lively) (Pro) | Fluid | 0:48.5–0:54.5 |
| Trying a look on the whole app, with Undo and Keep; Pro looks to try without Pro | Try a look | 0:54.5–1:00.5 |
| Radio from your liked songs, "Playing from Radio" | Radio | 1:00.5–1:05.4 |
| Explore: Familiar, Balanced, Adventurous | Radio | 1:05.4–1:10.5 |
| Radio is free, in all five apps | Radio | 1:06.5–1:10.5 |
| For You (Because You Played) and Discover | Fresh picks | 1:10.5–1:16.5 |
| Refresh on every page | Fresh picks | 1:13.2–1:16.5 |
| Shuffle for a source's whole album, playlist or liked songs; "Loading Songs…" with Cancel | Shuffle | 1:16.5–1:20.5 |
| Your folders; Jellyfin, Navidrome and Subsonic servers; QQ Music, NetEase Cloud Music and Spotify | Sources | 1:20.5–1:23.4 |
| Search with a tab for each source, Show More | Sources | 1:23.2–1:26.5 |
| Several accounts per source, Add Account… | Sources | 1:25.1–1:26.5 |
| Sign in with a QR code (Jellyfin's Quick Connect) | Sign in | 1:26.5–1:32.5 |
| API keys for Navidrome and OpenSubsonic servers, or a password | Sign in | 1:26.9–1:32.5 |
| The unofficial plugins, off until Allow Unofficial Plugins | Sign in | 1:27.2–1:32.5 |
| The Download sheet: Folder with Change…, Quality, What to Include, Use These Settings Next Time | Downloads | 1:32.5–1:40.5 |
| The tags written, Add Missing Tags | Downloads | 1:36.9–1:44.5 |
| .lrc files and cover images beside the songs | Downloads | 1:37.6–1:44.5 |
| File Names built from parts, with a preview | Downloads | 1:40.7–1:44.5 |
| The Downloads page, the Downloaded mark, offline playback | Downloads | 1:44.5–1:48.5 |
| Downloads that resume, retry and wait | Downloads | 1:45.8–1:48.5 |
| The ten-band equalizer, with presets, a preamp and a limiter | Sound | 1:48.5–1:52.5 |
| Gapless playback | Sound | 1:52.6–1:56.5 |
| Crossfade with Album Continuity | Sound | 1:52.7–1:56.5 |
| Volume Levelling (ReplayGain), by track or by album | Sound | 1:52.9–1:56.5 |
| Output devices switched while playing | Sound | 1:53.0–1:56.5 |
| The quality badge, up to Hi-Res Lossless | Sound | 1:53.1–1:56.5 |
| Lyrics in the player bar | Lyrics | 1:56.7–2:04.5 |
| Desktop Lyrics, with Lock | Lyrics | 1:58.6–2:04.5 |
| The mini player, with its line of lyrics | Lyrics | 2:00.5–2:04.5 |
| AI Lyrics: Create Synced Lyrics, its stages, word-timed lyrics, the credit line (Pro) | AI Lyrics | 2:04.5–2:10.5 |
| AI Lyrics on the device, or online with your own key | AI Lyrics | 2:06.6–2:10.5 |
| AI Sorting, here by language, then by mood (Pro) | AI Sorting | 2:10.5–2:16.5 |
| A playlist for each group | AI Sorting | 2:14.6–2:16.5 |
| Pro unlocked with a code: AI Lyrics, AI Sorting and Customize | Pro | 2:16.5–2:20.5 |
| Everything else is free | Pro | 2:19.2–2:20.5 |
| Five apps: the web, Windows, macOS, Linux and Android | Five apps | 2:20.6–2:24.5 |
| The welcome guide | At home | 2:24.5–2:28.5 |
| Installers that ask where: the macOS package, Windows Setup, the Linux tarball | At home | 2:25.4–2:28.5 |
| Four languages | At home | 2:26.5–2:28.5 |
| Resume where you left off | Staff | 2:29.1–2:30.5 |
| Keyboard shortcuts | Staff | 2:29.1–2:30.7 |
| A heart on every row | Staff | 2:29.1–2:30.9 |
| Watch Folders | Staff | 2:29.1–2:31.1 |
| Fast search | Staff | 2:29.1–2:31.3 |
| Pages in 180 ms | Staff | 2:29.1–2:31.6 |
| Play Next, Play Last | Staff | 2:29.1–2:31.8 |
| LRC, TTML and WebVTT | Staff | 2:29.1–2:32.0 |
| Comments | Staff | 2:29.1–2:32.2 |
| Media keys | Staff | 2:29.1–2:32.4 |
| Recently and Most Played | Staff | 2:29.1–2:32.7 |
| Light and dark | Staff | 2:29.1–2:32.9 |
| Romanization | Staff | 2:29.1–2:33.1 |
| Play and Shuffle for a source's likes | Staff | 2:29.1–2:33.3 |
| Import and export playlists | Staff | 2:29.1–2:33.5 |
| Right-click menus | Staff | 2:29.1–2:33.8 |
| Opus and AAC | Staff | 2:29.1–2:34.0 |
| Colour from the cover | Staff | 2:29.3–2:34.2 |
| Tap a line to go there | Staff | 2:29.5–2:34.4 |
| Sandboxed plugins | Staff | 2:29.6–2:34.6 |
| A quicker start on Windows | Staff | 2:30.2–2:34.8 |
| Get Info | Staff | 2:29.7–2:35.1 |
| Playlists in your own order | Staff | 2:30.6–2:35.3 |
| Accent colour | Staff | 2:30.3–2:35.5 |
| Save as Playlist… | Staff | 2:30.6–2:35.7 |
| AI Lyrics as songs start (Pro) | Staff | 2:31.3–2:35.9 |
| Open Files… | Staff | 2:30.9–2:36.2 |
| Lyrics size and alignment | Staff | 2:31.6–2:36.4 |
| Sign-ins in your keychain | Staff | 2:31.8–2:36.6 |
| Open in the service | Staff | 2:31.8–2:36.8 |
| Reduce Motion and Transparency | Staff | 2:32.6–2:37.0 |
| Blurred Cover and Misty | Staff | 2:32.5–2:37.3 |
| Phone-size layouts | Staff | 2:32.5–2:37.5 |
| Corners, aurora and density (Pro) | Staff | 2:33.2–2:37.7 |
| Light on your computer | Staff | 2:33.1–2:37.9 |
| Check for Updates | Staff | 2:33.1–2:38.1 |
| Your sources' likes | Staff | 2:33.3–2:38.3 |
| Master and Hi-Res where offered | Staff | 2:34.1–2:38.6 |
| Solid or Frosted panels | Staff | 2:33.9–2:38.8 |
| A web relay of your own | Staff | 2:34.2–2:39.0 |
| Plugins from a file | Staff | 2:34.2–2:39.2 |
| Timing for plain lyrics (Pro) | Staff | 2:34.7–2:39.4 |
| Player bar styles (Pro) | Staff | 2:34.8–2:39.7 |
| App icons | Staff | 2:34.5–2:39.9 |
| Songs kept out of AI | Staff | 2:35.1–2:40.1 |
| Lyrics weight and highlight (Pro) | Staff | 2:35.8–2:40.1 |
| Now Playing layouts (Pro) | Staff | 2:35.8–2:40.1 |
| Streaming quality, Auto to Low | Staff | 2:36.2–2:40.1 |
| Community plugin updates | Staff | 2:36.3–2:40.1 |
| Expiry dates for codes | Staff | 2:36.3–2:40.1 |
| Device limits, with the Pro server | Staff | 2:36.9–2:40.1 |
| What each source gives | Staff | 2:36.8–2:40.1 |
| Security updates | Staff | 2:36.8–2:40.1 |
| An installation guide | Staff | 2:37.1–2:40.1 |
| Local Network on Android 17 | Staff | 2:37.7–2:40.1 |
| Kept as each service allows | Staff | 2:37.8–2:40.1 |
| The same details in every app | Staff | 2:38.1–2:40.1 |

Left out on purpose: Apple Music on macOS (the builds don't have it, and its
name is Apple's), `jf` (not among the downloads), the store builds (not
submitted), Pro Preview (not in full releases), the owner's code controller
and the Pro server's setup (not for users). Fixes are named in the release
notes; the film shows only what they leave you with. Prices are never shown.

### The music

"Refrain" was composed for this film: a slow waltz in D flat major. The form
follows the name. Everything grows from five notes, F A♭ E♭ D♭ C, played
alone at the piano as each ribbon comes in; the refrain made from them
returns in the violins, in a night version in B flat minor with one cello
line, and for everyone; a flute melody between climbs by minor thirds back
home; and the last bars are the five notes again, alone.

The notes are written out in `music/make_music_v0.1.1.py`. They are played
with recordings of single notes (piano, strings, harp, flute, clarinet, horn,
vibraphone, bells) from two public-domain libraries,
[VSCO 2 Community Edition](https://github.com/sgossner/VSCO-2-CE) and
[VCSL](https://github.com/sgossner/VCSL), both CC0 1.0.
`music/samples_v0.1.1.json` names each file with its commit, SHA-256 and
measured pitch; the script fetches the missing ones (408 files, about 1.1 GB)
into `build/instruments/` and refuses a file that doesn't match. The hall is
shaped noise, made there. The mix is −16 LUFS.

## The v0.1.0 film

Apple-style, without anything of Apple's: plain black or soft white stages,
very large tight type, one idea a beat, screens floating and drifting with
soft shadows, and cuts on the music's bars. The music is 100 BPM in F major,
so a bar is 2.4 s; every scene starts on a bar (`K.SCENES` in
`scene-v0.1.0/kit.js`, the same table as `SECTIONS` in
`music/make_music_v0.1.0.py`).

### Beats

| Time | Bars | Beat |
| --- | --- | --- |
| 0:00 | 0–2 | Cold open: "Your library. Your servers. Your services.", the Jellyfesh lettering drawing itself, "v0.1.0 Overture · The first full release." |
| 0:07.2 | 3–7 | **Radio** (new): Favourites › Radio, the queue filling a few at a time with "Playing from Radio" and Stop Radio, a liked song among them, For You's Radio card, "Free. In all five apps." |
| 0:19.2 | 8–10 | For You (the Radio card, Because You Played shelves), then Discover on a Navidrome server |
| 0:26.4 | 11–14 | AI Lyrics (Pro): No Lyrics, Create Synced Lyrics, "Recognising… 42%", "Timing Words…", the lyrics filling word by word, "Made by AI Lyrics · Whisper Base on this device", on the device or online with your own key |
| 0:36.0 | 15–17 | The lyrics bar, close up, then Desktop Lyrics over a dusk desktop, with Lock and Close |
| 0:43.2 | 18–19 | Sound quality: the badge, the quality menu, Get Info's Audio |
| 0:48.0 | 20–22 | Sources: Add a Source, search by source, several accounts |
| 0:55.2 | 23–25 | **Sign in from your phone** (new): Jellyfin's Quick Connect code with its QR code; "Scan. Sign in. Approve." |
| 1:02.4 | 26–27 | **API keys for Navidrome** (new), and a refused key that says why |
| 1:07.2 | 28–30 | **Unofficial plugins** (new): Allow Unofficial Plugins, its one warning, both plugins on |
| 1:14.4 | 31–35 | **Downloads, your way** (new): File Names part by part, Tags, Lyrics and Cover Files and the files they save, Settings › Downloads in Jellyfesh Web |
| 1:26.4 | 36–38 | **Faster** (new): pages, sources, search, Discover, covers, with how the tests measured them |
| 1:33.6 | 39–41 | Customize (Pro): corners, glass, aurora, typeface, lyrics glow and colour, the three Now Playing layouts |
| 1:40.8 | 42–43 | **Rounder, everywhere** (new): the corners each app gained |
| 1:45.6 | 44–45 | **Now Playing on the Mac** (new): back in its window as it narrows, the mini player button, the heart, Get Info |
| 1:50.4 | 46–47 | One Jellyfesh, five apps |
| 1:55.2 | 48–50 | AI Sorting (Pro): by language, then mood; a playlist for each group |
| 2:02.4 | 51–53 | **Jellyfesh Pro, unlocked with a code** (new): AI Lyrics, AI Sorting, Customize; Enter Code…, "Jellyfesh Pro is on."; everything else is free |
| 2:09.6 | 54–58 | "And so much more.": a wall of 61 features in seven sliding rows |
| 2:21.6 | 59–61 | End card: the icon, Jellyfesh, v0.1.0 Overture, the website, the disclaimer; fade to black at 2:28.8 |

### Coverage

Every user-facing feature of v0.1.0 (the README, the website,
`docs/releases/`, the CHANGELOG and `docs/ui.md`) and when it is on screen.
Wall tiles slide; their times are while the whole tile is in the frame, at
least 1.5 s each (`K.wallTiming` holds the numbers).

| Feature | Where | Time |
| --- | --- | --- |
| Radio from your liked songs (Favourites › Radio) | Radio | 0:09.4–0:15.4 |
| Radio: "Playing from Radio", Stop Radio, songs a few at a time | Radio | 0:11.1–0:16.6 |
| Radio: from your library and your sources; a liked song now and then, never one just heard | Radio | 0:12.4–0:15.6 |
| Radio card on For You (Start Radio, then Stop Radio) | Radio, For You | 0:15.7–0:16.6, 0:20.0–0:21.6 |
| Radio is free, in all five apps | Radio | 0:16.8–0:19.2 |
| For You (sources' picks, Because You Played) | For You | 0:19.2–0:21.6 |
| Discover on every source (shelves, charts, See All, Browse) | Discover | 0:21.6–0:26.4 |
| AI Lyrics: Create Synced Lyrics, the job's stages, word-timed lyrics, the credit line | AI Lyrics | 0:28.5–0:33.9 |
| AI Lyrics on the device or online with your own key; timing for plain lyrics | AI Lyrics | 0:34.0–0:36.0 |
| Word-by-word lyrics in Now Playing | AI Lyrics, Customize | 0:31.2–0:36.0, 1:38.3–1:40.8 |
| The lyrics bar | Lyrics | 0:36.8–0:38.4 |
| Desktop Lyrics, with Lock (clicks pass through) and Close | Lyrics | 0:38.8–0:43.2 |
| Quality badge and streaming quality menu (Auto … Low; Master and Hi-Res where offered) | Sound | 0:43.5–0:45.6 |
| Get Info with the sound's real quality | Sound | 0:45.6–0:48.0 |
| Jellyfin, Navidrome and Subsonic servers; QQ Music, NetEase Cloud Music and Spotify plugins (Add a Source) | Sources | 0:48.3–0:50.4 |
| Search by source: All, Library, a tab for each source, Show More | Sources | 0:50.4–0:52.8 |
| Several accounts per source (Accounts, Add Account…, Sign Out) | Sources | 0:52.8–0:55.2 |
| Sign In with QR Code beside Jellyfin's Quick Connect code | QR | 0:57.2–1:02.4 |
| Enter API Key for Navidrome and OpenSubsonic servers; Sign In with a password beside it | API keys | 1:02.6–1:04.8 |
| A refused API key says why | API keys | 1:04.8–1:07.2 |
| The unofficial NetEase Cloud Music and QQ Music plugins, off until allowed | Unofficial | 1:09.2–1:14.4 |
| Allow Unofficial Plugins and its one warning | Unofficial | 1:10.0–1:12.0 |
| Downloads: File Names name picker (parts, Add buttons, preview, issues, Move Left/Right/Remove, Edit as Text) | Downloads | 1:16.8–1:19.2 |
| Downloads: the tags written, Add Missing Tags | Downloads | 1:19.2–1:21.6 |
| Downloads: Save .lrc Files, Save Cover Image, and the files beside each song | Downloads | 1:21.6–1:24.0 |
| Jellyfesh Web's Settings › Downloads, Choose Folder… | Downloads | 1:24.0–1:26.4 |
| Faster library pages, sources after a start, search and Discover; covers that hold nothing up | Faster | 1:28.8–1:33.6 |
| Customize: corners, glass, aurora, typeface, density, lyrics glow and colour, Now Playing layouts, mini-player styles | Customize | 1:35.3–1:40.8 |
| Rounded corners in every app | Corners | 1:41.2–1:45.6 |
| The Mac's Now Playing in its window; its mini player button, the heart, Get Info in Info | Mac | 1:45.8–1:50.4 |
| Five apps (macOS, Windows, Linux, Android, the web), one layout over one core | Platforms | 1:51.0–1:55.2 |
| AI Sorting: Group By, Sorting…, the groups, Sort Playlist, Make a Playlist for Each Group | AI Sorting | 1:57.2–2:02.4 |
| Jellyfesh Pro: AI Lyrics, AI Sorting, Customize | Pro | 2:02.4–2:04.8 |
| Pro unlocked with a code in Settings › Extensions › Jellyfesh Pro (Enter Code…, Checking…, the status line, Remove Code…) | Pro | 2:04.8–2:09.6 |
| Everything else free: Radio, downloads, QR sign-in | Pro | 2:07.3–2:09.6 |
| Gapless playback | Wall | 2:11.3–2:12.8 |
| Crossfade with Album Continuity | Wall | 2:11.3–2:14.2 |
| ReplayGain (Volume Levelling) | Wall | 2:11.3–2:15.6 |
| Ten-band equalizer with presets, preamp and limiter | Wall | 2:12.3–2:17.0 |
| Output devices switched while playing | Wall | 2:13.9–2:18.4 |
| Opus and AAC, gapless | Wall | 2:15.3–2:20.0 |
| Resume Playback | Wall | 2:16.7–2:21.2 |
| Mini player, on top or picture-in-picture | Wall | 2:18.1–2:21.2 |
| Media keys and the system's media controls | Wall | 2:19.5–2:21.2 |
| Keyboard shortcuts, the same on desktops and the web | Wall | 2:19.5–2:21.2 |
| A library of your own folders | Wall | 2:18.1–2:21.2 |
| Watch Folders | Wall | 2:16.7–2:21.2 |
| Fast search, short Chinese and Japanese queries too | Wall | 2:15.3–2:20.0 |
| Recently Played and Most Played | Wall | 2:13.9–2:18.4 |
| The heart on every row and in the player bar | Wall | 2:12.3–2:17.0 |
| Right-click and long-press menus | Wall | 2:11.3–2:15.6 |
| Go to Album and Go to Artist from any song | Wall | 2:11.3–2:14.2 |
| CSV and M3U8 playlist import and export | Wall | 2:11.3–2:12.8 |
| Open Files… | Wall | 2:11.3–2:12.8 |
| The phone layout's tabs | Wall | 2:11.3–2:14.2 |
| LRC, enhanced LRC, TTML and WebVTT lyrics | Wall | 2:11.3–2:15.6 |
| Translations and romanization | Wall | 2:12.3–2:17.0 |
| Tap a lyric line to go there | Wall | 2:13.9–2:18.4 |
| Lyrics size and alignment | Wall | 2:15.3–2:20.0 |
| AI Lyrics' Create Automatically | Wall | 2:16.7–2:21.2 |
| Three Now Playing backdrops (Artwork, Blurred Cover, Misty) | Wall | 2:18.1–2:21.2 |
| Colour from the cover (Luminous) | Wall | 2:19.5–2:21.2 |
| Light and dark | Wall | 2:19.5–2:21.2 |
| Accent colour | Wall | 2:18.1–2:21.2 |
| Panel Material (Solid or Frosted) | Wall | 2:16.7–2:21.2 |
| Reduce Motion and Transparency | Wall | 2:15.3–2:20.0 |
| App icons | Wall | 2:13.9–2:18.4 |
| Misty 1.2 | Wall | 2:12.3–2:17.0 |
| Four languages | Wall | 2:11.3–2:15.6 |
| Linux at phone size | Wall | 2:11.3–2:14.2 |
| Light and quick: nothing drawn while nothing moves | Wall | 2:11.3–2:12.8 |
| Jellyfesh Web with your own folders | Wall | 2:11.3–2:12.8 |
| A relay of your own for Jellyfesh Web | Wall | 2:11.3–2:14.2 |
| Check for Updates (full releases only) | Wall | 2:11.3–2:15.6 |
| Local Network access on Android 17 | Wall | 2:12.3–2:17.0 |
| Spotify as a remote (Premium, beta) | Wall | 2:13.9–2:18.4 |
| QQ Music: charts and daily picks, songs open in QQ Music (beta) | Wall | 2:15.3–2:20.0 |
| NetEase Cloud Music: your playlists, streamed (beta) | Wall | 2:16.7–2:21.2 |
| Comments | Wall | 2:18.1–2:21.2 |
| Artist and album pages for a source's songs | Wall | 2:19.5–2:21.2 |
| Your sources' likes and playlists beside your own, offline too | Wall | 2:19.4–2:21.2 |
| Save as Playlist… | Wall | 2:17.7–2:21.2 |
| Open in {Service} | Wall | 2:16.0–2:21.2 |
| What {Service} Gives Jellyfesh | Wall | 2:14.3–2:20.0 |
| Install from File… | Wall | 2:12.4–2:18.1 |
| The Downloads page | Wall | 2:11.3–2:16.4 |
| Downloads that resume, retry and wait | Wall | 2:11.3–2:14.7 |
| Download quality | Wall | 2:11.3–2:12.9 |
| Downloads from the unofficial plugins | Wall | 2:11.3–2:12.9 |
| Offline playback and the Downloaded mark | Wall | 2:11.3–2:14.7 |
| Community plugin update notices | Wall | 2:11.3–2:16.4 |
| Sandboxed plugins | Wall | 2:12.4–2:18.1 |
| Sign-ins in the system keychain | Wall | 2:14.3–2:20.0 |
| No account, analytics or tracking | Wall | 2:16.0–2:21.2 |
| Not Sorted: songs a service keeps out of AI | Wall | 2:17.7–2:21.2 |
| Nothing kept where a service's terms ask | Wall | 2:19.4–2:21.2 |

Left out on purpose: Apple Music on macOS (v0.1.0's builds don't have it,
and its name is Apple's), `jf` (not among v0.1.0's downloads), the store
builds (not submitted), Pro Preview (not in full releases) and the owner's
code controller (not for users). Store purchases of Pro and prices are never
shown.

## The v0.0.7 film

The music is 96 BPM, so a bar is 2.5 s; every cut lands on a bar.

| Time | Beat |
| --- | --- |
| 0:00 | Cold open: the aurora, "Your music. Beautifully.", the Jellyfesh lettering |
| 0:07.5 | AI Lyrics: Create Synced Lyrics, "Recognising… 42%", "Timing Words…", the lyrics filling word by word, "Made by AI Lyrics · Whisper Base on this device", the two modes |
| 0:20 | The lyrics bar in the player bar, then Desktop Lyrics |
| 0:27.5 | Customize: corners, glass, aurora, typeface, lyrics glow and colour, the three Now Playing layouts |
| 0:40 | Discover (For You, Charts, Recently Added), Get Info (Hi-Res Lossless, FLAC · 24-bit · 96 kHz), Comments |
| 0:50 | One app, five platforms |
| 0:57.5 | Jellyfesh Pro: AI Lyrics and Customize, free during the public beta |
| 1:02.5 | End card: Jellyfesh · Public Beta v0.0.7, the website, the disclaimer |

## Rendering

Needs Node 18 or later with Playwright and its Chromium (`npm i playwright`
and `npx playwright install chromium`; a global installation is found too,
or set `PLAYWRIGHT_MODULE` to its folder), ffmpeg with libx264 (and, for the
smoothest gradients in the v0.1.1 film, zimg's `zscale` filter, which most
builds have), and Python 3 with numpy, with scipy and soundfile too for the
v0.1.1 film's music (and Pillow for the covers).

```bash
# Optional: only when covers or their colours should change.
cargo build -p jf-cli                       # jf, for the core's theme colours
python3 marketing/promo/tools/make_assets.py --only tin-roof,paper-moons

# The music (render.mjs also makes it when it is missing from build/).
python3 marketing/promo/music/make_music_v0.1.1.py marketing/promo/build/music-v0.1.1.wav

# The v0.1.1 film and its poster, into marketing/promo/build/.
node marketing/promo/render.mjs --workers 4

# The v0.1.0 film, into the same folder.
node marketing/promo/render.mjs --scene v0.1.0

# The v0.0.7 film, as it was made, into website/assets/video/.
node marketing/promo/render.mjs --scene v0.0.7
```

`render.mjs` serves the repository on a local port (the scenes use the
website's brand files), renders the frames with several pages at once, each
in a browser of its own, keeps them as JPEG in `build/frames-<film>` (about
6 GB for the v0.1.1 film), copies one as the poster, encodes them with x264 in
two passes at a fixed bitrate, deletes them, and adds the music (AAC 192 kb/s)
with `+faststart`. On four cores with `--workers 4`, the v0.1.1 film takes
about 24 minutes.

The v0.1.1 film is mostly soft gradients, which x264 turns into blocks at 2.5
Mb/s. So it has settings of its own (`dither` and `x264` in `FILMS`): its
levels are converted exactly and dithered, dark places and colour get more of
the bits, block edges are smoothed more, and x264 adds little texture. Over
ten seconds from across the film, at the same bitrate, the errors the eye sees
as contours fell by a quarter in brightness and by almost half in colour.

Options:

| Option | Does |
| --- | --- |
| `--scene v0.1.0` | The film to make: `v0.1.1` (the default), `v0.1.0` or `v0.0.7` |
| `--out FILE`, `--poster FILE` | Where the video and its poster go (by default as in the table at the top; with `--out`, the poster goes beside it) |
| `--fps 30` | Another frame rate (default 60) |
| `--from 7.2 --to 19.2` | Renders only that part, without music, to `build/part.mp4` |
| `--stills 2.6,12.6,44.8` | Saves PNG stills of those times to `build/stills/` (`--dir DIR` puts them elsewhere) |
| `--build DIR` | Puts frames and intermediate files somewhere else |
| `--workers N` | Pages rendering at once (default 3) |
| `--recycle N` | Frames a page draws before it is replaced (default 120). Headless Chromium holds on to memory for every frame whose transforms change scale, so long renders run out of memory without this |
| `--kbps N` | Video bitrate (default 2480 for v0.1.1 and 2850 for v0.1.0, which keep them under 60 MB, and 2550 for v0.0.7, under 25 MB) |
| `--keep-frames` | Keeps the frames after the encode |
| `--resume` | Keeps the frames already in `build/frames-<film>` and renders only the missing ones: after a render that was stopped, or, with `--keep-frames`, after deleting the frames of a scene that changed |
| `--poster-at S` | The time the poster is taken from (default 11.6 for v0.1.1 and 5.9 for v0.1.0, the name with the release under it; 6.3 for v0.0.7) |

A page loads the scene files again each time it is replaced, so leave them
alone while a render runs. The new page starts in the middle of a scene, so
what a scene draws at a time must not depend on what it drew before; a size
measured while its box was still hidden is the usual mistake. To look at a
moment while editing, open a film's `index.html` through any local web server
at the repository root, then call `await buildAll()` and `renderAt(12.6)` in
the browser console.

### The website's copies

`website/assets/video/` has every film with its poster. The home page and the
main README show the newest; `website/films.html` has them all, each under its
version (`films.html#v0.1.0`), and says of the v0.0.7 film that Pro is no
longer free, as it was during the beta. A page loads a film only when someone
plays it.

| File | What it is |
| --- | --- |
| `jellyfesh-v0.1.1-refrain.mp4` | A smaller encode of the same frames (about 40 MB instead of 59), still 1080p at 60 frames a second, at 1.6 Mb/s with the film's own settings and the same music: 40.5 dB from the rendered frames in the median (PSNR; the full film is at 41.5 dB), and almost as smooth in its gradients |
| `jellyfesh-v0.1.0-overture.mp4` | A smaller encode of the render (about 32 MB instead of 57), still 1080p at 60 frames a second, at 1.6 Mb/s with x264's animation tuning, which keeps the type and the cards' edges clean (SSIM 0.982 against the render over the busiest stretch, the sliding wall of features), and the music at AAC 128 kb/s |
| `jellyfesh-v0.0.7-public-beta.mp4` | The film as `render.mjs` made it (24 MB) |
| `jellyfesh-v0.1.1-refrain-play.jpg` | The main README's picture |

```bash
# v0.1.1: encoded again from the frames of a render made with --keep-frames.
node marketing/promo/render.mjs --resume --keep-frames --kbps 1600 \
  --out website/assets/video/jellyfesh-v0.1.1-refrain.mp4 \
  --poster website/assets/video/jellyfesh-v0.1.1-refrain.jpg
python3 marketing/promo/tools/play_button.py website/assets/video/jellyfesh-v0.1.1-refrain.jpg \
  website/assets/video/jellyfesh-v0.1.1-refrain-play.jpg

# v0.1.0: encoded again from the finished film.
in=marketing/promo/build/jellyfesh-v0.1.0-promo.mp4
out=website/assets/video/jellyfesh-v0.1.0-overture.mp4
x264=(-c:v libx264 -preset slow -tune animation -pix_fmt yuv420p -profile:v high -level 4.2 -g 120
      -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv
      -b:v 1600k -maxrate 3840k -bufsize 6400k -passlogfile build/web)
ffmpeg -y -i "$in" "${x264[@]}" -pass 1 -an -f null /dev/null
ffmpeg -y -i "$in" "${x264[@]}" -pass 2 -c:a aac -b:a 128k -ar 48000 -ac 2 -movflags +faststart "$out"
```

A new film goes to the top of `films.html` and into the home page's film
section, and the one it replaces there joins Earlier films.
`tools/release/test_site.py` checks that every film in `website/assets/video/`
is on the films page, with its poster and its real size.

## Rules the films keep

* **Simulated, and says so.** Every screen is a recreation of Jellyfesh's
  real design (the Luminous tokens of `design/tokens.json`, the web app's
  components in `platforms/web/src` and the core's colours for each cover),
  never a capture, and the label "Simulated screens · Sample content" stays
  on screen while screens are shown. The end cards say "Screens are
  simulated with sample songs and artwork. Features as of v0.1.1 (v0.1.0
  and public beta v0.0.7 in the older films); some vary by platform and
  device."
* **Invented content.** Every artist, album, song, lyric line, comment,
  account, playlist and server is made up (`scene/content.js`); the covers
  are abstract gradients; the servers' addresses are in 192.0.2.0/24, kept
  for documentation; the Pro code typed in is not a code.
* **Only what the release does.** Each film follows its release's notes in
  `docs/releases/` and `docs/ui.md` as it was then. In the v0.1.0 and v0.1.1
  films, Pro (AI Lyrics, AI Sorting, Customize) is unlocked with a code
  entered in Settings › Extensions › Jellyfesh Pro, never with a price;
  Radio, downloads and QR sign-in are free; on-device AI Lyrics is not
  claimed for Jellyfesh Web or Windows on Arm; QQ Music has no QR sign-in
  and no Radio, and Spotify stays out of Radio and AI; the unofficial
  plugins are off until Allow Unofficial Plugins; and the speed figures are
  the release notes' own, from its tests.
* **No one else's marks.** No company or service logos (every service gets
  the same plain glyph), no device frames and no system window controls:
  platforms and services are named in words, over plain rounded windows,
  and the typefaces are open-licensed.
* **Original music**, composed for each film, with no loops, phrases or
  recordings of anyone's performance. The two older films' is synthesised
  from sine waves and noise; the v0.1.1 film's is played with recordings of
  single notes that are in the public domain (CC0).
