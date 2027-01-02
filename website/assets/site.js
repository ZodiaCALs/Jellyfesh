// Jellyfesh website: language switching and the download list.
// No cookies, no analytics, no third-party code. The chosen language is kept
// in localStorage when the browser allows it.

const STRINGS = {
  en: {
    "nav.home": "Home", "nav.download": "Download", "nav.privacy": "Privacy",
    "hero.title": "An elegant, very light music player",
    "hero.sub": "Your music, local and online, with lyrics that follow every word. For macOS, Windows, Linux, Android and the web.",
    "hero.download": "Download", "hero.notes": "What’s new",
    "hero.web": "Open Jellyfesh Web", "hero.downloadFor": "Download for {os}", "hero.sample": "Jellyfesh Web with sample music.",
    "hero.film": "Watch the film",
    "film.eyebrow": "The film", "film.title": "v0.1.1 Refrain in three minutes", "film.caption": "Simulated screens with sample content, made for v{version}. Some features vary by platform and device.", "film.play": "Play the film", "film.download": "Download the film (MP4, {size})",
    "films.title": "Films", "films.lead": "Every Jellyfesh film, newest first. Each one shows the version it was made for, so the earlier ones differ from Jellyfesh today.", "films.earlier": "Earlier films", "films.all": "All films", "films.v011.d": "Crisp lyrics and a turning record, any font on your device, six kinds of glass, Radio that reaches further, the Download sheet, AI Lyrics, AI Sorting and much more, in one film.", "films.v010.d": "Radio, signing in from your phone, downloads your way, AI Lyrics, Customize, AI Sorting and Jellyfesh Pro, in one film.", "films.v007.d": "AI Lyrics, the lyrics bar, Desktop Lyrics, Customize, Discover, Get Info and comments, in seventy seconds.", "films.v007.note": "It says Jellyfesh Pro is free, as it was during the beta. Since v0.1.0, a code unlocks Pro.",
    "features.title": "Made to be listened to",
    "features.lead": "One small Rust core does the work; each system gets a native app on top.",
    "f1.t": "Every word, on time", "f1.d": "Word-by-word lyrics with translation and romanization, drawn in step with what you hear.",
    "f2.t": "Albums as one piece", "f2.d": "Gapless playback, crossfade, ReplayGain, a 10-band equaliser and a limiter that only steps in when needed.",
    "f3.t": "Your servers, sandboxed", "f3.d": "Online sources are plugins in a strict sandbox. Subsonic, Navidrome and Jellyfin come first.",
    "f4.t": "Light and quick", "f4.d": "Native apps over one Rust core. Long lists read from indexes, covers are made without holding anything up, and a source’s Discover page shows what it showed last at once, then refreshes. When nothing moves on screen, nothing is drawn.",
    "f5.t": "Colour from the cover", "f5.d": "The theme follows the artwork, and text stays readable on every pixel.",
    "f6.t": "Private by design", "f6.d": "No account needed and no tracking. Your library stays on your device.",
    "shots.title": "A first look", "shots.lead": "Jellyfesh on Linux and Jellyfesh Web, playing invented sample music.",
    "footer.rights": "© 2026 Jellyfesh. All rights reserved.", "footer.notices": "Third-party notices", "footer.legal": "Legal", "footer.source": "Source",
    "dl.title": "Download Jellyfesh",
    "dl.lead": "Version {version}: the downloads for each system. The note under each says how to install them.",
    "dl.forYou": "For this device", "dl.soon": "Coming soon",
    "dl.soonNote": "Not in this release yet.",
    "dl.verify": "Check a download with sha256sum (Linux), shasum -a 256 (macOS) or Get-FileHash (Windows) against the SHA-256 shown.",
    "dl.community": "Community plugins", "dl.community.req": "The unofficial NetEase Cloud Music and QQ Music plugins, for the apps above",
    "dl.community.note": "The apps here already include them, off until you turn on Allow Unofficial Plugins. To install one again, unzip, read the README, then use Settings → Sources → Install from File…",
    "dl.web": "Web", "dl.web.req": "In your browser: a current Chrome, Edge, Firefox or Safari · for your Subsonic, Navidrome or Jellyfin server",
    "dl.web.note": "Nothing to install; add it to your home screen or dock if you like. The zip is the same app, to host next to your own server.",
    "dl.unavailable": "The download list could not be loaded. Open this page from the website, not from a file.",
    "os.macos": "macOS", "os.macos.req": "macOS 14.2 or later · Apple silicon and Intel",
    "os.macos.note": "Open the disk image and drag Jellyfesh to Applications, or any folder you like; or open the installer package, which asks where it goes. If macOS says it can’t check the app, allow it in System Settings → Privacy & Security.",
    "os.windows": "Windows", "os.windows.req": "Windows 10 (1809) or later · x64 and Arm64",
    "os.windows.note": "Run Setup: it installs Jellyfesh for you without administrator rights, or for all users, in the folder you choose. If SmartScreen appears, choose More info, then Run anyway.",
    "os.linux": "Linux", "os.linux.req": "Flatpak on any distribution, or the tarball with GTK 4.14 and libadwaita 1.5 · x86_64",
    "os.linux.note": "Flatpak: flatpak install --user and the file’s name; the GNOME runtime comes from Flathub. Tarball: unpack it and run ./install.sh, which asks where to install.",
    "os.android": "Android", "os.android.req": "Android 8.0 or later",
    "os.android.note": "Allow installing apps from this source when Android asks. If an unofficial build of Jellyfesh is installed, uninstall it first: Android can’t install over it.",
    "os.android.unofficial": "An unofficial build, signed with a temporary key instead of Jellyfesh’s own. A later version can’t install over it: uninstall this one first, which removes its settings and sign-ins. Allow installing apps from this source when Android asks.", "dl.unofficial": "Unofficial build",
    "privacy.title": "Privacy",
    "privacy.p1": "Jellyfesh needs no account, and has no analytics and no tracking. It sends nothing about your library anywhere, and nothing about you unless you use a Jellyfesh Pro code or account with the Jellyfesh Pro server (below).",
    "privacy.p2": "Your library, playlists, settings and play history are stored on your device.",
    "privacy.p3": "Online sources are plugins you choose to install. A plugin contacts only the servers its manifest lists, such as your own Subsonic or Jellyfin server, and only for what you ask it to do. Sign-in tokens are kept in your system’s keychain; passwords are never stored.",
    "privacy.p4": "Unofficial plugins are off by default. Before you allow them, Jellyfesh explains once that they are unofficial and may break the terms of the services they connect to.",
    "privacy.p5": "This website uses no cookies, no analytics and no third-party scripts or fonts.",
    "privacy.p6": "AI Lyrics makes lyrics on your device by default, and nothing leaves it. Its speech models are downloaded from Hugging Face only when you ask. In its online mode, a song’s audio goes to the provider you choose (such as OpenAI or Groq), with your own key, and only after you agree; that provider’s terms and privacy policy apply.",
    "privacy.p7": "Jellyfesh downloaded from this website checks GitHub once a day for a newer version while Check for Updates Automatically is on. Store versions are updated by their store, and purchases there are handled by Apple, Microsoft or Google.",
    "privacy.p8": "Your sources’ likes and playlists come from your own accounts and are kept on your device so they show offline; they are deleted when you sign out of that source or uninstall it. Downloads are saved as files in the folder you choose and stay on your device. Jellyfesh checks whether your connection is metered only to choose a streaming quality and to pause downloads, and tells no one.",
    "privacy.p9": "AI Sorting groups your playlists by language, singer, style and mood entirely on your device; nothing about your songs, their lyrics or the groups leaves it. Its text model is downloaded once, only when you ask, from Jellyfesh’s release on GitHub, and its checksum is verified before it is used. The groups it remembers stay on your device, and Clear Sorting Results deletes them.",
    "privacy.p10": "If you enter a Jellyfesh Pro code, Jellyfesh downloads the public list of valid codes from GitHub to check it: when you enter it, and each time the app opens while launch checks are on. The download sends no code and nothing that identifies you; the check happens on your device. Without a code, Jellyfesh never downloads the list. From v0.1.2, once the seller has set up the Jellyfesh Pro server, a code signs your device in with it, so that each code stays within its device limit. Jellyfesh says so before you enter a code; if you entered yours earlier, it asks you first and sends nothing until you agree. It then sends a fingerprint of the code (never the code), a random ID for the installation, the device’s system and model, and the Jellyfesh version, and the server sees your IP address and approximate location. The server is the seller’s own, on Cloudflare or on their own computer. It keeps a device’s details until 90 days after its last check, IP addresses and locations for 30 days, and how often each code is used each day for 90 days; Remove Code signs the device out. Settings › Extensions › Jellyfesh Pro says whether this device is signed in.",
    "privacy.p11": "From v0.2.0, once the seller has set up the Jellyfesh Pro server, you can sign in to a Jellyfesh Pro account with a name and a password instead of entering a code. Nothing is sent until you do. Your password never leaves your device: Jellyfesh makes a key from it and sends that, with the name you chose, when you sign in; from then on it shows the server a random secret made for this device. The server keeps the account’s name, whether it has Pro, and its devices as described above. In Settings › Extensions › Jellyfesh Pro you can see the account’s devices, sign any of them out, and delete the account with everything the server keeps about it.",
    "alt.hero": "Jellyfesh Web’s Now Playing, dark, with the lyrics following the song", "alt.heroPhone": "Lyrics on a phone, each line with its translation",
    // New in v0.2.0 (index.html, #new), with the controls of the lyrics that sing there.
    "new.eyebrow": "New in v0.2.0 Movement", "new.title": "Everything moves.\nEvery word sings.", "new.notes": "Everything new: the release notes",
    "sing.pause": "Pause", "sing.play": "Play", "sing.anim": "Animations", "sing.lively": "Lively", "sing.calm": "Calm", "sing.off": "Off", "sing.size": "Lyrics Size", "sing.colour": "Colour", "sing.white": "White", "sing.red": "Red", "sing.yellow": "Yellow", "sing.cyan": "Cyan", "sing.violet": "Violet",
    "new.move.t": "Everything moves", "new.move.d": "Covers grow into their pages, the mark glides to your choice, and rows make room. Lively, Calm or Off.", "ly.look.t": "Lyrics Look", "new.look.d": "The button Aa on the lyrics page: any font and any size, and with Pro their weight and colour.",
    "new.lang.t": "Your language", "new.lang.d": "English, 简体中文, 繁體中文 or 日本語, chosen in Settings, whatever your system’s is.", "new.acc.t": "Sign in to Pro", "new.acc.d": "A name and a password instead of a code. The password never leaves your device.",
    "new.net.t": "Wherever you are", "new.net.d": "Sources go through your proxy or VPN, as your browser does, and Jellyfesh says what is in the way.", "new.models.t": "Ten speech models", "new.models.d": "For AI Lyrics on your device, from small and quick to the most accurate, each with what it needs.",
    "new.win.t": "Tidy on Windows", "new.win.d": "The window’s corners match the panels in it, and its folder holds one program and four folders.", "new.fast.t": "Long lists, faster", "new.fast.d": "Only the rows you see are drawn, and the next song starts at once, in a library of 50,000 too.",
    "ly.word.t": "Word by Word", "ly.word.d": "Each word fills as it is sung and rises a little, and a long note swells letter by letter. Each of them has a switch. For lyrics with times for their lines only, Estimate the Words spreads the words by their syllables; it may not match the singing.", "ly.look.d": "The button Aa opens a menu over the lyrics, which follow as you choose: a size from 60 % to 200 %, the app’s font or any other on your device and, with Jellyfesh Pro, the weight and the colour of the words.",
    "des.anim.d": "A page comes from where you clicked, a panel slides to the side you chose, and a sheet grows out of its button. Nothing waits for it: a new page takes clicks from its first frame. In Settings › Appearance, Lively is springy, Calm is soft and short, and Off changes everything at once. When motion is reduced there are only short fades.",
    "pro.acc.t": "Or sign in", "pro.acc.d": "Sign In…, in the same place, takes an account’s name and password. With a code, you make the account yourself: it then holds the code, lists the devices that are signed in and signs any of them out.", "pro.acc.fine": "From v0.2.0, once the seller has set up the Jellyfesh Pro server. Your password never leaves your device: a key made from it does. Nothing else in Jellyfesh needs an account.",
    "ly.look.cap": "Lyrics Look in Jellyfesh Web, with sample music.", "alt.look": "Now Playing with Lyrics Look open beside the lyrics: size, font, weight, colour and the switches for the words", "pro.acc.cap": "Your Account in Jellyfesh Web. The name and the devices are invented.", "alt.account": "Your Account: the name, until when Pro works, and the devices that are signed in, each with Sign Out",
    "new.again": "Play the opening again",
    "ly.eyebrow": "Lyrics", "ly.sample": "Sample lyrics from an invented song.", "ly.lead": "The line being sung fills in word by word, within about 10 ms of what you hear, with its translation and romanization when the lyrics have them.", "ly.formats.t": "From the lyrics you have", "ly.formats.d": "Word-timed or line by line: LRC, enhanced LRC, TTML and WebVTT, from your files and from sources that have lyrics.", "ly.bar.t": "The lyrics bar", "ly.bar.d": "The line being sung, with its translation, in the player bar on every page.", "ly.desk.t": "Desktop Lyrics", "ly.desk.d": "A floating window above your other apps, with the current and next line. Lock it, and clicks pass through. On macOS, Windows, Linux (X11) and in Chromium browsers.", "ly.ai.t": "AI Lyrics", "ly.ai.d": "Synced lyrics for songs that have none, and timing for plain lyrics: on your device with an open Whisper model, or online with your own OpenAI, Groq or self-hosted key, only after you agree to send the song. Made lyrics are always labelled.", "ly.ai.web": "Jellyfesh Web makes lyrics online only.",
    "alt.bar": "The player bar, with the line being sung, its translation, the heart and the Lossless badge",
    "pro.badge": "Pro",
    "tour.eyebrow": "Library", "tour.title": "Your music and your services, together", "tour.lead": "Your own folders, your servers and the services you use, side by side in one library.", "tour.lib.t": "Your music, beautifully", "tour.lib.d": "Albums, artists, songs, playlists, favourites and play history from your own folders, which stay up to date by themselves. Search is fast, even for short Chinese and Japanese queries.", "tour.src.t": "Servers and services in one place", "tour.src.d": "Jellyfin, Navidrome and other Subsonic servers, and QQ Music, Spotify and NetEase Cloud Music through official plugins, in beta. Every source is a plugin in a strict sandbox. Managing Plugins, a short guide at the first start, shows how to add them and turn them on and off. Sources go through your system’s proxy or one you enter, and when a service is busy, a long list waits and goes on by itself.", "tour.disc.t": "Discover, in every source", "tour.disc.d": "Each source opens on its own Discover page: daily picks, charts, new and recent albums and your playlists, whatever the service offers. Your library’s Discover page is Home.", "tour.search.t": "Search by source", "tour.search.d": "One search asks your library and every source you have set up: All, Library and a tab for each source, with Songs, Albums, Artists and Playlists and Show More. Your sources answer side by side, each source’s songs show as soon as they come, and a slow source never holds back the others. Services whose terms forbid mixing results keep a tab of their own.", "tour.likes.t": "Likes and playlists from your sources", "tour.likes.d": "Favourites shows each signed-in source’s liked songs, albums and artists; Albums and Artists add its liked albums and followed artists after your own, and Playlists its playlists. All are kept on your device to view offline, and Save as Playlist… makes a Jellyfesh copy.",
    "tour.acc.t": "Several accounts per source", "tour.acc.d": "Keep more than one account on a source and switch between them from Accounts, beside Browse on its page, or in Settings › Sources. Each account keeps its own likes, playlists and sign-in. The page ends with what the source gives Jellyfesh.",
    "alt.home": "Home: recently added albums and recently played songs", "alt.guide": "Managing Plugins, the plugin guide, at Add a Source: Jellyfin, Navidrome and Subsonic, with Skip, Back and Continue", "alt.discover": "A server’s Discover page: Recently Added and Most Played", "alt.search": "Search results from one source, in its own tab", "alt.favs": "Favourites, with Play, Shuffle and Radio, and a server’s liked songs under your own",
    "alt.accounts": "A server’s page with its Accounts menu open: two accounts, Add Account… and Sign Out",
    "for.eyebrow": "For You", "for.title": "Picked for you", "for.lead": "Radio’s card comes first. Then each signed-in source that recommends music, such as QQ Music and NetEase Cloud Music, gets a shelf of its picks under its own name, and Because You Played shelves bring more by the artists you played lately, from your library and the songs’ sources. On a phone, For You is a section of Home.", "for.cap": "For You in Jellyfesh Web, on a computer and on a phone’s Home, with sample music.", "alt.forYou": "For You: the Radio card with Start Radio, then Because You Played shelves of two artists, with their albums and songs",
    "pl.eyebrow": "Playlists", "pl.title": "Your playlists, from anywhere", "pl.lead": "Import Playlist… reads CSV files, other services’ exports included, and finds each song by its link, its ISRC, its title and artist, or a search of your sources. It lists the songs it couldn’t find.", "pl.export.t": "Export Playlist…", "pl.export.d": "Writes a playlist as CSV, every song in order, with the source and link of those from your sources.", "pl.csv.cap": "A CSV playlist imported in Jellyfesh Web, with sample music.", "alt.csv": "The import of a CSV playlist: 6 of 8 songs found, and the two not found", "pl.ai.t": "AI Sorting", "pl.ai.d": "Groups a playlist by language, singer, style or mood, then sorts it group by group or makes a playlist for each group. It all happens on your device; its text model is downloaded once, when you ask, and checked.", "pl.ai.web": "Jellyfesh Web groups by language, singer and tagged style; grouping by mood and guessing styles need the apps.", "pl.ai.cap": "A playlist grouped by language in Jellyfesh Web, with sample music.", "alt.sort": "A playlist’s Sort sheet, grouped by Language: English, Japanese, Korean, Chinese and Unknown Language",
    "snd.eyebrow": "Sound", "snd.title": "See the quality. Choose it.", "snd.lead": "A badge in the player bar shows the quality of what’s playing: Hi-Res Lossless, Lossless, High or Standard. Its menu shows the format and offers Auto, then the levels the source has: Master and Hi-Res where it offers them, Lossless, High, Normal and Low. Auto plays lossless, or High on a metered connection.", "snd.info.t": "Get Info", "snd.info.d": "About This Song, then Audio: the quality, the format being decoded, the bitrate, size and ReplayGain, for your files and your sources’ songs alike.", "snd.mini.t": "The mini player", "snd.mini.d": "The cover, the controls and the line being sung, in a small window above your other windows: a Card, a Cover or a Bar, Rounded, Square or a Capsule, in three sizes or any you drag it to. Ctrl+M opens it (⌥⌘M on a Mac).", "snd.edge.t": "Hide at the Screen’s Edge", "snd.edge.d": "Dragged to an edge, the mini player slides out of sight until you point at its tab.", "snd.mini.fine": "On Android it is picture-in-picture, as a Card or a Cover; in Jellyfesh Web, a picture-in-picture window in Chrome, Edge and Firefox on a computer. On Linux, hiding needs X11.", "snd.mini.cap": "The Card, the Cover and the Bar in Jellyfesh Web, with sample music.",
    "alt.quality": "The Streaming Quality menu, open from the player bar: Auto, Lossless, High, Normal and Low", "alt.miniCard": "The mini player as a Card: the cover, the title, the artist, the line being sung and the buttons", "alt.miniCover": "The mini player as a Cover, with the title and the buttons over it", "alt.miniBar": "The mini player as a Bar, one thin row",
    "snd.bar.t": "The player bar", "snd.bar.d": "It keeps the heart beside the song, and the artist and album under the title open their pages. Short of room, it folds the volume and the mini player button away before the title gives up any.",
    "off.eyebrow": "Offline", "off.title": "Take your server with you", "off.lead": "Download songs, albums and playlists from your own Jellyfin or Navidrome server, when it allows downloads, and play them offline.", "off.queue.t": "Downloads that keep going", "off.queue.d": "They resume where they stopped, retry after network errors, wait while you’re offline and can pause on metered connections. A downloaded song plays its file and carries the Downloaded mark.", "off.note": "Spotify and the official QQ Music and NetEase Cloud Music plugins offer no downloads.",
    "off.cap": "Download in a song’s menu in Jellyfesh Web, with sample music.", "alt.download": "A song’s More menu on a server’s album: Play Next, Play Last, Add to Playlist…, Add to Favourites, Download, Go to Album, Go to Artist and Get Info", "off.community.t": "From community plugins too", "off.community.d": "The unofficial QQ Music and NetEase Cloud Music plugins can download songs your account can already play, once you allow unofficial plugins after their one warning. Previews and protected files are refused, and nothing is ever decrypted.",
    "des.eyebrow": "Design", "des.lead": "An aurora at the artwork’s hue fills the room, with glass where it helps and large lyrics on the Now Playing stage. Light and dark, with Reduce Motion and Transparency honoured everywhere.", "des.art": "Artwork backdrop, light", "des.misty": "Misty backdrop, dark",
    "alt.art": "Now Playing with the Artwork backdrop, in light", "alt.misty": "Now Playing with the Misty backdrop, in dark",
    "des.blur.t": "Blurred Cover", "des.blur.d": "A third Now Playing backdrop: the cover itself fills the window, blurred and toned so the words stay readable on any cover. It is drawn once per song, never frame by frame.", "des.layout.cap": "The Top Bar over a Compact Home in Jellyfesh Web, with sample music.", "des.layout.t": "Your layout", "des.layout.d": "In Settings › Appearance, the places go in the Sidebar, in a Top Bar with the search field, or in a narrow Icon Rail, and Home shows Shelves of covers or Compact rows. Try a layout on the whole app, then keep it or undo it.", "alt.layout": "Home under the Top Bar: the places and the search field in one bar, and small rows in columns", "des.panel.t": "Panel Material", "des.panel.d": "Menus and popovers open on a solid surface, so nothing behind them shows through. Choose Frosted in Settings › Appearance, and the page shows faintly through them.", "des.open.t": "Opening Animation", "des.open.d": "The app icon draws itself in a second and a half, in the colours of the icon you chose, while Jellyfesh loads underneath. A click or a key ends it. When motion is reduced it only fades, and Settings › Appearance turns it off.",
    "des.cz.t": "Customize", "des.cz.d": "Corners, glass, aurora, typeface, text size and density; the order of the sidebar and Home; three Now Playing layouts and three player bar styles. Every change shows as you make it.",
    "pro.t": "Jellyfesh Pro",
    "ev.eyebrow": "Everywhere", "ev.title": "One Jellyfesh, five apps", "ev.lead": "The same places, words and layout on macOS, Windows, Linux, Android and the web, each drawn natively over one small Rust core, with the system’s own menus, media keys and accessibility.", "ev.rows.t": "Play, the heart and More on every row", "ev.rows.d": "Every song row has a play button, the heart and More, and a right-click or long press opens its menu. Add to Playlist… takes a source’s whole album or playlist too, and songs in the queue open in their service.", "ev.comments.t": "Comments", "ev.comments.d": "Sources that have comments get a Comments pane in Now Playing, popular ones first. Today that is the community NetEase Cloud Music plugin.", "ev.lang.t": "Four languages", "ev.lang.d": "English, Simplified Chinese, Traditional Chinese and Japanese, in every app. Settings › Appearance › Language has yours, whatever your system’s is.",
    "alt.album": "An album, with the heart on every row and a play button on the row under the pointer", "alt.homePhone": "Home on a phone: For You after the library’s size, with the Radio card first, and the tabs at the bottom",
    "alt.albumPhone": "The same album on a phone, with the tabs at the bottom",
    "pv.eyebrow": "Privacy", "pv.lead": "No account needed, no analytics and no tracking. Your library, playlists and history stay on your device.", "pv.sandbox.d": "Every online source is a WebAssembly plugin that can reach only the servers its manifest names, within strict CPU, memory and time limits.", "pv.keys.t": "Sign-ins in your keychain", "pv.keys.d": "Sign-in tokens are kept in your system’s keychain; passwords are never stored.", "pv.community.t": "Unofficial plugins stay off", "pv.community.d": "Unofficial plugins come with the apps and stay off until you turn on Allow Unofficial Plugins, after one warning that says what they are.", "pv.more": "Read the privacy notes",
    "get.title": "Get Jellyfesh", "get.lead": "Free for macOS, Windows, Linux and Android, and in your browser.", "get.version": "Version {version}", "get.all": "All downloads, install notes and checksums",
    "fx.note": "Screens show Jellyfesh Web with sample music from test servers. Some features vary by platform and device.",
    "radio.eyebrow": "Radio", "radio.title": "Songs like the ones you love", "radio.lead": "Radio starts from a song you’ve liked, in your library or in one of your sources, and keeps finding songs like it. Your library gives songs by the same artists and in the same genres; Jellyfin, Navidrome and other Subsonic servers, and NetEase Cloud Music’s official plugin (in beta), suggest their own. A liked song comes back now and then, never one you just heard. Radio is free.", "radio.cap": "Radio in Jellyfesh Web: the queue playing from Radio, and Radio on a phone’s Favourites, with sample music.", "radio.start.t": "Start from your likes", "radio.start.d": "Radio on Favourites, or the Radio card at the top of For You, starts from one of your liked songs.", "radio.on.t": "Playing from Radio", "radio.on.d": "The player bar and the queue say so, with Stop Radio. Playing something else ends it too.", "radio.offline.t": "Offline too", "radio.offline.d": "Offline, Radio keeps to the songs on your device, and a source that fails rests for a while.", "radio.mix.t": "Spotify stays out", "radio.mix.d": "Radio mixes only sources whose terms let their songs share a queue and that play in Jellyfesh, so Spotify stays out.",
    "alt.radioQueue": "Now Playing’s queue: Playing from Radio and Stop Radio over the songs Radio found", "alt.favsPhone": "Favourites on a phone, with Play, Shuffle and Radio over the liked songs", "alt.names": "Settings › Downloads: File Names, with its parts in order, the buttons that add a part and the preview", "alt.qr": "Sign In to Jellyfin: the Quick Connect code, a QR code under it and Waiting for approval…", "alt.unofficial": "Settings › Sources: Allow Unofficial Plugins? and its warning, over the unofficial plugins, turned off", "alt.keys": "Customize’s Shortcut Keys: a row for each command, from Play or Pause to Add to Favourites, with its key",
    "off.names.t": "Names, part by part", "off.names.d": "File Names is a picker: each file’s name as parts in order, such as Album Artist, Album, Track Number and Title, with a / for a folder. Add a part with a button, move or remove one from its menu, and the preview shows the name, and anything wrong with it, before it’s saved. Edit as Text takes a typed template too.", "off.names.cap": "File Names in Jellyfesh Web’s Settings › Downloads, with sample data.", "off.tags.t": "Tags, lyrics and cover", "off.tags.d": "Choose the tags written, from title and artist to genre, cover and lyrics, and save the synced lyrics and the album’s cover as files beside each song. Original files stay byte for byte unless Add Missing Tags is on.", "off.web.t": "In your browser too", "off.web.d": "Jellyfesh Web has Settings › Downloads too. In Chrome and Edge on a computer, Choose Folder… saves songs in a folder you pick, in the folders their names make, with their lyrics and cover beside them; other browsers save each song in their downloads.",
    "si.eyebrow": "Signing in", "si.title": "Sign in from your phone", "si.lead": "Sign In with QR Code shows Jellyfin’s Quick Connect code and, beside it, a QR code of your server’s Quick Connect page with the code filled in. Scan it, sign in to your server on your phone, then approve.", "si.fine": "Your phone must reach the server at the same address as this device, so a server you reach as localhost gets no QR code. The code still works in any Jellyfin app.", "si.key.t": "API keys for Navidrome", "si.key.d": "Enter API Key signs in to Navidrome, and other servers that offer OpenSubsonic API keys, without your password, and says in words why a key was refused.", "si.cap": "Sign In with QR Code in Jellyfesh Web, with a sample server.", "si.unofficial.t": "Unofficial plugins, behind one switch", "si.unofficial.d": "The unofficial NetEase Cloud Music and QQ Music plugins come with the apps and with Jellyfesh Web, installed and off. Allow Unofficial Plugins, in Settings › Sources, shows one warning that says what they are, then turns them all on. Off stops them all and keeps their accounts.", "si.unofficial.cap": "Allow Unofficial Plugins and its one warning in Jellyfesh Web, with sample data.",
    "pro.title": "What Pro adds", "pro.lead": "Jellyfesh is free, with your library, your sources, Radio, downloads and everything else. Jellyfesh Pro adds AI Lyrics, AI Sorting, Customize, and the weight and colour of the lyrics, and lets the mini player hide at the screen’s edge.", "pro.code.t": "Enter a code", "pro.code.d": "Enter your code with Enter Code…, in Settings › Extensions › Jellyfesh Pro or in the sheet any Pro feature opens while Pro is off. Settings then shows whether Pro is on and when the code was last checked.", "pro.code.fine": "Jellyfesh checks the code against a public list on GitHub; the check sends no code and nothing that identifies you. From v0.1.1, once the seller sets up the Jellyfesh Pro server, entering a code signs your device in with it to keep each code within its device limit; Privacy says what it receives. A code you entered earlier signs a device in only after Jellyfesh has asked you.", "pro.keys.cap": "Shortcut Keys in Customize, in Jellyfesh Web, with sample music.", "pro.ly.d": "Synced lyrics for songs that have none, and timing for plain lyrics, on your device or with your own key.", "pro.sort.d": "A playlist grouped by language, singer, style or mood, then sorted group by group or made into a playlist for each group.", "pro.cz.d": "Corners, glass and its styles, aurora, any font on your device, layout, the Fluid backdrop and Vinyl, the way you like them, and your own shortcut keys, from Play or Pause to each place in the sidebar.",
    "pv.radio.t": "Radio stays on your device", "pv.radio.d": "Radio picks its songs on your device, from your liked songs, and asks only your own sources for more.",
    "dl.guide": "Where each download installs, how to choose another place, and how to uninstall: the installation guide",
    "file.dmg": "Jellyfesh {version} for macOS (.dmg)", "file.pkg": "Jellyfesh {version} installer for macOS (.pkg)", "file.setup": "Jellyfesh {version} Setup for Windows (.exe)", "file.flatpak": "Jellyfesh {version} for Linux (Flatpak)", "file.tarball": "Jellyfesh {version} for Linux (.tar.gz)", "file.apk": "Jellyfesh {version} for Android (.apk)", "file.apkUnofficial": "Jellyfesh {version} for Android, unofficial build (.apk)", "file.web": "Jellyfesh Web {version} to host yourself (.zip)", "file.community": "Community plugins {version} (.zip)",
    "install.title": "Installing Jellyfesh",
    "install.lead": "How to install Jellyfesh on each system, where it goes and how to choose another place, and how to remove it. Your settings and library are always kept apart from the app.",
    "install.macos.req": "macOS 14.2 or later, on a Mac with Apple silicon or an Intel processor.", "install.macos.dmg": "The disk image (.dmg): open it and drag Jellyfesh to Applications, or to any folder you like. The Applications folder in your home folder (~/Applications) keeps it for you only.", "install.macos.pkg": "The installer package (.pkg): open it and follow its steps, which show this guide. On Destination Select (or Installation Type › Change Install Location…) choose Install for me only (~/Applications) or Install for all users of this computer (/Applications, with an administrator’s password). For another folder, use the disk image.", "install.macos.first": "If macOS says it can’t check the app, choose Open Anyway in System Settings › Privacy & Security. The release notes say when a download is not yet signed and notarized by Apple.", "install.macos.remove": "To uninstall, drag Jellyfesh to the Trash. Your settings and library stay in ~/Library/Application Support/Jellyfesh; delete that folder too to remove them.",
    "install.windows.req": "Windows 10 version 1809 or later, on an x64 or Arm64 PC.", "install.windows.setup": "Run Jellyfesh Setup. It asks whether to install for you only (in %LOCALAPPDATA%\\Programs\\Jellyfesh, without administrator rights) or for all users (in C:\\Program Files\\Jellyfesh, with an administrator’s permission), shows this guide, then lets you choose the folder. The Ready to Install page shows it before anything is copied.", "install.windows.folder": "Choose a new or empty folder: an update replaces everything in Jellyfesh’s folder, so Setup refuses a folder that holds other files. An update installs where Jellyfesh already is; to move it, uninstall it first.", "install.windows.smartscreen": "If SmartScreen appears for a Setup that is not signed yet, choose More info, then Run anyway. For scripts, Setup takes /VERYSILENT, /CURRENTUSER or /ALLUSERS, and /DIR= with a folder.", "install.windows.remove": "To uninstall: Settings › Apps › Installed apps › Jellyfesh › Uninstall. Your settings and library stay in %APPDATA%\\Jellyfesh and %LOCALAPPDATA%\\Jellyfesh.",
    "install.linux.flatpak": "The Flatpak (.flatpak): install it with the first command below; the GNOME runtime comes from Flathub, and Flatpak keeps the app in its own folders. The second command uninstalls it; its settings and library stay in ~/.var/app/org.jellyfesh.Jellyfesh unless you add --delete-data.", "install.linux.tarball": "The tarball (.tar.gz): unpack it and run install.sh. It shows the guide and asks where to install: ~/.local for you only (the default), /usr/local for everyone (with sudo), or another folder. It adds Jellyfesh to the applications menu with its icon and writes an uninstall script; running it again updates Jellyfesh in place.", "install.linux.needs": "The tarball needs GTK 4.14 and libadwaita 1.5 or later and ALSA: Ubuntu 24.04, Debian 13, Fedora 40 or later. Its README names the packages and the glibc it needs.", "install.linux.remove": "To uninstall it, run the uninstall script install.sh names: <prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh. Your settings and library stay in ~/.local/share/jellyfesh and ~/.cache/jellyfesh.",
    "install.android.apk": "Open the APK on your phone and allow installing apps from this source when Android asks. It needs Android 8.0 or later.", "install.android.sd": "Android decides where it installs Jellyfesh. On phones with an SD card that allow it, Android’s settings (Apps › Jellyfesh › Storage) can move it there; while the card is out, Jellyfesh can’t run.", "install.android.unofficial": "An APK marked unofficial is signed with a temporary key made for that release, not Jellyfesh’s own Android key, so a later version can’t install over it: uninstall it first, which removes Jellyfesh’s settings and sign-ins on the phone.", "install.android.remove": "To uninstall: Android’s settings › Apps › Jellyfesh › Uninstall. Android removes its settings and library with it.",
    "install.web.text": "Nothing to install: open Jellyfesh Web on this website, and add it to your home screen or dock if you like. Your library, settings and sign-ins are kept in that browser; clearing the site’s data removes them. The Web zip is the same app, to unzip onto any web server at any path.",
    "install.pro.h": "What’s free, and Jellyfesh Pro", "install.pro.free": "Everything but Jellyfesh Pro is free: your library and sources, lyrics, Radio, downloads, the equalizer and every setting.", "install.pro.pro": "Jellyfesh Pro adds AI Lyrics, AI Sorting and Customize. In the apps from this website and in Jellyfesh Web, unlock it with a code in Settings › Extensions › Jellyfesh Pro › Enter Code…. App Store and Google Play copies sell Pro in their store and take no code.", "install.pro.check": "A code is checked against a public list on GitHub when you enter it and, while the project’s launch check is on, when the app opens. The check sends no code and nothing that identifies you; without a code, nothing is downloaded. If the code signs devices in, Jellyfesh asks you first.",
    "install.privacy.text": "Jellyfesh needs no account, and has no analytics and no tracking: your library, settings and sign-ins stay on your device. The privacy page says what leaves it, and when.",
    "install.legal.h": "Legal texts", "install.legal.text": "The Licence Agreement, the Privacy Policy and the Terms of Sale are on this website. They are drafts until a lawyer has reviewed them, and no installer asks you to accept them.", "install.legal.eula": "Licence Agreement", "install.legal.privacy": "Privacy Policy", "install.legal.terms": "Terms of Sale",
    "install.welcome": "Every app opens a welcome guide at its first launch with the same points: where it is installed, what’s free, what Jellyfesh Pro adds and how it is unlocked, privacy in short and the legal texts. Settings › About › Welcome Guide… opens it again.",
    "ly.still.t": "Lines that stay still", "ly.still.d": "A line keeps its size, its line breaks and its place while it is sung, with no glow, blur or shadow. Click a line to play from there. Gradual Change lets lines brighten and dim slowly, and fills words with a soft edge.", "ly.tr.t": "Show Translations", "ly.tr.d": "When a song’s lyrics have a translation, a button in Now Playing shows or hides it. Keys: ⌥⌘T on a Mac, Ctrl+T on Linux, Ctrl+Shift+T on Windows and T in Jellyfesh Web.",
    "radio.explore.t": "How far Radio reaches", "radio.explore.d": "Radio also plays other songs by the artists of your liked songs, and songs like the songs it found. Explore, in Settings › Playback › Radio, sets how far it goes: Familiar stays close to your likes, Adventurous reaches further, and Balanced is in between.",
    "off.sheet.t": "Choose at each download", "off.sheet.d": "Download opens a sheet first, filled in from your settings: the folder, the quality and what to include, for that download only. Don’t Ask Again keeps your choices and skips the sheet; Ask Each Time, in Settings › Downloads, brings it back.", "off.sheet.fine": "On Android the folder stays Music/Jellyfesh. Jellyfesh Web saves original files, so its sheet has no quality.",
    "des.font.t": "Your own fonts", "des.font.d": "Customize’s Typeface takes any font installed on your device, for the whole app and its lyrics, as well as System, Rounded, Serif and Monospaced. Jellyfesh adds no fonts.", "des.font.web": "In Jellyfesh Web, the fonts on your device need Chrome or Edge on a computer; other browsers list common fonts.",
    "des.glass.t": "Glass Style", "des.glass.d": "In Settings › Appearance: Standard, Clear, Frosted, Smoked, Milky or Deep, for every glass surface, each drawn with the system’s own blur and materials.", "des.fluid.t": "Fluid", "des.fluid.d": "A Now Playing backdrop: the cover’s colours in soft glows that drift slowly, Calm, Flowing or Lively. It stays still when motion is reduced, and stops while Now Playing is out of sight.",
    "des.vinyl.t": "Vinyl", "des.vinyl.d": "A button in Now Playing turns the artwork into a record, with the cover as its label. It turns while music plays, stops where it is when you pause, and stays still when motion is reduced.", "ev.refresh.t": "Refresh on every page", "ev.refresh.d": "Refresh loads a page again from your library and your sources, past what Jellyfesh keeps to stay fast: a button on each page, ⌘R on a Mac, Ctrl+R or F5 on Windows, F5 on Linux, Shift+R in Jellyfesh Web, and pull to refresh on Android.",
    "ev.shuffle.t": "Shuffle the whole list", "ev.shuffle.d": "Shuffle on a source’s album, playlist or liked songs loads every page first, up to 5,000 songs, and Favourites has Play and Shuffle for each source’s liked songs.", "ev.switch.t": "Quick to switch", "ev.switch.d": "A page you open is there from its first frame, and takes clicks while it is still on its way. Only position, size and opacity move, so nothing heavy is redrawn. When motion is reduced, each switch is a short fade.",
    "ev.install.t": "Install where you like", "ev.install.d": "The macOS installer package, Windows Setup and the Linux tarball show a short guide, then ask where Jellyfesh goes. On Windows its folder holds one program and four named folders. Every app opens a welcome guide at its first launch.", "pro.code.expiry": "From v0.1.1 a code can have an expiry date: Settings says until when it works, and Pro turns off after it.",
    "get.install": "Installation guide", "install.pro.server": "From v0.1.2, once the seller has set up the Jellyfesh Pro server, a code signs your device in with it, so that each code stays within its device limit: Jellyfesh sends a fingerprint of the code (never the code), a random ID for the installation, the device’s system and model and the Jellyfesh version, and the server sees your IP address and approximate location. If you entered your code earlier, Jellyfesh asks you first. In every version, a code can have an expiry date.",
  },
  "zh-Hans": {
    "nav.home": "首页", "nav.download": "下载", "nav.privacy": "隐私",
    "hero.title": "优雅、轻盈的音乐播放器",
    "hero.sub": "本地与在线音乐，歌词逐字跟随。支持 macOS、Windows、Linux、Android 和网页。",
    "hero.download": "下载", "hero.notes": "更新内容",
    "hero.web": "打开 Jellyfesh Web", "hero.downloadFor": "下载 {os} 版", "hero.sample": "Jellyfesh Web，播放示例音乐。",
    "hero.film": "观看短片",
    "film.eyebrow": "短片", "film.title": "三分钟看 v0.1.1 Refrain", "film.caption": "模拟画面，示例内容，为 v{version} 制作。部分功能因平台和设备而异。", "film.play": "播放短片", "film.download": "下载短片（MP4，{size}）",
    "films.title": "短片", "films.lead": "所有 Jellyfesh 短片，最新的在前。每部展示的都是制作时的版本，因此往期短片与现在的 Jellyfesh 会有不同。", "films.earlier": "往期短片", "films.all": "所有短片", "films.v011.d": "清晰的歌词和转动的黑胶唱片、设备上的任意字体、六种玻璃、延伸更远的电台、下载面板、AI 歌词、AI 分类等等，尽在一部短片。", "films.v010.d": "电台、用手机登录、随心下载、AI 歌词、自定义、AI 分类和 Jellyfesh Pro，尽在一部短片。", "films.v007.d": "AI 歌词、歌词栏、桌面歌词、自定义、发现页、显示简介和评论，七十秒看完。", "films.v007.note": "片中说 Jellyfesh Pro 免费，那是测试期间的情况。自 v0.1.0 起，Pro 用激活码解锁。",
    "features.title": "为聆听而生",
    "features.lead": "由一个小巧的 Rust 内核完成工作，每个系统上都是原生应用。",
    "f1.t": "每个字，都准时", "f1.d": "逐字歌词，含翻译与罗马音，与你听到的声音同步呈现。",
    "f2.t": "专辑浑然一体", "f2.d": "无缝播放、淡入淡出、ReplayGain、10 段均衡器，以及仅在需要时介入的限幅器。",
    "f3.t": "你的服务器，沙盒运行", "f3.d": "在线来源以插件形式运行在严格的沙盒中，率先支持 Subsonic、Navidrome 和 Jellyfin。",
    "f4.t": "轻巧又快速", "f4.d": "原生应用，共享同一个 Rust 内核。长列表通过索引读取，封面的生成不会拖住其他操作，来源的发现页会先立即显示上次的内容，再刷新。画面静止时，不做任何绘制。",
    "f5.t": "色彩取自封面", "f5.d": "主题随封面变化，文字在每个像素上都清晰可读。",
    "f6.t": "隐私为本", "f6.d": "无需账号，没有追踪。你的音乐库只留在你的设备上。",
    "shots.title": "抢先一览", "shots.lead": "Linux 上的 Jellyfesh 与 Jellyfesh Web，播放的是虚构的示例音乐。",
    "footer.rights": "© 2026 Jellyfesh。保留所有权利。", "footer.notices": "第三方声明", "footer.legal": "法律信息", "footer.source": "源代码",
    "dl.title": "下载 Jellyfesh",
    "dl.lead": "版本 {version}：每个系统的下载，下方的说明介绍了安装方法。",
    "dl.forYou": "适用于本设备", "dl.soon": "即将推出",
    "dl.soonNote": "本次发布尚未包含。",
    "dl.verify": "可用 sha256sum（Linux）、shasum -a 256（macOS）或 Get-FileHash（Windows）核对下载文件与所示 SHA-256 是否一致。",
    "dl.community": "社区插件", "dl.community.req": "适用于上述应用的非官方网易云音乐和 QQ 音乐插件",
    "dl.community.note": "这里的应用已内置这些插件，在你打开“允许非官方插件”之前保持关闭。如需重新安装，请解压并阅读 README，然后在“设置 → 来源 → 从文件安装…”中安装。",
    "dl.web": "网页版", "dl.web.req": "在浏览器中使用：新版 Chrome、Edge、Firefox 或 Safari · 适用于你的 Subsonic、Navidrome 或 Jellyfin 服务器",
    "dl.web.note": "无需安装；也可以添加到主屏幕或程序坞。zip 文件是同一个应用，可以放在你自己的服务器旁托管。",
    "dl.unavailable": "无法载入下载列表。请从网站打开此页面，而不是从本地文件打开。",
    "os.macos": "macOS", "os.macos.req": "macOS 14.2 或更高版本 · Apple 芯片与 Intel",
    "os.macos.note": "打开磁盘映像，将 Jellyfesh 拖到“应用程序”文件夹或你喜欢的任何文件夹；也可以打开安装包，由它询问安装位置。如果 macOS 提示无法检查此应用，请在“系统设置 → 隐私与安全性”中允许打开。",
    "os.windows": "Windows", "os.windows.req": "Windows 10（1809）或更高版本 · x64 与 Arm64",
    "os.windows.note": "运行安装程序：它会在你选择的文件夹中，只为你（无需管理员权限）或为所有用户安装 Jellyfesh。如出现 SmartScreen，请点击“更多信息”，再点击“仍要运行”。",
    "os.linux": "Linux", "os.linux.req": "任何支持 Flatpak 的发行版，或装有 GTK 4.14 和 libadwaita 1.5 的系统使用 tarball · x86_64",
    "os.linux.note": "Flatpak：用 flatpak install --user 加文件名安装；GNOME 运行时来自 Flathub。tarball：解压后运行 ./install.sh，它会询问安装位置。",
    "os.android": "Android", "os.android.req": "Android 8.0 或更高版本",
    "os.android.note": "Android 询问时，请允许安装来自此来源的应用。如果已安装 Jellyfesh 的非官方版本，请先卸载：Android 无法覆盖安装。",
    "os.android.unofficial": "非官方版本：使用临时密钥签名，而非 Jellyfesh 自己的密钥。之后的版本无法覆盖安装：请先卸载此版本，这会删除它的设置和登录信息。Android 询问时，请允许安装来自此来源的应用。", "dl.unofficial": "非官方版本",
    "privacy.title": "隐私",
    "privacy.p1": "Jellyfesh 无需账号，没有统计分析，也没有追踪。它不会向任何地方发送关于你的音乐库的信息；除非你通过 Jellyfesh Pro 服务器使用 Jellyfesh Pro 激活码或账号（见下文），也不会发送关于你的信息。",
    "privacy.p2": "你的音乐库、播放列表、设置和播放记录都保存在你的设备上。",
    "privacy.p3": "在线来源是你自行选择安装的插件。插件只会连接其清单中列出的服务器（例如你自己的 Subsonic 或 Jellyfin 服务器），且只执行你要求的操作。登录令牌保存在系统钥匙串中，密码从不保存。",
    "privacy.p4": "非官方插件默认关闭。在你允许它们之前，Jellyfesh 会说明一次：它们属于非官方插件，并可能违反所连接服务的条款。",
    "privacy.p5": "本网站不使用 Cookie、统计分析，也不加载任何第三方脚本或字体。",
    "privacy.p6": "AI 歌词默认在你的设备上生成，不会发送任何内容。语音模型仅在你要求时从 Hugging Face 下载。在线模式下，歌曲的音频会在你同意之后，使用你自己的密钥发送给你选择的服务商（例如 OpenAI 或 Groq），并适用该服务商的条款和隐私政策。",
    "privacy.p7": "从本网站下载的 Jellyfesh 在开启“自动检查更新”时，每天向 GitHub 检查一次是否有新版本。应用商店版本由商店负责更新，在商店中的购买由 Apple、Microsoft 或 Google 处理。",
    "privacy.p8": "来源中的喜欢和播放列表来自你自己的账号，并保存在你的设备上，以便离线查看；当你退出该来源或卸载它时会被删除。下载的歌曲以文件形式保存在你选择的文件夹中，只留在你的设备上。Jellyfesh 只在选择串流音质和暂停下载时查看你的网络是否按流量计费，并且不会告诉任何人。",
    "privacy.p9": "AI 分类完全在你的设备上按语言、歌手、风格和情绪为播放列表分组；关于你的歌曲、歌词和分组的任何信息都不会离开设备。它的文本模型仅在你要求时从 Jellyfesh 在 GitHub 上的发布版本下载一次，使用前会核对校验和。它记住的分组结果保存在你的设备上，“清除分类结果”会将其删除。",
    "privacy.p10": "如果你输入 Jellyfesh Pro 激活码，Jellyfesh 会从 GitHub 下载公开的有效激活码列表来检查它：在你输入时，以及在启动检查开启期间每次打开应用时。下载时不会发送激活码，也不会发送任何能识别你的信息；检查在你的设备上进行。没有激活码时，Jellyfesh 从不下载该列表。从 v0.1.2 起，在卖家设置好 Jellyfesh Pro 服务器后，激活码会让你的设备登录此服务器，使每个激活码不超出其设备上限。Jellyfesh 会在你输入激活码之前说明这一点；如果你的激活码是之前输入的，它会先询问你，在你同意之前不发送任何内容。之后它会发送激活码的指纹（绝不发送激活码本身）、此次安装的随机 ID、设备的系统和型号以及 Jellyfesh 版本，服务器也会看到你的 IP 地址和大致位置。服务器由卖家自己运行，在 Cloudflare 或卖家自己的电脑上：设备信息保存至其最后一次检查后 90 天，IP 地址和位置保存 30 天，每个激活码每天的使用次数保存 90 天；“移除激活码”会让设备退出登录。此设备是否已登录，可在“设置 › 扩展 › Jellyfesh Pro”中查看。",
    "privacy.p11": "从 v0.2.0 起，在卖家设置好 Jellyfesh Pro 服务器后，你可以用账号名和密码登录 Jellyfesh Pro 账号，而不必输入激活码。在你登录之前，不会发送任何内容。你的密码绝不会离开你的设备：登录时，Jellyfesh 用密码生成一个密钥，并将它与你选择的账号名一起发送；此后只向服务器出示为此设备生成的随机密钥。服务器保存账号名、账号是否拥有 Pro，以及如上所述的设备信息。你可以在“设置 › 扩展 › Jellyfesh Pro”中查看账号的设备、让其中任何一台退出登录，以及删除账号和服务器保存的与它有关的一切。",
    "alt.hero": "Jellyfesh Web 的“正在播放”，深色，歌词跟随歌曲", "alt.heroPhone": "手机上的歌词，每行附有翻译",
    // New in v0.2.0 (index.html, #new), with the controls of the lyrics that sing there.
    "new.eyebrow": "v0.2.0 Movement 新功能", "new.title": "界面动起来，\n歌词唱起来。", "new.notes": "全部新内容：发行说明",
    "sing.pause": "暂停", "sing.play": "播放", "sing.anim": "动画", "sing.lively": "活泼", "sing.calm": "平静", "sing.off": "关", "sing.size": "歌词大小", "sing.colour": "颜色", "sing.white": "白色", "sing.red": "红色", "sing.yellow": "黄色", "sing.cyan": "青色", "sing.violet": "紫罗兰",
    "new.move.t": "处处都有动画", "new.move.d": "封面展开成页面，选中标记滑向你的选择，歌曲行彼此让位。可选“活泼”“平静”或“关”。", "ly.look.t": "歌词外观", "new.look.d": "歌词页上的“Aa”按钮：字体和大小任你选，有 Pro 还能选粗细和颜色。",
    "new.lang.t": "你的语言", "new.lang.d": "在“设置”中选择 English、简体中文、繁體中文或日本語，不必与系统语言相同。", "new.acc.t": "登录 Pro", "new.acc.d": "用名称和密码登录，代替激活码。密码绝不会离开你的设备。",
    "new.net.t": "无论你在哪里", "new.net.d": "来源与浏览器一样经过你的代理或 VPN；连接受阻时，Jellyfesh 会说明原因。", "new.models.t": "十种语音模型", "new.models.d": "供 AI 歌词在你的设备上使用，从小巧快速到最准确，每种都写明所需条件。",
    "new.win.t": "Windows 版更整洁", "new.win.d": "窗口的圆角与其中的面板相配，应用文件夹里只有一个程序和四个文件夹。", "new.fast.t": "长列表更流畅", "new.fast.d": "只绘制你看得见的行；资料库里有 50,000 首歌，下一首也会立即开始。",
    "ly.word.t": "逐字歌词", "ly.word.d": "每个字词随演唱填满并微微上浮，长音则逐个字母放大，每种效果都有自己的开关。对于只有逐行时间的歌词，“估算逐字时间”会按音节分配时间，可能与演唱不完全一致。", "ly.look.d": "“Aa”按钮在歌词上方打开菜单，歌词随你的选择即时变化：大小从 60% 到 200%，字体可与应用相同或选用设备上的任意字体；有 Jellyfesh Pro 还能选择字词的粗细和颜色。",
    "des.anim.d": "页面从你点击的地方展开，面板的内容滑向你选择的一侧，弹出的面板从按钮处展开。一切都不必等待：新页面从第一帧起就能点击。在“设置 › 外观”中，“活泼”富有弹性，“平静”柔和而短促，“关”则立即切换。减少动态效果时只有短暂的淡入淡出。",
    "pro.acc.t": "或者登录", "pro.acc.d": "在同一处点按“登录…”，输入账号的名称和密码即可。有激活码时，你可以自己创建账号：账号会保存该激活码，列出已登录的设备，并可让其中任何一台退出登录。", "pro.acc.fine": "从 v0.2.0 起，在卖家设置好 Jellyfesh Pro 服务器后可用。密码绝不会离开你的设备，发送的只是由它生成的密钥。Jellyfesh 的其他功能都不需要账号。",
    "ly.look.cap": "Jellyfesh Web 中的“歌词外观”，播放示例音乐。", "alt.look": "“正在播放”，歌词旁打开了“歌词外观”：大小、字体、粗细、颜色和逐字效果的开关", "pro.acc.cap": "Jellyfesh Web 中的“你的账号”。名称和设备均为虚构。", "alt.account": "“你的账号”：名称、Pro 的状态以及已登录的设备，每台都有“退出登录”",
    "new.again": "再播放一次开场动画",
    "ly.eyebrow": "歌词", "ly.sample": "虚构歌曲的示例歌词。", "ly.lead": "正在演唱的那一行逐字填满，与你听到的声音相差约 10 毫秒以内；歌词附有翻译和罗马字时一并显示。", "ly.formats.t": "用你已有的歌词", "ly.formats.d": "逐字或逐行：LRC、增强 LRC、TTML 和 WebVTT，来自你的文件和提供歌词的来源。", "ly.bar.t": "歌词栏", "ly.bar.d": "正在演唱的那一行连同翻译，显示在每个页面的播放栏中。", "ly.desk.t": "桌面歌词", "ly.desk.d": "浮在其他应用之上的窗口，显示当前行和下一行。锁定后，点击会穿透到下方。支持 macOS、Windows、Linux（X11）和 Chromium 内核浏览器。", "ly.ai.t": "AI 歌词", "ly.ai.d": "为没有歌词的歌曲生成同步歌词，为纯文本歌词加上时间轴：可在你的设备上用开源 Whisper 模型完成，也可在线使用你自己的 OpenAI、Groq 或自托管服务的密钥，且只在你同意发送歌曲之后。生成的歌词始终带有标注。", "ly.ai.web": "Jellyfesh Web 仅支持在线生成歌词。",
    "alt.bar": "播放栏：正在演唱的那一行、它的翻译、爱心和“无损”标记",
    "pro.badge": "Pro",
    "tour.eyebrow": "资料库", "tour.title": "你的音乐与你的服务，汇聚一处", "tour.lead": "你自己的文件夹、你的服务器和你使用的服务，并排出现在同一个资料库中。", "tour.lib.t": "你的音乐，赏心悦目", "tour.lib.d": "来自你自己文件夹的专辑、艺人、歌曲、歌单、收藏和播放记录，文件夹会自动保持最新。搜索很快，简短的中文和日文关键词也能搜到。", "tour.src.t": "服务器与服务，尽在一处", "tour.src.d": "Jellyfin、Navidrome 及其他 Subsonic 服务器，以及通过官方插件接入的 QQ 音乐、Spotify 和网易云音乐（测试版）。每个来源都是运行在严格沙盒中的插件。首次启动时的简短指南“管理插件”介绍如何添加、开启和关闭它们。来源会经过系统的代理或你输入的代理。服务繁忙时，长列表不会中断，而是稍等片刻，然后自动继续加载。", "tour.disc.t": "每个来源都有发现页", "tour.disc.d": "每个来源都会打开它自己的发现页：每日推荐、排行榜、新专辑与最近的专辑、你的歌单，服务提供什么就显示什么。资料库的发现页就是首页。", "tour.search.t": "按来源搜索", "tour.search.d": "一次搜索同时查询你的资料库和你设置好的每个来源：全部、资料库，以及每个来源各自的标签页，包含歌曲、专辑、艺人和歌单，并可“显示更多”。各个来源并行响应，每个来源的歌曲一到就显示，慢的来源也不会拖住其他来源。条款禁止混合结果的服务保留自己的标签页。", "tour.likes.t": "来自各个来源的喜欢与歌单", "tour.likes.d": "“收藏”显示每个已登录来源中你喜欢的歌曲、专辑和艺人；“专辑”和“艺人”在你自己的之后加上来源中你喜欢的专辑和关注的艺人，“歌单”则加上它的歌单。这些都保存在你的设备上，离线也能查看；“存储为歌单…”可以复制一份到 Jellyfesh。",
    "tour.acc.t": "一个来源，多个账号", "tour.acc.d": "一个来源可以保留多个账号，在来源页面“浏览”旁边的“账号”中，或在“设置 › 来源”中切换。每个账号都有各自的喜欢、歌单和登录信息。页面末尾列出这个来源为 Jellyfesh 提供的内容。",
    "alt.home": "首页：最近添加的专辑和最近播放的歌曲", "alt.guide": "插件指南“管理插件”的“添加来源”页：Jellyfin、Navidrome 和 Subsonic，以及“跳过”“返回”“继续”", "alt.discover": "服务器的发现页：最近添加与最常播放", "alt.search": "来自单个来源的搜索结果，位于它自己的标签页中", "alt.favs": "收藏：有“播放”“随机播放”和“电台”，你自己的收藏下方是服务器中喜欢的歌曲",
    "alt.accounts": "服务器的页面，“账号”菜单已打开：两个账号、“添加账号…”和“退出登录”",
    "for.eyebrow": "为你推荐", "for.title": "为你精选", "for.lead": "最前面是电台卡片。接着，每个提供推荐的已登录来源（例如 QQ 音乐和网易云音乐）都会以自己的名字列出一排推荐，“因为你听过……”则从你的资料库和歌曲来源中，找出你最近播放的艺人的更多作品。在手机上，“为你推荐”是首页中的一个部分。", "for.cap": "Jellyfesh Web 中的“为你推荐”：电脑上的页面和手机首页中的部分，使用示例音乐。", "alt.forYou": "为你推荐：带有“开始电台”的电台卡片，然后是两位艺人的“因为你听过”推荐，包含专辑和歌曲",
    "pl.eyebrow": "歌单", "pl.title": "你的歌单，来自任何地方", "pl.lead": "“导入歌单…”可以读取 CSV 文件，包括其他服务导出的文件，并按链接、ISRC、歌名和艺人，或在你的来源中搜索，找到每一首歌曲。找不到的歌曲会一一列出。", "pl.export.t": "导出歌单…", "pl.export.d": "将歌单写成 CSV 文件，每首歌曲按顺序排列；来自你的来源的歌曲会附上来源和链接。", "pl.csv.cap": "在 Jellyfesh Web 中导入的 CSV 歌单，使用示例音乐。", "alt.csv": "导入 CSV 歌单：找到 6/8 首歌曲，并列出没找到的两首", "pl.ai.t": "AI 分类", "pl.ai.d": "按语言、歌手、风格或情绪为歌单分组，然后按分组排序，或为每个分组创建一个歌单。一切都在你的设备上完成；它的文本模型只在你要求时下载一次，并经过校验。", "pl.ai.web": "Jellyfesh Web 可按语言、歌手和已标注的风格分组；按情绪分组和推测风格需要使用应用。", "pl.ai.cap": "Jellyfesh Web 中按语言分组的歌单，使用示例音乐。", "alt.sort": "歌单的“分类”面板，按语言分组：英语、日语、韩语、中文和未知语言",
    "snd.eyebrow": "声音", "snd.title": "音质看得见，也由你选择。", "snd.lead": "播放栏中的标记显示正在播放的音质：高解析度无损、无损、高或标准。它的菜单显示音频格式，并提供“自动”以及来源具备的各档音质：来源提供时有“母带”和“高解析度”，以及无损、高、标准和低。“自动”播放无损，在按流量计费的网络上则播放“高”。", "snd.info.t": "显示简介", "snd.info.d": "“关于这首歌”，然后是“音频”：音质、正在解码的格式、比特率、文件大小和 ReplayGain，你的文件和来源中的歌曲都一样。", "snd.mini.t": "迷你播放器", "snd.mini.d": "封面、控制按钮和正在演唱的那一行，显示在浮于其他窗口之上的小窗口中：卡片、封面或横条布局，圆角、方角或胶囊形状，三种大小，也可以拖动边缘调成任意大小。按 Ctrl+M 打开（Mac 上为 ⌥⌘M）。", "snd.edge.t": "在屏幕边缘隐藏", "snd.edge.d": "将迷你播放器拖到屏幕边缘后，它会滑出视线；指向边缘的小标签即可让它回来。", "snd.mini.fine": "在 Android 上是画中画（卡片或封面），在 Jellyfesh Web 中是电脑上 Chrome、Edge 和 Firefox 的画中画窗口。在 Linux 上，隐藏到边缘需要 X11。", "snd.mini.cap": "Jellyfesh Web 中的卡片、封面和横条，使用示例音乐。",
    "alt.quality": "从播放栏打开的“串流音质”菜单：自动、无损、高、标准和低", "alt.miniCard": "卡片布局的迷你播放器：封面、歌名、艺人、正在演唱的那一行和按钮", "alt.miniCover": "封面布局的迷你播放器，歌名和按钮显示在封面上", "alt.miniBar": "横条布局的迷你播放器，只有细细的一行",
    "snd.bar.t": "播放栏", "snd.bar.d": "歌曲旁边保留爱心，歌名下方的艺人和专辑可以直接打开它们的页面。空间不够时，它会先收起音量和迷你播放器按钮，而不是挤占歌名。",
    "off.eyebrow": "离线", "off.title": "把你的服务器带在身边", "off.lead": "在你自己的 Jellyfin 或 Navidrome 服务器允许下载时，下载歌曲、专辑和歌单，离线播放。", "off.queue.t": "不会中断的下载", "off.queue.d": "从中断处继续，网络出错后自动重试，离线时等待，也可以在按流量计费的网络上暂停。已下载的歌曲播放本地文件，并带有“已下载”标记。", "off.note": "Spotify 以及官方的 QQ 音乐和网易云音乐插件不提供下载。",
    "off.cap": "Jellyfesh Web 中歌曲菜单里的“下载”，使用示例音乐。", "alt.download": "服务器专辑中一首歌曲的“更多”菜单：下一首播放、最后播放、添加到歌单…、收藏、下载、前往专辑、前往艺人和显示简介", "off.community.t": "社区插件也能下载", "off.community.d": "非官方的 QQ 音乐和网易云音乐插件可以下载你的账号本来就能播放的歌曲，前提是你在看过唯一一次警告后允许了非官方插件。试听片段和受保护的文件会被拒绝，任何内容都不会被解密。",
    "des.eyebrow": "设计", "des.lead": "封面色调的极光洒满整个空间，玻璃只用在恰当之处，“正在播放”的舞台上是大字歌词。浅色与深色皆可，并处处遵循“减少动态效果和透明度”。", "des.art": "封面背景，浅色", "des.misty": "Misty 背景，深色",
    "alt.art": "使用封面背景的“正在播放”，浅色", "alt.misty": "使用 Misty 背景的“正在播放”，深色",
    "des.blur.t": "模糊封面", "des.blur.d": "第三种“正在播放”背景：封面本身铺满窗口，经过模糊和调色，无论什么封面，文字都清晰可读。每首歌只绘制一次，而不是逐帧绘制。", "des.layout.cap": "Jellyfesh Web 中的顶栏和紧凑的首页，使用示例音乐。", "des.layout.t": "你喜欢的布局", "des.layout.d": "在“设置 › 外观”中，各页面的入口可以放在边栏、带搜索框的顶栏或窄窄的图标栏中，首页可以显示横排封面或紧凑的小行。先在整个应用中试用，再决定保留还是撤销。", "alt.layout": "顶栏下的首页：各页面的入口和搜索框在同一条栏中，小行排成几列", "des.panel.t": "面板材质", "des.panel.d": "菜单和弹出面板默认显示在不透明的表面上，后面的内容不会透出来。在“设置 › 外观”中选择“磨砂”，页面就会隐约透过它们显示出来。", "des.open.t": "开场动画", "des.open.d": "Jellyfesh 加载的同时，应用图标以你所选图标的颜色，在 1.5 秒内自己画出来。点击或按任意键即可结束。减少动态效果时只会淡入淡出，也可以在“设置 › 外观”中关闭。",
    "des.cz.t": "自定义", "des.cz.d": "圆角、玻璃、极光、字体、文字大小和密度；边栏与首页的顺序；三种“正在播放”布局和三种播放栏样式。每项更改即时生效。",
    "pro.t": "Jellyfesh Pro",
    "ev.eyebrow": "无处不在", "ev.title": "一个 Jellyfesh，五个应用", "ev.lead": "在 macOS、Windows、Linux、Android 和网页上，同样的位置、用词和布局，都基于同一个小巧的 Rust 内核原生绘制，并使用系统自己的菜单、媒体键和辅助功能。", "ev.rows.t": "每一行都有播放、爱心和“更多”", "ev.rows.d": "每首歌曲的那一行都有播放按钮、爱心和“更多”，右键点按或长按即可打开它的菜单。“添加到歌单…”也能添加来源中的整张专辑或整个歌单，播放队列中的歌曲也能在其服务中打开。", "ev.comments.t": "评论", "ev.comments.d": "提供评论的来源会在“正在播放”中多出一个评论面板，热门评论在前。目前提供评论的是社区版网易云音乐插件。", "ev.lang.t": "四种语言", "ev.lang.d": "英语、简体中文、繁体中文和日语，每个应用都支持。在“设置 › 外观 › 语言”中选择，不必与系统语言相同。",
    "alt.album": "一张专辑：每一行都有爱心，指针下方那一行显示播放按钮", "alt.homePhone": "手机上的首页：资料库规模之后是“为你推荐”，电台卡片在最前面，标签栏位于底部",
    "alt.albumPhone": "手机上的同一张专辑，标签栏位于底部",
    "pv.eyebrow": "隐私", "pv.lead": "无需账号，没有统计分析，也没有追踪。你的音乐库、歌单和播放记录都留在你的设备上。", "pv.sandbox.d": "每个在线来源都是一个 WebAssembly 插件，只能连接其清单中列出的服务器，并受严格的 CPU、内存和时间限制。", "pv.keys.t": "登录信息存于钥匙串", "pv.keys.d": "登录令牌保存在系统钥匙串中，密码从不保存。", "pv.community.t": "非官方插件默认关闭", "pv.community.d": "非官方插件随应用一起提供，但在你打开“允许非官方插件”之前始终保持关闭；打开时会先显示一次警告，说明它们的性质。", "pv.more": "阅读隐私说明",
    "get.title": "获取 Jellyfesh", "get.lead": "免费提供 macOS、Windows、Linux 和 Android 版，也可以在浏览器中使用。", "get.version": "版本 {version}", "get.all": "全部下载、安装说明和校验值",
    "fx.note": "画面为 Jellyfesh Web 播放测试服务器中的示例音乐。部分功能因平台和设备而异。",
    "radio.eyebrow": "电台", "radio.title": "与你喜欢的歌相似的歌", "radio.lead": "电台从你收藏的一首歌开始，无论它在资料库中还是在你的某个来源中，并不断找到与它相似的歌。资料库给出同一艺人、同一流派的歌；Jellyfin、Navidrome 及其他 Subsonic 服务器，以及网易云音乐的官方插件（测试版），会推荐它们自己的。收藏的歌会不时回来，但不会是你刚听过的。电台免费。", "radio.cap": "Jellyfesh Web 中的电台：正在从电台播放的播放队列，以及手机上“收藏”中的电台，使用示例音乐。", "radio.start.t": "从收藏开始", "radio.start.d": "点按“收藏”中的“电台”，或“为你推荐”顶部的电台卡片，即可从你收藏的一首歌开始。", "radio.on.t": "正在从电台播放", "radio.on.d": "播放栏和播放队列都会这样显示，并提供“停止电台”。播放别的内容也会结束电台。", "radio.offline.t": "离线也能听", "radio.offline.d": "离线时，电台只播放设备上的歌曲；出错的来源会暂停一段时间。", "radio.mix.t": "Spotify 不参与", "radio.mix.d": "电台只混合条款允许其歌曲与其他歌曲同在一个播放队列、并能在 Jellyfesh 中播放的来源，因此 Spotify 不参与。",
    "alt.radioQueue": "“正在播放”的播放队列：“正在从电台播放”和“停止电台”下方是电台找到的歌曲", "alt.favsPhone": "手机上的“收藏”：收藏的歌曲上方有“播放”“随机播放”和“电台”", "alt.names": "“设置 › 下载”中的“文件名”：按顺序排列的组成部分、添加部分的按钮和预览", "alt.qr": "“登录 Jellyfin”：Quick Connect 代码、下方的二维码和“等待批准…”", "alt.unofficial": "“设置 › 来源”：已关闭的非官方插件上方显示“允许非官方插件？”警告", "alt.keys": "“自定义”中的“快捷键”：从“播放或暂停”到“收藏歌曲”，每项操作一行，并显示其按键",
    "off.names.t": "文件名，逐个部分组合", "off.names.d": "“文件名”由组成部分拼成：按顺序排列专辑艺人、专辑、曲目编号、标题等部分，用 / 表示文件夹。用按钮添加部分，在菜单中移动或移除，保存前预览会显示文件名及其问题。也可以“以文本编辑”直接输入模板。", "off.names.cap": "Jellyfesh Web“设置 › 下载”中的“文件名”，使用示例数据。", "off.tags.t": "标签、歌词和封面", "off.tags.d": "选择要写入的标签，从标题、艺人到流派、封面和歌词；还可以将同步歌词和专辑封面另存为每首歌旁边的文件。除非开启“补充缺少的标签”，原始文件逐字节保持原样。", "off.web.t": "浏览器中也可以", "off.web.d": "Jellyfesh Web 也有“设置 › 下载”。在电脑上的 Chrome 和 Edge 中，“选择文件夹…”可将歌曲按名称分文件夹保存到你选择的文件夹中，歌词和封面放在旁边；其他浏览器则将每首歌保存到浏览器的下载中。",
    "si.eyebrow": "登录", "si.title": "用手机登录", "si.lead": "“扫码登录”会显示 Jellyfin 的 Quick Connect 代码，并在旁边显示一个二维码，指向已填好代码的服务器 Quick Connect 页面。用手机扫描，在手机上登录你的服务器，然后批准。", "si.fine": "你的手机必须能通过与此设备相同的地址访问服务器，因此通过 localhost 访问的服务器不会显示二维码。代码在任何 Jellyfin 应用中依然可用。", "si.key.t": "Navidrome 的 API 密钥", "si.key.d": "“输入 API 密钥”可以不用密码登录 Navidrome 及其他支持 OpenSubsonic API 密钥的服务器；密钥被拒绝时，会用文字说明原因。", "si.cap": "Jellyfesh Web 中的“扫码登录”，使用示例服务器。", "si.unofficial.t": "非官方插件，一个开关掌控", "si.unofficial.d": "非官方的网易云音乐和 QQ 音乐插件随应用和 Jellyfesh Web 一起安装，默认关闭。在“设置 › 来源”中打开“允许非官方插件”，会先显示一次说明其性质的警告，然后全部启用。关闭后全部停止，账号保持不变。", "si.unofficial.cap": "Jellyfesh Web 中的“允许非官方插件”及其唯一一次警告，使用示例数据。",
    "pro.title": "Pro 增加的功能", "pro.lead": "Jellyfesh 免费：资料库、来源、电台、下载以及其他一切。Jellyfesh Pro 增加 AI 歌词、AI 分类、自定义以及歌词的粗细和颜色，还能让迷你播放器在屏幕边缘隐藏。", "pro.code.t": "输入激活码", "pro.code.d": "在“设置 › 扩展 › Jellyfesh Pro”中，或在 Pro 关闭时 Pro 功能打开的 Jellyfesh Pro 面板中，点按“输入激活码…”即可输入。随后“设置”会显示 Pro 是否已开启，以及上次检查激活码的时间。", "pro.code.fine": "Jellyfesh 会对照 GitHub 上的公开列表检查激活码；检查时不会发送激活码，也不会发送任何能识别你的信息。从 v0.1.1 起，在卖家设置好 Jellyfesh Pro 服务器后，输入激活码会让你的设备登录该服务器，以使每个激活码不超出其设备上限；它会收到哪些信息，请参阅“隐私”。如果激活码是之前输入的，Jellyfesh 会先征求你的同意，再让设备登录。", "pro.keys.cap": "Jellyfesh Web 中“自定义”的“快捷键”，使用示例音乐。", "pro.ly.d": "为没有歌词的歌曲生成同步歌词，为纯文本歌词加上时间轴，在你的设备上或使用你自己的密钥完成。", "pro.sort.d": "按语言、歌手、风格或情绪为歌单分组，然后按分组排序，或为每个分组创建一个歌单。", "pro.cz.d": "圆角、玻璃及其样式、极光、设备上的任意字体、布局、流体背景和黑胶唱片，随你喜欢；从“播放或暂停”到边栏中的每个页面，快捷键也由你来定。",
    "pv.radio.t": "电台留在你的设备上", "pv.radio.d": "电台在你的设备上根据你收藏的歌曲选歌，只向你自己的来源查询更多歌曲。",
    "dl.guide": "每个下载的安装位置、如何选择其他位置以及如何卸载：安装指南",
    "file.dmg": "Jellyfesh {version} macOS 版（.dmg）", "file.pkg": "Jellyfesh {version} macOS 安装包（.pkg）", "file.setup": "Jellyfesh {version} Windows 安装程序（.exe）", "file.flatpak": "Jellyfesh {version} Linux 版（Flatpak）", "file.tarball": "Jellyfesh {version} Linux 版（.tar.gz）", "file.apk": "Jellyfesh {version} Android 版（.apk）", "file.apkUnofficial": "Jellyfesh {version} Android 版，非官方版本（.apk）", "file.web": "Jellyfesh Web {version}，自行托管（.zip）", "file.community": "社区插件 {version}（.zip）",
    "install.title": "安装 Jellyfesh",
    "install.lead": "如何在每个系统上安装 Jellyfesh、它的安装位置、如何选择其他位置，以及如何移除。你的设置和资料库始终与应用分开保存。",
    "install.macos.req": "macOS 14.2 或更高版本，以及搭载 Apple 芯片或 Intel 处理器的 Mac。", "install.macos.dmg": "磁盘映像（.dmg）：打开它，将 Jellyfesh 拖到“应用程序”文件夹，或拖到你喜欢的任何文件夹。个人文件夹中的“应用程序”文件夹（~/Applications）仅供你使用。", "install.macos.pkg": "安装包（.pkg）：打开它并按步骤操作，步骤中会显示本指南。在“目的宗卷选择”（或“安装类型” › “更改安装位置…”）中选择“仅为我安装”（~/Applications）或“为这台电脑的所有用户安装”（/Applications，需要管理员密码）。如需安装到其他文件夹，请使用磁盘映像。", "install.macos.first": "如果 macOS 提示无法检查此应用，请在“系统设置” › “隐私与安全性”中选择“仍要打开”。尚未经过 Apple 签名和公证的下载会在发布说明中注明。", "install.macos.remove": "如需卸载，将 Jellyfesh 拖到废纸篓。你的设置和资料库保留在 ~/Library/Application Support/Jellyfesh 中；如需一并删除，请同时删除该文件夹。",
    "install.windows.req": "Windows 10 版本 1809 或更高版本，以及 x64 或 Arm64 电脑。", "install.windows.setup": "运行 Jellyfesh 安装程序。它会询问是只为你安装（在 %LOCALAPPDATA%\\Programs\\Jellyfesh，无需管理员权限）还是为所有用户安装（在 C:\\Program Files\\Jellyfesh，需要管理员许可），显示本指南，然后让你选择文件夹。复制文件前，“准备安装”页面会显示该文件夹。", "install.windows.folder": "请选择新的或空的文件夹：更新会替换 Jellyfesh 文件夹中的所有内容，因此安装程序不接受已有其他文件的文件夹。更新会安装到 Jellyfesh 已在的文件夹；如需移动，请先卸载。", "install.windows.smartscreen": "如果尚未签名的安装程序出现 SmartScreen，请点击“更多信息”，再点击“仍要运行”。在脚本中，安装程序支持 /VERYSILENT、/CURRENTUSER 或 /ALLUSERS，以及指定文件夹的 /DIR=。", "install.windows.remove": "卸载方法：设置 › 应用 › 安装的应用 › Jellyfesh › 卸载。你的设置和资料库保留在 %APPDATA%\\Jellyfesh 和 %LOCALAPPDATA%\\Jellyfesh 中。",
    "install.linux.flatpak": "Flatpak（.flatpak）：用下面第一条命令安装；GNOME 运行时来自 Flathub，应用保存在 Flatpak 自己的文件夹中。第二条命令用于卸载；除非加上 --delete-data，设置和资料库会保留在 ~/.var/app/org.jellyfesh.Jellyfesh 中。", "install.linux.tarball": "tarball（.tar.gz）：解压后运行 install.sh。它会显示指南并询问安装位置：只为你安装到 ~/.local（默认），为所有人安装到 /usr/local（使用 sudo），或其他文件夹。它会把 Jellyfesh 连同图标添加到应用程序菜单，并写入卸载脚本；再次运行即可就地更新。", "install.linux.needs": "tarball 需要 GTK 4.14 和 libadwaita 1.5 或更高版本以及 ALSA：Ubuntu 24.04、Debian 13、Fedora 40 或更高版本。所需软件包和 glibc 版本见其 README。", "install.linux.remove": "如需卸载，请运行 install.sh 告诉你的卸载脚本：<prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh。你的设置和资料库保留在 ~/.local/share/jellyfesh 和 ~/.cache/jellyfesh 中。",
    "install.android.apk": "在手机上打开 APK，Android 询问时，请允许安装来自此来源的应用。需要 Android 8.0 或更高版本。", "install.android.sd": "Jellyfesh 的安装位置由 Android 决定。在有 SD 卡且支持的手机上，可以在 Android 设置（应用 › Jellyfesh › 存储）中将它移到 SD 卡；取出 SD 卡期间，Jellyfesh 无法运行。", "install.android.unofficial": "标为非官方的 APK 使用为该版本临时生成的密钥签名，而不是 Jellyfesh 自己的 Android 密钥，因此之后的版本无法覆盖安装：请先卸载它，这会删除手机上 Jellyfesh 的设置和登录信息。", "install.android.remove": "卸载方法：Android 设置 › 应用 › Jellyfesh › 卸载。Android 会一并删除它的设置和资料库。",
    "install.web.text": "无需安装：在本网站打开 Jellyfesh Web，也可以添加到主屏幕或程序坞。你的资料库、设置和登录信息保存在该浏览器中，清除网站数据即会删除。网页版 zip 是同一个应用，可以解压到任意 Web 服务器的任意路径。",
    "install.pro.h": "免费功能与 Jellyfesh Pro", "install.pro.free": "除 Jellyfesh Pro 外的一切都免费：你的资料库和来源、歌词、电台、下载、均衡器以及所有设置。", "install.pro.pro": "Jellyfesh Pro 增加 AI 歌词、AI 分类和自定义。在本网站的应用和 Jellyfesh Web 中，可在“设置 › 扩展 › Jellyfesh Pro › 输入激活码…”中输入激活码解锁。App Store 和 Google Play 版在各自的商店中出售 Pro，不接受激活码。", "install.pro.check": "激活码会在你输入时，以及在项目的启动检查开启期间每次打开应用时，与 GitHub 上的公开列表核对。检查时不会发送激活码，也不会发送任何能识别你的信息；没有激活码时，不会下载任何内容。如果激活码需要在设备上登录，Jellyfesh 会先询问你。",
    "install.privacy.text": "Jellyfesh 无需账号，没有统计分析，也没有追踪：你的资料库、设置和登录信息都保存在你的设备上。什么信息会在何时离开设备，请见隐私页面。",
    "install.legal.h": "法律信息", "install.legal.text": "许可协议、隐私政策和销售条款都在本网站上。在律师审阅之前，它们都是草案，任何安装程序都不会要求你同意。", "install.legal.eula": "许可协议", "install.legal.privacy": "隐私政策", "install.legal.terms": "销售条款",
    "install.welcome": "每个应用在首次启动时都会打开内容相同的欢迎指南：安装位置、免费功能、Jellyfesh Pro 的功能和解锁方式、隐私要点以及法律信息。“设置 › 关于 › 欢迎指南…”可以再次打开。",
    "ly.still.t": "稳稳不动的歌词行", "ly.still.d": "唱到某一行时，它的大小、换行和位置都不变，也没有光晕、模糊或阴影。点击一行即可从那里开始播放。“渐变”让歌词行逐渐变亮和变暗，逐字填充的边缘也变得柔和。", "ly.tr.t": "显示翻译", "ly.tr.d": "歌曲的歌词带有翻译时，“正在播放”画面中的按钮可以显示或隐藏翻译。快捷键：Mac 上为 ⌥⌘T，Linux 上为 Ctrl+T，Windows 上为 Ctrl+Shift+T，Jellyfesh Web 中为 T。", "radio.explore.t": "电台延伸多远", "radio.explore.d": "电台还会播放你收藏的歌曲所属艺人的其他歌曲，以及与电台找到的歌曲相似的歌曲。“设置 › 播放 › 电台”中的“探索范围”决定它延伸多远：“熟悉”贴近你收藏的歌曲，“冒险”延伸得更远，“均衡”介于两者之间。",
    "off.sheet.t": "每次下载时选择", "off.sheet.d": "点按“下载”会先打开一个面板，按你的设置填好文件夹、音质和包含的内容，只用于这次下载。“不再询问”会保留你的选择并跳过面板；“设置 › 下载”中的“每次询问”可以让它再次出现。", "off.sheet.fine": "在 Android 上，文件夹固定为 Music/Jellyfesh。Jellyfesh Web 保存原始文件，因此它的面板中没有音质选项。", "des.font.t": "你自己的字体", "des.font.d": "“自定义”中的“字体”除了系统、圆体、衬线和等宽，还可以选用此设备上安装的任意字体，用于整个应用及其歌词。Jellyfesh 不额外添加字体。",
    "des.font.web": "在 Jellyfesh Web 中，使用此设备上的字体需要电脑上的 Chrome 或 Edge；其他浏览器只列出常见字体。", "des.glass.t": "玻璃样式", "des.glass.d": "在“设置 › 外观”中可选标准、透明、磨砂、烟灰、乳白或深邃，适用于所有玻璃表面，并以各系统自己的模糊效果和材质绘制。", "des.fluid.t": "流体", "des.fluid.d": "一种“正在播放”背景：封面的色彩化作柔和的光晕缓缓飘动，可选平静、流畅或活泼。减少动态效果时它保持静止，看不到“正在播放”时它会停止。", "des.vinyl.t": "黑胶唱片", "des.vinyl.d": "“正在播放”画面中的一个按钮可把封面变成一张黑胶唱片，封面就是它的标签。音乐播放时它会转动，暂停时停在原处，减少动态效果时保持静止。",
    "ev.refresh.t": "每个页面都能刷新", "ev.refresh.d": "“刷新”会越过 Jellyfesh 为保持快速而保存的内容，从资料库和来源重新加载页面：每个页面都有按钮，Mac 上按 ⌘R，Windows 上按 Ctrl+R 或 F5，Linux 上按 F5，Jellyfesh Web 中按 Shift+R，Android 上下拉即可刷新。", "ev.shuffle.t": "随机播放整个列表", "ev.shuffle.d": "在来源的专辑、歌单或收藏的歌曲上点按“随机播放”，会先加载所有页面（最多 5,000 首歌曲）再随机播放；“收藏”中每个来源收藏的歌曲也有“播放”和“随机播放”。",
    "ev.switch.t": "切换迅速", "ev.switch.d": "打开的页面从第一帧起就已就绪，移动途中也能点击。移动的只有位置、大小和不透明度，不会重绘任何繁重的内容。减少动态效果时，每次切换都只是短暂的渐变。", "ev.install.t": "安装到你想要的位置", "ev.install.d": "macOS 安装包、Windows 安装程序和 Linux tarball 会先显示一段简短的指南，再询问 Jellyfesh 安装到哪里。在 Windows 上，其文件夹里只有一个程序和四个有名字的文件夹。每个应用首次启动时都会打开欢迎指南。", "pro.code.expiry": "从 v0.1.1 起，激活码可以有有效期：“设置”会显示它可使用到何时，过期后 Pro 将关闭。",
    "get.install": "安装指南", "install.pro.server": "从 v0.1.2 起，在卖家设置好 Jellyfesh Pro 服务器后，激活码会让你的设备登录此服务器，使每个激活码不超出其设备上限：Jellyfesh 会发送激活码的指纹（绝不发送激活码本身）、此次安装的随机 ID、设备的系统和型号以及 Jellyfesh 版本，服务器也会看到你的 IP 地址和大致位置。如果你的激活码是之前输入的，Jellyfesh 会先询问你。所有版本的激活码都可以有有效期。",
  },
  "zh-Hant": {
    "nav.home": "首頁", "nav.download": "下載", "nav.privacy": "隱私",
    "hero.title": "優雅、輕盈的音樂播放器",
    "hero.sub": "本機與線上音樂，歌詞逐字跟隨。支援 macOS、Windows、Linux、Android 與網頁。",
    "hero.download": "下載", "hero.notes": "更新內容",
    "hero.web": "開啟 Jellyfesh Web", "hero.downloadFor": "下載 {os} 版", "hero.sample": "Jellyfesh Web，播放範例音樂。",
    "hero.film": "觀看短片",
    "film.eyebrow": "短片", "film.title": "三分鐘看 v0.1.1 Refrain", "film.caption": "模擬畫面，範例內容，為 v{version} 製作。部分功能因平台和裝置而異。", "film.play": "播放短片", "film.download": "下載短片（MP4，{size}）",
    "films.title": "短片", "films.lead": "所有 Jellyfesh 短片，最新的在前。每部展示的都是製作時的版本，因此先前的短片與現在的 Jellyfesh 會有不同。", "films.earlier": "先前的短片", "films.all": "所有短片", "films.v011.d": "清晰的歌詞和轉動的黑膠唱片、裝置上的任何字體、六種玻璃、延伸更遠的電台、下載面板、AI 歌詞、AI 分類等等，盡在一部短片。", "films.v010.d": "電台、用手機登入、隨心下載、AI 歌詞、自訂、AI 分類與 Jellyfesh Pro，盡在一部短片。", "films.v007.d": "AI 歌詞、歌詞列、桌面歌詞、自訂、探索頁、顯示簡介和評論，七十秒看完。", "films.v007.note": "片中說 Jellyfesh Pro 免費，那是測試期間的情況。自 v0.1.0 起，Pro 用啟用碼解鎖。",
    "features.title": "為聆聽而生",
    "features.lead": "由一個小巧的 Rust 核心完成工作，每個系統上都是原生應用程式。",
    "f1.t": "每個字，都準時", "f1.d": "逐字歌詞，含翻譯與羅馬拼音，與你聽到的聲音同步呈現。",
    "f2.t": "專輯渾然一體", "f2.d": "無縫播放、淡入淡出、ReplayGain、10 段等化器，以及僅在需要時介入的限幅器。",
    "f3.t": "你的伺服器，沙盒執行", "f3.d": "線上來源以外掛形式在嚴格的沙盒中執行，率先支援 Subsonic、Navidrome 與 Jellyfin。",
    "f4.t": "輕巧又快速", "f4.d": "原生應用程式，共用同一個 Rust 核心。長清單透過索引讀取，封面的產生不會拖住其他操作，來源的探索頁會先立即顯示上次的內容，再重新整理。畫面靜止時，不做任何繪製。",
    "f5.t": "色彩取自封面", "f5.d": "主題隨封面變化，文字在每個像素上都清晰可讀。",
    "f6.t": "隱私為本", "f6.d": "無需帳號，沒有追蹤。你的音樂庫只留在你的裝置上。",
    "shots.title": "搶先一覽", "shots.lead": "Linux 上的 Jellyfesh 與 Jellyfesh Web，播放的是虛構的範例音樂。",
    "footer.rights": "© 2026 Jellyfesh。保留所有權利。", "footer.notices": "第三方聲明", "footer.legal": "法律資訊", "footer.source": "原始碼",
    "dl.title": "下載 Jellyfesh",
    "dl.lead": "版本 {version}：每個系統的下載，下方的說明介紹了安裝方式。",
    "dl.forYou": "適用於本裝置", "dl.soon": "即將推出",
    "dl.soonNote": "本次發行尚未包含。",
    "dl.verify": "可用 sha256sum（Linux）、shasum -a 256（macOS）或 Get-FileHash（Windows）核對下載檔案與所示 SHA-256 是否相符。",
    "dl.community": "社群外掛", "dl.community.req": "適用於上述應用程式的非官方網易雲音樂與 QQ 音樂外掛",
    "dl.community.note": "這裡的應用程式已內建這些外掛，在你開啟「允許非官方外掛」之前保持關閉。如需重新安裝，請解壓縮並閱讀 README，然後在「設定 → 來源 → 從檔案安裝…」中安裝。",
    "dl.web": "網頁版", "dl.web.req": "在瀏覽器中使用：新版 Chrome、Edge、Firefox 或 Safari · 適用於你的 Subsonic、Navidrome 或 Jellyfin 伺服器",
    "dl.web.note": "無需安裝；也可以加入主畫面或 Dock。zip 檔是同一個應用程式，可放在你自己的伺服器旁架設。",
    "dl.unavailable": "無法載入下載清單。請從網站開啟此頁面，而不是從本機檔案開啟。",
    "os.macos": "macOS", "os.macos.req": "macOS 14.2 或更新版本 · Apple 晶片與 Intel",
    "os.macos.note": "開啟磁碟映像檔，將 Jellyfesh 拖到「應用程式」資料夾或你喜歡的任何資料夾；也可以開啟安裝套件，由它詢問安裝位置。如果 macOS 表示無法檢查此 App，請在「系統設定 → 隱私權與安全性」中允許開啟。",
    "os.windows": "Windows", "os.windows.req": "Windows 10（1809）或更新版本 · x64 與 Arm64",
    "os.windows.note": "執行安裝程式：它會在你選擇的資料夾中，只為你（無需系統管理員權限）或為所有使用者安裝 Jellyfesh。如出現 SmartScreen，請按「其他資訊」，再按「仍要執行」。",
    "os.linux": "Linux", "os.linux.req": "任何支援 Flatpak 的發行版，或裝有 GTK 4.14 和 libadwaita 1.5 的系統使用 tarball · x86_64",
    "os.linux.note": "Flatpak：用 flatpak install --user 加上檔案名稱安裝；GNOME 執行環境來自 Flathub。tarball：解壓縮後執行 ./install.sh，它會詢問安裝位置。",
    "os.android": "Android", "os.android.req": "Android 8.0 或更新版本",
    "os.android.note": "Android 詢問時，請允許安裝來自此來源的應用程式。如果已安裝 Jellyfesh 的非官方版本，請先解除安裝：Android 無法覆蓋安裝。",
    "os.android.unofficial": "非官方版本：使用臨時金鑰簽署，而非 Jellyfesh 自己的金鑰。之後的版本無法覆蓋安裝：請先解除安裝此版本，這會刪除它的設定和登入資訊。Android 詢問時，請允許安裝來自此來源的應用程式。", "dl.unofficial": "非官方版本",
    "privacy.title": "隱私",
    "privacy.p1": "Jellyfesh 無需帳號，沒有統計分析，也沒有追蹤。它不會向任何地方傳送關於你的音樂庫的資訊；除非你透過 Jellyfesh Pro 伺服器使用 Jellyfesh Pro 啟用碼或帳號（見下文），也不會傳送關於你的資訊。",
    "privacy.p2": "你的音樂庫、播放清單、設定與播放紀錄都儲存在你的裝置上。",
    "privacy.p3": "線上來源是你自行選擇安裝的外掛。外掛只會連線至其資訊清單中列出的伺服器（例如你自己的 Subsonic 或 Jellyfin 伺服器），且只執行你要求的操作。登入權杖儲存在系統鑰匙圈中，密碼從不儲存。",
    "privacy.p4": "非官方外掛預設關閉。在你允許它們之前，Jellyfesh 會說明一次：它們屬於非官方外掛，並可能違反所連線服務的條款。",
    "privacy.p5": "本網站不使用 Cookie、統計分析，也不載入任何第三方指令碼或字型。",
    "privacy.p6": "AI 歌詞預設在你的裝置上產生，不會傳送任何內容。語音模型只在你要求時從 Hugging Face 下載。線上模式下，歌曲的音訊會在你同意之後，使用你自己的金鑰傳送給你選擇的服務商（例如 OpenAI 或 Groq），並適用該服務商的條款與隱私權政策。",
    "privacy.p7": "從本網站下載的 Jellyfesh 在開啟「自動檢查更新」時，每天向 GitHub 檢查一次是否有新版本。應用程式商店版本由商店負責更新，在商店中的購買由 Apple、Microsoft 或 Google 處理。",
    "privacy.p8": "來源中的喜歡與播放清單來自你自己的帳號，並儲存在你的裝置上，以便離線查看；當你登出該來源或解除安裝時會被刪除。下載的歌曲以檔案形式儲存在你選擇的資料夾中，只留在你的裝置上。Jellyfesh 只在選擇串流音質與暫停下載時查看你的網路是否按流量計費，並且不會告訴任何人。",
    "privacy.p9": "AI 分類完全在你的裝置上依語言、歌手、風格和情緒為播放清單分組；關於你的歌曲、歌詞和分組的任何資訊都不會離開裝置。它的文字模型只在你要求時從 Jellyfesh 在 GitHub 上的發行版本下載一次，使用前會核對校驗碼。它記住的分組結果儲存在你的裝置上，「清除分類結果」會將其刪除。",
    "privacy.p10": "如果你輸入 Jellyfesh Pro 啟用碼，Jellyfesh 會從 GitHub 下載公開的有效啟用碼清單來檢查它：在你輸入時，以及在啟動檢查開啟期間每次開啟應用程式時。下載時不會傳送啟用碼，也不會傳送任何能識別你的資訊；檢查在你的裝置上進行。沒有啟用碼時，Jellyfesh 從不下載該清單。從 v0.1.2 起，在賣家設定好 Jellyfesh Pro 伺服器後，啟用碼會讓你的裝置登入此伺服器，使每個啟用碼不超出其裝置上限。Jellyfesh 會在你輸入啟用碼之前說明這一點；如果你的啟用碼是之前輸入的，它會先詢問你，在你同意之前不傳送任何內容。之後它會傳送啟用碼的指紋（絕不傳送啟用碼本身）、這次安裝的隨機 ID、裝置的系統和型號以及 Jellyfesh 版本，伺服器也會看到你的 IP 位址和大概位置。伺服器由賣家自己執行，在 Cloudflare 或賣家自己的電腦上：裝置資訊保存至其最後一次檢查後 90 天，IP 位址和位置保存 30 天，每個啟用碼每天的使用次數保存 90 天；「移除啟用碼」會讓裝置登出。此裝置是否已登入，可在「設定 › 延伸功能 › Jellyfesh Pro」中查看。",
    "privacy.p11": "從 v0.2.0 起，在賣家設定好 Jellyfesh Pro 伺服器後，你可以用帳號名稱和密碼登入 Jellyfesh Pro 帳號，而不必輸入啟用碼。在你登入之前，不會傳送任何內容。你的密碼絕不會離開你的裝置：登入時，Jellyfesh 用密碼產生一個金鑰，並將它與你選擇的帳號名稱一起傳送；此後只向伺服器出示為此裝置產生的隨機金鑰。伺服器保存帳號名稱、帳號是否擁有 Pro，以及如上所述的裝置資訊。你可以在「設定 › 延伸功能 › Jellyfesh Pro」中查看帳號的裝置、讓其中任何一台登出，以及刪除帳號和伺服器保存的與它有關的一切。",
    "alt.hero": "Jellyfesh Web 的「正在播放」，深色，歌詞跟隨歌曲", "alt.heroPhone": "手機上的歌詞，每行附有翻譯",
    // New in v0.2.0 (index.html, #new), with the controls of the lyrics that sing there.
    "new.eyebrow": "v0.2.0 Movement 新功能", "new.title": "介面動起來，\n歌詞唱起來。", "new.notes": "全部新內容：版本說明",
    "sing.pause": "暫停", "sing.play": "播放", "sing.anim": "動畫", "sing.lively": "活潑", "sing.calm": "平靜", "sing.off": "關閉", "sing.size": "歌詞大小", "sing.colour": "顏色", "sing.white": "白色", "sing.red": "紅色", "sing.yellow": "黃色", "sing.cyan": "青色", "sing.violet": "紫羅蘭",
    "new.move.t": "處處都有動畫", "new.move.d": "封面展開成頁面，選取標記滑向你的選擇，歌曲列彼此讓位。可選「活潑」「平靜」或「關閉」。", "ly.look.t": "歌詞外觀", "new.look.d": "歌詞頁上的「Aa」按鈕：字體和大小任你選，有 Pro 還能選粗細和顏色。",
    "new.lang.t": "你的語言", "new.lang.d": "在「設定」中選擇 English、简体中文、繁體中文或日本語，不必與系統語言相同。", "new.acc.t": "登入 Pro", "new.acc.d": "用名稱和密碼登入，代替啟用碼。密碼絕不會離開你的裝置。",
    "new.net.t": "無論你在哪裡", "new.net.d": "來源與瀏覽器一樣經過你的代理伺服器或 VPN；連線受阻時，Jellyfesh 會說明原因。", "new.models.t": "十種語音模型", "new.models.d": "供 AI 歌詞在你的裝置上使用，從小巧快速到最準確，每種都寫明所需條件。",
    "new.win.t": "Windows 版更整潔", "new.win.d": "視窗的圓角與其中的面板相配，應用程式資料夾裡只有一個程式和四個資料夾。", "new.fast.t": "長清單更流暢", "new.fast.d": "只繪製你看得見的列；資料庫裡有 50,000 首歌，下一首也會立即開始。",
    "ly.word.t": "逐字歌詞", "ly.word.d": "每個字詞隨演唱填滿並微微上浮，長音則逐個字母放大，每種效果都有自己的開關。對於只有逐行時間的歌詞，「估算逐字時間」會按音節分配時間，可能與演唱不完全一致。", "ly.look.d": "「Aa」按鈕在歌詞上方開啟選單，歌詞隨你的選擇即時變化：大小從 60% 到 200%，字體可與應用程式相同或選用裝置上的任何字體；有 Jellyfesh Pro 還能選擇字詞的粗細和顏色。",
    "des.anim.d": "頁面從你點按的地方展開，面板的內容滑向你選擇的一側，彈出的面板從按鈕處展開。一切都不必等待：新頁面從第一個畫格起就能點按。在「設定 › 外觀」中，「活潑」富有彈性，「平靜」柔和而短促，「關閉」則立即切換。減少動態效果時只有短暫的淡入淡出。",
    "pro.acc.t": "或者登入", "pro.acc.d": "在同一處點按「登入…」，輸入帳號的名稱和密碼即可。有啟用碼時，你可以自己建立帳號：帳號會保存該啟用碼，列出已登入的裝置，並可讓其中任何一部登出。", "pro.acc.fine": "從 v0.2.0 起，在賣家設定好 Jellyfesh Pro 伺服器後可用。密碼絕不會離開你的裝置，傳送的只是由它產生的金鑰。Jellyfesh 的其他功能都不需要帳號。",
    "ly.look.cap": "Jellyfesh Web 中的「歌詞外觀」，播放範例音樂。", "alt.look": "「正在播放」，歌詞旁開啟了「歌詞外觀」：大小、字體、粗細、顏色和逐字效果的開關", "pro.acc.cap": "Jellyfesh Web 中的「你的帳號」。名稱和裝置均為虛構。", "alt.account": "「你的帳號」：名稱、Pro 的狀態以及已登入的裝置，每部都有「登出」",
    "new.again": "再播放一次開場動畫",
    "ly.eyebrow": "歌詞", "ly.sample": "虛構歌曲的範例歌詞。", "ly.lead": "正在演唱的那一行逐字填滿，與你聽到的聲音相差約 10 毫秒以內；歌詞附有翻譯與羅馬拼音時一併顯示。", "ly.formats.t": "用你已有的歌詞", "ly.formats.d": "逐字或逐行：LRC、增強型 LRC、TTML 與 WebVTT，來自你的檔案和提供歌詞的來源。", "ly.bar.t": "歌詞列", "ly.bar.d": "正在演唱的那一行連同翻譯，顯示在每個頁面的播放列中。", "ly.desk.t": "桌面歌詞", "ly.desk.d": "浮在其他應用程式之上的視窗，顯示目前這一行與下一行。鎖定後，點按會穿透到下方。支援 macOS、Windows、Linux（X11）與 Chromium 核心瀏覽器。", "ly.ai.t": "AI 歌詞", "ly.ai.d": "為沒有歌詞的歌曲產生同步歌詞，為純文字歌詞加上時間軸：可在你的裝置上用開源 Whisper 模型完成，也可在線上使用你自己的 OpenAI、Groq 或自架服務的金鑰，且只在你同意傳送歌曲之後。產生的歌詞一律附有標示。", "ly.ai.web": "Jellyfesh Web 僅支援線上產生歌詞。",
    "alt.bar": "播放列：正在演唱的那一行、它的翻譯、愛心與「無損」標記",
    "pro.badge": "Pro",
    "tour.eyebrow": "資料庫", "tour.title": "你的音樂與你的服務，匯聚一處", "tour.lead": "你自己的檔案夾、你的伺服器和你使用的服務，並列在同一個資料庫中。", "tour.lib.t": "你的音樂，賞心悅目", "tour.lib.d": "來自你自己檔案夾的專輯、藝人、歌曲、播放清單、最愛與播放紀錄，檔案夾會自動保持最新。搜尋很快，簡短的中文和日文關鍵字也找得到。", "tour.src.t": "伺服器與服務，盡在一處", "tour.src.d": "Jellyfin、Navidrome 與其他 Subsonic 伺服器，以及透過官方外掛接入的 QQ 音樂、Spotify 和網易雲音樂（測試版）。每個來源都是在嚴格沙盒中執行的外掛。首次啟動時的簡短指南「管理外掛」介紹如何新增、開啟和關閉它們。來源會經過系統的代理伺服器或你輸入的代理伺服器。服務忙碌時，長清單不會中斷，而是稍等片刻，然後自動繼續載入。", "tour.disc.t": "每個來源都有探索頁", "tour.disc.d": "每個來源都會開啟它自己的探索頁：每日推薦、排行榜、新專輯與近期專輯、你的播放清單，服務提供什麼就顯示什麼。資料庫的探索頁就是首頁。", "tour.search.t": "依來源搜尋", "tour.search.d": "一次搜尋同時查詢你的資料庫和你設定好的每個來源：全部、資料庫，以及每個來源各自的分頁，包含歌曲、專輯、藝人與播放清單，並可「顯示更多」。各個來源並行回應，每個來源的歌曲一到就顯示，慢的來源也不會拖住其他來源。條款禁止混合結果的服務保有自己的分頁。", "tour.likes.t": "來自各個來源的喜歡與播放清單", "tour.likes.d": "「最愛」顯示每個已登入來源中你喜歡的歌曲、專輯和藝人；「專輯」和「藝人」在你自己的之後加上來源中你喜歡的專輯和追蹤的藝人，「播放清單」則加上它的播放清單。這些都儲存在你的裝置上，離線也能查看；「儲存為播放清單…」可以複製一份到 Jellyfesh。",
    "tour.acc.t": "一個來源，多個帳號", "tour.acc.d": "一個來源可以保留多個帳號，在來源頁面「瀏覽」旁邊的「帳號」中，或在「設定 › 來源」中切換。每個帳號都有各自的喜歡、播放清單與登入資訊。頁面末尾列出這個來源為 Jellyfesh 提供的內容。",
    "alt.home": "首頁：最近加入的專輯和最近播放的歌曲", "alt.guide": "外掛指南「管理外掛」的「新增來源」頁：Jellyfin、Navidrome 和 Subsonic，以及「略過」「返回」「繼續」", "alt.discover": "伺服器的探索頁：最近加入與最常播放", "alt.search": "來自單一來源的搜尋結果，位於它自己的分頁中", "alt.favs": "最愛：有「播放」「隨機播放」和「電台」，你自己的最愛下方是伺服器中喜歡的歌曲",
    "alt.accounts": "伺服器的頁面，「帳號」選單已開啟：兩個帳號、「新增帳號…」和「登出」",
    "for.eyebrow": "為你推薦", "for.title": "為你精選", "for.lead": "最前面是電台卡片。接著，每個提供推薦的已登入來源（例如 QQ 音樂和網易雲音樂）都會以自己的名字列出一排推薦，「因為你聽過……」則從你的資料庫和歌曲來源中，找出你最近播放的藝人的更多作品。在手機上，「為你推薦」是首頁中的一個區塊。", "for.cap": "Jellyfesh Web 中的「為你推薦」：電腦上的頁面和手機首頁中的區塊，使用範例音樂。", "alt.forYou": "為你推薦：帶有「開始電台」的電台卡片，然後是兩位藝人的「因為你聽過」推薦，包含專輯和歌曲",
    "pl.eyebrow": "播放清單", "pl.title": "你的播放清單，來自任何地方", "pl.lead": "「匯入播放清單…」可以讀取 CSV 檔案，包括其他服務匯出的檔案，並依連結、ISRC、歌名和藝人，或在你的來源中搜尋，找到每一首歌曲。找不到的歌曲會一一列出。", "pl.export.t": "匯出播放清單…", "pl.export.d": "將播放清單寫成 CSV 檔案，每首歌曲依序排列；來自你的來源的歌曲會附上來源和連結。", "pl.csv.cap": "在 Jellyfesh Web 中匯入的 CSV 播放清單，使用範例音樂。", "alt.csv": "匯入 CSV 播放清單：找到 6/8 首歌曲，並列出沒找到的兩首", "pl.ai.t": "AI 分類", "pl.ai.d": "依語言、歌手、風格或情緒為播放清單分組，然後按分組排序，或為每個分組建立一個播放清單。一切都在你的裝置上完成；它的文字模型只在你要求時下載一次，並經過校驗。", "pl.ai.web": "Jellyfesh Web 可依語言、歌手和已標註的風格分組；依情緒分組和推測風格需要使用應用程式。", "pl.ai.cap": "Jellyfesh Web 中依語言分組的播放清單，使用範例音樂。", "alt.sort": "播放清單的「分類」面板，依語言分組：英文、日文、韓文、中文和未知語言",
    "snd.eyebrow": "聲音", "snd.title": "音質看得見，也由你選擇。", "snd.lead": "播放列中的標記顯示正在播放的音質：高解析度無損、無損、高或標準。它的選單顯示音訊格式，並提供「自動」以及來源具備的各檔音質：來源提供時有「母帶」和「高解析度」，以及無損、高、標準與低。「自動」播放無損，在按流量計費的網路上則播放「高」。", "snd.info.t": "顯示簡介", "snd.info.d": "「關於這首歌」，接著是「音訊」：音質、正在解碼的格式、位元率、檔案大小和 ReplayGain，你的檔案與來源中的歌曲都一樣。", "snd.mini.t": "迷你播放器", "snd.mini.d": "封面、控制按鈕和正在演唱的那一行，顯示在浮於其他視窗之上的小視窗中：卡片、封面或橫條版面，圓角、方角或膠囊形狀，三種大小，也可以拖曳邊緣調成任意大小。按 Ctrl+M 開啟（Mac 上為 ⌥⌘M）。", "snd.edge.t": "在螢幕邊緣隱藏", "snd.edge.d": "將迷你播放器拖到螢幕邊緣後，它會滑出視線；指向邊緣的小標籤即可讓它回來。", "snd.mini.fine": "在 Android 上是子母畫面（卡片或封面），在 Jellyfesh Web 中是電腦上 Chrome、Edge 和 Firefox 的子母畫面視窗。在 Linux 上，隱藏到邊緣需要 X11。", "snd.mini.cap": "Jellyfesh Web 中的卡片、封面和橫條，使用範例音樂。",
    "alt.quality": "從播放列開啟的「串流音質」選單：自動、無損、高、標準與低", "alt.miniCard": "卡片版面的迷你播放器：封面、歌名、藝人、正在演唱的那一行和按鈕", "alt.miniCover": "封面版面的迷你播放器，歌名和按鈕顯示在封面上", "alt.miniBar": "橫條版面的迷你播放器，只有細細的一行",
    "snd.bar.t": "播放列", "snd.bar.d": "歌曲旁邊保留愛心，歌名下方的藝人與專輯可以直接開啟它們的頁面。空間不夠時，它會先收起音量和迷你播放器按鈕，而不是擠佔歌名。",
    "off.eyebrow": "離線", "off.title": "把你的伺服器帶在身邊", "off.lead": "在你自己的 Jellyfin 或 Navidrome 伺服器允許下載時，下載歌曲、專輯與播放清單，離線播放。", "off.queue.t": "不會中斷的下載", "off.queue.d": "從中斷處繼續，網路出錯後自動重試，離線時等待，也可以在按流量計費的網路上暫停。已下載的歌曲播放本機檔案，並帶有「已下載」標記。", "off.note": "Spotify 以及官方的 QQ 音樂和網易雲音樂外掛不提供下載。",
    "off.cap": "Jellyfesh Web 中歌曲選單裡的「下載」，使用範例音樂。", "alt.download": "伺服器專輯中一首歌曲的「更多」選單：接著播放、最後播放、加入播放清單…、加入最愛、下載、前往專輯、前往藝人和顯示簡介", "off.community.t": "社群外掛也能下載", "off.community.d": "非官方的 QQ 音樂和網易雲音樂外掛可以下載你的帳號本來就能播放的歌曲，前提是你在看過唯一一次警告後允許了非官方外掛。試聽片段和受保護的檔案會被拒絕，任何內容都不會被解密。",
    "des.eyebrow": "設計", "des.lead": "封面色調的極光灑滿整個空間，玻璃只用在恰當之處，「正在播放」的舞台上是大字歌詞。淺色與深色皆可，並處處遵循「減少動態效果和透明度」。", "des.art": "封面背景，淺色", "des.misty": "Misty 背景，深色",
    "alt.art": "使用封面背景的「正在播放」，淺色", "alt.misty": "使用 Misty 背景的「正在播放」，深色",
    "des.blur.t": "模糊封面", "des.blur.d": "第三種「正在播放」背景：封面本身鋪滿視窗，經過模糊與調色，無論什麼封面，文字都清晰可讀。每首歌只繪製一次，而不是逐格繪製。", "des.layout.cap": "Jellyfesh Web 中的頂端列和精簡的首頁，使用範例音樂。", "des.layout.t": "你喜歡的版面配置", "des.layout.d": "在「設定 › 外觀」中，各頁面的入口可以放在側邊欄、有搜尋欄位的頂端列或窄窄的圖示列中，首頁可以顯示橫排封面或精簡的小列。先在整個應用程式中試用，再決定保留還是復原。", "alt.layout": "頂端列下的首頁：各頁面的入口和搜尋欄位在同一列中，小列排成幾欄", "des.panel.t": "面板材質", "des.panel.d": "選單和彈出式面板預設顯示在不透明的表面上，後面的內容不會透出來。在「設定 › 外觀」中選擇「磨砂」，頁面就會隱約透過它們顯示出來。", "des.open.t": "開場動畫", "des.open.d": "Jellyfesh 載入的同時，應用程式圖示以你所選圖示的顏色，在 1.5 秒內自己畫出來。點按或按任意鍵即可結束。減少動態效果時只會淡入淡出，也可以在「設定 › 外觀」中關閉。",
    "des.cz.t": "自訂", "des.cz.d": "圓角、玻璃、極光、字體、文字大小與密度；側邊欄與首頁的順序；三種「正在播放」版面與三種播放列樣式。每項變更即時呈現。",
    "pro.t": "Jellyfesh Pro",
    "ev.eyebrow": "無所不在", "ev.title": "一個 Jellyfesh，五個應用程式", "ev.lead": "在 macOS、Windows、Linux、Android 與網頁上，同樣的位置、用詞與版面，都以同一個小巧的 Rust 核心原生繪製，並使用系統本身的選單、媒體鍵與輔助使用功能。", "ev.rows.t": "每一列都有播放、愛心和「更多」", "ev.rows.d": "每首歌曲的那一列都有播放按鈕、愛心和「更多」，按右鍵或長按即可開啟它的選單。「加入播放清單…」也能加入來源中的整張專輯或整個播放清單，播放佇列中的歌曲也能在其服務中開啟。", "ev.comments.t": "評論", "ev.comments.d": "提供評論的來源會在「正在播放」中多出一個評論面板，熱門評論在前。目前提供評論的是社群版網易雲音樂外掛。", "ev.lang.t": "四種語言", "ev.lang.d": "英文、簡體中文、繁體中文與日文，每個應用程式都支援。在「設定 › 外觀 › 語言」中選擇，不必與系統語言相同。",
    "alt.album": "一張專輯：每一列都有愛心，指標下方那一列顯示播放按鈕", "alt.homePhone": "手機上的首頁：資料庫規模之後是「為你推薦」，電台卡片在最前面，分頁列位於底部",
    "alt.albumPhone": "手機上的同一張專輯，分頁列位於底部",
    "pv.eyebrow": "隱私", "pv.lead": "無需帳號，沒有統計分析，也沒有追蹤。你的音樂庫、播放清單與播放紀錄都留在你的裝置上。", "pv.sandbox.d": "每個線上來源都是一個 WebAssembly 外掛，只能連線至其資訊清單中列出的伺服器，並受嚴格的 CPU、記憶體與時間限制。", "pv.keys.t": "登入資訊存於鑰匙圈", "pv.keys.d": "登入權杖儲存在系統鑰匙圈中，密碼從不儲存。", "pv.community.t": "非官方外掛預設關閉", "pv.community.d": "非官方外掛隨應用程式一起提供，但在你開啟「允許非官方外掛」之前一律保持關閉；開啟時會先顯示一次警告，說明它們的性質。", "pv.more": "閱讀隱私說明",
    "get.title": "取得 Jellyfesh", "get.lead": "免費提供 macOS、Windows、Linux 與 Android 版，也可以在瀏覽器中使用。", "get.version": "版本 {version}", "get.all": "全部下載、安裝說明與檢查碼",
    "fx.note": "畫面為 Jellyfesh Web 播放測試伺服器中的範例音樂。部分功能因平台和裝置而異。",
    "radio.eyebrow": "電台", "radio.title": "與你喜歡的歌相似的歌", "radio.lead": "電台從你加入最愛的一首歌開始，無論它在資料庫中還是在你的某個來源中，並不斷找到與它相似的歌。資料庫給出同一藝人、同一類型的歌；Jellyfin、Navidrome 與其他 Subsonic 伺服器，以及網易雲音樂的官方外掛（測試版），會推薦它們自己的。最愛的歌會不時回來，但不會是你剛聽過的。電台免費。", "radio.cap": "Jellyfesh Web 中的電台：正在從電台播放的播放佇列，以及手機上「最愛」中的電台，使用範例音樂。", "radio.start.t": "從最愛開始", "radio.start.d": "點按「最愛」中的「電台」，或「為你推薦」頂端的電台卡片，即可從你最愛的一首歌開始。", "radio.on.t": "正在從電台播放", "radio.on.d": "播放列和播放佇列都會這樣顯示，並提供「停止電台」。播放其他內容也會結束電台。", "radio.offline.t": "離線也能聽", "radio.offline.d": "離線時，電台只播放裝置上的歌曲；出錯的來源會暫停一段時間。", "radio.mix.t": "Spotify 不參與", "radio.mix.d": "電台只混合條款允許其歌曲與其他歌曲同在一個播放佇列、並能在 Jellyfesh 中播放的來源，因此 Spotify 不參與。",
    "alt.radioQueue": "「正在播放」的播放佇列：「正在從電台播放」和「停止電台」下方是電台找到的歌曲", "alt.favsPhone": "手機上的「最愛」：最愛的歌曲上方有「播放」「隨機播放」和「電台」", "alt.names": "「設定 › 下載」中的「檔案名稱」：依序排列的組成部分、新增部分的按鈕和預覽", "alt.qr": "「登入 Jellyfin」：Quick Connect 代碼、下方的 QR 碼和「等待核准…」", "alt.unofficial": "「設定 › 來源」：已關閉的非官方外掛上方顯示「允許非官方外掛？」警告", "alt.keys": "「自訂」中的「快捷鍵」：從「播放或暫停」到「加入最愛」，每項操作一列，並顯示其按鍵",
    "off.names.t": "檔案名稱，逐一組合", "off.names.d": "「檔案名稱」由組成部分拼成：依序排列專輯藝人、專輯、曲目編號、標題等部分，用 / 表示資料夾。用按鈕新增部分，在選單中移動或移除，儲存前預覽會顯示檔案名稱及其問題。也可以「以文字編輯」直接輸入範本。", "off.names.cap": "Jellyfesh Web「設定 › 下載」中的「檔案名稱」，使用範例資料。", "off.tags.t": "標籤、歌詞和封面", "off.tags.d": "選擇要寫入的標籤，從標題、藝人到類型、封面和歌詞；還可以將同步歌詞和專輯封面另存為每首歌旁邊的檔案。除非開啟「補上缺少的標籤」，原始檔案逐位元組保持原樣。", "off.web.t": "瀏覽器中也可以", "off.web.d": "Jellyfesh Web 也有「設定 › 下載」。在電腦上的 Chrome 和 Edge 中，「選擇資料夾…」可將歌曲按名稱分資料夾儲存到你選擇的資料夾中，歌詞和封面放在旁邊；其他瀏覽器則將每首歌儲存到瀏覽器的下載中。",
    "si.eyebrow": "登入", "si.title": "用手機登入", "si.lead": "「掃描 QR 碼登入」會顯示 Jellyfin 的 Quick Connect 代碼，並在旁邊顯示一個 QR 碼，指向已填好代碼的伺服器 Quick Connect 頁面。用手機掃描，在手機上登入你的伺服器，然後核准。", "si.fine": "你的手機必須能透過與此裝置相同的位址連線到伺服器，因此透過 localhost 連線的伺服器不會顯示 QR 碼。代碼在任何 Jellyfin 應用程式中依然可用。", "si.key.t": "Navidrome 的 API 金鑰", "si.key.d": "「輸入 API 金鑰」可以不用密碼登入 Navidrome 及其他支援 OpenSubsonic API 金鑰的伺服器；金鑰被拒絕時，會以文字說明原因。", "si.cap": "Jellyfesh Web 中的「掃描 QR 碼登入」，使用範例伺服器。", "si.unofficial.t": "非官方外掛，一個開關掌控", "si.unofficial.d": "非官方的網易雲音樂和 QQ 音樂外掛隨應用程式和 Jellyfesh Web 一起安裝，預設關閉。在「設定 › 來源」中開啟「允許非官方外掛」，會先顯示一次說明其性質的警告，然後全部啟用。關閉後全部停止，帳號保持不變。", "si.unofficial.cap": "Jellyfesh Web 中的「允許非官方外掛」及其唯一一次警告，使用範例資料。",
    "pro.title": "Pro 增加的功能", "pro.lead": "Jellyfesh 免費：資料庫、來源、電台、下載以及其他一切。Jellyfesh Pro 增加 AI 歌詞、AI 分類、自訂以及歌詞的粗細與顏色，還能讓迷你播放器在螢幕邊緣隱藏。", "pro.code.t": "輸入啟用碼", "pro.code.d": "在「設定 › 延伸功能 › Jellyfesh Pro」中，或在 Pro 關閉時 Pro 功能開啟的 Jellyfesh Pro 面板中，點按「輸入啟用碼…」即可輸入。隨後「設定」會顯示 Pro 是否已開啟，以及上次檢查啟用碼的時間。", "pro.code.fine": "Jellyfesh 會對照 GitHub 上的公開清單檢查啟用碼；檢查時不會傳送啟用碼，也不會傳送任何能識別你的資訊。從 v0.1.1 起，在賣家設定好 Jellyfesh Pro 伺服器後，輸入啟用碼會讓你的裝置登入該伺服器，以使每個啟用碼不超出其裝置上限；它會收到哪些資訊，請參閱「隱私」。如果啟用碼是之前輸入的，Jellyfesh 會先徵求你的同意，再讓裝置登入。", "pro.keys.cap": "Jellyfesh Web 中「自訂」的「快捷鍵」，使用範例音樂。", "pro.ly.d": "為沒有歌詞的歌曲產生同步歌詞，為純文字歌詞加上時間軸，在你的裝置上或使用你自己的金鑰完成。", "pro.sort.d": "依語言、歌手、風格或情緒為播放清單分組，然後按分組排序，或為每個分組建立一個播放清單。", "pro.cz.d": "圓角、玻璃及其樣式、極光、裝置上的任何字體、版面、流體背景與黑膠唱片，隨你喜歡；從「播放或暫停」到側邊欄中的每個頁面，快捷鍵也由你來定。",
    "pv.radio.t": "電台留在你的裝置上", "pv.radio.d": "電台在你的裝置上根據你最愛的歌曲選歌，只向你自己的來源查詢更多歌曲。",
    "dl.guide": "每個下載的安裝位置、如何選擇其他位置以及如何解除安裝：安裝指南",
    "file.dmg": "Jellyfesh {version} macOS 版（.dmg）", "file.pkg": "Jellyfesh {version} macOS 安裝套件（.pkg）", "file.setup": "Jellyfesh {version} Windows 安裝程式（.exe）", "file.flatpak": "Jellyfesh {version} Linux 版（Flatpak）", "file.tarball": "Jellyfesh {version} Linux 版（.tar.gz）", "file.apk": "Jellyfesh {version} Android 版（.apk）", "file.apkUnofficial": "Jellyfesh {version} Android 版，非官方版本（.apk）", "file.web": "Jellyfesh Web {version}，自行架設（.zip）", "file.community": "社群外掛 {version}（.zip）",
    "install.title": "安裝 Jellyfesh",
    "install.lead": "如何在每個系統上安裝 Jellyfesh、它的安裝位置、如何選擇其他位置，以及如何移除。你的設定和資料庫始終與應用程式分開儲存。",
    "install.macos.req": "macOS 14.2 或以上版本，以及搭載 Apple 晶片或 Intel 處理器的 Mac。", "install.macos.dmg": "磁碟映像檔（.dmg）：開啟它，將 Jellyfesh 拖到「應用程式」資料夾，或拖到你喜歡的任何資料夾。個人專屬資料夾中的「應用程式」資料夾（~/Applications）只供你使用。", "install.macos.pkg": "安裝套件（.pkg）：開啟它並依步驟操作，步驟中會顯示本指南。在「選擇目標位置」（或「安裝類型」›「更改安裝位置⋯」）中選擇「只為我安裝」（~/Applications）或「為這部電腦的所有使用者安裝」（/Applications，需要管理者密碼）。如需安裝到其他資料夾，請使用磁碟映像檔。", "install.macos.first": "如果 macOS 表示無法檢查此 App，請在「系統設定」›「隱私權與安全性」中選擇「強制打開」。尚未經過 Apple 簽署和公證的下載會在發行說明中註明。", "install.macos.remove": "如需解除安裝，將 Jellyfesh 拖到垃圾桶。你的設定和資料庫保留在 ~/Library/Application Support/Jellyfesh 中；如需一併刪除，請同時刪除該資料夾。",
    "install.windows.req": "Windows 10 版本 1809 或以上版本，以及 x64 或 Arm64 電腦。", "install.windows.setup": "執行 Jellyfesh 安裝程式。它會詢問是只為你安裝（在 %LOCALAPPDATA%\\Programs\\Jellyfesh，無需系統管理員權限）還是為所有使用者安裝（在 C:\\Program Files\\Jellyfesh，需要系統管理員許可），顯示本指南，然後讓你選擇資料夾。複製檔案前，「準備安裝」頁面會顯示該資料夾。", "install.windows.folder": "請選擇新的或空的資料夾：更新會取代 Jellyfesh 資料夾中的所有內容，因此安裝程式不接受已有其他檔案的資料夾。更新會安裝到 Jellyfesh 已在的資料夾；如需移動，請先解除安裝。", "install.windows.smartscreen": "如果尚未簽署的安裝程式出現 SmartScreen，請按「其他資訊」，再按「仍要執行」。在指令碼中，安裝程式支援 /VERYSILENT、/CURRENTUSER 或 /ALLUSERS，以及指定資料夾的 /DIR=。", "install.windows.remove": "解除安裝方法：設定 › 應用程式 › 已安裝的應用程式 › Jellyfesh › 解除安裝。你的設定和資料庫保留在 %APPDATA%\\Jellyfesh 和 %LOCALAPPDATA%\\Jellyfesh 中。",
    "install.linux.flatpak": "Flatpak（.flatpak）：用下面第一個指令安裝；GNOME 執行環境來自 Flathub，應用程式儲存在 Flatpak 自己的資料夾中。第二個指令用於解除安裝；除非加上 --delete-data，設定和資料庫會保留在 ~/.var/app/org.jellyfesh.Jellyfesh 中。", "install.linux.tarball": "tarball（.tar.gz）：解壓縮後執行 install.sh。它會顯示指南並詢問安裝位置：只為你安裝到 ~/.local（預設），為所有人安裝到 /usr/local（使用 sudo），或其他資料夾。它會把 Jellyfesh 連同圖示加入應用程式選單，並寫入解除安裝指令碼；再次執行即可就地更新。", "install.linux.needs": "tarball 需要 GTK 4.14 和 libadwaita 1.5 或以上版本以及 ALSA：Ubuntu 24.04、Debian 13、Fedora 40 或以上版本。所需套件和 glibc 版本見其 README。", "install.linux.remove": "如需解除安裝，請執行 install.sh 告訴你的解除安裝指令碼：<prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh。你的設定和資料庫保留在 ~/.local/share/jellyfesh 和 ~/.cache/jellyfesh 中。",
    "install.android.apk": "在手機上開啟 APK，Android 詢問時，請允許安裝來自此來源的應用程式。需要 Android 8.0 或以上版本。", "install.android.sd": "Jellyfesh 的安裝位置由 Android 決定。在有 SD 卡且支援的手機上，可以在 Android 設定（應用程式 › Jellyfesh › 儲存空間）中將它移到 SD 卡；取出 SD 卡期間，Jellyfesh 無法執行。", "install.android.unofficial": "標為非官方的 APK 使用為該版本臨時產生的金鑰簽署，而不是 Jellyfesh 自己的 Android 金鑰，因此之後的版本無法覆蓋安裝：請先解除安裝它，這會刪除手機上 Jellyfesh 的設定和登入資訊。", "install.android.remove": "解除安裝方法：Android 設定 › 應用程式 › Jellyfesh › 解除安裝。Android 會一併刪除它的設定和資料庫。",
    "install.web.text": "無需安裝：在本網站開啟 Jellyfesh Web，也可以加入主畫面或 Dock。你的資料庫、設定和登入資訊儲存在該瀏覽器中，清除網站資料即會刪除。網頁版 zip 是同一個應用程式，可以解壓縮到任意網頁伺服器的任意路徑。",
    "install.pro.h": "免費功能與 Jellyfesh Pro", "install.pro.free": "除 Jellyfesh Pro 外的一切都免費：你的資料庫和來源、歌詞、電台、下載、等化器以及所有設定。", "install.pro.pro": "Jellyfesh Pro 增加 AI 歌詞、AI 分類和自訂。在本網站的應用程式和 Jellyfesh Web 中，可在「設定 › 延伸功能 › Jellyfesh Pro › 輸入啟用碼…」中輸入啟用碼解鎖。App Store 和 Google Play 版在各自的商店中販售 Pro，不接受啟用碼。", "install.pro.check": "啟用碼會在你輸入時，以及在專案的啟動檢查開啟期間每次開啟應用程式時，與 GitHub 上的公開清單核對。檢查時不會傳送啟用碼，也不會傳送任何能識別你的資訊；沒有啟用碼時，不會下載任何內容。如果啟用碼需要在裝置上登入，Jellyfesh 會先詢問你。",
    "install.privacy.text": "Jellyfesh 無需帳號，沒有統計分析，也沒有追蹤：你的資料庫、設定和登入資訊都儲存在你的裝置上。什麼資訊會在何時離開裝置，請見隱私頁面。",
    "install.legal.h": "法律資訊", "install.legal.text": "授權合約、隱私權政策和銷售條款都在本網站上。在律師審閱之前，它們都是草案，任何安裝程式都不會要求你同意。", "install.legal.eula": "授權合約", "install.legal.privacy": "隱私權政策", "install.legal.terms": "銷售條款",
    "install.welcome": "每個應用程式在首次啟動時都會開啟內容相同的歡迎指南：安裝位置、免費功能、Jellyfesh Pro 的功能和解鎖方式、隱私要點以及法律資訊。「設定 › 關於 › 歡迎指南…」可以再次開啟。",
    "ly.still.t": "穩穩不動的歌詞行", "ly.still.d": "唱到某一行時，它的大小、換行和位置都不變，也沒有光暈、模糊或陰影。點按一行即可從那裡開始播放。「漸變」讓歌詞行逐漸變亮和變暗，逐字填色的邊緣也變得柔和。", "ly.tr.t": "顯示翻譯", "ly.tr.d": "歌曲的歌詞附有翻譯時，「正在播放」畫面中的按鈕可以顯示或隱藏翻譯。快捷鍵：Mac 上為 ⌥⌘T，Linux 上為 Ctrl+T，Windows 上為 Ctrl+Shift+T，Jellyfesh Web 中為 T。", "radio.explore.t": "電台延伸多遠", "radio.explore.d": "電台還會播放你最愛的歌曲所屬藝人的其他歌曲，以及與電台找到的歌曲相似的歌曲。「設定 › 播放 › 電台」中的「探索範圍」決定它延伸多遠：「熟悉」貼近你最愛的歌曲，「冒險」延伸得更遠，「均衡」介於兩者之間。",
    "off.sheet.t": "每次下載時選擇", "off.sheet.d": "點按「下載」會先開啟一個面板，依你的設定填好資料夾、音質和包含的內容，只用於這次下載。「不再詢問」會保留你的選擇並略過面板；「設定 › 下載」中的「每次詢問」可以讓它再次出現。", "off.sheet.fine": "在 Android 上，資料夾固定為 Music/Jellyfesh。Jellyfesh Web 儲存原始檔案，因此它的面板中沒有音質選項。", "des.font.t": "你自己的字體", "des.font.d": "「自訂」中的「字體」除了系統、圓體、襯線和等寬，還可以選用此裝置上安裝的任何字體，用於整個應用程式及其歌詞。Jellyfesh 不另外加入字體。",
    "des.font.web": "在 Jellyfesh Web 中，使用此裝置上的字體需要電腦上的 Chrome 或 Edge；其他瀏覽器只列出常見字體。", "des.glass.t": "玻璃樣式", "des.glass.d": "在「設定 › 外觀」中可選標準、透明、磨砂、煙灰、乳白或深邃，適用於所有玻璃表面，並以各系統自己的模糊效果和材質繪製。", "des.fluid.t": "流體", "des.fluid.d": "一種「正在播放」背景：封面的色彩化作柔和的光暈緩緩飄動，可選平靜、流暢或活潑。減少動態效果時它保持靜止，看不到「正在播放」時它會停止。", "des.vinyl.t": "黑膠唱片", "des.vinyl.d": "「正在播放」畫面中的一個按鈕可把封面變成一張黑膠唱片，封面就是它的標籤。音樂播放時它會轉動，暫停時停在原處，減少動態效果時保持靜止。",
    "ev.refresh.t": "每個頁面都能重新整理", "ev.refresh.d": "「重新整理」會越過 Jellyfesh 為保持快速而保存的內容，從資料庫和來源重新載入頁面：每個頁面都有按鈕，Mac 上按 ⌘R，Windows 上按 Ctrl+R 或 F5，Linux 上按 F5，Jellyfesh Web 中按 Shift+R，Android 上向下拉即可重新整理。", "ev.shuffle.t": "隨機播放整個清單", "ev.shuffle.d": "在來源的專輯、播放清單或最愛的歌曲上點按「隨機播放」，會先載入所有頁面（最多 5,000 首歌曲）再隨機播放；「最愛」中每個來源最愛的歌曲也有「播放」和「隨機播放」。",
    "ev.switch.t": "切換迅速", "ev.switch.d": "開啟的頁面從第一個畫格起就已就緒，移動途中也能點按。移動的只有位置、大小與不透明度，不會重繪任何繁重的內容。減少動態效果時，每次切換都只是短暫的漸變。", "ev.install.t": "安裝到你想要的位置", "ev.install.d": "macOS 安裝套件、Windows 安裝程式和 Linux tarball 會先顯示一段簡短的指南，再詢問 Jellyfesh 要安裝到哪裡。在 Windows 上，其資料夾裡只有一個程式和四個有名字的資料夾。每個應用程式首次啟動時都會開啟歡迎指南。", "pro.code.expiry": "從 v0.1.1 起，啟用碼可以有有效期限：「設定」會顯示它可使用到何時，過期後 Pro 將關閉。",
    "get.install": "安裝指南", "install.pro.server": "從 v0.1.2 起，在賣家設定好 Jellyfesh Pro 伺服器後，啟用碼會讓你的裝置登入此伺服器，使每個啟用碼不超出其裝置上限：Jellyfesh 會傳送啟用碼的指紋（絕不傳送啟用碼本身）、這次安裝的隨機 ID、裝置的系統和型號以及 Jellyfesh 版本，伺服器也會看到你的 IP 位址和大概位置。如果你的啟用碼是之前輸入的，Jellyfesh 會先詢問你。所有版本的啟用碼都可以有有效期限。",
  },
  ja: {
    "nav.home": "ホーム", "nav.download": "ダウンロード", "nav.privacy": "プライバシー",
    "hero.title": "上品で、とても軽い音楽プレーヤー",
    "hero.sub": "ローカルもオンラインも。歌詞は一語ずつ寄り添います。macOS、Windows、Linux、Android、Web に対応。",
    "hero.download": "ダウンロード", "hero.notes": "新機能",
    "hero.web": "Jellyfesh Web を開く", "hero.downloadFor": "{os} 版をダウンロード", "hero.sample": "サンプル音楽を再生中の Jellyfesh Web。",
    "hero.film": "映像を見る",
    "film.eyebrow": "映像", "film.title": "3 分で見る v0.1.1 Refrain", "film.caption": "画面はシミュレーションで、内容はサンプルです。v{version} 向けに制作しました。一部の機能はプラットフォームやデバイスによって異なります。", "film.play": "映像を再生", "film.download": "映像をダウンロード（MP4、{size}）",
    "films.title": "映像", "films.lead": "Jellyfesh の映像を新しい順に並べています。どの映像も制作時のバージョンを紹介しているため、以前のものは現在の Jellyfesh と異なるところがあります。", "films.earlier": "これまでの映像", "films.all": "すべての映像", "films.v011.d": "くっきりした歌詞と回るレコード、デバイスにある好きなフォント、6 種類のガラス、さらに広がるラジオ、ダウンロードのシート、AI 歌詞、AI 分類など、たくさんの機能を 1 本の映像で。", "films.v010.d": "ラジオ、スマートフォンからのサインイン、思いどおりのダウンロード、AI 歌詞、カスタマイズ、AI 分類、Jellyfesh Pro を 1 本の映像で。", "films.v007.d": "AI 歌詞、歌詞バー、デスクトップ歌詞、カスタマイズ、発見ページ、「情報を見る」、コメントを 70 秒で。", "films.v007.note": "映像では Jellyfesh Pro が無料とされていますが、これはベータ期間中のことです。v0.1.0 からは、コードで Pro を有効にします。",
    "features.title": "聴くためにつくられました",
    "features.lead": "小さな Rust コアがすべてを担い、各システムにはネイティブのアプリを。",
    "f1.t": "一語一語、ぴったりに", "f1.d": "翻訳とローマ字付きの逐語歌詞を、聴こえる音に合わせて表示します。",
    "f2.t": "アルバムをひとつながりで", "f2.d": "ギャップレス再生、クロスフェード、ReplayGain、10 バンドのイコライザー、必要なときだけ働くリミッター。",
    "f3.t": "あなたのサーバーを、サンドボックスで", "f3.d": "オンラインのソースは厳格なサンドボックス内のプラグイン。まずは Subsonic、Navidrome、Jellyfin に対応します。",
    "f4.t": "軽く、速く", "f4.d": "ひとつの Rust コアの上にネイティブアプリ。長いリストはインデックスから読み込み、ジャケットはほかの処理を止めずに作り、ソースの発見ページは前回の内容をすぐに表示してから更新します。画面が動かないときは、何も描きません。",
    "f5.t": "色はジャケットから", "f5.d": "テーマはアートワークに合わせて変わり、文字はどこでも読みやすいまま。",
    "f6.t": "プライバシーを第一に", "f6.d": "アカウント不要、トラッキングなし。ライブラリはあなたのデバイスに。",
    "shots.title": "ひと足先に", "shots.lead": "Linux 版の Jellyfesh と Jellyfesh Web。再生しているのは架空のサンプル音楽です。",
    "footer.rights": "© 2026 Jellyfesh. All rights reserved.", "footer.notices": "サードパーティのライセンス", "footer.legal": "法的情報", "footer.source": "ソース",
    "dl.title": "Jellyfesh をダウンロード",
    "dl.lead": "バージョン {version}：システムごとのダウンロードです。インストール方法は各システムの下に記載しています。",
    "dl.forYou": "このデバイス向け", "dl.soon": "近日公開",
    "dl.soonNote": "このリリースにはまだ含まれていません。",
    "dl.verify": "sha256sum（Linux）、shasum -a 256（macOS）、Get-FileHash（Windows）で、表示されている SHA-256 と照合できます。",
    "dl.community": "コミュニティプラグイン", "dl.community.req": "上記アプリ向けの非公式 NetEase Cloud Music・QQ Music プラグイン",
    "dl.community.note": "ここにあるアプリにはすでに含まれていて、「非公式プラグインを許可」をオンにするまではオフのままです。入れ直すときは、展開して README を読んでから、「設定 → ソース → ファイルからインストール…」で追加してください。",
    "dl.web": "Web 版", "dl.web.req": "ブラウザで使えます：最新の Chrome・Edge・Firefox・Safari · Subsonic・Navidrome・Jellyfin サーバー向け",
    "dl.web.note": "インストールは不要です。ホーム画面や Dock に追加することもできます。zip は同じアプリで、自分のサーバーの隣でホストするためのものです。",
    "dl.unavailable": "ダウンロード一覧を読み込めませんでした。ファイルからではなく、ウェブサイトからこのページを開いてください。",
    "os.macos": "macOS", "os.macos.req": "macOS 14.2 以降 · Apple シリコンと Intel",
    "os.macos.note": "ディスクイメージを開き、Jellyfesh を「アプリケーション」フォルダか好きなフォルダにドラッグしてください。インストーラパッケージを開いて、インストール先を選ぶこともできます。macOS がアプリを確認できないと表示した場合は、「システム設定 → プライバシーとセキュリティ」で開くことを許可してください。",
    "os.windows": "Windows", "os.windows.req": "Windows 10（1809）以降 · x64 と Arm64",
    "os.windows.note": "セットアップを実行すると、管理者権限なしで自分だけに、またはすべてのユーザー向けに、選んだフォルダへ Jellyfesh がインストールされます。SmartScreen が表示されたら「詳細情報」→「実行」を選んでください。",
    "os.linux": "Linux", "os.linux.req": "Flatpak が使えるディストリビューション、または GTK 4.14 と libadwaita 1.5 がある環境で tarball · x86_64",
    "os.linux.note": "Flatpak：flatpak install --user にファイル名を付けてインストールします。GNOME ランタイムは Flathub から入ります。tarball：展開して ./install.sh を実行すると、インストール先を尋ねます。",
    "os.android": "Android", "os.android.req": "Android 8.0 以降",
    "os.android.note": "Android に確認されたら、このソースからのインストールを許可してください。Jellyfesh の非公式ビルドが入っている場合は、先にアンインストールしてください。Android はその上にインストールできません。",
    "os.android.unofficial": "非公式ビルドです。Jellyfesh 自身の鍵ではなく、一時的な鍵で署名されています。今後のバージョンは上書きインストールできないため、先にこのバージョンをアンインストールしてください（設定とサインイン情報は削除されます）。Android に確認されたら、このソースからのインストールを許可してください。", "dl.unofficial": "非公式ビルド",
    "privacy.title": "プライバシー",
    "privacy.p1": "Jellyfesh にアカウントは必要なく、解析もトラッキングもありません。ライブラリに関する情報はどこにも送信せず、あなたに関する情報も、Jellyfesh Pro のコードやアカウントを Jellyfesh Pro サーバーで使わない限り送信しません（下記）。",
    "privacy.p2": "ライブラリ、プレイリスト、設定、再生履歴はあなたのデバイスに保存されます。",
    "privacy.p3": "オンラインのソースは、あなたが選んでインストールするプラグインです。プラグインはマニフェストに記載されたサーバー（あなたの Subsonic や Jellyfin サーバーなど）にだけ、頼まれたことのためにだけ接続します。サインインのトークンはシステムのキーチェーンに保管され、パスワードは保存されません。",
    "privacy.p4": "非公式プラグインは初期状態でオフです。許可する前に一度だけ、非公式であり、接続先のサービスの規約に反する可能性があることを説明します。",
    "privacy.p5": "このウェブサイトは Cookie、解析、サードパーティのスクリプトやフォントを使用しません。",
    "privacy.p6": "AI 歌詞は標準ではデバイス上で歌詞を作り、何も外部に送りません。音声モデルは、あなたが求めたときだけ Hugging Face からダウンロードされます。オンラインモードでは、あなたが同意した後にだけ、曲の音声があなた自身のキーで、あなたが選んだプロバイダー（OpenAI や Groq など）に送られます。そのプロバイダーの規約とプライバシーポリシーが適用されます。",
    "privacy.p7": "このウェブサイトからダウンロードした Jellyfesh は、「アップデートを自動的に確認」がオンのとき、1 日に 1 回 GitHub で新しいバージョンを確認します。ストア版はストアが更新し、ストアでの購入は Apple、Microsoft、Google が処理します。",
    "privacy.p8": "ソースの「いいね」とプレイリストはあなた自身のアカウントから取得し、オフラインでも表示できるようデバイスに保存します。そのソースからサインアウトするか、アンインストールすると削除されます。ダウンロードした曲は、あなたが選んだフォルダーにファイルとして保存され、デバイスの外には出ません。Jellyfesh は、ストリーミングの音質を選ぶときとダウンロードを一時停止するときだけ、接続が従量制かどうかを確認し、その情報を誰にも送りません。",
    "privacy.p9": "AI 分類は、プレイリストを言語・歌手・スタイル・ムードでグループ分けする処理をすべてデバイス上で行います。曲や歌詞、グループに関する情報がデバイスの外に出ることはありません。テキストモデルは、あなたが求めたときに一度だけ GitHub 上の Jellyfesh のリリースからダウンロードされ、使う前にチェックサムが確認されます。記憶したグループはデバイスに保存され、「分類結果を消去」で削除できます。",
    "privacy.p10": "Jellyfesh Pro のコードを入力すると、Jellyfesh はそれを確認するために、有効なコードの公開一覧を GitHub からダウンロードします。入力したときと、起動時の確認がオンの間はアプリを開くたびに行います。ダウンロードではコードも、あなたを識別する情報も送信せず、確認はデバイス上で行われます。コードがなければ、Jellyfesh がこの一覧をダウンロードすることはありません。v0.1.2 以降、販売者が Jellyfesh Pro サーバーを用意した後は、コードを入力するとデバイスがそのサーバーにサインインし、各コードをデバイスの上限内に保ちます。Jellyfesh はコードを入力する前にそのことを知らせます。以前に入力したコードの場合は先に確認し、同意するまで何も送信しません。その後、コードの指紋（コードそのものは送りません）、インストールごとのランダムな ID、デバイスのシステムとモデル、Jellyfesh のバージョンを送信し、サーバーには IP アドレスとおおよその場所がわかります。サーバーは販売者自身のもので、Cloudflare または販売者のコンピューターで動いています。デバイスの情報は最後の確認から 90 日後まで、IP アドレスと場所は 30 日間、各コードの 1 日ごとの使用回数は 90 日間保存します。「コードを削除」でデバイスはサインアウトします。このデバイスがサインインしているかどうかは「設定 › 拡張機能 › Jellyfesh Pro」に表示されます。",
    "privacy.p11": "v0.2.0 以降、販売者が Jellyfesh Pro サーバーを用意した後は、コードを入力する代わりに、アカウント名とパスワードで Jellyfesh Pro のアカウントにサインインできます。サインインするまでは何も送信しません。パスワードがデバイスの外に出ることはありません。サインインのときに、Jellyfesh がパスワードから作った鍵を、選んだアカウント名とともに送信します。その後は、このデバイスのために作ったランダムな鍵だけをサーバーに示します。サーバーは、アカウント名、Pro の有無、上記のデバイスの情報を保存します。「設定 › 拡張機能 › Jellyfesh Pro」で、アカウントのデバイスを確認し、どのデバイスもサインアウトでき、アカウントをサーバーに保存された情報とともに削除できます。",
    "alt.hero": "Jellyfesh Web の再生中画面（ダーク）。歌詞が曲に合わせて進みます", "alt.heroPhone": "スマートフォンの歌詞。各行に訳が付いています",
    // New in v0.2.0 (index.html, #new), with the controls of the lyrics that sing there.
    "new.eyebrow": "v0.2.0 Movement の新機能", "new.title": "画面が動き出し、\n言葉が歌い出す。", "new.notes": "新機能のすべて：リリースノート",
    "sing.pause": "一時停止", "sing.play": "再生", "sing.anim": "アニメーション", "sing.lively": "軽快", "sing.calm": "穏やか", "sing.off": "オフ", "sing.size": "歌詞のサイズ", "sing.colour": "カラー", "sing.white": "ホワイト", "sing.red": "レッド", "sing.yellow": "イエロー", "sing.cyan": "シアン", "sing.violet": "バイオレット",
    "new.move.t": "すべてが動く", "new.move.d": "カバーが広がってページになり、印は選んだところへすべり、行は場所を空けます。「軽快」「穏やか」「オフ」から選べます。", "ly.look.t": "歌詞の見た目", "new.look.d": "歌詞の画面の「Aa」ボタンで、フォントもサイズも自由に。Pro なら太さとカラーも選べます。",
    "new.lang.t": "好きな言語で", "new.lang.d": "English、简体中文、繁體中文、日本語を「設定」で選べます。システムの言語と同じでなくてもかまいません。", "new.acc.t": "Pro にサインイン", "new.acc.d": "コードの代わりに、名前とパスワードで。パスワードがデバイスの外に出ることはありません。",
    "new.net.t": "どこにいても", "new.net.d": "ソースは、ブラウザと同じようにプロキシや VPN を通ります。つながらないときは、何が妨げているかをお知らせします。", "new.models.t": "10 種類の音声モデル", "new.models.d": "デバイス上の AI 歌詞に。小さくて速いものから最も正確なものまで、必要な条件も示します。",
    "new.win.t": "Windows 版をすっきりと", "new.win.d": "ウインドウの角が中のパネルに揃い、アプリのフォルダはプログラム 1 つとフォルダ 4 つだけになりました。", "new.fast.t": "長いリストも速く", "new.fast.d": "描くのは見えている行だけ。5 万曲のライブラリでも、次の曲がすぐに始まります。",
    "ly.word.t": "一語ずつ", "ly.word.d": "言葉は歌に合わせて満ちて少し浮き上がり、長く伸ばす音は一文字ずつ大きくなります。効果はそれぞれオン・オフできます。行にしか時刻がない歌詞は、「言葉のタイミングを推定」が音節をもとに割り振ります。歌と合わないこともあります。", "ly.look.d": "「Aa」ボタンで歌詞の上にメニューが開き、選ぶたびに歌詞が変わります。サイズは 60 % から 200 % まで、フォントはアプリと同じものかデバイスにあるものを。Jellyfesh Pro なら言葉の太さとカラーも選べます。",
    "des.anim.d": "ページはクリックした場所から現れ、パネルは選んだ側へすべり、シートはボタンから広がります。待たされることはなく、新しいページは最初のフレームからクリックできます。「設定 › 外観」で、「軽快」は弾むように、「穏やか」はやわらかく短く、「オフ」はすべてを一度に切り替えます。動きを減らす設定では、短いフェードだけになります。",
    "pro.acc.t": "またはサインイン", "pro.acc.d": "同じ場所の「サインイン…」に、アカウントの名前とパスワードを入力します。コードがあれば自分でアカウントを作成できます。コードはそのアカウントに入り、サインイン中のデバイスを一覧で見て、どれでもサインアウトできます。", "pro.acc.fine": "v0.2.0 以降、販売者が Jellyfesh Pro サーバーを用意した後に使えます。パスワードがデバイスの外に出ることはなく、送るのはそこから作った鍵だけです。Jellyfesh のほかの機能にアカウントは要りません。",
    "ly.look.cap": "Jellyfesh Web の「歌詞の見た目」。サンプル音楽を再生中。", "alt.look": "再生中の画面。歌詞の横に「歌詞の見た目」が開き、サイズ、フォント、太さ、カラー、言葉の動きのスイッチが並んでいる", "pro.acc.cap": "Jellyfesh Web の「アカウント」。名前とデバイスは架空のものです。", "alt.account": "「アカウント」：名前、Pro の状態、サインイン中のデバイス。それぞれに「サインアウト」がある",
    "new.again": "オープニングをもう一度再生",
    "ly.eyebrow": "歌詞", "ly.sample": "架空の曲のサンプル歌詞です。", "ly.lead": "歌っている行が一語ずつ満ちていきます。聴こえる音とのずれは約 10 ミリ秒以内。歌詞に訳やローマ字があれば一緒に表示します。", "ly.formats.t": "手持ちの歌詞をそのまま", "ly.formats.d": "語ごとのタイミングでも行ごとでも。LRC、拡張 LRC、TTML、WebVTT に対応し、ファイルからも、歌詞を提供するソースからも読み込みます。", "ly.bar.t": "歌詞バー", "ly.bar.d": "歌っている行を訳と一緒に、どのページでもプレーヤーバーに表示します。", "ly.desk.t": "デスクトップ歌詞", "ly.desk.d": "ほかのアプリの上に浮かぶウインドウに、今の行と次の行を表示します。ロックすると、クリックは下のアプリに届きます。macOS、Windows、Linux（X11）、Chromium 系ブラウザに対応。", "ly.ai.t": "AI 歌詞", "ly.ai.d": "歌詞のない曲には同期歌詞を、テキストだけの歌詞にはタイミングを付けます。オープンな Whisper モデルを使ってデバイス上で、またはあなた自身の OpenAI・Groq・セルフホストのキーを使ってオンラインで。曲を送るのは、あなたが同意したときだけです。作成した歌詞には必ずその旨が表示されます。", "ly.ai.web": "Jellyfesh Web ではオンラインでのみ作成できます。",
    "alt.bar": "プレーヤーバー。歌っている行とその訳、ハート、「ロスレス」のバッジ",
    "pro.badge": "Pro",
    "tour.eyebrow": "ライブラリ", "tour.title": "あなたの音楽と、あなたのサービスを、ひとつに", "tour.lead": "自分のフォルダも、自分のサーバーも、使っているサービスも、ひとつのライブラリに並びます。", "tour.lib.t": "あなたの音楽を、美しく", "tour.lib.d": "自分のフォルダのアルバム、アーティスト、曲、プレイリスト、お気に入り、再生履歴。フォルダは自動で最新に保たれます。検索は速く、短い日本語や中国語でも見つかります。", "tour.src.t": "サーバーもサービスも、ひとつの場所に", "tour.src.d": "Jellyfin、Navidrome などの Subsonic サーバー、そして公式プラグインで QQ Music、Spotify、NetEase Cloud Music（ベータ）。どのソースも厳格なサンドボックス内のプラグインです。初回の起動時に開く短いガイド「プラグインの管理」で、追加やオン・オフの方法がわかります。ソースは、システムのプロキシか入力したプロキシを通ります。サービスが混み合っていても長いリストは途切れず、待ってから自動で続きを読み込みます。", "tour.disc.t": "どのソースにも発見ページ", "tour.disc.d": "ソースを選ぶと、そのソースの発見ページが開きます。デイリーのおすすめ、チャート、新着や最近のアルバム、あなたのプレイリストなど、サービスが提供するものを。ライブラリの発見ページはホームです。", "tour.search.t": "ソースごとに検索", "tour.search.d": "一度の検索で、ライブラリと設定済みのすべてのソースに問い合わせます。「すべて」「ライブラリ」とソースごとのタブに、曲・アルバム・アーティスト・プレイリストと「さらに表示」。ソースは並行して応答し、各ソースの曲は届いたそばから表示されるので、遅いソースがほかを待たせることはありません。結果を混ぜることを規約で禁じているサービスは、専用のタブに分かれます。", "tour.likes.t": "ソースの「いいね」とプレイリストも", "tour.likes.d": "「お気に入り」には、サインイン中のソースで「いいね」した曲・アルバム・アーティストを表示します。「アルバム」と「アーティスト」には自分のものに続けて「いいね」したアルバムとフォロー中のアーティストが、「プレイリスト」にはそのプレイリストが加わります。どれもデバイスに保存されるのでオフラインでも見られ、「プレイリストとして保存…」で Jellyfesh にコピーできます。",
    "tour.acc.t": "ひとつのソースに、複数のアカウント", "tour.acc.d": "ひとつのソースに複数のアカウントを置き、ソースのページの「ブラウズ」の隣にある「アカウント」か、「設定 › ソース」で切り替えられます。「いいね」、プレイリスト、サインインはアカウントごとに分かれています。ページの最後には、そのソースが Jellyfesh に提供するものが並びます。",
    "alt.home": "ホーム。最近追加したアルバムと最近再生した曲", "alt.guide": "プラグインガイド「プラグインの管理」の「ソースを追加」。Jellyfin、Navidrome、Subsonic と、「スキップ」「戻る」「続ける」", "alt.discover": "サーバーの発見ページ。最近追加したものとよく再生されるもの", "alt.search": "ひとつのソースの検索結果を、そのソースのタブに表示", "alt.favs": "お気に入り。「再生」「シャッフル」「ラジオ」と、自分のお気に入りの下に、サーバーで「いいね」した曲",
    "alt.accounts": "サーバーのページで「アカウント」メニューを開いたところ。2 つのアカウント、「アカウントを追加…」、「サインアウト」",
    "for.eyebrow": "あなたへのおすすめ", "for.title": "あなたのための選曲", "for.lead": "先頭はラジオのカード。続いて、おすすめを提供するサインイン中のソース（QQ Music や NetEase Cloud Music など）が、それぞれの名前でおすすめを一列に並べ、「… を再生したあなたへ」の列が、最近再生したアーティストのほかの作品をライブラリとその曲のソースから集めます。スマートフォンでは、「あなたへのおすすめ」はホームの一部です。", "for.cap": "Jellyfesh Web の「あなたへのおすすめ」。パソコンのページとスマートフォンのホーム（サンプル音楽）。", "alt.forYou": "あなたへのおすすめ。「ラジオを開始」のあるラジオのカード、続いて 2 組のアーティストの「再生したあなたへ」の列に、アルバムと曲",
    "pl.eyebrow": "プレイリスト", "pl.title": "プレイリストを、どこからでも", "pl.lead": "「プレイリストを読み込む…」は、ほかのサービスから書き出したものも含めて CSV ファイルを読み込み、リンク、ISRC、曲名とアーティスト、またはソースの検索で、1 曲ずつ見つけます。見つからなかった曲は一覧で表示します。", "pl.export.t": "プレイリストを書き出す…", "pl.export.d": "プレイリストを CSV として書き出します。すべての曲を順番どおりに、ソースの曲にはそのソースとリンクを添えて。", "pl.csv.cap": "Jellyfesh Web で読み込んだ CSV のプレイリスト（サンプル音楽）。", "alt.csv": "CSV のプレイリストの読み込み。8 曲中 6 曲が見つかり、見つからなかった 2 曲を表示", "pl.ai.t": "AI 分類", "pl.ai.d": "プレイリストを言語、歌手、スタイル、ムードでグループ分けし、グループごとに並べ替えたり、グループごとにプレイリストを作ったりできます。処理はすべてデバイス上で行われ、テキストモデルは、あなたが求めたときに一度だけダウンロードされ、確認されます。", "pl.ai.web": "Jellyfesh Web では言語、歌手、タグ付きのスタイルでグループ分けできます。ムードでのグループ分けとスタイルの推測にはアプリが必要です。", "pl.ai.cap": "Jellyfesh Web で言語ごとにグループ分けしたプレイリスト（サンプル音楽）。", "alt.sort": "プレイリストの「分類」シート。言語でグループ分け：英語、日本語、韓国語、中国語、不明な言語",
    "snd.eyebrow": "サウンド", "snd.title": "音質が見える。選べる。", "snd.lead": "プレーヤーバーのバッジが、再生中の音質を表示します：ハイレゾロスレス、ロスレス、高、標準。メニューにはフォーマットが表示され、「自動」と、ソースが持つ品質から選べます：ソースが提供していればマスターとハイレゾ、そしてロスレス・高・標準・低。「自動」はロスレスで、従量制の接続では「高」で再生します。", "snd.info.t": "情報を見る", "snd.info.d": "「この曲について」と「オーディオ」：音質、デコード中のフォーマット、ビットレート、サイズ、ReplayGain。手持ちのファイルでも、ソースの曲でも。", "snd.mini.t": "ミニプレーヤー", "snd.mini.d": "ジャケット、操作ボタン、歌っている行を、ほかのウインドウの上の小さなウインドウに。レイアウトはカード、ジャケット、バー、形は角丸、四角、カプセル。大きさは 3 つのほか、端をドラッグして好きな大きさに。Ctrl+M で開きます（Mac では ⌥⌘M）。", "snd.edge.t": "画面の端に隠す", "snd.edge.d": "画面の端までドラッグすると、ミニプレーヤーは隠れます。端に残るつまみにポインタを合わせると戻ります。", "snd.mini.fine": "Android ではピクチャー・イン・ピクチャー（カードかジャケット）、Jellyfesh Web ではパソコンの Chrome、Edge、Firefox のピクチャー・イン・ピクチャーウインドウになります。Linux で端に隠すには X11 が必要です。", "snd.mini.cap": "Jellyfesh Web のカード、ジャケット、バー（サンプル音楽）。",
    "alt.quality": "プレーヤーバーから開いた「ストリーミング品質」メニュー：自動、ロスレス、高、標準、低", "alt.miniCard": "カードのミニプレーヤー。ジャケット、曲名、アーティスト、歌っている行、操作ボタン", "alt.miniCover": "ジャケットのミニプレーヤー。曲名と操作ボタンがジャケットに重なっています", "alt.miniBar": "バーのミニプレーヤー。細い 1 行の表示",
    "snd.bar.t": "プレーヤーバー", "snd.bar.d": "曲の隣にハートがあり、曲名の下のアーティストとアルバムを選ぶとそれぞれのページが開きます。幅が足りないときは、曲名を削る前に、音量とミニプレーヤーのボタンを畳みます。",
    "off.eyebrow": "オフライン", "off.title": "サーバーを持ち歩こう", "off.lead": "自分の Jellyfin や Navidrome サーバーがダウンロードを許可していれば、曲・アルバム・プレイリストをダウンロードしてオフラインで再生できます。", "off.queue.t": "止まらないダウンロード", "off.queue.d": "中断したところから再開し、ネットワークのエラー後は再試行し、オフラインの間は待機します。従量制の接続では一時停止もできます。ダウンロードした曲はそのファイルを再生し、「ダウンロード済み」の印が付きます。", "off.note": "Spotify と、公式の QQ Music・NetEase Cloud Music プラグインはダウンロードに対応していません。",
    "off.cap": "Jellyfesh Web の曲のメニューにある「ダウンロード」（サンプル音楽）。", "alt.download": "サーバーのアルバムで曲の「その他」メニューを開いたところ。次に再生、最後に再生、プレイリストに追加…、お気に入りに追加、ダウンロード、アルバムへ移動、アーティストへ移動、情報を見る", "off.community.t": "コミュニティプラグインからも", "off.community.d": "非公式の QQ Music・NetEase Cloud Music プラグインでは、アカウントですでに再生できる曲をダウンロードできます。一度だけ表示される警告を読んで、非公式プラグインを許可してからです。試聴用の音源や保護されたファイルは受け付けず、何かを復号することも一切ありません。",
    "des.eyebrow": "デザイン", "des.lead": "アートワークの色相のオーロラが部屋を満たし、ガラスは必要なところだけに。再生中の画面には大きな歌詞。ライトとダークに対応し、「動きと透明度を減らす」をどこでも尊重します。", "des.art": "アートワーク背景、ライト", "des.misty": "Misty 背景、ダーク",
    "alt.art": "アートワーク背景の再生中画面（ライト）", "alt.misty": "Misty 背景の再生中画面（ダーク）",
    "des.blur.t": "ぼかしジャケット", "des.blur.d": "再生中の画面の 3 つめの背景。ジャケットそのものがウインドウいっぱいに広がり、ぼかしと色調の調整で、どんなジャケットでも文字が読みやすいままです。描くのは曲ごとに一度だけで、フレームごとには描きません。", "des.layout.cap": "Jellyfesh Web のトップバーとコンパクトなホーム（サンプル音楽）。", "des.layout.t": "好みのレイアウト", "des.layout.d": "「設定 › 外観」で、各画面への入口をサイドバー、検索欄のあるトップバー、細いアイコンレールから選べます。ホームはジャケットが並ぶシェルフか、小さな行のコンパクトに。アプリ全体で試してから、そのままにするか元に戻すかを決められます。", "alt.layout": "トップバーの下のホーム。入口と検索欄が 1 本のバーに並び、小さな行が列になっています", "des.panel.t": "パネルの素材", "des.panel.d": "メニューやポップオーバーは不透明な面に開くので、後ろが透けて見えることはありません。「設定 › 外観」で「すりガラス」を選ぶと、ページがうっすら透けて見えます。", "des.open.t": "オープニング", "des.open.d": "Jellyfesh が読み込まれる間に、アプリのアイコンが、選んだアイコンの色で 1.5 秒かけて描かれます。クリックかキーで終わります。動きを減らす設定ではフェードだけになり、「設定 › 外観」の「オープニングアニメーション」でオフにできます。",
    "des.cz.t": "カスタマイズ", "des.cz.d": "角の丸み、ガラス、オーロラ、書体、文字サイズ、密度。サイドバーとホームの並び順。3 つの再生中レイアウトと 3 つのプレーヤーバーのスタイル。変更はその場で反映されます。",
    "pro.t": "Jellyfesh Pro",
    "ev.eyebrow": "どこでも", "ev.title": "ひとつの Jellyfesh、5 つのアプリ", "ev.lead": "macOS、Windows、Linux、Android、Web で、同じ場所、同じ言葉、同じレイアウト。どれもひとつの小さな Rust コアの上にネイティブで描かれ、システムのメニュー、メディアキー、アクセシビリティをそのまま使います。", "ev.rows.t": "どの行にも再生、ハート、「その他」", "ev.rows.d": "曲の行にはどれも再生ボタン、ハート、「その他」があり、右クリックか長押しでメニューが開きます。「プレイリストに追加…」ではソースのアルバムやプレイリストもまるごと追加でき、キューの曲はそのサービスで開けます。", "ev.comments.t": "コメント", "ev.comments.d": "コメントがあるソースでは、再生中画面にコメントのパネルが加わり、人気のコメントから表示します。現在はコミュニティ製の NetEase Cloud Music プラグインが対応しています。", "ev.lang.t": "4 つの言語", "ev.lang.d": "英語、簡体字中国語、繁体字中国語、日本語に、すべてのアプリで対応しています。「設定 › 外観 › 言語」で、システムとは別に選べます。",
    "alt.album": "アルバム。どの行にもハートがあり、ポインタの下の行に再生ボタン", "alt.homePhone": "スマートフォンのホーム。ライブラリの曲数の下に「あなたへのおすすめ」、先頭にラジオのカード、下部にタブ",
    "alt.albumPhone": "スマートフォンで見た同じアルバム。下部にタブ",
    "pv.eyebrow": "プライバシー", "pv.lead": "アカウント不要、解析なし、トラッキングなし。ライブラリ、プレイリスト、再生履歴はあなたのデバイスに残ります。", "pv.sandbox.d": "オンラインのソースはどれも WebAssembly プラグインで、マニフェストに記載されたサーバーにしか接続できず、CPU・メモリ・時間にも厳しい制限があります。", "pv.keys.t": "サインインはキーチェーンに", "pv.keys.d": "サインインのトークンはシステムのキーチェーンに保管され、パスワードは保存されません。", "pv.community.t": "非公式プラグインはオフのまま", "pv.community.d": "非公式のプラグインはアプリに含まれていますが、「非公式プラグインを許可」をオンにするまではオフのままです。オンにするときに一度だけ、その性質を説明する警告が表示されます。", "pv.more": "プライバシーについて読む",
    "get.title": "Jellyfesh を入手", "get.lead": "macOS、Windows、Linux、Android 向けに無料。ブラウザでも使えます。", "get.version": "バージョン {version}", "get.all": "すべてのダウンロード、インストール方法、チェックサム",
    "fx.note": "画面はテスト用サーバーのサンプル音楽を再生する Jellyfesh Web です。一部の機能はプラットフォームやデバイスによって異なります。",
    "radio.eyebrow": "ラジオ", "radio.title": "好きな曲に似た曲を", "radio.lead": "ラジオは、ライブラリやソースでお気に入りにした曲から始まり、それに似た曲を次々に見つけます。ライブラリからは同じアーティストや同じジャンルの曲を、Jellyfin、Navidrome などの Subsonic サーバーと NetEase Cloud Music の公式プラグイン（ベータ）からは、それぞれがすすめる曲を。お気に入りの曲もときどき戻ってきますが、聴いたばかりの曲は流れません。ラジオは無料です。", "radio.cap": "Jellyfesh Web のラジオ。ラジオから再生中のキューと、スマートフォンの「お気に入り」にあるラジオ（サンプル音楽）。", "radio.start.t": "お気に入りから始める", "radio.start.d": "「お気に入り」の「ラジオ」か、「あなたへのおすすめ」の先頭にあるラジオのカードから、お気に入りの曲をもとに始まります。", "radio.on.t": "ラジオから再生中", "radio.on.d": "プレーヤーバーとキューにそう表示され、「ラジオを停止」で止められます。ほかの曲を再生しても終わります。", "radio.offline.t": "オフラインでも", "radio.offline.d": "オフラインのときは、デバイスにある曲だけで続けます。うまく応答しないソースは、しばらく休ませます。", "radio.mix.t": "Spotify は加わりません", "radio.mix.d": "ラジオが混ぜるのは、ほかの曲と同じキューに並べることを規約が認め、Jellyfesh で再生できるソースの曲だけです。そのため Spotify は加わりません。",
    "alt.radioQueue": "再生中画面のキュー。「ラジオから再生中」と「ラジオを停止」の下に、ラジオが見つけた曲", "alt.favsPhone": "スマートフォンの「お気に入り」。お気に入りの曲の上に「再生」「シャッフル」「ラジオ」", "alt.names": "「設定 › ダウンロード」の「ファイル名」。順に並んだ要素、要素を追加するボタン、プレビュー", "alt.qr": "「Jellyfin にサインイン」。Quick Connect のコード、その下の QR コード、「承認を待っています…」", "alt.unofficial": "「設定 › ソース」。オフのままの非公式プラグインの上に、「非公式プラグインを許可しますか？」の警告", "alt.keys": "カスタマイズの「ショートカットキー」。「再生または一時停止」から「お気に入りに追加」まで、操作ごとの行とそのキー",
    "off.names.t": "ファイル名を、要素ごとに", "off.names.d": "「ファイル名」は要素を並べて決めます。アルバムアーティスト、アルバム、トラック番号、タイトルなどの要素を順に並べ、/ でフォルダを区切ります。ボタンで要素を追加し、メニューから移動や削除を。保存する前に、プレビューで名前と問題点を確認できます。「テキストで編集」で、テンプレートを直接入力することもできます。", "off.names.cap": "Jellyfesh Web の「設定 › ダウンロード」にある「ファイル名」（サンプルデータ）。", "off.tags.t": "タグ、歌詞、ジャケット", "off.tags.d": "タイトルやアーティストからジャンル、ジャケット、歌詞まで、書き込むタグを選べます。同期歌詞とアルバムのジャケットを、各曲の隣にファイルとして保存することもできます。オリジナルのファイルは、「不足しているタグを追加」をオンにしない限り、1 バイトも変えずに保存します。", "off.web.t": "ブラウザでも", "off.web.d": "Jellyfesh Web にも「設定 › ダウンロード」があります。パソコンの Chrome と Edge では、「フォルダを選択…」で選んだフォルダに、名前に沿ったフォルダに分けて曲を保存し、歌詞とジャケットも隣に置きます。ほかのブラウザでは、各曲をブラウザのダウンロードに保存します。",
    "si.eyebrow": "サインイン", "si.title": "スマートフォンでサインイン", "si.lead": "「QR コードでサインイン」では、Jellyfin の Quick Connect のコードと並べて、コードを入力済みのサーバーの Quick Connect ページを QR コードで表示します。スマートフォンで読み取り、そこでサーバーにサインインしてから承認するだけです。", "si.fine": "スマートフォンは、このデバイスと同じアドレスでサーバーに接続できる必要があります。そのため、localhost で接続しているサーバーには QR コードは表示されません。コードはこれまでどおり、どの Jellyfin アプリでも使えます。", "si.key.t": "Navidrome は API キーで", "si.key.d": "「API キーを入力」で、Navidrome など OpenSubsonic の API キーに対応したサーバーに、パスワードなしでサインインできます。キーが受け付けられなかったときは、その理由を言葉で伝えます。", "si.cap": "Jellyfesh Web の「QR コードでサインイン」（サンプルのサーバー）。", "si.unofficial.t": "非公式プラグインは、ひとつのスイッチで", "si.unofficial.d": "非公式の NetEase Cloud Music と QQ Music のプラグインは、アプリにも Jellyfesh Web にもインストール済みで、オフの状態で入っています。「設定 › ソース」の「非公式プラグインを許可」をオンにすると、その性質を説明する警告が一度だけ表示され、すべてがオンになります。オフにするとすべて止まり、アカウントはそのまま残ります。", "si.unofficial.cap": "Jellyfesh Web の「非公式プラグインを許可」と、一度だけの警告（サンプルデータ）。",
    "pro.title": "Pro で加わるもの", "pro.lead": "Jellyfesh は無料です。ライブラリ、ソース、ラジオ、ダウンロードなど、ほかのすべてが使えます。Jellyfesh Pro は AI 歌詞、AI 分類、カスタマイズ、歌詞の太さとカラーを加え、ミニプレーヤーを画面の端に隠せるようにします。", "pro.code.t": "コードを入力", "pro.code.d": "「設定 › 拡張機能 › Jellyfesh Pro」か、Pro がオフのときに Pro の機能から開く Jellyfesh Pro のシートで、「コードを入力…」から入力します。Pro がオンかどうかと、コードを最後に確認した日は「設定」に表示されます。", "pro.code.fine": "コードは GitHub 上の公開一覧と照合して確認します。確認の際に、コードもあなたを識別する情報も送信しません。v0.1.1 以降、販売者が Jellyfesh Pro サーバーを用意した後は、コードを入力するとデバイスがそのサーバーにサインインし、各コードをデバイスの上限内に保ちます。サーバーが受け取る情報は「プライバシー」に記載しています。以前に入力したコードの場合は、Jellyfesh が確認してから、デバイスがサインインします。", "pro.keys.cap": "Jellyfesh Web の「カスタマイズ」にある「ショートカットキー」（サンプル音楽）。", "pro.ly.d": "歌詞のない曲には同期歌詞を、テキストだけの歌詞にはタイミングを。デバイス上で、またはあなた自身のキーで。", "pro.sort.d": "プレイリストを言語、歌手、スタイル、ムードでグループ分けし、グループごとに並べ替えたり、グループごとにプレイリストを作ったりできます。", "pro.cz.d": "角の丸み、ガラスとそのスタイル、オーロラ、デバイスのあらゆるフォント、レイアウト、流体の背景、レコードを、好みのままに。「再生または一時停止」からサイドバーの各画面まで、ショートカットキーも自分で決められます。",
    "pv.radio.t": "ラジオはデバイスの中で", "pv.radio.d": "ラジオはお気に入りの曲をもとに、デバイス上で曲を選びます。曲を問い合わせる先は、あなた自身のソースだけです。",
    "dl.guide": "各ダウンロードのインストール先、ほかの場所の選び方、アンインストール方法：インストールガイド",
    "file.dmg": "Jellyfesh {version} macOS 版（.dmg）", "file.pkg": "Jellyfesh {version} macOS 版インストーラ（.pkg）", "file.setup": "Jellyfesh {version} Windows 版セットアップ（.exe）", "file.flatpak": "Jellyfesh {version} Linux 版（Flatpak）", "file.tarball": "Jellyfesh {version} Linux 版（.tar.gz）", "file.apk": "Jellyfesh {version} Android 版（.apk）", "file.apkUnofficial": "Jellyfesh {version} Android 版、非公式ビルド（.apk）", "file.web": "Jellyfesh Web {version}、自分でホストする版（.zip）", "file.community": "コミュニティプラグイン {version}（.zip）",
    "install.title": "Jellyfesh のインストール",
    "install.lead": "各システムでの Jellyfesh のインストール方法、インストール先とほかの場所の選び方、削除の方法です。設定とライブラリは、いつもアプリとは別に保存されます。",
    "install.macos.req": "macOS 14.2 以降と、Apple シリコンまたは Intel プロセッサを搭載した Mac。", "install.macos.dmg": "ディスクイメージ（.dmg）：開いて、Jellyfesh を「アプリケーション」フォルダか好きなフォルダにドラッグします。ホームフォルダの「アプリケーション」フォルダ（~/Applications）なら自分専用になります。", "install.macos.pkg": "インストーラパッケージ（.pkg）：開いて手順に従います。手順の中でこのガイドが表示されます。「インストール先の選択」（または「インストールの種類」›「インストール先を変更…」）で、「自分専用にインストール」（~/Applications）か「このコンピュータのすべてのユーザ用にインストール」（/Applications、管理者のパスワードが必要）を選びます。ほかのフォルダに入れるときは、ディスクイメージを使います。", "install.macos.first": "macOS がアプリを確認できないと表示したときは、「システム設定」›「プライバシーとセキュリティ」で「このまま開く」を選びます。Apple の署名と公証がまだないダウンロードは、リリースノートにそう記載されます。", "install.macos.remove": "アンインストールするには、Jellyfesh をゴミ箱にドラッグします。設定とライブラリは ~/Library/Application Support/Jellyfesh に残ります。それも削除するには、このフォルダを削除してください。",
    "install.windows.req": "Windows 10 バージョン 1809 以降と、x64 または Arm64 の PC。", "install.windows.setup": "Jellyfesh のセットアップを実行します。自分だけ（%LOCALAPPDATA%\\Programs\\Jellyfesh、管理者権限は不要）か、すべてのユーザー（C:\\Program Files\\Jellyfesh、管理者の許可が必要）かを尋ね、このガイドを表示してから、フォルダを選べます。コピーを始める前に、「インストール準備完了」ページでフォルダを確認できます。", "install.windows.folder": "新しいフォルダか空のフォルダを選んでください。アップデートでは Jellyfesh のフォルダの中身がすべて置き換わるため、ほかのファイルがあるフォルダは選べません。アップデートは Jellyfesh がすでにあるフォルダにインストールされます。移動するときは、先にアンインストールしてください。", "install.windows.smartscreen": "署名がまだないセットアップで SmartScreen が表示されたら、「詳細情報」→「実行」を選んでください。スクリプトでは、/VERYSILENT、/CURRENTUSER または /ALLUSERS、フォルダを指定する /DIR= が使えます。", "install.windows.remove": "アンインストール：設定 › アプリ › インストールされているアプリ › Jellyfesh › アンインストール。設定とライブラリは %APPDATA%\\Jellyfesh と %LOCALAPPDATA%\\Jellyfesh に残ります。",
    "install.linux.flatpak": "Flatpak（.flatpak）：下の 1 つ目のコマンドでインストールします。GNOME ランタイムは Flathub から入り、アプリは Flatpak 自身のフォルダに置かれます。2 つ目のコマンドでアンインストールします。--delete-data を付けない限り、設定とライブラリは ~/.var/app/org.jellyfesh.Jellyfesh に残ります。", "install.linux.tarball": "tarball（.tar.gz）：展開して install.sh を実行します。ガイドを表示してから、インストール先を尋ねます：自分だけなら ~/.local（標準）、全員なら /usr/local（sudo を使います）、またはほかのフォルダ。アプリケーションメニューに Jellyfesh をアイコン付きで追加し、アンインストール用スクリプトを書き出します。もう一度実行すると、その場でアップデートします。", "install.linux.needs": "tarball には GTK 4.14 と libadwaita 1.5 以降、ALSA が必要です（Ubuntu 24.04、Debian 13、Fedora 40 以降）。必要なパッケージと glibc のバージョンは README に記載しています。", "install.linux.remove": "アンインストールするには、install.sh が表示するアンインストール用スクリプト <prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh を実行します。設定とライブラリは ~/.local/share/jellyfesh と ~/.cache/jellyfesh に残ります。",
    "install.android.apk": "スマートフォンで APK を開き、Android に確認されたら、このソースからのインストールを許可してください。Android 8.0 以降が必要です。", "install.android.sd": "Jellyfesh のインストール先は Android が決めます。SD カードがあり対応している端末では、Android の設定（アプリ › Jellyfesh › ストレージ）で SD カードに移動できます。カードを取り外している間は Jellyfesh を使えません。", "install.android.unofficial": "非公式と表示された APK は、Jellyfesh 自身の Android 用の鍵ではなく、そのリリースのために作った一時的な鍵で署名されています。そのため今後のバージョンは上書きインストールできません。先にアンインストールしてください（端末上の Jellyfesh の設定とサインイン情報は削除されます）。", "install.android.remove": "アンインストール：Android の設定 › アプリ › Jellyfesh › アンインストール。設定とライブラリも一緒に削除されます。",
    "install.web.text": "インストールは不要です。このウェブサイトで Jellyfesh Web を開き、必要ならホーム画面や Dock に追加してください。ライブラリ、設定、サインイン情報はそのブラウザに保存され、サイトのデータを消去すると削除されます。Web 版の zip は同じアプリで、任意のウェブサーバーの任意のパスに展開して使えます。",
    "install.pro.h": "無料で使える機能と Jellyfesh Pro", "install.pro.free": "Jellyfesh Pro 以外はすべて無料です：ライブラリとソース、歌詞、ラジオ、ダウンロード、イコライザ、すべての設定。", "install.pro.pro": "Jellyfesh Pro では AI 歌詞、AI 分類、カスタマイズが使えます。このウェブサイトのアプリと Jellyfesh Web では、「設定 › 拡張機能 › Jellyfesh Pro › コードを入力…」でコードを入力して有効にします。App Store 版と Google Play 版では Pro はそれぞれのストアで販売され、コードは使えません。", "install.pro.check": "コードは、入力したときと、プロジェクトの起動時の確認がオンの間はアプリを開くたびに、GitHub 上の公開一覧と照合されます。確認ではコードも、あなたを識別する情報も送信しません。コードがなければ、何もダウンロードされません。コードがデバイスでのサインインを必要とする場合は、先に確認します。",
    "install.privacy.text": "Jellyfesh にアカウントは必要なく、解析もトラッキングもありません。ライブラリ、設定、サインイン情報はあなたのデバイスに保存されます。何がいつ外部に送られるかは、プライバシーのページに記載しています。",
    "install.legal.h": "法的情報", "install.legal.text": "使用許諾契約、プライバシーポリシー、販売条件はこのウェブサイトにあります。弁護士の確認が済むまでは草案で、どのインストーラもこれらへの同意を求めません。", "install.legal.eula": "使用許諾契約", "install.legal.privacy": "プライバシーポリシー", "install.legal.terms": "販売条件",
    "install.welcome": "どのアプリも、初回の起動時に同じ内容のウェルカムガイドを開きます：インストール先、無料で使える機能、Jellyfesh Pro の機能と有効にする方法、プライバシーの要点、法的情報。「設定 › 情報 › ウェルカムガイド…」でもう一度開けます。",
    "ly.still.t": "歌っていても動かない行", "ly.still.d": "歌っている間も、行の大きさ、改行、位置は変わらず、光彩もぼかしも影もありません。行をクリックすると、そこから再生します。「なめらかに変化」では、行がゆっくり明るくなって暗くなり、単語はやわらかな境目で塗られます。", "ly.tr.t": "翻訳を表示", "ly.tr.d": "曲の歌詞に訳があるときは、再生画面のボタンで訳の表示と非表示を切り替えられます。キーは Mac が ⌥⌘T、Linux が Ctrl+T、Windows が Ctrl+Shift+T、Jellyfesh Web が T です。", "radio.explore.t": "ラジオが広げる範囲", "radio.explore.d": "ラジオは、お気に入りの曲のアーティストによるほかの曲や、ラジオが見つけた曲に似た曲も再生します。「設定 › 再生 › ラジオ」の「探索の範囲」で、どこまで広げるかを選べます。「おなじみ」はお気に入りの曲の近くにとどまり、「冒険的」はさらに遠くまで広げ、「バランス」はその中間です。",
    "off.sheet.t": "ダウンロードのたびに選ぶ", "off.sheet.d": "「ダウンロード」を選ぶと、まず設定どおりに入力されたシートが開き、フォルダ、音質、含める内容をそのダウンロードだけのために選べます。「今後は確認しない」を選ぶと、その内容を残してシートを省きます。「設定 › ダウンロード」の「毎回確認」で、またシートが開くようになります。", "off.sheet.fine": "Android ではフォルダは Music/Jellyfesh のままです。Jellyfesh Web は元のファイルを保存するため、シートに音質はありません。", "des.font.t": "手持ちのフォント",
    "des.font.d": "カスタマイズの「書体」では、システム、丸ゴシック、明朝、等幅のほか、デバイスにインストールされている任意のフォントを、アプリ全体と歌詞に使えます。Jellyfesh がフォントを追加することはありません。", "des.font.web": "Jellyfesh Web でデバイスのフォントを使うには、パソコンの Chrome か Edge が必要です。ほかのブラウザでは一般的なフォントを一覧にします。", "des.glass.t": "ガラスのスタイル", "des.glass.d": "「設定 › 外観」で、標準、透明、すりガラス、スモーク、乳白、ディープから選べます。すべてのガラス面に適用され、各システムのぼかしと素材で描かれます。",
    "des.fluid.t": "流体", "des.fluid.d": "再生中の背景のひとつで、ジャケットの色がやわらかな光になってゆっくり漂います。動きは穏やか、なめらか、軽快から選べます。動きを減らす設定では止まったままで、再生画面が見えないときも止まります。", "des.vinyl.t": "レコード", "des.vinyl.d": "再生画面のボタンで、アートワークがジャケットをレーベルにしたレコードになります。音楽の再生中は回り、一時停止するとその位置で止まり、動きを減らす設定では回りません。", "ev.refresh.t": "どのページでも更新", "ev.refresh.d": "「更新」は、表示を速く保つために Jellyfesh が保存している内容を使わず、ページをライブラリとソースから読み込み直します。各ページのボタンのほか、Mac では ⌘R、Windows では Ctrl+R か F5、Linux では F5、Jellyfesh Web では Shift+R、Android では下に引っ張って更新できます。",
    "ev.shuffle.t": "リスト全体をシャッフル", "ev.shuffle.d": "ソースのアルバム、プレイリスト、お気に入りの曲で「シャッフル」を選ぶと、最大 5,000 曲まで、すべてのページを読み込んでからシャッフルします。「お気に入り」では、ソースごとのお気に入りの曲にも「再生」と「シャッフル」があります。", "ev.switch.t": "すばやい切り替え", "ev.switch.d": "開いたページは最初のフレームからそこにあり、動いている途中でもクリックできます。動くのは位置、大きさ、不透明度だけなので、重い描き直しはありません。動きを減らす設定では、切り替えは短いフェードになります。",
    "ev.install.t": "好きな場所にインストール", "ev.install.d": "macOS のインストーラ、Windows のセットアップ、Linux の tarball は、短いガイドを表示してから Jellyfesh のインストール先を尋ねます。Windows では、フォルダの中はプログラム 1 つと名前の付いたフォルダ 4 つだけです。どのアプリも、初回の起動時にウェルカムガイドを開きます。", "pro.code.expiry": "v0.1.1 以降、コードには有効期限を付けられます。いつまで使えるかは「設定」に表示され、期限が切れると Pro はオフになります。", "get.install": "インストールガイド", "install.pro.server": "v0.1.2 以降、販売者が Jellyfesh Pro サーバーを用意した後は、コードを入力するとデバイスがそのサーバーにサインインし、各コードをデバイスの上限内に保ちます。その際、コードの指紋（コードそのものは送りません）、インストールごとのランダムな ID、デバイスのシステムとモデル、Jellyfesh のバージョンを送信し、サーバーには IP アドレスとおおよその場所がわかります。以前に入力したコードの場合は、Jellyfesh が先に確認します。どのバージョンでも、コードには有効期限を付けられます。",
  },
};

const LANGS = [["en", "English"], ["zh-Hans", "简体中文"], ["zh-Hant", "繁體中文"], ["ja", "日本語"]];

function pickLanguage() {
  try {
    const saved = localStorage.getItem("lang");
    if (saved && STRINGS[saved]) return saved;
  } catch (_) { /* storage may be blocked */ }
  for (const l of navigator.languages || [navigator.language || "en"]) {
    const tag = l.toLowerCase();
    if (tag.startsWith("zh")) {
      return /hant|tw|hk|mo/.test(tag) ? "zh-Hant" : "zh-Hans";
    }
    if (tag.startsWith("ja")) return "ja";
    if (tag.startsWith("en")) return "en";
  }
  return "en";
}

let lang = pickLanguage();
const t = (key, vars = {}) =>
  (STRINGS[lang][key] ?? STRINGS.en[key] ?? key).replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? "");

function applyLanguage() {
  document.documentElement.lang = lang;
  // A text's {placeholders} come from the element's own data- attributes, else from the page's.
  for (const el of document.querySelectorAll("[data-i18n]")) {
    el.textContent = t(el.dataset.i18n, { ...window.__vars, ...el.dataset });
  }
  for (const el of document.querySelectorAll("[data-i18n-alt]")) el.alt = t(el.dataset.i18nAlt);
  // The hero's Download names the visitor's system when it is one Jellyfesh is made for.
  const os = detectOs();
  for (const el of document.querySelectorAll("[data-download-for]")) {
    if (os) el.textContent = t("hero.downloadFor", { os: t(`os.${os}`) });
  }
  const select = document.querySelector(".lang");
  if (select) select.value = lang;
}

function setupLanguagePicker() {
  const select = document.querySelector(".lang");
  if (!select) return;
  for (const [code, name] of LANGS) {
    const opt = document.createElement("option");
    opt.value = code;
    opt.textContent = name;
    select.append(opt);
  }
  select.addEventListener("change", () => {
    lang = select.value;
    try { localStorage.setItem("lang", lang); } catch (_) { /* fine */ }
    applyLanguage();
    if (window.__renderDownloads) window.__renderDownloads();
  });
}

function detectOs() {
  const ua = navigator.userAgent;
  if (/Android/i.test(ua)) return "android";
  if (/Mac/i.test(ua)) return "macos";
  if (/Win/i.test(ua)) return "windows";
  if (/Linux/i.test(ua)) return "linux";
  return null;
}

function formatSize(bytes) {
  if (!bytes) return "";
  const mb = bytes / (1024 * 1024);
  return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

async function setupDownloads() {
  const host = document.getElementById("downloads");
  if (!host) return;
  let manifest;
  try {
    const response = await fetch("releases.json", { cache: "no-cache" });
    manifest = await response.json();
  } catch (_) {
    host.innerHTML = "";
    const p = document.createElement("p");
    p.className = "note";
    p.dataset.i18n = "dl.unavailable";
    host.append(p);
    applyLanguage();
    return;
  }
  window.__vars = { version: manifest.version };
  const mine = detectOs();
  // One download per platform (tools/release/build_site.py), the community plugins last.
  const order = ["web", "macos", "windows", "linux", "android", "community"];
  // Jellyfesh Web is at app/ when the site was built with it (build_site.py --app).
  const webApp = manifest.web_app || null;
  window.__renderDownloads = () => {
    host.innerHTML = "";
    for (const platform of order) {
      const files = manifest.files.filter((f) => f.platform === platform);
      if (platform === "web" && !webApp && files.length === 0) continue;
      const card = document.createElement("article");
      card.className = "card platform" + (platform === mine ? " recommended" : "");
      const h3 = document.createElement("h3");
      const title = document.createElement("span");
      const own = platform === "community" || platform === "web";
      // An unofficial build: the APK signed with a temporary key (build_site.py).
      const unofficial = files.some((f) => f.unofficial);
      title.textContent = own ? t(`dl.${platform}`) : t(`os.${platform}`);
      h3.append(title);
      if (unofficial) {
        const b = document.createElement("span");
        b.className = "badge soon";
        b.textContent = t("dl.unofficial");
        h3.append(b);
      }
      if (platform === mine) {
        const b = document.createElement("span");
        b.className = "badge";
        b.textContent = t("dl.forYou");
        h3.append(b);
      } else if (files.length === 0 && platform !== "web") {
        const b = document.createElement("span");
        b.className = "badge soon";
        b.textContent = t("dl.soon");
        h3.append(b);
      }
      card.append(h3);
      const req = document.createElement("p");
      req.className = "req";
      req.textContent = own ? t(`dl.${platform}.req`) : t(`os.${platform}.req`);
      card.append(req);
      if (platform === "web" && webApp) {
        const open = document.createElement("a");
        open.className = "button solid";
        open.href = webApp;
        open.textContent = t("hero.web");
        card.append(open);
      }
      if (files.length) {
        const ul = document.createElement("ul");
        for (const f of files) {
          const li = document.createElement("li");
          const a = document.createElement("a");
          a.className = "file";
          a.href = f.url;
          a.download = "";
          const name = document.createElement("span");
          // In the visitor's language by the file's kind (build_site.py), else the list's English label.
          name.textContent = f.kind && STRINGS.en[`file.${f.kind}`]
            ? t(`file.${f.kind}`, { version: manifest.version })
            : f.label || f.name;
          const size = document.createElement("span");
          size.className = "size";
          size.textContent = formatSize(f.size);
          a.append(name, size);
          const sha = document.createElement("span");
          sha.className = "sha";
          sha.textContent = `SHA-256 ${f.sha256}`;
          li.append(a, sha);
          ul.append(li);
        }
        card.append(ul);
        const note = document.createElement("p");
        note.className = "note";
        note.textContent = own ? t(`dl.${platform}.note`) : t(unofficial ? `os.${platform}.unofficial` : `os.${platform}.note`);
        card.append(note);
      } else if (platform === "web") {
        const note = document.createElement("p");
        note.className = "note";
        note.textContent = t("dl.web.note");
        card.append(note);
      } else {
        const note = document.createElement("p");
        note.className = "note";
        note.textContent = t("dl.soonNote");
        card.append(note);
      }
      host.append(card);
    }
    applyLanguage();
  };
  window.__renderDownloads();
}

// The download list, fetched once for the home page's links and tiles; null when it can't be
// read (a copy of website/ opened as files).
let manifestRequest = null;
function releases() {
  manifestRequest ??= fetch("releases.json", { cache: "no-cache" })
    .then((r) => (r.ok ? r.json() : null))
    .catch(() => null);
  return manifestRequest;
}

// The deployed site always has Jellyfesh Web (web.yml builds it in), so the hero shows its link
// from the start, with no jump; it goes only when the download list has no web app.
async function setupWebLink() {
  const link = document.querySelector("[data-web-app]");
  if (!link) return;
  const manifest = await releases();
  if (manifest && manifest.web_app) link.href = manifest.web_app;
  else link.hidden = true;
}

// The home page's download tiles: each links to the download page until the list says more; then
// to its file (with its size) or Jellyfesh Web, or says "Coming soon". The visitor's own system
// is ringed and marked.
async function setupGetTiles() {
  const host = document.getElementById("get-tiles");
  if (!host) return;
  const mine = detectOs();
  const mark = (tile) => {
    const badge = document.createElement("span");
    badge.className = "badge";
    badge.dataset.i18n = "dl.forYou";
    tile.classList.add("mine");
    tile.querySelector("h3").append(badge);
  };
  for (const tile of host.querySelectorAll("[data-platform]")) if (tile.dataset.platform === mine) mark(tile);
  const manifest = await releases();
  if (!manifest || !Array.isArray(manifest.files)) {
    applyLanguage();
    return;
  }
  window.__vars = { version: manifest.version };
  const version = document.querySelector("[data-get-version]");
  if (version && manifest.version) version.hidden = false;
  for (const tile of host.querySelectorAll("[data-platform]")) {
    const platform = tile.dataset.platform;
    const act = tile.querySelector(".act");
    const file = manifest.files.find((f) => f.platform === platform);
    act.textContent = "";
    if (platform === "web" && manifest.web_app) {
      const open = document.createElement("a");
      open.className = "button solid";
      open.href = manifest.web_app;
      open.dataset.i18n = "hero.web";
      act.append(open);
    } else if (file) {
      const a = document.createElement("a");
      a.className = "button solid";
      a.href = file.url;
      a.download = "";
      a.dataset.i18n = "hero.download";
      const size = document.createElement("span");
      size.className = "size";
      size.textContent = formatSize(file.size);
      act.append(a, size);
    } else {
      const soon = document.createElement("span");
      soon.className = "badge soon";
      soon.dataset.i18n = "dl.soon";
      act.append(soon);
    }
  }
  applyLanguage();
}

// The picture of the app is copied in when the site is built (tools/release/build_site.py); a
// copy of website/ opened as files has none, so the figure goes rather than show a broken image.
function setupAppShot() {
  const figure = document.querySelector("[data-app-shot]");
  const img = figure && figure.querySelector("img");
  if (!img) return;
  const hide = () => { figure.hidden = true; };
  if (img.complete && img.naturalWidth === 0) hide();
  else img.addEventListener("error", hide);
}

// A film shows its poster under a play button until it is started, then the browser's controls:
// Chrome's own ignore a click on the picture of a film that has loaded nothing yet. Starting one
// film pauses the others.
function setupFilms() {
  const videos = [...document.querySelectorAll(".player video")];
  for (const video of videos) {
    const play = video.parentElement.querySelector(".play");
    video.controls = false;
    play.hidden = false;
    play.addEventListener("click", () => video.play().catch(() => { /* the controls say what went wrong */ }));
    video.addEventListener("play", () => {
      const focused = document.activeElement === play;
      video.controls = true;
      play.hidden = true;
      // The keyboard goes on from the button to the film: Space pauses it.
      if (focused) video.focus({ preventScroll: true });
      for (const other of videos) if (other !== video) other.pause();
    });
  }
}

setupLanguagePicker();
applyLanguage();
setupFilms();
setupDownloads();
setupWebLink();
setupGetTiles();
setupAppShot();
