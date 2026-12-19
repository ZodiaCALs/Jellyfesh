# Jellyfesh promo films

Two films are made here, each as a web page drawn for a time *t*, rendered
frame by frame in Chromium and encoded by `render.mjs`, with an original
music bed synthesised with numpy. Neither has a voice-over.

| Film | Length | Output |
| --- | --- | --- |
| **v0.1.0 "Overture"**, the first full release's film | 2:28.8, 1920 × 1080, 60 fps | `build/jellyfesh-v0.1.0-promo.mp4` and `build/jellyfesh-v0.1.0-poster.jpg` |
| **v0.0.7**, the public beta's film | 1:10, 1920 × 1080, 60 fps | `website/assets/video/jellyfesh-v0.0.7-public-beta.mp4` and `poster.jpg` |

`build/` is ignored by git: the videos, frames and music are made, never
committed. Since v0.1.0 the website no longer shows the v0.0.7 film (it says
"Public Beta v0.0.7" and that Pro is free during the beta); it is kept here
so it can still be made as it was.

| Path | What it is |
| --- | --- |
| `scene-v0.1.0/` | The v0.1.0 film: `index.html`, `kit.js` (motion, the app's components, the stage), `scenes-listen.js`, `scenes-sources.js`, `scenes-look.js`, `scenes-end.js` (the scenes, in the film's order), `main.js` (the frame) and `overture.css` |
| `scene/index.html`, `scene/scene.css`, `scene/scene.js` | The v0.0.7 film. The v0.1.0 film reuses `scene.css` for the fonts, the tokens and the app's components |
| `scene/content.js` | The invented sample content of both films: albums, songs, lyric lines, comments, accounts, servers, playlists |
| `assets/covers/` | Abstract gradient covers for the invented albums |
| `assets/themes/`, `assets/backdrops/` | The theme colours and Now Playing backdrops Jellyfesh's core makes from those covers |
| `assets/qr/quick-connect.json` | The QR code on the sign-in sheet: an invented Quick Connect page (`http://192.0.2.10:8096/…`, an address kept for documentation that no server uses), drawn as `core/jf-web/src/qr.rs` draws it, with the qrcode crate the core uses |
| `tools/make_assets.py` | Makes the covers, and the themes and backdrops with `jf theme`; `--only` makes just the albums named |
| `music/make_music_v0.1.0.py`, `music/make_music.py` | Synthesise the two films' music (numpy only) |
| `render.mjs` | Renders every frame in Chromium and encodes the video with ffmpeg |
| `fonts/` | Inter (the stand-in for the apps' system font) and the faces the Customize scenes switch between, with their licences |
| `CREDITS.md` | Fonts and licences, and what is original |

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
or set `PLAYWRIGHT_MODULE` to its folder), ffmpeg with libx264, and Python 3
with numpy (Pillow too for the covers).

```bash
# Optional: only when covers or their colours should change.
cargo build -p jf-cli                       # jf, for the core's theme colours
python3 marketing/promo/tools/make_assets.py --only tin-roof,paper-moons

# The music (render.mjs also makes it when it is missing from build/).
python3 marketing/promo/music/make_music_v0.1.0.py marketing/promo/build/music-v0.1.0.wav

# The v0.1.0 film and its poster, into marketing/promo/build/.
node marketing/promo/render.mjs --workers 3

# The v0.0.7 film, as it was made, into website/assets/video/.
node marketing/promo/render.mjs --scene v0.0.7
```

`render.mjs` serves the repository on a local port (the scenes use the
website's brand files), renders the frames with three pages at once, keeps
them as JPEG in `build/frames-<film>` (about 4 GB for the v0.1.0 film) for a
two-pass x264 encode at a fixed bitrate, then deletes them, adds the music
(AAC 192 kb/s) with `+faststart` and takes the poster. A full v0.1.0 render
takes about a quarter of an hour on four cores. Options:

| Option | Does |
| --- | --- |
| `--scene v0.0.7` | The film to make (default `v0.1.0`) |
| `--out FILE`, `--poster FILE` | Where the video and its poster go (by default as in the table at the top; with `--out`, the poster goes beside it) |
| `--fps 30` | Another frame rate (default 60) |
| `--from 7.2 --to 19.2` | Renders only that part, without music, to `build/part.mp4` |
| `--stills 2.6,12.6,44.8` | Saves PNG stills of those times to `build/stills/` (`--dir DIR` puts them elsewhere) |
| `--build DIR` | Puts frames and intermediate files somewhere else |
| `--workers N` | Pages rendering at once (default 3) |
| `--recycle N` | Frames a page draws before it is replaced (default 120). Headless Chromium holds on to memory for every frame whose transforms change scale, so long renders run out of memory without this |
| `--kbps N` | Video bitrate (default 2850 for v0.1.0, which keeps it under 60 MB, and 2550 for v0.0.7, under 25 MB) |
| `--keep-frames` | Keeps the frames after the encode |
| `--poster-at S` | The time the poster is taken from (default 5.9 for v0.1.0, the lettering with the release under it; 6.3 for v0.0.7) |

A page loads the scene files again each time it is replaced, so leave them
alone while a render runs. To look at a moment while editing, open a film's
`index.html` through any local web server at the repository root, then call
`await buildAll()` and `renderAt(12.6)` in the browser console.

### The website's copy

The home page shows the v0.1.0 film from `website/assets/video/`: a smaller
encode of the render (about 32 MB instead of 57), still 1080p at 60 frames a
second, at 1.6 Mb/s with x264's animation tuning, which keeps the type and
the cards' edges clean (SSIM 0.982 against the render over the busiest
stretch, the sliding wall of features), and the music at AAC 128 kb/s.
`jellyfesh-v0.1.0-overture.jpg` is the render's poster, and
`jellyfesh-v0.1.0-overture-play.jpg` the README's, with a play button.

```bash
in=marketing/promo/build/jellyfesh-v0.1.0-promo.mp4
out=website/assets/video/jellyfesh-v0.1.0-overture.mp4
x264=(-c:v libx264 -preset slow -tune animation -pix_fmt yuv420p -profile:v high -level 4.2 -g 120
      -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv
      -b:v 1600k -maxrate 3840k -bufsize 6400k -passlogfile build/web)
ffmpeg -y -i "$in" "${x264[@]}" -pass 1 -an -f null /dev/null
ffmpeg -y -i "$in" "${x264[@]}" -pass 2 -c:a aac -b:a 128k -ar 48000 -ac 2 -movflags +faststart "$out"
```

## Rules the films keep

* **Simulated, and says so.** Every screen is a recreation of Jellyfesh's
  real design (the Luminous tokens of `design/tokens.json`, the web app's
  components in `platforms/web/src` and the core's colours for each cover),
  never a capture, and the label "Simulated screens · Sample content" stays
  on screen while screens are shown. The end cards say "Screens are
  simulated with sample songs and artwork. Features as of v0.1.0 (public
  beta v0.0.7 in the older film); some vary by platform and device."
* **Invented content.** Every artist, album, song, lyric line, comment,
  account, playlist and server is made up (`scene/content.js`); the covers
  are abstract gradients; the servers' addresses are in 192.0.2.0/24, kept
  for documentation; the Pro code typed in is not a code.
* **Only what the release does.** The v0.1.0 film follows
  `docs/releases/v0.1.0.md` and `docs/ui.md`: Pro (AI Lyrics, AI Sorting,
  Customize) is unlocked with a code entered in Settings › Extensions ›
  Jellyfesh Pro, never with a price; Radio, downloads and QR sign-in are
  free; on-device AI Lyrics is not claimed for Jellyfesh Web or Windows on
  Arm; QQ Music has no QR sign-in and no Radio, and Spotify stays out of
  Radio and AI; the unofficial plugins are off until Allow Unofficial
  Plugins; the speed figures are the tests' own, with how they were
  measured on screen. The v0.0.7 film follows `docs/releases/v0.0.7.md`.
* **No one else's marks.** No company or service logos (every service gets
  the same plain glyph), no device frames and no system window controls:
  platforms and services are named in words, over plain rounded windows,
  and the typefaces are open-licensed.
* **Original music**, synthesised from sine waves and noise, with no samples.
