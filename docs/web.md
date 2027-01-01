# Jellyfesh Web

Jellyfesh Web is Jellyfesh in the browser. It streams and browses your
**Subsonic, Navidrome or Jellyfin server**, keeps a **library of your own
music folders**, and installs **source plugins from `.jfpkg` files**, with
the same Now Playing as the apps (artwork, both backdrop styles, lyrics that
follow every word, with translation and romanization), the queue, search,
sign-in and settings, in Luminous, the v0.0.6 design (Misty, with the cover's
colour filling the room; [ui.md](ui.md)). Since v0.0.8 its layout is every
app's (Home, Albums, Artists, Songs, Playlists, Favourites, Search, Sources,
Settings; ADR-0023, [ui.md](ui.md)). It installs as a web app, lives on the
website at `/app/`, and plays audio files you drag onto it without keeping
them.

Hearts, Jellyfesh playlists and play history are kept in the browser, with
the same rules as the apps' library.

![Now Playing in the Artwork style, dark, against the mock server](screenshots/web/now-playing-artwork-dark-desktop-mock-server.png)

The screenshots in `docs/screenshots/web/` come from the app running against
the test servers in `platforms/web/tests/mock` and a generated music folder
(invented names, generated sine tones and gradient covers), hence
`-mock-server` in their names. Since v0.0.8 they are the reference the apps
match (ADR-0023 §5): every page (Home, Albums, Artists, Songs, Playlists, a
playlist, Favourites, Search and a source's tab, Sources, an album, Settings'
Appearance and Playback, the quality menu) light and dark, on a desktop and a
phone, with Now Playing in both backdrop styles and the player bar. They
were taken from a development build, whose plugins are not signed with the
release key, so Sources shows them as Community plugins; the website's build
signs them (`.github/workflows/web.yml`, with the `JF_PLUGIN_SIGNING_KEY`
secret).

## Using it

* **Open it** at the website's `/app/` (the "Open Jellyfesh Web" link on the
  home and download pages), or host it yourself (below).
* **Install it**, if you like: Settings › About › Install Jellyfesh Web where the
  browser offers it (Chrome, Edge), or the browser's own "Add to Home
  Screen" / "Add to Dock" (Safari). It then opens in its own window and
  starts without a connection; your server still has to be reachable.
* **Add music folders**: Home → Add Music Folder…, or Settings › Library →
  Add Folder…. Jellyfesh Web reads the folder through the browser (nothing
  is uploaded), keeps what the songs' tags say in IndexedDB, and lists it
  under Albums, Artists and Songs, with Search and Home's Recently Added.
  Lyrics files beside a song (`.lrc`, `.ttml`, `.vtt`) and embedded lyrics
  are used. The library is kept between visits, but not access to the
  folders: on a later visit you pick a folder again ("Pick Folder…") before
  its songs play. Chrome and Edge could keep a folder's handle, but reading
  a kept handle back has crashed Chromium-based browsers (the Chromium the
  tests run in, and [reports for Opera](https://forums.opera.com/post/382777)),
  and that crash would come at every start, so no browser keeps one. Rescan
  Library reads new, changed and removed files; browsers do not tell pages
  when files change, so there is no Watch Folders.
* **Hearts and playlists**: the heart (in a song's More menu and on Now
  Playing) marks a favourite; Add to Playlist… keeps songs together in a
  Jellyfesh playlist (New Playlist…, Rename…, Delete Playlist…, songs
  reordered by dragging their handle or with ↑ and ↓), library songs and
  server songs alike. Both are kept in this browser (IndexedDB, with
  `jf-library`'s rules through `jf_web::collections`), as are plays, which
  give Home its Recently Played and Most Played. A server's playlist can be
  kept as a Jellyfesh playlist with Save as Playlist…. Import Playlist…
  reads an M3U or M3U8 file: a page knows no folder's place on the disk, so
  each line becomes the library song whose path ends like it (its folder's
  name, then the path in it), and lines that match nothing are left out and
  counted. Export Playlist… saves the library songs that way
  (`Music/Album/01 Song.flac`), so the file reads back in every app when
  kept beside the music folder; server songs have no file and are left out.
  CSV files import and export too (ADR-0031 §1, `jf_web::playlist_csv`):
  the page asks first, M3U8 or CSV; an import finds rows by link and by
  title and artist in the library, then searches the signed-in sources
  through its plugin workers ("Finding Songs… {done} of {total}", Cancel),
  by the core's rules and bounds. For You (ADR-0031 §2, `jf_web::for_you`)
  puts the sources' recommendations and Because You Played shelves together
  from the plugin workers' answers, the library and the plays.
  After their own,
  Favourites and Playlists show each signed-in server's likes and playlists
  (plugin API 1.3), kept for the next visit and shown with their age
  ("Updated 5 minutes ago"); they refresh when the page opens.
* **Search** has the tabs All, Library and one per source that answered.
  All shows the library's results, then From Your Sources (the sources whose
  terms allow merging, each result where its first playable copy is), then
  a link to the tab of each source that keeps its results apart. A source's
  tab lists its songs, albums, artists and playlists, each with Show More.
* **A source's long list**: Shuffle of a source's playlist, album or artist, and
  Play or Shuffle of its liked songs, ask for all of the songs first ("Loading
  Songs… 200 of 450", with Cancel). From v0.1.2 (ADR-0053;
  [busy-sources.md](busy-sources.md)) a service that is asked too often, or that
  can't be reached, is asked again by itself after a while, and the message says
  so. What came plays once that takes longer than a few seconds, and the rest
  joins the queue as it comes, shuffled in with Shuffle on. A list that ends early
  all the same says how many of its songs are in the queue and why, and goes after
  ten seconds. There is no Load the Rest: Shuffle asks for the whole list again.
  Play, Play Next, Play Last, Add to Playlist… and Save as Playlist… do not wait:
  they say at once that the service is busy, or why else there are no songs, and
  take no part of a list.
* **Quality**: the player bar and Now Playing show the playing quality; its
  menu has the format line and the levels the source offers (or why there
  are none), the same setting as Settings › Playback › Streaming Quality
  (below).
* **Mini player**: the player bar's mini player button or Ctrl+M (⌥⌘M on
  macOS) opens a small window above other windows, where the browser offers
  Document Picture-in-Picture (Chrome and Edge 116+, Firefox 151+, on
  computers). It has the apps' three layouts (v0.1.2, ADR-0049): **Card**, the
  cover with the title, the artist, the line being sung and the buttons beside
  it; **Cover**, the cover alone, whose lines and buttons show over it while the
  pointer or the keyboard is there; and **Bar**, one thin row. Each is Small,
  Medium or Large, and every length in it is the core's. Settings ›
  Appearance › Mini Player has Layout, Size and Show Lyrics Line, and so has the
  window's own menu (a secondary click, a long press or the menu key), which
  also has Open Jellyfesh and Close Mini Player. A window dragged to another
  size keeps it as Custom, and every part follows while it is dragged. A click
  on the cover brings the page's window to the front (in the Cover layout a
  double click). The window is the browser's: always above the others, with the
  browser's corners, closed with the page, and moved only by the person, so
  Shape, Keep on Top, Open When the Window Is Closed and Hide at the Screen's
  Edge are not offered. A browser lets a page size it only in answer to a
  click; without one, what is in it takes the size there is. A page has one
  such window, so it and Desktop Lyrics take turns.
* **Download**: a song from a source that allows downloads (plugin API 1.3)
  has Download in its More menu, which saves its original file, named by
  Settings › Downloads › File Names as the apps name downloads (ADR-0034):
  * into the folder chosen under Settings › Downloads › Folder, where the
    browser can save into one (Chrome and Edge on a computer), in the
    folders the name makes ("Album Artist/Album/07 Lanterns.flac"), with its
    `.lrc` and cover image beside it when Save .lrc Files and Save Cover
    Image are on;
  * otherwise through the browser's own downloads, named by the name's last
    part ("07 Lanterns.flac"), and then "Save the Lyrics and Cover?" offers
    the `.lrc` and the cover one click each (a browser saves one file per
    click without asking about multiple downloads).

  Originals stay byte for byte unless Add Missing Tags is on; then the
  media worker adds the checked tags they lack. There is no download queue
  or offline library on the web.

  From v0.1.1 (ADR-0041), while Settings › Downloads › **Ask Each Time** is
  on (it is by default), Download first opens "Download “{title}”": the
  folder (the chosen one or the browser's downloads, with Change… and Use
  Browser Downloads where the browser can save into a folder), What to
  Include (Add Missing Tags and the tags it adds, Save .lrc Files, Save
  Cover Image) and the File Names preview, starting from the settings. Its
  choices go with that song only; **Use These Settings Next Time** keeps
  them (and a folder picked there), and **Don't Ask Again** keeps them and
  turns Ask Each Time off. Its Download asks for the folder's permission in
  its own click, as before.
* **Add a source**: Sources → Add a Source (also in Settings › Sources) lists
  the services this copy's official plugins connect to (Jellyfin, Navidrome,
  other Subsonic servers); choosing one opens the sign-in below with the
  service's name and an example address. Plugins that are not signed with
  the release key are not listed there (sign in from their card in Settings
  › Sources instead).
* **The plugin guide**, **Managing Plugins** (v0.1.2, ADR-0048), opens once,
  after the welcome guide, and again with Plugin Guide… in Settings › Sources,
  Extensions and About: five short pages (what plugins are, adding a source,
  unofficial plugins, turning one on and off, installing from a file), whose
  controls are those of Settings and do the same. ← and → turn the pages.
* **Install a plugin**: Settings › Sources › Install from File… reads a
  `.jfpkg` with the native host's checks (below), refuses unofficial packages
  while Allow Unofficial Plugins is off and updates signed by another key, starts
  it once, and keeps it. Plugins for API 1.0 and 1.1 install alike. A source
  that plays on your own devices (`playback_mode = "remote"`, such as
  Spotify; ADR-0018) is refused, whoever signed it: "{Name} plays on your own
  devices, which Jellyfesh Web cannot do yet. Use the Jellyfesh app on your
  computer or phone."
* **Open in {Service}**: a source whose manifest has `[links]` (API 1.1)
  offers **Open in {Service}** (the plugin's name) for its songs, albums,
  artists and playlists: in the song menu and the More menus after Go to
  Artist, and in Now Playing's More and Info. A song that cannot play here
  but has a link opens it as its main action, next to its reason, and an
  album or playlist with nothing playable offers it instead of Play. Links
  open in a new tab, without a hold on the page (`noopener`). Uninstall… removes a plugin with its settings and
  sign-in; a bundled plugin you uninstall stays uninstalled until you install
  it from a file again.
* **Sign in**: Settings › Sources → Sign In on Subsonic or Jellyfin, or
  choose the source under Sources › Your Sources. Enter the address
  you open your server at; Jellyfesh Web checks that this page can reach it
  (see the next section) and then offers the plugin's ways to sign in:
  user name and password (exchanged once for a token; the password is never
  stored), an API key (Subsonic servers that support them), or Jellyfin's
  Quick Connect (a code you approve in another Jellyfin app, with a QR code
  of the server's Quick Connect page beside it from v0.1.0, ADR-0036). Sign Out
  deletes the plugin's tokens whatever the server answers.
* **Services that refuse browsers**: some services cannot be reached from a
  web page at all (no CORS headers, and they need headers a page may not
  set), such as those of the unofficial QQ Music and NetEase Cloud Music
  plugins. Before you sign in to one, Jellyfesh Web says so: "{Service}
  doesn't let browsers connect to it directly. Use the Jellyfesh app on your
  computer or phone, or set up a relay in Settings › Sources › Relay." With a
  relay you run yourself ([web-relay.md](web-relay.md); Settings › Sources ›
  Relay: Relay Address and Relay Token, checked when saved), that source's
  requests, streams and covers go through it. Jellyfesh doesn't run one for
  you.
* **Play files**: drop audio files anywhere on the page, or use Open Files….
  A lyrics file with the same name (`.ttml`, `.lrc`, `.vtt`) dropped with
  them is used, else lyrics in the tags. They play for this visit only and
  are not uploaded or stored.
* **Shortcut keys** are the core's ([shortcut-keys.md](shortcut-keys.md),
  ADR-0052): Space, Ctrl+→/←, Shift+→/←, Ctrl+↑/↓, Ctrl+M, Ctrl+S, Ctrl+R,
  Ctrl+P, Ctrl+L, Ctrl+U, Ctrl+F, T, Shift+R, Ctrl+, and Esc, on a Mac with ⌘ for
  Ctrl. Settings › About lists the ones there are now. With Customize (Jellyfesh
  Pro) each can be another: its **Shortcut Keys** have a row for every command
  the page has (all but Downloads), and a click on a row's key records the next
  one pressed. It works in the whole page at once while it is tried, and Undo
  takes it back. A key another command has asks first (Replace or Cancel); one
  that the browser, the system or typing needs says why it can't be used
  (Ctrl+W never reaches a page). While a row listens, no other key does
  anything. Chromium tells the page what each key types on the person's
  keyboard; elsewhere the page goes by what the key typed. Media keys, lock
  screens and system media controls work through the Media Session API.
* **Shift+R** presses the page's Refresh (ADR-0044), the button by each
  page's title. It is Shift+R because Ctrl+R (⌘R) is Repeat here; the
  browser's own reload stays on F5 and Ctrl+Shift+R (⌘⇧R).
* **Jellyfesh Pro** is unlocked with a code: Settings › Extensions › Enter
  Code…, which says what entering one sends. When the owner's list of codes
  names a Pro server (v0.1.2, ADR-0054; [sign-in-this-device.md](sign-in-this-device.md)),
  the page asks once whether this browser may sign in with it, after the
  guides and never over another sheet or Now Playing: **Sign In This Device** or
  Not Now. Nothing is sent before the person agrees. Pro stays on for 14 days
  without it, then pauses; Settings and the Pro sheet offer it again.
* Languages: English, Simplified Chinese, Traditional Chinese and Japanese,
  from the browser's languages or Settings › Appearance › Language.

## How it looks

Jellyfesh Web follows Luminous, the owner's choice for v0.0.6
([ui.md](ui.md), "Luminous"), over the controls of
[design-controls.md](design-controls.md) ("v0.0.4: the controls as built"),
after Apple Music and Windows Media Player.

![The player bar under an album, light, against the mock server](screenshots/web/player-bar-light-desktop-mock-server.png)

* **The field.** Every screen sits on the aurora at about 75 %
  (`field.aurora-strength`): four large glows at the artwork's hue, in both
  appearances, painted once (only the content column scrolls). A new song's
  colours crossfade over `dur-4`.
* **Glass.** The sidebar is a floating panel of Clear glass. Grouped
  surfaces (Settings groups, lists, source cards, the welcome) take the Mist
  tint without a blur of their own, with `shadow-1`. The player bar, the
  mini-player and the phone tab bar are Veil capsules floating over the
  content, which fades out just above them (`edge-blur.bottom-height`), so
  nothing reads through them. Live blur layers stay within the glass budget:
  the sidebar and the player bar in the library (with a cover's play button
  under the pointer, or the Transparency preview in Settings, three), the
  dock alone in Now Playing; on phones the tab bar and the mini-player, or
  the dock (the end-to-end test counts them). **Reduce Motion and
  Transparency** makes all of it solid Cloud.
* **Where the places are** (v0.1.2, ADR-0050). In windows from 761 px, Settings
  › Appearance › Layout › Navigation has them in the **Sidebar**, in a **Top
  Bar** (56 px high: the places as capsules, the search field in Search's
  place, Open Files… and Settings) or in an **Icon Rail** (the sidebar's panel,
  68 px wide, with circles and their names as tooltips). As the window narrows,
  the top bar's search field gives up width first, down to 200 px, then the
  places' names fold away, all at once. Narrower windows and phones keep the tab
  bar at the foot. **Home** is Shelves, or **Compact**: columns of small rows, as
  many as fit, at most four rows high.

  ![The top bar over a compact Home, light, against the mock server](screenshots/web/home-top-bar-compact-light-desktop-mock-server.png)

* **The opening animation** (v0.1.2, ADR-0047): the app icon draws itself over
  the window for 1.5 s while the page loads underneath, in Ice or, in the dark,
  Steel. The build writes it into `index.html` (`scripts/opening.mjs`, from the
  `opening` tokens and the wordmark's artwork), so it is in the page's first
  paint, before any script of the app's; a small script beside it reads the
  settings kept in this browser and starts it. Nothing waits for it. A click
  ends it and reaches nothing under it, a key ends it and acts; with Reduce
  Motion the finished icon fades in and out; the guides open after it. Settings
  › Appearance › Animations › Opening Animation turns it off for the next start,
  and plays it once when turned on; with Animations Off there is none. Pages
  opened with `?e2e` have none unless the address also has `&opening`.
* **The player.** In windows 900 px wide and wider, the **player bar** floats
  at the bottom of the content column: 80 px high, Veil, 24 px corners. The
  artwork (56 px) and two lines open Now Playing; in the middle the transport
  (shuffle, previous, play, next, repeat; play is its one accent fill) sits
  above the seek bar and its times; at the end, Lyrics, Queue and the volume
  (in a bar narrower than 1,100 px, a button that opens the volume above the
  bar). Narrower
  windows and phones keep the floating **capsule** (artwork, two lines, the
  play button), with its progress as a 2 px straight line along its bottom
  edge, between the ends' curves; on phones it floats above the tab bar.
* **The seek bar** is a straight line with round caps, 4 px (6 px on touch
  screens), the played part in `ink-90` and the rest in `ink-30`, elapsed
  and remaining times at its ends. It has no thumb at rest: hovering or
  focusing it thickens it to 6 px and shows a 14 px ringed thumb, dragging
  thickens it to 8 px and the times follow the thumb (touch screens: no
  thumb, 12 px while dragging). It seeks when released. Keys: Left and
  Right move 5 s, Page Up and Page Down 30 s, Home and End go to the ends;
  screen readers hear "1:23 of 3:45". The volume and the sliders in
  Settings are the same line.
* **Now Playing** is a stage: the Artwork backdrop (the core's bake) or the
  Misty field behind everything; Library (⌄ on phones) and Lyrics, Queue and
  Info float at the top; the artwork, 380 px with `shadow-3` (less in short
  windows), and the title at 32 px (`type-roles.now-playing-title`); every
  control in one floating Veil **dock**, radius 40 and 80 px high (a rounded
  card on phones): shuffle, previous, play, next, repeat, the seek bar with
  its times, the volume and More (Go to Album, Go to Artist, Open in
  {Service}). It has no device button: a browser decides where sound goes,
  and Jellyfesh Web has no remote sessions. The artwork rests at 88 % while
  paused; the backdrop crossfades between songs.
* **Lyrics** are 40 px bold at line height 1.18 where the pane is wide
  (`lyrics.line`; 28 px on phones) and move up in a cascade, each line 40 ms
  after the one above (`lyrics.stagger`). A line keeps its size, its line
  breaks and its place when it becomes the sung one: only its ink changes.
  Between two lines the one just sung stays the current one until the next
  begins; in a long pause, or one the lyrics mark as instrumental, it dims
  with the others, and nothing moves. All of a line is a button that goes
  there, its translation and romanization too: under a pointer it gets a soft
  fill around it and a little more ink, and nothing in it moves. Dragging to
  scroll or to select text goes nowhere; after scrolling away, a click brings
  the list back to the current line; Enter goes to the line with the focus.
  Lines without times do none of this. With **Gradual Change** (v0.1.2,
  ADR-0051; on, in Settings › Appearance › Lyrics) a line's colours take 600 ms
  to become the current one's and as long to stop being them, the sung part of
  a word ends in a soft edge of 0.8 em, and the lines fade over the top and
  bottom 24 % of the pane; without it 240 ms, a sharp edge and 12 %. The line
  just left is drawn as it stood while it changes, so no word jumps. The lyrics
  bar, the mini player and Desktop Lyrics have the same edge.
* **Words one by one** (v0.2.0, ADR-0059): with **Word by Word** a word fills
  while it is sung, rises by 6 % of the text's size as it begins, and the
  letters of a long note swell to 108 % and back, one after another. **Lyrics
  Look** ("Aa", in Now Playing's top bar while the lyrics show) has their size,
  font, weight and colour, these effects, and words estimated for lyrics with
  times for lines only. Its menu is 320 px wide, under its button where that
  leaves the lyrics free, else over the artwork beside them; on a phone it comes
  from the lower edge and stays lower than a sheet, so the line being sung is in
  sight. What is changed there shows at once and is kept; a weight or a colour
  asks for Jellyfesh Pro. Settings › Appearance › Lyrics has the same rows as
  looks to try.
* **Library**: page titles at 48 px (`type.text-h1`) on wide windows; covers
  with 16 px corners (`artwork.radius-grid`) and `shadow-2`, four to a row on
  a 1280 px window, lifting 4 px with `shadow-3` on hover or keyboard focus
  and showing a glass play button; album pages with large artwork, the
  artist in accent colour (it opens the artist), Play and Shuffle, and a
  footer such as "12 songs, 48 minutes"; track numbers turn into a play
  glyph on hover, and the playing song has a level glyph that moves only
  while it plays. (The servers' plugins give no genre, so album pages show
  none.) Secondary text is `ink-70` or stronger.
* **Movement** (v0.2.0, ADR-0056) is ui.md's table, in Settings › Appearance ›
  Animations: **Lively**, **Calm** or **Off**; with the system's reduced-motion
  preference or **Reduce Motion and Transparency** what changes only fades
  briefly, the lyrics jump, a line lights whole, and the aurora, the sheen and
  the level glyph stand still. "How things move", below, says how it is made.
  While music plays the aurora drifts very slowly (two minutes each way, a
  transform of its own layer), resting where it is when the music stops. Pages
  keep where they were scrolled to: one opened anew starts at its top, going back
  finds the one below as it was left, and pressing the place that shows brings it
  to its top.
* **Contrast** (WCAG AA) on the stronger field, checked with the core's
  themes for every tenth hue in both appearances, with the field sampled
  across a 1280 × 800 window as the page paints it and the glass at the
  default and the clearest Transparency: `ink-90` at least 10:1, `ink-70`
  at least 5.8:1 (6.0:1 on the bare field), accent text at least 4.58:1 on
  the field and 4.66:1 on Veil and Mist, and 4.7:1 on its soft fill (the
  current place in the sidebar); on the Artwork backdrop's lightness band
  `ink-70` keeps 5.7:1 (light) and 6.6:1 (dark). The lyrics' sung lines
  (`ink-30`, large text) stay below 3:1 by design, as in v0.0.5.

**Settings** has the apps' sections, one at a time: Appearance, Playback,
Library, Downloads, Sources, Extensions and About ([ui.md](ui.md)). **Settings ›
Appearance**, where every change shows at once (the hue and transparency
sliders while they move). Looks are tried, with Keep and Undo in a bar at the
page's top (ADR-0046); the rows marked "at once" are kept as they are chosen:

| Setting | Choices |
| --- | --- |
| Theme | System, Light, Dark, with small previews |
| Animations | Lively, Calm, Off; Opening Animation, a switch; at once |
| Accent Colour | Follow the Artwork; or one of ten swatches (hues 250, 210, 180, 150, 120, 60, 30, 0, 330, 290) or any hue on the Custom slider |
| Transparency | Solid … Clear, 50 % by default (the glass tints' alpha, from the core's `glass_alpha`), with a live preview |
| Reduce Motion and Transparency | Solid glass and no movement; at once |
| Layout | Navigation: Sidebar, Top Bar, Icon Rail; Home: Shelves, Compact, with small pictures (Navigation only where a window can be wider than 760 px) |
| Now Playing Backdrop | Artwork, Blurred Cover, Misty or Fluid (Pro), with previews |
| Lyrics Size | 60 % to 200 %, in steps of 5 |
| Font | Same as the App, System, Rounded, Serif, Monospaced, or one of the device's |
| Weight, Colour (Pro) | Regular to Heavy; the artwork's, the accent's, eight swatches or any other |
| Word by Word | A switch, with Words Rise, Long Notes Grow and Estimate the Words |
| Lyrics Alignment | Start, Centre |
| Show Translations, Show Romanization, Gradual Change, Show Lyrics Bar | Switches |
| Desktop Lyrics | A switch, where the browser has such windows; at once |
| Mini Player | Layout, Size and Show Lyrics Line, where the browser has such windows; at once |
| Language | System, English, 简体中文, 繁體中文, 日本語; at once |

The apps' app icon picker has no counterpart here: an installed web app
takes its icon from the manifest.

![Settings, Appearance, dark, against the mock server](screenshots/web/preferences-appearance-dark-desktop-mock-server.png)

### The controls

Every control is one of a few kinds, and a kind has one shape and one size
wherever it stands ([ui.md](ui.md), "Buttons (v0.1.2)"): with words a
capsule, with only an icon a circle, a few choices side by side a capsule in
a capsule track, as far from its edge on every side. The kinds are the
classes of `platforms/web/src/controls.css`. A component chooses one, places
it and may give it a colour; it never sets a control's corners, height,
padding or icon size itself. A row, a tile or a link that can be clicked is
not a button to the eye and keeps its surface's corners.

| Kind | Class | With a mouse |
| --- | --- | --- |
| Button on a page (Mist), a card or a sheet (`quiet`); a view's main action (`primary`) | `.pill` | 36 px high, at least 96 px wide, 18 px at the sides, 13 px semibold |
| The same in a row, a notice or a heading | `.pill.small` | 28 px, 12 px at the sides, 12 px semibold |
| The same on Now Playing | `.pill.on-stage` (Veil) | 40 px |
| A smaller choice in a card or a field (a part of a name, Descending) | `.chip` | 36 px, 14 px at the sides |
| The same in the mini player's menu | `.chip.small` | 28 px, 12 px at the sides, 12 px semibold |
| A place in the top bar | `.place-button` | 36 px, 12 px at the sides, 13 px, semibold while it shows |
| Back to the page before | `.back-button` | 40 px |
| Icon button: Now Playing's previous, next and heart | `.icon-button` | 44 px |
| … in the player bar, Now Playing's top bar and dock, on a cover | `.in-bar` (`.on-stage`, `.on-cover`: on Veil) | 40 px |
| … beside a page's buttons (Refresh, More) | `.in-page` | 36 px |
| … a row's heart | `.in-row.heart` | 32 px |
| … in the mini player | `.in-mini` | `--size` and `--glyph`: the core's, for the window's size |
| … in rows, cards and notices, and what closes a small window | `.in-row` | 28 px |
| Play and pause in the players | `.play-button` | `--size`: 44 px, 54 px in the dock, the core's in the mini player |
| A few choices side by side | `components/Segmented.svelte` (`.segmented`) | 36 px, 40 px on Now Playing, 3 px inside its track |
| Tabs | `.pill-tabs` | 44 px, 4 px inside their track |
| A choice from a list | `components/Select.svelte` (`.select`) | 36 px, with a chevron |
| Words to type; words to search for | `.text-field`; `components/SearchField.svelte` (`.search-field`) | 44 px, with `r-md` corners; a capsule of 36 px, 48 px on the Search page, with Clear |
| On and off; one of several; how far | `.switch`, `.checkbox`, `.progress` | 32 px, 20 px, 4 px |

Under a finger (`pointer: coarse`) every button is 44 px high. A view has at
most one accent-filled button, its main action. A button that deletes has
its words in the danger colour; one that is on is accent-soft with accent
text. A page's heading (`.title-row` in `app.css`) has the title, then the
page's tools (Play, Sort), then Refresh at its end; where there is no room,
the tools take a line of their own. The icons lie on a 24-unit grid with 3 units of room
around the drawing, so their boxes are a third larger than the sizes in
ui.md, which are the drawings'. Nothing keeps the browser's own look: lists
open on the Panel Material where the browser lets a page draw them (Chrome
and Edge 135), and on the system's list elsewhere. With the system's forced
colours, switches, checkboxes and lists are the browser's own again.

`tests/e2e/controls.spec.ts` opens every page, sheet, menu, pane and small
window, on a computer and on a phone, and `tests/e2e/shapes.ts` measures
every control there against this table. A new kind of control goes into both.

## Browsers

Current versions of **Chrome, Edge, Firefox and Safari**, on desktops and
phones. The oldest that have everything it uses are Chrome and Edge 114,
Firefox 125 and Safari 17 (the Popover API is the newest of them; it also
needs WebAssembly, Web Audio, Web Workers, IndexedDB and, on https,
WebCrypto and service workers).

Tested: **Chromium 153** (Playwright 1.63.0's headless shell), with the
end-to-end tests below. Firefox, Safari and phones have not been tested yet.
Two things to watch there: Safari's handling of media requests answered by a
service worker (used for Jellyfin streams, see "How streams load") and its
support for Ogg formats.

A few touches need newer browsers and are simply left out by older ones:
the theme crossfade needs `CSS.registerProperty` (Firefox 128, Safari 16.4;
elsewhere colours change at once, and the letters of a long note light
together), the play and pause morph needs the CSS `d` property (not in Safari,
which swaps the glyphs), and menus and sheets grow in where the browser has
`@starting-style` and `transition-behavior` (Chrome and Edge 117, Safari 17.5,
Firefox 129; elsewhere they are there at once). The springs are CSS `linear()`
curves (Firefox 112, Safari 17.2; Misty's Fluid curve stands in). The lists the
system draws keep their own movement, except where the page may draw them
(Chrome and Edge 135). Saving downloads into a
chosen folder needs the File System Access API's folder picker (Chrome and
Edge 86+ on a computer); elsewhere downloads go to the browser's own
downloads folder, without folders.

## Connecting to your server

A web page may only talk to another server when that server allows it, and
an https page may not talk to an http server at all. Jellyfesh Web tells
you which of these stands in the way when you enter the server's address,
and again if a request fails later, instead of a generic error.

### Cross-origin requests (CORS)

Jellyfesh Web runs on one origin (for example `https://jellyfesh.example`)
and your server on another (`https://music.example.com`). Browsers send
such requests only when the server's answers carry CORS headers that allow
the page's origin. The message reads "The server answered, but it does not
allow requests from …" when they are missing.

Whether your server sends them depends on the server and its configuration.
Two ways to make it work:

1. **Serve Jellyfesh Web from the same origin as the server**, behind the
   reverse proxy you already use: the page and the server are then one
   origin and no CORS is involved. This is the most robust setup (see
   "Hosting it yourself").
2. **Add the headers in the reverse proxy** in front of the server. For
   nginx, with the app at `https://jellyfesh.example`:

   ```nginx
   location / {
       if ($request_method = OPTIONS) {
           add_header Access-Control-Allow-Origin "https://jellyfesh.example";
           add_header Access-Control-Allow-Methods "GET, POST, OPTIONS";
           add_header Access-Control-Allow-Headers "Authorization, Content-Type, Range";
           add_header Access-Control-Max-Age 86400;
           return 204;
       }
       add_header Access-Control-Allow-Origin "https://jellyfesh.example" always;
       add_header Access-Control-Expose-Headers "Content-Length, Content-Range, Accept-Ranges" always;
       proxy_pass http://127.0.0.1:4533;   # your server
   }
   ```

   `Authorization` is needed by Jellyfin, `Range` by seeking in streams;
   streams and covers need the headers too, because the page reads their
   samples and pixels (Web Audio and the theme colours).

### Mixed content (an https page and an http server)

Browsers block requests from an https page to a plain `http://` address
(except `localhost`). The website serves Jellyfesh Web over https, so a
server at, say, `http://192.168.1.20:4533` cannot be reached from it; the
message says so. The two ways out:

1. **Put the server behind https** (a reverse proxy with a certificate,
   such as Caddy or nginx with Let's Encrypt), and use its https address.
2. **Open Jellyfesh Web from the same network over http**: host the zip on
   the server's machine or network (below) and open it at an `http://`
   address. An http page may talk to an http server. On such a page the
   browser offers no service worker and no WebCrypto, so Jellyfesh Web does
   not work offline, downloads Jellyfin songs whole before playing them, and
   keeps no sign-ins: you sign in again on each visit (settings stay).

### Formats

Jellyfesh Web asks the server for the level in Settings › Playback › Streaming
Quality (or the player bar's quality menu). Auto, the default, asks for
lossless, or for High on mobile data or with Data Saver on (as the Network
Information API reports them, in Chromium; other browsers never count as
metered). A new level opens the playing song again at the same position
when its stream can seek, and applies from the next song otherwise. The
menu offers the levels the source's plugin lists (`content_policy.qualities`,
plugin API 1.3); a source that lists none says "Quality is set in
{Service}.", and library songs and dropped files "Files play as they are.".
When the browser cannot play what the server would send (the
plugins say which codec will arrive, and the page asks the browser with
`canPlayType`), it asks for the next quality down, which servers send
converted; the format they convert to is the plugin's "Format when the
server converts" setting (MP3 for Subsonic servers and AAC for Jellyfin by
default). Browsers differ (Safari plays ALAC, Chrome does not; Safari's
support for Ogg Vorbis and Opus has been limited; some Linux builds of
Chromium and Firefox play no AAC, so choose MP3 as the conversion format
there), and the page asks the browser rather than assuming. If a song still
cannot be played, the player says so and goes on to the next.

## Hosting it yourself

Each release has `Jellyfesh-<version>-Web.zip`: the static folder, with its
plugins (the official ones, and the two unofficial ones, off until Allow
Unofficial Plugins is on) and `THIRD_PARTY_NOTICES.txt` (the licences of
what it contains, linked from Settings › About) inside. Unpack it anywhere a web server serves static files
(nginx, Caddy, Apache, the server's own reverse proxy), at any path: every
URL in it is relative. Notes:

* Serve `.wasm` as `application/wasm` and `.webmanifest` as
  `application/manifest+json` (current servers do by default).
* Use https, or http only on `localhost`, for the service worker (offline
  start, Jellyfin streams without a full download first) and for kept
  sign-ins (secrets are encrypted with WebCrypto, which browsers offer only
  to secure pages).
* Same origin as your music server avoids CORS entirely; for example with
  nginx, next to the server's own `location /`:

  ```nginx
  location /jellyfesh/ {
      alias /srv/jellyfesh-web/;    # the unpacked zip
      try_files $uri $uri/ /jellyfesh/index.html;
  }
  ```

  and open `https://music.example.com/jellyfesh/`, with
  `https://music.example.com` as the server address.
* `index.html` carries a Content Security Policy that lets the page reach
  any server (it cannot know yours in advance). If your server adds its own
  policy, it needs at least `script-src 'self' 'wasm-unsafe-eval'`,
  `worker-src 'self' blob:`, and your server's origin in `connect-src`,
  `media-src` and `img-src` (with `blob:` in `media-src` and `img-src`). The
  opening animation's script is in the page itself: its `'sha256-…'` from the
  page's own policy has to be in yours, too, or there is no animation.

## How it differs from the apps

| | Apps | Jellyfesh Web |
| --- | --- | --- |
| Library | Folders scanned into a local library (SQLite) | Folders read through the browser, catalogued in IndexedDB by the same grouping, sorting and search rules (`jf_web::library`); each folder picked again on a new visit before its songs play; no Watch Folders |
| Playlists, favourites, history | Kept locally (SQLite) | Kept in this browser (IndexedDB) by the same rules (`jf_web::collections`); Import Playlist… matches lines to library songs by the end of their paths, as a page knows no folder's place on the disk (`jf_web::m3u`) |
| Downloads | A queue into a folder, played offline from the library; Settings › Downloads with Quality, Network and Space Used | Download saves one song's original file into a folder you chose (Chrome and Edge on a computer) or through the browser, after the Download sheet (no quality); Settings › Downloads has Ask Each Time, Folder, File Names, Tags and Lyrics and Cover Files; no queue, Downloads page or offline library |
| Mini player | A window above the others, with a shape, hiding at the screen's edge, Keep on Top and Open When the Window Is Closed | A Document Picture-in-Picture window where the browser offers one (always on top, closed with the page), with Layout, Size and Show Lyrics Line |
| App icon | Ten to choose from | The manifest's; the opening animation has Automatic's two |
| A source that is busy | A list that ended early goes on with the next song, or with Load the Rest | A list goes on while the page gathers it (`gather.ts`, with the core's waits), not later |
| Audio | `jf-engine` on a thread of its own, cpal output | The browser's decoders and Web Audio (below) |
| Gapless | Sample-accurate | Near-gapless: the next song starts by the element clock (below) |
| Output device | Choosable | The browser's |
| ReplayGain | From tags, any source | From the tags of library songs and dropped files; server streams carry no gain values through the plugins, so they play at their own level |
| Plugins | Installable `.jfpkg` files, wasmtime sandbox | The bundled plugins and `.jfpkg` files installed in the browser, in Web Workers (below) |
| Sign-in | Every kind the plugin offers | Not "Sign In in Browser" (OAuth needs a loopback redirect a page cannot catch) or "Paste Cookies" |
| Services that refuse browsers | Reached directly | Through a relay you run yourself ([web-relay.md](web-relay.md)), or not at all |
| Secrets | System keystore | IndexedDB, encrypted with a non-extractable WebCrypto key |
| Resume Playback | Starts playing | Brings back the queue and position, ready to play: browsers do not start sound before a click |
| Desktop Lyrics | A floating window that can be locked so clicks pass through | A Document Picture-in-Picture window where the browser offers one (Chromium on computers); no Lock (no page can pass clicks through a window). A page that opens with it on waits for a click: the player bar offers Show Desktop Lyrics |
| Jellyfesh Pro | Store purchases, Pro codes or Pro Preview | Pro codes, checked at every visit by the core's rules (`jf_licence::check`), or Pro Preview; no store. The check runs when the page loads, as the apps check at launch |
| AI Lyrics | On the device (Whisper) or online | Online only: the page decodes the song with the browser's decoders; speech models and on-device recognition need the apps |
| AI Sorting | Language, Singer, Style and Mood on the device; a text model decides moods and guesses missing styles | Language, Singer and Style from tags: the browser has no text model, so Mood shows unavailable (the plugin's reason) and Style guesses nothing; the remembered verdicts are kept in this browser (IndexedDB) |
| Made lyrics | Kept in the data folder | Kept in this browser (`localStorage`, the newest 60) |
| Comments, Discover, details | From the core | The same rules in `jf_web` (`discover`, `details`), the calls from the page |

What stays the same: the business logic. The queue, shuffle and repeat
(`jf-session`), what plays next and how two songs join (gapless, or a
crossfade with album continuity), what counts as a play, previous's
three-second rule, ReplayGain scale, limiter decision and equalizer bands,
lyrics parsing and timelines (`jf-lyrics`), search merging, theme colours
and baked backdrops (`jf-palette`), package reading and signature checks,
the sign-in state machine and the plugins' request rules all run in Rust,
compiled to WebAssembly (`core/jf-web`).

### Audio

Two `<audio>` elements feed a Web Audio graph: each through a ReplayGain
gain and a fade gain, then the preamp, ten `BiquadFilterNode`s with the
core's band definitions, a limiter (a `DynamicsCompressorNode` set to the
core's ceiling, attack and release, switched in only when the core says it
is needed, as during crossfades of boosted songs) and the volume. The next
song is loaded into the idle element ahead of time:

* **Gapless**: the next element starts when the current song has as many
  milliseconds left as an element takes to start (measured after every
  start: from `play()` until its clock moves), and the outgoing song plays
  its last milliseconds out under it. Measured in the end-to-end test
  (Chromium 153, 44.1 kHz WAV tones, the output read through Web Audio):
  **no silence at the join** (the longest run below −60 dBFS was 0.07 ms,
  three samples, a zero crossing of the tone), with the next song started
  9 to 16 ms early (it varies from run to run).
* **Crossfade**: equal-power curves from the core over the overlap the core
  decides; manual skips never crossfade.

Position comes from the playing element's clock (minus the output latency),
anchored as the core anchors it and redrawn with TypeScript ports of
`DisplayClock` and the lyric cursor (`platforms/web/src/lib/drawing/`),
which replay `tests/contract/display-clock.json` and `lyrics-cursor.json`
like the Swift, Kotlin and C# ports (docs/ffi.md, "Drawing-time ports").

### How streams load

Subsonic stream URLs carry their sign-in and load straight into the element
(with CORS). Jellyfin's need an `Authorization` header, which an element
cannot send: the service worker answers a same-origin `__stream/<key>` URL
by asking the page for the stream's URL and headers (kept only in the
page's memory) and fetching it with them, passing `Range` requests through.
Without the service worker (the first seconds of the first visit, or an
http page) the page downloads the song whole and plays it from memory.
Streams of a source that goes through the relay load the same two ways, as
POSTs to the relay: the service worker answers the element with the
service's status and headers from inside the relay's answer (`Content-Range`
included, so seeking works), and without it the page downloads the song
through the relay first.

### What v0.0.7 adds

* **Plugin API 1.2.** The worker offers the `audio` import (the song of the
  `maker.make` call in progress as 16 kHz mono WAV, decoded by the page with
  `OfflineAudioContext` at 16 kHz and only once the person allowed sending it
  to the plan's origin) and the `speech` import, which has no models and
  answers `unavailable` (recognition needs the apps). The `maker`,
  `appearance`, `discover`, `details` and `comments` exports are called with
  the native answer checks (`jf_plugin_model::sanitize` through
  `jf_web::sources`), and settings schemas are read with the package's
  profile (`SettingsSchema::parse_with(…, Profile::for_api(api_version))`).
  Making lyrics and the look are Jellyfesh Pro capabilities: they answer
  `pro-required` while Pro is off, as natively.
* **Discover.** A source's page (Sources › the source) shows the plugin's own
  shelves, or, as the core does, For You from its suggestions and a shelf per
  folder of its browse root (`jf_web::discover`); See All browses the shelf's
  node, Browse lists the source's own folders.
* **Details and comments.** Get Info (song, album and artist menus) and
  Now Playing's Info show About This Song and Audio, with the core's quality
  label (`jf_web::details`, the same rule as `jf-core`); Comments is a fourth
  pane for sources whose plugin has comments.
* **Lyrics bar and Desktop Lyrics.** The line being sung under the title in
  the player bar (Show Lyrics Bar), from the port of `lyrics_bar`
  (`src/lib/drawing/lyricsBar.ts`, replayed against
  `tests/contract/lyrics-bar.json`); Desktop Lyrics in a Document
  Picture-in-Picture window (above).
* **Pro, the look and AI Lyrics.** Settings › Extensions has Jellyfesh Pro
  (`jf_web::pro`: the core's own `jf_licence::check` rules, ADR-0032; the
  page reads the code list with a plain GET, `src/lib/state/pro.svelte.ts`,
  and in builds with a Pro server signs the browser in with it, ADR-0043,
  sending the system and browser read from User-Agent Client Hints, else
  from the user agent string, `src/lib/state/proDevice.ts`),
  the bundled AI Lyrics and Customize
  extensions, and Sending Audio. The look (`jf_web::look`) applies live:
  radii, glass, the aurora, typeface, type size, spacing, the lyrics' weight,
  glow and highlight as custom properties; the places, Home's sections, Now
  Playing's layout and the mini-player's style in the views.

### What v0.0.8 adds

* **The core's v0.0.8 contract** through `jf-web`: Streaming Quality with
  Auto and the quality menu (`jf_web::quality`), the mini player's settings,
  search by source (`jf_web::search`), the sources' likes and playlists
  (`jf_web::source_library`, the core's `SourceLibrary` rules) and download
  names (`jf_web::download`, `jf_plugin_model::filenames`), and M3U8 import
  and export (`jf_web::m3u`). Settings kept by v0.0.7 read their quality as
  Streaming Quality.
* **Plugin API 1.3.** The worker calls the `library` and `download` exports
  of plugins that declare them, with the native answer checks.
* **The pages:** Playlists, Favourites (with each source's likes and
  playlists), a playlist's page, Home's Recently Played and Most Played,
  the search tabs, the quality badge and menu, the mini player and Download,
  as above. The phone layout's capsule, called the mini player before, is
  `Capsule`.

### What v0.1.0 adds

* **Settings › Downloads** (ADR-0034 §4), between Library and Sources:
  * **Folder**: Choose Folder… asks for a folder with read and write
    access (`showDirectoryPicker`, Chromium only). Its handle is kept in
    IndexedDB (`jellyfesh-downloads`); when the browser kept the permission
    ("Allow on every visit", Chrome 122+, or an installed app) downloads go
    straight there, otherwise the next Download asks during its click.
    **Use Browser Downloads** forgets it.
  * **File Names**: the name picker, from the core's template model
    (`jf_plugin_model::filenames::template`, through `jf_web`'s
    `download_template` and `edit_download_template`).
  * **Tags**: Add Missing Tags and the tags' checkboxes. The media worker
    writes them into a file's bytes with lofty
    (`jf_web_media::write_tags`, mirroring `jf_library::apply_song_tags`).
  * **Lyrics and Cover Files**: Save .lrc Files and Save Cover Image, with
    the apps' rules for where a cover goes (`jf_web::download_plan`).
* Settings saved before read as the defaults (`WebSettings.downloads`).

### What v0.2.0 adds

* **Movement** and the **lyrics' menu**, as above and below.
* **Language** (ADR-0055) stands in Settings › Appearance with a globe and the
  word in English beside its own, and applies at once. What a plugin of API 1.8
  tells people comes in that language too: the steps of a sign-in, why a song
  does not play, and why something failed. The package's reader gives the page
  its words (`PackageInfo.messages`), and `jf_web::Source` looks texts up in
  them, then in the host's own (`jf_plugin_model::messages`).
* No **Proxy** in Settings › Sources: a page's requests go the way the browser
  sends them. No **On-Device Models** either: no model runs in the browser, so
  the settings that choose one are left out of a plugin's form.
* **Back** shows a source's page as it was left: what it loaded is kept with its
  place in the history, and loads again only when the source itself changed.
* **Accounts for Jellyfesh Pro** (ADR-0057, [accounts.md](accounts.md)). Settings ›
  Extensions and the Pro sheet have **Sign In…** before Enter Code…. The sheet
  (`AccountSheet.svelte`) signs in, makes an account, and where an account is
  signed in on as many devices as it allows lists them, so that one of them goes
  for this browser; **Your Account** (`YourAccountSheet.svelte`) has the devices,
  another password, a code for an account without Pro, and the account's end. The
  page makes a key of the password (`lib/state/proKey.ts`) and sends only that; a
  password is in its field and nowhere else. `lib/proAccount.ts` has the words for
  every state and refusal, as the tables of accounts.md.
* **Long lists**, below.

### How things move

`src/lib/motion.ts` is the one place that says what each movement is: a `Plan`
per level (`planFor`), a line for each row of [ui.md](ui.md)'s table, its numbers
read from the design tokens. No view has a number of its own. Views ask in two
ways:

* **Styles**, for what the pointer, a press or a state moves: custom properties
  (`--mv-…`, `movementCss`), which `Theme` writes into the page for the level in
  force. Menus and sheets come in this way too (`@starting-style`).
* **Scripts**, for what comes and goes: Web Animations of `translate`, `scale`
  and `opacity`, started by `come`, `leaving` (Svelte's `out:`) and `turns`, from
  where the thing is drawn at that moment, so a movement can turn round midway.

There are no view transitions of the browser's. One holds the page's frames and
its clicks while it runs, and the next one ends it with a jump; here the new view
is there, and takes clicks and keys, in the frame after the click, whatever still
moves over it.

| Row of the table | Where |
| --- | --- |
| A place, a page from a row, Back | `App.svelte` (`arrives`, `departs`); the page that goes is set aside where it stood, inert, and cut at the player |
| The mark of a place, a tab, a choice | `lib/tracks.ts` (`chosenInView`, `glides`) |
| A cover into its page and back, the artwork into Now Playing and back | `lib/flight.ts`: a copy of the cover flies over the page, and the page's own shows when it has landed |
| A section, a pane, a guide's page | `components/Turn.svelte`: the side is the order of the tabs |
| A list or covers the first time; rows that glide, come and go | `lib/rows.ts` (`cascade`, `Rows`): where each row was drawn is noted before the list changes, and only rows in sight move |
| A row dragged | `SongList.svelte`, `ItemList.svelte` |
| A press, a cover pointed at | `controls.css`, `app.css`, `ItemCard.svelte` |
| A heart, a tick; play and pause, switches | `HeartGlyph.svelte`, `pop`; `controls.css` |
| Menus and small windows; sheets | `app.css` (`.popup`), `Sheet.svelte`, `lib/pull.ts` (a phone's, which follows the finger) |
| A notice | `App.svelte` |
| Now Playing's parts, the next song, paused | `NowPlaying.svelte`, `PlayerBar.svelte`, `Capsule.svelte` |
| The mini player, Desktop Lyrics | `MiniPlayerView.svelte`, `DesktopLyrics.svelte` |
| A bar, a count | `ProgressBar.svelte`, `GatheringNotice.svelte` |
| What was loading | `Art.svelte`, the lists and shelves |
| Colours | `lib/state/theme.svelte.ts`, over `dur-4`; the next song's artwork is read ahead, so its colours change once |

What to mind:

* What goes is out of everyone's way at once: `inert`, hidden from screen readers
  and, for a page or a sheet, out of the layout. Svelte keeps a block that goes
  and gives the same one back when it is asked for again meanwhile; a sheet
  therefore leaves the page at once, and only its element is drawn a moment longer
  over it (`sheetGoes`).
* A movement is the compositor's: never animate a size, a shadow or a blur, and
  never start one on a row while its list scrolls.
* A picture at rest shows none of this. To look at a movement, hold the page's
  clock and its animations (`Animation.setPlaybackRate` 0) and step both.

**Words one by one** (`components/LyricWords.svelte`, `lib/drawing/wordLight.ts`).
Every word is a box at all times, sung or not, so a row breaks the same before,
while and after. The light is a second background layer that grows through the
word, for as long as the word still has; the rise and the letters that swell are
transforms. A word that is held is drawn letter by letter, each with the room and
the kerning a canvas measured for it. Only the line being sung and the one just
left are drawn in layers, and no script runs while a word is sung.

### Long lists

Songs, Albums, Artists, a source's likes, a playlist and Favourites draw only what
is near the screen, from 60 songs or covers on (`lib/near.svelte.ts`; shorter lists
are drawn whole, so the browser's own search finds all of them). The rest is room as
high as it would be: every row of a list is as high as the others. So the scroll bar
tells the truth from the first frame, and Back finds its place deep in a list.

* `Near` says which rows are drawn: fewer than 6 left beyond an edge of the screen,
  and it draws up to 14, as several at once cost the browser little more than one.
  Where the scroll bar takes the list far from all of them, it draws what shows, and
  the rest once the list stays. It learns the height of a row, and how many covers stand side by side, from what
  is there, and keeps both for the next list of its kind.
* The library's lists are read where they are looked at (`lib/pages.ts`, 100 items
  a part, the last 24 parts kept), not all that was scrolled past.
* `TrackRows.svelte` and `CardGrid.svelte` draw a list of one source,
  `SongList.svelte` songs from anywhere, with handles where a hand may move them.
* Nothing in a list moves of its own while it scrolls: a cover that loads then is
  there at once.

What a row costs was mostly style. A selector that asks every element what it holds
(`:has()` without a class or a tag before it) makes the browser style the whole page
again with each row that comes: name what is asked. The columns of a row ask the
list for its width (`@container songs`), not each row for its own. A menu is made
when it opens, and a cover's glass button has its blur only while it shows.

The room is nothing the browser may hold on to (`.room`, `overflow-anchor: none`):
it keeps what shows in its place as things above it change, and where only that room
showed it carried the page to the list's end.

`node tools/perf/web.mjs <dist> --only scroll` measures it. Processor time of the
page's thread, and the frames that came late, before and after, with 50,000 songs
(headless Chromium 153, four shared cores, other builds running):

| | v0.1.2's lists | now |
| --- | --- | --- |
| Songs, 60 notches of the wheel | 731 ms, 25 of 178 late, the longest 83 ms | 470 ms, 3 of 177, 50 ms |
| and 60 more | 856 ms, 5 of 178, 67 ms | 498 ms, 3 of 178, 33 ms |
| Albums, 60 notches | 442 ms, 1 of 163 | 319 ms, 1 of 150 |
| Favourites (500), 60 notches | 675 ms, none | 438 ms, none |
| A playlist of 5,000, 60 notches | 839 ms, 23 of 179, 33 ms | 509 ms, 1 of 178, 33 ms |
| the same by the scroll bar, to its end in 60 frames | 1,639 ms, 46 of 59, 100 ms | 808 ms, none |
| Songs by the scroll bar | only as far as it was loaded | 743 ms for 3,800 songs, 3 of 59, 33 ms |

### How covers load

A source's picture (the item's own, or the plugin's `artwork` answer for the
rows on screen, asked once per source, account, item and size, a couple at a
time with the newest requests first, as in the core, and again a while after
a failed answer) loads straight into an `<img>`, which needs no CORS,
and without a `Referer` (`referrerpolicy="no-referrer"`): the native apps send
none unless the plugin asks for one, and image hosts that refuse other sites'
pages usually accept requests without one. A picture whose `ImageRef` has
headers is fetched with them (CORS) and shown from memory. The theme colours
need the pixels, so the page fetches the picture too: with CORS from the
server (without it, the cover shows without its colours). For a source that
goes through the relay, both go through the relay, with the plugin's
headers. An https page loads no `http://` pictures (browsers upgrade them to
https or block them); put the server behind https ("Mixed content").

### How plugins run

Each plugin runs in its own Web Worker. The build transpiles the bundled
plugins' components from their `.jfpkg` with `@bytecodealliance/jco`
(1.41.0); a package installed from a file is transpiled in the browser, in a
worker of its own, by jco's browser transpiler (`@bytecodealliance/jco/component`,
loaded only for an install), and kept in IndexedDB with the package. Each
worker reads and verifies the package with the same Rust code as the native
host (`jf-web-sandbox`: package format, manifest, signature against the
built-in trust list) and checks that the transpiled code came from that
package's component (its SHA-256). Which packages may be installed, and the
words for refusals, are `jf_plugin_model::install`, shared with the native
host. Unsigned packages are unofficial (Community) plugins, off until Allow
Unofficial Plugins is on, as in the apps; jf-web's `community_switch` keeps
the core's rule for the switch and its one warning (ADR-0033). The build
bundles the unofficial NetEase Cloud Music and QQ Music plugins too; their
services refuse browsers, so they need a relay. Remote sources are refused at install by
`jf_web::install_refusal` (the page has no remote sessions, ADR-0018), and
an item's link is filled in by the core from the manifest's `[links]`
(`jf_web::Source::link`, on `jf_plugin_model::links`, the apps' rule; only
`https` links come out), never by the page.

The WIT host imports are TypeScript, with the native rules where a browser
allows them:

* **http**: the request rules and the allowlist are `jf-plugin-model`'s
  (only the server you entered; the plugin cannot reach anything else), the
  same token bucket for the manifest's `max_rps` (a request that would have to
  wait past its call's end fails with `timeout`, not `rate-limited`: the service
  was not asked, so it is not busy), responses up to 16 MiB and
  64 MiB per call, the redirect target checked again. Differences: the
  browser sends the request (a synchronous `XMLHttpRequest` in the worker,
  since jco's imports are synchronous), follows redirects itself, keeps no
  per-plugin cookie jar, sets headers such as `User-Agent` itself, resolves
  names itself (so the native host's checks on the addresses a name
  resolves to cannot be made), and needs CORS from the server. Mixed-content requests are
  refused before they are sent, with the reason.
* **http through a relay**, for a source whose service refuses browsers once
  a relay is set up ([web-relay.md](web-relay.md)): the request, checked as
  above, is wrapped in a POST to the relay, so every header the plugin set
  reaches the service, `Cookie`, `Referer`, `User-Agent` and `Origin`
  included; the relay checks the addresses names resolve to. Redirects come
  back to the worker, which follows them as the native host does
  (`jf_web_sandbox::redirect`: each hop checked against the allowlist, a 303
  turns into a GET, credentials stay with their origin), and the plugin has a
  cookie jar again (`jf_web_sandbox::CookieJar`, RFC 6265's rules as the
  native jar applies them), filled from the services' `Set-Cookie` headers:
  cookies with an expiry are kept encrypted with the plugin's secrets, the
  others for the visit; Sign Out deletes them. Which sources need a relay is
  the core's (`jf_web::refusing_service`: the services known to refuse
  browsers, by plugin id or allowlist host); a source whose request fails
  against a fixed host that answers without CORS is found out by the page's
  probe and remembered.
* **kv and secrets**: kept per plugin in IndexedDB (1 MiB of values per
  plugin, as natively); secrets encrypted with AES-GCM under a key WebCrypto
  generated as non-extractable, so no script can read its bytes. A value
  holding a password typed for the sign-in in progress is refused, and the
  worker is restarted after a password exchange, as natively.
* **crypto**: `jf-plugin-model`'s Rust implementation (MD5, SHA, HMAC, AES
  including ECB, RSA PKCS#1 v1.5 and OAEP): WebCrypto lacks several of them
  and is asynchronous. Random bytes from `crypto.getRandomValues`.
* **clock, log**: `Date.now` and `performance.now`; log lines rate-limited,
  cut and masked as natively.
* **text** (API 1.4): answers `unavailable`, as `speech` does: there is no
  text model in the browser. AI Sorting's plan therefore says Mood is
  unavailable, and Style groups by tags only (ADR-0030 §10).
* **Limits**: each call has the native wall-clock budget (10 s, 30 s for
  sign-in steps, 8 s for search, 5 minutes for AI Sorting's `classify`);
  when it runs out, the page terminates the
  worker and starts a fresh one for the next call. There is no separate CPU
  budget (a browser cannot interrupt WebAssembly except by terminating its
  worker), and memory is checked after each call (64 MiB). A timeout, crash
  or memory overrun is a strike; three in a row turn the plugin off with the
  reason, as natively.

AI Sorting (ADR-0030 §10) groups as the core does: `jf_web::AiSorting`
mirrors `jf-core`'s grouping on `jf-sorting` (what a grouping needs, Pro,
the batches of at most 64 songs, the remembered verdicts, the artist
consensus, the groups, Sort Playlist and Make a Playlist for Each Group).
The page only carries out the steps it asks for: it reads a song's lyrics
(a library song's files, the source's `lyrics` export, lyrics AI Lyrics
made) and calls the plugin's `sorter` export (API 1.4) in its worker.

## Privacy and storage

Jellyfesh Web talks only to the servers you sign in to; the site it is
served from gets the static files and nothing else (no analytics, no
cookies). AI Lyrics sends a song's audio only to the provider whose API key
you added, and only after you allowed that origin ("Send This Song to
{origin}?"; Settings › Extensions › Sending Audio takes it back). In the browser it keeps your settings, volume and queue
(`localStorage`; dropped files are never stored); per plugin, its state,
settings, plain values and encrypted secrets, and the packages you installed
(IndexedDB `jellyfesh`), with the cookies of sources that go through a relay
encrypted like the secrets, and the relay's address and token (the token
encrypted); a Jellyfesh Pro code (with the encrypted secrets) and its hash,
last group, what its checks said and, with a Pro server, its address and this
browser's random installation ID (`localStorage`; the server is told nothing
before you sign this device in), the origins you allowed
AI Lyrics to send songs to, and the lyrics it made (`localStorage`); AI Sorting's
remembered verdicts, the language, style or mood of each song it sorted
(IndexedDB `jellyfesh`; it sends nothing anywhere, and Settings ›
Extensions › AI Sorting › Clear Sorting Results forgets them); the downloads
folder you chose, as the browser's handle to it (IndexedDB
`jellyfesh-downloads`; Use Browser Downloads forgets it); and your library: the folders' names, what the songs' tags say and their
covers (IndexedDB `jellyfesh-library`). The music files themselves are never
copied. Clearing the site's data in the browser removes all of it.

## Performance

* First load, compressed: **1,206 KiB with gzip, 888 KiB with Brotli** (the
  page, its script and styles, the core's WebAssembly, 972 KiB of it with
  gzip, the manifest, icon and plugin list; `npm run build` prints the
  table), measured with the v0.2.0 working copy (the page itself is 4 KiB of
  it, with the opening animation written into it); v0.1.2's was 1,095 KiB and
  809 KiB, 890 KiB of it the core's. The
  media worker (artwork colours, backdrops, tags), the plugin sandbox and the
  plugins load when first needed; translations load only for their language.
* Nothing runs per frame unless something on screen moves, and what moves
  is CSS the compositor runs: a sweeping lyric word, the playing song's level
  glyph, a transition, the aurora's drift while music plays (its layer
  painted once and moved). The seek bar, the player bar and the capsule's line
  redraw only when their fill moves by a device pixel or a time label
  changes, lyrics at the next line or word change (`next_change`), all from
  the `DisplayClock`; their clocks sleep while the page is hidden, and the
  player bar or capsule is not drawn while Now Playing covers it. Paused,
  nothing runs: over 5 s the end-to-end test counts no animation frames, no
  DOM changes and no running animations, in the library and in Now Playing.
* Movements animate transforms and `opacity` only ("How things move");
  nothing animates a blur. Theme colours (a new song's
  artwork, another appearance or accent) crossfade as registered colour
  properties; the glass tints are set from Transparency only when it or the
  theme changes.
* Long lists draw what is near the screen ("Long lists"), and covers load when
  they are. Backdrops are baked once per song by the core (`jf-palette`), never
  blurred live; glass panels blur what is behind them with `backdrop-filter`.
  What that costs was measured with the content scrolling under the glass
  every frame for 4 s (Settings › Appearance at 1280 × 800, headless
  Chromium 153, whose renderer is software): with any two live blur layers,
  60 frames a second (16.7 to 17.5 ms a frame on average); with all three
  that screen has (the sidebar, the player bar and the Transparency
  preview), 20 to 23 ms on average, about 45 frames a second; without blur,
  16.7 ms. Phones measured 16.7 ms with their two. A GPU does this work far
  faster; the library and Now Playing keep to two layers and one.
  The sources write only the standard property: given it next to
  `-webkit-backdrop-filter`, the CSS minifier keeps only the prefixed one,
  which Chrome and Firefox ignore, so it adds the prefix itself, and
  `postbuild` fails a build where they do not match.

## Building and testing

Jellyfesh Web is `platforms/web` (Svelte 5, Vite 8, TypeScript) over three
WebAssembly crates in `core/jf-web`: `jf-web` (the page: queue, rules,
settings, sources, sign-in, lyrics, themes), `jf-web-media` (the media
worker: artwork themes and backdrops, tags of dropped files) and
`jf-web-sandbox` (the plugin workers: package checks, request rules,
crypto). They build on `jf-plugin-model`, the wasmtime-free part of the
plugin host, and on `jf-session` without its SQLite store.

You need Rust (the repository's toolchain) with the `wasm32-unknown-unknown`
target, `wasm-bindgen-cli` at the version of the `wasm-bindgen` crate in
`Cargo.lock`, and Node.js 22.12 or newer.

```sh
cargo install wasm-bindgen-cli --locked \
  --version "$(node platforms/web/scripts/build-wasm.mjs --bindgen-version)"
plugins/release.sh                 # the official plugins (unsigned without the key)
cd platforms/web
npm ci
npm run build                      # tokens, WebAssembly, plugins, app -> dist/
npm run dev                        # a dev server (no service worker)
npm run check                      # svelte-check and the tests' types
npm test                           # vitest
npx playwright install chromium    # once, where Playwright has no browser yet
npm run test:e2e                   # Playwright against the mock servers
npm run mock                       # the mock servers alone, to try the app by hand
```

`npm run build` runs `cargo xtask tokens --target css` (the Misty tokens as
CSS custom properties), `scripts/build-wasm.mjs`, `scripts/build-plugins.mjs`
(jco), `vite build` and `scripts/postbuild.mjs` (the service worker and the
first-load size). For the end-to-end tests, build with
`JF_LICENCE_PUBLIC_KEYS=3:ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c`
and `JF_PRO_CODES_URL=http://127.0.0.1:4650/pro-codes/pro-codes.json`: the
Pro tests enter a code from the mock code list (`tests/mock/procodes.mjs`),
signed with the test seed jf-web's Pro tests use. Never deploy such a build.

Tests:

* **Rust**: `cargo test -p jf-web -p jf-web-media -p jf-web-sandbox
  -p jf-plugin-model -p jf-sorting` (rules mirrored from `jf-core` and
  `jf-engine` are compared with the originals, AI Sorting's grouping
  included; backdrops baked from RGBA pixels are compared
  byte for byte with the native bake; the cookie jar and redirects of relayed
  requests; which services refuse browsers), and `cargo test -p jf-relay`
  (the relay: [web-relay.md](web-relay.md)).
* **Unit** (`tests/unit`): the drawing-time ports against the contract
  files, the plugin host imports with the real Rust rules and a fake
  network, and through a fake relay (wrapped headers, cookies, redirects,
  refusals), the cover loader, the transition scheduler on a fake clock, the translations, and
  the design's presentation math: device-pixel redraw steps, the glass tints
  for each transparency (with the core's real `glass_alpha`), the lyric inks
  as opacities, the cascade's order, the movement plan of each level against
  `tests/contract/movement.json` and the tokens (`motion.test.ts`, with the
  springs and when a pulled sheet goes), how rows are told apart
  (`rows.test.ts`), how words light, rise and swell and where their letters
  stand (`wordLight.test.ts`, `lyricPieces.test.ts`) and the songs-and-minutes
  footer; item links and the remote-source refusal
  through the core's real exports; the age line of the sources' kept
  lists and the API 1.3 answers' conversion; a source's long list
  (`gather.test.ts`: its pages, the waits for a busy source on a fake clock, the
  songs that come late, and the notice's states and words); and AI Sorting
  (`sorting.test.ts`): the API 1.4 answers' conversion, and groupings run
  step by step through the real core with fake plugins (Mood unavailable,
  the groups, the remembered verdicts reused, Sort Playlist, Make a Playlist
  for Each Group, a source playlist, Clear Sorting Results, the Pro sheet);
  the places in their orders and when the top bar's names fit
  (`places.test.ts`), the mini player's window size (`miniSize.test.ts`), the
  shortcut keys through the real core (`shortcuts.test.ts`), the plugin guide's
  pages (`pluginGuide.test.ts`) and the opening animation's parts
  (`opening.test.ts`);
  Pro codes (`pro.test.ts`: the status lines, Check Again and the offer to sign
  in through the real rules on a fake clock) and accounts (`proAccount.test.ts`:
  every line and refusal; `proAccounts.page.test.ts`: the key, what is posted and
  what is kept); what plugins say in the person's language (`messages.test.ts`);
  which rows of a long list are drawn, and lists read in parts (`near.test.ts`); and the owner's control panel
  (`proAdmin.test.ts`: `website/admin`'s codes, signatures and notes against
  the Rust golden vectors, the remembered token's seal and open (another
  key, a changed byte, Node's own HKDF and AES-GCM), and its GitHub client
  against a fake GitHub; `proPanel.test.ts`: what it makes of the Pro
  server's answers, the steps of the server's set-up on Cloudflare and on a
  NAS, its links and words; `proAccounts.test.ts`: accounts' names, keys and
  requests against their golden vectors, what an account may do, the list of
  them and the words to send; `proMotion.test.ts`: its springs against the
  contract's, its movement against the design tokens).
* **End to end** (`tests/e2e`): the built app in Chromium against
  `tests/mock`, a mock OpenSubsonic server and a mock Jellyfin server
  serving an invented library, generated sine tones and gradient covers:
  sign-in with a password and with Quick Connect, browsing, search (with its
  tabs, `subsonic.spec.ts`), hearts, playlists, plays on Home and the quality
  badge (`collections.spec.ts`), a playlist file imported against the
  library and exported again (`library.spec.ts`), the servers' favourites
  and playlists, Save as Playlist…, the quality menu's levels and Download,
  including a refusal that is not saved (`sources-library.spec.ts`, and
  Jellyfin's in `jellyfin.spec.ts`), playback
  with word-timed lyrics and translations, next and previous, crossfade on,
  off and with album continuity, the gapless gap, a dropped file with a TTML
  lyrics file, Jellyfin streams through the service worker, sign-out, and
  the CORS and unreachable-server messages; and the design
  (`design.spec.ts`): the player bar at 1280 px and the capsule at 390 px,
  the seek bar's straight geometry, hover and drag thickness, dragging,
  keys and value text, the touch seek bar, Transparency setting the glass
  tints, a swatch fixing the accent hue, lyrics size and alignment, reduced
  motion, nothing moving or redrawing while paused, and Luminous (48 px
  titles, 40 px lyrics, covers at radius 16 with `shadow-2`, and the live blur
  layers counted: three at most on a desktop, two on a phone, none with
  Reduce Motion and Transparency); one shape and one size for each kind of
  control (`controls.spec.ts`, "The controls" above); lyrics
  (`lyrics.spec.ts`): a line's breaks, height and place before and while it
  is sung, for wrapped, Japanese, right-to-left and centred lines with a
  translation and a romanization, the pauses between lines, and clicks,
  taps, drags, selections and Enter on them; Gradual Change
  (`gradual.spec.ts`: no jump in a line's colours as they change, the soft
  edge's place, the switch as a tried look, Reduce Motion); the lyrics' menu and
  words one by one (`lyrics-look.spec.ts`: where it opens, the keyboard, what is
  kept and what asks for Pro, estimated words, how far a word rises and the
  letters of a long note swell in four scripts, and for each level of
  Animations); the page's layouts
  (`layouts.spec.ts`: the top bar as the window narrows, its search field, the
  icon rail, Compact Home); the mini player's window (`miniplayer.spec.ts`: each
  layout and size, its menu, a size dragged to); shortcut keys
  (`shortcuts.spec.ts`: one recorded, one in use, one refused, Keep and Undo);
  the guides (`welcome.spec.ts`, `plugin-guide.spec.ts`), the opening animation
  (`opening.spec.ts`) and the offer to sign this device in
  (`sign-in-device.spec.ts`), each of which a `?e2e` page has only when its
  address also asks for it (`&welcome`, `&plugins`, `&opening`) or the mock code
  list names a server; a busy source (`busy.spec.ts`: the mock Jellyfin server
  answers 429 for a while, fails or can't be reached in the middle of a long
  playlist; what plays meanwhile, Cancel, and the notice in every language on two
  sizes of phone); and API 1.1 (`links.spec.ts`): a plugin
  made from the Subsonic package with `[links]` offers Open in {Service} in
  search results and on its album page, and one with
  `playback_mode = "remote"` is refused at install; movement (`motion.spec.ts`:
  the aurora drifts only while music plays, lists come in one after another, a
  cover flies into its page and back, a movement turns round from where it is and
  holds up no click, and what Calm, Off and less movement asked for do; the
  `?e2e` page keeps the aurora still for the other tests); long lists
  (`long-lists.spec.ts`: as high as they are at once, what is drawn of them, the
  scroll bar and the keyboard to their end, Back to the place and the card that
  was opened, another order, and how long a playlist says it is); faster
  switching (`switching.spec.ts`, ADR-0045): each place arrives within 1.5 s
  and Now Playing opens and closes within 2 s, measured in the page and
  printed, with the entrance's length and the cascade's end checked
  exactly, and a page grown out of its cover comes in once; and services that refuse
  browsers (`relay.spec.ts`): the unofficial QQ Music plugin, built with its
  `mock-service` feature, says before sign-in that QQ Music refuses browsers,
  then signs in with WeChat's QR flow through `jf-relay` (built and started
  by the test) against `tests/mock/qqmusic.mjs`, a mock without CORS headers
  that wants the web player's `Referer`, a browser's `User-Agent` and the
  session in `Cookie`, and shows its covers through the relay; and AI
  Sorting (`sorting.spec.ts`): Sort… on a Jellyfesh playlist and on a
  source playlist, the Pro sheet while Pro is off, Group By Language and
  Singer, Mood unavailable with the plugin's reason, Make a Playlist for
  Each Group, Sort Playlist and Clear Sorting Results; Pro codes
  (`pro.spec.ts`, against the mock code list): a code refused and one
  accepted, every visit's check (removed, listed again, a list that can't be
  read, Check Again), the switch off and Remove Code; accounts
  (`accounts.spec.ts`, against a stand-in for the Pro server,
  `tests/mock/proaccounts.mjs`): signing in and every way it fails, too many
  devices, making an account with and without a code, Your Account, and the sheets
  on a phone in every language; and the owner's
  control panel (`admin*.spec.ts`, `website/` served as Pages serves it,
  against stand-ins for GitHub's API and the Pro server, `admin-fakes.ts`):
  the first code making the branch, adding, checking and removing codes,
  the switch, a conflict, a list signed by another key, a bad token, the
  token kept in memory only, and a remembered token kept sealed, opened with
  the signing key and forgotten when it doesn't open, GitHub refuses it or
  Forget Token drops it; every session with its filters and Sign Out, what
  the Overview and Activity count, codes without a lock, setting the server
  up from the first step to the last, what the page may reach, a phone and
  the keyboard; accounts from a new one's password, shown once and never sent,
  to deleting it (`admin-accounts.spec.ts`); a server on a NAS, from the choice
  to one the apps know (`admin-nas.spec.ts`); and what moves, how far and how
  long (`admin-motion.spec.ts`). `JF_APP_URL`
  points them at a copy served elsewhere (for example the website build at
  `/app/`).
* **Screenshots**: `JF_SCREENSHOTS=1 npx playwright test screenshots
  --trace off` rewrites `docs/screenshots/web/` (every page, light and dark,
  desktop and phone; the website shows a few, captioned as sample music).

`.github/workflows/web.yml` runs all of it on pull requests and pushes. On
pushes to `main`, after each release (`release.yml` starts it) and when
started by hand, it deploys the website to GitHub Pages with Jellyfesh Web
at `/app/` (plugins signed when the `JF_PLUGIN_SIGNING_KEY` secret is set)
and the downloads of the release it follows: the newest full release once
there is one, with Pro Preview off unless the variable `JF_PRO_PREVIEW` is
set, and before that the newest release, with Pro Preview on
([`docs/github.md`](github.md), "Full release or pre-release"). Pages must
be enabled in the repository's settings with "GitHub Actions" as the
source. `release.yml` builds the release's `Jellyfesh-<version>-Web.zip`.
