Jellyfesh {version} for Linux (x86_64)
======================================

English
-------

Welcome to Jellyfesh

Jellyfesh is a music player for your own music and your servers (Subsonic,
Navidrome and Jellyfin), with lyrics that follow every word.

Installing
Unpack the tarball, then run ./install.sh in its folder. It shows this guide
and asks where to install Jellyfesh:
  • For you only: ~/.local, the default, without a password.
  • For everyone on this computer: /usr/local, with sudo (it asks for your
    password).
  • Another folder: any folder you name, such as /opt/jellyfesh.
It adds Jellyfesh to your applications menu with its icon and its AppStream
metadata, and writes an uninstall script. ./install.sh --prefix DIR installs
without asking; ./install.sh --help lists the options. Running it again updates
Jellyfesh in place.
Your settings and library are kept apart from the app, in
~/.local/share/jellyfesh and ~/.cache/jellyfesh, and stay when you uninstall
it.
To uninstall, run the uninstall script install.sh wrote:
<prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh (install.sh says where).
The Flatpak, Jellyfesh-<version>-Linux.flatpak, is the other way: flatpak
install --user and the file’s name.

What Jellyfesh needs
An x86_64 PC with GTK 4.14 or later, libadwaita 1.5 or later, ALSA and glibc
{glibc} or later: Ubuntu 24.04, Debian 13, Fedora 40 or later. Install them
with sudo apt install libgtk-4-1 libadwaita-1-0 libasound2t64 (Ubuntu, Debian),
sudo dnf install gtk4 libadwaita alsa-lib (Fedora) or sudo pacman -S gtk4
libadwaita alsa-lib (Arch). Sign-ins are kept by your desktop’s Secret Service
(GNOME Keyring or KWallet).

What’s free
Everything but Jellyfesh Pro: your library and sources, lyrics, Radio,
downloads, the equalizer and every setting.

Jellyfesh Pro
AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by
language, singer, style and mood. Customize makes Jellyfesh yours: corners,
glass, type, lyrics and layout.
Unlock it with an account or a code: Settings › Extensions › Jellyfesh Pro.
App Store and Google Play copies of Jellyfesh sell Pro in their store and take
no code.

Privacy
No account needed, no analytics, no tracking: your library, settings and
sign-ins stay on this device.
A Pro code is checked against a public list on GitHub. The check sends no code
and nothing that identifies you; without a code, nothing is downloaded. If the
code signs devices in, Jellyfesh asks you first.
This copy of Jellyfesh checks GitHub for a newer version once a day while Check
for Updates Automatically is on.

Legal texts
Read the Licence Agreement, the Privacy Policy and the Terms of Sale on
Jellyfesh’s website:
  Licence Agreement: https://zodiacals.github.io/Jellyfesh/legal/eula.html
  Privacy Policy: https://zodiacals.github.io/Jellyfesh/legal/privacy.html
  Terms of Sale: https://zodiacals.github.io/Jellyfesh/legal/terms-of-sale.html

The installation guide, for every system:
  https://zodiacals.github.io/Jellyfesh/install.html


日本語
------

Jellyfesh へようこそ

Jellyfesh は、手持ちの音楽とあなたのサーバー（Subsonic、Navidrome、Jellyfin）
のための音楽プレーヤーです。歌詞は一語ずつ、聞こえる音に合わせて表示されます。

インストール
tarball を展開し、そのフォルダで ./install.sh を実行します。このガイドを表示し
てから、インストール先を尋ねます：
  • 自分だけ：~/.local（標準）。パスワードは不要です。
  • このコンピュータの全員：/usr/local。sudo を使います（パスワードを求められ
    ます）。
  • ほかのフォルダ：/opt/jellyfesh など、指定した任意のフォルダ。
アプリケーションメニューに Jellyfesh をアイコンと AppStream メタデータ付きで追
加し、アンインストール用スクリプトを書き出します。./install.sh --prefix フォル
ダ で、尋ねずにインストールします。./install.sh --help でオプションの一覧を表
示します。もう一度実行すると、その場で Jellyfesh をアップデートします。
設定とライブラリはアプリとは別に ~/.local/share/jellyfesh と ~/.cache/jellyfesh
に保存され、アンインストールしても残ります。
アンインストールするには、install.sh が書き出したスクリプト
<prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh を実行します（場所は
install.sh が表示します）。
もうひとつの方法は Flatpak（Jellyfesh-<version>-Linux.flatpak）です：flatpak
install --user とファイル名。

必要なもの
x86_64 の PC と、GTK 4.14 以降、libadwaita 1.5 以降、ALSA、glibc {glibc} 以降
（Ubuntu 24.04、Debian 13、Fedora 40 以降）。インストールするには sudo apt
install libgtk-4-1 libadwaita-1-0 libasound2t64（Ubuntu、Debian）、sudo dnf
install gtk4 libadwaita alsa-lib（Fedora）、sudo pacman -S gtk4 libadwaita
alsa-lib（Arch）を実行します。サインイン情報は、デスクトップの Secret Service
（GNOME Keyring または KWallet）が保管します。

無料で使える機能
Jellyfesh Pro 以外のすべて：ライブラリとソース、歌詞、ラジオ、ダウンロード、イ
コライザ、すべての設定。

Jellyfesh Pro
AI 歌詞は、どんな曲にも同期歌詞を作ります。AI 分類は、プレイリストを言語、歌
手、スタイル、ムードでグループ分けします。カスタマイズでは、角、ガラス、書体、
歌詞、レイアウトを自分好みにできます。
アカウントまたはコードで有効にできます：設定 › 拡張機能 › Jellyfesh Pro。
App Store 版と Google Play 版の Jellyfesh では、Pro はそれぞれのストアで販売さ
れ、コードは使えません。

プライバシー
アカウントは不要で、解析もトラッキングもありません。ライブラリ、設定、サインイ
ン情報はこのデバイスに保存されます。
Pro のコードは GitHub 上の公開一覧と照合されます。確認ではコードも、あなたを識
別する情報も送信しません。コードがなければ、何もダウンロードされません。コード
がデバイスでのサインインを必要とする場合は、先に確認します。
この Jellyfesh は、「アップデートを自動的に確認」がオンのとき、1 日に 1 回
GitHub で新しいバージョンを確認します。

法的情報
使用許諾契約、プライバシーポリシー、販売条件は Jellyfesh のウェブサイトで読め
ます：
  使用許諾契約：https://zodiacals.github.io/Jellyfesh/legal/eula.html
  プライバシーポリシー：https://zodiacals.github.io/Jellyfesh/legal/privacy.html
  販売条件：https://zodiacals.github.io/Jellyfesh/legal/terms-of-sale.html

すべてのシステムのインストールガイド：
  https://zodiacals.github.io/Jellyfesh/install.html


简体中文
--------

欢迎使用 Jellyfesh

Jellyfesh 是为你自己的音乐和你的服务器（Subsonic、Navidrome 和 Jellyfin）打造
的音乐播放器，歌词随你听到的每个字同步显示。

安装
解压 tarball，然后在其文件夹中运行 ./install.sh。它会显示本指南，并询问
Jellyfesh 的安装位置：
  • 只为你：~/.local（默认），无需密码。
  • 这台电脑上的所有人：/usr/local，使用 sudo（会要求输入你的密码）。
  • 其他文件夹：你指定的任意文件夹，例如 /opt/jellyfesh。
它会把 Jellyfesh 连同图标和 AppStream 元数据添加到应用程序菜单，并写入一个卸载
脚本。./install.sh --prefix 文件夹 可直接安装而不询问；./install.sh --help 会
列出所有选项。再次运行即可就地更新 Jellyfesh。
你的设置和资料库与应用分开保存在 ~/.local/share/jellyfesh 和 ~/.cache/jellyfesh
中，卸载后仍会保留。
如需卸载，请运行 install.sh 写入的卸载脚本
<prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh（install.sh 会告诉你位
置）。
另一种方式是 Flatpak（Jellyfesh-<version>-Linux.flatpak）：flatpak install
--user 加上文件名。

运行要求
x86_64 电脑，以及 GTK 4.14 或更高版本、libadwaita 1.5 或更高版本、ALSA 和 glibc
{glibc} 或更高版本：Ubuntu 24.04、Debian 13、Fedora 40 或更高版本。安装方法：
sudo apt install libgtk-4-1 libadwaita-1-0 libasound2t64（Ubuntu、Debian），
sudo dnf install gtk4 libadwaita alsa-lib（Fedora），或 sudo pacman -S gtk4
libadwaita alsa-lib（Arch）。登录信息由桌面的 Secret Service（GNOME 密钥环或
KWallet）保存。

免费功能
除 Jellyfesh Pro 外的一切：你的资料库和来源、歌词、电台、下载、均衡器以及所有
设置。

Jellyfesh Pro
AI 歌词可为任何歌曲制作同步歌词。AI 分类可按语言、歌手、风格和情绪为歌单分组。
自定义让 Jellyfesh 成为你的风格：圆角、玻璃、字体、歌词和布局。
可使用账号或激活码解锁：设置 › 扩展 › Jellyfesh Pro。
App Store 和 Google Play 版的 Jellyfesh 在各自的商店中出售 Pro，不接受激活码。

隐私
不需要账号，没有统计分析，也没有追踪：你的资料库、设置和登录信息都保存在此设备
上。
Pro 激活码会与 GitHub 上的公开列表核对。检查时不会发送激活码，也不会发送任何能
识别你的信息；没有激活码时，不会下载任何内容。如果激活码需要在设备上登录，
Jellyfesh 会先询问你。
开启“自动检查更新”时，此 Jellyfesh 每天向 GitHub 检查一次是否有新版本。

法律信息
许可协议、隐私政策和销售条款请见 Jellyfesh 网站：
  许可协议：https://zodiacals.github.io/Jellyfesh/legal/eula.html
  隐私政策：https://zodiacals.github.io/Jellyfesh/legal/privacy.html
  销售条款：https://zodiacals.github.io/Jellyfesh/legal/terms-of-sale.html

适用于所有系统的安装指南：
  https://zodiacals.github.io/Jellyfesh/install.html


繁體中文
--------

歡迎使用 Jellyfesh

Jellyfesh 是為你自己的音樂和你的伺服器（Subsonic、Navidrome 和 Jellyfin）打造
的音樂播放器，歌詞隨你聽到的每個字同步顯示。

安裝
解壓縮 tarball，然後在其資料夾中執行 ./install.sh。它會顯示本指南，並詢問
Jellyfesh 的安裝位置：
  • 只為你：~/.local（預設），無需密碼。
  • 這部電腦上的所有人：/usr/local，使用 sudo（會要求輸入你的密碼）。
  • 其他資料夾：你指定的任意資料夾，例如 /opt/jellyfesh。
它會把 Jellyfesh 連同圖示和 AppStream 中繼資料加入應用程式選單，並寫入一個解除
安裝指令碼。./install.sh --prefix 資料夾 可直接安裝而不詢問；./install.sh
--help 會列出所有選項。再次執行即可就地更新 Jellyfesh。
你的設定和資料庫與應用程式分開儲存在 ~/.local/share/jellyfesh 和
~/.cache/jellyfesh 中，解除安裝後仍會保留。
如需解除安裝，請執行 install.sh 寫入的解除安裝指令碼
<prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh（install.sh 會告訴你位
置）。
另一種方式是 Flatpak（Jellyfesh-<version>-Linux.flatpak）：flatpak install
--user 加上檔案名稱。

執行需求
x86_64 電腦，以及 GTK 4.14 或以上版本、libadwaita 1.5 或以上版本、ALSA 和 glibc
{glibc} 或以上版本：Ubuntu 24.04、Debian 13、Fedora 40 或以上版本。安裝方式：
sudo apt install libgtk-4-1 libadwaita-1-0 libasound2t64（Ubuntu、Debian），
sudo dnf install gtk4 libadwaita alsa-lib（Fedora），或 sudo pacman -S gtk4
libadwaita alsa-lib（Arch）。登入資訊由桌面的 Secret Service（GNOME 鑰匙圈或
KWallet）保存。

免費功能
除 Jellyfesh Pro 外的一切：你的資料庫和來源、歌詞、電台、下載、等化器以及所有
設定。

Jellyfesh Pro
AI 歌詞可為任何歌曲製作同步歌詞。AI 分類可按語言、歌手、風格和情緒為播放清單分
組。自訂讓 Jellyfesh 成為你的風格：圓角、玻璃、字體、歌詞和佈局。
可使用帳號或啟用碼解鎖：設定 › 延伸功能 › Jellyfesh Pro。
App Store 和 Google Play 版的 Jellyfesh 在各自的商店中販售 Pro，不接受啟用碼。

隱私
不需要帳號，沒有統計分析，也沒有追蹤：你的資料庫、設定和登入資訊都儲存在此裝置
上。
Pro 啟用碼會與 GitHub 上的公開清單核對。檢查時不會傳送啟用碼，也不會傳送任何能
識別你的資訊；沒有啟用碼時，不會下載任何內容。如果啟用碼需要在裝置上登入，
Jellyfesh 會先詢問你。
開啟「自動檢查更新」時，此 Jellyfesh 每天向 GitHub 檢查一次是否有新版本。

法律資訊
授權合約、隱私權政策和銷售條款請見 Jellyfesh 網站：
  授權合約：https://zodiacals.github.io/Jellyfesh/legal/eula.html
  隱私權政策：https://zodiacals.github.io/Jellyfesh/legal/privacy.html
  銷售條款：https://zodiacals.github.io/Jellyfesh/legal/terms-of-sale.html

適用於所有系統的安裝指南：
  https://zodiacals.github.io/Jellyfesh/install.html
