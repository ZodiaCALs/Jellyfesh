# One Jellyfesh in five apps

The macOS, Windows, Linux and Android apps and Jellyfesh Web are one app:
the same places, in the same order, with the same words, features and
steps.

Since v0.0.8 (ADR-0023) they also share **one layout, Jellyfesh Web's**:
* the floating sidebar panel, or the phone tabs on narrow screens;
* Settings as a page in the main window;
* one player bar floating over every page;
* the web's pages, measures and components.

Each app draws it with its own toolkit: SwiftUI, WinUI 3, GTK 4 with
libadwaita, Jetpack Compose. No app shows a webview.

What stays native:
* window frames and title-bar controls;
* the macOS menu bar and Dock menu;
* system file pickers and share sheets;
* media controls and notifications;
* accessibility;
* scrolling;
* the system font.

The reference screenshots of every page are in `screenshots/web/`. Rules and
lists (presets, sorting, what a setting does) come from the core, never from
an app's own copy (ADR-0001).

This page is the reference. When an app differs from it, the app is wrong,
unless a difference is listed under [Allowed differences](#allowed-differences).

## Words

Titles, buttons, menu items, switches, tabs and group headings are in
**Title Case** in every app, Windows included. Descriptions, hints and
messages are sentences. British spelling: Favourites, Colour, Centre,
Levelling, Licences. An ellipsis (…) ends a label that asks for more before
acting.

| Use | Not |
|---|---|
| Settings | Preferences |
| Add Music Folder… (menus, Home, empty pages) · Add Folder… (in Settings › Library) | Add a music folder, + |
| Remove Folder… | Remove |
| Rescan Library | Scan again |
| Play Next · Play Last | Play Later, Add to queue |
| Add to Playlist… · Add to Favourites · Remove from Favourites | |
| Go to Album · Go to Artist | |
| New Playlist… · Import Playlist… · Export Playlist… · Rename… · Delete Playlist… | |
| Up Next · Clear Queue · Nothing Up Next | Clear, The Queue Is Empty |
| About This Song (Now Playing › Info) · Length | About this track, Duration |
| Recently Added · Recently Played · Most Played | Date Added |
| No Results | Nothing found. |
| Add a Source · Installed · Install from File… · Uninstall… | Installed sources, Install from a file… |
| Server Address | Server address |
| Sign In · Sign Out · Sign In with QR Code · Sign In in Browser · Paste Cookies · Enter API Key | Sign in, Sign in with a QR code |
| Official · Community · unofficial | |
| Sources Settings… | Manage sources |
| Unofficial Plugins (the Settings group) · Allow Unofficial Plugins | Community Plugins (as that group), Allow Community Plugins |
| System (theme) | Follow System |
| Now Playing Backdrop | Background, Now Playing background |
| Volume Levelling (group) · ReplayGain (its control) | ReplayGain over Volume Levelling |
| Length (crossfade) | Length in seconds, Seconds |
| Reset to Flat | Flat (as a button) |
| Violet (last accent) | Purple |
| Open in {Service} (the plugin's name: Open in QQ Music) | Open in Browser, Open Link |
| Playing on {Device} | Connected to, Casting to |
| Devices (the picker's title) | Speakers, Outputs |
| Stop Controlling | Disconnect, Stop Remote |
| Downloads · Download · Remove Download… · Remove All Downloads… | Offline, Save Offline, Delete Download |
| Save as Playlist… (a source playlist) | Import, Copy Playlist |
| Show More (a search tab's kind) | See More, Load More |
| Results from {Service} (a separate source on the All tab) | |
| Auto · Lossless · High · Normal · Low (Streaming Quality) | Hi-Fi, Standard Quality |
| Open Mini Player · Keep on Top | Compact Mode, Floating Window |
| Updated {time} ago (a source's cached likes or playlists) | Last synced |
| Master · Hi-Res (Streaming Quality, where a source offers them) | Studio, Max, Hi-Fi |
| Blurred Cover (Now Playing Backdrop) | Blur, Gaussian |
| Panel Material · Solid · Frosted | Popover Style, Translucent |
| Accounts · Add Account… · Sign Out | Switch User, Log Out |
| What {Service} Gives Jellyfesh | Features, Capabilities |
| For You · Because You Played {artist} | Recommended, Made for You (as our own title) |
| Sort… · Group By · Sort Playlist · Make a Playlist for Each Group · Clear Sorting Results (AI Sorting) | Smart Sort, AI Sort |
| {n} of {m} songs found (after Import Playlist…) | Matched, Imported {n} |
| Radio · Start Radio · Stop Radio · Playing from Radio | Station, Mix, Autoplay, Smart Shuffle |
| Explore · Familiar · Balanced · Adventurous (Radio's reach) | Discovery, Variety, Range, Mode, Conservative, Wild |
| Not Sorted (AI Sorting's group of songs kept out of AI) | Skipped, Excluded |
| Glass Style · Standard · Clear · Frosted · Smoked · Milky · Deep | Blur Preset, Material, Effect |
| Fluid (Now Playing Backdrop) · Fluid Motion · Calm · Flowing · Lively | Animated, Live Background, Speed |
| Search Fonts · Fonts on This Device (Typeface) | Font Library, Installed Fonts |
| Animations · Lively · Calm · Off (v0.2.0) | Motion, Effects, Transitions, Speed |
| Lyrics Look · Word by Word · Words Rise · Long Notes Grow · Estimate the Words (v0.2.0) | Karaoke, Syllable Mode, Lyrics Style |
| Account Name · Your Account · Make an Account (v0.2.0) | Username, Profile, Register, Sign Up |

## Navigation

In this order everywhere: **Home · For You · Albums · Artists · Songs ·
Playlists · Favourites · Downloads**, then **Search · Sources**, then **Open
Files… · Settings**. For You is new in v0.0.10; on phones it is a section of
Home. One layout in every app (ADR-0023):

| Width | Layout |
|---|---|
| 761 px (or dp) and wider | The floating sidebar panel: the wordmark, the library places, a separator, Search and Sources; Open Files… and Settings at its foot. Every app, and Android tablets. |
| Up to 760 px | Tabs **Home · Library · Search · Sources · Settings**. Library switches between Albums, Artists, Songs, Playlists, Favourites and Downloads. Android phones, and narrow windows. |

Settings is a page in the main window everywhere. On macOS, ⌘, and the app
menu's Settings… open it, and About Jellyfesh opens Settings › About; the
menu bar's other items go to the same places. Jellyfesh Web has no Downloads
place (see Allowed differences).

**Navigation layouts** (v0.1.2, ADR-0050). In a window 761 px or wider the
person chooses where the places are, in Settings › Appearance › Layout ›
Navigation. The places and their order are the same in all three, and pages do
not change. *(core)*

* **Sidebar** (the default): the panel above.
* **Top Bar**: a floating bar of 56 px along the top, with the sidebar's glass
  and corners, 12 px from the window's edges. From the start: the jellyfish mark
  (no name), the places as capsule buttons with icon and name, the **search
  field**, then Open Files… and Settings as icon buttons.
  * The place shown is a filled capsule. While a page has none of the places
    (Settings), none is filled but its own button.
  * The search field stands for Search, which is not among the places here, and
    shows while Customize keeps Search. Its placeholder is Search's own. Typing in
    it opens Search with the results, and Search's own field is not shown: there
    is one. The Search key (Ctrl+F, ⌘F) puts the focus in it. Esc clears it, and
    again goes back.
  * When the names no longer fit, the field gives up width first (320 px down to
    200 px), then the names fold away, all at once: icons with tooltips.
  * It moves the window where it has no control. macOS keeps the window's three
    buttons at its start; on Windows the app's own round Minimise, Maximise and Close
    stand at its end (from v0.2.0, with the app's own window frame: docs/windows.md),
    and Back and Refresh, which stand in the title bar otherwise, are in it too.
* **Icon Rail**: the sidebar's panel, 68 px wide: the mark, the places as icons in
  targets of 44 px with their names as tooltips and for screen readers, the
  separator, Search and Sources; Open Files… and Settings at its foot.

## Pages

**Home.** The library size ("1,204 songs · 96 albums · 41 artists"), then
Recently Added (albums), Recently Played (songs) and Most Played (songs),
every row with its cover.
**Compact** (v0.1.2, ADR-0050; Settings › Appearance › Layout › Home): every
section is columns of small rows instead of a shelf: a 44 px cover, the title
over the artist, and a song's length at the end. As many columns as fit, each at
least 260 px wide, and at most four rows, filled column by column. A row does what
the shelf's card does, has its menu, and shows Play over its cover while pointed
at. Phones show one column. *(core)*
With nothing in the library and no source signed in, a welcome instead:
"Welcome to Jellyfesh", "Add your music folders, or connect a server in
Sources.", buttons **Add Music Folder…** and **Add a Source**.

**Albums.** A grid. Sort menu: Title, Artist, Year, Recently Added, and
**Descending**. Empty: "No Albums Yet", "Add a music folder to see your
albums here.", **Add Music Folder…**.

**Artists.** A list. Empty: "No Artists Yet", "Add a music folder to see
your artists here.", **Add Music Folder…**.

**Songs.** **Play** and **Shuffle**, then the list. Sort menu: Title, Artist,
Album, Year, Recently Added, and **Descending**. Empty: "No Songs Yet", "Add a
music folder to see your songs here.", **Add Music Folder…**.

**Album, artist and playlist pages.** Artwork and facts, **Play**,
**Shuffle**, and a More menu (Play Next, Play Last, Add to Playlist…; on a
playlist also Rename… and Delete Playlist…). Shuffle starts on a random
song.
* A **source playlist** (ADR-0024) has **Save as Playlist…** and Open in
  {Service} in its More menu. Its songs show as soon as the first page
  arrives.
* A source playlist whose songs the service doesn't list (`songs-listed`
  false, such as a Spotify playlist the person follows) says "{Service}
  lists this playlist's songs only in {Service}.". Play and Shuffle still
  start it there.
* Albums, playlists and songs from a source that allows downloads have
  **Download** in their More menu (ADR-0025). A downloaded song shows the
  Downloaded mark.
* **Download** (v0.1.1, ADR-0041) opens the **Download sheet** first while
  Settings › Downloads › Ask Each Time is on (it is by default), starting
  from Settings › Downloads:
  1. the title **Download “{name}”** (the song's, album's or playlist's);
  2. **Folder**: the folder in use, with **Change…** for this download;
  3. **Quality**: Original, High, Normal, Low ("The file exactly as your
     server keeps it." under Original);
  4. **What to Include**: Settings' Tags caption, **Add Missing Tags**,
     the tags' checkboxes (greyed while they change nothing, by Settings'
     rule), then **Save .lrc Files** and **Save Cover Image**;
  5. **File Names**: "Preview: Album Artist/Album/01 Title.flac" (the
     template is changed in Settings only);
  6. **Use These Settings Next Time** and **Don’t Ask Again**, off. Don't
     Ask Again ticks and greys Use These Settings Next Time, and says "Later
     downloads start at once with these settings. You can turn Ask Each
     Time back on in Settings › Downloads.";
  7. **Cancel** and **Download** (the default button).

  The choices apply to that download only (each song of an album or
  playlist, across a restart too); the settings change only with Use These
  Settings Next Time or Don't Ask Again. A folder chosen there joins the
  library as the downloads folder does. With Ask Each Time off, Download
  starts at once with the settings.

**Playlists.** **New Playlist…** asks for a name first. Import Playlist… and
Export Playlist… (M3U8) in every app. Songs reorder by dragging (a handle on
Android). Delete Playlist… asks first. Empty: "No Playlists Yet",
"Make a playlist to keep songs together.", **New Playlist…**.
* After the Jellyfesh playlists come the sources' playlists, one section
  per signed-in source (the `SourceLibrary` slice). They refresh when the
  page opens. A cached list says "Updated {time} ago".

**Favourites.** Songs marked with the heart. Empty: "No Favourites Yet",
"Songs you mark with the heart appear here."
* After them comes one section per signed-in source, in the source's own
  words ("Liked Songs", "Favourites", "Starred"), with Songs, Albums and
  Artists where the source keeps them.
* A source whose likes came back empty still shows its name, with "Nothing
  liked in {Service} yet."; one whose likes failed shows the reason.
* A source's liked songs have **Play** and **Shuffle** for all of them,
  every page (v0.1.1, ADR-0044; not for a remote source). Shuffle gathers
  every page first ("Refresh and whole lists" below); a row plays from
  itself as before.
* They are read-only: the heart marks a song in Jellyfesh only.
* Spotify's sections stand on their own, attributed "Content from
  Spotify".

**Downloads** (ADR-0025).
* At the top: **Play** and **Shuffle**, and "{n} songs · {size} used".
* **In Progress**: each download with "Waiting", its percentage, or, after
  a failure, the reason and **Try Again**; **Cancel** on each.
* While the core pauses downloads: "Downloads resume when you're back
  online." (offline) or "Downloads resume when you're off a metered
  connection." (metered, with Pause on Metered Connections on).
* Then the downloaded songs by album. **Remove Download…** (asks first) is
  on each song and on a whole album, which removes all its downloaded songs.
* Empty: "No Downloads Yet", "Download albums and playlists from your
  servers to play them offline."

**Song menu** (right click, long press or More): Play Next, Play Last, Add to
Playlist…, Add to Favourites or Remove from Favourites, Go to Album, Go to
Artist, and on desktops Show in Finder / Show in Explorer / Show in Files.

**Rows and cards** (v0.0.9):
* A song row shows a **play button** over its artwork (or its number) and a
  **More** button at its end while the pointer is over it or it has keyboard
  focus. The play button plays from that row, as a double-click, Return or
  a tap on a phone does.
  * Phones have no hover: they show More on every row and every card.
* Right-click opens the same menu as More, in every app and in the web; so
  does a long press on touch screens.
* Album and playlist cards show a play button on the cover and More, on
  hover or focus. Right-click opens the card's menu: Play, Shuffle, Play
  Next, Play Last, Add to Playlist…, Go to Artist, Download (where the
  source allows it) and Open in {Service}.
  * Add to Playlist… adds the whole album or playlist
    (`AddCollectionToPlaylist`, ADR-0028): the core fetches a source's
    songs itself. Remote sources' cards (Spotify) leave it out: the core
    refuses their collections, as it does for the queue.
* A source's song keeps its album, artist and link wherever it shows (Home,
  Favourites, playlists, the queue). So its menu offers Go to Album, Go to
  Artist and Open in {Service} whenever the source has them, not only in
  search and browse.
* Download appears only for sources that allow downloads (ADR-0025).

**Search** (ADR-0024 §4). One field ("Songs, albums and artists"), then the
tabs **All**, **Library**, and one per source that answered.
* **All:** library results first (Songs, Albums, Artists), then **From Your
  Sources**, one group per source that allows merging, then a link to each
  separate source's tab ("Results from Spotify").
* **A source's tab:** its Songs, Albums, Artists and Playlists, each with
  **Show More**.
* Only sources that are ready are asked: switched on, and signed in when
  they need a sign-in (`PluginSummary.searchable`, ADR-0028). A source that
  isn't set up yet is left out of search; Settings › Sources says what it
  needs.
* A source that fails shows its reason in plain words, never a code's
  prefix ("invalid input: …").
* Nothing found: "No Results".

**Sources.** "Sources bring music from servers and services into
Jellyfesh." Then **Add a Source** (the services from the core's presets,
each "Your Jellyfin server", "Your Navidrome server", "Airsonic, Gonic and
other Subsonic servers", "Your QQ Music account", "Your NetEase Cloud Music
account" or "Your Spotify devices",
or "Signed in as …"), then **Your Sources** (each
installed source with its status; choosing one browses it), then
**Sources Settings…**, which opens Settings › Sources.

**Now Playing.** Artwork or the Misty field, the controls (shuffle,
previous, play, next, repeat, volume with mute), and three panes: **Lyrics**,
**Queue** and **Info**. Queue: "Up Next", **Clear Queue** (asks first), and
"Nothing Up Next" when empty. Info: "About This Song" with Title, Artist,
Album, Year, Length, Format, Lyrics and File. Desktops close it with
**Library**; phones with the ⌄ button.

**Links and remote playback** (v0.0.6, ADR-0018). Every item with a
`link` (search and browse rows, album, artist and playlist pages, Now
Playing) offers **Open in {Service}**: in the song menu and the More
menus, after Go to Artist, and in Now Playing's Info pane under About This
Song. An item that cannot play here but has a link opens it as its main
action (click, Enter or tap), next to its unplayable reason.

A remote source (`PluginSummary.remote_playback`, such as Spotify) plays on
the person's own devices: Play and Shuffle work as usual and start a remote
session; Play Next, Play Last and Add to Playlist are not offered for its
songs. While the `Remote` slice has a `source`, the player bar, the
capsule and Now Playing show its track instead of the engine's, with
**Playing on {Device}** under the title (and `error`, when set, in a
quieter line below). The transport controls send the usual commands (the
core routes them). The device button opens **Devices** (it sends
`Remote { Refresh }` when it opens): every device with its kind's icon, the
playing one checked; choosing one sends `Transfer`. The volume control sets
the playing device's volume (`SetVolume { percent }`) and is hidden when the
device has none. More holds Open in {Service} and **Stop Controlling**
(`Remote { End }`). The Lyrics pane says "Lyrics aren't shown while
{Service} plays." and the Queue pane says "Up Next is in {Service}." When a
session ends with an `error` ("Sign in to Spotify again."), show it once as
a notice. A source with `attribution` names its service in its views
("Content from Spotify"); no logos until they are approved.

## Luminous (v0.0.6 design)

The owner chose direction C, **Luminous: the cover's colour fills the
room**. Misty's two signatures, the aurora and the glass, are turned up on
every screen; Now Playing becomes a stage.

* **Field.** The aurora at about 75 % (`field.aurora-strength`, was about
  45 %) with four larger glows at the artwork's hue, on every screen, light
  and dark; colours crossfade on every song change (`dur-4`, Fluid).
* **Glass.** The sidebar is Clear glass (Mist from v0.0.10); grouped
  surfaces (Settings groups, lists, cards) take the Mist tint **without live
  blur** plus `shadow-1`, so
  a screen stays within the glass budget (three live blur layers on
  desktops, two on phones); the player bar, its capsule and the phone
  tab bar are Veil capsules floating above the content, which fades out
  just above them. Platforms use their own materials: the macOS sidebar
  material, Mica and Acrylic on Windows, `backdrop-filter` on GTK 4.22 and
  later, blur on Android 12 and later. Older Android and GTK fall back to
  solid Cloud.
* **Now Playing.** The Artwork backdrop (the core's bake) behind
  everything; artwork 380 px with `shadow-3`; title 32 px
  (`type-roles.now-playing-title`); lyrics 40 px bold, line height 1.18
  (`lyrics.line`), every line at the same size (v0.1.1: inactive lines are
  no longer scaled to 92 %, ADR-0038), the
  cascade 40 ms apart (`lyrics.stagger`); every control in one floating
  Veil **dock** (radius 40, 80 high on desktops; a dock card with radius 32
  on phones): shuffle, previous, play, next, repeat, the scrubber with times,
  volume, and on the right the device button and More.
* **Type and covers.** Page titles 48 px (`type.text-h1`); grid covers with
  radius 16 (`artwork.radius-grid`), `shadow-2`, lifting 4 px on hover or
  focus; four large covers per row on wide windows.
* **Contrast.** Text keeps WCAG AA on the stronger field: ink on glass
  never drops below `ink-70` for secondary text, and the dark backdrop bake
  keeps its lightness band (0.16–0.34) so white ink holds on any cover.
  Reduce Motion and Transparency turns blur and the cascade off (solid
  Cloud, no stagger), as before.
* The Artwork backdrop stays the default, so no Misty Core claim while it is
  selected (as in v0.0.5).

## AI Lyrics, Customize and Pro (v0.0.7)

**Lyrics pane.** With no lyrics: "No Lyrics" and, when the `AiLyrics`
slice is `available` (or Pro is inactive, which opens the Pro sheet),
**Create Synced Lyrics**. With plain lyrics: **Time These Lyrics** below
them. While the current song has a job: its stage ("Reading Audio…",
"Sending to {origin}…", "Recognising… 42%", "Timing Words…") with a
progress bar and **Cancel**. When the slice says what is needed first:
"Download the {Model} model ({size}) to make lyrics on this device." with
**Download** (then "Downloading {Model}… 35%" and **Cancel**); "Add your
API key to make lyrics online." with **Open AI Lyrics Settings**. A failed
job: "Couldn't make lyrics: {message}" and **Try Again**. Made lyrics carry
"Made by AI Lyrics · {engine}" under the last line and in the Info pane's
Lyrics row, and the More menu adds **Make Again** and **Delete Made
Lyrics** (asks first).

**Sending audio** asks once per plugin and origin before the first online
job: "Send This Song to {origin}?", "AI Lyrics will send the song's audio to
{origin} to make its lyrics. The provider's terms and privacy policy apply,
and it may charge your account.", Cancel, **Allow**.

**Song menu** adds **Create Synced Lyrics** after Go to Artist for library
songs while AI Lyrics is available.

**The Pro sheet** opens from any Pro action while Pro is inactive: "Jellyfesh
Pro", "AI Lyrics makes synced lyrics for any song. AI Sorting groups a
playlist by language, singer, style and mood. Customize makes Jellyfesh
yours: corners, glass, type, lyrics and layout." (AI Sorting from
v0.0.10), **Buy Jellyfesh Pro – {price}** and **Restore Purchases** (store
builds), **Enter Code…**, **Not Now**, and the links Licence Agreement and
Privacy Policy.
**Enter Code** (ADR-0032) asks for the code ("Code", placeholder
`XXXXX-XXXXX-XXXXX-XXXXX`; case, spaces and dashes don't matter; Cancel,
**Activate**, which reads "Checking…" while the code list is read). An
accepted code closes it with "Jellyfesh Pro is on." Its errors: "That
doesn't look like a Jellyfesh code." (malformed), "This code isn't valid. If
you just got it, try again in a few minutes." (not listed), "Couldn't check
the code: connect to the internet and try again.", "Couldn't check the
code: Jellyfesh couldn't get the code list. Try again later." and "Couldn't
check the code: the code list couldn't be verified. Update Jellyfesh, then
try again." In builds with a Pro server (v0.1.1, ADR-0043) Activate signs
this device in with it, and two more errors come from it: "This code has
reached its device limit ({count}). Remove it from one of its devices, or
ask the seller to sign one out." and "This code has expired." (a code past
its expiry is refused in builds without a server too).

**Sign In This Device** (v0.1.2, ADR-0054). The owner's list of codes can name a Pro
server at any time. A code entered earlier goes on working, and the app **asks once**
whether this device may sign in, in a dialog of its own after the first-launch
guides: why, what the server keeps, and until when Pro stays on without it (14 days).
**Sign In This Device** and **Not Now**; closing it is Not Now. Settings › Extensions ›
Jellyfesh Pro and, while Pro is paused for it, the Pro sheet offer it again: **Sign In
This Device…**. After Enter Code, "Jellyfesh Pro is on." shows only when it is. The
Enter Code sheet has the note on what a code sends under its field. When it shows,
its states and every word in four languages:
[`sign-in-this-device.md`](sign-in-this-device.md). *(core)*

**The Look slice** (ADR-0020) applies live everywhere: corner radii, glass,
aurora, typeface, text size, density, the lyrics' weight and highlight (the
glow is gone since v0.1.1, ADR-0038), the order of the sidebar (navigation
pane, Library switcher) and of Home, the Now Playing layout (Stage, Artwork,
Lyrics), the player bar's style (Bar, Compact, Floating; the Look calls it
the mini-player, which is not the mini player window) and, from v0.1.1, the
vinyl record. With `customized` false every value but `vinyl` is the v0.0.6
default.

## Discover, details, comments and the lyrics bar (v0.0.7)

**Discover.** Choosing a source on the Sources page opens its **Discover**
page: the source's name and status, then its shelves from the core
(`Event::Discover`), each with its title and **See All** when it has more
(which browses it). Row shelves scroll sideways, grid shelves wrap, chart
shelves are numbered lists. **Browse** (the source's own folders) is a
button in the header. The library's Discover page is Home's sections.
While loading: placeholders the shape of the shelves; on failure: the
error and **Try Again**.

**Singer and album.** Go to Artist and Go to Album work for source items
too and open the same artist and album pages as the library's: the
picture, the biography or notes (`Details`, "More" expands it), Play and
Shuffle, the songs, and for artists the albums.

**Details.** The song menu, album and artist More menus and Now Playing's
Info pane offer **Get Info**: About This Song with Title, Artist, Album,
Version, Year, Genre, Composer, Lyricist, Label, Length, then **Audio**:
Quality (the core's label, such as "Hi-Res Lossless"), Format ("FLAC ·
24-bit · 96 kHz · Stereo"), Bitrate, Size, ReplayGain, and File or Source.
Rows without a value are left out. Now Playing's Info pane shows the same
for what is playing, with the format actually being decoded.

**Comments.** For sources whose `PluginSummary.comments` is true, Now
Playing has a fourth pane, **Comments**: "Popular" (the hot comments) then
"Latest", each with the author, picture, time, likes and text; more load
at the end of the list. "Comments from {Service}" at the top. Read-only.
Empty: "No Comments Yet".

**Lyrics, word by word.** With word-timed lyrics, the current line fills
word by word in the highlight colour, in Now Playing and in the **lyrics
bar**: one line (and its translation when Show Translations is on) in the
player bar on desktops and the web, and above the capsule on Android.
**Desktop Lyrics** (macOS, Windows, Linux on X11, the web in Chromium)
opens a floating, always-on-top window with the current and next line; it
can be locked so clicks pass through, and closed from its own button or
the More menu. Settings › Appearance › Lyrics adds **Show Lyrics Bar** and
**Desktop Lyrics**. From v0.1.1 its lines are crisp, with no shadow: they
sit on a dark plate (black at 45 %, 60 % while pointed at) on macOS and
Linux, on acrylic on Windows and on the window's own background on the web
(ADR-0038).

**Jellyfesh Web and services that refuse browsers.** Before signing in to
a source the browser cannot reach: "{Service} doesn't let browsers connect
to it directly. Use the Jellyfesh app on your computer or phone, or set up
a relay in Settings › Sources › Relay." Settings › Sources › **Relay**:
Relay Address and Relay Token, with "A relay you run yourself lets
Jellyfesh Web reach services that browsers can't. Jellyfesh doesn't run
one for you."

## The player bar and the mini player (v0.0.8)

**The bar** (ADR-0023 §2) floats over every page, Settings included. It is
the full bar from 900 px wide and the capsule below that, and hides only
while Now Playing is open.

The full bar holds, in this order:
* the artwork and two lines (or the lyrics bar's line);
* shuffle, previous, play, next, repeat, and the scrubber with times;
* the **quality badge**;
* Lyrics, Queue, the device button (while a remote source plays) and
  volume;
* the **mini player button** and More.

The capsule holds the artwork, the title, play and next.

Every part of the bar keeps to its own column at any width; nothing in it
overlaps (v0.0.9):
* The columns share the width in this order. The tools keep their own width.
  The artwork and lines get at least 112 px and the transport at least 232
  px (220 pt on macOS). More room goes first to the artwork and lines, up to
  280 px, then to the transport, up to 340 px, then to the artwork and lines
  again. So a window around 1000 px wide still shows a title of about 14
  characters.
* The title, the artist and the translation end with "…" when too long.
* The sung line fades out at its column's edge.
* The times stay beside the scrubber.
* The scrubber shows keyboard focus by thickening and showing its thumb,
  never with the system's focus ring.

**The quality menu** (ADR-0026 §3) opens from the badge, which shows the
playing quality's label (the core's `QualityLabel`).
* It lists the levels `NowPlaying.qualities` offers, with the chosen one
  checked, and the format line ("FLAC · 24-bit · 96 kHz", "AAC · 256
  kbit/s").
* With no levels it shows the format line and "Files play as they are." or
  "Quality is set in {Service}.".
* A new level applies at once when the song can seek, and from the next
  song otherwise.

**The mini player** (ADR-0026 §4) opens with the bar's button or **Open
Mini Player**. It is a small window above other windows with:
* the cover, the title and the artist;
* previous, play and next;
* a progress line;
* the lyrics bar's line, when Show Lyrics Line is on.

It closes from its own button. It is a window on macOS, Windows, Linux and
in the web (Document Picture-in-Picture), and picture-in-picture on Android
when the setting is on.

**Its layouts, shapes and sizes** (v0.1.2, ADR-0049) are in Settings › Appearance ›
Mini Player and in its own menu. Every length is the core's
(`LookSnapshot::mini_window`). *(core)*

* **Card** (the default): the cover, with the lines and the buttons beside it.
  **Cover**: the cover alone; the title, the artist and the buttons show over a dark
  veil at its bottom (`mini-window.scrim`) while the pointer is on the window or it
  has the keyboard's focus. **Bar**: one thin row.
* **Rounded** (the default), **Square** or **Capsule**: round ends, and a circle with the Cover
  layout, whose progress is a ring along its edge.
* **Small**, **Medium** (the default), **Large**, or any size by dragging the
  window's edge or corner, which Size then shows as **Custom**.
* The title and the artist end with "…" when too long. The line being sung is
  shown where the layout has room for it. Its buttons are Previous, Play or Pause, and
  Next; Close Mini Player shows while the pointer is on the window (always, in
  the web's and for the keyboard).
* A click on the cover opens Jellyfesh (in the Cover layout: a double click). The
  rest of the window moves it.
* **Its menu** (a secondary click, a long press or the menu key): **Layout**,
  **Shape** and **Size** with their choices, the one in use checked; then **Keep on
  Top**, **Show Lyrics Line**, **Hide at the Screen’s Edge**; then **Open
  Jellyfesh** and **Close Mini Player**.
* **Hide at the Screen’s Edge** (Jellyfesh Pro): dropped at the left, right or top
  edge of the screen, the window stays there and slides out of sight when the
  pointer leaves it (after 600 ms); a small tab stays at the edge, and pointing at it
  or clicking it brings the window back. It does not hide while its menu is open,
  while it has the keyboard's focus or while it is dragged; dragged away from the
  edge it is an ordinary window again. The tab's name for screen readers is "Show Mini
  Player". It does not hide at an edge where the taskbar, the Dock, the
  menu bar or another display is. With Reduce Motion it fades instead.

## Rows, glass and Misty 1.2 (v0.0.10)

Jellyfesh follows **Misty 1.2**. In this section and the next, *(core)*
marks what waits for the core's v0.0.10 contract. Everything else needs no
core change.

**Song rows** (the v0.0.9 hover rules stay):
* Columns, in this order:
  1. the artwork (or the number) with its play button;
  2. the title over the artist;
  3. the album;
  4. the **heart**;
  5. the length;
  6. More.
* The heart shows on every song row all the time, the playing row
  included.
  * It is an outline until the song is a favourite, then filled in
    `accent-text`.
  * It does what Add to Favourites and Remove from Favourites do, in
    Jellyfesh's favourites; a source's likes stay read-only.
  * Its label names the song: "Add {title} to Favourites", "Remove {title}
    from Favourites".
* From 720 px of row width the album has a column of its own (the title
  1.4 parts, the album 1). Narrower, the line under the title reads
  "Artist · Album".
* The heart (32 px), the length (48 px, tabular figures, end-aligned) and
  More keep fixed widths 4 px apart, so they line up down the list.
* The artist and the album are links to their pages, in the library or the
  song's source, as Go to Artist and Go to Album open them.
  * They are underlined while the pointer is over them.
  * A name without a page is plain text.
  * They take no Tab stop: the song menu has Go to Album and Go to Artist.
* An album's own page leaves the album out of its rows.
* Phones (up to 760 px) show the artwork, the two lines, the heart and More.
  The length and the links are left out; More holds Go to Album and Go to
  Artist. Touch screens of any width don't make the names links.

**The player bar** takes the rows' heart and links:
* **The heart.**
  * It follows the two lines in the bar's first column, shown all the time
    while a song is loaded. It acts and reads as a row's heart.
  * It keeps its 32 px at every width, outside the lines' 112–280 px.
  * The capsule shows it between the title and play. Now Playing keeps the
    one beside its title.
* **The links.** In the second line, the artist and the album are links
  to their pages, as in rows. Choosing one opens the page and leaves Now
  Playing closed.
  * The rest of the artwork and lines still opens Now Playing.
  * A remote source's song links to its pages in that source.
  * While the lyrics bar's line replaces the second line, the links are in
    More (Go to Album, Go to Artist).
* **Room for the title.** The title keeps at least the room it had in
  v0.0.9 (about 14 characters in a 1,000 px window), heart included. When
  the bar is short of room, its tools fold in this order:
  1. In a bar narrower than 1,100 px, the volume slider folds into its
     button. The button opens the slider in a popover on the Panel
     Material. Scrolling over the button and the volume keys still change
     the volume.
  2. Then the mini player button moves into More, which has Open Mini
     Player.
  3. Only then Lyrics and Queue, at the widths where v0.0.9 folded them.
     Now Playing and the keyboard shortcuts still have them.

**Glass** (Misty 1.2, clause 11.4). Each surface has one edge and one
shadow, and nothing else (PRI-02):
* the sidebar is **Mist** with its live blur (26 px), no longer Clear,
  because it carries text;
* the player bar, the capsule, the phone tab bar and Now Playing's dock are
  Veil (32 px), with the full glass edge and `shadow-2`;
* grouped surfaces (lists, Settings groups, shelves, cards) take the Mist
  tint without live blur, with the full glass edge and `shadow-1`;
* Clear only frames artwork, with the soft edge.

**Menus and popovers** (the song menu, More, the quality menu, Devices)
open on the **Panel Material**, solid Cloud unless the person chooses
Frosted.
* A list behind them never shows through. They open over the Veil bar, so
  they are more opaque than Veil (MAT-05, MAT-06).
* One hairline edge (`line-soft`), `shadow-3`, radius 12 (`r-lg`).
* Menus the system draws (the macOS menu bar, native context menus) stay
  native.

**Panel Material** (Settings › Appearance › Transparency): **Solid**
(default) or **Frosted**. "Menus and popovers open on a solid surface.
Frosted lets the page show faintly through them."
* Frosted is a 90 % Cloud fill over Veil's blur (32 px, saturation 175 %).
* Solid stays in place under Reduce Motion and Transparency, the system's
  reduce-transparency and high-contrast settings, and on platforms without
  live blur.
* An open frosted menu is the one extra live blur layer the glass budget
  allows.
* *(core)* for the setting; Jellyfesh Web keeps it in the browser until
  then.

**The accent** (PRI-05) colours the current place in the sidebar and the
phone tabs, and the playing row: `accent-soft` behind `accent-text`, never
the system's blue. Segmented controls and Settings' sections show their
choice as a raised Cloud chip, never blue either.
* Follow the Artwork takes the cover's hue.
* A swatch or a Custom hue holds across songs.
* A song without a cover, or with a cover that has no usable hue, gets the
  default hue (250).

**State across sizes** (PRI-04). These keep their state:
* resizing the window, or crossing 760 or 900 px;
* opening and closing Now Playing, Lyrics or the Queue.

The state kept: the place and its stack of pages, each page's scroll
position, the search text, a name being typed, the selection, and playback
(position and play state).

**Back to a gallery** (PRI-06). Going back from an album, artist or
playlist page (Back, Esc or the browser's back) focuses the card or row that
opened it and scrolls it into view. If it is gone, the next one gets the
focus, else the page's title. The focus ring shows as it does for any
keyboard use.

**Now Playing Backdrop** adds **Blurred Cover**: Artwork (default),
Blurred Cover, Misty.
* Blurred Cover is the cover itself, filling the window: blurred (8 % of the
  window's shorter side) and saturated (150 %).
* A layer of the field's `sky` over it keeps text at AA on any cover: the
  cover is darkened in dark appearance and lightened in light.
* It crossfades between songs like Artwork (dur-4 Fluid). Without a cover it
  shows the Misty field.
* It is drawn once per song, never blurred per frame.
* *(core)* for the setting; Jellyfesh Web keeps it in the browser until
  then.

## Buttons (v0.1.2)

One shape and one size for each kind of control, on every page of every app,
in one place in each app's code; a view chooses a kind and never a number. No
button is an ellipse, and none keeps its toolkit's own rounded rectangle among
the others.

* **A button with words**, a chip and a button that opens a menu are
  **capsules**: the radius is half the height, also when the element changes its
  size and at every Corners setting.
* **A button with only an icon** is a **circle**.
* **A few choices side by side** are a capsule track with a capsule thumb, 3 px
  inside it all round.
* **A choice from a list** is a capsule with the chosen one's words and a chevron.

| Kind | Height | At the sides | Words | Icon |
| --- | --- | --- | --- | --- |
| Button on a page, a sheet, a settings card | 36, at least 96 wide | 18 | 13 semibold | 13–16, 6 from the words |
| Small button: in a row, a notice, a heading, a system form | 28 | 12 | 12 semibold | as the words |
| Button on Now Playing's stage | 40 | 18 | 13 semibold | as the words |
| Icon button: previous, next and the heart on the stage | 44 | | | 18 |
| … in the player bar, Now Playing's top bar, on a cover | 40 | | | 16 |
| … beside a page's buttons (Refresh, More) | 36 | | | 15 |
| … the heart in rows and in the player bar | 32 | | | 13 |
| … in rows, cards and notices | 28 | | | 13 |
| … in the mini player | the core's (`mini_window`) | | | the core's |
| Choices side by side | as the buttons beside them: 36, or 40 on the stage | 16 a segment | 13 semibold | |
| Settings' sections and the library's parts (pill tabs) | 44, with a tab of 36, 4 inside | 16 a tab | 14 semibold | |

* **What they stand on**: on a page the Mist surface with its edge; on a card, a
  sheet or a row a quiet fill (`ink-06`) with a soft edge; in a bar nothing until
  they are pointed at; on Now Playing's stage Veil. A view has at most one button
  filled with the accent, its main action. One that is on is `accent-text` on
  `accent-soft`. One that deletes has its words in `danger`.
* **States**: `ink-06` more under the pointer; 96 % (a circle 92 %) while pressed;
  40 % while disabled; the focus ring follows the shape.
* **Touch**: what a finger can hit is 44 px (48 dp on Android) even where the shape
  is smaller; under a finger Jellyfesh Web's buttons are 44 px high themselves.
* Menus and dialogs the system draws stay native.

## Sources, accounts and For You (v0.0.10)

**The quality menu** adds **Master** and **Hi-Res** above Lossless, where
a source offers them (plugin API 1.4). Settings › Playback › Streaming
Quality lists the same levels. *(core)*

**Accounts.** A source can keep several accounts. *(core)*
* A source's page shows the active account under its name ("Signed in as
  …") and an **Accounts** button. It lists:
  * every account, the active one checked (choosing another switches to
    it);
  * **Add Account…**, the source's sign-in steps, after which the new
    account is the active one;
  * **Sign Out**, for the active account; the next account becomes active.
* Switching changes what Jellyfesh shows from that source: Favourites,
  Playlists, Albums, Artists, For You and search. The queue keeps playing.
* Settings › Sources lists the same accounts under each source, with the
  same actions.

**What {Service} Gives Jellyfesh.** Each source's page ends with this list.
*(core)*
* One line for each of `PluginSummary.offers`, in the core's order:

  | Offer | Line |
  | --- | --- |
  | Search | Songs, albums, artists and playlists in Search |
  | Liked Songs | Your liked songs |
  | Liked Albums | Your liked albums |
  | Liked Artists | Your followed artists |
  | Playlists | Your playlists |
  | Recommendations | Recommendations in For You |
  | Discover | Its own Discover page |
  | Lyrics | Lyrics |
  | Comments | Comments |
  | Details | Details about songs, albums and artists |
  | Downloads | Downloads |
  | Quality Levels | Streaming up to {level} (the best of `qualities`) |
  | Remote Playback | Plays on {Service}'s own apps and devices |
* Only what the source gives is listed.

**Update notice.** When an installed community plugin is older than the
copy in this release's Community Plugins (`PluginSummary.update`), its page
and its card in Settings › Sources say "A newer version ({update}) is in
Jellyfesh's Community Plugins." with **Download**, which opens
`community_plugins_url`. Without that address there is no button. Builds
that include the community plugins replace an older copy at the next start,
so the notice shows only until then (ADR-0033). *(core)*

**Downloads from community plugins.** *(core)*
* While Allow Unofficial Plugins is on, a community plugin that allows
  downloads downloads with no question of its own: the switch's one warning
  covers downloads (ADR-0033).
* The same Downloads flow as any source. In Jellyfesh Web, the song's file,
  into the chosen folder or through the browser.

**Albums and Artists** add the sources' liked albums and followed artists
after the library's, as Favourites does:
* one section per signed-in source, in the source's own words;
* "Updated {time} ago" when cached;
* read-only.

**For You.** The sources' recommendations and the person's own listening on
one page. *(core)*
* Shelves as on Discover:
  * one shelf for each signed-in source that recommends (the plugin's
    `recommendations`), titled with the source's name: its first page, up
    to 20 items, in the source's order;
  * then **Because You Played {artist}** shelves from recent plays, from
    the library and the song's source. No shelf is padded with anything
    else.
* Desktops: in the sidebar after Home. Phones: a For You section on Home,
  after the library size.
* On a phone's Home the shelves' titles are one step below its For You
  heading, as subsections of it: 16 px at weight 600, under the section
  heading's 20 px bold. The For You page keeps them as sections.
* While loading, placeholders the shape of the shelves; a source that fails
  shows its reason and **Try Again**. A source that recommends only for
  songs (its `for-user` answers `unsupported`, as Jellyfin's and Subsonic's
  do) gets no shelf at all, and isn't asked again until its plugin's
  version changes.
* Empty: "Nothing for You Yet", "Play some music or sign in to a source to
  see recommendations here."

**CSV playlists.** Import Playlist… and Export Playlist… take CSV as well
as M3U8. *(core)*
* The columns, after a header row: Title, Artist, Album, Duration, ISRC,
  Source, Link.
* Export picks the format through the save dialog's file type (the web
  asks first: M3U8 or CSV).
* Export fills Source and Link for a source's songs (the source's name and
  the song's link). Library songs and files leave both empty: a CSV is for
  sharing, and file paths would show folder and user names. M3U8 stays the
  format for files.
* Import finds each row by its link, then by ISRC, then by title and
  artist in the library, then by searching the signed-in sources (not
  remote ones such as Spotify). A found song must match the title and the
  main artist exactly, and the length within 3 seconds when both are known.
* While it searches: "Finding Songs… {done} of {total}" and **Cancel**.
  Cancel keeps the songs found so far and goes on to the result.
* After an import: "{n} of {m} songs found", the songs not found listed by
  title and artist, and **Done**.

**AI Sorting** (Pro, the AI Sorting plugin, ADR-0030). It works on the
device only. *(core)*
* **Sort…** is in the More menu of a Jellyfesh playlist and of a source
  playlist. While Pro is inactive it opens the Pro sheet.
* Its sheet, "Sort “{name}”":
  * **Group By**: Language, Singer, Style or Mood;
  * the first time a grouping needs the text model: "Download the {Model}
    text model ({size}) to sort on this device." and **Download** (about
    70 MB, once); then "Downloading {Model}… 35%" and **Cancel**. The file
    is verified before it is used;
  * while the plugin works, "Sorting… 42%" and **Cancel**. Closing the
    sheet cancels too; the songs already sorted are remembered, so sorting
    again is quicker;
  * then the groups, each with its name and number of songs.
* The groups:
  * Language: one per language, Cantonese apart from Mandarin;
  * Mood: Calm, Upbeat, Sad, Romantic;
  * songs a grouping can't place get groups of their own: Unknown Language,
    Unknown Singer, Unknown Style, and for Mood Unclear, No Lyrics and
    Instrumental;
  * songs whose source keeps them out of AI (`ai_processing = false`:
    Spotify) are never sorted: they come last, for every grouping, in **Not
    Sorted**, with "{name} doesn't allow its songs to be used with AI."
    under it (ADR-0035 §5).
* **Sort Playlist** puts a Jellyfesh playlist's songs in group order.
  **Make a Playlist for Each Group** makes one Jellyfesh playlist per group,
  "{name} – {group}", and leaves the playlist as it was. A source playlist
  offers the grouping and Make a Playlist for Each Group, not Sort Playlist.
* Results stay on the device. Settings › Extensions › AI Sorting has
  **Clear Sorting Results**.

## Sign-in sheets (v0.1.0)

Every app signs in to a source in a sheet (a dialog on Windows and Linux)
titled "Sign In to {Service}" ("Connect to {Service}" when it starts from
Add a Source). The core runs the flow (ADR-0004); the sheet draws each step
natively. *(core)*

**Ways to sign in.** One button per way the source's plugin offers, with
these words: **Sign In with QR Code** (`qr`), **Sign In in Browser**
(`oauth`), **Paste Cookies** (`cookie-import`), **Sign In**
(`password-exchange`), **Enter API Key** (`api-key`). Only what the source
offers is shown, so QQ Music (Enter API Key) and Spotify (Sign In in
Browser) never show Sign In with QR Code: neither service lets other apps
sign in with a QR code (ADR-0036). Jellyfesh Web has no Sign In in Browser
or Paste Cookies (docs/web.md says why).

**The steps.**
* **A QR code** (`ShowQr`): the code, dark on white with its quiet zone
  whatever the appearance, about 220–250 pt, then the plugin's sentence, or
  "Scan the code with the {name} app on your phone."
* **A code to type elsewhere** (`ShowCode`, Jellyfin's Quick Connect): the
  code large and selectable, read out one character at a time ("Code 4 8 2
  9 1 3"), the plugin's sentence, and "Waiting for approval…" with a small
  progress ring.
  * **With its page** (`qr`, plugin API 1.5, ADR-0036): under the plugin's
    sentence, a QR code of the page where the code goes, with the code
    filled in, about 180–200 pt, dark on white; then "Scan with your phone,
    sign in to {name} there, then approve." and "Your phone must reach
    {name} at the same address as this device." `{name}` is the source's
    name. For Jellyfin the page is `<server>/web/#/quickconnect?code=…`;
    a server reached as `localhost`, `127.0.0.1` or `::1` has none, and the
    step is as without a page. The code stays the way to sign in from any
    other device.
* **The browser** (`OpenUrl`): "Continue in your browser. Come back here
  when you are done." and **Open Browser Again**.
* **Fields** (`AskFields`): each field as the plugin describes it: its
  label, "Optional" for a field that may stay empty, the plugin's help and
  placeholder, the input its kind needs, secrets masked; **Sign In** waits
  for the required fields.
  * **Enter API Key** for Subsonic and Navidrome (OpenSubsonic API keys,
    offered only when the server lists them): one secret field, "API Key",
    whose help says where keys are made (on Navidrome, "Players & API
    keys"). A refused key says why in the plugin's words, with the server's
    help address as "More: …" when it gives one: the key is not valid
    (error 44), the server does not take keys (42), or two kinds of
    sign-in arrived at once (43).
  * **Sign In** for Subsonic and Navidrome: User Name and Password. From
    v0.1.0 it is offered beside Enter API Key on a server that lists keys
    too, after it, and the password's help then starts with "{server}
    supports API keys, which are safer than signing in with your password,
    so “Enter API Key” is the recommended way."
* **Waiting**: the plugin's progress text.
* **Done**: "Signed in as {account}." and **Done**.
* **Failed**: the plugin's or the core's message alone, with **Try Again**
  (and Close).

Closing the sheet before the end cancels the flow, also before its first
step has come. A sheet shows only the steps of the flow it started (the
core numbers a flow with the id of the command that started it,
docs/core-api.md "Signing in"), never those of another flow to the same
source, such as the "cancelled" that ends one a newer sign-in replaced.
*(core)*

## Radio (v0.1.0)

Songs like the person's liked songs, from the library and the sources
(ADR-0035). Free. *(core)*

* **Favourites:** **Radio** after Play and Shuffle, whenever a song is liked
  there or in a source (also when only the sources' likes show). It starts
  Radio, replacing the queue.
* **For You:** a Radio card comes first (desktops: the For You page; phones:
  Home's For You section, its title a step below the section's, as the
  shelves): Radio's glyph, **Radio**, and
  * "Songs like your favourites, from your library and your sources." with
    **Start Radio**;
  * while Radio plays, "Playing from Radio" with **Stop Radio**;
  * with nothing to start from (`seeds` 0), "Like a few songs, then start
    Radio." and no button.
* **While Radio plays:**
  * the player bar shows Radio's glyph before the quality badge, named
    "Playing from Radio"; it opens Now Playing's queue;
  * Now Playing's More has **Stop Radio**;
  * the queue starts with "Playing from Radio" and **Stop Radio**.
  Stop Radio takes Radio's songs still to come out of the queue; the song
  playing plays on. Phone layouts' mini players have no Radio glyph: the
  queue, More and For You's card say it there.
* When the core cannot start Radio, the app says why in its own words:
  "Like a few songs, then start Radio." or "You're offline, and none of your
  liked songs is on this device."
* The glyph: a point sending waves both ways (Jellyfesh Web's; SF Symbol
  `dot.radiowaves.left.and.right` on macOS).
* **Explore** (v0.1.1, ADR-0040), in Settings › Playback › Radio: how far
  Radio reaches beyond the liked songs, three steps in a segmented control,
  **Familiar**, **Balanced** (the default) and **Adventurous**, with "How
  far Radio reaches beyond your liked songs." Familiar keeps close to the
  liked songs and their artists; Adventurous takes more songs like the songs
  Radio found and other artists. The core applies a change from Radio's next
  refill; nothing else on the Radio card or in the queue changes.

## Customize looks (v0.1.1)

The interface font, glass styles and the Fluid backdrop (ADR-0039). All
three are part of Customize, so they need **Jellyfesh Pro**: without it the
choice carries the Pro badge, choosing it opens the Pro sheet, and the choice
in use stays. The core resolves them into the Look slice (`font_family`,
`glass_recipe`, `backdrop`, `fluid`) and the apps draw what it says.
*(core)*

* **Typeface** (Settings › Extensions › Customize, plugin API 1.6) takes
  System, Rounded, Serif or Monospaced, or any font installed on the device,
  in a searchable list: the presets first, then **Fonts on This Device**
  (**Search Fonts** filters both, case and accents aside). Its description:
  "The font for the whole app: your system's own fonts in this style, or any
  font installed on this device. Jellyfesh adds none, and uses the system
  font where the chosen one is missing." A family the device lacks says
  "{font} isn't on this device, so Jellyfesh uses the system font." The
  font is the whole interface's, lyrics included. Jellyfesh Web lists the
  presets, common font stacks and, with **Show Fonts on This Device…**, the
  fonts the browser may read (Chrome and Edge on a computer, after the person
  allows it); elsewhere "This browser can't list the fonts on this device.
  Chrome and Edge on a computer can."
* **Glass Style** (Settings › Appearance › Transparency, under the slider):
  **Standard** (Misty's glass, the default), **Clear**, **Frosted**,
  **Smoked**, **Milky**, **Deep**. "How glass looks everywhere: Standard is
  Misty's; the others change its blur, tint and colour." It applies to every
  glass surface and grouped surface; the Transparency setting and
  Customize's Glass still scale it, and solid glass stays solid. Jellyfesh
  Web shows each style as a small pane over the same colours.
* **Fluid** (Settings › Appearance › Now Playing Backdrop, after Misty): the
  cover's colours in soft glows that drift slowly behind Now Playing, in a
  still picture beside the other backdrops. "Fluid moves the cover's colours
  slowly behind Now Playing. It stays still while motion is reduced." While
  it is drawn (Pro active, or Fluid being tried: "Trying looks" under
  Settings), **Fluid Motion**: **Calm**, **Flowing** (default), **Lively**.
  Its colours crossfade between songs like the theme; ink keeps 4.5:1 over
  every colour. The glows rest under Reduce Motion (the
  system's, or Reduce Motion and Transparency) and stop while Now Playing
  cannot be seen. Only Now Playing has it: the library's screens keep the
  Misty field under their live glass.

## Now Playing: crisp lyrics, translations, links and the record (v0.1.1)

ADR-0038, in every app.

* **Crisp lyrics.** Nothing in lyrics is blurred, scaled, shadowed or
  glowing: Now Playing's lyrics, the line under the cover (the Artwork
  layout), the lyrics bar, the mini player's line and Desktop Lyrics. Every
  line keeps its size; lines still to come are `lyrics.ink-inactive`, sung
  ones `ink-30`, the active line `ink-90` or the look's highlight, in the
  look's weight. Customize has no Glow setting (Customize 0.0.8); a glow
  kept from before is dropped. The lyric colours stay.
* **Show Translations** (a toggle with the setting's name and its on or
  off state): in Now Playing's top bar while the song's lyrics have a
  translation with at least one line, hidden otherwise. It switches
  Settings › Appearance › Lyrics › Show Translations, so the lyrics, the
  lyrics bar and the line under the cover follow. Keys: ⌥⌘T on macOS (View
  › Show Translations), Ctrl+T on Linux, Ctrl+Shift+T on Windows (Ctrl+T is
  Repeat there), T in Jellyfesh Web (browsers keep Ctrl+T and Ctrl+Shift+T);
  none on Android. The key does nothing while the button is hidden.
* **Vinyl** (a toggle, beside Show Translations): turns the artwork into a
  record in every Now Playing layout. It is part of Customize: without Pro
  it opens the Pro sheet; Pro Preview builds have it. The core keeps the
  choice (`Settings.vinyl`) and says when the record shows
  (`LookSnapshot.vinyl`).
  * The record: a disc of #141416 in both appearances; hairline grooves of
    white at 7 % (`vinyl.groove-alpha`) every 1.2 % of the diameter
    (`vinyl.groove-step`, at least 2 px apart) from the label to the rim;
    the cover as a round label of 42 % of the diameter (`vinyl.label`) with
    a spindle hole of 3 % (`vinyl.hole`); the artwork's shadow. No sheen.
  * It turns once every 10 s (`vinyl.turn`), linearly, while music plays;
    paused or stopped it stays where it is and goes on from there; with
    Reduce Motion (the system's, or Reduce Motion and Transparency) it does
    not turn. It rests at 88 % while paused, as the cover does. It turns on
    the GPU without laying anything out again.
* **The names.** The artists and the album under the title (and beside the
  Lyrics layout's small cover) are links: the line the core gives in pieces
  (`NowPlaying.artists`, `album_page`; ADR-0038 §3), " · " before the album.
  Each artist with a page is its own link: library songs open the library's
  artist and album pages; a source's song opens the source's pages when its
  plugin gave their ids (its primary artist and its album); everything else
  is plain text. A link is underlined while pointed at, reached by the
  screen reader (and by Tab where the platform's text links take focus:
  Windows, Linux, the web) with the name as its label and Go to Artist or
  Go to Album as its hint, and choosing it closes Now Playing and opens the
  page the way the player bar's names do.

## Lyrics that stay still (v0.1.2)

ADR-0051, in every app. *(core)* for what is current and for the setting.

* **One layout.** A line's breaks, spaces and height never change: what is sung
  is colour painted over its one layout.
* **Pauses.** The line just sung stays the current one until the next begins. In a
  pause of 8 s or more it dims as soon as it is sung, like the lines before it. A
  pause of 4 s or more that the lyrics mark shows three dots, "• • •", as the
  current line; screen readers say "Instrumental". Sung lines stay `ink-30`:
  between two lines nothing turns bright.
* **A click plays from there.** A click or tap on a line of synced lyrics plays from
  its start (also when paused), and brings the lyrics back to the music after they were
  scrolled away. Pointed at, a line brightens one step over a soft fill, with the
  platform's link pointer. For the keyboard and screen readers each line is a
  button, "Play from this line". A press that moves is a scroll and plays nothing.
  Lyrics without times do none of this.
* **Gradual Change** (Settings › Appearance › Lyrics, on): a line's colours change
  over 600 ms when it becomes the current one and when it stops; the sung part of a
  word fills with a soft edge of 0.8 em; lines fade out over the top and bottom 24 %
  of the pane. Off: the colours change over dur-2, the edge is sharp, and the
  fade is 12 %. With Reduce Motion the whole line lights at once, over dur-1.
  The values are tokens (`lyrics.change-gradual`, `sweep-edge`, `fade-gradual`,
  `fade`).

## The lyrics' menu, and words one by one (v0.2.0)

ADR-0059, in every app. *(core)* for the values, what is free, long notes and
estimated words.

* **Lyrics Look**, a button with "Aa" in Now Playing's top bar, before Show
  Translations and Vinyl, while lyrics show (the Lyrics pane, the Lyrics layout). It opens a menu
  on the app's glass beside the lyrics, 320 px wide (a sheet from below on phones), that
  leaves the lyrics in sight. Every change shows on them at once and is saved at once: no
  Keep and Undo. In this order:
  1. **Lyrics Size**: a slider from 60 % to 200 % in steps of 5, a small and a large
     A at its ends, the value beside the title; a double click on it gives 100 %.
  2. **Font**: the name in use, which opens the list: **Same as the App**, System,
     Rounded, Serif, Monospaced, then **Fonts on This Device** with **Search Fonts**
     (Typeface's list, ADR-0039), each name in its own font.
  3. **Weight** (Pro badge without Pro): Regular, Medium, Semibold, Bold, Heavy.
  4. **Colour** (the same): round swatches: Artwork (the cover's own colour), Accent
     Colour, white, #FF5A5F, #FF9F0A, #FFD60A, #30D158, #64D2FF, #5E9EFF, #BF5AF2,
     and **Custom Colour…**.
  5. **Word by Word**: "Words light as they are sung, when the lyrics have their
     times."; while it is on, indented, **Words Rise**, **Long Notes Grow** and
     **Estimate the Words**: "For lyrics with times for lines only. The words may not
     match the singing." While the song's lyrics are such and this is off, a line
     above it says "This song’s lyrics have times for lines only."
  6. **Lyrics Alignment**, **Show Translations**, **Show Romanization**, **Gradual Change**.
  7. **Reset to Defaults**, while anything differs.
  Without Pro, Weight and Colour open the Pro sheet, as Vinyl's button does. Esc, a click
  outside or the button again closes it; the arrows and Tab reach every row.
* **What is drawn** is the look's: `lyrics_typeface`, `lyrics_font_family`,
  `lyrics_weight`, `lyrics_highlight`. The size (`Settings.lyrics_scale`) multiplies the line,
  the translation and the romanization in Now Playing only; the rest holds in the line
  under the cover, the lyrics bar, the mini player and Desktop Lyrics too.
* **Words** light from their start to their end, as before. With **Words Rise** a word
  goes up by 6 % of the text's size as it begins, over its own length but at least 300 ms,
  on Fluid, and comes down when the line stops being the current one, with its
  colours. With **Long Notes Grow** a word that is held (`word_held`) swells while it is
  sung: each letter to 108 % and back, one after another from its first to its last. Nothing
  else moves for it, and nothing blurs or glows. With Calm a word only fills; with less
  movement asked for the whole line lights at once; with Animations Off a word lights when it
  begins, without a fill. With Word by Word off the whole line lights when it begins.
* **The lines glide** to the next one: with Lively each line further down starts
  `lyrics.stagger` (40 ms) after the one above, on the standard spring; with Calm all
  together over dur-3 on Fluid; else they are there at once.
* **Estimated words** (`LyricsSnapshot.estimated`) are drawn like any; Now Playing › Info
  goes on saying "Line by line".

## Refresh and whole lists (v0.1.1)

ADR-0044. *(core)*

* **Refresh** reloads the page shown from the library and the sources, past
  the caches that keep pages fast: Home, For You, Discover, Albums, Artists,
  Songs, Playlists, a playlist, Favourites, an album, an artist, search
  results and a source's pages. While it runs, its button turns into a
  spinner (a second press does nothing); a part that could not be reloaded
  says why in a message, and the page keeps what it showed. Pages that load
  from a source keep their rows until the fresh ones replace them.
  * **macOS:** a Refresh button at the end of each page's header, and
    **View › Refresh** (⌘R).
  * **Windows:** a Refresh button at the end of the title bar for the page
    shown; **Ctrl+R** and **F5**.
  * **Linux:** a Refresh button in each page's header bar; **F5** (Ctrl+R is
    Repeat).
  * **Android:** pull down at the top of a page's list; **Refresh** in More
    on album, artist, playlist and source pages.
  * **Jellyfesh Web:** a Refresh button by each page's title; **Shift+R**
    (Ctrl+R is Repeat; the browser keeps F5 and Ctrl+Shift+R for reloading
    the page).
* **Shuffle gathers the whole list.** Shuffle on a source's album, playlist
  or liked songs loads every page first, then shuffles them all, up to 5,000
  songs. While it loads, a notice at the top of the window: "Loading
  Songs… {loaded}" ("Loading Songs… {loaded} of {total}" when the source says
  how many), with **Cancel** (the queue stays as it was). A longer list
  shuffles its first 5,000 songs: "Shuffling the first 5,000 songs.". Play,
  and a song chosen, start at once as before. The library's lists already
  shuffle whole.
* **A busy source makes a list wait, not end** (v0.1.2, ADR-0053). The songs that
  came play, and the same notice says under its count "{service} is busy. The rest
  will load by itself." (or that it can't be reached). When a list ends early all the
  same, the notice says how many songs are in the queue, has **Load the Rest** and goes
  by itself after 10 seconds. Never an alert: "Playback Problem" is only for what stops
  the music. States and words in four languages:
  [`busy-sources.md`](busy-sources.md). *(core)*
* **Rows round with their card.** A row whose hover or playing fill reaches
  its card's edge takes the card's corner (the card clips it, or the first
  and last rows take the card's radius less their inset): never a second,
  tighter curve inside the card's.

## Switching (v0.1.1)

ADR-0045, in every app: switching is quick, and the look stays. The lengths
are the `switching` tokens, on Misty's curves.

* **Places and pages** fade in and rise 8 px over `switching.page-in`
  (180 ms, Fluid); going back fades the page underneath in over
  `switching.page-back` (120 ms). Jellyfesh Web's lists raise their first 8
  rows or covers 16 ms apart (`switching.cascade-step`) over `page-in`; the
  rest appear with the page.
* **Now Playing** rises out of the player over `switching.now-playing-open`
  (240 ms, Fluid) and sinks back over `switching.now-playing-close` (200 ms,
  Exit). Where the toolkit morphs the player's artwork into Now Playing's
  (Jellyfesh Web's view transition, Windows' connected animation), the morph
  takes `switching.morph` (240 ms), as does a cover growing into the page it
  opens. Its backdrop comes with it; only a new song's crossfades in (dur-4).
  The player under it fades out and keeps its room, so the page under it
  does not move, and nothing time-driven runs under Now Playing.
* **Panes** (Lyrics, Queue, Info, Comments) crossfade over `switching.pane`
  (120 ms) where an app crossfades them, and switch at once elsewhere.
* **Sheets, menus and popovers** the app animates grow from 96 % and fade
  in over `switching.popup` (180 ms); the system's own keep the system's
  motion.
* **What moves:** opacity and transforms only. Blur, materials, shadows and
  layout never animate during a switch, and list rows have no entrance of
  their own beyond Jellyfesh Web's cascade.
* **Reduce Motion** (the system's, or Reduce Motion and Transparency): each
  switch is a fade of its own length, at most dur-1 (160 ms), and nothing
  moves; with the system's animations off (Linux), nothing animates.

From v0.2.0 these are what **Calm** does; the next section has both levels.

## Movement (v0.2.0)

ADR-0056, in every app: Settings › Appearance › **Animations**: **Lively** (the default),
**Calm**, **Off**. What an app does, from the setting, the system's own and Reduce Motion
and Transparency, is one rule (`jf_tokens::moving`, `tests/contract/movement.json`): *Lively*,
*Calm*, *fades* (less movement is asked for: ADR-0045's short fades, nothing travels) or
*nothing*. The values are the token group `movement`, with `switching` and `motion` for
Calm. *Spring* below is the standard one (340 ms, bounce 0.16), *snappy* the small one
(260 ms, 0.34).

| What | Lively | Calm |
|---|---|---|
| **A place** chosen in the sidebar, the bar, the rail or the tabs | The page comes 24 px from below when its place is further down the list (further right in a bar), from above when it is further up; fades in over 140 ms; spring. The page left fades out in 90 ms | In over 180 ms, 8 px from below |
| **The mark of the place** (the filled capsule) | Glides from the old place to the new; spring | The same, 180 ms, Fluid |
| **A page opened from a cover** (album, artist, playlist) | The cover grows from where it is into the page's own, spring; title and buttons rise 20 px, 40 ms apart; the rest fades in. From a row or a name: as a place, from below | As a place |
| **Back** | The cover goes back to where it was, if that is in sight; else the page under it comes from above. No list comes in again | A fade, 120 ms |
| **A section of a panel**: Settings, Now Playing's panes, the phone's Library, Search's kinds, a guide's pages, tabs anywhere | The section comes 32 px from the side its tab is on and fades in, spring; the one left goes 16 px the other way and fades out in 90 ms. The tab's mark glides | A crossfade of 120 ms with 8 px; the mark glides in 180 ms |
| **A list or covers shown the first time** | The first 14 rise 16 px and fade in, 24 ms one after another (covers from 97 %); the rest with the last. Not on Back, after Refresh or while scrolling | They come with the page |
| **Rows** added, removed, sorted, moved | The others glide to their new places, spring; a new one fades in from 97 %; one removed fades out in 90 ms | The same over 180 ms, Fluid |
| **A row or cover dragged** | Lifts to 103 % with its shadow, the others make room; spring | The same, Fluid |
| **A button or cover held down** | To 95 %, back with a snappy spring | To 98 %, dur-0 |
| **A cover pointed at** | Rises 4 px and grows to 102 %; its Play button springs in from 80 %; snappy | Rises 2 px; the button fades in |
| **A heart**, a tick, "added", "downloaded" | The new shape grows to 130 % and springs back; taking a heart away shrinks it to 80 % first | The shapes crossfade, dur-1 |
| **Play and Pause, Shuffle, Repeat, a switch, a round mark** | The shapes change into each other; a switch's knob and a mark slide; snappy | The same, dur-1, Fluid |
| **A menu, popover, tooltip** | Grows from 92 % out of the corner at its button, spring; goes in 90 ms | From 96 %, 180 ms |
| **A sheet or dialog** | From 92 % and 16 px below its place, spring, the window under it dims in 140 ms; goes to 96 % in 90 ms. On phones it comes from the lower edge and follows the finger | From 96 %, 180 ms |
| **A notice** | Drops in 24 px from its edge, snappy; goes the same way | 8 px, 180 ms |
| **Now Playing opens** | The player's artwork grows into Now Playing's, spring; names, controls and the pane rise 20 px, 40 ms after one another; the backdrop fades in | Rises 32 px, 240 ms |
| **Now Playing closes** | The artwork goes back into the player, the rest fades in 90 ms | Sinks 24 px, 200 ms |
| **The next song** | The artwork leaves 72 px to the left and shrinks to 90 %, the new one comes from the right (Previous: the other way); the names change 30 ms later, 12 px the same way; in the player bar the cover and the names likewise, 12 px. The backdrop crossfades (dur-4) | A crossfade, dur-3 |
| **Paused** | The artwork rests at 88 %, spring | The same, dur-3, Fluid |
| **The player** when the first song starts, and when the queue ends | Rises from below the window's edge, spring | 8 px, 180 ms |
| **The mini player, Desktop Lyrics** | Grow from 90 % where they stand, spring | Fade, 180 ms |
| **A number, a bar, a ring** that changes | Runs to its new value in 240 ms | The same |
| **Content that was loading** | Takes the place of its placeholder in a fade of 140 ms | The same |
| **Colours** of a new theme, accent or appearance | Crossfade, dur-4 | The same |

What holds for all of it:
* It starts in the frame after the click, and nothing waits for it: the new view takes
  clicks, keys and scrolling from its first frame. A second click during a movement acts at
  once, and the movement turns round from where it is.
* Only opacity and transforms move (ADR-0045 §2): never blur, materials, shadows, sizes or
  layout.
* Nothing moves by itself but what shows that music plays. Nothing out of sight animates.
  No movement belongs to a row while its list scrolls.
* Screen readers and the keyboard's focus go to the new view at once.
* Test runs and screenshots look at things at rest.

## Settings

Sections in this order in every app: **Appearance · Playback · Library ·
Downloads · Sources · Extensions · About**. Jellyfesh Web's Downloads has
the groups a browser can use (see Allowed differences). Groups and rows in
this order:

**Appearance**
1. **Theme**: System, Light, Dark (with pictures). "Light, dark, or the same
   as <system>."
2. **Accent Colour**: Follow the Artwork; the ten swatches; Custom with a hue
   slider.
3. **Transparency**: Solid … Clear; **Glass Style** (Standard, Clear,
   Frosted, Smoked, Milky, Deep; v0.1.1, Pro); **Panel Material** (Solid,
   Frosted; v0.0.10); Reduce Motion and Transparency.
4. **Layout** (v0.1.2, ADR-0050): **Navigation**: Sidebar, Top Bar, Icon Rail,
   each with a small picture, "Where the places are in a wide window." (not on
   phones); **Home**: Shelves, Compact, "Compact shows more of your music at once."
5. **Now Playing Backdrop**: Artwork, Blurred Cover (v0.0.10), Misty, Fluid
   (v0.1.1, Pro); with Fluid, **Fluid Motion** (Calm, Flowing, Lively).
6. **Lyrics**: **Lyrics Size** (a slider, 60 % to 200 %; three sizes until v0.1.2),
   **Font**, **Weight** and **Colour** (Pro), **Word by Word** with Words Rise, Long
   Notes Grow and Estimate the Words (v0.2.0, as in the lyrics' menu: "The lyrics' menu"
   above), Lyrics Alignment (Start, Centre), Show Translations, Show Romanization, **Gradual
   Change** (on; v0.1.2): "Lines brighten and dim gradually, words fill with a soft edge,
   and lines fade at the top and bottom."; then Show Lyrics Bar and Desktop Lyrics. Lyrics
   settings live only here and in the menu: no separate Lyrics section.
7. **Mini Player** (v0.0.8; v0.1.2, ADR-0049):
   * **Layout**: Card, Cover, Bar, each with a small picture;
   * **Shape**: Rounded, Square, Capsule;
   * **Size**: Small, Medium, Large, and Custom once the window was dragged to a
     size of its own: "Drag the mini player’s edge for any other size.";
   * **Keep on Top** (on);
   * **Open When the Window Is Closed** (off): "Keep the mini player when
     you close the window while music plays.";
   * **Show Lyrics Line** (on);
   * **Hide at the Screen’s Edge** (on with Pro; with a Pro badge and off without,
     when it opens the Pro sheet): "Dragged to an edge, the mini player slides out of
     sight until you point at its tab.";
   * on Android instead, **Mini Player in Picture-in-Picture** (off):
     "Show the mini player when you leave Jellyfesh while music plays.", and
     **Layout** with Card and Cover.
8. **App Icon** (macOS, Windows, Android).
9. **Animations** (v0.2.0, ADR-0056): **Lively**, **Calm**, **Off** (a segmented control):
   "Lively is springy, Calm is soft and short, and Off changes everything at once."
   While less movement is asked for, in its place "Your system asks for less movement, so
   Jellyfesh only fades." or "Reduce Motion and Transparency is on, so Jellyfesh only fades."
   Then **Opening Animation** (on; v0.1.2, ADR-0047): "The Jellyfesh icon draws itself when
   the app opens." Turning it on plays it once; with Animations Off it is greyed and does
   not play.
10. **Language** (every app from v0.2.0, ADR-0055), its heading with a globe and, unless the app
   is in English, the word Language after its own ("言語 · Language"): System, English,
   简体中文, 繁體中文, 日本語: "The language Jellyfesh is shown in." (Jellyfesh Web: "The language
   Jellyfesh Web is shown in."). Where an app cannot change at once: "Jellyfesh changes its
   language when it starts again." and **Restart Now**.
11. **Customize…**: "Corners, glass, type, layout and shortcut keys."
    Opens Extensions › Customize (with a Pro badge while Pro is inactive).

**Trying looks** (v0.1.1 hotfix, ADR-0046). Each look of Appearance (Theme,
Accent Colour, Transparency, Glass Style, Panel Material, Layout (v0.1.2), Now
Playing Backdrop and Fluid Motion, and the Lyrics rows) and each of Customize's
settings is tried on the whole app as it is chosen, sliders while they move;
nothing is saved yet. A bar shows: macOS under the section tabs, Windows
under the section pills, Linux under Settings' header bar, Android
floating above the player and the tab bar, Jellyfesh Web at the top of
Settings and at the foot of the Customize sheet:

* **"Trying a new look."**, then "Keep it, or Undo to go back.", or
  "Keeping it needs Jellyfesh Pro." while it tries a Pro look (a glass style
  other than Standard, Fluid, a weight or a colour for the lyrics, Customize's settings) and
  Pro is off;
* **Undo**: the saved look again;
* **Keep** (the suggested button): saves it; while it needs Pro, Keep opens
  the Pro sheet, and the look is kept once a code (or a purchase) turns Pro
  on.

Choosing a Pro look without Pro tries it; the Pro badges stay. Leaving the
page or section (another section, another page, closing Customize's row or
sheet, or the window) undoes what was not kept. Reduce Motion and
Transparency, the Mini Player rows, the App Icon, Animations, the Opening
Animation, Desktop Lyrics and Language apply at once, as do other plugins' settings. So does
everything in the lyrics' menu, which has no bar. Customize's settings
have no Save; **Reset to Defaults** is tried too.

**Playback**
1. **Output**: Output Device (System Default, then the devices).
2. **Crossfade**: Crossfade, Length (1–12 s), Album Continuity.
3. **Volume Levelling**: ReplayGain (Off, Track, Album), Preamp. "Evens out
   loudness using the ReplayGain tags in your files."
4. **Equalizer**: Equalizer (on/off), Preset (Flat, Bass Boost, Vocal,
   Treble from the core's `eq_presets()`; Custom once a band moves), Preamp,
   the ten bands, **Reset to Flat**.
5. **Streaming**: **Streaming Quality**: Auto, Master and Hi-Res (where a
   source offers them, v0.0.10), Lossless, High, Normal, Low. "Auto plays
   lossless, or High on a metered connection." The same setting as the bar's
   quality menu.
6. **Radio** (v0.1.1, ADR-0040): **Explore**: Familiar, Balanced,
   Adventurous (a segmented control; Balanced by default). "How far Radio
   reaches beyond your liked songs."
7. **Startup**: Resume Playback, "Start playing where you left off when
   Jellyfesh opens."

**Library**
1. **Music Folders**: the folders, each with Show in Finder / Explorer /
   Files where the platform has one and **Remove Folder…**, which asks
   "Remove “Name” from the library?" ("Its songs leave the library and its
   playlists. The files stay where they are.", Cancel, Remove Folder). Then
   **Add Folder…**.
2. **Watch Folders**: "Update the library when files change."
3. **Rescan Library**: "Look for new, changed and removed files.", with the
   scan's progress and Last Scan.

**Downloads** (v0.0.8, ADR-0025; v0.1.0, ADR-0034; v0.1.1, ADR-0041)
1. **Folder**: **Ask Each Time** (on): "Choose the folder, quality and
   what to include each time you download." (Android: "Choose the quality
   and what to include each time you download."; Jellyfesh Web: "Choose
   the folder and what to include each time you download."). Off, Download
   starts at once with these settings, without the Download sheet (Pages,
   "Album, artist and playlist pages"). Then the folder, with **Change…**
   and Show in Finder / Explorer / Files. Android saves to Music/Jellyfesh.
2. **Quality**: Original ("The file exactly as your server keeps it."),
   High, Normal, Low.
3. **File Names**: "The parts of each file’s name, in order. A / starts a
   folder." The name picker (the parts, edits and issues are the core's):
   * the template's parts as chips, in order: a field by its name (Artist,
     Album Artist, Album, Title, Track Number, Disc Number, Year, Source), a
     folder break as `/`, the separators as `␣`, `-` and `.` (named Folder,
     Space, Dash and Dot for screen readers), other text in quotes. A
     chip's menu: **Move Left**, **Move Right**, **Remove**;
   * **Add**: a button per field, then `/` Folder, `␣` Space, `-` Dash and
     `.` Dot; each adds its part at the end;
   * "Preview: Album Artist/Album/01 Title.flac", and the first thing wrong:
     "Add at least one part.", "Jellyfesh doesn’t know {field}.", "A { has
     no closing }.", "A folder has no name: remove the extra /." or "The
     name ends with a folder: add a part after the last /." (in the danger
     colour: the name is not saved, the last good one stays), or "Without
     the title, songs may get the same name." (a warning: it is saved);
   * **Edit as Text**: the template's text field, for text the buttons
     cannot add; **Use Default** while it isn't the default.
4. **Tags**: "Converted files get the checked tags. Original files get the
   ones they lack when Add Missing Tags is on."
   * **Add Missing Tags** (off): "Original files are kept as they are unless
     this is on.";
   * a checkbox per tag, all on: Title, Artist, Album, Album Artist, Track
     Number, Disc Number, Year, Genre, Cover, Lyrics. They are greyed while
     they change nothing: at Original quality with Add Missing Tags off
     (v0.1.0; the rule is each app's logic, tested; Jellyfesh Web below).
5. **Lyrics and Cover Files**:
   * **Save .lrc Files** (off): "Synced lyrics in an .lrc file beside each
     song.";
   * **Save Cover Image** (off): "A cover image in each album’s folder, or
     one named after the song when albums share a folder."
6. **Network**: **Pause on Metered Connections** (on): "Downloads wait while
   you're on mobile data, a hotspot or another metered connection." Every app
   reports its network to the core, so every app but the web shows it.
   **Downloads at Once** (1–4).
7. **Space Used** and **Remove All Downloads…** (asks first).

**Sources**
1. **Add a Source**: as on the Sources page. Choosing a service asks for the
   Server Address (the core's example as placeholder) and how to sign in.
2. **Installed**, with **Install from File…** in its heading. Each source:
   its name, the Official or Community · unofficial badge, "Signed in as …"
   or "Not signed in"; then Enabled, the sign-in buttons for each method it
   offers (or Sign Out), its own settings, "Version 1.2.0 · Author", and
   **Uninstall…**, which asks "Uninstall Name?" ("Its settings and sign-in
   are removed.", Cancel, Uninstall). With none: "No Sources Installed",
   "Install a source plugin from a .jfpkg file."
   From v0.0.10 a source also lists its accounts, as on its page, and shows
   the update notice when its plugin is made for an older plugin API.
3. **Unofficial Plugins** (ADR-0033): "Official sources are signed by
   Jellyfesh. Unofficial plugins use services without their permission and
   are off unless you allow them." and **Allow Unofficial Plugins**, off by
   default. Turning it on the first time shows its warning (Steps that ask
   first); once accepted it turns on at once. On, every unofficial plugin is
   on, those that come with Jellyfesh and those installed from files, with no
   question when one is turned on and none before a download; each still has
   Enabled, to turn it off. Off, they all show "Unofficial plugins are turned
   off" and their Enabled switch cannot turn on; their accounts and settings
   stay. Install from File… of an unofficial plugin needs it on.

4. **Proxy** (v0.2.0; [`proxy.md`](proxy.md)): System, None, Custom, for everything Jellyfesh
   fetches.

**Extensions** (v0.0.7; ADR-0019, ADR-0020, ADR-0021, ADR-0032, ADR-0043)
1. **Jellyfesh Pro**: with Pro Preview, "Pro features are free in this
   preview build."; bought in a store, "Jellyfesh Pro · Purchased"; with a
   code, its status line, **Check Again** while its last check failed
   (Checking… while one runs) and **Remove Code…** (asks first):

   | The code | The line |
   | --- | --- |
   | listed at today's check (or the controller's switch is off) | Pro is on · code …-{suffix} · checked today |
   | the same, checked before today | Pro is on · code …-{suffix} · checked {date} |
   | signed in with the Pro server, checked today (v0.1.1) | Pro is on · code …-{suffix} · signed in on this device · checked today |
   | the same, checked before today | Pro is on · code …-{suffix} · signed in on this device · checked {date} |
   | a check is running and it isn't on | Checking your code… |
   | the last check failed | Couldn't check your code; Pro stays on until {date}. |
   | checks failed for 14 days: offline | Pro is paused: connect to the internet so Jellyfesh can check your code. |
   | the same: no list | Pro is paused: Jellyfesh couldn't get the code list. Try again later. |
   | the same: the list didn't verify | Pro is paused: the code list couldn't be verified. Update Jellyfesh, then try again. |
   | no longer listed | This code was removed, so Pro is off. |
   | past its expiry (v0.1.1) | This code expired on {date}, so Pro is off. |
   | signed out by the seller, or the device unknown to the server (v0.1.1) | This device was signed out of this code, so Pro is off. Enter the code again to sign it back in. |

   Under the line, while a code with an expiry works: "This code works
   until {date}." (the day of its last working moment, so an expiry at
   midnight UTC names the day before in UTC). Check Again also shows for an
   expired code, which an extension brings back. In builds that take codes
   (not Pro Preview, not the store builds), a second note says what entering
   a code sends: with a Pro server, "Entering a code signs this device in
   with the Jellyfesh Pro server: Jellyfesh sends it a fingerprint of the
   code (never the code), a random ID for this installation, the device’s
   system and model, and the Jellyfesh version, and the server sees your IP
   address and approximate location. Checks at launch ask it again. Remove
   Code signs this device out."; without one, "Jellyfesh checks a code by
   downloading the public list of valid codes; it sends nothing about you or
   the code. If the code signs devices in, Jellyfesh asks you first." (the last
   sentence from v0.1.2)

   Without Pro, "AI Lyrics, AI Sorting and Customize are part of Jellyfesh
   Pro.", **Buy Jellyfesh Pro – {price}** and **Restore Purchases** (store
   builds only), and **Enter Code…**, which also shows while a code is
   removed or paused (where codes work). Then the links Licence Agreement,
   Privacy Policy and Terms of Sale. `{date}` is the platform's medium date
   in the person's language; "today" is the device's calendar day.
2. **AI Lyrics**: Enabled; its settings (the localised schema, by group);
   **Sign In** or Sign Out for the online mode's API key ("API Key Added");
   **On-Device Models**, each "Name · Size" with **Download**, "Downloading…
   35%" with **Cancel**, or "Ready" with **Delete…**; **Sending Audio**,
   each allowed origin with **Stop Allowing**; "Version 1.2.0 · Author".
3. **AI Sorting** (v0.0.10, ADR-0030): Enabled; its settings (Cantonese:
   "Group Cantonese songs apart from Mandarin when their lyrics are written
   in Cantonese.", on); the text model as AI Lyrics shows its models (Jellyfesh
   Web instead says it has none: see Allowed differences);
   **Clear Sorting Results**; "Version 1.2.0 · Author".
4. **Customize**: Enabled; its settings by group (Look, Layout, and on
   desktops and the web Shortcut Keys, v0.1.2; its Lyrics group is the app's own from
   v0.2.0);
   **Reset to Defaults**.
5. Any other extension the same way, and **Install from File…** in the
   section heading. Every extension ends with "Version · Author" and
   **Uninstall…**, which asks as sources do ("Uninstall Name?", "Its
   settings and sign-in are removed."); a bundled extension the person
   uninstalls stays uninstalled until they install it again.

**About**: **Keyboard Shortcuts** on desktops and the web (from v0.1.2 every
command that has a key, from the `Look` slice, with the key in force; then the
app's own keys that are no command); the version (from the build, never typed in), **Welcome Guide…** (v0.1.1, below), **Plugin Guide…**
(v0.1.2, below), and the website
and the third-party licences where the build knows where they are published;
**Licence Agreement** and **Privacy Policy**. Direct downloads also have
**Check for Updates** and **Check for Updates Automatically**; when a newer
version exists, "Jellyfesh {version} Is Available" and **View Release**.

### Accounts (v0.2.0, ADR-0057)

People sign in to Jellyfesh Pro with a name and a password instead of entering a code; codes
go on working. What the core says and the calls: [`accounts.md`](accounts.md). Store builds have
neither. *(core)* for every rule; the apps show `ProSnapshot`.

* **Settings › Extensions › Jellyfesh Pro, without Pro** (and the Pro sheet): **Sign In…**, the
  suggested button, then **Enter Code…**, then Buy and Restore where a store sells it.
* **Signed in**, the status line says who and what:

  | The account | The line |
  | --- | --- |
  | has Pro, checked today | Signed in as {name} · Pro is on · checked today |
  | the same, before today | Signed in as {name} · Pro is on · checked {date} |
  | has none | Signed in as {name}. This account has no Pro yet. |
  | had it until a day | Signed in as {name}. Pro of this account ended on {date}. |
  | a check is running and it isn't on | Checking your account… |
  | the last check failed | Couldn’t check your account; Pro stays on until {date}. |
  | checks failed for 14 days | Pro is paused: … (offline, no answer, or an answer that didn't verify) |
  | signed out elsewhere, blocked or deleted | This device was signed out of {name}, so Pro is off. Sign in again to use it here. |

  Under it "Pro of this account works until {date}." while it has an end, and "Your password was
  made for you. Choose your own." with **Change Password…** while the password is temporary. Then
  **Your Account…**, **Check Again** (as for a code) and **Sign Out…** (asks first). Without Pro also
  **Enter Code…**, which joins the code to the account.
* **Sign In to Jellyfesh Pro**, a sheet: "Sign in with the account you were given, or make one of your
  own."; **Account Name**, **Password** (with an eye: Show Password, Hide Password); the note on what
  signing in tells the server; **Sign In**, the suggested button ("Signing In…" while it runs); below, as
  plain buttons, **Make an Account…** (not while the server says only the seller makes them) and
  **Enter Code Instead…**. What went wrong stands above the buttons, in the danger colour, and the
  fields keep what was typed. Return signs in. The system's password manager may fill and keep both
  fields, where it has a way in.
* **Too many devices**: the sheet shows "This account is signed in on as many devices as it allows
  ({count}). Choose one to sign out:" and the devices, each with its model and system, "Jellyfesh
  {version} · last used {time}" and **Sign Out and Sign In Here**.
* **Make an Account**, the same sheet in its second form (a section change: "Movement"): Account Name with
  "3 to 64 letters, numbers and . _ - @ +, without spaces.", Password with "At least 8 characters.", and a code:
  * this device has one: no field, "Your Jellyfesh Pro code belongs to the account from then on. Its devices go
    on as before.";
  * the server asks for one: **Code**, with the same sentence;
  * anyone may make an account: **Code (Optional)**, "Without a code, Pro turns on when the seller gives it to your
    account.".

  **Make an Account** ("Making the Account…"), and Back to signing in.
* **Your Account**, a sheet: the name and its line; **Devices ({count} of {limit})**, this one first (**This Device**),
  each with **Sign Out**, and **Sign Out All Others**; **Change Password** (Current Password, New Password; "Your password is
  changed."); **Add a Code…** while it has no Pro; **Delete Account…**, which asks with the password.
* **Once signed in** the sheet closes and says "Jellyfesh Pro is on." or "Signed in as {name}. This account has no Pro
  yet.". While no Pro server is known, signing in says "Accounts aren’t set up yet. Enter a code instead."
* **The guides**: the Welcome Guide's Jellyfesh Pro says "Unlock it with an account or a code: Settings › Extensions ›
  Jellyfesh Pro."; its Privacy "No account needed, no analytics, …" and, with a Pro server, "If you sign in to Jellyfesh
  Pro or enter a code, …".

### Welcome Guide (v0.1.1, ADR-0042)

Every app opens **Welcome to Jellyfesh** once, as a sheet over its window at
the first launch after which the core's `Settings::welcome_seen` is still off
(a new data folder, and settings saved before v0.1.1). Closing it any way
(**Continue**, Esc or Back, the sheet's close button, a tap outside) sends
the settings with `welcome_seen` on, which the core then keeps on whatever
copy of the settings an app sends later. **Settings › About › Welcome Guide…**
opens it again and changes nothing. Test runs keep it shut: XCTest on macOS,
`--smoke-test` on Windows (whose smoke test opens and closes it as a step
instead), Jellyfesh Web's `?e2e` unless the address also has `&welcome`, and
the Android screenshot test's fake core, which has seen it. In order:

1. "An elegant, lightweight music player."
2. **Where Jellyfesh Is Installed**, on desktops: "Jellyfesh is installed
   here:" and the app's own path, selectable (the app bundle on macOS, the
   folder Setup chose on Windows, the executable on Linux, or in a Flatpak
   the app's folder on the host from `/.flatpak-info` with "Installed with
   Flatpak."), then "Your library and settings are kept apart from the app,
   so they stay when you remove or move it." Android says instead "Where your
   phone allows it, Android’s settings can move Jellyfesh to an SD card.";
   Jellyfesh Web's part is headed Jellyfesh Web: "Jellyfesh Web runs in this
   browser: nothing is installed, and your library and settings are kept in
   this browser.", with the page's address.
3. **What’s Free**: "Everything but Jellyfesh Pro: your library and sources,
   lyrics, Radio, downloads, the equalizer and every setting."
4. **Jellyfesh Pro**: the Pro sheet's sentence (AI Lyrics, AI Sorting,
   Customize), then from the `Pro` slice: "Pro features are free in this
   preview build." under Pro Preview; otherwise "Unlock it with a code:
   Settings › Extensions › Jellyfesh Pro › Enter Code…" where the build takes
   codes, "Buy it in Settings › Extensions › Jellyfesh Pro." where it sells
   Pro in a store, and in builds sold in no store "App Store and Google Play
   copies of Jellyfesh sell Pro in their store and take no code."
5. **Privacy**: "No account, no analytics, no tracking: your library, settings
   and sign-ins stay on this device." and, from the `Pro` slice's
   `signs_in`, what entering a code sends: "A Pro code is checked against a
   public list on GitHub. The check sends no code and nothing that identifies
   you; without a code, nothing is downloaded. If the code signs devices in,
   Jellyfesh asks you first." while there is no Jellyfesh Pro server (the last
   sentence from v0.1.2), and with one (ADR-0043 §8) "If you
   enter a Jellyfesh Pro code, this device signs in with the Jellyfesh Pro
   server, which keeps its details and your IP address to enforce the code’s
   device limit. Without a code, nothing is downloaded."
6. **Licence Agreement**, **Privacy Policy** and **Terms of Sale** as links
   to the website's `legal/` pages where the build knows the website. They are
   links only, never an agreement to accept, while the texts are drafts.
7. **Continue**.

Each app's view logic decides what it shows (`logic::welcome` on Linux,
`WelcomeModel` on Android, `WelcomeInfo` on macOS, `WelcomeViewModel` on
Windows, `lib/welcome.ts` on the web), with tests; the words are in
docs/translations.md.

### Plugin Guide (v0.1.2, ADR-0048)

**Managing Plugins** opens once as a sheet over the window, while the core's
`Settings::plugin_guide_seen` is off: when the Welcome Guide closes, or, for
people who have seen that one, at the first start after the update. It waits
for the opening animation and for an open sheet. Closing it any way (**Skip**,
**Done**, Esc or Back, the close button, a tap outside) turns the setting on, and
the core keeps it on. **Plugin Guide…** opens it again and changes nothing: a button in
the headings of Settings › Sources and Settings › Extensions, and a row in
Settings › About under Welcome Guide…. Test runs keep it shut, as they do the Welcome
Guide (Jellyfesh Web's `?e2e` unless the address also has `&plugins`).

Each page has an icon in a tinted circle, its title, its text, then the controls,
which are the ones of Settings › Sources and Settings › Extensions and do the same.
At the foot: **Skip** (not on the last page), a dot for each page (for screen readers "Page 2 of
5"), **Back** (from the second page) and **Continue**, the suggested button, which is
**Done** on the last page. ← and → turn the pages; a sign-in opened from the guide comes
back to it.

1. **What Plugins Are**: "Jellyfesh plays the music in your folders. Plugins add the
   rest." Then two lines with icons: "**Sources** play music from your own server or a
   service." and "**Extensions** add features, such as AI Lyrics and
   Customize." Then "A plugin can reach only the addresses it lists, and never
   your files."
2. **Add a Source**: "Choose a service, then sign in. You can add more later in
   Sources." The services of Add a Source; one that is signed in says so.
3. **Unofficial Plugins**: "Some services have no official way in. Unofficial plugins
   connect without their permission, so they are off until you allow them."
   The switch **Allow Unofficial Plugins**, with its warning the first time (Steps
   that ask first). Not in the store builds, which have none.
4. **Turn On, Update and Uninstall**: "Turn a plugin off and its sign-in and settings
   stay. The plugins that come with Jellyfesh update with it." The
   installed plugins, sources first, each with its icon, its name, the Official or
   Community · unofficial badge and Enabled; then "To remove one, choose
   Uninstall… under it in Settings."
5. **Install from a File**: "A plugin is one .jfpkg file. Install only plugins whose
   maker you trust: Jellyfesh doesn’t check unofficial ones." **Install from File…**
   (where the build has it; else the page has only its last line). Then "You
   find all of this in Settings › Sources and Settings › Extensions."

### Opening Animation (v0.1.2, ADR-0047)

At a cold start the app icon draws itself over the window while the app loads
underneath: 1.5 s, by the `opening` tokens, in the palette of the chosen App Icon
(Automatic: Ice in the light appearance, Steel in the dark one) on the window's field.
A click, a tap or a key ends it. It never holds the app up, does not take the focus,
and is not read by screen readers. With Reduce Motion the finished icon fades in and out. Test
runs have none unless they ask for it. The switch is Settings › Appearance ›
Opening Animation.

## Steps that ask first

Remove Folder…, Uninstall…, Delete Playlist… and Clear Queue ask for
confirmation in every app, with these words (Cancel, then the action):

| Step | Title | Message | Action |
|---|---|---|---|
| Remove Folder… | Remove “Name” from the library? | Its songs leave the library and its playlists. The files stay where they are. | Remove Folder |
| Uninstall… | Uninstall Name? | Its settings and sign-in are removed. | Uninstall |
| Delete Playlist… | Delete “Name”? | The songs stay in your library. | Delete Playlist |
| Clear Queue | Clear the Queue? | Playback stops and every song is removed from the queue. | Clear Queue |
| Delete Made Lyrics | Delete These Lyrics? | You can make them again. | Delete |
| Remove Code… | Remove the Code? | Pro features stop until you enter a code or buy Jellyfesh Pro. | Remove Code |
| Delete… (a speech model) | Delete the {Model} Model? | You can download it again. | Delete |
| Remove Download… | Remove the Download of “Name”? | The file is deleted from this device. You can download it again. | Remove Download |
| Remove All Downloads… | Remove All Downloads? | Every downloaded file is deleted from this device. | Remove All |
| Sign Out… (of an account, v0.2.0) | Sign Out of “{name}”? | Pro features stop on this device until you sign in again. Your music stays. | Sign Out |
| Delete Account… (v0.2.0) | Delete the Account “{name}”? | Its name, devices and history are deleted from the Jellyfesh Pro server, and its Pro ends. This can’t be undone. (and the field Password) | Delete Account |
| Allow Unofficial Plugins (turning it on, the first time) | Allow Unofficial Plugins? | Below | I Understand, Allow |

Allow Unofficial Plugins' warning (ADR-0033: ADR-0012's disclosure and
ADR-0029's words on downloads, in one) is a sentence, then a list, in these
words in every app, on its first turn on only (`community_warning`):

> This turns on every unofficial plugin, those that come with Jellyfesh and
> any you install from a file.
> * They may break the terms of the service they connect to.
> * They may stop working at any time.
> * Use them for personal use only.
> * Downloading from them breaks the service's terms. Download only songs
>   your account can already play, and keep them for yourself.
> * Plugins you install from files are not made or checked by Jellyfesh.

Turning on a plugin, or downloading from one, asks nothing more. New
Playlist… asks for the name before it creates anything.

## Keyboard

The same keys on every desktop app and the web (⌘ instead of Ctrl on
macOS): Space Play or Pause · Ctrl+→ / Ctrl+← Next / Previous Song ·
Shift+→ / Shift+← Skip 5 Seconds · Ctrl+↑ / Ctrl+↓ Volume · Ctrl+F Search ·
Ctrl+M Open Mini Player (⌥⌘M on macOS, where ⌘M minimises) · Ctrl+, Settings
· Esc Back (and closes Now Playing). Anything more follows the platform's
own conventions and must not reuse these keys: Show Translations (v0.1.1)
is ⌥⌘T on macOS, Ctrl+T on Linux, Ctrl+Shift+T on Windows and T on the
web; Refresh (ADR-0044) is ⌘R on macOS, Ctrl+R and F5 on Windows, F5 on
Linux and Shift+R on the web.

These are the keys when nobody changed any. With Customize (v0.1.2, Jellyfesh
Pro; ADR-0052) a person records their own for any of the 31 commands, in its group
**Shortcut Keys**. The core has the commands, each platform's keys and the rules
(which keys nobody can have, what happens to a key two commands want), and menus
and Settings › About show the keys in force. How an app reads a key, shows it and
draws the rows, with the words: [`shortcut-keys.md`](shortcut-keys.md). *(core)*

## Allowed differences

* **Web:**
  * Remove Folder… says only "Its songs leave the library.".
  * Shortcut Keys (v0.1.2) has no Downloads, a place the web has not, and a
    browser's own keys (Ctrl+T, Ctrl+W, F5…) cannot be recorded.
  * The Download sheet (ADR-0041 §4) has no Quality (the web saves
    originals). Its Folder is the chosen folder or "Your browser’s
    downloads", with **Change…** (**Choose Folder…** for the browser's
    downloads) and **Use Browser Downloads** where the browser can save
    into a folder, and the browser's note elsewhere; a folder picked there
    is kept only with Use These Settings Next Time or Don't Ask Again. The
    tags' checkboxes are greyed while Add Missing Tags is off; without a
    folder, the preview has the note "Without a folder, only the part after
    the last / names the file."
  * Hearts, playlists and history are kept in the browser.
  * No Output Device: a browser decides where sound goes.
  * No Downloads place. Settings › Downloads has Ask Each Time, Folder,
    File Names, Tags and Lyrics and Cover Files only (no Quality, Network or Space Used: the
    web saves originals one at a time and keeps no list of downloads):
    * Folder: **Choose Folder…** where the browser can save into a folder
      (Chrome and Edge on a computer), then **Change…** and **Use Browser
      Downloads**, and "Jellyfesh asks again for permission to save in
      “{folder}” when you download." while the browser has not kept the
      permission. Elsewhere: "This browser saves each file in its own
      downloads folder, without folders. Chrome and Edge on a computer can
      save into a folder you choose."
    * Without a folder, Download saves the song through the browser, named
      by the template's last part ("Without a folder, only the part after
      the last / names the file."), then offers its lyrics and cover one
      click each: "Save the Lyrics and Cover?" with **Save .lrc File** and
      **Save Cover Image**.
    * The tags' checkboxes are greyed while Add Missing Tags is off:
      "Jellyfesh Web saves original files: they get the checked tags they
      lack when Add Missing Tags is on."
  * The mini player needs Document Picture-in-Picture (Chrome and Edge 116+,
    Firefox 151+, desktops).
    * Elsewhere its button is hidden and Ctrl+M does nothing.
    * Its Settings group has only Layout, Size and Show Lyrics Line: a
      picture-in-picture window has the browser's own shape, always stays on top,
      closes with the page and cannot be moved by it. Its menu has the same three.
    * A page has one picture-in-picture window at a time, so opening the
      mini player closes Desktop Lyrics and the other way round. The mini
      player's lyrics line shows the line being sung.
  * Its library is folders the browser may read, picked again on each visit
    before their songs play, with no Watch Folders. **Open Files…** plays
    files for one visit without adding them.
  * Language is its own setting.
  * AI Sorting has no text model (ADR-0030 §10):
    * Group By Mood shows the plugin's reason ("there is no text model on
      this device") instead of the download, and no groups.
    * Style groups songs by their tags only and guesses nothing.
    * Settings › Extensions › AI Sorting says "The text model isn’t
      available in Jellyfesh Web: grouping by mood and guessing missing
      styles need the Jellyfesh app." where the apps list the model.
  * Radio runs in the page by the core's rules (jf-web) and comes back with
    the queue kept in the browser; the page plays no downloads (it saves
    them out of the browser), so only library songs play offline.
  * Typeface lists the fonts on the device only where the browser has the
    Local Font Access API; elsewhere the presets and common font stacks
    (ADR-0039).
* **Linux:**
  * No App Icon: GNOME takes the icon from the installed files; a note says
    so.
  * On Wayland, Desktop Lyrics and the mini player are normal windows,
    because Wayland lets no app keep its window above the others. The mini
    player's **Keep on Top…**, first in its menu, opens the desktop's window
    menu, where Always on Top may be offered; Settings has no Keep on Top there,
    and a desktop without such a menu has neither. On X11 both stay above other
    windows. Hide at the
    Screen’s Edge is on X11 only: on Wayland an app cannot place its windows.
  * Customize's Rounded typeface is the system's sans: GNOME has no rounded
    face.
  * Fluid redraws from the window's frame clock, at most about 30 times a
    second (GTK has no compositor-driven animation); the glass styles' blur
    and saturation need live glass (GTK 4.22 and later), else they change
    the tint alone (ADR-0039).
* **Android:**
  * No shortcut keys: Customize has no Shortcut Keys group there.
  * It asks for access to music and offers "Find Music on This Phone" before
    folders.
  * The Download sheet's Folder is Music/Jellyfesh without Change…, as in
    Settings › Downloads (the core writes there by path, ADR-0025 §2).
  * Now Playing's Show Translations and Vinyl sit in one glass capsule
    before the panes' buttons, and have no key.
  * It asks for **Local Network** access before connecting to a server on
    the home network (Android 17).
  * No Desktop Lyrics: the lyrics bar above the capsule shows the line being
    sung.
  * The mini player is picture-in-picture, off until turned on. Its Layout is
    Card or Cover (the system allows no window as wide as the Bar); its shape,
    its size and hiding at the screen's edge are the system's.
  * Phones have no Navigation setting: they keep their tabs.
  * Its Rounded typeface is the system's: Android has no rounded system
    face.
  * The glass styles change tint and blur, with no saturation step
    (ADR-0039).
  * The Google Play build sells Pro through Google Play Billing only and has
    no **Install from File…**, **Allow Unofficial Plugins**, **Enter Code…**
    or **Check for Updates**.
* **macOS:** the menu bar's Jellyfesh menu also holds About Jellyfesh and
  Settings…, which open those Settings pages. The glass styles step the
  system materials thicker or thinner, which bring their own blur and
  saturation (ADR-0039).
* **Windows:** in-app acrylic has the system's blur and saturation, so the
  glass styles change its tint and opacity (ADR-0039).
* Plugin settings apply as each field is committed on macOS and Linux, and
  with **Save** on Windows, Android and the web.
* **Store builds** (App Store, Microsoft Store, Google Play): no **Install
  from File…**, no **Allow Unofficial Plugins** (the core's
  `can_install_plugins` is false) and no unofficial plugin inside; App Store
  and Google Play builds have no **Enter Code…** (Pro through the store
  only). Store builds have no
  Check for Updates (the store updates them). ADR-0021 §4.
* **On-device AI Lyrics:** not in Jellyfesh Web and not on Windows on Arm
  (whisper.cpp does not build there with MSVC); both offer the online mode.
