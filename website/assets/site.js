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
    "features.title": "Made to be listened to",
    "features.lead": "One small Rust core does the work; each system gets a native app on top.",
    "f1.t": "Every word, on time", "f1.d": "Word-by-word lyrics with translation and romanization, drawn in step with what you hear.",
    "f2.t": "Albums as one piece", "f2.d": "Gapless playback, crossfade, ReplayGain, a 10-band equaliser and a limiter that only steps in when needed.",
    "f3.t": "Your servers, sandboxed", "f3.d": "Online sources are plugins in a strict sandbox. Subsonic, Navidrome and Jellyfin come first.",
    "f4.t": "Light on your machine", "f4.d": "Native apps over one Rust core. When nothing moves on screen, nothing is drawn.",
    "f5.t": "Colour from the cover", "f5.d": "The theme follows the artwork, and text stays readable on every pixel.",
    "f6.t": "Private by design", "f6.d": "No account and no tracking. Your library stays on your device.",
    "shots.title": "A first look", "shots.lead": "Jellyfesh on Linux and Jellyfesh Web, playing invented sample music.",
    "film.title": "Public Beta v0.0.7 in 70 seconds", "film.lead": "AI Lyrics, Customize, Discover, the lyrics bar and Desktop Lyrics, in one short film.",
    "film.caption": "Simulated screens with sample content. Some features vary by platform and device.", "film.download": "Download the film (MP4)",
    "footer.rights": "© 2026 Jellyfesh. All rights reserved.", "footer.notices": "Third-party notices", "footer.legal": "Legal", "footer.source": "Source",
    "dl.title": "Download Jellyfesh",
    "dl.lead": "Version {version}: one download for each system. The note under each says how to install it.",
    "dl.forYou": "For this device", "dl.soon": "Coming soon",
    "dl.soonNote": "Not in this release yet.",
    "dl.verify": "Check a download with sha256sum (Linux), shasum -a 256 (macOS) or Get-FileHash (Windows) against the SHA-256 shown.",
    "dl.community": "Community plugins", "dl.community.req": "The unofficial NetEase Cloud Music and QQ Music plugins, for the apps above",
    "dl.community.note": "The apps here already include them, off until you turn on Allow Unofficial Plugins. To install one again, unzip, read the README, then use Settings → Sources → Install from File…",
    "dl.web": "Web", "dl.web.req": "In your browser: a current Chrome, Edge, Firefox or Safari · for your Subsonic, Navidrome or Jellyfin server",
    "dl.web.note": "Nothing to install; add it to your home screen or dock if you like. The zip is the same app, to host next to your own server.",
    "dl.unavailable": "The download list could not be loaded. Open this page from the website, not from a file.",
    "os.macos": "macOS", "os.macos.req": "macOS 14.2 or later · Apple silicon and Intel",
    "os.macos.note": "Open the disk image and drag Jellyfesh to Applications. If macOS says it can’t check the app, allow it in System Settings → Privacy & Security.",
    "os.windows": "Windows", "os.windows.req": "Windows 10 (1809) or later · x64 and Arm64",
    "os.windows.note": "Run Setup: it installs Jellyfesh for you, without administrator rights. If SmartScreen appears, choose More info, then Run anyway.",
    "os.linux": "Linux", "os.linux.req": "Any distribution with Flatpak · x86_64",
    "os.linux.note": "Install it with flatpak install --user and the file’s name; the GNOME runtime comes from Flathub.",
    "os.android": "Android", "os.android.req": "Android 8.0 or later",
    "os.android.note": "Allow installing apps from this source when Android asks.",
    "privacy.title": "Privacy",
    "privacy.p1": "Jellyfesh has no account, no analytics and no tracking. It sends nothing about you or your library anywhere.",
    "privacy.p2": "Your library, playlists, settings and play history are stored on your device.",
    "privacy.p3": "Online sources are plugins you choose to install. A plugin contacts only the servers its manifest lists, such as your own Subsonic or Jellyfin server, and only for what you ask it to do. Sign-in tokens are kept in your system’s keychain; passwords are never stored.",
    "privacy.p4": "Unofficial plugins are off by default. Before you allow them, Jellyfesh explains once that they are unofficial and may break the terms of the services they connect to.",
    "privacy.p5": "This website uses no cookies, no analytics and no third-party scripts or fonts.",
    "privacy.p6": "AI Lyrics makes lyrics on your device by default, and nothing leaves it. Its speech models are downloaded from Hugging Face only when you ask. In its online mode, a song’s audio goes to the provider you choose (such as OpenAI or Groq), with your own key, and only after you agree; that provider’s terms and privacy policy apply.",
    "privacy.p7": "Jellyfesh downloaded from this website checks GitHub once a day for a newer version while Check for Updates Automatically is on. Store versions are updated by their store, and purchases there are handled by Apple, Microsoft or Google.",
    "privacy.p8": "Your sources’ likes and playlists come from your own accounts and are kept on your device so they show offline; they are deleted when you sign out of that source or uninstall it. Downloads are saved as files in the folder you choose and stay on your device. Jellyfesh checks whether your connection is metered only to choose a streaming quality and to pause downloads, and tells no one.",
    "privacy.p9": "AI Sorting groups your playlists by language, singer, style and mood entirely on your device; nothing about your songs, their lyrics or the groups leaves it. Its text model is downloaded once, only when you ask, from Jellyfesh’s release on GitHub, and its checksum is verified before it is used. The groups it remembers stay on your device, and Clear Sorting Results deletes them.",
    "privacy.p10": "If you enter a Jellyfesh Pro code, Jellyfesh downloads the public list of valid codes from GitHub to check it: when you enter it, and each time the app opens while launch checks are on. The download sends no code and nothing that identifies you; the check happens on your device. Without a code, Jellyfesh never downloads the list.",
    "alt.hero": "Jellyfesh Web’s Now Playing, dark, with the lyrics following the song", "alt.heroPhone": "Lyrics on a phone, each line with its translation",
    "ly.eyebrow": "Lyrics", "ly.sample": "Sample lyrics from an invented song.", "ly.lead": "The line being sung fills in word by word, within about 10 ms of what you hear, with its translation and romanization when the lyrics have them.", "ly.formats.t": "From the lyrics you have", "ly.formats.d": "Word-timed or line by line: LRC, enhanced LRC, TTML and WebVTT, from your files and from sources that have lyrics.", "ly.bar.t": "The lyrics bar", "ly.bar.d": "The line being sung, with its translation, in the player bar on every page.", "ly.desk.t": "Desktop Lyrics", "ly.desk.d": "A floating window above your other apps, with the current and next line. Lock it, and clicks pass through. On macOS, Windows, Linux (X11) and in Chromium browsers.", "ly.ai.t": "AI Lyrics", "ly.ai.d": "Synced lyrics for songs that have none, and timing for plain lyrics: on your device with an open Whisper model, or online with your own OpenAI, Groq or self-hosted key, only after you agree to send the song. Made lyrics are always labelled.", "ly.ai.web": "Jellyfesh Web makes lyrics online only.",
    "alt.bar": "The player bar, with the line being sung, its translation, the heart and the Lossless badge",
    "pro.badge": "Pro",
    "tour.eyebrow": "Library", "tour.title": "Your music and your services, together", "tour.lead": "Your own folders, your servers and the services you use, side by side in one library.", "tour.lib.t": "Your music, beautifully", "tour.lib.d": "Albums, artists, songs, playlists, favourites and play history from your own folders, which stay up to date by themselves. Search is fast, even for short Chinese and Japanese queries.", "tour.src.t": "Servers and services in one place", "tour.src.d": "Jellyfin, Navidrome and other Subsonic servers, and QQ Music, Spotify and NetEase Cloud Music through official plugins, in beta. Every source is a plugin in a strict sandbox.", "tour.disc.t": "Discover, in every source", "tour.disc.d": "Each source opens on its own Discover page: daily picks, charts, new and recent albums and your playlists, whatever the service offers. Your library’s Discover page is Home.", "tour.search.t": "Search by source", "tour.search.d": "One search asks your library and every source you have set up: All, Library and a tab for each source, with Songs, Albums, Artists and Playlists and Show More. Your sources answer side by side, so searching several of them is about twice as fast as in earlier versions, and a slow one no longer holds back the others. Services whose terms forbid mixing results keep a tab of their own.", "tour.likes.t": "Likes and playlists from your sources", "tour.likes.d": "Favourites shows each signed-in source’s liked songs, albums and artists; Albums and Artists add its liked albums and followed artists after your own, and Playlists its playlists. All are kept on your device to view offline, and Save as Playlist… makes a Jellyfesh copy.",
    "tour.acc.t": "Several accounts per source", "tour.acc.d": "Keep more than one account on a source and switch between them from Accounts, beside Browse on its page, or in Settings › Sources. Each account keeps its own likes, playlists and sign-in. The page ends with what the source gives Jellyfesh.",
    "alt.home": "Home: recently added albums and recently played songs", "alt.sources": "Sources, with two signed-in servers", "alt.discover": "A server’s Discover page: Recently Added and Most Played", "alt.search": "Search results from one source, in its own tab", "alt.favs": "Favourites, with a server’s liked songs under your own",
    "alt.accounts": "A server’s page with its Accounts menu open: two accounts, Add Account… and Sign Out",
    "for.eyebrow": "For You", "for.title": "Picked for you", "for.lead": "Each signed-in source that recommends music, such as QQ Music and NetEase Cloud Music, gets a shelf of its picks under its own name. Then come Because You Played shelves: more by the artists you played lately, from your library and the songs’ sources. On a phone, For You is a section of Home.", "for.cap": "For You in Jellyfesh Web, on a computer and on a phone’s Home, with sample music.", "alt.forYou": "For You: Because You Played shelves of two artists, with their albums and songs",
    "pl.eyebrow": "Playlists", "pl.title": "Your playlists, from anywhere", "pl.lead": "Import Playlist… reads CSV files, other services’ exports included, and finds each song by its link, its ISRC, its title and artist, or a search of your sources. It lists the songs it couldn’t find.", "pl.export.t": "Export Playlist…", "pl.export.d": "Writes a playlist as CSV, every song in order, with the source and link of those from your sources.", "pl.csv.cap": "A CSV playlist imported in Jellyfesh Web, with sample music.", "alt.csv": "The import of a CSV playlist: 6 of 8 songs found, and the two not found", "pl.ai.t": "AI Sorting", "pl.ai.d": "Groups a playlist by language, singer, style or mood, then sorts it group by group or makes a playlist for each group. It all happens on your device; its text model is downloaded once, when you ask, and checked.", "pl.ai.web": "Jellyfesh Web groups by language, singer and tagged style; grouping by mood and guessing styles need the apps.", "pl.ai.cap": "A playlist grouped by language in Jellyfesh Web, with sample music.", "alt.sort": "A playlist’s Sort sheet, grouped by Language: English, Japanese, Korean, Chinese and Unknown Language",
    "snd.eyebrow": "Sound", "snd.title": "See the quality. Choose it.", "snd.lead": "A badge in the player bar shows the quality of what’s playing: Hi-Res Lossless, Lossless, High or Standard. Its menu shows the format and offers Auto, then the levels the source has: Master and Hi-Res where it offers them, Lossless, High, Normal and Low. Auto plays lossless, or High on a metered connection.", "snd.info.t": "Get Info", "snd.info.d": "About This Song, then Audio: the quality, the format being decoded, the bitrate, size and ReplayGain, for your files and your sources’ songs alike.", "snd.mini.t": "The mini player", "snd.mini.d": "The cover, the controls and the line being sung, in a small window above your other windows. Ctrl+M opens it (⌥⌘M on a Mac). On Android it is picture-in-picture, and in Chromium browsers a picture-in-picture window.",
    "alt.quality": "The Streaming Quality menu, open from the player bar: Auto, Lossless, High, Normal and Low", "alt.info": "Now Playing’s Info pane: About This Song, and Audio with the quality Lossless",
    "snd.bar.t": "The player bar", "snd.bar.d": "It keeps the heart beside the song, and the artist and album under the title open their pages. Short of room, it folds the volume and the mini player button away before the title gives up any.",
    "off.eyebrow": "Offline", "off.title": "Take your server with you", "off.lead": "Download songs, albums and playlists from your own Jellyfin or Navidrome server, when it allows downloads, and play them offline.", "off.files.t": "Your folder, your names", "off.files.d": "Choose the folder, how files are named and whether cover, lyrics and tags are added. Original keeps the file byte for byte; High, Normal and Low are your server’s conversion.", "off.queue.t": "Downloads that keep going", "off.queue.d": "They resume where they stopped, retry after network errors, wait while you’re offline and can pause on metered connections. A downloaded song plays its file and carries the Downloaded mark.", "off.note": "Spotify and the official QQ Music and NetEase Cloud Music plugins offer no downloads. Jellyfesh Web saves a song’s file through your browser instead.",
    "off.cap": "Download in a song’s menu in Jellyfesh Web, with sample music.", "alt.download": "A song’s More menu on a server’s album: Play Next, Play Last, Add to Playlist…, Add to Favourites, Download, Go to Album, Go to Artist and Get Info", "off.community.t": "From community plugins too", "off.community.d": "The unofficial QQ Music and NetEase Cloud Music plugins can download songs your account can already play, once you allow unofficial plugins after their one warning. Previews and protected files are refused, and nothing is ever decrypted.",
    "des.eyebrow": "Design", "des.lead": "An aurora at the artwork’s hue fills the room, with glass where it helps and large lyrics on the Now Playing stage. Light and dark, with Reduce Motion and Transparency honoured everywhere.", "des.art": "Artwork backdrop, light", "des.misty": "Misty backdrop, dark",
    "alt.art": "Now Playing with the Artwork backdrop, in light", "alt.misty": "Now Playing with the Misty backdrop, in dark",
    "des.blur.t": "Blurred Cover", "des.blur.d": "A third Now Playing backdrop: the cover itself fills the window, blurred and toned so the words stay readable on any cover. It is drawn once per song, never frame by frame.", "des.blur.cap": "The Blurred Cover backdrop in Jellyfesh Web, with sample music.", "alt.blur": "Now Playing with the Blurred Cover backdrop: the cover, blurred, fills the window behind the lyrics", "des.panel.t": "Panel Material", "des.panel.d": "Menus and popovers open on a solid surface, so nothing behind them shows through. Choose Frosted in Settings › Appearance, and the page shows faintly through them.", "des.m12.t": "Misty 1.2", "des.m12.d": "The sidebar is Mist glass, each surface has one edge and one shadow, the current place and the playing song take the artwork’s colour, and going back returns you to the card or row you came from.",
    "des.cz.t": "Customize", "des.cz.d": "Corners, glass, aurora, typeface, text size and density; the lyrics’ weight, glow and colour; the order of the sidebar and Home; three Now Playing layouts and three player bar styles. Every change shows as you make it.",
    "pro.t": "Jellyfesh Pro", "pro.d": "Jellyfesh is free. Pro adds AI Lyrics, AI Sorting and Customize, and is free for everyone during the public beta.",
    "ev.eyebrow": "Everywhere", "ev.title": "One Jellyfesh, five apps", "ev.lead": "The same places, words and layout on macOS, Windows, Linux, Android and the web, each drawn natively over one small Rust core, with the system’s own menus, media keys and accessibility.", "ev.rows.t": "Play, the heart and More on every row", "ev.rows.d": "Every song row has a play button, the heart and More, and a right-click or long press opens its menu. Add to Playlist… takes a source’s whole album or playlist too, and songs in the queue open in their service.", "ev.comments.t": "Comments", "ev.comments.d": "Sources that have comments get a Comments pane in Now Playing, popular ones first. Today that is the community NetEase Cloud Music plugin.", "ev.lang.t": "Four languages", "ev.lang.d": "English, Simplified Chinese, Traditional Chinese and Japanese, in every app.",
    "alt.album": "An album, with the heart on every row and a play button on the row under the pointer", "alt.homePhone": "Home on a phone: For You after the library’s size, and the tabs at the bottom",
    "alt.albumPhone": "The same album on a phone, with the tabs at the bottom",
    "pv.eyebrow": "Privacy", "pv.lead": "No account, no analytics and no tracking. Your library, playlists and history stay on your device.", "pv.sandbox.d": "Every online source is a WebAssembly plugin that can reach only the servers its manifest names, within strict CPU, memory and time limits.", "pv.keys.t": "Sign-ins in your keychain", "pv.keys.d": "Sign-in tokens are kept in your system’s keychain; passwords are never stored.", "pv.community.t": "Unofficial plugins stay off", "pv.community.d": "Unofficial plugins come with the apps and stay off until you turn on Allow Unofficial Plugins, after one warning that says what they are.", "pv.more": "Read the privacy notes",
    "get.title": "Get Jellyfesh", "get.lead": "Free for macOS, Windows, Linux and Android, and in your browser.", "get.version": "Version {version} · Public beta", "get.all": "All downloads, install notes and checksums", "get.beta": "A public beta: ready for daily listening, and still changing quickly.",
    "fx.note": "Screens show Jellyfesh Web with sample music from test servers. Some features vary by platform and device.",
  },
  "zh-Hans": {
    "nav.home": "首页", "nav.download": "下载", "nav.privacy": "隐私",
    "hero.title": "优雅、轻盈的音乐播放器",
    "hero.sub": "本地与在线音乐，歌词逐字跟随。支持 macOS、Windows、Linux、Android 和网页。",
    "hero.download": "下载", "hero.notes": "更新内容",
    "hero.web": "打开 Jellyfesh Web", "hero.downloadFor": "下载 {os} 版", "hero.sample": "Jellyfesh Web，播放示例音乐。",
    "features.title": "为聆听而生",
    "features.lead": "由一个小巧的 Rust 内核完成工作，每个系统上都是原生应用。",
    "f1.t": "每个字，都准时", "f1.d": "逐字歌词，含翻译与罗马音，与你听到的声音同步呈现。",
    "f2.t": "专辑浑然一体", "f2.d": "无缝播放、淡入淡出、ReplayGain、10 段均衡器，以及仅在需要时介入的限幅器。",
    "f3.t": "你的服务器，沙盒运行", "f3.d": "在线来源以插件形式运行在严格的沙盒中，率先支持 Subsonic、Navidrome 和 Jellyfin。",
    "f4.t": "轻装上阵", "f4.d": "原生应用，共享同一个 Rust 内核。画面静止时，不做任何绘制。",
    "f5.t": "色彩取自封面", "f5.d": "主题随封面变化，文字在每个像素上都清晰可读。",
    "f6.t": "隐私为本", "f6.d": "无需账号，没有追踪。你的音乐库只留在你的设备上。",
    "shots.title": "抢先一览", "shots.lead": "Linux 上的 Jellyfesh 与 Jellyfesh Web，播放的是虚构的示例音乐。",
    "film.title": "70 秒看公开测试版 v0.0.7", "film.lead": "AI 歌词、自定义、发现页、歌词栏和桌面歌词，尽在一部短片。",
    "film.caption": "模拟画面，示例内容。部分功能因平台和设备而异。", "film.download": "下载短片（MP4）",
    "footer.rights": "© 2026 Jellyfesh。保留所有权利。", "footer.notices": "第三方声明", "footer.legal": "法律信息", "footer.source": "源代码",
    "dl.title": "下载 Jellyfesh",
    "dl.lead": "版本 {version}：每个系统一个下载，下方的说明介绍了安装方法。",
    "dl.forYou": "适用于本设备", "dl.soon": "即将推出",
    "dl.soonNote": "本次发布尚未包含。",
    "dl.verify": "可用 sha256sum（Linux）、shasum -a 256（macOS）或 Get-FileHash（Windows）核对下载文件与所示 SHA-256 是否一致。",
    "dl.community": "社区插件", "dl.community.req": "适用于上述应用的非官方网易云音乐和 QQ 音乐插件",
    "dl.community.note": "这里的应用已内置这些插件，在你打开“允许非官方插件”之前保持关闭。如需重新安装，请解压并阅读 README，然后在“设置 → 来源 → 从文件安装…”中安装。",
    "dl.web": "网页版", "dl.web.req": "在浏览器中使用：新版 Chrome、Edge、Firefox 或 Safari · 适用于你的 Subsonic、Navidrome 或 Jellyfin 服务器",
    "dl.web.note": "无需安装；也可以添加到主屏幕或程序坞。zip 文件是同一个应用，可以放在你自己的服务器旁托管。",
    "dl.unavailable": "无法载入下载列表。请从网站打开此页面，而不是从本地文件打开。",
    "os.macos": "macOS", "os.macos.req": "macOS 14.2 或更高版本 · Apple 芯片与 Intel",
    "os.macos.note": "打开磁盘映像，将 Jellyfesh 拖到“应用程序”文件夹。如果 macOS 提示无法检查此应用，请在“系统设置 → 隐私与安全性”中允许打开。",
    "os.windows": "Windows", "os.windows.req": "Windows 10（1809）或更高版本 · x64 与 Arm64",
    "os.windows.note": "运行安装程序：它会为你安装 Jellyfesh，无需管理员权限。如出现 SmartScreen，请点击“更多信息”，再点击“仍要运行”。",
    "os.linux": "Linux", "os.linux.req": "任何支持 Flatpak 的发行版 · x86_64",
    "os.linux.note": "用 flatpak install --user 加文件名安装；GNOME 运行时来自 Flathub。",
    "os.android": "Android", "os.android.req": "Android 8.0 或更高版本",
    "os.android.note": "Android 询问时，请允许安装来自此来源的应用。",
    "privacy.title": "隐私",
    "privacy.p1": "Jellyfesh 无需账号，没有统计分析，也没有追踪。它不会向任何地方发送关于你或你的音乐库的信息。",
    "privacy.p2": "你的音乐库、播放列表、设置和播放记录都保存在你的设备上。",
    "privacy.p3": "在线来源是你自行选择安装的插件。插件只会连接其清单中列出的服务器（例如你自己的 Subsonic 或 Jellyfin 服务器），且只执行你要求的操作。登录令牌保存在系统钥匙串中，密码从不保存。",
    "privacy.p4": "非官方插件默认关闭。在你允许它们之前，Jellyfesh 会说明一次：它们属于非官方插件，并可能违反所连接服务的条款。",
    "privacy.p5": "本网站不使用 Cookie、统计分析，也不加载任何第三方脚本或字体。",
    "privacy.p6": "AI 歌词默认在你的设备上生成，不会发送任何内容。语音模型仅在你要求时从 Hugging Face 下载。在线模式下，歌曲的音频会在你同意之后，使用你自己的密钥发送给你选择的服务商（例如 OpenAI 或 Groq），并适用该服务商的条款和隐私政策。",
    "privacy.p7": "从本网站下载的 Jellyfesh 在开启“自动检查更新”时，每天向 GitHub 检查一次是否有新版本。应用商店版本由商店负责更新，在商店中的购买由 Apple、Microsoft 或 Google 处理。",
    "privacy.p8": "来源中的喜欢和播放列表来自你自己的账号，并保存在你的设备上，以便离线查看；当你退出该来源或卸载它时会被删除。下载的歌曲以文件形式保存在你选择的文件夹中，只留在你的设备上。Jellyfesh 只在选择串流音质和暂停下载时查看你的网络是否按流量计费，并且不会告诉任何人。",
    "privacy.p9": "AI 分类完全在你的设备上按语言、歌手、风格和情绪为播放列表分组；关于你的歌曲、歌词和分组的任何信息都不会离开设备。它的文本模型仅在你要求时从 Jellyfesh 在 GitHub 上的发布版本下载一次，使用前会核对校验和。它记住的分组结果保存在你的设备上，“清除分类结果”会将其删除。",
    "privacy.p10": "如果你输入 Jellyfesh Pro 激活码，Jellyfesh 会从 GitHub 下载公开的有效激活码列表来检查它：在你输入时，以及在启动检查开启期间每次打开应用时。下载时不会发送激活码，也不会发送任何能识别你的信息；检查在你的设备上进行。没有激活码时，Jellyfesh 从不下载该列表。",
    "alt.hero": "Jellyfesh Web 的“正在播放”，深色，歌词跟随歌曲", "alt.heroPhone": "手机上的歌词，每行附有翻译",
    "ly.eyebrow": "歌词", "ly.sample": "虚构歌曲的示例歌词。", "ly.lead": "正在演唱的那一行逐字填满，与你听到的声音相差约 10 毫秒以内；歌词附有翻译和罗马字时一并显示。", "ly.formats.t": "用你已有的歌词", "ly.formats.d": "逐字或逐行：LRC、增强 LRC、TTML 和 WebVTT，来自你的文件和提供歌词的来源。", "ly.bar.t": "歌词栏", "ly.bar.d": "正在演唱的那一行连同翻译，显示在每个页面的播放栏中。", "ly.desk.t": "桌面歌词", "ly.desk.d": "浮在其他应用之上的窗口，显示当前行和下一行。锁定后，点击会穿透到下方。支持 macOS、Windows、Linux（X11）和 Chromium 内核浏览器。", "ly.ai.t": "AI 歌词", "ly.ai.d": "为没有歌词的歌曲生成同步歌词，为纯文本歌词加上时间轴：可在你的设备上用开源 Whisper 模型完成，也可在线使用你自己的 OpenAI、Groq 或自托管服务的密钥，且只在你同意发送歌曲之后。生成的歌词始终带有标注。", "ly.ai.web": "Jellyfesh Web 仅支持在线生成歌词。",
    "alt.bar": "播放栏：正在演唱的那一行、它的翻译、爱心和“无损”标记",
    "pro.badge": "Pro",
    "tour.eyebrow": "资料库", "tour.title": "你的音乐与你的服务，汇聚一处", "tour.lead": "你自己的文件夹、你的服务器和你使用的服务，并排出现在同一个资料库中。", "tour.lib.t": "你的音乐，赏心悦目", "tour.lib.d": "来自你自己文件夹的专辑、艺人、歌曲、歌单、收藏和播放记录，文件夹会自动保持最新。搜索很快，简短的中文和日文关键词也能搜到。", "tour.src.t": "服务器与服务，尽在一处", "tour.src.d": "Jellyfin、Navidrome 及其他 Subsonic 服务器，以及通过官方插件接入的 QQ 音乐、Spotify 和网易云音乐（测试版）。每个来源都是运行在严格沙盒中的插件。", "tour.disc.t": "每个来源都有发现页", "tour.disc.d": "每个来源都会打开它自己的发现页：每日推荐、排行榜、新专辑与最近的专辑、你的歌单，服务提供什么就显示什么。资料库的发现页就是首页。", "tour.search.t": "按来源搜索", "tour.search.d": "一次搜索同时查询你的资料库和你设置好的每个来源：全部、资料库，以及每个来源各自的标签页，包含歌曲、专辑、艺人和歌单，并可“显示更多”。各个来源并行响应，速度约为早期版本的两倍，慢的来源也不会拖住其他来源。条款禁止混合结果的服务保留自己的标签页。", "tour.likes.t": "来自各个来源的喜欢与歌单", "tour.likes.d": "“收藏”显示每个已登录来源中你喜欢的歌曲、专辑和艺人；“专辑”和“艺人”在你自己的之后加上来源中你喜欢的专辑和关注的艺人，“歌单”则加上它的歌单。这些都保存在你的设备上，离线也能查看；“存储为歌单…”可以复制一份到 Jellyfesh。",
    "tour.acc.t": "一个来源，多个账号", "tour.acc.d": "一个来源可以保留多个账号，在来源页面“浏览”旁边的“账号”中，或在“设置 › 来源”中切换。每个账号都有各自的喜欢、歌单和登录信息。页面末尾列出这个来源为 Jellyfesh 提供的内容。",
    "alt.home": "首页：最近添加的专辑和最近播放的歌曲", "alt.sources": "来源页面，两个服务器已登录", "alt.discover": "服务器的发现页：最近添加与最常播放", "alt.search": "来自单个来源的搜索结果，位于它自己的标签页中", "alt.favs": "收藏：你自己的收藏下方是服务器中喜欢的歌曲",
    "alt.accounts": "服务器的页面，“账号”菜单已打开：两个账号、“添加账号…”和“退出登录”",
    "for.eyebrow": "为你推荐", "for.title": "为你精选", "for.lead": "每个提供推荐的已登录来源（例如 QQ 音乐和网易云音乐）都会以自己的名字列出一排推荐。接着是“因为你听过……”：从你的资料库和歌曲来源中，找出你最近播放的艺人的更多作品。在手机上，“为你推荐”是首页中的一个部分。", "for.cap": "Jellyfesh Web 中的“为你推荐”：电脑上的页面和手机首页中的部分，使用示例音乐。", "alt.forYou": "为你推荐：两位艺人的“因为你听过”推荐，包含专辑和歌曲",
    "pl.eyebrow": "歌单", "pl.title": "你的歌单，来自任何地方", "pl.lead": "“导入歌单…”可以读取 CSV 文件，包括其他服务导出的文件，并按链接、ISRC、歌名和艺人，或在你的来源中搜索，找到每一首歌曲。找不到的歌曲会一一列出。", "pl.export.t": "导出歌单…", "pl.export.d": "将歌单写成 CSV 文件，每首歌曲按顺序排列；来自你的来源的歌曲会附上来源和链接。", "pl.csv.cap": "在 Jellyfesh Web 中导入的 CSV 歌单，使用示例音乐。", "alt.csv": "导入 CSV 歌单：找到 6/8 首歌曲，并列出没找到的两首", "pl.ai.t": "AI 分类", "pl.ai.d": "按语言、歌手、风格或情绪为歌单分组，然后按分组排序，或为每个分组创建一个歌单。一切都在你的设备上完成；它的文本模型只在你要求时下载一次，并经过校验。", "pl.ai.web": "Jellyfesh Web 可按语言、歌手和已标注的风格分组；按情绪分组和推测风格需要使用应用。", "pl.ai.cap": "Jellyfesh Web 中按语言分组的歌单，使用示例音乐。", "alt.sort": "歌单的“分类”面板，按语言分组：英语、日语、韩语、中文和未知语言",
    "snd.eyebrow": "声音", "snd.title": "音质看得见，也由你选择。", "snd.lead": "播放栏中的标记显示正在播放的音质：高解析度无损、无损、高或标准。它的菜单显示音频格式，并提供“自动”以及来源具备的各档音质：来源提供时有“母带”和“高解析度”，以及无损、高、标准和低。“自动”播放无损，在按流量计费的网络上则播放“高”。", "snd.info.t": "显示简介", "snd.info.d": "“关于这首歌”，然后是“音频”：音质、正在解码的格式、比特率、文件大小和 ReplayGain，你的文件和来源中的歌曲都一样。", "snd.mini.t": "迷你播放器", "snd.mini.d": "封面、控制按钮和正在演唱的那一行，显示在浮于其他窗口之上的小窗口中。按 Ctrl+M 打开（Mac 上为 ⌥⌘M）。在 Android 上是画中画，在 Chromium 内核浏览器中是画中画窗口。",
    "alt.quality": "从播放栏打开的“串流音质”菜单：自动、无损、高、标准和低", "alt.info": "“正在播放”的信息面板：“关于这首歌”，以及音质为“无损”的“音频”",
    "snd.bar.t": "播放栏", "snd.bar.d": "歌曲旁边保留爱心，歌名下方的艺人和专辑可以直接打开它们的页面。空间不够时，它会先收起音量和迷你播放器按钮，而不是挤占歌名。",
    "off.eyebrow": "离线", "off.title": "把你的服务器带在身边", "off.lead": "在你自己的 Jellyfin 或 Navidrome 服务器允许下载时，下载歌曲、专辑和歌单，离线播放。", "off.files.t": "你的文件夹，你的命名", "off.files.d": "选择文件夹、文件的命名方式，以及是否添加封面、歌词和标签。“原始”逐字节保留原文件；“高”“标准”“低”由你的服务器转码。", "off.queue.t": "不会中断的下载", "off.queue.d": "从中断处继续，网络出错后自动重试，离线时等待，也可以在按流量计费的网络上暂停。已下载的歌曲播放本地文件，并带有“已下载”标记。", "off.note": "Spotify 以及官方的 QQ 音乐和网易云音乐插件不提供下载。Jellyfesh Web 则通过浏览器保存歌曲文件。",
    "off.cap": "Jellyfesh Web 中歌曲菜单里的“下载”，使用示例音乐。", "alt.download": "服务器专辑中一首歌曲的“更多”菜单：下一首播放、最后播放、添加到歌单…、收藏、下载、前往专辑、前往艺人和显示简介", "off.community.t": "社区插件也能下载", "off.community.d": "非官方的 QQ 音乐和网易云音乐插件可以下载你的账号本来就能播放的歌曲，前提是你在看过唯一一次警告后允许了非官方插件。试听片段和受保护的文件会被拒绝，任何内容都不会被解密。",
    "des.eyebrow": "设计", "des.lead": "封面色调的极光洒满整个空间，玻璃只用在恰当之处，“正在播放”的舞台上是大字歌词。浅色与深色皆可，并处处遵循“减少动态效果和透明度”。", "des.art": "封面背景，浅色", "des.misty": "Misty 背景，深色",
    "alt.art": "使用封面背景的“正在播放”，浅色", "alt.misty": "使用 Misty 背景的“正在播放”，深色",
    "des.blur.t": "模糊封面", "des.blur.d": "第三种“正在播放”背景：封面本身铺满窗口，经过模糊和调色，无论什么封面，文字都清晰可读。每首歌只绘制一次，而不是逐帧绘制。", "des.blur.cap": "Jellyfesh Web 中的模糊封面背景，使用示例音乐。", "alt.blur": "使用模糊封面背景的“正在播放”：模糊的封面铺满歌词后面的窗口", "des.panel.t": "面板材质", "des.panel.d": "菜单和弹出面板默认显示在不透明的表面上，后面的内容不会透出来。在“设置 › 外观”中选择“磨砂”，页面就会隐约透过它们显示出来。", "des.m12.t": "Misty 1.2", "des.m12.d": "侧边栏采用 Mist 玻璃，每个表面只有一道边缘和一层阴影，当前位置和正在播放的歌曲取用封面的颜色，返回时会回到你打开的那张卡片或那一行。",
    "des.cz.t": "自定义", "des.cz.d": "圆角、玻璃、极光、字体、文字大小和密度；歌词的字重、光晕和颜色；侧边栏与首页的顺序；三种“正在播放”布局和三种播放栏样式。每项更改即时生效。",
    "pro.t": "Jellyfesh Pro", "pro.d": "Jellyfesh 免费。Pro 增加 AI 歌词、AI 分类和自定义，在公开测试期间对所有人免费。",
    "ev.eyebrow": "无处不在", "ev.title": "一个 Jellyfesh，五个应用", "ev.lead": "在 macOS、Windows、Linux、Android 和网页上，同样的位置、用词和布局，都基于同一个小巧的 Rust 内核原生绘制，并使用系统自己的菜单、媒体键和辅助功能。", "ev.rows.t": "每一行都有播放、爱心和“更多”", "ev.rows.d": "每首歌曲的那一行都有播放按钮、爱心和“更多”，右键点按或长按即可打开它的菜单。“添加到歌单…”也能添加来源中的整张专辑或整个歌单，播放队列中的歌曲也能在其服务中打开。", "ev.comments.t": "评论", "ev.comments.d": "提供评论的来源会在“正在播放”中多出一个评论面板，热门评论在前。目前提供评论的是社区版网易云音乐插件。", "ev.lang.t": "四种语言", "ev.lang.d": "英语、简体中文、繁体中文和日语，每个应用都支持。",
    "alt.album": "一张专辑：每一行都有爱心，指针下方那一行显示播放按钮", "alt.homePhone": "手机上的首页：资料库规模之后是“为你推荐”，标签栏位于底部",
    "alt.albumPhone": "手机上的同一张专辑，标签栏位于底部",
    "pv.eyebrow": "隐私", "pv.lead": "无需账号，没有统计分析，也没有追踪。你的音乐库、歌单和播放记录都留在你的设备上。", "pv.sandbox.d": "每个在线来源都是一个 WebAssembly 插件，只能连接其清单中列出的服务器，并受严格的 CPU、内存和时间限制。", "pv.keys.t": "登录信息存于钥匙串", "pv.keys.d": "登录令牌保存在系统钥匙串中，密码从不保存。", "pv.community.t": "非官方插件默认关闭", "pv.community.d": "非官方插件随应用一起提供，但在你打开“允许非官方插件”之前始终保持关闭；打开时会先显示一次警告，说明它们的性质。", "pv.more": "阅读隐私说明",
    "get.title": "获取 Jellyfesh", "get.lead": "免费提供 macOS、Windows、Linux 和 Android 版，也可以在浏览器中使用。", "get.version": "版本 {version} · 公开测试版", "get.all": "全部下载、安装说明和校验值", "get.beta": "公开测试版：可以日常使用，仍在快速变化。",
    "fx.note": "画面为 Jellyfesh Web 播放测试服务器中的示例音乐。部分功能因平台和设备而异。",
  },
  "zh-Hant": {
    "nav.home": "首頁", "nav.download": "下載", "nav.privacy": "隱私",
    "hero.title": "優雅、輕盈的音樂播放器",
    "hero.sub": "本機與線上音樂，歌詞逐字跟隨。支援 macOS、Windows、Linux、Android 與網頁。",
    "hero.download": "下載", "hero.notes": "更新內容",
    "hero.web": "開啟 Jellyfesh Web", "hero.downloadFor": "下載 {os} 版", "hero.sample": "Jellyfesh Web，播放範例音樂。",
    "features.title": "為聆聽而生",
    "features.lead": "由一個小巧的 Rust 核心完成工作，每個系統上都是原生應用程式。",
    "f1.t": "每個字，都準時", "f1.d": "逐字歌詞，含翻譯與羅馬拼音，與你聽到的聲音同步呈現。",
    "f2.t": "專輯渾然一體", "f2.d": "無縫播放、淡入淡出、ReplayGain、10 段等化器，以及僅在需要時介入的限幅器。",
    "f3.t": "你的伺服器，沙盒執行", "f3.d": "線上來源以外掛形式在嚴格的沙盒中執行，率先支援 Subsonic、Navidrome 與 Jellyfin。",
    "f4.t": "輕裝上陣", "f4.d": "原生應用程式，共用同一個 Rust 核心。畫面靜止時，不做任何繪製。",
    "f5.t": "色彩取自封面", "f5.d": "主題隨封面變化，文字在每個像素上都清晰可讀。",
    "f6.t": "隱私為本", "f6.d": "無需帳號，沒有追蹤。你的音樂庫只留在你的裝置上。",
    "shots.title": "搶先一覽", "shots.lead": "Linux 上的 Jellyfesh 與 Jellyfesh Web，播放的是虛構的範例音樂。",
    "film.title": "70 秒看公開測試版 v0.0.7", "film.lead": "AI 歌詞、自訂、探索頁、歌詞列和桌面歌詞，盡在一部短片。",
    "film.caption": "模擬畫面，範例內容。部分功能因平台和裝置而異。", "film.download": "下載短片（MP4）",
    "footer.rights": "© 2026 Jellyfesh。保留所有權利。", "footer.notices": "第三方聲明", "footer.legal": "法律資訊", "footer.source": "原始碼",
    "dl.title": "下載 Jellyfesh",
    "dl.lead": "版本 {version}：每個系統一個下載，下方的說明介紹了安裝方式。",
    "dl.forYou": "適用於本裝置", "dl.soon": "即將推出",
    "dl.soonNote": "本次發行尚未包含。",
    "dl.verify": "可用 sha256sum（Linux）、shasum -a 256（macOS）或 Get-FileHash（Windows）核對下載檔案與所示 SHA-256 是否相符。",
    "dl.community": "社群外掛", "dl.community.req": "適用於上述應用程式的非官方網易雲音樂與 QQ 音樂外掛",
    "dl.community.note": "這裡的應用程式已內建這些外掛，在你開啟「允許非官方外掛」之前保持關閉。如需重新安裝，請解壓縮並閱讀 README，然後在「設定 → 來源 → 從檔案安裝…」中安裝。",
    "dl.web": "網頁版", "dl.web.req": "在瀏覽器中使用：新版 Chrome、Edge、Firefox 或 Safari · 適用於你的 Subsonic、Navidrome 或 Jellyfin 伺服器",
    "dl.web.note": "無需安裝；也可以加入主畫面或 Dock。zip 檔是同一個應用程式，可放在你自己的伺服器旁架設。",
    "dl.unavailable": "無法載入下載清單。請從網站開啟此頁面，而不是從本機檔案開啟。",
    "os.macos": "macOS", "os.macos.req": "macOS 14.2 或更新版本 · Apple 晶片與 Intel",
    "os.macos.note": "開啟磁碟映像檔，將 Jellyfesh 拖到「應用程式」檔案夾。如果 macOS 表示無法檢查此 App，請在「系統設定 → 隱私權與安全性」中允許開啟。",
    "os.windows": "Windows", "os.windows.req": "Windows 10（1809）或更新版本 · x64 與 Arm64",
    "os.windows.note": "執行安裝程式：它會為你安裝 Jellyfesh，無需系統管理員權限。如出現 SmartScreen，請按「其他資訊」，再按「仍要執行」。",
    "os.linux": "Linux", "os.linux.req": "任何支援 Flatpak 的發行版 · x86_64",
    "os.linux.note": "用 flatpak install --user 加上檔案名稱安裝；GNOME 執行環境來自 Flathub。",
    "os.android": "Android", "os.android.req": "Android 8.0 或更新版本",
    "os.android.note": "Android 詢問時，請允許安裝來自此來源的應用程式。",
    "privacy.title": "隱私",
    "privacy.p1": "Jellyfesh 無需帳號，沒有統計分析，也沒有追蹤。它不會向任何地方傳送關於你或你的音樂庫的資訊。",
    "privacy.p2": "你的音樂庫、播放清單、設定與播放紀錄都儲存在你的裝置上。",
    "privacy.p3": "線上來源是你自行選擇安裝的外掛。外掛只會連線至其資訊清單中列出的伺服器（例如你自己的 Subsonic 或 Jellyfin 伺服器），且只執行你要求的操作。登入權杖儲存在系統鑰匙圈中，密碼從不儲存。",
    "privacy.p4": "非官方外掛預設關閉。在你允許它們之前，Jellyfesh 會說明一次：它們屬於非官方外掛，並可能違反所連線服務的條款。",
    "privacy.p5": "本網站不使用 Cookie、統計分析，也不載入任何第三方指令碼或字型。",
    "privacy.p6": "AI 歌詞預設在你的裝置上產生，不會傳送任何內容。語音模型只在你要求時從 Hugging Face 下載。線上模式下，歌曲的音訊會在你同意之後，使用你自己的金鑰傳送給你選擇的服務商（例如 OpenAI 或 Groq），並適用該服務商的條款與隱私權政策。",
    "privacy.p7": "從本網站下載的 Jellyfesh 在開啟「自動檢查更新」時，每天向 GitHub 檢查一次是否有新版本。應用程式商店版本由商店負責更新，在商店中的購買由 Apple、Microsoft 或 Google 處理。",
    "privacy.p8": "來源中的喜歡與播放清單來自你自己的帳號，並儲存在你的裝置上，以便離線查看；當你登出該來源或解除安裝時會被刪除。下載的歌曲以檔案形式儲存在你選擇的資料夾中，只留在你的裝置上。Jellyfesh 只在選擇串流音質與暫停下載時查看你的網路是否按流量計費，並且不會告訴任何人。",
    "privacy.p9": "AI 分類完全在你的裝置上依語言、歌手、風格和情緒為播放清單分組；關於你的歌曲、歌詞和分組的任何資訊都不會離開裝置。它的文字模型只在你要求時從 Jellyfesh 在 GitHub 上的發行版本下載一次，使用前會核對校驗碼。它記住的分組結果儲存在你的裝置上，「清除分類結果」會將其刪除。",
    "privacy.p10": "如果你輸入 Jellyfesh Pro 啟用碼，Jellyfesh 會從 GitHub 下載公開的有效啟用碼清單來檢查它：在你輸入時，以及在啟動檢查開啟期間每次開啟應用程式時。下載時不會傳送啟用碼，也不會傳送任何能識別你的資訊；檢查在你的裝置上進行。沒有啟用碼時，Jellyfesh 從不下載該清單。",
    "alt.hero": "Jellyfesh Web 的「正在播放」，深色，歌詞跟隨歌曲", "alt.heroPhone": "手機上的歌詞，每行附有翻譯",
    "ly.eyebrow": "歌詞", "ly.sample": "虛構歌曲的範例歌詞。", "ly.lead": "正在演唱的那一行逐字填滿，與你聽到的聲音相差約 10 毫秒以內；歌詞附有翻譯與羅馬拼音時一併顯示。", "ly.formats.t": "用你已有的歌詞", "ly.formats.d": "逐字或逐行：LRC、增強型 LRC、TTML 與 WebVTT，來自你的檔案和提供歌詞的來源。", "ly.bar.t": "歌詞列", "ly.bar.d": "正在演唱的那一行連同翻譯，顯示在每個頁面的播放列中。", "ly.desk.t": "桌面歌詞", "ly.desk.d": "浮在其他應用程式之上的視窗，顯示目前這一行與下一行。鎖定後，點按會穿透到下方。支援 macOS、Windows、Linux（X11）與 Chromium 核心瀏覽器。", "ly.ai.t": "AI 歌詞", "ly.ai.d": "為沒有歌詞的歌曲產生同步歌詞，為純文字歌詞加上時間軸：可在你的裝置上用開源 Whisper 模型完成，也可在線上使用你自己的 OpenAI、Groq 或自架服務的金鑰，且只在你同意傳送歌曲之後。產生的歌詞一律附有標示。", "ly.ai.web": "Jellyfesh Web 僅支援線上產生歌詞。",
    "alt.bar": "播放列：正在演唱的那一行、它的翻譯、愛心與「無損」標記",
    "pro.badge": "Pro",
    "tour.eyebrow": "資料庫", "tour.title": "你的音樂與你的服務，匯聚一處", "tour.lead": "你自己的檔案夾、你的伺服器和你使用的服務，並列在同一個資料庫中。", "tour.lib.t": "你的音樂，賞心悅目", "tour.lib.d": "來自你自己檔案夾的專輯、藝人、歌曲、播放清單、最愛與播放紀錄，檔案夾會自動保持最新。搜尋很快，簡短的中文和日文關鍵字也找得到。", "tour.src.t": "伺服器與服務，盡在一處", "tour.src.d": "Jellyfin、Navidrome 與其他 Subsonic 伺服器，以及透過官方外掛接入的 QQ 音樂、Spotify 和網易雲音樂（測試版）。每個來源都是在嚴格沙盒中執行的外掛。", "tour.disc.t": "每個來源都有探索頁", "tour.disc.d": "每個來源都會開啟它自己的探索頁：每日推薦、排行榜、新專輯與近期專輯、你的播放清單，服務提供什麼就顯示什麼。資料庫的探索頁就是首頁。", "tour.search.t": "依來源搜尋", "tour.search.d": "一次搜尋同時查詢你的資料庫和你設定好的每個來源：全部、資料庫，以及每個來源各自的分頁，包含歌曲、專輯、藝人與播放清單，並可「顯示更多」。各個來源並行回應，速度約為早期版本的兩倍，慢的來源也不會拖住其他來源。條款禁止混合結果的服務保有自己的分頁。", "tour.likes.t": "來自各個來源的喜歡與播放清單", "tour.likes.d": "「最愛」顯示每個已登入來源中你喜歡的歌曲、專輯和藝人；「專輯」和「藝人」在你自己的之後加上來源中你喜歡的專輯和追蹤的藝人，「播放清單」則加上它的播放清單。這些都儲存在你的裝置上，離線也能查看；「儲存為播放清單…」可以複製一份到 Jellyfesh。",
    "tour.acc.t": "一個來源，多個帳號", "tour.acc.d": "一個來源可以保留多個帳號，在來源頁面「瀏覽」旁邊的「帳號」中，或在「設定 › 來源」中切換。每個帳號都有各自的喜歡、播放清單與登入資訊。頁面末尾列出這個來源為 Jellyfesh 提供的內容。",
    "alt.home": "首頁：最近加入的專輯和最近播放的歌曲", "alt.sources": "來源頁面，兩個伺服器已登入", "alt.discover": "伺服器的探索頁：最近加入與最常播放", "alt.search": "來自單一來源的搜尋結果，位於它自己的分頁中", "alt.favs": "最愛：你自己的最愛下方是伺服器中喜歡的歌曲",
    "alt.accounts": "伺服器的頁面，「帳號」選單已開啟：兩個帳號、「新增帳號…」和「登出」",
    "for.eyebrow": "為你推薦", "for.title": "為你精選", "for.lead": "每個提供推薦的已登入來源（例如 QQ 音樂和網易雲音樂）都會以自己的名字列出一排推薦。接著是「因為你聽過……」：從你的資料庫和歌曲來源中，找出你最近播放的藝人的更多作品。在手機上，「為你推薦」是首頁中的一個區塊。", "for.cap": "Jellyfesh Web 中的「為你推薦」：電腦上的頁面和手機首頁中的區塊，使用範例音樂。", "alt.forYou": "為你推薦：兩位藝人的「因為你聽過」推薦，包含專輯和歌曲",
    "pl.eyebrow": "播放清單", "pl.title": "你的播放清單，來自任何地方", "pl.lead": "「匯入播放清單…」可以讀取 CSV 檔案，包括其他服務匯出的檔案，並依連結、ISRC、歌名和藝人，或在你的來源中搜尋，找到每一首歌曲。找不到的歌曲會一一列出。", "pl.export.t": "匯出播放清單…", "pl.export.d": "將播放清單寫成 CSV 檔案，每首歌曲依序排列；來自你的來源的歌曲會附上來源和連結。", "pl.csv.cap": "在 Jellyfesh Web 中匯入的 CSV 播放清單，使用範例音樂。", "alt.csv": "匯入 CSV 播放清單：找到 6/8 首歌曲，並列出沒找到的兩首", "pl.ai.t": "AI 分類", "pl.ai.d": "依語言、歌手、風格或情緒為播放清單分組，然後按分組排序，或為每個分組建立一個播放清單。一切都在你的裝置上完成；它的文字模型只在你要求時下載一次，並經過校驗。", "pl.ai.web": "Jellyfesh Web 可依語言、歌手和已標註的風格分組；依情緒分組和推測風格需要使用應用程式。", "pl.ai.cap": "Jellyfesh Web 中依語言分組的播放清單，使用範例音樂。", "alt.sort": "播放清單的「分類」面板，依語言分組：英文、日文、韓文、中文和未知語言",
    "snd.eyebrow": "聲音", "snd.title": "音質看得見，也由你選擇。", "snd.lead": "播放列中的標記顯示正在播放的音質：高解析度無損、無損、高或標準。它的選單顯示音訊格式，並提供「自動」以及來源具備的各檔音質：來源提供時有「母帶」和「高解析度」，以及無損、高、標準與低。「自動」播放無損，在按流量計費的網路上則播放「高」。", "snd.info.t": "顯示簡介", "snd.info.d": "「關於這首歌」，接著是「音訊」：音質、正在解碼的格式、位元率、檔案大小和 ReplayGain，你的檔案與來源中的歌曲都一樣。", "snd.mini.t": "迷你播放器", "snd.mini.d": "封面、控制按鈕和正在演唱的那一行，顯示在浮於其他視窗之上的小視窗中。按 Ctrl+M 開啟（Mac 上為 ⌥⌘M）。在 Android 上是子母畫面，在 Chromium 核心瀏覽器中是子母畫面視窗。",
    "alt.quality": "從播放列開啟的「串流音質」選單：自動、無損、高、標準與低", "alt.info": "「正在播放」的資訊面板：「關於這首歌」，以及音質為「無損」的「音訊」",
    "snd.bar.t": "播放列", "snd.bar.d": "歌曲旁邊保留愛心，歌名下方的藝人與專輯可以直接開啟它們的頁面。空間不夠時，它會先收起音量和迷你播放器按鈕，而不是擠佔歌名。",
    "off.eyebrow": "離線", "off.title": "把你的伺服器帶在身邊", "off.lead": "在你自己的 Jellyfin 或 Navidrome 伺服器允許下載時，下載歌曲、專輯與播放清單，離線播放。", "off.files.t": "你的檔案夾，你的命名", "off.files.d": "選擇檔案夾、檔案的命名方式，以及是否加入封面、歌詞與標籤。「原始」逐位元組保留原檔；「高」「標準」「低」由你的伺服器轉碼。", "off.queue.t": "不會中斷的下載", "off.queue.d": "從中斷處繼續，網路出錯後自動重試，離線時等待，也可以在按流量計費的網路上暫停。已下載的歌曲播放本機檔案，並帶有「已下載」標記。", "off.note": "Spotify 以及官方的 QQ 音樂和網易雲音樂外掛不提供下載。Jellyfesh Web 則透過瀏覽器儲存歌曲檔案。",
    "off.cap": "Jellyfesh Web 中歌曲選單裡的「下載」，使用範例音樂。", "alt.download": "伺服器專輯中一首歌曲的「更多」選單：接著播放、最後播放、加入播放清單…、加入最愛、下載、前往專輯、前往藝人和顯示簡介", "off.community.t": "社群外掛也能下載", "off.community.d": "非官方的 QQ 音樂和網易雲音樂外掛可以下載你的帳號本來就能播放的歌曲，前提是你在看過唯一一次警告後允許了非官方外掛。試聽片段和受保護的檔案會被拒絕，任何內容都不會被解密。",
    "des.eyebrow": "設計", "des.lead": "封面色調的極光灑滿整個空間，玻璃只用在恰當之處，「正在播放」的舞台上是大字歌詞。淺色與深色皆可，並處處遵循「減少動態效果和透明度」。", "des.art": "封面背景，淺色", "des.misty": "Misty 背景，深色",
    "alt.art": "使用封面背景的「正在播放」，淺色", "alt.misty": "使用 Misty 背景的「正在播放」，深色",
    "des.blur.t": "模糊封面", "des.blur.d": "第三種「正在播放」背景：封面本身鋪滿視窗，經過模糊與調色，無論什麼封面，文字都清晰可讀。每首歌只繪製一次，而不是逐格繪製。", "des.blur.cap": "Jellyfesh Web 中的模糊封面背景，使用範例音樂。", "alt.blur": "使用模糊封面背景的「正在播放」：模糊的封面鋪滿歌詞後面的視窗", "des.panel.t": "面板材質", "des.panel.d": "選單和彈出式面板預設顯示在不透明的表面上，後面的內容不會透出來。在「設定 › 外觀」中選擇「磨砂」，頁面就會隱約透過它們顯示出來。", "des.m12.t": "Misty 1.2", "des.m12.d": "側邊欄採用 Mist 玻璃，每個表面只有一道邊緣和一層陰影，目前位置和正在播放的歌曲取用封面的顏色，返回時會回到你開啟的那張卡片或那一列。",
    "des.cz.t": "自訂", "des.cz.d": "圓角、玻璃、極光、字體、文字大小與密度；歌詞的字重、光暈與顏色；側邊欄與首頁的順序；三種「正在播放」版面與三種播放列樣式。每項變更即時呈現。",
    "pro.t": "Jellyfesh Pro", "pro.d": "Jellyfesh 免費。Pro 增加 AI 歌詞、AI 分類與自訂，在公開測試期間對所有人免費。",
    "ev.eyebrow": "無所不在", "ev.title": "一個 Jellyfesh，五個應用程式", "ev.lead": "在 macOS、Windows、Linux、Android 與網頁上，同樣的位置、用詞與版面，都以同一個小巧的 Rust 核心原生繪製，並使用系統本身的選單、媒體鍵與輔助使用功能。", "ev.rows.t": "每一列都有播放、愛心和「更多」", "ev.rows.d": "每首歌曲的那一列都有播放按鈕、愛心和「更多」，按右鍵或長按即可開啟它的選單。「加入播放清單…」也能加入來源中的整張專輯或整個播放清單，播放佇列中的歌曲也能在其服務中開啟。", "ev.comments.t": "評論", "ev.comments.d": "提供評論的來源會在「正在播放」中多出一個評論面板，熱門評論在前。目前提供評論的是社群版網易雲音樂外掛。", "ev.lang.t": "四種語言", "ev.lang.d": "英文、簡體中文、繁體中文與日文，每個應用程式都支援。",
    "alt.album": "一張專輯：每一列都有愛心，指標下方那一列顯示播放按鈕", "alt.homePhone": "手機上的首頁：資料庫規模之後是「為你推薦」，分頁列位於底部",
    "alt.albumPhone": "手機上的同一張專輯，分頁列位於底部",
    "pv.eyebrow": "隱私", "pv.lead": "無需帳號，沒有統計分析，也沒有追蹤。你的音樂庫、播放清單與播放紀錄都留在你的裝置上。", "pv.sandbox.d": "每個線上來源都是一個 WebAssembly 外掛，只能連線至其資訊清單中列出的伺服器，並受嚴格的 CPU、記憶體與時間限制。", "pv.keys.t": "登入資訊存於鑰匙圈", "pv.keys.d": "登入權杖儲存在系統鑰匙圈中，密碼從不儲存。", "pv.community.t": "非官方外掛預設關閉", "pv.community.d": "非官方外掛隨應用程式一起提供，但在你開啟「允許非官方外掛」之前一律保持關閉；開啟時會先顯示一次警告，說明它們的性質。", "pv.more": "閱讀隱私說明",
    "get.title": "取得 Jellyfesh", "get.lead": "免費提供 macOS、Windows、Linux 與 Android 版，也可以在瀏覽器中使用。", "get.version": "版本 {version} · 公開測試版", "get.all": "全部下載、安裝說明與檢查碼", "get.beta": "公開測試版：可以日常使用，仍在快速變化。",
    "fx.note": "畫面為 Jellyfesh Web 播放測試伺服器中的範例音樂。部分功能因平台和裝置而異。",
  },
  ja: {
    "nav.home": "ホーム", "nav.download": "ダウンロード", "nav.privacy": "プライバシー",
    "hero.title": "上品で、とても軽い音楽プレーヤー",
    "hero.sub": "ローカルもオンラインも。歌詞は一語ずつ寄り添います。macOS、Windows、Linux、Android、Web に対応。",
    "hero.download": "ダウンロード", "hero.notes": "新機能",
    "hero.web": "Jellyfesh Web を開く", "hero.downloadFor": "{os} 版をダウンロード", "hero.sample": "サンプル音楽を再生中の Jellyfesh Web。",
    "features.title": "聴くためにつくられました",
    "features.lead": "小さな Rust コアがすべてを担い、各システムにはネイティブのアプリを。",
    "f1.t": "一語一語、ぴったりに", "f1.d": "翻訳とローマ字付きの逐語歌詞を、聴こえる音に合わせて表示します。",
    "f2.t": "アルバムをひとつながりで", "f2.d": "ギャップレス再生、クロスフェード、ReplayGain、10 バンドのイコライザー、必要なときだけ働くリミッター。",
    "f3.t": "あなたのサーバーを、サンドボックスで", "f3.d": "オンラインのソースは厳格なサンドボックス内のプラグイン。まずは Subsonic、Navidrome、Jellyfin に対応します。",
    "f4.t": "マシンにやさしく", "f4.d": "ひとつの Rust コアの上にネイティブアプリ。画面が動かないときは、何も描きません。",
    "f5.t": "色はジャケットから", "f5.d": "テーマはアートワークに合わせて変わり、文字はどこでも読みやすいまま。",
    "f6.t": "プライバシーを第一に", "f6.d": "アカウント不要、トラッキングなし。ライブラリはあなたのデバイスに。",
    "shots.title": "ひと足先に", "shots.lead": "Linux 版の Jellyfesh と Jellyfesh Web。再生しているのは架空のサンプル音楽です。",
    "film.title": "70 秒で見るパブリックベータ v0.0.7", "film.lead": "AI 歌詞、カスタマイズ、見つける、歌詞バー、デスクトップ歌詞を短い映像で。",
    "film.caption": "画面はシミュレーションで、内容はサンプルです。一部の機能はプラットフォームやデバイスによって異なります。", "film.download": "映像をダウンロード（MP4）",
    "footer.rights": "© 2026 Jellyfesh. All rights reserved.", "footer.notices": "サードパーティのライセンス", "footer.legal": "法的情報", "footer.source": "ソース",
    "dl.title": "Jellyfesh をダウンロード",
    "dl.lead": "バージョン {version}：システムごとにひとつのダウンロードです。インストール方法は各システムの下に記載しています。",
    "dl.forYou": "このデバイス向け", "dl.soon": "近日公開",
    "dl.soonNote": "このリリースにはまだ含まれていません。",
    "dl.verify": "sha256sum（Linux）、shasum -a 256（macOS）、Get-FileHash（Windows）で、表示されている SHA-256 と照合できます。",
    "dl.community": "コミュニティプラグイン", "dl.community.req": "上記アプリ向けの非公式 NetEase Cloud Music・QQ Music プラグイン",
    "dl.community.note": "ここにあるアプリにはすでに含まれていて、「非公式プラグインを許可」をオンにするまではオフのままです。入れ直すときは、展開して README を読んでから、「設定 → ソース → ファイルからインストール…」で追加してください。",
    "dl.web": "Web 版", "dl.web.req": "ブラウザで使えます：最新の Chrome・Edge・Firefox・Safari · Subsonic・Navidrome・Jellyfin サーバー向け",
    "dl.web.note": "インストールは不要です。ホーム画面や Dock に追加することもできます。zip は同じアプリで、自分のサーバーの隣でホストするためのものです。",
    "dl.unavailable": "ダウンロード一覧を読み込めませんでした。ファイルからではなく、ウェブサイトからこのページを開いてください。",
    "os.macos": "macOS", "os.macos.req": "macOS 14.2 以降 · Apple シリコンと Intel",
    "os.macos.note": "ディスクイメージを開き、Jellyfesh を「アプリケーション」フォルダにドラッグしてください。macOS がアプリを確認できないと表示した場合は、「システム設定 → プライバシーとセキュリティ」で開くことを許可してください。",
    "os.windows": "Windows", "os.windows.req": "Windows 10（1809）以降 · x64 と Arm64",
    "os.windows.note": "セットアップを実行すると、管理者権限なしで Jellyfesh がインストールされます。SmartScreen が表示されたら「詳細情報」→「実行」を選んでください。",
    "os.linux": "Linux", "os.linux.req": "Flatpak が使えるディストリビューション · x86_64",
    "os.linux.note": "flatpak install --user にファイル名を付けてインストールしてください。GNOME ランタイムは Flathub から入ります。",
    "os.android": "Android", "os.android.req": "Android 8.0 以降",
    "os.android.note": "Android に確認されたら、このソースからのインストールを許可してください。",
    "privacy.title": "プライバシー",
    "privacy.p1": "Jellyfesh にはアカウントも、解析も、トラッキングもありません。あなたやライブラリに関する情報をどこにも送信しません。",
    "privacy.p2": "ライブラリ、プレイリスト、設定、再生履歴はあなたのデバイスに保存されます。",
    "privacy.p3": "オンラインのソースは、あなたが選んでインストールするプラグインです。プラグインはマニフェストに記載されたサーバー（あなたの Subsonic や Jellyfin サーバーなど）にだけ、頼まれたことのためにだけ接続します。サインインのトークンはシステムのキーチェーンに保管され、パスワードは保存されません。",
    "privacy.p4": "非公式プラグインは初期状態でオフです。許可する前に一度だけ、非公式であり、接続先のサービスの規約に反する可能性があることを説明します。",
    "privacy.p5": "このウェブサイトは Cookie、解析、サードパーティのスクリプトやフォントを使用しません。",
    "privacy.p6": "AI 歌詞は標準ではデバイス上で歌詞を作り、何も外部に送りません。音声モデルは、あなたが求めたときだけ Hugging Face からダウンロードされます。オンラインモードでは、あなたが同意した後にだけ、曲の音声があなた自身のキーで、あなたが選んだプロバイダー（OpenAI や Groq など）に送られます。そのプロバイダーの規約とプライバシーポリシーが適用されます。",
    "privacy.p7": "このウェブサイトからダウンロードした Jellyfesh は、「アップデートを自動的に確認」がオンのとき、1 日に 1 回 GitHub で新しいバージョンを確認します。ストア版はストアが更新し、ストアでの購入は Apple、Microsoft、Google が処理します。",
    "privacy.p8": "ソースの「いいね」とプレイリストはあなた自身のアカウントから取得し、オフラインでも表示できるようデバイスに保存します。そのソースからサインアウトするか、アンインストールすると削除されます。ダウンロードした曲は、あなたが選んだフォルダーにファイルとして保存され、デバイスの外には出ません。Jellyfesh は、ストリーミングの音質を選ぶときとダウンロードを一時停止するときだけ、接続が従量制かどうかを確認し、その情報を誰にも送りません。",
    "privacy.p9": "AI 分類は、プレイリストを言語・歌手・スタイル・ムードでグループ分けする処理をすべてデバイス上で行います。曲や歌詞、グループに関する情報がデバイスの外に出ることはありません。テキストモデルは、あなたが求めたときに一度だけ GitHub 上の Jellyfesh のリリースからダウンロードされ、使う前にチェックサムが確認されます。記憶したグループはデバイスに保存され、「分類結果を消去」で削除できます。",
    "privacy.p10": "Jellyfesh Pro のコードを入力すると、Jellyfesh はそれを確認するために、有効なコードの公開一覧を GitHub からダウンロードします。入力したときと、起動時の確認がオンの間はアプリを開くたびに行います。ダウンロードではコードも、あなたを識別する情報も送信せず、確認はデバイス上で行われます。コードがなければ、Jellyfesh がこの一覧をダウンロードすることはありません。",
    "alt.hero": "Jellyfesh Web の再生中画面（ダーク）。歌詞が曲に合わせて進みます", "alt.heroPhone": "スマートフォンの歌詞。各行に訳が付いています",
    "ly.eyebrow": "歌詞", "ly.sample": "架空の曲のサンプル歌詞です。", "ly.lead": "歌っている行が一語ずつ満ちていきます。聴こえる音とのずれは約 10 ミリ秒以内。歌詞に訳やローマ字があれば一緒に表示します。", "ly.formats.t": "手持ちの歌詞をそのまま", "ly.formats.d": "語ごとのタイミングでも行ごとでも。LRC、拡張 LRC、TTML、WebVTT に対応し、ファイルからも、歌詞を提供するソースからも読み込みます。", "ly.bar.t": "歌詞バー", "ly.bar.d": "歌っている行を訳と一緒に、どのページでもプレーヤーバーに表示します。", "ly.desk.t": "デスクトップ歌詞", "ly.desk.d": "ほかのアプリの上に浮かぶウインドウに、今の行と次の行を表示します。ロックすると、クリックは下のアプリに届きます。macOS、Windows、Linux（X11）、Chromium 系ブラウザに対応。", "ly.ai.t": "AI 歌詞", "ly.ai.d": "歌詞のない曲には同期歌詞を、テキストだけの歌詞にはタイミングを付けます。オープンな Whisper モデルを使ってデバイス上で、またはあなた自身の OpenAI・Groq・セルフホストのキーを使ってオンラインで。曲を送るのは、あなたが同意したときだけです。作成した歌詞には必ずその旨が表示されます。", "ly.ai.web": "Jellyfesh Web ではオンラインでのみ作成できます。",
    "alt.bar": "プレーヤーバー。歌っている行とその訳、ハート、「ロスレス」のバッジ",
    "pro.badge": "Pro",
    "tour.eyebrow": "ライブラリ", "tour.title": "あなたの音楽と、あなたのサービスを、ひとつに", "tour.lead": "自分のフォルダも、自分のサーバーも、使っているサービスも、ひとつのライブラリに並びます。", "tour.lib.t": "あなたの音楽を、美しく", "tour.lib.d": "自分のフォルダのアルバム、アーティスト、曲、プレイリスト、お気に入り、再生履歴。フォルダは自動で最新に保たれます。検索は速く、短い日本語や中国語でも見つかります。", "tour.src.t": "サーバーもサービスも、ひとつの場所に", "tour.src.d": "Jellyfin、Navidrome などの Subsonic サーバー、そして公式プラグインで QQ Music、Spotify、NetEase Cloud Music（ベータ）。どのソースも厳格なサンドボックス内のプラグインです。", "tour.disc.t": "どのソースにも「見つける」", "tour.disc.d": "ソースを選ぶと、そのソースの「見つける」ページが開きます。デイリーのおすすめ、チャート、新着や最近のアルバム、あなたのプレイリストなど、サービスが提供するものを。ライブラリの「見つける」はホームです。", "tour.search.t": "ソースごとに検索", "tour.search.d": "一度の検索で、ライブラリと設定済みのすべてのソースに問い合わせます。「すべて」「ライブラリ」とソースごとのタブに、曲・アルバム・アーティスト・プレイリストと「さらに表示」。ソースは並行して応答するので、以前のバージョンのおよそ 2 倍の速さになり、遅いソースがほかを待たせることもありません。結果を混ぜることを規約で禁じているサービスは、専用のタブに分かれます。", "tour.likes.t": "ソースの「いいね」とプレイリストも", "tour.likes.d": "「お気に入り」には、サインイン中のソースで「いいね」した曲・アルバム・アーティストを表示します。「アルバム」と「アーティスト」には自分のものに続けて「いいね」したアルバムとフォロー中のアーティストが、「プレイリスト」にはそのプレイリストが加わります。どれもデバイスに保存されるのでオフラインでも見られ、「プレイリストとして保存…」で Jellyfesh にコピーできます。",
    "tour.acc.t": "ひとつのソースに、複数のアカウント", "tour.acc.d": "ひとつのソースに複数のアカウントを置き、ソースのページの「ブラウズ」の隣にある「アカウント」か、「設定 › ソース」で切り替えられます。「いいね」、プレイリスト、サインインはアカウントごとに分かれています。ページの最後には、そのソースが Jellyfesh に提供するものが並びます。",
    "alt.home": "ホーム。最近追加したアルバムと最近再生した曲", "alt.sources": "ソース画面。2 つのサーバーにサインイン済み", "alt.discover": "サーバーの「見つける」ページ。最近追加したものとよく再生されるもの", "alt.search": "ひとつのソースの検索結果を、そのソースのタブに表示", "alt.favs": "お気に入り。自分のお気に入りの下に、サーバーで「いいね」した曲",
    "alt.accounts": "サーバーのページで「アカウント」メニューを開いたところ。2 つのアカウント、「アカウントを追加…」、「サインアウト」",
    "for.eyebrow": "あなたへのおすすめ", "for.title": "あなたのための選曲", "for.lead": "おすすめを提供するサインイン中のソース（QQ Music や NetEase Cloud Music など）は、それぞれの名前でおすすめを一列に並べます。続いて「… を再生したあなたへ」の列。最近再生したアーティストのほかの作品を、ライブラリとその曲のソースから集めます。スマートフォンでは、「あなたへのおすすめ」はホームの一部です。", "for.cap": "Jellyfesh Web の「あなたへのおすすめ」。パソコンのページとスマートフォンのホーム（サンプル音楽）。", "alt.forYou": "あなたへのおすすめ。2 組のアーティストの「再生したあなたへ」の列に、アルバムと曲",
    "pl.eyebrow": "プレイリスト", "pl.title": "プレイリストを、どこからでも", "pl.lead": "「プレイリストを読み込む…」は、ほかのサービスから書き出したものも含めて CSV ファイルを読み込み、リンク、ISRC、曲名とアーティスト、またはソースの検索で、1 曲ずつ見つけます。見つからなかった曲は一覧で表示します。", "pl.export.t": "プレイリストを書き出す…", "pl.export.d": "プレイリストを CSV として書き出します。すべての曲を順番どおりに、ソースの曲にはそのソースとリンクを添えて。", "pl.csv.cap": "Jellyfesh Web で読み込んだ CSV のプレイリスト（サンプル音楽）。", "alt.csv": "CSV のプレイリストの読み込み。8 曲中 6 曲が見つかり、見つからなかった 2 曲を表示", "pl.ai.t": "AI 分類", "pl.ai.d": "プレイリストを言語、歌手、スタイル、ムードでグループ分けし、グループごとに並べ替えたり、グループごとにプレイリストを作ったりできます。処理はすべてデバイス上で行われ、テキストモデルは、あなたが求めたときに一度だけダウンロードされ、確認されます。", "pl.ai.web": "Jellyfesh Web では言語、歌手、タグ付きのスタイルでグループ分けできます。ムードでのグループ分けとスタイルの推測にはアプリが必要です。", "pl.ai.cap": "Jellyfesh Web で言語ごとにグループ分けしたプレイリスト（サンプル音楽）。", "alt.sort": "プレイリストの「分類」シート。言語でグループ分け：英語、日本語、韓国語、中国語、不明な言語",
    "snd.eyebrow": "サウンド", "snd.title": "音質が見える。選べる。", "snd.lead": "プレーヤーバーのバッジが、再生中の音質を表示します：ハイレゾロスレス、ロスレス、高、標準。メニューにはフォーマットが表示され、「自動」と、ソースが持つ品質から選べます：ソースが提供していればマスターとハイレゾ、そしてロスレス・高・標準・低。「自動」はロスレスで、従量制の接続では「高」で再生します。", "snd.info.t": "情報を見る", "snd.info.d": "「この曲について」と「オーディオ」：音質、デコード中のフォーマット、ビットレート、サイズ、ReplayGain。手持ちのファイルでも、ソースの曲でも。", "snd.mini.t": "ミニプレーヤー", "snd.mini.d": "ジャケット、操作ボタン、歌っている行を、ほかのウインドウの上の小さなウインドウに。Ctrl+M で開きます（Mac では ⌥⌘M）。Android ではピクチャー・イン・ピクチャー、Chromium 系ブラウザではピクチャー・イン・ピクチャーのウインドウになります。",
    "alt.quality": "プレーヤーバーから開いた「ストリーミング品質」メニュー：自動、ロスレス、高、標準、低", "alt.info": "再生中画面の情報パネル。「この曲について」と、音質がロスレスの「オーディオ」",
    "snd.bar.t": "プレーヤーバー", "snd.bar.d": "曲の隣にハートがあり、曲名の下のアーティストとアルバムを選ぶとそれぞれのページが開きます。幅が足りないときは、曲名を削る前に、音量とミニプレーヤーのボタンを畳みます。",
    "off.eyebrow": "オフライン", "off.title": "サーバーを持ち歩こう", "off.lead": "自分の Jellyfin や Navidrome サーバーがダウンロードを許可していれば、曲・アルバム・プレイリストをダウンロードしてオフラインで再生できます。", "off.files.t": "フォルダも名前も、思いのままに", "off.files.d": "保存先のフォルダ、ファイル名の付け方、ジャケット・歌詞・タグを加えるかどうかを選べます。「オリジナル」はファイルを 1 バイトも変えずに保存し、「高」「標準」「低」はサーバーで変換します。", "off.queue.t": "止まらないダウンロード", "off.queue.d": "中断したところから再開し、ネットワークのエラー後は再試行し、オフラインの間は待機します。従量制の接続では一時停止もできます。ダウンロードした曲はそのファイルを再生し、「ダウンロード済み」の印が付きます。", "off.note": "Spotify と、公式の QQ Music・NetEase Cloud Music プラグインはダウンロードに対応していません。Jellyfesh Web では、ブラウザを通じて曲のファイルを保存します。",
    "off.cap": "Jellyfesh Web の曲のメニューにある「ダウンロード」（サンプル音楽）。", "alt.download": "サーバーのアルバムで曲の「その他」メニューを開いたところ。次に再生、最後に再生、プレイリストに追加…、お気に入りに追加、ダウンロード、アルバムへ移動、アーティストへ移動、情報を見る", "off.community.t": "コミュニティプラグインからも", "off.community.d": "非公式の QQ Music・NetEase Cloud Music プラグインでは、アカウントですでに再生できる曲をダウンロードできます。一度だけ表示される警告を読んで、非公式プラグインを許可してからです。試聴用の音源や保護されたファイルは受け付けず、何かを復号することも一切ありません。",
    "des.eyebrow": "デザイン", "des.lead": "アートワークの色相のオーロラが部屋を満たし、ガラスは必要なところだけに。再生中の画面には大きな歌詞。ライトとダークに対応し、「動きと透明度を減らす」をどこでも尊重します。", "des.art": "アートワーク背景、ライト", "des.misty": "Misty 背景、ダーク",
    "alt.art": "アートワーク背景の再生中画面（ライト）", "alt.misty": "Misty 背景の再生中画面（ダーク）",
    "des.blur.t": "ぼかしジャケット", "des.blur.d": "再生中の画面の 3 つめの背景。ジャケットそのものがウインドウいっぱいに広がり、ぼかしと色調の調整で、どんなジャケットでも文字が読みやすいままです。描くのは曲ごとに一度だけで、フレームごとには描きません。", "des.blur.cap": "Jellyfesh Web のぼかしジャケット背景（サンプル音楽）。", "alt.blur": "ぼかしジャケット背景の再生中画面。ぼかしたジャケットが歌詞の後ろのウインドウいっぱいに", "des.panel.t": "パネルの素材", "des.panel.d": "メニューやポップオーバーは不透明な面に開くので、後ろが透けて見えることはありません。「設定 › 外観」で「すりガラス」を選ぶと、ページがうっすら透けて見えます。", "des.m12.t": "Misty 1.2", "des.m12.d": "サイドバーは Mist のガラスに。どの面も縁と影はひとつずつ、今いる場所と再生中の曲はアートワークの色に。戻ると、開いたカードや行のところに戻ります。",
    "des.cz.t": "カスタマイズ", "des.cz.d": "角の丸み、ガラス、オーロラ、書体、文字サイズ、密度。歌詞の太さ、光彩、色。サイドバーとホームの並び順。3 つの再生中レイアウトと 3 つのプレーヤーバーのスタイル。変更はその場で反映されます。",
    "pro.t": "Jellyfesh Pro", "pro.d": "Jellyfesh は無料です。Pro は AI 歌詞、AI 分類、カスタマイズを加えるもので、パブリックベータの間は誰でも無料で使えます。",
    "ev.eyebrow": "どこでも", "ev.title": "ひとつの Jellyfesh、5 つのアプリ", "ev.lead": "macOS、Windows、Linux、Android、Web で、同じ場所、同じ言葉、同じレイアウト。どれもひとつの小さな Rust コアの上にネイティブで描かれ、システムのメニュー、メディアキー、アクセシビリティをそのまま使います。", "ev.rows.t": "どの行にも再生、ハート、「その他」", "ev.rows.d": "曲の行にはどれも再生ボタン、ハート、「その他」があり、右クリックか長押しでメニューが開きます。「プレイリストに追加…」ではソースのアルバムやプレイリストもまるごと追加でき、キューの曲はそのサービスで開けます。", "ev.comments.t": "コメント", "ev.comments.d": "コメントがあるソースでは、再生中画面にコメントのパネルが加わり、人気のコメントから表示します。現在はコミュニティ製の NetEase Cloud Music プラグインが対応しています。", "ev.lang.t": "4 つの言語", "ev.lang.d": "英語、簡体字中国語、繁体字中国語、日本語に、すべてのアプリで対応しています。",
    "alt.album": "アルバム。どの行にもハートがあり、ポインタの下の行に再生ボタン", "alt.homePhone": "スマートフォンのホーム。ライブラリの曲数の下に「あなたへのおすすめ」、下部にタブ",
    "alt.albumPhone": "スマートフォンで見た同じアルバム。下部にタブ",
    "pv.eyebrow": "プライバシー", "pv.lead": "アカウント不要、解析なし、トラッキングなし。ライブラリ、プレイリスト、再生履歴はあなたのデバイスに残ります。", "pv.sandbox.d": "オンラインのソースはどれも WebAssembly プラグインで、マニフェストに記載されたサーバーにしか接続できず、CPU・メモリ・時間にも厳しい制限があります。", "pv.keys.t": "サインインはキーチェーンに", "pv.keys.d": "サインインのトークンはシステムのキーチェーンに保管され、パスワードは保存されません。", "pv.community.t": "非公式プラグインはオフのまま", "pv.community.d": "非公式のプラグインはアプリに含まれていますが、「非公式プラグインを許可」をオンにするまではオフのままです。オンにするときに一度だけ、その性質を説明する警告が表示されます。", "pv.more": "プライバシーについて読む",
    "get.title": "Jellyfesh を入手", "get.lead": "macOS、Windows、Linux、Android 向けに無料。ブラウザでも使えます。", "get.version": "バージョン {version} · パブリックベータ", "get.all": "すべてのダウンロード、インストール方法、チェックサム", "get.beta": "パブリックベータ：毎日の音楽再生に使えますが、まだ速いペースで変わっています。",
    "fx.note": "画面はテスト用サーバーのサンプル音楽を再生する Jellyfesh Web です。一部の機能はプラットフォームやデバイスによって異なります。",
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
  for (const el of document.querySelectorAll("[data-i18n]")) {
    el.textContent = t(el.dataset.i18n, window.__vars || {});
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
      title.textContent = own ? t(`dl.${platform}`) : t(`os.${platform}`);
      h3.append(title);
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
          name.textContent = f.label || f.name;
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
        note.textContent = own ? t(`dl.${platform}.note`) : t(`os.${platform}.note`);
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

setupLanguagePicker();
applyLanguage();
setupDownloads();
setupWebLink();
setupGetTiles();
setupAppShot();
