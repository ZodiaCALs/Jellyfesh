#!/usr/bin/env python3
"""Writes the installers' guide from one source, in English, Japanese, Simplified and Traditional
Chinese (ADR-0042; docs/install.md):

    python3 tools/release/install_guide.py               # writes the files below
    python3 tools/release/install_guide.py --check       # exits 1 when one differs (CI)
    python3 tools/release/install_guide.py --pro-server  # the same for a build made with the Pro server

* platforms/windows/installer/guide/<lang>.txt: Setup's information page (InfoBeforeFile), shown
  before the person chooses the folder, one per Setup language;
* platforms/macos/installer/resources/<lang>.lproj/welcome.html, readme.html and conclusion.html:
  the installer package's Introduction, Read Me and Summary steps;
* platforms/macos/installer/ReadMe.txt: "Read Me.txt" in the disk image, all four languages;
* platforms/linux/packaging/tarball/README.txt: the tarball's README, all four languages, with
  {version} and {glibc} for make-tarball.sh to fill in;
* platforms/linux/packaging/tarball/guide/<lang>.txt: what the tarball's install.sh shows before it
  asks where to install, in the language of the terminal.

Each says what Jellyfesh is, where it installs and how to choose another place, how to uninstall,
what is free, what Jellyfesh Pro adds and how it is unlocked, privacy in short, and links to the
Licence Agreement, the Privacy Policy and the Terms of Sale on the website. The legal texts are
linked, never shown as an agreement to accept: they are drafts until a lawyer has reviewed them
(legal/README.md; ADR-0042 §5).

The files in the repository are for builds without the Jellyfesh Pro server: their privacy part says
a code is checked against the public list and nothing that identifies the person is sent. A build
made with the server (JF_PRO_SERVER_URL and JF_PRO_SERVER_KEYS; ADR-0043 §8) signs the device in with
it when a code is entered, so release.yml writes the guides again with --pro-server before it packs
such a build, and they say so instead, as the apps' welcome guide does.
"""
import html
import os
import sys
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# The project's website (tools/release/build_site.py deploys it with web.yml) and its pages.
WEBSITE = "https://zodiacals.github.io/Jellyfesh/"
LINKS = {
    "eula": WEBSITE + "legal/eula.html",
    "privacy": WEBSITE + "legal/privacy.html",
    "terms": WEBSITE + "legal/terms-of-sale.html",
    "guide": WEBSITE + "install.html",
}

LANGS = ["en", "ja", "zh-Hans", "zh-Hant"]
LANGUAGE_NAMES = {"en": "English", "ja": "日本語", "zh-Hans": "简体中文", "zh-Hant": "繁體中文"}
# The folder names each platform gives the languages.
MAC_LPROJ = {"en": "en", "ja": "ja", "zh-Hans": "zh_CN", "zh-Hant": "zh_TW"}
LINUX_LANG = {"en": "en", "ja": "ja", "zh-Hans": "zh_CN", "zh-Hant": "zh_TW"}

# What every guide says, in each language. The words follow docs/translations.md (Settings,
# Extensions, Enter Code…, Code, Library, Sources, Radio, Downloads, Equalizer, Customize, AI Lyrics,
# AI Sorting) and the apps' welcome guide.
COMMON = {
    "en": {
        "title": "Welcome to Jellyfesh",
        "intro": "Jellyfesh is a music player for your own music and your servers (Subsonic, Navidrome and "
                 "Jellyfin), with lyrics that follow every word.",
        "free_h": "What’s free",
        "free": "Everything but Jellyfesh Pro: your library and sources, lyrics, Radio, downloads, the "
                "equalizer and every setting.",
        "pro_h": "Jellyfesh Pro",
        "pro": "AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, "
               "style and mood. Customize makes Jellyfesh yours: corners, glass, type, lyrics and layout.",
        "pro_code": "Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code…",
        "pro_stores": "App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code.",
        "privacy_h": "Privacy",
        "privacy": "No account, no analytics, no tracking: your library, settings and sign-ins stay on this "
                   "device.",
        "privacy_code": "A Pro code is checked against a public list on GitHub. The check sends no code and "
                        "nothing that identifies you; without a code, nothing is downloaded. If the code "
                        "signs devices in, Jellyfesh asks you first.",
        "privacy_server": "If you enter a Jellyfesh Pro code, this device signs in with the Jellyfesh Pro "
                          "server, which keeps its details and your IP address to enforce the code’s device "
                          "limit. Without a code, nothing is downloaded.",
        "privacy_updates": "This copy of Jellyfesh checks GitHub for a newer version once a day while Check "
                           "for Updates Automatically is on.",
        "legal_h": "Legal texts",
        "legal": "Read the Licence Agreement, the Privacy Policy and the Terms of Sale on Jellyfesh’s website:",
        "eula": "Licence Agreement",
        "privacy_policy": "Privacy Policy",
        "terms": "Terms of Sale",
        "guide": "The installation guide, for every system:",
    },
    "ja": {
        "title": "Jellyfesh へようこそ",
        "intro": "Jellyfesh は、手持ちの音楽とあなたのサーバー（Subsonic、Navidrome、Jellyfin）のための音楽プレーヤーです。"
                 "歌詞は一語ずつ、聞こえる音に合わせて表示されます。",
        "free_h": "無料で使える機能",
        "free": "Jellyfesh Pro 以外のすべて：ライブラリとソース、歌詞、ラジオ、ダウンロード、イコライザ、すべての設定。",
        "pro_h": "Jellyfesh Pro",
        "pro": "AI 歌詞は、どんな曲にも同期歌詞を作ります。AI 分類は、プレイリストを言語、歌手、スタイル、ムードでグループ分けします。"
               "カスタマイズでは、角、ガラス、書体、歌詞、レイアウトを自分好みにできます。",
        "pro_code": "コードで有効にできます：設定 › 拡張機能 › Jellyfesh Pro › コードを入力…",
        "pro_stores": "App Store 版と Google Play 版の Jellyfesh では、Pro はそれぞれのストアで販売され、コードは使えません。",
        "privacy_h": "プライバシー",
        "privacy": "アカウントも、解析も、トラッキングもありません。ライブラリ、設定、サインイン情報はこのデバイスに保存されます。",
        "privacy_code": "Pro のコードは GitHub 上の公開一覧と照合されます。確認ではコードも、あなたを識別する情報も送信しません。"
                        "コードがなければ、何もダウンロードされません。コードがデバイスでのサインインを必要とする場合は、先に確認します。",
        "privacy_server": "Jellyfesh Pro のコードを入力すると、このデバイスは Jellyfesh Pro サーバーにサインインし、サーバーはコードのデバイス上限を守るため、デバイスの情報と IP アドレスを保存します。コードがなければ、何もダウンロードされません。",
        "privacy_updates": "この Jellyfesh は、「アップデートを自動的に確認」がオンのとき、1 日に 1 回 GitHub で新しいバージョンを確認します。",
        "legal_h": "法的情報",
        "legal": "使用許諾契約、プライバシーポリシー、販売条件は Jellyfesh のウェブサイトで読めます：",
        "eula": "使用許諾契約",
        "privacy_policy": "プライバシーポリシー",
        "terms": "販売条件",
        "guide": "すべてのシステムのインストールガイド：",
    },
    "zh-Hans": {
        "title": "欢迎使用 Jellyfesh",
        "intro": "Jellyfesh 是为你自己的音乐和你的服务器（Subsonic、Navidrome 和 Jellyfin）打造的音乐播放器，歌词随你听到的每个字同步显示。",
        "free_h": "免费功能",
        "free": "除 Jellyfesh Pro 外的一切：你的资料库和来源、歌词、电台、下载、均衡器以及所有设置。",
        "pro_h": "Jellyfesh Pro",
        "pro": "AI 歌词可为任何歌曲制作同步歌词。AI 分类可按语言、歌手、风格和情绪为歌单分组。自定义让 Jellyfesh 成为你的风格："
               "圆角、玻璃、字体、歌词和布局。",
        "pro_code": "可使用激活码解锁：设置 › 扩展 › Jellyfesh Pro › 输入激活码…",
        "pro_stores": "App Store 和 Google Play 版的 Jellyfesh 在各自的商店中出售 Pro，不接受激活码。",
        "privacy_h": "隐私",
        "privacy": "无需账号，没有统计分析，也没有追踪：你的资料库、设置和登录信息都保存在此设备上。",
        "privacy_code": "Pro 激活码会与 GitHub 上的公开列表核对。检查时不会发送激活码，也不会发送任何能识别你的信息；没有激活码时，不会下载任何内容。"
                        "如果激活码需要在设备上登录，Jellyfesh 会先询问你。",
        "privacy_server": "如果你输入 Jellyfesh Pro 激活码，此设备会登录 Jellyfesh Pro 服务器，服务器会保存设备信息和你的 IP 地址，以执行激活码的设备上限。没有激活码时，不会下载任何内容。",
        "privacy_updates": "开启“自动检查更新”时，此 Jellyfesh 每天向 GitHub 检查一次是否有新版本。",
        "legal_h": "法律信息",
        "legal": "许可协议、隐私政策和销售条款请见 Jellyfesh 网站：",
        "eula": "许可协议",
        "privacy_policy": "隐私政策",
        "terms": "销售条款",
        "guide": "适用于所有系统的安装指南：",
    },
    "zh-Hant": {
        "title": "歡迎使用 Jellyfesh",
        "intro": "Jellyfesh 是為你自己的音樂和你的伺服器（Subsonic、Navidrome 和 Jellyfin）打造的音樂播放器，歌詞隨你聽到的每個字同步顯示。",
        "free_h": "免費功能",
        "free": "除 Jellyfesh Pro 外的一切：你的資料庫和來源、歌詞、電台、下載、等化器以及所有設定。",
        "pro_h": "Jellyfesh Pro",
        "pro": "AI 歌詞可為任何歌曲製作同步歌詞。AI 分類可按語言、歌手、風格和情緒為播放清單分組。自訂讓 Jellyfesh 成為你的風格："
               "圓角、玻璃、字體、歌詞和佈局。",
        "pro_code": "可使用啟用碼解鎖：設定 › 延伸功能 › Jellyfesh Pro › 輸入啟用碼…",
        "pro_stores": "App Store 和 Google Play 版的 Jellyfesh 在各自的商店中販售 Pro，不接受啟用碼。",
        "privacy_h": "隱私",
        "privacy": "無需帳號，沒有統計分析，也沒有追蹤：你的資料庫、設定和登入資訊都儲存在此裝置上。",
        "privacy_code": "Pro 啟用碼會與 GitHub 上的公開清單核對。檢查時不會傳送啟用碼，也不會傳送任何能識別你的資訊；沒有啟用碼時，不會下載任何內容。"
                        "如果啟用碼需要在裝置上登入，Jellyfesh 會先詢問你。",
        "privacy_server": "如果你輸入 Jellyfesh Pro 啟用碼，此裝置會登入 Jellyfesh Pro 伺服器，伺服器會儲存裝置資訊和你的 IP 位址，以執行啟用碼的裝置上限。沒有啟用碼時，不會下載任何內容。",
        "privacy_updates": "開啟「自動檢查更新」時，此 Jellyfesh 每天向 GitHub 檢查一次是否有新版本。",
        "legal_h": "法律資訊",
        "legal": "授權合約、隱私權政策和銷售條款請見 Jellyfesh 網站：",
        "eula": "授權合約",
        "privacy_policy": "隱私權政策",
        "terms": "銷售條款",
        "guide": "適用於所有系統的安裝指南：",
    },
}

# Windows Setup (platforms/windows/installer/Jellyfesh.iss): per user or for all users, the folder,
# and the data that stays.
WINDOWS = {
    "en": {
        "where_h": "Where Jellyfesh installs",
        "where": "Jellyfesh installs for you only or for all users of this PC (Setup asks at its start), in the "
                 "folder you choose on the next page:",
        "you": "For you only: %LOCALAPPDATA%\\Programs\\Jellyfesh, without administrator rights.",
        "all": "For all users: C:\\Program Files\\Jellyfesh; Windows asks for an administrator’s permission.",
        "other": "Another folder: choose Browse… on the next page. Choose a new or empty folder: an update "
                 "replaces everything in Jellyfesh’s folder, so Setup refuses a folder that holds other files.",
        "update": "An update suggests the folder Jellyfesh is in; choose another to move Jellyfesh there (the "
                  "earlier folder is removed). The Ready to Install page shows the folder before anything is copied.",
        "data": "Your settings, library and sign-ins are kept apart from the app (%APPDATA%\\Jellyfesh, "
                "%LOCALAPPDATA%\\Jellyfesh and Windows Credential Manager) and stay when you uninstall Jellyfesh.",
        "uninstall": "To uninstall: Settings › Apps › Installed apps › Jellyfesh › Uninstall.",
    },
    "ja": {
        "where_h": "Jellyfesh のインストール先",
        "where": "Jellyfesh は、自分だけ、またはこの PC のすべてのユーザー向けにインストールできます（セットアップの最初に選びます）。"
                 "インストール先のフォルダは次のページで選びます：",
        "you": "自分だけ：%LOCALAPPDATA%\\Programs\\Jellyfesh。管理者権限は不要です。",
        "all": "すべてのユーザー：C:\\Program Files\\Jellyfesh。Windows が管理者の許可を求めます。",
        "other": "ほかのフォルダ：次のページの「参照」で選びます。新しいフォルダか空のフォルダを選んでください。"
                 "アップデートでは Jellyfesh のフォルダの中身がすべて置き換わるため、ほかのファイルがあるフォルダは選べません。",
        "update": "アップデートでは、Jellyfesh が今あるフォルダが表示されます。別のフォルダを選ぶと、Jellyfesh はそこへ移動します（前のフォルダは削除されます）。"
                  "コピーを始める前に、「インストール準備完了」ページでフォルダを確認できます。",
        "data": "設定、ライブラリ、サインイン情報はアプリとは別に保存され（%APPDATA%\\Jellyfesh、%LOCALAPPDATA%\\Jellyfesh、"
                "Windows の資格情報マネージャー）、アンインストールしても残ります。",
        "uninstall": "アンインストール：設定 › アプリ › インストールされているアプリ › Jellyfesh › アンインストール。",
    },
    "zh-Hans": {
        "where_h": "Jellyfesh 的安装位置",
        "where": "Jellyfesh 可以只为你安装，也可以为这台电脑的所有用户安装（安装程序开始时会询问），并安装到你在下一页选择的文件夹：",
        "you": "只为你：%LOCALAPPDATA%\\Programs\\Jellyfesh，无需管理员权限。",
        "all": "所有用户：C:\\Program Files\\Jellyfesh；Windows 会请求管理员许可。",
        "other": "其他文件夹：在下一页点“浏览”选择。请选择新的或空的文件夹：更新会替换 Jellyfesh 文件夹中的所有内容，"
                 "因此安装程序不接受已有其他文件的文件夹。",
        "update": "更新时会建议 Jellyfesh 当前所在的文件夹；选择其他文件夹即可将 Jellyfesh 移到那里（原来的文件夹会被删除）。"
                  "复制文件前，“准备安装”页面会显示该文件夹。",
        "data": "你的设置、资料库和登录信息与应用分开保存（%APPDATA%\\Jellyfesh、%LOCALAPPDATA%\\Jellyfesh 和 Windows 凭据管理器），"
                "卸载 Jellyfesh 后仍会保留。",
        "uninstall": "卸载方法：设置 › 应用 › 安装的应用 › Jellyfesh › 卸载。",
    },
    "zh-Hant": {
        "where_h": "Jellyfesh 的安裝位置",
        "where": "Jellyfesh 可以只為你安裝，也可以為這台電腦的所有使用者安裝（安裝程式開始時會詢問），並安裝到你在下一頁選擇的資料夾：",
        "you": "只為你：%LOCALAPPDATA%\\Programs\\Jellyfesh，無需系統管理員權限。",
        "all": "所有使用者：C:\\Program Files\\Jellyfesh；Windows 會要求系統管理員許可。",
        "other": "其他資料夾：在下一頁按「瀏覽」選擇。請選擇新的或空的資料夾：更新會取代 Jellyfesh 資料夾中的所有內容，"
                 "因此安裝程式不接受已有其他檔案的資料夾。",
        "update": "更新時會建議 Jellyfesh 目前所在的資料夾；選擇其他資料夾即可將 Jellyfesh 移到那裡（原本的資料夾會被刪除）。"
                  "複製檔案前，「準備安裝」頁面會顯示該資料夾。",
        "data": "你的設定、資料庫和登入資訊與應用程式分開儲存（%APPDATA%\\Jellyfesh、%LOCALAPPDATA%\\Jellyfesh 和 Windows 認證管理員），"
                "解除安裝 Jellyfesh 後仍會保留。",
        "uninstall": "解除安裝方法：設定 › 應用程式 › 已安裝的應用程式 › Jellyfesh › 解除安裝。",
    },
}

# The Mac: the installer package (its Destination Select step) and the disk image.
MAC = {
    "en": {
        "where_h": "Where Jellyfesh installs",
        "pkg_where": "On the Destination Select step (or Installation Type › Change Install Location…), choose:",
        "pkg_me": "Install for me only: the Applications folder in your home folder (~/Applications), without "
                  "an administrator’s password.",
        "pkg_all": "Install for all users of this computer: /Applications; the Installer asks for an "
                   "administrator’s password.",
        "dmg_where": "Drag Jellyfesh to Applications, or to any folder you like: ~/Applications, the Applications "
                     "folder in your home folder, keeps it for you only. Open it from there.",
        "pkg_alt": "For another folder, use the disk image, Jellyfesh-<version>-macOS.dmg: it holds the same app, "
                   "to drag into any folder.",
        "data": "Your settings and library are kept apart from the app, in ~/Library/Application Support/Jellyfesh, "
                "and stay when you remove it.",
        "uninstall": "To uninstall, drag Jellyfesh from its folder to the Trash.",
        "needs": "Jellyfesh needs macOS 14.2 or later, on a Mac with Apple silicon or an Intel processor.",
        "first": "If macOS says it can’t check the app, choose Open Anyway in System Settings › Privacy & "
                 "Security: release builds without Apple’s signature say so in the release notes.",
        "done_h": "Jellyfesh is installed",
        "done": "Open Jellyfesh from Launchpad, Spotlight or the folder you chose. At its first launch its welcome "
                "guide says again where it is installed, what Jellyfesh Pro adds and where the legal texts are.",
    },
    "ja": {
        "where_h": "Jellyfesh のインストール先",
        "pkg_where": "「インストール先の選択」の手順（または「インストールの種類」›「インストール先を変更…」）で選びます：",
        "pkg_me": "自分専用にインストール：ホームフォルダの「アプリケーション」フォルダ（~/Applications）。管理者のパスワードは不要です。",
        "pkg_all": "このコンピュータのすべてのユーザ用にインストール：/Applications。インストーラが管理者のパスワードを求めます。",
        "dmg_where": "Jellyfesh を「アプリケーション」フォルダ、または好きなフォルダにドラッグしてください。ホームフォルダの"
                     "「アプリケーション」フォルダ（~/Applications）なら自分専用になります。そこから開きます。",
        "pkg_alt": "ほかのフォルダに入れるときは、ディスクイメージ Jellyfesh-<version>-macOS.dmg を使います。同じアプリが入っていて、"
                   "好きなフォルダにドラッグできます。",
        "data": "設定とライブラリはアプリとは別に ~/Library/Application Support/Jellyfesh に保存され、アプリを削除しても残ります。",
        "uninstall": "アンインストールするには、Jellyfesh をフォルダからゴミ箱にドラッグします。",
        "needs": "Jellyfesh には macOS 14.2 以降と、Apple シリコンまたは Intel プロセッサを搭載した Mac が必要です。",
        "first": "macOS がアプリを確認できないと表示したときは、「システム設定」›「プライバシーとセキュリティ」で「このまま開く」を選びます。"
                 "Apple の署名がないリリースは、リリースノートにそう記載されます。",
        "done_h": "Jellyfesh をインストールしました",
        "done": "Launchpad、Spotlight、または選んだフォルダから Jellyfesh を開いてください。初回の起動時に、ウェルカムガイドが"
                "インストール先、Jellyfesh Pro の機能、法的情報の場所をもう一度案内します。",
    },
    "zh-Hans": {
        "where_h": "Jellyfesh 的安装位置",
        "pkg_where": "在“目的宗卷选择”步骤（或“安装类型” › “更改安装位置…”）中选择：",
        "pkg_me": "仅为我安装：你个人文件夹中的“应用程序”文件夹（~/Applications），无需管理员密码。",
        "pkg_all": "为这台电脑的所有用户安装：/Applications；安装器会要求输入管理员密码。",
        "dmg_where": "将 Jellyfesh 拖到“应用程序”文件夹，或拖到你喜欢的任何文件夹：个人文件夹中的“应用程序”文件夹（~/Applications）"
                     "仅供你使用。然后从那里打开。",
        "pkg_alt": "如需安装到其他文件夹，请使用磁盘映像 Jellyfesh-<version>-macOS.dmg：其中是同一个应用，可以把它拖到任何文件夹。",
        "data": "你的设置和资料库与应用分开保存在 ~/Library/Application Support/Jellyfesh 中，移除应用后仍会保留。",
        "uninstall": "如需卸载，将 Jellyfesh 从其所在文件夹拖到废纸篓。",
        "needs": "Jellyfesh 需要 macOS 14.2 或更高版本，以及搭载 Apple 芯片或 Intel 处理器的 Mac。",
        "first": "如果 macOS 提示无法检查此应用，请在“系统设置” › “隐私与安全性”中选择“仍要打开”：没有 Apple 签名的发布版本会在发布说明中注明。",
        "done_h": "Jellyfesh 已安装",
        "done": "从启动台、聚焦搜索或你选择的文件夹打开 Jellyfesh。首次启动时，它的欢迎指南会再次说明安装位置、Jellyfesh Pro 的功能以及法律信息的位置。",
    },
    "zh-Hant": {
        "where_h": "Jellyfesh 的安裝位置",
        "pkg_where": "在「選擇目標位置」步驟（或「安裝類型」›「更改安裝位置⋯」）中選擇：",
        "pkg_me": "只為我安裝：你個人專屬資料夾中的「應用程式」資料夾（~/Applications），無需管理者密碼。",
        "pkg_all": "為這部電腦的所有使用者安裝：/Applications；安裝程式會要求輸入管理者密碼。",
        "dmg_where": "將 Jellyfesh 拖到「應用程式」資料夾，或拖到你喜歡的任何資料夾：個人專屬資料夾中的「應用程式」資料夾（~/Applications）"
                     "只供你使用。然後從那裡開啟。",
        "pkg_alt": "如需安裝到其他資料夾，請使用磁碟映像檔 Jellyfesh-<version>-macOS.dmg：其中是同一個應用程式，可以把它拖到任何資料夾。",
        "data": "你的設定和資料庫與應用程式分開儲存在 ~/Library/Application Support/Jellyfesh 中，移除應用程式後仍會保留。",
        "uninstall": "如需解除安裝，將 Jellyfesh 從其所在資料夾拖到垃圾桶。",
        "needs": "Jellyfesh 需要 macOS 14.2 或以上版本，以及搭載 Apple 晶片或 Intel 處理器的 Mac。",
        "first": "如果 macOS 提示無法檢查此應用程式，請在「系統設定」›「隱私權與安全性」中選擇「強制打開」：沒有 Apple 簽名的發行版本會在發行說明中註明。",
        "done_h": "Jellyfesh 已安裝",
        "done": "從啟動台、Spotlight 或你選擇的資料夾開啟 Jellyfesh。首次啟動時，它的歡迎指南會再次說明安裝位置、Jellyfesh Pro 的功能以及法律資訊的位置。",
    },
}

# The Linux tarball: what it needs, install.sh, where it installs, uninstalling.
LINUX = {
    "en": {
        "needs_h": "What Jellyfesh needs",
        "needs": "An x86_64 PC with GTK 4.14 or later, libadwaita 1.5 or later, ALSA and glibc {glibc} or later: "
                 "Ubuntu 24.04, Debian 13, Fedora 40 or later. Install them with sudo apt install libgtk-4-1 "
                 "libadwaita-1-0 libasound2t64 (Ubuntu, Debian), sudo dnf install gtk4 libadwaita alsa-lib (Fedora) "
                 "or sudo pacman -S gtk4 libadwaita alsa-lib (Arch). Sign-ins are kept by your desktop’s Secret "
                 "Service (GNOME Keyring or KWallet).",
        "install_h": "Installing",
        "install": "Unpack the tarball, then run ./install.sh in its folder. It shows this guide and asks where "
                   "to install Jellyfesh:",
        "you": "For you only: ~/.local, the default, without a password.",
        "all": "For everyone on this computer: /usr/local, with sudo (it asks for your password).",
        "other": "Another folder: any folder you name, such as /opt/jellyfesh.",
        "adds": "It adds Jellyfesh to your applications menu with its icon and its AppStream metadata, and "
                "writes an uninstall script. ./install.sh --prefix DIR installs without asking; ./install.sh "
                "--help lists the options. Running it again updates Jellyfesh in place.",
        "flatpak": "The Flatpak, Jellyfesh-<version>-Linux.flatpak, is the other way: flatpak install --user "
                   "and the file’s name.",
        "data": "Your settings and library are kept apart from the app, in ~/.local/share/jellyfesh and "
                "~/.cache/jellyfesh, and stay when you uninstall it.",
        "uninstall": "To uninstall, run the uninstall script install.sh wrote: "
                     "<prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh (install.sh says where).",
        "ask": "Choose where to install Jellyfesh.",
    },
    "ja": {
        "needs_h": "必要なもの",
        "needs": "x86_64 の PC と、GTK 4.14 以降、libadwaita 1.5 以降、ALSA、glibc {glibc} 以降（Ubuntu 24.04、Debian 13、"
                 "Fedora 40 以降）。インストールするには sudo apt install libgtk-4-1 libadwaita-1-0 libasound2t64"
                 "（Ubuntu、Debian）、sudo dnf install gtk4 libadwaita alsa-lib（Fedora）、sudo pacman -S gtk4 libadwaita "
                 "alsa-lib（Arch）を実行します。サインイン情報は、デスクトップの Secret Service（GNOME Keyring または KWallet）が保管します。",
        "install_h": "インストール",
        "install": "tarball を展開し、そのフォルダで ./install.sh を実行します。このガイドを表示してから、インストール先を尋ねます：",
        "you": "自分だけ：~/.local（標準）。パスワードは不要です。",
        "all": "このコンピュータの全員：/usr/local。sudo を使います（パスワードを求められます）。",
        "other": "ほかのフォルダ：/opt/jellyfesh など、指定した任意のフォルダ。",
        "adds": "アプリケーションメニューに Jellyfesh をアイコンと AppStream メタデータ付きで追加し、アンインストール用スクリプトを書き出します。"
                "./install.sh --prefix フォルダ で、尋ねずにインストールします。./install.sh --help でオプションの一覧を表示します。"
                "もう一度実行すると、その場で Jellyfesh をアップデートします。",
        "flatpak": "もうひとつの方法は Flatpak（Jellyfesh-<version>-Linux.flatpak）です：flatpak install --user とファイル名。",
        "data": "設定とライブラリはアプリとは別に ~/.local/share/jellyfesh と ~/.cache/jellyfesh に保存され、アンインストールしても残ります。",
        "uninstall": "アンインストールするには、install.sh が書き出したスクリプト <prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh "
                     "を実行します（場所は install.sh が表示します）。",
        "ask": "Jellyfesh のインストール先を選んでください。",
    },
    "zh-Hans": {
        "needs_h": "运行要求",
        "needs": "x86_64 电脑，以及 GTK 4.14 或更高版本、libadwaita 1.5 或更高版本、ALSA 和 glibc {glibc} 或更高版本：Ubuntu 24.04、"
                 "Debian 13、Fedora 40 或更高版本。安装方法：sudo apt install libgtk-4-1 libadwaita-1-0 libasound2t64（Ubuntu、Debian），"
                 "sudo dnf install gtk4 libadwaita alsa-lib（Fedora），或 sudo pacman -S gtk4 libadwaita alsa-lib（Arch）。"
                 "登录信息由桌面的 Secret Service（GNOME 密钥环或 KWallet）保存。",
        "install_h": "安装",
        "install": "解压 tarball，然后在其文件夹中运行 ./install.sh。它会显示本指南，并询问 Jellyfesh 的安装位置：",
        "you": "只为你：~/.local（默认），无需密码。",
        "all": "这台电脑上的所有人：/usr/local，使用 sudo（会要求输入你的密码）。",
        "other": "其他文件夹：你指定的任意文件夹，例如 /opt/jellyfesh。",
        "adds": "它会把 Jellyfesh 连同图标和 AppStream 元数据添加到应用程序菜单，并写入一个卸载脚本。"
                "./install.sh --prefix 文件夹 可直接安装而不询问；./install.sh --help 会列出所有选项。再次运行即可就地更新 Jellyfesh。",
        "flatpak": "另一种方式是 Flatpak（Jellyfesh-<version>-Linux.flatpak）：flatpak install --user 加上文件名。",
        "data": "你的设置和资料库与应用分开保存在 ~/.local/share/jellyfesh 和 ~/.cache/jellyfesh 中，卸载后仍会保留。",
        "uninstall": "如需卸载，请运行 install.sh 写入的卸载脚本 <prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh（install.sh 会告诉你位置）。",
        "ask": "请选择 Jellyfesh 的安装位置。",
    },
    "zh-Hant": {
        "needs_h": "執行需求",
        "needs": "x86_64 電腦，以及 GTK 4.14 或以上版本、libadwaita 1.5 或以上版本、ALSA 和 glibc {glibc} 或以上版本：Ubuntu 24.04、"
                 "Debian 13、Fedora 40 或以上版本。安裝方式：sudo apt install libgtk-4-1 libadwaita-1-0 libasound2t64（Ubuntu、Debian），"
                 "sudo dnf install gtk4 libadwaita alsa-lib（Fedora），或 sudo pacman -S gtk4 libadwaita alsa-lib（Arch）。"
                 "登入資訊由桌面的 Secret Service（GNOME 鑰匙圈或 KWallet）保存。",
        "install_h": "安裝",
        "install": "解壓縮 tarball，然後在其資料夾中執行 ./install.sh。它會顯示本指南，並詢問 Jellyfesh 的安裝位置：",
        "you": "只為你：~/.local（預設），無需密碼。",
        "all": "這部電腦上的所有人：/usr/local，使用 sudo（會要求輸入你的密碼）。",
        "other": "其他資料夾：你指定的任意資料夾，例如 /opt/jellyfesh。",
        "adds": "它會把 Jellyfesh 連同圖示和 AppStream 中繼資料加入應用程式選單，並寫入一個解除安裝指令碼。"
                "./install.sh --prefix 資料夾 可直接安裝而不詢問；./install.sh --help 會列出所有選項。再次執行即可就地更新 Jellyfesh。",
        "flatpak": "另一種方式是 Flatpak（Jellyfesh-<version>-Linux.flatpak）：flatpak install --user 加上檔案名稱。",
        "data": "你的設定和資料庫與應用程式分開儲存在 ~/.local/share/jellyfesh 和 ~/.cache/jellyfesh 中，解除安裝後仍會保留。",
        "uninstall": "如需解除安裝，請執行 install.sh 寫入的解除安裝指令碼 <prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh"
                     "（install.sh 會告訴你位置）。",
        "ask": "請選擇 Jellyfesh 的安裝位置。",
    },
}


def width(text):
    """The text's width in a terminal: East Asian wide and full-width characters take two columns."""
    return sum(2 if unicodedata.east_asian_width(c) in "WF" else 1 for c in text)


CLOSING = "，。、：；）」』！？・"
OPENING = "（「『"


def wrap(text, limit=78, first="", rest=None):
    """Wraps text for a terminal at `limit` columns: at spaces in Latin text, and between any two
    East Asian characters, never before closing punctuation nor after opening punctuation. The
    first line starts with `first` (a bullet), the others with `rest` (its width in spaces)."""
    rest = " " * width(first) if rest is None else rest
    tokens, word = [], ""
    for c in text:
        if c == " ":
            if word:
                tokens.append(word)
            tokens.append(" ")
            word = ""
        elif c in CLOSING:
            # Stays on the line of what it closes.
            if word:
                word += c
            elif tokens and tokens[-1] != " ":
                tokens[-1] += c
            else:
                tokens.append(c)
        elif unicodedata.east_asian_width(c) in "WF":
            if word and word[-1] not in OPENING:
                tokens.append(word)
                word = ""
            word += c
            if c not in OPENING:
                tokens.append(word)
                word = ""
        else:
            if word and unicodedata.east_asian_width(word[-1]) in "WF" and word[-1] not in OPENING:
                tokens.append(word)
                word = ""
            word += c
    if word:
        tokens.append(word)
    lines, line = [], first
    for token in tokens:
        if token == " ":
            if line.strip() and not line.endswith(" "):
                line += " "
            continue
        if width(line.rstrip()) + width(token) > limit and line.strip(" •"):
            lines.append(line.rstrip())
            line = rest
        line += token
    if line.strip():
        lines.append(line.rstrip())
    return lines


def legal_lines(t):
    colon = ": " if t is COMMON["en"] else "："
    return [
        f"{t['eula']}{colon}{LINKS['eula']}",
        f"{t['privacy_policy']}{colon}{LINKS['privacy']}",
        f"{t['terms']}{colon}{LINKS['terms']}",
    ]


def code_check(t, server):
    """The privacy part's sentence about a Jellyfesh Pro code: the public list's check, or in a build
    made with the Jellyfesh Pro server the device's sign-in with it (ADR-0043 §8)."""
    return t["privacy_server"] if server else t["privacy_code"]


def windows_guide(lang, server=False):
    """Setup's information page: plain text, which Setup wraps itself."""
    t, w = COMMON[lang], WINDOWS[lang]
    out = [t["title"], "", t["intro"], "",
           w["where_h"], w["where"], "  • " + w["you"], "  • " + w["all"], "  • " + w["other"],
           w["update"], w["data"], w["uninstall"], "",
           t["free_h"], t["free"], "",
           t["pro_h"], t["pro"], t["pro_code"], t["pro_stores"], "",
           t["privacy_h"], t["privacy"], code_check(t, server), t["privacy_updates"], "",
           t["legal_h"], t["legal"], *["  " + line for line in legal_lines(t)], "",
           t["guide"], "  " + LINKS["guide"], ""]
    return "\n".join(out)


def mac_html(lang, title, body):
    return f"""<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<title>{html.escape(title)}</title>
<style>
  :root {{ color-scheme: light dark; }}
  body {{ font: 13px -apple-system, "Helvetica Neue", sans-serif; line-height: 1.45; }}
  h1 {{ font-size: 20px; margin: 0 0 8px; }}
  h2 {{ font-size: 14px; margin: 16px 0 4px; }}
  p, li {{ margin: 4px 0; }}
  ul {{ padding-left: 20px; }}
  code {{ font: 12px ui-monospace, Menlo, monospace; }}
  @media (prefers-color-scheme: dark) {{ body {{ color: #f2f2f2; }} a {{ color: #6cb4ff; }} }}
</style>
</head>
<body>
{body}
</body>
</html>
"""


def p(text):
    return f"<p>{html.escape(text)}</p>"


def mac_legal(t):
    links = "".join(f'<li><a href="{LINKS[key]}">{html.escape(t[name])}</a></li>'
                    for key, name in (("eula", "eula"), ("privacy", "privacy_policy"), ("terms", "terms")))
    return f"<h2>{html.escape(t['legal_h'])}</h2>{p(t['legal'])}<ul>{links}</ul>"


def mac_welcome(lang):
    t, m = COMMON[lang], MAC[lang]
    body = "\n".join([
        f"<h1>{html.escape(t['title'])}</h1>", p(t["intro"]),
        f"<h2>{html.escape(m['where_h'])}</h2>", p(m["pkg_where"]),
        f"<ul><li>{html.escape(m['pkg_me'])}</li><li>{html.escape(m['pkg_all'])}</li></ul>",
        p(m["pkg_alt"]), p(m["data"]), p(m["uninstall"]),
    ])
    return mac_html(lang, t["title"], body)


def mac_readme(lang, server=False):
    t, m = COMMON[lang], MAC[lang]
    body = "\n".join([
        f"<h2>{html.escape(t['free_h'])}</h2>", p(t["free"]),
        f"<h2>{html.escape(t['pro_h'])}</h2>", p(t["pro"]), p(t["pro_code"]), p(t["pro_stores"]),
        f"<h2>{html.escape(t['privacy_h'])}</h2>", p(t["privacy"]), p(code_check(t, server)), p(t["privacy_updates"]),
        mac_legal(t), p(m["needs"]),
        f'<p>{html.escape(t["guide"])} <a href="{LINKS["guide"]}">{LINKS["guide"]}</a></p>',
    ])
    return mac_html(lang, t["title"], body)


def mac_conclusion(lang):
    t, m = COMMON[lang], MAC[lang]
    body = "\n".join([f"<h1>{html.escape(m['done_h'])}</h1>", p(m["done"]), p(m["data"]), p(m["uninstall"])])
    return mac_html(lang, m["done_h"], body)


def mac_readme_txt(server=False):
    """The disk image's Read Me.txt: every language, one after the other (TextEdit wraps the lines)."""
    out = ["Jellyfesh for macOS", "=" * 19, ""]
    for lang in LANGS:
        t, m = COMMON[lang], MAC[lang]
        out += [LANGUAGE_NAMES[lang], "-" * width(LANGUAGE_NAMES[lang]), "",
                t["title"], t["intro"], "",
                m["where_h"], m["dmg_where"], m["first"], m["data"], m["uninstall"], m["needs"], "",
                t["free_h"], t["free"], "",
                t["pro_h"], t["pro"], t["pro_code"], t["pro_stores"], "",
                t["privacy_h"], t["privacy"], code_check(t, server), t["privacy_updates"], "",
                t["legal_h"], t["legal"], *["  " + line for line in legal_lines(t)], "",
                t["guide"], "  " + LINKS["guide"], "", ""]
    return "\n".join(out).rstrip("\n") + "\n"


def linux_section(lang, server=False):
    """One language's part of the tarball's guide, wrapped for a terminal."""
    t, x = COMMON[lang], LINUX[lang]
    out = []

    def para(text, first=""):
        out.extend(wrap(text, first=first))

    out += [t["title"], ""]
    para(t["intro"])
    out += ["", x["install_h"]]
    para(x["install"])
    for key in ("you", "all", "other"):
        para(x[key], first="  • ")
    para(x["adds"])
    para(x["data"])
    para(x["uninstall"])
    para(x["flatpak"])
    out += ["", x["needs_h"]]
    para(x["needs"])
    out += ["", t["free_h"]]
    para(t["free"])
    out += ["", t["pro_h"]]
    para(t["pro"])
    para(t["pro_code"])
    para(t["pro_stores"])
    out += ["", t["privacy_h"]]
    para(t["privacy"])
    para(code_check(t, server))
    para(t["privacy_updates"])
    out += ["", t["legal_h"]]
    para(t["legal"])
    out += ["  " + line for line in legal_lines(t)]
    out += ["", t["guide"], "  " + LINKS["guide"]]
    return out


def linux_readme(server=False):
    out = ["Jellyfesh {version} for Linux (x86_64)", "=" * 38, ""]
    for lang in LANGS:
        out += [LANGUAGE_NAMES[lang], "-" * width(LANGUAGE_NAMES[lang]), ""] + linux_section(lang, server) + ["", ""]
    return "\n".join(out).rstrip("\n") + "\n"


def linux_guide(lang, server=False):
    return "\n".join(linux_section(lang, server)) + "\n"


def outputs(server=False):
    """{path relative to the repository: content}, for a build made with the Jellyfesh Pro server
    when `server` is true."""
    files = {}
    for lang in LANGS:
        files[f"platforms/windows/installer/guide/{lang}.txt"] = windows_guide(lang, server)
        lproj = f"platforms/macos/installer/resources/{MAC_LPROJ[lang]}.lproj"
        files[f"{lproj}/welcome.html"] = mac_welcome(lang)
        files[f"{lproj}/readme.html"] = mac_readme(lang, server)
        files[f"{lproj}/conclusion.html"] = mac_conclusion(lang)
        files[f"platforms/linux/packaging/tarball/guide/{LINUX_LANG[lang]}.txt"] = linux_guide(lang, server)
    files["platforms/macos/installer/ReadMe.txt"] = mac_readme_txt(server)
    files["platforms/linux/packaging/tarball/README.txt"] = linux_readme(server)
    return files


def main(argv=None):
    args = sys.argv[1:] if argv is None else argv
    unknown = [a for a in args if a not in ("--check", "--pro-server")]
    if unknown:
        print(f"install_guide.py: unknown option {unknown[0]} (use --check, --pro-server or neither)", file=sys.stderr)
        sys.exit(2)
    check = "--check" in args
    stale = []
    for relative, content in sorted(outputs(server="--pro-server" in args).items()):
        path = os.path.join(ROOT, relative)
        current = open(path, encoding="utf-8").read() if os.path.exists(path) else None
        if current == content:
            continue
        if check:
            stale.append(relative)
            continue
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="\n") as fh:
            fh.write(content)
        print(f"wrote {relative}")
    if check:
        for relative in stale:
            print(f"{relative} differs from tools/release/install_guide.py: run it and commit the result")
        print(f"{len(stale)} guide file(s) out of date" if stale else "the installers' guides are current")
        sys.exit(1 if stale else 0)


if __name__ == "__main__":
    main()
