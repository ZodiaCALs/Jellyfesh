# Changelog

All notable changes to Jellyfesh are documented in this file. The format
follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), and
versions follow [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html):
until 1.0.0, any release may change anything.

Every release is an annotated git tag with release notes in
[`docs/releases/`](docs/releases/) and downloads on the GitHub release page.
Design steps before the first code release are tagged `step-0.x`
(ADR-0016).

## [Unreleased]

## [0.2.0] - 2027-01-02

The fourth full release, "Movement": the whole app moves, lyrics light up word
by word and have a menu of their own, the language is a choice in Settings,
people sign in to Jellyfesh Pro with an account, its server runs on a NAS too,
sources can be signed in to from behind a proxy or a VPN, AI Lyrics has ten
speech models, and the Windows app is tidy inside and out
([release notes](docs/releases/v0.2.0.md); ADR-0055 to ADR-0059, and changes to
ADR-0019 and ADR-0030).

### Added

- **Movement** (ADR-0056), in all five apps: pages come from where they are,
  an album's cover grows into its page and goes back, the mark on a choice
  glides, panels slide a little to the side chosen, rows glide to their new
  places, sheets rise while the window dims, and menus and Now Playing grow out of
  what opened them.
  Settings › Appearance › **Animations** has Lively (the default), Calm and
  Off. A new page takes clicks from its first frame, and nothing moves in a
  list while it scrolls. One table (`tests/contract/movement.json`) holds the
  springs and lengths of every app.
- **Lyrics word by word** (ADR-0059): a word fills as it is sung and rises, a
  long note swells letter by letter, and the lines follow one after another.
  Words Rise, Long Notes Grow and **Estimate the Words** (for lyrics with times
  for their lines only) are switches of their own.
- **Lyrics Look** (ADR-0059), the button Aa on the lyrics page: size from 60 %
  to 200 %, font (any on the device), weight and colour (both Jellyfesh Pro),
  the words, alignment, translations and romanization, in a menu over the
  lyrics it changes.
- **Language** (ADR-0055): Settings › Appearance › Language has System,
  English, 简体中文, 繁體中文 and 日本語. Sources and the core's messages
  follow it.
- **Accounts for Jellyfesh Pro** (ADR-0057): Sign In… with a name and a
  password, Make an Account…, and Your Account… with its devices, Sign Out,
  Change Password and Delete Account. The password never leaves the device:
  a key made from it (PBKDF2-HMAC-SHA-256, 600,000 rounds) does. Codes go on
  working, and one can be given to an account.
- **The control panel's Accounts page**: who has an account, with devices and
  last use; make one, give or take Pro, set a new password, block, delete; and
  who may make accounts.
- **The Pro server on a NAS** (ADR-0058), or any computer with Docker:
  `ghcr.io/zodiacals/jellyfesh-pro-server` for x64 and Arm64, with all records
  in one folder, reached by Tailscale Funnel, by a Cloudflare Tunnel or at an
  https address of your own. The control panel's Server page leads through it
  ([`docs/pro-server.md`](docs/pro-server.md)).
- **Proxy**: Settings › Sources › Proxy has System, None and Custom (http,
  https or socks5, with a name and a password, which is kept in the system's
  keystore) ([`docs/proxy.md`](docs/proxy.md)).
- **A second way to sign in** for both unofficial plugins: Paste Cookies in
  NetEase Cloud Music (Unofficial) 0.1.8, a QQ account in QQ Music
  (Unofficial) 0.1.5.
- **Plugin API 1.8**: a plugin is told the language, and sends its words in it
  ([`docs/plugins/authoring.md`](docs/plugins/authoring.md)). Every official and unofficial
  plugin has English, Japanese, Simplified and Traditional Chinese.
- **Ten speech models** for AI Lyrics instead of four, chosen in the list in
  Settings › Extensions, with what each is good at and needs
  ([`docs/models.md`](docs/models.md)).

### Changed

- **Windows: the app's folder** holds `Jellyfesh.exe`, `App`, `Licences`,
  `Plugins` and `Uninstall` instead of 445 files and folders. The x64 app takes
  226 MB instead of 305, Setup 110 MB instead of 158.
- **Windows: the window's corners** share their centre with the panels in it,
  and its shadow follows them.
- **Windows: Customize's Corners, Text Size and Density** shape the whole app;
  they changed only the mini player.
- **Customize's lyric settings** (font, size, weight, colour) moved to Lyrics
  Look and Settings › Appearance › Lyrics; what was chosen moves along.
- **Jellyfin and Subsonic 0.0.10**: a server's address may be typed without
  `http://`.
- **QQ Music 0.0.8**: a network that QQ Music doesn't serve is no longer called
  a wrong key.
- **Errors say what is in the way** in your language: a proxy that doesn't
  answer or wants a password, a network that blocks a service, a wrong clock, a
  certificate nobody trusts.
- **The legal texts** name accounts and a server on a NAS.

### Performance

- **Next** in a library of 50,000 songs kept the Linux app busy for 1.8 s after
  a tour of its pages; now 0.03 s.
- **A cover is read once** for its colours and backdrops instead of five times,
  and not again for the next song of its album.
- **The queue** is written to the disk as what changed, not whole at every
  song, and **Home** no longer reads every song at each visit.
- **Linux**: Favourites and an artist's songs make only the rows in sight.
- **Jellyfesh Web** loads a large library in small steps.
- **Long lists** in every app read, make and draw only the rows near the screen,
  are as long as they are from the start, and read again only what changed: a
  heart or the next song made a page read its whole list again. In a quick scroll
  on computers without a graphics card: Jellyfesh Web 25 of 178 frames late
  before, 3 now; Windows 95 % of the frames within 46 ms before, 35 now; Linux
  28 to 34 ms of work a frame before, 3 to 4 now; macOS no longer freezes on a
  source's 2,000 liked songs.
- **Windows:** lists, sheets and menus are made when they are seen, and a song's
  row has 16 parts instead of 59.
- **Linux:** the app takes 429 MB of memory after a visit to every page instead of
  529.

### Fixed

- **Every proxy was ignored**: sources, covers, downloads and the update check
  failed where a browser worked.
- **VPN programs that answer names with addresses of their own** (Clash,
  sing-box, Surge) shut every source out: the plugin host took them for
  addresses on the local network.
- **Android:** the core found no certificates to trust, so https could fail for
  sources. It reads Android's own now, and those the person added.
- **Windows:** the taskbar preview's Previous, Play and Next never showed, since
  v0.0.4, and a button pinned to the taskbar kept the old icon.
- **Linux, Flatpak:** the bundle left the translations out, so the app was in
  English whatever the desktop's language.
- **macOS:** the third-party notices were missing from the app.
- **Jellyfesh Web:** switching a source's account while its plugin was still
  starting left the source's lists on "loading" for half a minute, and an answer
  for the account before could show as the new one's.
- **Windows:** the queue went back to its top whenever the next song began.
- **Linux:** a cover whose request was dropped in a fast scroll was never asked
  for again.
- **Jellyfesh Web:** the mini player's and Desktop Lyrics' windows stood without
  styles for a frame whenever a song's colours changed.

### Security

- **zbus 5.19.3 and 6.12.0**, which connect Jellyfesh to the desktop on Linux:
  RUSTSEC-2026-0752, a deadlock in D-Bus services.

## [0.1.2] - 2026-12-30

The third full release, "Prelude": an opening animation, a plugin guide,
page layouts, a mini player of any shape and size, lyrics that stay still,
shortcut keys of your own, one shape for every button, lists that wait for a
busy service, and sessions for Jellyfesh Pro codes with a new control panel
([release notes](docs/releases/v0.1.2.md); ADR-0047 to ADR-0054).

### Added

- **The opening animation** (ADR-0047), in all five apps: at a cold start the
  app icon draws itself over the window in 1.5 s, in the colours of the chosen
  App Icon, while Jellyfesh loads underneath. A click, a tap or a key ends it;
  with Reduce Motion the finished icon fades in and out. Settings › Appearance
  › Opening Animation, on.
- **The plugin guide, Managing Plugins** (ADR-0048), in all five apps and four
  languages: five short pages with the real controls (what plugins are, adding
  a source, unofficial plugins, turning on, updating and uninstalling,
  installing from a file), once after the welcome guide and again from Plugin
  Guide… in Settings.
- **Page layouts** (ADR-0050): Settings › Appearance › Layout has Navigation
  (Sidebar, Top Bar with the search field in it, Icon Rail) for wide windows,
  and Home (Shelves, Compact). Both are looks to try, with Keep and Undo.
- **The mini player's layouts, shapes and sizes** (ADR-0049): Card, Cover and
  Bar; Rounded, Square and Capsule; Small, Medium, Large or any size dragged;
  and a menu of its own. **Hide at the Screen's Edge** (Jellyfesh Pro) lets it
  slide out of sight at the left, right or top edge, behind a small tab. The
  core works out every length and place (`jf-window`). Jellyfesh Web has the
  layouts and sizes, Android Card and Cover.
- **Click a lyric to play from it** (ADR-0051), in every app: also when paused,
  with a hover state, and with the keyboard and screen readers as "Play from
  this line".
- **Gradual Change** (ADR-0051), Settings › Appearance › Lyrics, on: lines
  brighten and dim over 0.6 s, the sung part of a word has a soft edge, and
  lines fade out over a wider part of the pane.
- **Shortcut keys of your own** (ADR-0052, Jellyfesh Pro): Customize 0.0.9
  records a key for any of 31 commands on macOS, Windows, Linux and the web,
  says when a key is taken or can't be used, and tries it before you keep it.
  Menus and Settings › About show the keys in force. Plugin API 1.7
  (`"format": "shortcut"`).
- **Sessions of every Pro code** (ADR-0054): the owner's control panel is a
  small app of its own (Overview, Codes, Sessions, Activity, Server, Settings)
  that shows each device's system, place, IP address and last use, with Sign
  Out, filters and activity, and sets the Pro server up in five steps. The
  signed list can name the server, so apps learn it without an update. Codes
  made before v0.1.1 can get their lock there.
- **Sign In This Device** (ADR-0054): when the owner starts using a Pro server,
  the apps ask once before they sign in a device whose code was entered
  earlier, and say what is kept. Pro stays on for 14 days without it.

### Changed

- **Long lists from a busy service go on loading behind the music** (ADR-0053)
  instead of ending with "Playback Problem", and songs, pages, lyrics and
  downloads wait and ask again instead of failing at once. A notice says what
  a list waits for; when it ends early it has Load the Rest.
- **NetEase Cloud Music (Unofficial) 0.1.7 and NetEase Cloud Music 0.0.14 ask
  for far less**: opening, scrolling and playing a playlist of 1,000 songs takes
  1 request instead of 17 (Unofficial), 11 instead of 21 (official). Answers
  stay in the plugin's memory for a while; Refresh asks again. Both send at
  most three requests a second (they were five).
- **NetEase (Unofficial): Liked Songs come in the order they were liked**, and
  word-timed lyrics keep the translation and the romanization apart from the
  words (TTML).
- **One shape and one size for each kind of button**, in every app
  (docs/ui.md, "Buttons"): words in capsules, icons in circles, a few choices
  in a capsule with a capsule thumb.
- **A line of lyrics keeps one layout** while it is sung, in every lyrics view,
  and the line just sung stays the current one until the next begins; it dims
  in a pause of 8 s or more, and an instrumental that the lyrics mark shows as
  three dots. The core says which line is current (`LyricTimeline::place`).
- **Windows: the mini player is a window of its own** instead of the main
  window's compact overlay, and notices are the app's glass.
- **macOS: Settings › Sources and Extensions are cards** like the rest of
  Settings.
- Customize's Mini-Player setting is called **Player Bar**: it is the bar
  inside the window.
- A search waits 300 ms for the next key instead of 100 before it asks the
  sources (ADR-0053).
- A plugin's own pace (`max_rps`) no longer counts as the service being busy,
  and a call's CPU limit grows with the size of the answers it reads
  (ADR-0053).

### Fixed

- **Windows: ovals instead of capsules** (Welcome Guide…, Open Log Folder, the
  tracks of segmented controls). The radius of an element was forgotten when
  .NET collected its managed wrapper, so the next change of its size drew an
  ellipse. The smoke test now fails on any shape that is not round.
- **Windows: lyrics changed their layout while they were sung**: spaces
  vanished, lines broke in other places, and the last word could cover the
  translation. With Windows' larger text the lines also ran into each other.
- **Windows, with the mouse and the keyboard:** Desktop Lyrics could not be
  dragged by its glass; a row's play button, heart and More stayed when a menu
  or a dialog opened over it, and an album's cover stayed lifted after a click;
  Enter in the welcome guide opened the Licence Agreement in the browser
  instead of going on; and on a page just opened Space pressed Back instead of
  playing or pausing.
- **Windows, what shows:** covers were missing for songs in folders whose names
  have letters outside ASCII (Chinese, é); dialogs had Windows' theme and
  accent instead of Jellyfesh's, and Desktop Lyrics Windows' light or dark; a
  song without a cover showed a speech bubble in Now Playing; and a note that
  had gone left an empty line on Downloads and Search.
- **Between two lines of lyrics** every line turned bright, sung ones too.
- **Linux:** Previous and Next were greyed out in the mini player; the player
  bar's heart moved with every line sung; long lines were cut off in Desktop
  Lyrics; tinted shadows glowed on GTK 4.14 (Ubuntu 24.04) with a graphics
  card; Now Playing's panes had almost no width on Wayland desktops without
  GNOME's settings; Space pressed the button clicked last again instead of
  playing or pausing; Customize's Text Size reached only part of the text; and
  a heart clicked in Search looked unchanged until the next search, while a
  source's songs never showed theirs.
- **Android:** a long line in the lyrics bar ran over the controls, words
  without a time of their own were missing from word-timed lines, "No Lyrics"
  flashed between songs, and the keyboard's focus reached covered pages.
- **NetEase (Unofficial):** songs that the account can play were greyed out by
  a hint that also comes with them.
- **NetEase, both plugins:** a busy service no longer ends a sign-in; the QR
  code stays on screen.
- **Jellyfesh Web:** Settings › About said that Ctrl+M mutes; it opens the
  mini player.
- **Jellyfesh Web:** an album opened from its cover flashed once the cover had
  grown; messages had only half the window's width; a lifted cover's shadow was
  cut off at its card; a long press opened a row's menu and closed it again; and
  Play, Play Next and Play Last from a card said nothing when the source failed.

### Security

- **zbus 5.19.2 and 6.10.0** (from 5.19.0 and 6.2.1), which connect Jellyfesh
  to the desktop on Linux (media keys, the keyring): RUSTSEC-2026-0724 and
  RUSTSEC-2026-0740, one message from another program could cut Jellyfesh off
  from D-Bus or use up its memory.

## [0.1.1] - 2026-12-19

The second full release: Now Playing with crisp lyrics, a Show Translations
button, artist and album links and a turning record, Customize looks (the
interface font, glass styles and the Fluid backdrop; Jellyfesh Pro, like
the record), Radio that reaches further with Explore, a Download sheet at
each download, installers that let you choose where with an installation
guide and a welcome guide, expiry dates for Pro codes and device limits in
builds with the Jellyfesh Pro server, Refresh on every page, a Shuffle that
gathers the whole list and faster switching, with fixes for signing in to
NetEase Cloud Music on Windows and Wasmtime 48.0.12
([release notes](docs/releases/v0.1.1.md); ADR-0038, ADR-0039, ADR-0040,
ADR-0041, ADR-0042, ADR-0043, ADR-0044, ADR-0045, and ADR-0027's
amendment 1).

### Hotfix, 2026-12-22

The release's files were rebuilt with these changes, still version 0.1.1
([release notes](docs/releases/v0.1.1.md#hotfix-2026-12-22)).

#### Added

- **Try a look before you keep it** (ADR-0046), in all five apps and four
  languages. Every look on Settings › Appearance (Theme, Accent Colour and
  its hue, Transparency, Glass Style, Panel Material, Now Playing Backdrop
  and Fluid Motion, and the lyrics' size, alignment, translations,
  romanization and lyrics bar) and every one of Customize's settings
  changes the whole app as you choose it, sliders while they move, and a
  bar says "Trying a new look." with **Undo** and **Keep**. Undo, or
  leaving the page or section, brings back the look you had; nothing is
  saved until Keep, and quitting leaves the saved look.
- **Pro looks as a preview:** without Jellyfesh Pro you can try a glass
  style, the Fluid backdrop and Customize's settings on the whole app; the
  bar says "Keeping it needs Jellyfesh Pro." and Keep opens the Pro sheet.
  Once a code (or a purchase) turns Pro on, the look you tried is kept.

#### Changed

- **Linux, Android and Jellyfesh Web take the Mac app's details**, as the
  owner asked ("make them same for macOS"):
  - Settings › Appearance: each Theme, Glass Style and Now Playing Backdrop
    picture is 72 × 48, 4 px inside a ring (line-soft, the chosen one's in
    the accent), with its name under it in 11 px; nothing fills the choice
    on hover or when chosen, and a name wraps instead of being cut off. The
    accent swatches are 26 px dots in 44 px targets (48 dp on Android), the
    chosen one ringed in ink-90. The Pro badge is the Mac's small capsule.
  - Settings' rows: the name 15 px semibold over its help in 13 px, rows at
    least 60 px high; the sections' pill tabs 14 px.
  - Song rows and cards in the list roles: the track number and the length
    in ink-50, cards' titles 14 px medium; Android's rows are 52 dp with
    40 dp artwork, and Linux's rows touch.
  - Play, Shuffle and the other page actions are the Mac's pills (36 px
    high, 13 px semibold; capsules on Android), and an album's kind is in
    small capitals over its title.
  - Now Playing's Lyrics, Queue and Info control raises the chosen view on
    Cloud, as the Mac's, instead of a solid ink chip (Linux, Jellyfesh
    Web); Jellyfesh Web's way back is a left chevron. The panes title their
    parts in 12 px semibold (Up Next, About This Song, Audio), and Linux's
    queue has the words Clear Queue where a glyph was.
  - The player bar's and capsule's titles are 14 px and their second line
    12 px (Jellyfesh Web); the quality badge is 12 px semibold without an
    edge; notices are a light capsule with 13 px medium text.
- **Windows takes the Mac app's details too:** Settings' Theme and Now
  Playing Backdrop pictures in rings with their names under them (nothing
  fills a choice; names wrap; Fluid's Pro badge on its ring's corner; the
  System picture split along its diagonal) and Customize… as a card; the
  accent swatches as 26 px dots ringed in ink-90 when chosen; the Pro badge
  as the Mac's small capsule; Settings' rows 15 px semibold over 13 px help;
  song rows' number and length in ink-50 at 12 px; list rows and Open
  Files… highlighted as on the Mac; Home's welcome in a card; tooltips that
  name the control without its keyboard shortcut.
- **Windows starts and opens pages sooner:** the core's first snapshot is
  read while the window is built, the window no longer builds its places
  twice or lays out every text again at start, the system media controls
  and the device and network notifications start once the window is drawn,
  album tiles build their buttons when first pointed at, and Settings
  decodes its small pictures at their size. Timed on one CI runner with
  invented music, a start with a library drew its first frame about 15 %
  sooner (docs/windows.md, "How quickly it starts"). Every start writes how
  long it took to the log (`timing:` lines), and the smoke test times Home,
  each page, the covers and Now Playing.
- Choosing a glass style other than Standard, or Fluid, without Pro tries
  it instead of opening the Pro sheet (amends ADR-0039 §1).
- Customize's settings have no Save button on Windows and Jellyfesh Web:
  each change is tried, and Keep keeps it. Reset to Defaults is tried too.

#### Fixed

- **Windows:** Setup asked for the folder only at the first install, so an
  update could not change it. It now asks every time, suggesting the folder
  Jellyfesh is in; choosing another moves Jellyfesh there and removes the
  earlier folder (a Jellyfesh still running from it is closed first, after
  asking). Your settings, library and sign-ins stay where they are. The
  Ready to Install page wraps its long lines instead of cutting them off.
- **Signing in** (macOS, Windows, Linux and Android): a sign-in sheet could
  show only the word "cancelled" with Done, and never its QR code or form,
  as with QQ Music (Unofficial). It happened after an earlier sign-in to the
  same source was closed before its first step came (while the QR code was
  still on its way) or was started twice in quick succession: that earlier
  sign-in went on unseen, and the next sheet showed its end as its own. Each
  try after that could end the same way while the hidden sign-in ran (up to
  five minutes for a QR code). A sheet now shows only the sign-in it started,
  and closing it stops that sign-in at once, whatever step it has reached.
  Jellyfesh Web was not affected.
- **Jellyfesh Web:** on phones every tab's glyph sat in a white tile,
  all in accent text: the tab bar's glyph capsules shared the page actions'
  class name. Only the chosen place's glyph sits in its accent-soft capsule
  now.
- **Linux:** a drawn corner could pass half its side with Customize's
  Corners at 2 (the artwork) or on a line's first pixels (the seek bar);
  corners now stop at a circle, as on the Mac.
- **Jellyfesh Web and Android:** with Customize's Corners at 0, capsules and
  circles turned square (on the web every one: swatches, play buttons,
  segmented controls; on Android the phone tabs' glyph capsule). They stay
  round at every corner scale, as on the Mac and Linux.
- **Linux:** Now Playing's artist and album names were always underlined
  in the accent colour; they are in the line's ink and underlined while the
  pointer is over the line, the name under it in the darker ink, as
  docs/ui.md says (ADR-0038 §3).
- **Lyrics with NetEase's credits:** a NetEase Cloud Music song could show
  `{"t":-1,"c":[{"tx":"作曲: "},{"tx":"Alexander Hansen"}]}` as its only
  lyric line. NetEase sends a credit without a time as `-1`, which the
  plugins did not read. Credits now become lines of their own (those
  without a time at the start of the song, in order), and a song whose
  lyrics are nothing but credits shows no lyrics, as an instrumental does.
  The core reads such lines too, wherever they come from. NetEase Cloud
  Music (Unofficial) 0.1.6 and NetEase Cloud Music 0.0.13.
- **Windows:** the player bar's shuffle, previous, next and repeat, the
  sidebar's Open Files… and other icons inside buttons (Now Playing's dock,
  More on album pages, Refresh) drew nothing; they show again and take the
  button's colour as it changes.
- **Windows:** "Space" and "Esc" floated as tooltips over Settings and over
  the lyrics; keyboard shortcuts no longer show as tooltips.
- **Windows:** Settings' Theme and Now Playing Backdrop choices sat in
  large ovals that cut their labels and corners, the Customize… row had an
  oval highlight, and the quality badge and the seek bar were oval too.
  Every corner is now drawn as on macOS: capsules and rounded rectangles,
  never ellipses. Theme and Backdrop are pictures in rings with their
  labels below, and Customize… is a card, as on macOS.
- **Windows:** "Vexento ·Wait For Me" under the title: the space after the
  dot between the artist and the album is back.
- **Windows:** a black strip ran across the top of the window above Home;
  the field reaches under the title bar, and Now Playing's backdrop too,
  as on macOS.
- **Windows:** Home could stay empty under its title when one of its
  sections could not be read; the other sections now show, and the
  problem is said in the notice bar. Home reads its sections at once, a
  song chosen there plays its section from it, and Home shows Favourites
  when a customized look lists them, as on macOS.
- **Windows:** Open Files… and list rows respond to the pointer as on macOS
  (the fill in rounded corners, without the system's selection pill).

### Added

- **Explore** in Settings › Playback › Radio (ADR-0040): **Familiar**,
  **Balanced** (the default) or **Adventurous**, in all five apps and four
  languages. Familiar stays close to your liked songs and their artists;
  Adventurous plays fewer liked songs, more songs like the songs Radio
  found, and artists you haven't liked. A change applies from the next songs
  Radio adds.
- **Choose at each download** (ADR-0041). Download on a song, an album or
  a playlist opens a Download sheet, "Download “{name}”", before anything
  downloads: the **Folder** with **Change…**, the **Quality**, **What to
  Include** (Add Missing Tags, the tags written and the lyrics and cover
  files) and the file name's preview, starting from Settings › Downloads.
  The choices go with that download only, across a restart too; **Use
  These Settings Next Time** keeps them as the settings, and **Don't Ask
  Again** keeps them and stops the sheet. A folder chosen for one download
  joins the library as the downloads folder does. In all five apps and
  four languages: Android's folder stays Music/Jellyfesh, and Jellyfesh
  Web's sheet has the folder (the chosen one or the browser's downloads),
  the tags and the lyrics and cover files, with no quality.
- **Ask Each Time** in Settings › Downloads, on by default (also for
  settings saved before it): turn it off, or tick Don't Ask Again, to
  download at once with the settings as before.
- **Customize looks** (ADR-0039, Jellyfesh Pro, like the rest of
  Customize; without Pro the choices open the Pro sheet):
  - **The interface font.** Customize's Typeface takes any font installed
    on the device as well as System, Rounded, Serif and Monospaced, in a
    searchable list: CoreText's families on macOS, DirectWrite's on Windows,
    the system's font files on Android, Pango's on Linux, and on the web
    common font stacks plus, in Chrome and Edge on a computer, the fonts the
    person lets the page read. Lyrics follow the interface font. A missing
    font falls back to the system's, and the list says so. Jellyfesh adds no
    fonts.
  - **Glass styles.** Settings › Appearance › Transparency › **Glass Style**:
    Standard, Clear, Frosted, Smoked, Milky and Deep, recipes over Misty's
    glass from new design tokens, drawn with each platform's own blur and
    materials.
  - **The Fluid backdrop.** Now Playing Backdrop gains **Fluid**: the cover's
    colours in soft glows that drift slowly behind Now Playing, with **Fluid
    Motion** Calm, Flowing or Lively. Its colours keep ink readable at 4.5:1;
    it rests under Reduce Motion, stops while Now Playing cannot be seen, and
    moves by compositor animations wherever the platform has them.
- **Plugin API 1.6**: settings schema profile 1.6 adds `"format": "font"`, a
  preset or the family name of an installed font. The WIT interface stays
  1.5.0. Customize 0.0.8 uses it for Typeface.
- **The core's log on Windows**, when asked for: with `JF_LOG` set (for
  example `info,jf_plugin=debug`) when Jellyfesh starts, the core and its
  plugins write `core.log` beside the app's `app.log` (docs/windows.md).
- **Show Translations on Now Playing** (ADR-0038). While the song's lyrics
  have a translation, Now Playing's top bar has a **Show Translations**
  toggle, the same switch as Settings › Appearance › Lyrics › Show
  Translations; it is hidden otherwise. Keys: ⌥⌘T on the Mac (View › Show
  Translations), Ctrl+T on Linux, Ctrl+Shift+T on Windows and T in
  Jellyfesh Web. In all five apps and four languages.
- **Artist and album links on Now Playing** (ADR-0038). The artists and the
  album under the title (and beside the Lyrics layout's small cover) open
  their pages, closing Now Playing: the library's for library songs, the
  source's when its plugin gives the ids (a source song's primary artist and
  its album), plain text otherwise. With several artists, each is its own
  link. The core says where each name leads (`NowPlaying.artists`,
  `album_page`), also for a remote session's song.
- **Vinyl** (ADR-0038, part of Customize, so with Jellyfesh Pro): a Now
  Playing button turns the artwork into a record (a dark disc with fine
  grooves, the cover as its label) that turns once every 10 seconds while
  music plays, stops where it is when paused and stays still with Reduce
  Motion. The core keeps the choice with the look (`Settings.vinyl`,
  `LookSnapshot.vinyl`); without Pro the button opens the Pro sheet. It
  turns on the GPU, without laying anything out again.
- **Choose where Jellyfesh is installed, with a guide in every installer**
  (ADR-0042). Each installer's guide says what Jellyfesh is, where it goes,
  what is free and what Jellyfesh Pro adds and how codes work, privacy in
  short (in a build made with the Jellyfesh Pro server, that entering a code
  signs the device in with it), and links to the Licence Agreement, Privacy
  Policy and Terms of Sale, which stay links: no installer asks you to
  accept them until they are final (ADR-0042 §5). The guides are written in
  English, Japanese, Simplified and Traditional Chinese; Windows Setup shows
  Chinese once it is built with Inno Setup 7, and is in English and Japanese
  until then:
  - **A macOS installer package**, `Jellyfesh-<version>-macOS.pkg`:
    Install for me only (`~/Applications`) or for all users
    (`/Applications`); the disk image goes into any folder.
    It is signed with a Developer ID Installer certificate when the new
    optional secrets `APPLE_DEVELOPER_ID_INSTALLER_P12` and
    `APPLE_DEVELOPER_ID_INSTALLER_PASSWORD` are set, and notarized with the
    disk image's secrets; without them it is unsigned, with a notice.
  - **The disk image** says "Drag Jellyfesh to Applications, or any folder
    you like", with the icons in place and a Read Me beside them.
  - **Windows Setup** installs for you only or for all users (in Program
    Files, after administrator approval), shows the guide, lets you choose
    the folder the first time, and shows the folder on the Ready page. It
    refuses a folder that holds other files, because an update empties
    Jellyfesh's folder.
  - **A Linux tarball**, `Jellyfesh-<version>-Linux-x86_64.tar.gz`, besides
    the Flatpak: its `install.sh` shows the guide, asks where to install
    (`~/.local`, `/usr/local` with sudo, or another folder), adds the menu
    entry, icons and metainfo, and writes an uninstall script. It needs GTK
    4.14 and libadwaita 1.5 or later and the glibc its README names.
  - **Android** may be moved to an SD card where the phone allows it
    (`installLocation="auto"`).
- **The installation guide**: `docs/install.md` and the website's
  installation page in four languages, linked from the download page and
  every release's text, with each platform's steps, the default folder and
  how to choose another, how to uninstall, what Pro adds, and the legal
  links.
- **A welcome guide at the first launch** in all five apps and four
  languages (ADR-0042): where Jellyfesh is installed (its own folder on the
  desktops), what is free, what Jellyfesh Pro adds and how it is unlocked,
  privacy in short (in builds made with the Jellyfesh Pro server, that
  entering a code signs the device in with the server, which keeps its
  details and IP address to enforce the code's device limit), and the legal
  links. It shows once, and existing users see it once after updating; the
  core remembers it (`welcome_seen`), so every app behaves alike. Settings ›
  About › **Welcome Guide…** opens it again.
- **Device limits and the Pro server** (ADR-0043). In builds made with
  `JF_PRO_SERVER_URL` and `JF_PRO_SERVER_KEYS`, entering a Jellyfesh Pro
  code signs the device in with the Jellyfesh Pro server, a Cloudflare
  Worker with a D1 database on the owner's own account (`server/pro`,
  deployed by `.github/workflows/pro-server.yml`). A code signed in on as
  many devices as its limit allows is refused on another ("This code has
  reached its device limit (3)…"); Remove Code frees the device's place,
  and a device the owner signs out loses Pro at its next check. Apps send
  the code's fingerprints (never the code), a random install ID, the
  system and model and the Jellyfesh version; the server's answers are
  signed with its own key. Settings › Extensions › Jellyfesh Pro says
  "signed in on this device" and what entering a code sends, in all five
  apps and four languages. Builds without the server check the list as
  before and send nothing about the device.
- **Expiry dates for codes** (ADR-0043): a code can work until a day the
  owner chooses, set when it is added or later. Past it, Pro turns off on
  every device, offline or not, and the 14-day grace never runs past it;
  Settings says "This code works until {date}." and "This code expired on
  {date}, so Pro is off."
- **The controller reviews codes** (ADR-0043): Add Code takes a device
  limit and an expiry; the list shows each code's status, expiry and, with
  the Pro server, devices; **Details** shows a code's facts, the code itself
  again (kept encrypted in the list), forms for its expiry, limit and note
  and, with the Pro server, the devices signed in with it (system and
  model, platform, Jellyfesh version, IP address and place, first sign-in,
  last check) with **Sign Out**, and its history; **Remove Code** keeps a
  code for **Restore Code**, and **Delete for Good** also forgets its
  records on the server. Requests to the server are signed with the owner's
  key, with a time and a nonce.
- **Refresh on every page** (ADR-0044): Home, For You, Discover, Albums,
  Artists, Songs, Playlists, a playlist, Favourites, an album, an artist,
  search results and a source's pages load again from the library and the
  sources, past the caches that keep pages fast. On macOS a Refresh button
  in each page's header and **View › Refresh** (⌘R); on Windows a Refresh
  button in the title bar, **Ctrl+R** and **F5**; on Linux a Refresh button
  in each header bar and **F5**; on Android pull to refresh, and Refresh in
  More on album, artist, playlist and source pages; on Jellyfesh Web a
  Refresh button by each page's title and **Shift+R**. A part that could not
  be reloaded says why, and the page keeps what it showed. In four
  languages.
- **Play and Shuffle for a source's liked songs** on Favourites (ADR-0044):
  all of them, every page, in all five apps (not for a remote source, whose
  songs play in its own app).
- Core: `Command::Refresh { page: RefreshPage }` and `Event::Refreshed`,
  `Collection::LikedSongs`, and a Shuffle's `Event::CollectionLoading` with
  `Command::CancelCollectionLoading` (ADR-0044; docs/core-api.md "Refresh"
  and "Whole lists").

### Changed

- **Faster switching** (ADR-0045), in every app. Places and pages arrive in
  180 ms (was 240) and going back takes 120 ms; Now Playing opens in 240 ms
  and closes in 200 ms (was 320 and 300); a cover growing into its page and
  the player's artwork growing into Now Playing take 240 ms (was 380);
  sheets and popovers 180 ms. Only opacity and transforms move during a
  switch, on Misty's curves, so the look stays; with Reduce Motion each
  switch is a short fade. The lengths are new design tokens (`switching`).
  - **macOS:** opening and closing Now Playing no longer lays out the page
    under it again on every frame (the player keeps its room and fades);
    Now Playing opens with its backdrop already there and without the 4 %
    scale, and while it covers the pages their level glyph and progress
    stand still.
  - **Windows:** every place's page is kept once built, Settings included
    (it was built again on every visit, and places beyond the eighth were
    evicted); list and grid rows no longer slide and fade in on their own
    after their page has arrived; the artwork's growth into Now Playing
    takes as long as Now Playing.
  - **Linux:** places' pages stay in the window once built (going to Songs
    showed its first frame after 58 ms instead of 359 in our measurement);
    opening and closing Now Playing no longer restyles the whole window;
    Now Playing's panes crossfade in 120 ms (was 240).
  - **Jellyfesh Web:** a list's first rows and covers rise 16 ms apart,
    eight of them, so a page settles in about 0.3 s instead of 0.8; Now
    Playing opens with its backdrop instead of fading it in afterwards; an
    album, artist or playlist opened from its cover starts growing out of it
    at once (it held the page still for 160 ms first).
  - **Android:** pages, Now Playing, sheets and dialogs take the same
    lengths; the page left fades out as quickly as the page underneath
    fades back; opening and closing Now Playing no longer lays out the page
    under it again.
- **Radio reaches further** (ADR-0040). Besides your liked songs and songs
  like them, Radio now plays your liked artists' other songs (the library's
  songs by them, and the other songs of a liked song's album from its
  source) and songs like the songs it found (a second hop). It goes
  through your liked songs in turn instead of asking the same ones again,
  and an artist waits for a few other artists' songs before coming back.
  It still makes at most three calls to your sources per refill, Spotify
  and QQ Music's official plugin stay out, and unofficial plugins only add
  their liked songs. Jellyfesh Web's Radio does the same.
- **Linux Flatpak:** the app may now write the `Jellyfesh` folder in your
  Music folder (`--filesystem=xdg-music/Jellyfesh:create`; the rest of
  Music stays read-only), so downloads to the default folder no longer fail
  until you choose another one. The default downloads folder is `Jellyfesh`
  in the Music folder as your desktop names it (`~/音楽`, `~/音乐`,
  `~/Musik`…), the same folder the Flatpak allows; downloads made before
  stay where they are ([docs/linux.md](docs/linux.md)).
- **Crisp lyrics** (ADR-0038). Lyrics have no glow, blur, shadow or depth
  any more, in Now Playing, the line under the cover, the lyrics bar, the
  mini player and Desktop Lyrics, in every app: inactive lines keep their
  size (no more 92 %) and differ only by colour; the sung line by colour
  and weight. Desktop Lyrics sit on a dark plate on the Mac and Linux
  instead of a soft shadow.
- The Linux app's bundled plugins moved from `share/jellyfesh/plugins` to
  `share/org.jellyfesh.Jellyfesh/plugins`, so an install under `~/.local`
  keeps them out of Jellyfesh's data folder.
- **The list of Pro codes is in format 2** once the owner changes it with
  the v0.1.1 controller: expiry dates, device limits, removals kept for
  restoring, and codes encrypted for the owner. v0.1.0 apps can't read it:
  while the launch check is on they keep Pro for 14 days, then ask to
  update Jellyfesh.
- **The privacy policy and terms of sale drafts** say what the Pro server
  receives and keeps (device records until 90 days after the last check,
  IP addresses and places for 30 days, history for 90 days), why, and how
  to have a device removed, and describe device limits and expiry dates;
  the website's privacy page says the same.
- **Shuffle plays the whole list** (ADR-0044). Shuffle on a source's album,
  playlist or liked songs loads every page first, then shuffles them all, up
  to 5,000 songs, at the source's own pace. While it loads, "Loading Songs…
  {loaded}" (with the total when the source says) and **Cancel**; a longer
  list shuffles its first 5,000 songs and says so. Play starts at once as
  before. Jellyfesh Web does the same.

### Removed

- **The lyrics glow** (ADR-0038): Customize 0.0.8 has no Glow setting. A
  glow chosen before is dropped at the next start; everything else stays.
  Plugins that still send a glow load and work; it is ignored.
- `LookSnapshot.lyrics_glow` (in the core, the FFI and Jellyfesh Web's
  core) and the design token `lyrics.scale-inactive` (ADR-0038).

### Fixed

- **Signing in to NetEase Cloud Music on Windows**, none of it yet tried
  against the live service:
  - **Long secrets on Windows** (ADR-0027, amendment 1). Credential Manager
    holds at most 2,560 bytes of UTF-16 (about 1,280 characters) in one
    entry, so the official NetEase plugin could not keep a 2048-bit private
    key or long tokens there. A longer secret now takes several entries, so
    every source can keep long secrets on Windows as on the Mac and Linux.
    Shorter secrets stay one entry, readable by earlier versions; signing
    out deletes every part.
  - **The official NetEase plugin** (0.0.12): a key, App ID or tokens the
    keystore will not keep end the sign-in with "Jellyfesh could not keep …
    in your system's keystore (…)" instead of a bare storage error.
  - **NetEase Cloud Music (Unofficial)** (0.1.5): the QR sign-in follows
    what the web player does today, as public clients report it (NetEase's
    risk check has turned many such sign-ins away with code 8821 since
    autumn 2026): the web player's page first, the cookies a browser keeps
    for music.163.com, and the web player's `chainId` in the QR code. Code
    8821 ends the sign-in with "NetEase Cloud Music turned the sign-in away
    with a security check that Jellyfesh cannot show (code 8821: …)".
  - **No silent waiting** in either plugin: a check that gets no answer
    keeps the QR code on screen, three in a row end the sign-in with
    "Cannot reach NetEase Cloud Music: …", and any other answer ends it with
    NetEase's code and words. Each check's status goes to the log at debug
    level (never a key, token or cookie).
- **The sign-in sheet on Windows and Linux** no longer waits forever when
  the core refuses a form (the sign-in was already over, for example): it
  shows why. On Windows the waiting sentence wraps instead of running out of
  the sheet.
- **Rounded corners** (ADR-0044): a hovered or playing song row at a card's
  corner rounds with the card on macOS, in Linux's lists and on Jellyfesh
  Web, instead of drawing a second, tighter curve past it.
- **Linux:** Discover dropped the fresh page that follows the page shown
  last (ADR-0037); it now replaces the kept one.

### Security

- **Wasmtime 48.0.12** (from 48.0.11), the engine that runs source plugins
  in their sandbox: fixes RUSTSEC-2026-0691 (a nested call on an async
  fiber could let a plugin abort Jellyfesh), RUSTSEC-2026-0692 (Winch's
  table instructions; Jellyfesh compiles with Cranelift, not Winch) and
  RUSTSEC-2026-0693 (garbage collection on another thread could crash
  Jellyfesh).

## [0.1.0] - 2026-12-14

The first full release: Jellyfesh Pro unlocked with a code (AI Lyrics, AI
Sorting and Customize; everything else is free), Radio, a QR code beside
Jellyfin's Quick Connect code, download settings you can pick, the
unofficial plugins included behind Allow Unofficial Plugins, and faster
pages, covers, search and sources, with the Mac's Now Playing back in its
window, rounded corners across the apps and Linux at phone sizes
([release notes](docs/releases/v0.1.0.md); ADR-0032, ADR-0033, ADR-0034,
ADR-0035, ADR-0036, ADR-0037).

### Added

- **Jellyfesh Pro codes** (ADR-0032). Settings › Extensions › Jellyfesh
  Pro › **Enter Code…** takes a 20-character code
  (`XXXXX-XXXXX-XXXXX-XXXXX`; case, spaces and dashes don't matter) and
  checks it against the owner's signed list of code hashes on GitHub. The
  status line says whether Pro is on and when the code was last checked,
  with **Check Again** and **Remove Code…**, in all five apps and four
  languages. While the owner's switch is on, every launch checks the code
  in the background: a removed code turns Pro off, and a device that can't
  check keeps Pro for 14 days from its last successful check, then pauses
  it until a check succeeds. The check sends no code and nothing that
  identifies you; without a code, nothing is downloaded. App Store and
  Google Play builds still sell Pro through their store only.
- **The owner's controller** at the website's `/admin/` (not linked, not
  indexed): with a fine-grained GitHub token and the signing key, it adds,
  checks and removes codes, keeps encrypted notes, turns the launch check on
  and off, and publishes each change as a signed list on the `pro-codes`
  branch. The token stays in the tab's memory, or is remembered on the
  device only encrypted with the signing key. Pro stays AI Lyrics, AI Sorting and Customize; everything else is
  free.
- **Download settings you can pick** (ADR-0034), free in every app:
  - **File Names** is a name picker: the parts of each file's name as
    chips (Artist, Album Artist, Album, Title, Track Number, Disc Number,
    Year, Source, a `/` for a folder, a space, a dash or a dot), each with
    **Move Left**, **Move Right** and **Remove**, buttons that add a part,
    the live preview, and what is wrong with a name before it is saved.
    **Edit as Text** keeps the typed template for anything else, and
    **Use Default** brings the default back.
  - **Tags**: a checkbox for each tag written (title, artist, album, album
    artist, track and disc numbers, year, genre, cover, lyrics).
  - **Lyrics and Cover Files**: **Save Cover Image** saves the album's
    cover as `cover.jpg` (or the source's format) in its folder, or named
    after the song when albums share a folder, beside **Save .lrc Files**.
    Remove Download… deletes them with the song.
- **Jellyfesh Web: Settings › Downloads**, with File Names, Tags and Lyrics
  and Cover Files. In Chrome and Edge on a computer, **Choose Folder…**
  saves downloads into a folder, in the folders their names make, with
  their lyrics and cover beside them; elsewhere the browser saves the song
  and Jellyfesh offers its lyrics and cover one click each.
- **A QR code beside Jellyfin's Quick Connect code** (ADR-0036). Sign In
  with QR Code shows the code as before and, under it, a QR code of your
  server's Quick Connect page with the code filled in: scan it with your
  phone, sign in to your Jellyfin server there, then approve. Your phone
  must reach the server at the same address as this device, so a server
  you reach as `localhost` gets no QR code. In all five apps and in
  `jf`, with the same words in English, Japanese and Chinese. The code
  still works in any Jellyfin app.
- **Plugin API 1.5: `code-link`** (ADR-0036). A plugin that shows a code
  to type elsewhere can give the page where it goes, with the code filled
  in (`[qr] code_link = true`); the apps draw it as a QR code beside the
  code. The host asks once per code under the usual call limits and keeps
  only an http(s) page on the plugin's allowlist; a failure leaves the QR
  code out. Plugins for API 1.0–1.4 load unchanged.
- **Radio** (ADR-0035), free, in all five apps and four languages: songs
  like your liked songs, from your library and your sources. **Radio** on
  Favourites, or the Radio card at the top of For You, starts it from a
  liked song (your favourites and the liked songs of the signed-in sources
  that can share a queue and play here); songs like it follow, a few at a
  time, from the library (the same artists and genres) and from the
  sources, with a liked song now and then and never one you just heard.
  The player bar and the queue say **Playing from Radio**, with **Stop
  Radio**; playing something else ends it too. Offline it keeps to songs
  on the device; a source that fails rests for a while. With nothing to
  start from: "Like a few songs, then start Radio."
- **Plugin API 1.5: `similar`** (ADR-0035): songs like one of the
  plugin's own, and `content_policy.ai_processing`. Jellyfin 0.0.9
  answers a song's instant mix, Subsonic 0.0.9 `getSimilarSongs` (or sonic
  similarity where the server offers it), NetEase 0.0.11 heartbeat mode
  (not yet tried against the live service). The community NetEase and QQ
  Music plugins have nothing for one song, so Radio mixes in their liked
  songs only.

### Changed

- **Add Missing Cover and Lyrics** is now **Add Missing Tags**: with it
  on, original files gain the checked tags they lack; off, they stay byte
  for byte. Converted files get exactly the checked tags. Settings from
  earlier versions carry over, the Lyrics switch included. In every app the
  tags' checkboxes are greyed while they change nothing: at Original
  quality with Add Missing Tags off (in Jellyfesh Web, which saves
  originals, whenever Add Missing Tags is off).
- Spotify 0.0.9 declares `ai_processing = false`: AI Sorting leaves its
  songs unsorted, in a **Not Sorted** group that says why ("Spotify doesn't
  allow its songs to be used with AI."), and AI Lyrics doesn't make lyrics
  for them. Any source can say the same.
- Codes replace licence keys: the apps no longer take `JFP1-…` keys, and a
  key kept by a beta is forgotten. `jf-licence keygen` still makes the key
  pair, which now signs the list of codes (`JF_LICENCE_PUBLIC_KEYS`);
  `JF_PRO_CODES_URL` can move the list (docs/github.md).
- The privacy policy, terms of sale and licence agreement drafts, and the
  website's privacy page, describe the code check.
- **Allow Unofficial Plugins** (ADR-0033). The macOS disk image, Windows
  Setup, the Linux Flatpak, the Android APK and Jellyfesh Web include the
  unofficial NetEase Cloud Music and QQ Music plugins again, installed but
  off; the Mac App Store, Microsoft Store and Google Play packages still
  leave them out. Settings › Sources › Unofficial Plugins › **Allow
  Unofficial Plugins** (it was Allow Community Plugins) shows one warning
  the first time, the old disclosure and the download warning in one, then
  turns on every unofficial plugin, bundled or installed from a file.
  Turning one on and downloading from one ask nothing more. Off stops them
  all and keeps their accounts and settings; on again asks nothing. A
  switch an earlier version left on comes back off until the warning is
  accepted once. In all five apps, in English, Japanese and Chinese.
- The Community Plugins zip stays on the release page, for installing one
  of the plugins again after uninstalling it; its README, the release's
  text, the website and the licence agreement draft say the apps include
  them.
- `tools/release/check_bundled_plugins.py` checks that every direct
  download holds both unofficial plugins and no store package holds one: CI
  runs each app's choice with stand-in packages, the release workflow the
  real packages. `JF_EDITION` no longer changes what a build bundles.
- **Subsonic API keys say why they are refused** (ADR-0036). Enter API
  Key (OpenSubsonic `apiKeyAuthentication`, in Navidrome since 0.65.0)
  tells errors 42, 43 and 44 apart in words, each with the server's own
  help address when it gives one, and on Navidrome says where keys are made
  (Players & API keys). The key is still offered only when the server lists
  the extension and is sent as `apiKey`, never with a user name.
- **Subsonic and Navidrome: the password beside the API key.** A server
  that lists API keys (Navidrome 0.65 and later, which still take tokens)
  offers **Sign In** with your user name and password too, after **Enter
  API Key**, and its form says the key is the recommended way; until now
  such a server refused the password and asked for a key (ADR-0036 §4).
- NetEase Cloud Music (official): when NetEase gives no QR code, the
  message adds that other developers report its open platform may answer
  only NetEase's own command-line client, which Jellyfesh does not pretend
  to be (ADR-0036). QQ Music (official) keeps Enter API Key and Spotify Sign
  In in Browser: neither service lets other apps sign in with a QR code.
- Core API: `AuthStep::ShowCode` has `qr`, the page for a QR code beside
  the code (docs/core-api.md; the FFI and C# mirror too).
- Core API: `Command::AllowCommunityPlugins` and
  `SourcesSnapshot::community_warning`; `AcknowledgeUnofficial`,
  `AcknowledgeDownloads`, `PluginSummary::needs_disclosure` and
  `download_warning` are gone (docs/core-api.md). The command-line tool's
  `jf plugin install --allow-community` and `jf plugin enable` show the
  warning first (`--yes` accepts it).
- **Full releases.** A tag `vX.Y.Z` of 0.1.0 or later is published as a
  full GitHub release, marked as the latest release and built without Pro
  Preview; a tag with a pre-release part (`v0.1.1-beta.1`) is still a
  pre-release with Pro Preview, as every earlier release was. A full
  release stops before anything is built when the secret
  `JF_PLUGIN_SIGNING_KEY` (without it the official plugins would count as
  unofficial and start turned off) or the variable `JF_LICENCE_PUBLIC_KEYS`
  (without it no Pro code could unlock Pro) is missing, and names it
  (docs/github.md, "Full release or pre-release").
- **An unofficial Android APK** when the release keystore's secrets are not
  set, in place of no APK: `Jellyfesh-<version>-Android-Unofficial.apk`,
  signed with a key the release workflow makes for that build and throws
  away, never one that could pass for Jellyfesh's own. The release's text
  and the website label it and say a later version can't install over it
  (uninstall it first). v0.1.0's APK is one, for now (the owner's decision
  of 2026-12-14).
- **Check for Updates** in a full release offers only newer full releases;
  a pre-release, the 0.0.x betas included, still offers pre-releases and
  full releases.
- Pro Preview builds, which are now pre-releases and test builds, say "Pro
  features are free in this preview build." instead of naming the public
  beta, with one translation in every app; the release's text, the licence
  agreement's and terms of sale's drafts (still drafts) and docs/web.md (the
  Web download is `Jellyfesh-<version>-Web.zip`) follow.
- Once there is a full release, the website follows the newest one: its
  downloads, and Jellyfesh Web without Pro Preview unless the repository
  variable `JF_PRO_PREVIEW` says otherwise. A later pre-release changes
  neither; before the first full release the website follows the newest
  release, as before.
- The website's home page shows Radio, File Names, the QR code beside
  Quick Connect, the unofficial plugins' switch and what Jellyfesh Pro
  adds, with new pictures of Jellyfesh Web and the Linux app playing
  sample music; it no longer calls Jellyfesh a public beta, and the v0.0.7
  film goes.
- **Faster library pages** (ADR-0037; measured on a synthetic library of
  50,000 generated tracks in this repository's tests, release build, a shared
  4-vCPU cloud container, not on real libraries): Songs sorted by artist,
  album, year or length reads each page from an index, 0.15–3 ms instead of
  6–140 ms a page (deeper pages were slower); an artist's songs 0.07 ms
  instead of 4 ms for an artist with 17 songs; a playlist page with its
  hearts in two queries instead of one per entry (0.31 ms instead of 0.51 ms
  for 100 entries); a 5,000-song playlist's length 6.7 ms instead of 10.4 ms.
- **Faster covers:** making a library thumbnail (20–90 ms for a large cover)
  no longer holds up the app's other queries, the same thumbnail asked for at
  once is made once, and a smaller size is made from a larger one already
  made. On macOS, covers are asked for on a queue of their own.
- **Faster search:** each source's songs show as soon as they come, instead
  of after its albums, artists and playlists, and a search typed after a
  pause no longer waits for the one before it (three local mock sources
  answering in 150 ms each, debug builds: first rows after 255 ms instead of
  717 ms; a search typed 250 ms after another, 258 ms instead of 1,077 ms).
  The same words searched again within a minute show the sources' last
  answers at once while they answer again. Jellyfesh Web shows each kind as
  it comes and drops the waiting calls of an older search too.
- **Faster sources after a start:** the apps keep each plugin compiled, so a
  plugin's first call after a launch takes 1–4 ms instead of 0.13–0.6 s (the
  release plugins, measured in this container); the files are signed with a
  key in your keystore and only those are loaded.
- **Faster Discover:** a source's Discover page shows the page it showed
  last at once, then the fresh page when it differs, offline too (a local
  mock source answering in 150 ms, root and six folders: 0.9 ms instead of
  1.07 s on a visit again); kept as
  each source's terms allow (in memory only where a service asks that
  nothing be kept, and never longer than it allows).

### Fixed

- Covers that a source gives for a size (Subsonic, Navidrome) are no longer
  shown blurry on an album's page or Now Playing after a small row loaded
  first: a larger size is fetched again at that size.
- Opening a library song's or album's details no longer holds up the core
  while its large cover is made.
- For You and the sources' likes and playlists no longer write anything of
  a source whose terms ask that nothing be kept (`library_storage = "none"`:
  Spotify, the official QQ Music plugin) to disk: it stays in memory for the
  run, and what an earlier version wrote for it is deleted at the next start.
  Nothing of a source is shown past the time its terms allow
  (`metadata_ttl`).
- macOS: Now Playing's Library button, its Lyrics, Queue and Info control
  and its dock are in the window again over the Artwork and Blurred Cover
  backdrops, which laid them out as if the window were as tall as it is
  wide (above its top and below its bottom), and in narrow windows, where
  the pages under Now Playing could widen it past the window's sides. Now
  Playing also has the mini player button at its top right, as on Windows,
  the heart beside the title for files' and sources' songs as well as the
  library's, and Get Info in its Info pane.
- Rounded corners: segmented controls (Lyrics, Queue and Info; Artwork and
  Misty) are capsules with capsule chips in every app, as on the web; the
  Mac's capsule player has round ends and a round cover, and its
  Appearance pictures nest on the radius scale; Linux's player bar gives
  its cover and open area the other apps' 12 and 16 px; Windows' Add a
  Source rows and source cards take r-md and r-xl instead of 10 px; and
  Android's notices are capsules; Linux's phone layout gives Now Playing's
  dock card the web's and Android's 32 px corners instead of 24.
- Converted MP3 downloads (and WAV) get their lyrics in the tags: ID3v2
  keeps unsynced lyrics as USLT, which Jellyfesh did not write before.
- Linux: at phone sizes Home, For You, Discover, Search and the album,
  artist and playlist pages have the web's 16 px gutters, and a settings
  row's drop-down goes under its title rather than cut its value short;
  Tab reaches the Theme and Backdrop pictures and stops once on each
  accent swatch; a playlist's page ends with its songs and minutes; the
  player bar's shadow falls outside it; Now Playing's lyrics fade out at
  the bottom too, with no flash of their scrollbar at each new line, and a
  narrow Now Playing's dock card stays put from tab to tab.
- Linux: a 360 px window fits a source's Discover page, with Accounts and
  Browse beside its name or under it, two covers to a grid shelf and its
  problem said in full, as well as the Playlists page's two buttons and a
  source's sign-in rows in Settings › Sources; the library's lists keep to
  a phone's 16 px gutters, and a phone's rows of pill tabs scroll to show
  the chosen one; Settings' rows of pictures, swatches and sliders take no
  Tab stop of their own; a list's footer gives just the songs when no
  length is known, and hours from an hour on, as the web's does; the
  mini-player has one edge and one shadow; and keys or a finger scrolling
  the lyrics pause their following, as the wheel does.

### Security

- serde_json 1.0.157 (RUSTSEC-2026-0649 and -0650). Both advisories need
  serde_json's raw JSON values, which only Jellyfesh Web's plugin workers
  build in; the apps were not affected.
- serde 1.0.230, as 1.0.229 was yanked from crates.io (cargo-deny refuses a
  yanked version).

## [0.0.10] - 2026-12-06

A public beta with several accounts per source, For You, CSV playlists, AI
Sorting (Pro), Master and Hi-Res, downloads from community plugins, the
Blurred Cover backdrop, Misty 1.2 and faster searches across sources, and
fixes for the gaps left in v0.0.9
([release notes](docs/releases/v0.0.10.md); ADR-0028, ADR-0029, ADR-0030,
ADR-0031, docs/ui.md v0.0.10).

### Added

- **Several accounts per source.** Add Account…, switch between them and
  sign out of each, on the source's page and in Settings › Sources. Each
  account keeps its own likes, playlists and sign-in; settings stay per
  source.
- **Master and Hi-Res** in the quality menu and Settings › Playback, where
  a source offers them (plugin API 1.4, whose new `streaming` export older
  plugins don't need). QQ Music (Unofficial) and NetEase Cloud Music
  (Unofficial) map them to their own tiers.
- **Downloads from community plugins**, of songs the account can already
  play, after a one-time warning per plugin. Previews and protected files
  are refused, and nothing is ever decrypted.
- **For You**: each signed-in source's recommendations (QQ Music, NetEase
  Cloud Music and the unofficial NetEase and QQ Music plugins), then
  "Because You Played {artist}" from your recent plays.
- **CSV playlists**: Import Playlist… reads CSV files, including other
  services' exports, and finds each song by its link, ISRC, title and
  artist, or a search of your sources; Export Playlist… writes CSV.
- **AI Sorting** (Pro): group a playlist by language, singer, style or
  mood on the device, then sort it or make a playlist for each group. The
  text model is downloaded once and checked. Jellyfesh Web groups by
  language, singer and tagged style; it has no text model, so mood and
  style guesses need the apps.
- **What {Service} Gives Jellyfesh** at the end of each source's page.
- **The sources' liked albums and followed artists** on Albums and
  Artists, as on Favourites.
- **Now Playing Backdrop: Blurred Cover**, the cover blurred and kept
  readable, drawn once per song.
- **Panel Material** (Settings › Appearance): menus and popovers on a solid
  or frosted surface.
- **A community plugin update notice** when the release's Community
  Plugins hold a newer version.
- The player bar keeps the **heart**, and its **artist and album open their
  pages**; every song row shows the heart.
- **Add to Playlist… on a source's albums and playlists** in every app
  (macOS, Linux and Android gain it; Windows now asks the core instead of
  paging through the source itself). One core command adds a whole
  collection; a remote source's (Spotify) is refused.
- **Open in {Service} on queue rows**, from links the core now gives queue
  entries.
- **Queue and Downloads rows open the full song menu** on Windows.
- **NetEase Cloud Music in Add a Source** ("Your NetEase Cloud Music
  account").

### Changed

- **Misty 1.2**: the sidebar is Mist glass, menus open on the Panel
  Material, each surface has one edge and one shadow, the current place and
  the playing row take the artwork's accent, and going back focuses what
  opened the page.
- **The player bar makes room for the title**: below 1,100 px the volume
  folds into its button, then the mini player button moves into More,
  before Lyrics and Queue fold.
- **Searching several sources is about twice as fast**: the plugin host
  runs 8 calls at once instead of 2, so a slow source no longer holds back
  the others.
- **Which sources a search asks** is now one rule in the core
  (`PluginSummary.searchable`), which Windows reads instead of keeping its
  own copy.
- macOS shows why a source with a tab of its own failed, on Search's All
  tab.
- Linux: the player bar's buttons take the web's sizes, so the title keeps
  its room; right-click no longer prints a GTK warning.

### Fixed

- Linux: a page's last row scrolls clear of the fade above the player; the
  quality badge stays whole in a narrow Now Playing, where the volume slider
  steps aside first; at phone sizes a playlist's header scrolls away with
  its songs, Settings fits a 360 px window, Discover pages have the other
  pages' padding and an artist's initials stay round; icon-only buttons are
  centred.

### Security

- wasmtime 48.0.11, which fixes 14 advisories in the engine that runs
  plugins (RUSTSEC-2026-0633 to -0643 and -0646 to -0648), such as ways
  for a plugin to crash the host, overflow its stack or outrun its fuel.

## [0.0.9] - 2026-11-29

A short public beta that fixes what v0.0.8's first days showed: the player
bar, play buttons and right-click menus on rows and cards, a source's songs
everywhere, NetEase Cloud Music search, Favourites and search for sources
not set up, and macOS Keychain prompts
([release notes](docs/releases/v0.0.9.md); ADR-0027, docs/ui.md v0.0.9).

### Added

- **Search in NetEase Cloud Music** (the official plugin): songs, albums,
  artists and playlists, using the open platform paths that public
  clients use. Albums and artists open to their songs. Not yet tested
  against the live service.
- **A play button and More on every song row**, on hover or keyboard focus
  (always on phones), and on album and playlist cards.
- **Right-click menus** on rows and cards in every app and the web. Long
  press opens them on touch screens.
- A source's songs offer **Go to Album, Go to Artist and Open in
  {Service}** wherever they show: Home, Favourites, playlists and the
  queue, not only in search and browse.

### Changed

- **The player bar never overlaps itself.** Every line keeps to its column:
  the title and translation end with "…", and the sung line fades at its
  column's edge. The title gets room before the scrubber grows, so a
  window around 1000 px wide still shows a readable title. The scrubber
  shows keyboard focus by thickening, never with the system's focus ring.
- **Favourites** names a signed-in source whose likes came back empty
  ("Nothing liked in {Service} yet.") and says why one failed.
- **Search asks only sources that are ready**, so a source you haven't set
  up no longer shows an error in the results. A source's own words show
  without a code's prefix ("invalid input: …").
- **macOS keeps every sign-in in one Keychain item**, read once per run.
  After an update, macOS asks at most once, instead of once per saved
  sign-in and again on later requests. A Developer ID signature would
  remove the prompt entirely.

### Fixed

- NetEase Cloud Music: a liked-songs answer the plugin cannot read is now
  an error with its reason, not an empty Favourites.

## [0.0.8] - 2026-11-27

The third public beta: one layout in every app (Jellyfesh Web's), sound
quality in the player bar, a mini player above other windows, search by
source, your sources' likes and playlists, downloads from your own servers,
and fixes for covers on Home, source playlists, Shuffle and Android 17
([release notes](docs/releases/v0.0.8.md)).

### Added

- **One layout** (ADR-0023): the macOS, Windows, Linux and Android apps
  take Jellyfesh Web's floating sidebar, phone tabs, pages and Settings
  page, natively. 68 reference screenshots of the web are the
  specification.
- **Streaming quality** (ADR-0026): Auto, Lossless, High, Normal or Low,
  one setting in the core for every app, with a quality badge and menu in
  the player bar and Now Playing.
- **The mini player** (ADR-0026): above other windows on macOS, Windows,
  Linux (X11) and in the web (Document Picture-in-Picture), and
  picture-in-picture on Android when turned on.
- **Your sources' likes and playlists** on Favourites and Playlists
  (ADR-0024). Live, read-only, kept on the device, with Save as Playlist….
- **Search by source**: tabs for All, Library and each source, every kind
  with Show More. Spotify and QQ Music get tabs of their own.
- **Downloads** from Jellyfin and Navidrome/Subsonic servers that allow
  them (ADR-0025):
  - folder, quality, file-name template, tags, Pause on Metered
    Connections;
  - a resumable queue in the core;
  - offline playback and the Downloaded mark.
- **Plugin API 1.3**: the `library` and `download` exports, and
  `content_policy.qualities`.
- Jellyfesh Web: hearts, playlists (with M3U8 import and export), Recently
  and Most Played, kept in the browser.
- Android 17: the Local Network permission before connecting to a server on
  the home network. Android 8 and 9 ask once for storage access before the
  first download.

### Changed

- **Settings** is a page in the main window in every app, with Keyboard
  Shortcuts in Settings › About. The player bar floats over every page and
  has the device button and More everywhere.
- **Quality settings:** the Jellyfin, Subsonic, NetEase and community
  NetEase and QQ Music plugins lose their own quality setting. A level that
  was set carries over once.
- **Official plugins 0.0.8:** Jellyfin, Subsonic, Spotify and NetEase gain
  likes and playlists, and Jellyfin and Subsonic gain downloads. Community
  plugins 0.1.3.
- **Windows:** three Windows SDK and WinRT projection assemblies are no
  longer precompiled. The SDK projection is 24 MiB per architecture
  instead of about 55, and the installer is 152 MiB (159 MiB in
  v0.0.7).
- **Lighter:**
  - baked cover backdrops are capped at 48 MB;
  - Jellyfesh Web loads Settings on first use (about 14 KB less gzip on
    the first screen);
  - `blocking` is held at 1.6.2, cutting the idle Linux app's wake-ups
    from 2.2/s to 0.2/s; a `deny.toml` ban keeps 1.7 out;
  - a measurement test for the core's publishing cost, run with
    `cargo test -p jf-ffi --test cost -- --ignored`.

### Fixed

- **Covers missing from Home's Recently Played** (and Most Played,
  Favourites and the restored queue):
  - songs played from a server kept no picture;
  - listed covers worked only until a restart;
  - folder art wasn't used for song rows;
  - WebP and GIF covers couldn't be read.
- **Source playlists:**
  - Spotify never chose a device, so nothing played;
  - NetEase and Spotify playlists could be fetched as albums;
  - playback waited for every page;
  - Shuffle always started on the first song.
- **Android 17** could not reach Jellyfin or Navidrome servers on the home
  network.
- **Jellyfesh Web:** Delete Playlist… and Delete These Lyrics did nothing.
  Search left the library out and mixed sources that forbid it.
- **Windows:** search cleared every source's results on each source's
  update.

### Security

- `cookie` 0.18.3 (RUSTSEC-2026-0594). Jellyfesh's plugin cookie jars use
  no private cookies and were not affected.

## [0.0.7] - 2026-11-22

The second public beta: AI Lyrics, Customize and Jellyfesh Pro (free
during the beta), a Discover page for every source, Get Info, comments,
a word-by-word lyrics bar and Desktop Lyrics, a Windows app that starts,
and one download per platform ([release notes](docs/releases/v0.0.7.md)).

### Added

- **AI Lyrics** (Pro, ADR-0019): word-timed lyrics for songs without
  lyrics, and timing for plain lyrics; on the device with whisper.cpp and
  an open Whisper model downloaded on request, or online with the
  person's own OpenAI, Groq or self-hosted key after they agree to send
  the song.
- **Customize** (Pro, ADR-0020): corners, glass, aurora, typeface, text
  size, density, lyrics style, sidebar and Home order, three Now Playing
  layouts and three mini-player styles, applied live.
- **Jellyfesh Pro** (ADR-0021): Pro Preview during the beta; store
  purchases (StoreKit 2, Microsoft Store, Play Billing 9) and offline
  licence keys (`jf-licence`, `tools/jf-licence`); Settings › Extensions.
- **Discover** for every source and the library, **Get Info** with a
  quality label decided by the core, **comments**, and artist and album
  pages for source items (ADR-0022).
- The **lyrics bar** and **Desktop Lyrics** in every app, from one timing
  helper with contract vectors; NetEase (unofficial) word-by-word lyrics.
- **Plugin API 1.2**: maker, appearance, discover, details and comments
  exports; audio and speech imports with consent; settings schema profile
  1.2 with translations.
- `jf-speech`, `jf-relay` (a relay you run yourself for Jellyfesh Web),
  Check for Updates for direct downloads, draft legal texts in `legal/`,
  store packaging and signing set-up, `docs/parity.md`.
- A 70-second film of the public beta on the website's home page
  (simulated screens with sample content; sources in `marketing/promo`).

### Changed

- Releases carry one file per platform, a community plugins zip and
  `SHA256SUMS.txt`; Windows ships as one installer for x64 and Arm64.
- Commercial builds leave out the unofficial community plugins; store
  builds run only their bundled official plugins.
- Covers of source items come through the core in every app.
- The five apps share the same sign-in steps, source pages, words and
  empty states; Jellyfesh Web gained a design and motion pass.
- Official plugins 0.0.7 (Discover and details); community plugins 0.1.2.
- whisper.cpp builds are portable by default (`GGML_NATIVE=OFF`).

### Fixed

- Windows: the app closed at start on every PC since v0.0.4 (resources
  read before WinUI loaded them), and three more start-up faults; the
  core no longer needs the Visual C++ runtime.
- Covers missing after signing in to an account.
- Resume Playback did nothing on macOS, Windows and Android; Play and
  Shuffle stopped part-way through large libraries.
- NetEase Cloud Music's liked songs showed empty; word sweeps never
  animated in Jellyfesh Web; late media answers could change the theme
  after the queue ended.

### Security

- wasmtime 48.0.10, which fixes this week's advisories.
- url 2.5.9 (RUSTSEC-2026-0592): a deeply nested `blob:` URL from a plugin
  or a server could overflow the stack and close the app or the relay.
  Requests, redirects and artwork downloads also refuse anything but http
  and https before an origin is checked.

## [0.0.6] - 2026-11-17

The first public beta: the Luminous design in every app, official plugins
for QQ Music, Spotify and NetEase Cloud Music, Apple Music prepared on
macOS, and item links and remote playback in the core
([release notes](docs/releases/v0.0.6.md)).

### Added

- **Official plugins:** QQ Music (official API; search, charts, daily picks
  and playlists, opening in QQ Music), Spotify (beta; remote control of
  your own devices with your own Client ID) and NetEase Cloud Music (beta;
  your playlists, streamed, with your own open-platform credentials). QQ
  Music and Spotify are in Add a Source.
- **Open in {Service}** for every item whose source declares a link, in
  every app; items that cannot play in Jellyfesh open their link as their
  main action.
- **Remote playback:** playing a remote source's songs starts a remote
  session that the player bar, mini-player and Now Playing follow, with
  Playing on {Device}, a Devices picker, the device's volume and Stop
  Controlling (the core's `Remote` slice and `Command::Remote`).
- **Apple Music on macOS** through MusicKit, offered only in builds signed
  with Jellyfesh's MusicKit identity (not this release's builds).
- **Plugin API 1.1:** the `remote` interface, `[links]`, RSA signing with a
  key kept in the keystore, and a fixed OAuth redirect port; 1.0 plugins
  load unchanged.
- `ExternalPlayer` in the core and the FFI, for players an app provides.
- **Sign in with just your account:** the unofficial NetEase Cloud Music
  and QQ Music community plugins (QR-code sign-in) are bundled with the
  apps, installed when you allow community plugins; Spotify release builds
  sign in through Jellyfesh's own Spotify app, with the setting Your Own
  Client ID for everyone else.

### Changed

- **The Luminous design** in the macOS, Windows, Linux and Android apps,
  Jellyfesh Web and the website: a stronger aurora at the artwork's hue,
  floating glass panels, Now Playing as a stage with 40-point lyrics and
  one control dock, 48-point page titles and lifted covers; new token
  values and `field.aurora-strength`.
- The bundled Subsonic and Jellyfin plugins are 0.0.6, built with plugin
  SDK 1.1 (still installable in v0.0.5).
- `rsa` 0.10.0, which fixes RUSTSEC-2023-0071.
- Bundled community packages wait, without an error, until community
  plugins are allowed (ADR-0012 amended).
- This changelog follows Keep a Changelog.

### Fixed

- Linux: switching to dark left Now Playing on the light backdrop.
- Android: songs that cannot play showed "File not found" instead of their
  reason.
- Search lists on Linux started at the wrong song when some rows could not
  play.

## [0.0.5] - 2026-11-15

One app on five platforms, a music library and plugin installs in
Jellyfesh Web, Add a Source everywhere, and the fixes from the first CI
builds of the macOS, Windows and Android apps
([release notes](docs/releases/v0.0.5.md)).

### Added

- **Add a Source** in every app: pick Jellyfin, Navidrome or another
  Subsonic server, enter its address and sign in (`jf_plugin_model::presets`,
  `Command::ConnectSource`); the Sources page lists Your Sources and opens
  Sources Settings….
- **Jellyfesh Web:** a library of the person's own folders
  (`jf_web::library`, by `jf-library`'s rules), and installing and
  uninstalling plugins from `.jfpkg` files (transpiled in the browser).
- **Core:** `jf_plugin_model::install`, the install rules shared with the
  web; `eq_presets()` through the FFI.
- Missing features filled in across the apps: Play, Shuffle and sort menus
  with Descending, Most Played, More menus on album, artist and playlist
  pages, Go to Artist, playlist import and export on Android, equalizer
  presets from the core with Preamp and Reset to Flat, one sign-in button
  per method on Windows, Ctrl+F for Search.

### Changed

- **One UI** (`docs/ui.md`): the same places, Settings sections and groups,
  words (Title Case everywhere, Windows included), confirmations and keys in
  the macOS, Windows, Linux and Android apps and Jellyfesh Web, each in its
  platform's look; Jellyfesh Web takes the apps' layout.
- Official plugins 0.0.5, with Title Case labels.

### Fixed

- A server address typed on macOS was saved only after pressing Return.
- Settings forms listed a plugin's settings alphabetically instead of in the
  plugin's order.
- Windows reported a missing music folder as a generic error.
- The first CI builds of the macOS and Android apps, and tests that failed
  now and then.

## [0.0.4] - 2026-11-13

Jellyfesh Web, a design pass on every app within Misty, and one-command
publishing on GitHub ([release notes](docs/releases/v0.0.4.md)).

### Added

- **Jellyfesh Web** (`platforms/web`, `core/jf-web`): Jellyfesh in the
  browser for Subsonic, Navidrome and Jellyfin servers, with Now Playing,
  word-timed lyrics, the queue, search, browse, sign-in and dropped files,
  in four languages; the core's logic compiled to WebAssembly and the
  official plugins in Web Workers; installable, and on the website at
  `/app/`. Tested in Chromium only.
- **Core:** the settings `transparency`, `lyrics_size` and `lyrics_align`;
  `jf_palette::glass_alpha` with contract vectors and Swift, Kotlin and C#
  ports; `jf-plugin-model`, the plugin host's wasmtime-free half.
- **Publishing:** `tools/release/push-to-github.sh` and `docs/github.md`;
  `web.yml` (Jellyfesh Web's tests and the GitHub Pages deploy);
  `release.yml` builds `jellyfesh-web-vX.Y.Z.zip` and redeploys the site.

### Changed

- **Design pass (all apps):** a straight progress line with a hover thumb
  instead of the wave; a player bar for wide windows; Now Playing and
  library motion; Appearance settings with accent swatches and a hue
  slider, transparency, lyrics size and alignment.
- `jf-session`'s SQLite store moved behind a default feature.

### Fixed

- A seek while paused could show the old position until the next update.
- The third-party notices left out the crates inside the bundled plugins.
- A core test depended on playback speed.

## [0.0.3] - 2026-11-10

The native apps, online sources through sandboxed plugins, and the
everyday features of a music player ([release notes](docs/releases/v0.0.3.md)).

### Added

- **Apps:** Linux (GTK 4, libadwaita), macOS (SwiftUI), Windows (WinUI 3,
  .NET 10) and Android (Jetpack Compose).
- **Online sources:** the plugin host (wasmtime, WIT, sandbox and limits,
  signed packages, community disclosure), official Subsonic/OpenSubsonic and
  Jellyfin plugins bundled in every app, unified search, browsing,
  streaming, sign-ins in the system keystore, the plugin SDK and
  `jf-plugin`.
- **Playback:** crossfade with album continuity, switching output devices
  while playing, HTTP streaming, M4A/AAC gapless, Opus.
- **Library:** playlists with M3U8, favourites, play statistics, artist
  pages, thumbnails, folder watching.
- **Bindings:** UniFFI Swift and Kotlin, a C ABI with C#, drawing-time ports
  with contract tests, design tokens for every platform.

### Fixed

- A track could play and count twice when playback ran ahead of the core.
- A fixed hue now colours every app.

## [0.0.2] - 2026-11-06

Fixes from testing through a real audio output, and exact, cheap animation
of progress and lyrics ([release notes](docs/releases/v0.0.2.md)).

### Added

- `DisplayClock` and `LyricTimeline::next_change` for every app;
  lyrics-cursor contract vectors.
- A `jf play` live view with a word sweep in the artwork's accent colour, a
  translation line and a progress bar, redrawn only on change.
- The device check (and the CI `audio` job) measures lyric sync.

### Changed

- Lyrics appear within about 10 ms of being heard (0.0.1: up to 0.9 s early
  or 84 ms late).

### Fixed

- The end of the last track was cut.
- The playback clock started before the output did, running ahead and
  jumping back at each start.
- Recoverable output reports stopped playback; a real output failure hung
  instead of stopping cleanly (Play now reopens the output).

## [0.0.1] - 2026-11-06

First code release: the Rust core and `jf`, a command-line player
([release notes](docs/releases/v0.0.1.md)).

### Added

- **Engine:** decoding, ReplayGain, resampling, a 10-band equalizer,
  limiter and volume to an audio device, a WAV file or nowhere;
  sample-exact gapless joins; the playback anchor.
- **Library:** SQLite catalogue, incremental scan, tags, artwork cache,
  embedded and sidecar lyrics, search including short CJK queries.
- **Lyrics:** LRC, enhanced LRC, TTML and WebVTT with golden tests; cursor
  lookup.
- **Colour:** Misty themes from one hue, the artwork's hue, baked backdrops
  with guaranteed text contrast; tokens generated for Rust.
- **Session:** queue, shuffle, repeat, history, saved and restored.
- **Core and CLI:** the `jf-core` facade and `jf` (`scan`, `roots`, `ls`,
  `search`, `play`, `queue`, `lyrics`, `theme`, `devices`).

## [step-0.5] - 2026-11-05

### Added

- App icon decided (variant B; Ice light and Steel dark by default; ten
  colours in Settings → Appearance → App Icon; ADR-0017).
- Spaced capitals as the formal wordmark, and three home-page wordmark
  options (`design/brand/`).

## [step-0.4] - 2026-11-05

### Added

- Icon round 4: variant B in ten colour combinations
  (`design/icons/round4/`).
- Six wordmark options with horizontal and stacked lockups.

## [step-0.3] - 2026-11-05

### Added

- Icon round 3 with simplified 16/32 px masters (`design/icons/round3/`).
- Four control styles within Misty (`docs/design-controls.md`).

## [step-0.2] - 2026-11-05

### Added

- The owner's Step 0 answers (`docs/step-0/README.md`) and ADR-0016
  (distribution, unsigned builds, licence policy, versions and archives).
- Icon round 2 and the Now Playing style comparison.

### Changed

- Apple Music (ADR-0010) and Spotify (ADR-0011) deferred until developer
  accounts exist.

## [step-0.1] - 2026-11-05

### Added

- The first Step 0 package: architecture overview, 15 decision records,
  online sources report, risk register, milestone plan, repository layout,
  lyrics model, proposed design tokens on Misty 1.1 and five icon concepts.

[Unreleased]: https://github.com/ZodiaCALs/Jellyfesh/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.2.0
[0.1.2]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.1.2
[0.1.1]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.1.1
[0.1.0]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.1.0
[0.0.10]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.10
[0.0.9]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.9
[0.0.8]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.8
[0.0.7]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.7
[0.0.6]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.6
[0.0.5]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.5
[0.0.4]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.4
[0.0.3]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.3
[0.0.2]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.2
[0.0.1]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.1
[step-0.5]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/step-0.5
[step-0.4]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/step-0.4
[step-0.3]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/step-0.3
[step-0.2]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/step-0.2
[step-0.1]: https://github.com/ZodiaCALs/Jellyfesh/releases/tag/step-0.1
