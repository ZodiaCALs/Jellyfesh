# Translations

Jellyfesh speaks English, Japanese (ja), Simplified Chinese (zh-Hans) and
Traditional Chinese (zh-Hant, as written in Taiwan). The five apps name each
place and feature with the same words; this page is the glossary they share.

**Rules**
* One translation for each English string, the same in every app.
  Jellyfesh Web's is the reference: a string the web already has takes the
  web's translation. The web follows the terms below like every app.
* A term below keeps its translation wherever the English uses it, in
  labels and in sentences.
* A new term goes into this page in the same change that adds it to an app.
* Placeholders keep each platform's syntax (`%@`, `%1$s`, `{0}`, `{name}`);
  a translation may change their order (`%2$lld 曲中 %1$lld 曲`).
* Writing:
  * a space between Chinese or Japanese and Latin letters, numbers or a
    placeholder: `AI 歌词`, `Jellyfesh Pro`, `{service} からダウンロード`;
  * full-width punctuation: 、。，：？（）;
  * quotes 「」 in ja and zh-Hant, “” in zh-Hans;
  * the ellipsis is one character, …, as in the English;
  * Jellyfesh, Jellyfesh Pro, Misty and ReplayGain stay in Latin letters.

**Files.** Web: `platforms/web/src/lib/i18n/{ja,zh-Hans,zh-Hant}.json`.
macOS: `platforms/macos/Jellyfesh/Resources/Localizable.xcstrings`. Windows:
`platforms/windows/src/Jellyfesh.App/Strings/{ja,zh-Hans,zh-Hant}/Resources.resw`.
Android: `platforms/android/app/src/main/res/values-{ja,zh-rCN,zh-rTW}/strings.xml`
(an apostrophe is `\'`). Linux: `platforms/linux/po/{ja,zh_CN,zh_TW}.po`.

## Terms

### Places

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| Home | ホーム | 首页 | 首頁 |  |
| For You | あなたへのおすすめ | 为你推荐 | 為你推薦 |  |
| Albums | アルバム | 专辑 | 專輯 |  |
| Artists | アーティスト | 艺人 | 藝人 |  |
| Songs | 曲 | 歌曲 | 歌曲 |  |
| Playlists | プレイリスト | 歌单 | 播放清單 |  |
| Favourites | お気に入り | 收藏 | 最愛 | zh-Hans: Add to Favourites is 收藏, Remove from Favourites 取消收藏. |
| Downloads | ダウンロード | 下载 | 下載 |  |
| Library | ライブラリ | 资料库 | 資料庫 |  |
| Search | 検索 | 搜索 | 搜尋 |  |
| Sources | ソース | 来源 | 來源 |  |
| Settings | 設定 | 设置 | 設定 |  |
| Now Playing | 再生中 | 正在播放 | 正在播放 | In a sentence about the screen: 再生画面 / 正在播放画面 / 正在播放畫面. |
| Up Next | 次に再生 | 接下来播放 | 接下來播放 | Nothing Up Next: 次に再生する曲はありません / 接下来没有歌曲 / 接下來沒有歌曲. |
| Discover | 発見 | 发现 | 探索 | A source’s own Discover page. Not 見つける, ディスカバー. |
| Open Files… | ファイルを開く… | 打开文件… | 開啟檔案… |  |

### Features

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| Lyrics | 歌詞 | 歌词 | 歌詞 |  |
| AI Lyrics | AI 歌詞 | AI 歌词 | AI 歌詞 |  |
| AI Sorting | AI 分類 | AI 分类 | AI 分類 | Classifies songs into groups. Not 整理, 並べ替え, 排序: those stay with the ordinary Sort, Sort By. |
| Customize | カスタマイズ | 自定义 | 自訂 |  |
| Jellyfesh Pro | Jellyfesh Pro | Jellyfesh Pro | Jellyfesh Pro |  |
| Code (a Jellyfesh Pro code) | コード | 激活码 | 啟用碼 | ADR-0032. Not 兑换码, 序號 or ライセンスキー. |
| Jellyfesh Pro server | Jellyfesh Pro サーバー | Jellyfesh Pro 服务器 | Jellyfesh Pro 伺服器 | ADR-0043. |
| Sign in (a device, with a code) | サインイン | 登录 | 登入 | ADR-0043: the device, not a person, signs in. |
| Account (of Jellyfesh Pro) | アカウント | 账号 | 帳號 | v0.2.0, ADR-0057. The same word as a source's account; where both could be meant: Jellyfesh Pro のアカウント, Jellyfesh Pro 账号, Jellyfesh Pro 帳號. |
| Sign out (a device, of a code) | サインアウト | 退出登录 | 登出 | ADR-0043. |
| Device limit | デバイスの上限 | 设备上限 | 裝置上限 | ADR-0043. |
| Expire, expired (a code) | 期限が切れる、期限切れ | 过期 | 過期 | ADR-0043. |
| Fingerprint (of a code) | 指紋 | 指纹 | 指紋 | ADR-0043: the hash sent instead of the code. |
| Extensions | 拡張機能 | 扩展 | 延伸功能 | Not 擴充功能. |
| Mini Player | ミニプレーヤー | 迷你播放器 | 迷你播放器 |  |
| Equalizer | イコライザ | 均衡器 | 等化器 |  |
| Crossfade | クロスフェード | 淡入淡出 | 淡入淡出 |  |
| Volume Levelling | 音量の均一化 | 音量均衡 | 音量平衡 |  |
| Comments | コメント | 评论 | 評論 | Not 留言. |
| Refresh | 更新 | 刷新 | 重新整理 | ADR-0044: loads the page shown again. Not 再読み込み, 重新加载 or 重新載入 (a browser's reload). |

### Playlists

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| New Playlist… | 新規プレイリスト… | 新建歌单… | 新增播放清單… |  |
| Add to Playlist… | プレイリストに追加… | 添加到歌单… | 加入播放清單… |  |
| Import Playlist… | プレイリストを読み込む… | 导入歌单… | 匯入播放清單… |  |
| Export Playlist… | プレイリストを書き出す… | 导出歌单… | 匯出播放清單… |  |

### Sources and accounts

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| Add a Source | ソースを追加 | 添加来源 | 新增來源 |  |
| Unofficial Plugins | 非公式プラグイン | 非官方插件 | 非官方外掛 | ADR-0033: the plugins Jellyfesh does not sign. It was Community Plugins; the badge stays Community · unofficial. |
| Allow Unofficial Plugins | 非公式プラグインを許可 | 允许非官方插件 | 允許非官方外掛 |  |
| Accounts | アカウント | 账号 | 帳號 |  |
| Add Account… | アカウントを追加… | 添加账号… | 新增帳號… |  |
| Sign In | サインイン | 登录 | 登入 |  |
| Sign Out | サインアウト | 退出登录 | 登出 |  |
| Signed in as {account} | {account} としてサインイン中 | 已登录为 {account} | 已登入為 {account} |  |
| What {service} Gives Jellyfesh | {service} が Jellyfesh に提供するもの | {service} 为 Jellyfesh 提供的内容 | {service} 為 Jellyfesh 提供的內容 |  |

### Streaming Quality

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| Streaming Quality | ストリーミング品質 | 串流音质 | 串流音質 | Not ストリーミング音質, 流媒体音质. |
| Auto | 自動 | 自动 | 自動 |  |
| Master | マスター | 母带 | 母帶 |  |
| Hi-Res | ハイレゾ | 高解析度 | 高解析度 | As in Hi-Res Lossless: ハイレゾロスレス / 高解析度无损 / 高解析度無損. Not Hi-Res in Chinese. |
| Lossless | ロスレス | 无损 | 無損 | The established term; also in Hi-Res Lossless. |
| High | 高 | 高 | 高 | A level, also as a song’s quality and in Downloads. Not 高音質, 高品质. |
| Normal | 標準 | 标准 | 標準 | Not 普通. |
| Low | 低 | 低 | 低 | Not 低音質. |

### Appearance

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| Now Playing Backdrop | 再生中の背景 | 正在播放背景 | 正在播放背景 | Not 再生画面の背景, 正在播放的背景. |
| Artwork | アートワーク | 封面 | 封面 |  |
| Blurred Cover | ぼかしジャケット | 模糊封面 | 模糊封面 |  |
| Panel Material | パネルの素材 | 面板材质 | 面板材質 |  |
| Solid | 不透明 | 不透明 | 不透明 |  |
| Frosted | すりガラス | 磨砂 | 磨砂 | Also the Frosted glass style (v0.1.1). |
| Glass Style | ガラスのスタイル | 玻璃样式 | 玻璃樣式 | v0.1.1, ADR-0039. |
| Standard (glass style) | 標準 | 标准 | 標準 |  |
| Clear (glass style) | 透明 | 透明 | 透明 | The Transparency slider's end stays クリア / 通透. |
| Smoked | スモーク | 烟灰 | 煙灰 |  |
| Milky | 乳白 | 乳白 | 乳白 |  |
| Deep | ディープ | 深邃 | 深邃 |  |
| Fluid (Now Playing Backdrop) | 流体 | 流体 | 流體 | v0.1.1, ADR-0039. |
| Fluid Motion | 流体の動き | 流体动态 | 流體動態 |  |
| Calm (Fluid Motion) | 穏やか | 平静 | 平靜 | As the Calm mood. |
| Flowing | なめらか | 流畅 | 流暢 |  |
| Lively | 軽快 | 活泼 | 活潑 |  |
| Search Fonts | フォントを検索 | 搜索字体 | 搜尋字體 | Typeface's picker (v0.1.1). |
| Fonts on This Device | このデバイスのフォント | 此设备上的字体 | 此裝置上的字體 |  |
| No Fonts Found | フォントが見つかりません | 未找到字体 | 找不到字體 |  |
| Vinyl (Now Playing's button: the artwork as a turning record, v0.1.1, ADR-0038) | レコード | 黑胶唱片 | 黑膠唱片 | The record itself, not the material: not ビニール, 乙烯基. |
| Show Translations (Now Playing's button since v0.1.1, as the Lyrics setting) | 翻訳を表示 | 显示翻译 | 顯示翻譯 | One string for the setting and the button. |
| Layout (the group of Settings › Appearance; the mini player's setting) | レイアウト | 布局 | 版面配置 | v0.1.2, as Customize's group. Not 佈局 in a new string. |
| Navigation (where the places are) | ナビゲーション | 导航 | 導覽 | v0.1.2, ADR-0050. |
| Sidebar | サイドバー | 边栏 | 側邊欄 | As in Customize. Not 侧边栏. |
| Top Bar | トップバー | 顶栏 | 頂端列 |  |
| Icon Rail | アイコンレール | 图标栏 | 圖示列 |  |
| Shelves (Home's layout) | シェルフ | 横排封面 | 橫排封面 | Rows of covers. Not 棚, 货架. |
| Compact (Home's layout) | コンパクト | 紧凑 | 精簡 | As Customize's Density. |
| Card (the mini player's layout) | カード | 卡片 | 卡片 | v0.1.2, ADR-0049. |
| Cover (the mini player's layout) | ジャケット | 封面 | 封面 |  |
| Bar (the mini player's layout) | バー | 横条 | 橫條 | The player bar inside the window is プレーヤーバー / 播放栏 / 播放列. |
| Player Bar (Customize; it was Mini-Player) | プレーヤーバー | 播放栏 | 播放列 | The bar inside the window. Mini Player is only the small window. |
| Shape | 形 | 形状 | 形狀 |  |
| Rounded (the mini player's shape) | 角丸 | 圆角 | 圓角 |  |
| Square | 四角 | 方角 | 方角 |  |
| Capsule | カプセル | 胶囊 | 膠囊 |  |
| Size (the mini player's) | サイズ | 大小 | 大小 | The web's key is `mini\|Size`: Size alone is an AI model's (规模). |
| Small, Medium, Large | 小、中、大 | 小、中、大 | 小、中、大 | As Lyrics Size. |
| Custom (a size of one's own) | カスタム | 自定义 | 自訂 |  |
| Gradual Change (of the lyrics) | なめらかに変化 | 渐变 | 漸變 | v0.1.2, ADR-0051. |
| Opening Animation | オープニングアニメーション | 开场动画 | 開場動畫 | v0.1.2, ADR-0047. Not 启动动画. |
| Plugin | プラグイン | 插件 | 外掛 |  |

### Radio

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| Radio | ラジオ | 电台 | 電台 | ADR-0035; also in Start Radio, Stop Radio, Playing from Radio. |
| Explore | 探索の範囲 | 探索范围 | 探索範圍 | Radio's setting (Settings › Playback › Radio; ADR-0040), always the whole phrase. zh-Hant: 探索 alone is Discover, so never shorten it. Not 冒険度, 发现, 探索程度. |
| Familiar | おなじみ | 熟悉 | 熟悉 | An Explore step: close to the liked songs. Not 定番, 保守. |
| Balanced | バランス | 均衡 | 均衡 | An Explore step, the default. Not 標準, 平衡. |
| Adventurous | 冒険的 | 冒险 | 冒險 | An Explore step: further from the liked songs. Not アドベンチャー, 大胆. |

### AI Sorting

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| Sort… | 分類… | 分类… | 分類… | The menu item that opens AI Sorting. Not 並べ替え…, 排序…, 整理…. |
| Group By | グループ分け | 分组依据 | 分組依據 | Not グループ分けの基準, 分组方式. |
| Language | 言語 | 语言 | 語言 |  |
| Singer | 歌手 | 歌手 | 歌手 |  |
| Style | スタイル | 风格 | 風格 | Also in Unknown Style. |
| Mood | ムード | 情绪 | 情緒 |  |
| Genre | ジャンル | 流派 | 類型 | A song’s genre (About This Song). Not 风格: that is Style. |
| Sort Playlist | グループごとに並べ替え | 按分组排序 | 按分組排序 | Reorders the playlist group by group. Not プレイリストを並べ替え, 排序歌单, 整理歌单. |
| Make a Playlist for Each Group | グループごとにプレイリストを作成 | 为每个分组创建歌单 | 為每個分組建立播放清單 |  |
| Clear Sorting Results | 分類結果を消去 | 清除分类结果 | 清除分類結果 | Not 整理結果, 排序结果. |
| Unknown Language | 不明な言語 | 未知语言 | 未知語言 |  |
| Unknown Singer | 不明な歌手 | 未知歌手 | 未知歌手 |  |
| Unknown Style | 不明なスタイル | 未知风格 | 未知風格 |  |
| Cantonese | 広東語 | 粤语 | 粵語 |  |

### Moods (AI Sorting)

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| Calm | 穏やか | 平静 | 平靜 |  |
| Upbeat | 明るい | 欢快 | 歡快 | Not アップビート. |
| Sad | 切ない | 伤感 | 傷感 | Not 悲しい, 忧伤, 憂傷. |
| Romantic | ロマンチック | 浪漫 | 浪漫 |  |
| Unclear | 判別不能 | 不明确 | 不明確 | Lyrics without one clear mood. Not 判別できない, 难以判断. |
| No Lyrics | 歌詞がありません | 没有歌词 | 沒有歌詞 | The same string as the lyrics pane’s title. Not 歌詞なし, 无歌词. |
| Instrumental | インストゥルメンタル | 纯音乐 | 純音樂 |  |

### Styles (AI Sorting)

| English | ja | zh-Hans | zh-Hant | Notes |
|---|---|---|---|---|
| Pop | ポップ | 流行 | 流行 |  |
| Rock | ロック | 摇滚 | 搖滾 |  |
| Metal | メタル | 金属 | 金屬 |  |
| Hip-Hop | ヒップホップ | 嘻哈 | 嘻哈 |  |
| R&B & Soul | R&B・ソウル | R&B 与灵魂乐 | R&B 與靈魂樂 | Not R&B／ソウル. |
| Electronic | エレクトロニック | 电子 | 電子 |  |
| Jazz | ジャズ | 爵士 | 爵士 |  |
| Blues | ブルース | 布鲁斯 | 藍調 |  |
| Classical | クラシック | 古典 | 古典 |  |
| Folk | フォーク | 民谣 | 民謠 |  |
| Country | カントリー | 乡村 | 鄉村 |  |
| Latin | ラテン | 拉丁 | 拉丁 |  |
| Reggae | レゲエ | 雷鬼 | 雷鬼 |  |
| Soundtrack | サウンドトラック | 原声 | 原聲 | Not 原聲帶. |
| World | ワールド | 世界音乐 | 世界音樂 |  |
| Easy Listening | イージーリスニング | 轻音乐 | 輕音樂 |  |

## Sentences

The v0.0.10 and v0.1.0 sentences, as every app words them. Placeholders are the web's.

### For You

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Because You Played {artist} | {artist} を再生したあなたへ | 因为你听过 {artist} | 因為你聽過 {artist} |
| Nothing for You Yet | おすすめはまだありません | 暂无推荐 | 尚無推薦 |
| Play some music or sign in to a source to see recommendations here. | 音楽を再生するか、ソースにサインインすると、ここにおすすめが表示されます。 | 播放一些音乐，或登录一个来源，即可在这里看到推荐。 | 播放一些音樂，或登入一個來源，即可在這裡看到推薦。 |

### Radio (v0.1.1, ADR-0040)

Settings › Playback › Radio, under Explore. "Liked songs" keeps Radio's
words: お気に入りの曲, 收藏的歌曲, 最愛的歌曲.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| How far Radio reaches beyond your liked songs. | ラジオがお気に入りの曲からどこまで広げて曲を選ぶか。 | 电台从你收藏的歌曲向外延伸多远。 | 電台從你最愛的歌曲向外延伸多遠。 |

### What {service} Gives Jellyfesh

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Songs, albums, artists and playlists in Search | 検索で曲、アルバム、アーティスト、プレイリスト | 在搜索中查找歌曲、专辑、艺人和歌单 | 在搜尋中尋找歌曲、專輯、藝人和播放清單 |
| Your liked songs | お気に入りの曲 | 你喜欢的歌曲 | 你喜歡的歌曲 |
| Your liked albums | お気に入りのアルバム | 你喜欢的专辑 | 你喜歡的專輯 |
| Your followed artists | フォロー中のアーティスト | 你关注的艺人 | 你追蹤的藝人 |
| Your playlists | あなたのプレイリスト | 你的歌单 | 你的播放清單 |
| Recommendations in For You | 「あなたへのおすすめ」のおすすめ | “为你推荐”中的推荐 | 「為你推薦」中的推薦 |
| Its own Discover page | 独自の発見ページ | 它自己的发现页面 | 它自己的探索頁面 |
| Lyrics | 歌詞 | 歌词 | 歌詞 |
| Comments | コメント | 评论 | 評論 |
| Details about songs, albums and artists | 曲、アルバム、アーティストの詳細 | 歌曲、专辑和艺人的详细信息 | 歌曲、專輯和藝人的詳細資訊 |
| Downloads | ダウンロード | 下载 | 下載 |
| Streaming up to {level} | 最高 {level} でストリーミング | 最高 {level} 音质播放 | 最高 {level} 音質播放 |
| Plays on {service}’s own apps and devices | {service} のアプリやデバイスで再生 | 在 {service} 自己的应用和设备上播放 | 在 {service} 自己的 App 和裝置上播放 |

### Sources and downloads

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| A newer version ({update}) is in Jellyfesh’s Community Plugins. | Jellyfesh のコミュニティプラグインに新しいバージョン（{update}）があります。 | Jellyfesh 社区插件中有更新的版本（{update}）。 | Jellyfesh 社群外掛中有較新的版本（{update}）。 |
| Official sources are signed by Jellyfesh. Unofficial plugins use services without their permission and are off unless you allow them. | 公式ソースは Jellyfesh が署名しています。非公式プラグインはサービスの許可なくサービスを利用するもので、許可しない限りオフのままです。 | 官方来源由 Jellyfesh 签名。非官方插件未经服务许可使用服务，除非你允许，否则保持关闭。 | 官方來源由 Jellyfesh 簽署。非官方外掛未經服務許可使用服務，除非你允許，否則會保持關閉。 |
| Allow Unofficial Plugins? | 非公式プラグインを許可しますか？ | 允许非官方插件？ | 允許非官方外掛？ |
| This turns on every unofficial plugin, those that come with Jellyfesh and any you install from a file. | Jellyfesh に付属するものも、ファイルからインストールしたものも、すべての非公式プラグインがオンになります。 | 这会启用所有非官方插件，包括 Jellyfesh 自带的和你从文件安装的。 | 這會啟用所有非官方外掛，包括 Jellyfesh 內附的和你從檔案安裝的。 |
| Downloading from them breaks the service’s terms. Download only songs your account can already play, and keep them for yourself. | これらからのダウンロードはサービスの利用規約に反します。アカウントですでに再生できる曲だけをダウンロードし、個人で使うだけにしてください。 | 从它们下载违反服务条款。请只下载你的账号已经可以播放的歌曲，并仅供自己使用。 | 從它們下載違反服務條款。請只下載你的帳號已經可以播放的歌曲，並僅供自己使用。 |
| Plugins you install from files are not made or checked by Jellyfesh. | ファイルからインストールするプラグインは Jellyfesh が作成・確認したものではありません。 | 从文件安装的插件并非由 Jellyfesh 制作或审核。 | 從檔案安裝的外掛並非由 Jellyfesh 製作或審核。 |
| Unofficial plugins are turned off. | 非公式プラグインはオフです。 | 非官方插件已关闭。 | 非官方外掛已關閉。 |
| {service} only lets your account play a preview of this song. | {service} では、このアカウントはこの曲の試聴しかできません。 | {service} 只允许你的账号试听这首歌。 | {service} 只允許你的帳號試聽這首歌。 |
| {service} sent a protected file, which Jellyfesh doesn’t download. | {service} から保護されたファイルが届きました。Jellyfesh はダウンロードしません。 | {service} 发来的是受保护的文件，Jellyfesh 不会下载。 | {service} 傳來的是受保護的檔案，Jellyfesh 不會下載。 |
| Sign Out of {account} | {account} からサインアウト | 退出登录 {account} | 登出 {account} |

### Downloads settings (v0.1.0, ADR-0034)

Settings › Downloads in every app, and the name picker's words. A field keeps
its name wherever it shows: a chip, an Add button, a tag's checkbox.
`{field}` is the unknown field with its braces, as typed (`{genre}`);
`{path}` is the preview's path.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| File Names | ファイル名 | 文件名 | 檔案名稱 |
| The parts of each file’s name, in order. A / starts a folder. | 各ファイル名の要素を順に並べます。/ でフォルダを区切ります。 | 按顺序排列每个文件名的组成部分。/ 表示新建一层文件夹。 | 按順序排列每個檔案名稱的組成部分。/ 表示新增一層資料夾。 |
| Name Parts | 名前の要素 | 名称组成部分 | 名稱組成部分 |
| Add | 追加 | 添加 | 加入 |
| Artist | アーティスト | 艺人 | 藝人 |
| Album Artist | アルバムアーティスト | 专辑艺人 | 專輯藝人 |
| Album | アルバム | 专辑 | 專輯 |
| Title | タイトル | 标题 | 標題 |
| Track Number | トラック番号 | 曲目编号 | 曲目編號 |
| Disc Number | ディスク番号 | 光盘编号 | 光碟編號 |
| Year | 年 | 年份 | 年份 |
| Source | ソース | 来源 | 來源 |
| Folder | フォルダ | 文件夹 | 資料夾 |
| Space | スペース | 空格 | 空格 |
| Dash | ハイフン | 连字符 | 連字號 |
| Dot | ドット | 点 | 點 |
| Move Left | 左へ移動 | 左移 | 左移 |
| Move Right | 右へ移動 | 右移 | 右移 |
| Remove | 削除 | 移除 | 移除 |
| Preview: {path} | プレビュー: {path} | 预览：{path} | 預覽：{path} |
| Add at least one part. | 要素を 1 つ以上追加してください。 | 请至少添加一个组成部分。 | 請至少新增一個組成部分。 |
| Jellyfesh doesn’t know {field}. | Jellyfesh は {field} を認識できません。 | Jellyfesh 无法识别 {field}。 | Jellyfesh 無法識別 {field}。 |
| A { has no closing }. | { に対応する } がありません。 | { 缺少对应的 }。 | { 缺少對應的 }。 |
| A folder has no name: remove the extra /. | 名前のないフォルダがあります。余分な / を削除してください。 | 有一个文件夹没有名称：请删除多余的 /。 | 有一個資料夾沒有名稱：請刪除多餘的 /。 |
| The name ends with a folder: add a part after the last /. | 名前がフォルダで終わっています。最後の / の後に要素を追加してください。 | 名称以文件夹结尾：请在最后一个 / 之后添加组成部分。 | 名稱以資料夾結尾：請在最後一個 / 之後新增組成部分。 |
| Without the title, songs may get the same name. | タイトルがないと、複数の曲が同じ名前になることがあります。 | 没有标题时，多首歌曲可能会同名。 | 沒有標題時，多首歌曲可能會同名。 |
| Edit as Text | テキストで編集 | 以文本编辑 | 以文字編輯 |
| Use Default | デフォルトに戻す | 恢复默认 | 恢復預設 |
| Tags | タグ | 标签 | 標籤 |
| Converted files get the checked tags. Original files get the ones they lack when Add Missing Tags is on. | 変換されたファイルには、チェックしたタグが書き込まれます。オリジナルのファイルには、「不足しているタグを追加」がオンのとき、足りないタグだけが追加されます。 | 转换后的文件会写入已勾选的标签；开启“补充缺少的标签”后，原始文件只补上缺少的标签。 | 轉換後的檔案會寫入已勾選的標籤；開啟「補上缺少的標籤」後，原始檔案只補上缺少的標籤。 |
| Add Missing Tags | 不足しているタグを追加 | 补充缺少的标签 | 補上缺少的標籤 |
| Original files are kept as they are unless this is on. | これがオフのときは、オリジナルのファイルをそのまま保存します。 | 关闭此项时，原始文件保持原样。 | 關閉此項時，原始檔案保持原樣。 |
| Genre | ジャンル | 流派 | 類型 |
| Cover | ジャケット | 封面 | 封面 |
| Lyrics | 歌詞 | 歌词 | 歌詞 |
| Lyrics and Cover Files | 歌詞とジャケットのファイル | 歌词和封面文件 | 歌詞和封面檔案 |
| Save .lrc Files | .lrc ファイルを保存 | 保存 .lrc 文件 | 儲存 .lrc 檔案 |
| Synced lyrics in an .lrc file beside each song. | 同期歌詞を、各曲の隣に .lrc ファイルとして保存します。 | 将同步歌词另存为每首歌旁边的 .lrc 文件。 | 將同步歌詞另存為每首歌旁邊的 .lrc 檔案。 |
| Save Cover Image | ジャケット画像を保存 | 保存封面图片 | 儲存封面圖片 |
| A cover image in each album’s folder, or one named after the song when albums share a folder. | 各アルバムのフォルダにジャケット画像を保存します。複数のアルバムが同じフォルダに入る場合は、曲と同じ名前で保存します。 | 在每张专辑的文件夹中保存封面图片；多张专辑共用一个文件夹时，则以歌曲名称命名。 | 在每張專輯的資料夾中儲存封面圖片；多張專輯共用一個資料夾時，則以歌曲名稱命名。 |

Jellyfesh Web only (its Folder and the files a browser saves one at a
time); `{folder}` is the chosen folder's name, `{title}` the song's:

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Your browser’s downloads | ブラウザのダウンロード | 浏览器的下载 | 瀏覽器的下載 |
| Choose Folder… | フォルダを選択… | 选择文件夹… | 選擇資料夾… |
| Change… | 変更… | 更改… | 更改… |
| Use Browser Downloads | ブラウザのダウンロードを使う | 使用浏览器下载 | 使用瀏覽器下載 |
| Songs are saved in your browser’s downloads, without folders. Choose a folder to keep them in the folders their names make. | 曲はフォルダを作らずにブラウザのダウンロードに保存されます。フォルダを選ぶと、名前に沿ったフォルダに分けて保存できます。 | 歌曲会保存到浏览器的下载中，不建文件夹。选择一个文件夹，即可按名称分文件夹保存。 | 歌曲會儲存到瀏覽器的下載中，不建立資料夾。選擇一個資料夾，即可按名稱分資料夾儲存。 |
| Songs are saved in this folder, in the folders their names make. | 曲はこのフォルダ内に、名前に沿ったフォルダに分けて保存されます。 | 歌曲会保存到此文件夹中，并按名称分文件夹存放。 | 歌曲會儲存到此資料夾中，並按名稱分資料夾存放。 |
| Jellyfesh asks again for permission to save in “{folder}” when you download. | ダウンロード時に、Jellyfesh が「{folder}」に保存する許可をもう一度求めます。 | 下载时，Jellyfesh 会再次请求保存到“{folder}”的权限。 | 下載時，Jellyfesh 會再次請求儲存到「{folder}」的權限。 |
| This browser saves each file in its own downloads folder, without folders. Chrome and Edge on a computer can save into a folder you choose. | このブラウザでは、各ファイルをフォルダを作らずにブラウザのダウンロードフォルダに保存します。パソコンの Chrome と Edge では、選んだフォルダに保存できます。 | 此浏览器会将每个文件保存到它自己的下载文件夹中，不建文件夹。电脑上的 Chrome 和 Edge 可以保存到你选择的文件夹。 | 此瀏覽器會將每個檔案儲存到它自己的下載資料夾中，不建立資料夾。電腦上的 Chrome 和 Edge 可以儲存到你選擇的資料夾。 |
| Without a folder, only the part after the last / names the file. | フォルダがない場合は、最後の / より後の部分だけがファイル名になります。 | 没有选择文件夹时，只有最后一个 / 之后的部分会成为文件名。 | 沒有選擇資料夾時，只有最後一個 / 之後的部分會成為檔案名稱。 |
| Jellyfesh Web saves original files: they get the checked tags they lack when Add Missing Tags is on. | Jellyfesh Web はオリジナルのファイルを保存します。「不足しているタグを追加」がオンのときは、チェックしたタグのうち足りないものが追加されます。 | Jellyfesh Web 保存的是原始文件：开启“补充缺少的标签”后，会补上文件缺少的已勾选标签。 | Jellyfesh Web 儲存的是原始檔案：開啟「補上缺少的標籤」後，會補上檔案缺少的已勾選標籤。 |
| Your browser saves one file at a time, so Jellyfesh offers these after each song. | ブラウザは一度に 1 つのファイルしか保存しないため、Jellyfesh は曲ごとにこれらのファイルを保存するか確認します。 | 浏览器一次只保存一个文件，因此 Jellyfesh 会在每首歌之后提供这些文件。 | 瀏覽器一次只儲存一個檔案，因此 Jellyfesh 會在每首歌之後提供這些檔案。 |
| Save the Lyrics and Cover? | 歌詞とジャケットも保存しますか？ | 同时保存歌词和封面？ | 同時儲存歌詞和封面？ |
| Save the Lyrics? | 歌詞も保存しますか？ | 同时保存歌词？ | 同時儲存歌詞？ |
| Save the Cover? | ジャケットも保存しますか？ | 同时保存封面？ | 同時儲存封面？ |
| Save .lrc File | .lrc ファイルを保存 | 保存 .lrc 文件 | 儲存 .lrc 檔案 |
| Saved “{title}” in {folder}. | 「{title}」を {folder} に保存しました。 | 已将“{title}”保存到 {folder}。 | 已將「{title}」儲存到 {folder}。 |
### Choose at each download (v0.1.1, ADR-0041)

The Download sheet and Settings › Downloads › Ask Each Time. `{name}` is
the song's, album's or playlist's name. The sheet's other words are Settings
› Downloads' (above). Ask Each Time's caption has three forms: the
desktops' (folder, quality and what to include), Jellyfesh Web's (no
quality) and Android's (no folder to choose); each app has its own.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Download “{name}” | 「{name}」をダウンロード | 下载“{name}” | 下載「{name}」 |
| What to Include | 含める内容 | 包含的内容 | 包含的內容 |
| Use These Settings Next Time | 次回もこの設定を使う | 下次也使用这些设置 | 下次也使用這些設定 |
| Don’t Ask Again | 今後は確認しない | 不再询问 | 不再詢問 |
| Later downloads start at once with these settings. You can turn Ask Each Time back on in Settings › Downloads. | 次回からは、この設定ですぐにダウンロードを始めます。「毎回確認」は設定 › ダウンロードでもう一度オンにできます。 | 之后的下载会直接按这些设置开始。可以在“设置 › 下载”中重新打开“每次询问”。 | 之後的下載會直接按這些設定開始。可以在「設定 › 下載」中重新開啟「每次詢問」。 |
| Ask Each Time | 毎回確認 | 每次询问 | 每次詢問 |
| Choose the folder, quality and what to include each time you download. | ダウンロードのたびに、フォルダ、音質、含める内容を選びます。 | 每次下载时选择文件夹、音质和包含的内容。 | 每次下載時選擇資料夾、音質和包含的內容。 |
| Choose the folder and what to include each time you download. | ダウンロードのたびに、フォルダと含める内容を選びます。 | 每次下载时选择文件夹和包含的内容。 | 每次下載時選擇資料夾和包含的內容。 |
| Choose the quality and what to include each time you download. | ダウンロードのたびに、音質と含める内容を選びます。 | 每次下载时选择音质和包含的内容。 | 每次下載時選擇音質和包含的內容。 |

### Refresh and whole lists (v0.1.1, ADR-0044)

The notice while a Shuffle gathers a source's whole list, and what it says
when the list is longer than a Shuffle takes. `{loaded}` and `{total}` are
counts in the person's language (`{total}` at most 5,000); `{n}` is 5,000.
Japanese and Chinese write "{loaded}/{total}" as the CSV import's
"Finding Songs…" does. Refresh is under Features.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Loading Songs… {loaded} | 曲を読み込んでいます… {loaded} | 正在加载歌曲… {loaded} | 正在載入歌曲… {loaded} |
| Loading Songs… {loaded} of {total} | 曲を読み込んでいます… {loaded}/{total} | 正在加载歌曲… {loaded}/{total} | 正在載入歌曲… {loaded}/{total} |
| Shuffling the first {n} songs. | 最初の {n} 曲をシャッフルします。 | 将随机播放前 {n} 首歌曲。 | 將隨機播放前 {n} 首歌曲。 |

### Layouts, lyrics, the mini player and the opening animation (v0.1.2, ADR-0047 and ADR-0049 to 0051)

Settings › Appearance, the mini player's menu, and what screen readers say.
Keep on Top is 常に手前に表示 / 保持在最前 / 保持在最上層.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Where the places are in a wide window. | 広いウインドウで、各画面への入口を置く場所です。 | 宽窗口中各页面入口的位置。 | 寬視窗中各頁面入口的位置。 |
| Compact shows more of your music at once. | 「コンパクト」にすると、一度により多くの音楽を表示します。 | “紧凑”一次显示更多音乐。 | 「精簡」一次顯示更多音樂。 |
| Lines brighten and dim gradually, words fill with a soft edge, and lines fade at the top and bottom. | 行がゆっくり明るくなって暗くなり、単語はやわらかな境目で塗られ、上下の端で行が薄れます。 | 歌词行逐渐变亮和变暗，逐字填充的边缘柔和，上下两端的歌词逐渐淡出。 | 歌詞行逐漸變亮和變暗，逐字填色的邊緣柔和，上下兩端的歌詞逐漸淡出。 |
| Drag the mini player’s edge for any other size. | ミニプレーヤーの端をドラッグすると、好きな大きさにできます。 | 拖动迷你播放器的边缘即可调成其他大小。 | 拖曳迷你播放器的邊緣即可調成其他大小。 |
| Hide at the Screen’s Edge | 画面の端に隠す | 在屏幕边缘隐藏 | 在螢幕邊緣隱藏 |
| Dragged to an edge, the mini player slides out of sight until you point at its tab. | 画面の端までドラッグすると、ミニプレーヤーは隠れます。端に残るつまみにポインタを合わせると戻ります。 | 将迷你播放器拖到屏幕边缘后，它会滑出视线；指向边缘的小标签即可让它回来。 | 將迷你播放器拖到螢幕邊緣後，它會滑出視線；指向邊緣的小標籤即可讓它回來。 |
| Show Mini Player (the tab, for screen readers) | ミニプレーヤーを表示 | 显示迷你播放器 | 顯示迷你播放器 |
| Open Jellyfesh | Jellyfesh を開く | 打开 Jellyfesh | 開啟 Jellyfesh |
| Play from this line (a lyric line, for screen readers) | この行から再生 | 从这句歌词开始播放 | 從這句歌詞開始播放 |
| The Jellyfesh icon draws itself when the app opens. | アプリを開くと、Jellyfesh のアイコンが描かれます。 | 打开应用时，Jellyfesh 的图标会自己画出来。 | 開啟應用程式時，Jellyfesh 的圖示會自己畫出來。 |
| Corners, glass, type, layout and shortcut keys. | 角の丸み、ガラス、文字、レイアウト、ショートカットキー。 | 圆角、玻璃、字体、布局和快捷键。 | 圓角、玻璃、字體、版面配置和快捷鍵。 |

### Shortcut Keys (v0.1.2, ADR-0052)

Shortcut Keys is ショートカットキー / 快捷键 / 快捷鍵 (not 快速鍵). The names of the
commands are Customize's (`plugins/customize/l10n/*.json`). `{keys}` is the key as
it is shown, such as Ctrl+Shift+K or ⇧⌘K; `{backspace}` is ⌫ on a Mac and Backspace
elsewhere; `{command}` is a command's name.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Press the keys… | キーを押してください… | 请按下按键… | 請按下按鍵… |
| Esc cancels, {backspace} removes the key. | Esc でキャンセル、{backspace} でキーをなしにします。 | 按 Esc 取消，按 {backspace} 移除按键。 | 按 Esc 取消，按 {backspace} 移除按鍵。 |
| No Key | キーなし | 无按键 | 無按鍵 |
| Use Default (as in Downloads) | デフォルトに戻す | 恢复默认 | 恢復預設 |
| {keys} is used for {command}. | {keys} は「{command}」に使われています。 | {keys} 已用于“{command}”。 | {keys} 已用於「{command}」。 |
| Replace | 置き換える | 替换 | 取代 |
| Jellyfesh can’t use this key. | このキーは使えません。 | 无法使用此按键。 | 無法使用此按鍵。 |
| {keys} is for editing text. | {keys} は文字の編集に使うキーです。 | {keys} 用于编辑文字。 | {keys} 用於編輯文字。 |
| {keys} is for moving around in Jellyfesh. | {keys} は Jellyfesh の操作に使うキーです。 | {keys} 用于在 Jellyfesh 中导航。 | {keys} 用於在 Jellyfesh 中瀏覽。 |
| Your system uses {keys}. | {keys} はシステムが使うキーです。 | {keys} 已被系统使用。 | {keys} 已被系統使用。 |
| Your browser uses {keys}. (web) | {keys} はブラウザが使うキーです。 | {keys} 已被浏览器使用。 | {keys} 已被瀏覽器使用。 |
| Jellyfesh uses {keys} for something else. | {keys} は Jellyfesh のほかの操作に使われています。 | Jellyfesh 已将 {keys} 用于其他操作。 | Jellyfesh 已將 {keys} 用於其他操作。 |
| Changes the shortcut key. (for screen readers) | ショートカットキーを変更します。 | 更改快捷键。 | 更改快捷鍵。 |
| Space (the key cap) | スペース | 空格 | 空格 |

### Plugin Guide (v0.1.2, ADR-0048)

The words between ** ** are bold. Add a Source, Unofficial Plugins, Allow
Unofficial Plugins, Install from File…, Enabled and the badges are the ones of
Settings › Sources. Back, Continue and Done are the ones the apps have.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Managing Plugins (the guide's title) | プラグインの管理 | 管理插件 | 管理外掛 |
| Plugin Guide… | プラグインガイド… | 插件指南… | 外掛指南… |
| Skip | スキップ | 跳过 | 略過 |
| Page {n} of {total} (for screen readers) | {total} ページ中 {n} ページ目 | 第 {n} 页，共 {total} 页 | 第 {n} 頁，共 {total} 頁 |
| What Plugins Are | プラグインとは | 什么是插件 | 什麼是外掛 |
| Jellyfesh plays the music in your folders. Plugins add the rest. | Jellyfesh はフォルダにある音楽を再生します。それ以外はプラグインが加えます。 | Jellyfesh 播放你文件夹中的音乐，其余的由插件添加。 | Jellyfesh 播放你資料夾中的音樂，其餘的由外掛加入。 |
| **Sources** play music from your own server or a service. | **ソース**は、自分のサーバーやサービスの音楽を再生します。 | **来源**播放你自己的服务器或某项服务中的音乐。 | **來源**播放你自己的伺服器或某項服務中的音樂。 |
| **Extensions** add features, such as AI Lyrics and Customize. | **拡張機能**は、AI 歌詞やカスタマイズなどの機能を加えます。 | **扩展**添加功能，例如 AI 歌词和自定义。 | **延伸功能**加入功能，例如 AI 歌詞和自訂。 |
| A plugin can reach only the addresses it lists, and never your files. | プラグインが接続できるのは、自身が示しているアドレスだけです。あなたのファイルには触れません。 | 插件只能访问它列出的地址，绝不会接触你的文件。 | 外掛只能連線到它列出的位址，絕不會接觸你的檔案。 |
| Choose a service, then sign in. You can add more later in Sources. | サービスを選んでサインインします。後から「ソース」でさらに追加できます。 | 选择一项服务，然后登录。以后可以在“来源”中添加更多。 | 選擇一項服務，然後登入。之後可以在「來源」中新增更多。 |
| Some services have no official way in. Unofficial plugins connect without their permission, so they are off until you allow them. | 公式の接続方法がないサービスもあります。非公式プラグインはサービスの許可なく接続するため、許可するまでオフのままです。 | 有些服务没有官方的接入方式。非官方插件未经这些服务许可就会连接，因此在你允许之前保持关闭。 | 有些服務沒有官方的連線方式。非官方外掛未經這些服務許可就會連線，因此在你允許之前保持關閉。 |
| Turn On, Update and Uninstall | オン、アップデート、アンインストール | 开启、更新和卸载 | 開啟、更新和解除安裝 |
| Turn a plugin off and its sign-in and settings stay. The plugins that come with Jellyfesh update with it. | プラグインをオフにしても、サインインと設定は残ります。Jellyfesh に付属するプラグインは、Jellyfesh と一緒にアップデートされます。 | 关闭插件后，它的登录和设置仍会保留。Jellyfesh 自带的插件会随 Jellyfesh 一起更新。 | 關閉外掛後，它的登入和設定仍會保留。Jellyfesh 內建的外掛會隨 Jellyfesh 一起更新。 |
| To remove one, choose Uninstall… under it in Settings. | 削除するには、「設定」でそのプラグインの下にある「アンインストール…」を選びます。 | 要移除插件，请在“设置”中该插件下方选择“卸载…”。 | 要移除外掛，請在「設定」中該外掛下方選擇「解除安裝…」。 |
| Install from a File | ファイルからインストール | 从文件安装 | 從檔案安裝 |
| A plugin is one .jfpkg file. Install only plugins whose maker you trust: Jellyfesh doesn’t check unofficial ones. | プラグインは 1 つの .jfpkg ファイルです。作者を信頼できるプラグインだけをインストールしてください。Jellyfesh は非公式のものを確認しません。 | 一个插件就是一个 .jfpkg 文件。请只安装你信任其作者的插件：Jellyfesh 不会检查非官方插件。 | 一個外掛就是一個 .jfpkg 檔案。請只安裝你信任其作者的外掛：Jellyfesh 不會檢查非官方外掛。 |
| You find all of this in Settings › Sources and Settings › Extensions. | これらはすべて「設定 › ソース」と「設定 › 拡張機能」にあります。 | 这些都在“设置 › 来源”和“设置 › 扩展”中。 | 這些都在「設定 › 來源」和「設定 › 延伸功能」中。 |

### Signing in with a code (v0.1.0, ADR-0036)

Under the QR code beside a code to type elsewhere (Jellyfin's Quick
Connect). `{name}` is the source's name. Approve is 承認 / 批准 / 核准, as in
"Waiting for approval…".

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Scan with your phone, sign in to {name} there, then approve. | スマートフォンで読み取り、そこで {name} にサインインしてから承認してください。 | 用手机扫描，在手机上登录 {name}，然后批准。 | 用手機掃描，在手機上登入 {name}，然後核准。 |
| Your phone must reach {name} at the same address as this device. | スマートフォンは、このデバイスと同じアドレスで {name} に接続できる必要があります。 | 你的手机必须能通过与此设备相同的地址访问 {name}。 | 你的手機必須能透過與此裝置相同的位址連線到 {name}。 |

### Playlists

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Finding Songs… {done} of {total} | 曲を探しています… {done}/{total} | 正在查找歌曲… {done}/{total} | 正在尋找歌曲… {done}/{total} |
| {found} of {total} songs found | {total} 曲中 {found} 曲が見つかりました | 找到 {found}/{total} 首歌曲 | 找到 {found}/{total} 首歌曲 |
| Not Found (the songs an import didn’t find) | 見つからなかった曲 | 未找到 | 找不到 |

### AI Sorting

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Sort “{playlist}” (the sheet’s title) | 「{playlist}」を分類 | 分类“{playlist}” | 分類「{playlist}」 |
| Sorting… {percent}% | 分類中… {percent}% | 正在分类… {percent}% | 正在分類… {percent}% |
| Couldn’t sort: {message} | 分類できませんでした：{message} | 无法分类：{message} | 無法分類：{message} |
| Download the {model} text model ({size}) to sort on this device. | このデバイスで分類するには、{model} テキストモデル（{size}）をダウンロードしてください。 | 下载 {model} 文本模型（{size}）即可在此设备上分类。 | 下載 {model} 文字模型（{size}）即可在此裝置上分類。 |
| Downloading {model}… {percent}% | {model} をダウンロード中… {percent}% | 正在下载 {model}… {percent}% | 正在下載 {model}… {percent}% |
| AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro. | AI 歌詞、AI 分類、カスタマイズは Jellyfesh Pro の機能です。 | AI 歌词、AI 分类和自定义是 Jellyfesh Pro 的一部分。 | AI 歌詞、AI 分類和自訂是 Jellyfesh Pro 的一部分。 |
| AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, style and mood. Customize makes Jellyfesh yours: corners, glass, type, lyrics and layout. | AI 歌詞は、どんな曲にも同期歌詞を作ります。AI 分類は、プレイリストを言語、歌手、スタイル、ムードでグループ分けします。カスタマイズでは、角、ガラス、書体、歌詞、レイアウトを自分好みにできます。 | AI 歌词可为任何歌曲制作同步歌词。AI 分类可按语言、歌手、风格和情绪为歌单分组。自定义让 Jellyfesh 成为你的风格：圆角、玻璃、字体、歌词和布局。 | AI 歌詞可為任何歌曲製作同步歌詞。AI 分類可按語言、歌手、風格和情緒為播放清單分組。自訂讓 Jellyfesh 成為你的風格：圓角、玻璃、字體、歌詞和佈局。 |

### Jellyfesh Pro codes (v0.1.0, ADR-0032)

`{date}` is the platform's medium date in the person's language.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Enter Code… | コードを入力… | 输入激活码… | 輸入啟用碼… |
| Enter Code | コードを入力 | 输入激活码 | 輸入啟用碼 |
| Code | コード | 激活码 | 啟用碼 |
| Activate | 有効にする | 激活 | 啟用 |
| Checking… | 確認しています… | 正在检查… | 正在檢查… |
| Check Again | もう一度確認 | 重新检查 | 重新檢查 |
| Remove Code… | コードを削除… | 移除激活码… | 移除啟用碼… |
| Remove Code | コードを削除 | 移除激活码 | 移除啟用碼 |
| Remove the Code? | コードを削除しますか？ | 移除激活码？ | 移除啟用碼？ |
| Pro features stop until you enter a code or buy Jellyfesh Pro. | コードを入力するか Jellyfesh Pro を購入するまで、Pro の機能は使えなくなります。 | 在你输入激活码或购买 Jellyfesh Pro 之前，Pro 功能将停止。 | 在你輸入啟用碼或購買 Jellyfesh Pro 之前，Pro 功能將停止。 |
| Jellyfesh Pro is on. | Jellyfesh Pro がオンになりました。 | Jellyfesh Pro 已开启。 | Jellyfesh Pro 已開啟。 |
| Pro is on · code …-{suffix} · checked today | Pro はオン · コード …-{suffix} · 今日確認済み | Pro 已开启 · 激活码 …-{suffix} · 今天已检查 | Pro 已開啟 · 啟用碼 …-{suffix} · 今天已檢查 |
| Pro is on · code …-{suffix} · checked {date} | Pro はオン · コード …-{suffix} · {date} に確認済み | Pro 已开启 · 激活码 …-{suffix} · {date} 已检查 | Pro 已開啟 · 啟用碼 …-{suffix} · {date} 已檢查 |
| Checking your code… | コードを確認しています… | 正在检查你的激活码… | 正在檢查你的啟用碼… |
| Couldn’t check your code; Pro stays on until {date}. | コードを確認できませんでした。Pro は {date} までオンのままです。 | 无法检查你的激活码；Pro 将保持开启至 {date}。 | 無法檢查你的啟用碼；Pro 將保持開啟至 {date}。 |
| Pro is paused: connect to the internet so Jellyfesh can check your code. | Pro は一時停止中です。Jellyfesh がコードを確認できるよう、インターネットに接続してください。 | Pro 已暂停：请连接互联网，以便 Jellyfesh 检查你的激活码。 | Pro 已暫停：請連上網際網路，以便 Jellyfesh 檢查你的啟用碼。 |
| Pro is paused: Jellyfesh couldn’t get the code list. Try again later. | Pro は一時停止中です。Jellyfesh はコードの一覧を取得できませんでした。後でもう一度お試しください。 | Pro 已暂停：Jellyfesh 无法获取激活码列表。请稍后再试。 | Pro 已暫停：Jellyfesh 無法取得啟用碼清單。請稍後再試。 |
| Pro is paused: the code list couldn’t be verified. Update Jellyfesh, then try again. | Pro は一時停止中です。コードの一覧を検証できませんでした。Jellyfesh をアップデートしてから、もう一度お試しください。 | Pro 已暂停：无法验证激活码列表。请更新 Jellyfesh，然后再试一次。 | Pro 已暫停：無法驗證啟用碼清單。請更新 Jellyfesh，然後再試一次。 |
| This code was removed, so Pro is off. | このコードは削除されたため、Pro はオフです。 | 此激活码已被移除，因此 Pro 已关闭。 | 此啟用碼已被移除，因此 Pro 已關閉。 |
| That doesn’t look like a Jellyfesh code. | Jellyfesh のコードではないようです。 | 这看起来不像 Jellyfesh 激活码。 | 這看起來不像 Jellyfesh 啟用碼。 |
| This code isn’t valid. If you just got it, try again in a few minutes. | このコードは有効ではありません。受け取ったばかりの場合は、数分後にもう一度お試しください。 | 此激活码无效。如果你刚刚拿到它，请过几分钟再试。 | 此啟用碼無效。如果你剛拿到它，請過幾分鐘再試。 |
| Couldn’t check the code: connect to the internet and try again. | コードを確認できませんでした。インターネットに接続して、もう一度お試しください。 | 无法检查激活码：请连接互联网后再试。 | 無法檢查啟用碼：請連上網際網路後再試。 |
| Couldn’t check the code: Jellyfesh couldn’t get the code list. Try again later. | コードを確認できませんでした。Jellyfesh はコードの一覧を取得できませんでした。後でもう一度お試しください。 | 无法检查激活码：Jellyfesh 无法获取激活码列表。请稍后再试。 | 無法檢查啟用碼：Jellyfesh 無法取得啟用碼清單。請稍後再試。 |
| Couldn’t check the code: the code list couldn’t be verified. Update Jellyfesh, then try again. | コードを確認できませんでした。コードの一覧を検証できませんでした。Jellyfesh をアップデートしてから、もう一度お試しください。 | 无法检查激活码：无法验证激活码列表。请更新 Jellyfesh，然后再试一次。 | 無法檢查啟用碼：無法驗證啟用碼清單。請更新 Jellyfesh，然後再試一次。 |
| Pro features are free in this preview build. (Pro Preview; it was “…during the public beta.” before v0.1.0) | このプレビュー版では、Pro の機能は無料です。 | 在此预览版中，Pro 功能免费。 | 在此預覽版中，Pro 功能免費。 |

### Welcome Guide (v0.1.1, ADR-0042)

The guide every app opens at the first launch, and Settings › About ›
Welcome Guide…. Its Jellyfesh Pro paragraph reuses the Pro sheet's sentences
above; the installers' guides (`tools/release/install_guide.py`) use the same
words. Its privacy part says what entering a code sends: "A Pro code is
checked against a public list on GitHub. …" in builds without the Jellyfesh
Pro server, "If you enter a Jellyfesh Pro code, …" in builds made with one
(ADR-0043 §8).

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Welcome Guide… | ウェルカムガイド… | 欢迎指南… | 歡迎指南… |
| Welcome to Jellyfesh | Jellyfesh へようこそ | 欢迎使用 Jellyfesh | 歡迎使用 Jellyfesh |
| An elegant, lightweight music player. | 上品で軽やかな音楽プレーヤー。 | 优雅、轻巧的音乐播放器。 | 優雅、輕巧的音樂播放器。 |
| Where Jellyfesh Is Installed | Jellyfesh のインストール先 | Jellyfesh 的安装位置 | Jellyfesh 的安裝位置 |
| Jellyfesh is installed here: | Jellyfesh はここにインストールされています： | Jellyfesh 安装在这里： | Jellyfesh 安裝在這裡： |
| Installed with Flatpak. (Linux) | Flatpak でインストールされています。 | 通过 Flatpak 安装。 | 透過 Flatpak 安裝。 |
| Your library and settings are kept apart from the app, so they stay when you remove or move it. | ライブラリと設定はアプリとは別に保存されるため、アプリを削除したり移動したりしても残ります。 | 你的资料库和设置与应用分开保存，因此移除或移动应用后仍会保留。 | 你的資料庫和設定與應用程式分開儲存，因此移除或移動應用程式後仍會保留。 |
| Where your phone allows it, Android’s settings can move Jellyfesh to an SD card. | 端末が対応していれば、Android の設定で Jellyfesh を SD カードに移動できます。 | 如果你的手机支持，可以在 Android 设置中将 Jellyfesh 移到 SD 卡。 | 如果你的手機支援，可以在 Android 設定中將 Jellyfesh 移到 SD 卡。 |
| Jellyfesh Web runs in this browser: nothing is installed, and your library and settings are kept in this browser. | Jellyfesh Web はこのブラウザで動作します。インストールは不要で、ライブラリと設定はこのブラウザに保存されます。 | Jellyfesh Web 在此浏览器中运行：无需安装，你的资料库和设置保存在此浏览器中。 | Jellyfesh Web 在此瀏覽器中執行：無需安裝，你的資料庫和設定儲存在此瀏覽器中。 |
| What’s Free | 無料で使える機能 | 免费功能 | 免費功能 |
| Everything but Jellyfesh Pro: your library and sources, lyrics, Radio, downloads, the equalizer and every setting. | Jellyfesh Pro 以外のすべて：ライブラリとソース、歌詞、ラジオ、ダウンロード、イコライザ、すべての設定。 | 除 Jellyfesh Pro 外的一切：你的资料库和来源、歌词、电台、下载、均衡器以及所有设置。 | 除 Jellyfesh Pro 外的一切：你的資料庫和來源、歌詞、電台、下載、等化器以及所有設定。 |
| Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code… | コードで有効にできます：設定 › 拡張機能 › Jellyfesh Pro › コードを入力… | 可使用激活码解锁：设置 › 扩展 › Jellyfesh Pro › 输入激活码… | 可使用啟用碼解鎖：設定 › 延伸功能 › Jellyfesh Pro › 輸入啟用碼… |
| Buy it in Settings › Extensions › Jellyfesh Pro. | 「設定 › 拡張機能 › Jellyfesh Pro」で購入できます。 | 可在“设置 › 扩展 › Jellyfesh Pro”中购买。 | 可在「設定 › 延伸功能 › Jellyfesh Pro」中購買。 |
| App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code. | App Store 版と Google Play 版の Jellyfesh では、Pro はそれぞれのストアで販売され、コードは使えません。 | App Store 和 Google Play 版的 Jellyfesh 在各自的商店中出售 Pro，不接受激活码。 | App Store 和 Google Play 版的 Jellyfesh 在各自的商店中販售 Pro，不接受啟用碼。 |
| Privacy | プライバシー | 隐私 | 隱私 |
| No account, no analytics, no tracking: your library, settings and sign-ins stay on this device. | アカウントも、解析も、トラッキングもありません。ライブラリ、設定、サインイン情報はこのデバイスに保存されます。 | 无需账号，没有统计分析，也没有追踪：你的资料库、设置和登录信息都保存在此设备上。 | 無需帳號，沒有統計分析，也沒有追蹤：你的資料庫、設定和登入資訊都儲存在此裝置上。 |
| A Pro code is checked against a public list on GitHub. The check sends no code and nothing that identifies you; without a code, nothing is downloaded. If the code signs devices in, Jellyfesh asks you first. | Pro のコードは GitHub 上の公開一覧と照合されます。確認ではコードも、あなたを識別する情報も送信しません。コードがなければ、何もダウンロードされません。コードがデバイスでのサインインを必要とする場合は、先に確認します。 | Pro 激活码会与 GitHub 上的公开列表核对。检查时不会发送激活码，也不会发送任何能识别你的信息；没有激活码时，不会下载任何内容。如果激活码需要在设备上登录，Jellyfesh 会先询问你。 | Pro 啟用碼會與 GitHub 上的公開清單核對。檢查時不會傳送啟用碼，也不會傳送任何能識別你的資訊；沒有啟用碼時，不會下載任何內容。如果啟用碼需要在裝置上登入，Jellyfesh 會先詢問你。 |
| If you enter a Jellyfesh Pro code, this device signs in with the Jellyfesh Pro server, which keeps its details and your IP address to enforce the code’s device limit. Without a code, nothing is downloaded. | Jellyfesh Pro のコードを入力すると、このデバイスは Jellyfesh Pro サーバーにサインインし、サーバーはコードのデバイス上限を守るため、デバイスの情報と IP アドレスを保存します。コードがなければ、何もダウンロードされません。 | 如果你输入 Jellyfesh Pro 激活码，此设备会登录 Jellyfesh Pro 服务器，服务器会保存设备信息和你的 IP 地址，以执行激活码的设备上限。没有激活码时，不会下载任何内容。 | 如果你輸入 Jellyfesh Pro 啟用碼，此裝置會登入 Jellyfesh Pro 伺服器，伺服器會儲存裝置資訊和你的 IP 位址，以執行啟用碼的裝置上限。沒有啟用碼時，不會下載任何內容。 |
| Licence Agreement | 使用許諾契約 | 许可协议 | 授權合約 |
| Privacy Policy | プライバシーポリシー | 隐私政策 | 隱私權政策 |
| Terms of Sale | 販売条件 | 销售条款 | 銷售條款 |
| Continue | 続ける | 继续 | 繼續 |

### Jellyfesh Pro server, expiry and device limits (v0.1.1, ADR-0043)

`{date}` is the platform's medium date in the person's language; `{count}` is a number. The two
lines that say what is sent show in Settings › Extensions › Jellyfesh Pro: the first in builds with
a Pro server, the second in builds without one. The first-launch welcome's sentence for builds with
a Pro server is under "Welcome Guide" above.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Pro is on · code …-{suffix} · signed in on this device · checked today | Pro はオン · コード …-{suffix} · このデバイスでサインイン中 · 今日確認済み | Pro 已开启 · 激活码 …-{suffix} · 已在此设备上登录 · 今天已检查 | Pro 已開啟 · 啟用碼 …-{suffix} · 已在此裝置上登入 · 今天已檢查 |
| Pro is on · code …-{suffix} · signed in on this device · checked {date} | Pro はオン · コード …-{suffix} · このデバイスでサインイン中 · {date} に確認済み | Pro 已开启 · 激活码 …-{suffix} · 已在此设备上登录 · {date} 已检查 | Pro 已開啟 · 啟用碼 …-{suffix} · 已在此裝置上登入 · {date} 已檢查 |
| This code works until {date}. | このコードは {date} まで使えます。 | 此激活码可使用至 {date}。 | 此啟用碼可使用至 {date}。 |
| This code expired on {date}, so Pro is off. | このコードは {date} に期限が切れたため、Pro はオフです。 | 此激活码已于 {date} 过期，因此 Pro 已关闭。 | 此啟用碼已於 {date} 過期，因此 Pro 已關閉。 |
| This device was signed out of this code, so Pro is off. Enter the code again to sign it back in. | このデバイスはこのコードからサインアウトされたため、Pro はオフです。もう一度サインインするには、コードを入力し直してください。 | 此设备已从此激活码退出登录，因此 Pro 已关闭。再次输入激活码即可重新登录。 | 此裝置已從此啟用碼登出，因此 Pro 已關閉。再次輸入啟用碼即可重新登入。 |
| This code has reached its device limit ({count}). Remove it from one of its devices, or ask the seller to sign one out. | このコードはデバイスの上限（{count}）に達しています。いずれかのデバイスからコードを削除するか、販売者にデバイスのサインアウトを依頼してください。 | 此激活码已达到设备上限（{count}）。请在其中一台设备上移除它，或请卖家将一台设备退出登录。 | 此啟用碼已達裝置上限（{count}）。請在其中一台裝置上移除它，或請賣家將一台裝置登出。 |
| This code has expired. | このコードは期限切れです。 | 此激活码已过期。 | 此啟用碼已過期。 |
| Entering a code signs this device in with the Jellyfesh Pro server: Jellyfesh sends it a fingerprint of the code (never the code), a random ID for this installation, the device’s system and model, and the Jellyfesh version, and the server sees your IP address and approximate location. Checks at launch ask it again. Remove Code signs this device out. | コードを入力すると、このデバイスは Jellyfesh Pro サーバーにサインインします。Jellyfesh はサーバーに、コードの指紋（コードそのものは送りません）、このインストールのランダムな ID、デバイスのシステムとモデル、Jellyfesh のバージョンを送信し、サーバーには IP アドレスとおおよその場所がわかります。起動時の確認でも再度問い合わせます。「コードを削除」でこのデバイスはサインアウトします。 | 输入激活码后，此设备会登录 Jellyfesh Pro 服务器：Jellyfesh 会向它发送激活码的指纹（绝不发送激活码本身）、此次安装的随机 ID、设备的系统和型号以及 Jellyfesh 版本，服务器也会看到你的 IP 地址和大致位置。启动时的检查会再次询问服务器。“移除激活码”会让此设备退出登录。 | 輸入啟用碼後，此裝置會登入 Jellyfesh Pro 伺服器：Jellyfesh 會向它傳送啟用碼的指紋（絕不傳送啟用碼本身）、這次安裝的隨機 ID、裝置的系統和型號以及 Jellyfesh 版本，伺服器也會看到你的 IP 位址和大概位置。啟動時的檢查會再次詢問伺服器。「移除啟用碼」會讓此裝置登出。 |
| Jellyfesh checks a code by downloading the public list of valid codes; it sends nothing about you or the code. If the code signs devices in, Jellyfesh asks you first. | Jellyfesh は、有効なコードの公開一覧をダウンロードしてコードを確認します。あなたやコードに関する情報は何も送信しません。コードがデバイスでのサインインを必要とする場合は、先に確認します。 | Jellyfesh 通过下载公开的有效激活码列表来检查激活码，不会发送任何关于你或激活码的信息。如果激活码需要在设备上登录，Jellyfesh 会先询问你。 | Jellyfesh 透過下載公開的有效啟用碼清單來檢查啟用碼，不會傳送任何關於你或啟用碼的資訊。如果啟用碼需要在裝置上登入，Jellyfesh 會先詢問你。 |

### Sign In This Device (v0.1.2, ADR-0054)

The dialog, the button and the status lines have their words in four languages in
[`sign-in-this-device.md`](sign-in-this-device.md), "The words". Sign In This Device is
このデバイスでサインイン / 在此设备上登录 / 在此裝置上登入. The two notes on what a code sends,
above under Welcome Guide and Jellyfesh Pro server, have one more sentence since
v0.1.2.

### Busy sources (v0.1.2, ADR-0053)

In the notice that says "Loading Songs…" ([`busy-sources.md`](busy-sources.md)).
Busy, of a service, is 混み合っています / 繁忙 / 忙碌. The name of a notice's close button on
Windows, Dismiss, is 閉じる / 关闭 / 關閉.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| {service} is busy. The rest will load by itself. | {service} が混み合っています。続きは自動で読み込みます。 | {service} 当前繁忙，Jellyfesh 会自动继续加载。 | {service} 目前忙碌，Jellyfesh 會自動繼續載入。 |
| {service} can’t be reached. The rest will load by itself. | {service} に接続できません。続きは自動で読み込みます。 | 无法连接到 {service}，Jellyfesh 会自动继续加载。 | 無法連線到 {service}，Jellyfesh 會自動繼續載入。 |
| {loaded} of {total} songs are in the queue. | {total} 曲中 {loaded} 曲がキューにあります。 | {total} 首歌曲中的 {loaded} 首已加入播放队列。 | {total} 首歌曲中的 {loaded} 首已加入播放佇列。 |
| {loaded} songs are in the queue. (1: “{loaded} song is in the queue.”) | {loaded} 曲がキューにあります。 | {loaded} 首歌曲已加入播放队列。 | {loaded} 首歌曲已加入播放佇列。 |
| The rest will load when the next song starts. | 残りは、次の曲が始まるときに読み込みます。 | 下一首开始播放时会加载其余歌曲。 | 下一首開始播放時會載入其餘歌曲。 |
| Load the Rest | 残りを読み込む | 加载其余歌曲 | 載入其餘歌曲 |
| {service} is busy. Try again in a minute. | {service} が混み合っています。1 分後にもう一度お試しください。 | {service} 当前繁忙，请过一分钟再试。 | {service} 目前忙碌，請過一分鐘再試。 |

### New in v0.2.0

Animations and the language (ADR-0055, ADR-0056), the lyrics' menu (ADR-0059), accounts (ADR-0057) and the sentences
of the Welcome Guide that changed with them. `{name}` is the account's, `{date}` the platform's medium date, `{time}` a
relative time ("3 minutes ago"), `{count}` and `{limit}` numbers. The words of the Proxy setting are in [`proxy.md`](proxy.md),
those of the on-device models in [`models.md`](models.md).

#### Animations

| English | 日本語 | 简体中文 | 繁體中文 | Where |
|---|---|---|---|---|
| Animations | アニメーション | 动画 | 動畫 | Settings › Appearance: the group and its choice |
| Lively | 軽快 | 活泼 | 活潑 | as Fluid Motion's |
| Calm | 穏やか | 平静 | 平靜 | as Fluid Motion's |
| Off | オフ | 关 | 關閉 | there already |
| Lively is springy, Calm is soft and short, and Off changes everything at once. | 「軽快」は弾むように、「穏やか」は短くやわらかく動きます。「オフ」ではすべてがすぐに切り替わります。 | “活泼”富有弹性，“平静”轻柔短促，“关”则立即切换。 | 「活潑」富有彈性，「平靜」輕柔短促，「關閉」則立即切換。 | under the choice |
| Your system asks for less movement, so Jellyfesh only fades. | システムで動きを減らす設定になっているため、Jellyfesh はフェードだけを使います。 | 系统已设为减少动态效果，因此 Jellyfesh 只使用淡入淡出。 | 系統已設為減少動態效果，因此 Jellyfesh 只使用淡入淡出。 | in its place while that is so (not with Off) |
| Reduce Motion and Transparency is on, so Jellyfesh only fades. | 「動きと透明度を減らす」がオンのため、Jellyfesh はフェードだけを使います。 | “减少动态效果和透明度”已打开，因此 Jellyfesh 只使用淡入淡出。 | 「減少動態效果和透明度」已開啟，因此 Jellyfesh 只使用淡入淡出。 | the same for the setting |

#### Language

| English | 日本語 | 简体中文 | 繁體中文 | Where |
|---|---|---|---|---|
| Language | 言語 | 语言 | 語言 | there already |
| The language Jellyfesh is shown in. | Jellyfesh の表示言語。 | Jellyfesh 显示所用的语言。 | Jellyfesh 顯示所用的語言。 | Jellyfesh Web keeps its own sentence |
| Jellyfesh changes its language when it starts again. | 言語は、Jellyfesh を次に起動したときに変わります。 | 重新启动 Jellyfesh 后，语言才会更改。 | 重新啟動 Jellyfesh 後，語言才會變更。 | only where it cannot change at once |
| Restart Now | 今すぐ再起動 | 立即重新启动 | 立即重新啟動 |  |

#### Lyrics

| English | 日本語 | 简体中文 | 繁體中文 | Where |
|---|---|---|---|---|
| Lyrics Look | 歌詞の見た目 | 歌词外观 | 歌詞外觀 | the button “Aa” in Now Playing and its menu |
| Lyrics Size | 歌詞のサイズ | 歌词大小 | 歌詞大小 | there already; now a slider |
| Font | フォント | 字体 | 字體 |  |
| Same as the App | アプリと同じ | 与应用相同 | 與應用程式相同 | the font's first choice |
| Weight | 太さ | 粗细 | 粗細 | Customize had it; Pro |
| Colour | カラー | 颜色 | 顏色 | of the words already sung; Pro |
| Custom Colour… | カスタムカラー… | 自定颜色… | 自訂顏色… |  |
| Word by Word | 一語ずつ | 逐字 | 逐字 |  |
| Words light as they are sung, when the lyrics have their times. | 歌詞に言葉ごとの時間があれば、歌われる言葉から順に光ります。 | 歌词带有逐字时间时，唱到的字词会逐个亮起。 | 歌詞帶有逐字時間時，唱到的字詞會逐個亮起。 |  |
| Words Rise | 言葉が浮き上がる | 字词上浮 | 字詞上浮 |  |
| Long Notes Grow | 長い音で大きくなる | 长音放大 | 長音放大 |  |
| Estimate the Words | 言葉のタイミングを推定 | 估算逐字时间 | 估算逐字時間 |  |
| For lyrics with times for lines only. The words may not match the singing. | 行ごとの時間しかない歌詞に使います。歌声とずれることがあります。 | 用于只有逐行时间的歌词。字词可能与演唱不完全对应。 | 用於只有逐行時間的歌詞。字詞可能與演唱不完全對應。 |  |
| This song’s lyrics have times for lines only. | この曲の歌詞には、行ごとの時間しかありません。 | 这首歌的歌词只有逐行时间。 | 這首歌的歌詞只有逐行時間。 | in the menu, while that is so and Estimate the Words is off |
| Reset to Defaults | デフォルトに戻す | 恢复默认设置 | 回復預設值 | there already in the apps |

#### Accounts

| English | 日本語 | 简体中文 | 繁體中文 | Where |
|---|---|---|---|---|
| Sign In… | サインイン… | 登录… | 登入… |  |
| Signed in as {name} · Pro is on · checked today | {name} としてサインイン中 · Pro はオン · 今日確認済み | 已登录为 {name} · Pro 已开启 · 今天已检查 | 已登入為 {name} · Pro 已開啟 · 今天已檢查 |  |
| Signed in as {name} · Pro is on · checked {date} | {name} としてサインイン中 · Pro はオン · {date} に確認済み | 已登录为 {name} · Pro 已开启 · {date} 已检查 | 已登入為 {name} · Pro 已開啟 · {date} 已檢查 |  |
| Signed in as {name}. This account has no Pro yet. | {name} としてサインイン中です。このアカウントには、まだ Pro がありません。 | 已登录为 {name}。此账号还没有 Pro。 | 已登入為 {name}。此帳號還沒有 Pro。 |  |
| Signed in as {name}. Pro of this account ended on {date}. | {name} としてサインイン中です。このアカウントの Pro は {date} に終了しました。 | 已登录为 {name}。此账号的 Pro 已于 {date} 结束。 | 已登入為 {name}。此帳號的 Pro 已於 {date} 結束。 |  |
| Pro of this account works until {date}. | このアカウントの Pro は {date} まで使えます。 | 此账号的 Pro 可使用至 {date}。 | 此帳號的 Pro 可使用至 {date}。 | under the line |
| Checking your account… | アカウントを確認しています… | 正在检查你的账号… | 正在檢查你的帳號… |  |
| Couldn’t check your account; Pro stays on until {date}. | アカウントを確認できませんでした。Pro は {date} までオンのままです。 | 无法检查你的账号；Pro 将保持开启至 {date}。 | 無法檢查你的帳號；Pro 將保持開啟至 {date}。 |  |
| Pro is paused: connect to the internet so Jellyfesh can check your account. | Pro は一時停止中です。Jellyfesh がアカウントを確認できるよう、インターネットに接続してください。 | Pro 已暂停：请连接互联网，以便 Jellyfesh 检查你的账号。 | Pro 已暫停：請連上網際網路，以便 Jellyfesh 檢查你的帳號。 |  |
| Pro is paused: the Jellyfesh Pro server didn’t answer. Try again later. | Pro は一時停止中です。Jellyfesh Pro サーバーが応答しませんでした。後でもう一度お試しください。 | Pro 已暂停：Jellyfesh Pro 服务器没有响应。请稍后再试。 | Pro 已暫停：Jellyfesh Pro 伺服器沒有回應。請稍後再試。 |  |
| Pro is paused: the server’s answer couldn’t be verified. Update Jellyfesh, then try again. | Pro は一時停止中です。サーバーの応答を検証できませんでした。Jellyfesh をアップデートしてから、もう一度お試しください。 | Pro 已暂停：无法验证服务器的响应。请更新 Jellyfesh，然后再试一次。 | Pro 已暫停：無法驗證伺服器的回應。請更新 Jellyfesh，然後再試一次。 |  |
| This device was signed out of {name}, so Pro is off. Sign in again to use it here. | このデバイスは {name} からサインアウトされたため、Pro はオフです。ここで使うには、もう一度サインインしてください。 | 此设备已从 {name} 退出登录，因此 Pro 已关闭。请重新登录以在此使用。 | 此裝置已從 {name} 登出，因此 Pro 已關閉。請重新登入以在此使用。 |  |
| Your password was made for you. Choose your own. | このパスワードは用意されたものです。自分のパスワードに変えてください。 | 你的密码是别人为你创建的。请改成自己的密码。 | 你的密碼是別人為你建立的。請改成自己的密碼。 | while the password is temporary, with Change Password… |
| Your Account… | アカウント… | 你的账号… | 你的帳號… | opens the sheet Your Account |
| Sign Out… | サインアウト… | 退出登录… | 登出… |  |
| Sign Out of “{name}”? | 「{name}」からサインアウトしますか？ | 要从“{name}”退出登录吗？ | 要從「{name}」登出嗎？ |  |
| Pro features stop on this device until you sign in again. Your music stays. | もう一度サインインするまで、このデバイスでは Pro の機能が使えなくなります。音楽はそのまま残ります。 | 在你重新登录之前，Pro 功能在此设备上将停止。你的音乐会保留。 | 在你重新登入之前，Pro 功能在此裝置上將停止。你的音樂會保留。 |  |
| Sign In to Jellyfesh Pro | Jellyfesh Pro にサインイン | 登录 Jellyfesh Pro | 登入 Jellyfesh Pro | title of the sheet |
| Sign in with the account you were given, or make one of your own. | 受け取ったアカウントでサインインするか、自分のアカウントを作成します。 | 用你拿到的账号登录，或创建自己的账号。 | 用你拿到的帳號登入，或建立自己的帳號。 |  |
| Account Name | アカウント名 | 账号名 | 帳號名稱 |  |
| Password | パスワード | 密码 | 密碼 |  |
| Show Password | パスワードを表示 | 显示密码 | 顯示密碼 |  |
| Hide Password | パスワードを隠す | 隐藏密码 | 隱藏密碼 |  |
| Make an Account… | アカウントを作成… | 创建账号… | 建立帳號… | button in the Sign In sheet |
| Make an Account | アカウントを作成 | 创建账号 | 建立帳號 | title of its sheet, and its button |
| Making the Account… | アカウントを作成しています… | 正在创建账号… | 正在建立帳號… |  |
| Enter Code Instead… | 代わりにコードを入力… | 改为输入激活码… | 改為輸入啟用碼… |  |
| 3 to 64 letters, numbers and . _ - @ +, without spaces. | 3〜64 文字。文字、数字、. _ - @ + が使えます。スペースは使えません。 | 3 至 64 个字母、文字、数字或 . _ - @ +，不含空格。 | 3 至 64 個字母、文字、數字或 . _ - @ +，不含空格。 | under Account Name when making one |
| At least 8 characters. | 8 文字以上。 | 至少 8 个字符。 | 至少 8 個字元。 | under Password when making one or changing it |
| Your Jellyfesh Pro code belongs to the account from then on. Its devices go on as before. | Jellyfesh Pro のコードは、以後このアカウントのものになります。コードを使っているデバイスは、そのまま使えます。 | 你的 Jellyfesh Pro 激活码此后归此账号所有。已在使用它的设备照常使用。 | 你的 Jellyfesh Pro 啟用碼此後歸此帳號所有。已在使用它的裝置照常使用。 | when a code is joined |
| Code (Optional) | コード（省略可） | 激活码（可选） | 啟用碼（選填） | when anyone may make an account |
| Without a code, Pro turns on when the seller gives it to your account. | コードがない場合、Pro は販売者がアカウントに付けたときにオンになります。 | 没有激活码时，Pro 会在卖家为你的账号开通后开启。 | 沒有啟用碼時，Pro 會在賣家為你的帳號開通後開啟。 |  |
| Signing in tells the Jellyfesh Pro server this device’s system and model and the Jellyfesh version. The server sees the IP address and the place it suggests, and keeps them with the times of the first sign-in and the last check. Your password stays on this device: only a key made from it is sent. Nothing about your music is sent. | サインインすると、このデバイスのシステムとモデル、Jellyfesh のバージョンが Jellyfesh Pro サーバーに送られます。サーバーは IP アドレスとそこから推定される場所を受け取り、最初のサインインと最後の確認の日時とともに保存します。パスワードはこのデバイスから出ません。送られるのは、パスワードから作った鍵だけです。音楽に関する情報は送られません。 | 登录时，Jellyfesh Pro 服务器会收到此设备的系统和型号以及 Jellyfesh 版本。服务器能看到 IP 地址及其对应的大致位置，并连同首次登录和最后一次检查的时间一起保存。你的密码不会离开此设备：只会发送由它生成的密钥。不会发送任何关于你的音乐的信息。 | 登入時，Jellyfesh Pro 伺服器會收到此裝置的系統和型號以及 Jellyfesh 版本。伺服器能看到 IP 位址及其對應的大概位置，並連同首次登入和最後一次檢查的時間一起儲存。你的密碼不會離開此裝置：只會傳送由它產生的金鑰。不會傳送任何關於你的音樂的資訊。 | the note in both sheets |
| This account is signed in on as many devices as it allows ({count}). Choose one to sign out: | このアカウントは、上限の {count} 台のデバイスでサインインしています。サインアウトするデバイスを選んでください： | 此账号登录的设备已达上限（{count} 台）。请选择要退出登录的设备： | 此帳號登入的裝置已達上限（{count} 台）。請選擇要登出的裝置： |  |
| Sign Out and Sign In Here | サインアウトしてここでサインイン | 退出该设备并在此登录 | 登出該裝置並在此登入 | each device's button then |
| Your Account | アカウント | 你的账号 | 你的帳號 | title |
| Devices ({count} of {limit}) | デバイス（{limit} 台中 {count} 台） | 设备（{count}/{limit}） | 裝置（{count}/{limit}） | without a limit: Devices |
| This Device | このデバイス | 此设备 | 此裝置 |  |
| Jellyfesh {version} · last used {time} | Jellyfesh {version} · 最後の使用：{time} | Jellyfesh {version} · 上次使用：{time} | Jellyfesh {version} · 上次使用：{time} | under a device's model and system |
| Sign Out All Others | ほかのデバイスをすべてサインアウト | 将其他设备全部退出登录 | 將其他裝置全部登出 |  |
| Change Password… | パスワードを変更… | 更改密码… | 更改密碼… |  |
| Change Password | パスワードを変更 | 更改密码 | 更改密碼 |  |
| Current Password | 現在のパスワード | 当前密码 | 目前的密碼 |  |
| New Password | 新しいパスワード | 新密码 | 新密碼 |  |
| Your password is changed. | パスワードを変更しました。 | 密码已更改。 | 密碼已更改。 |  |
| Add a Code… | コードを追加… | 添加激活码… | 加入啟用碼… | while the account has no Pro |
| Delete Account… | アカウントを削除… | 删除账号… | 刪除帳號… |  |
| Delete the Account “{name}”? | アカウント「{name}」を削除しますか？ | 要删除账号“{name}”吗？ | 要刪除帳號「{name}」嗎？ |  |
| Its name, devices and history are deleted from the Jellyfesh Pro server, and its Pro ends. This can’t be undone. | アカウント名、デバイス、履歴が Jellyfesh Pro サーバーから削除され、Pro も終了します。この操作は取り消せません。 | 它的名称、设备和历史记录会从 Jellyfesh Pro 服务器上删除，Pro 也随之结束。此操作无法撤销。 | 它的名稱、裝置和歷史記錄會從 Jellyfesh Pro 伺服器上刪除，Pro 也隨之結束。此操作無法還原。 | with the field Password |
| Delete Account | アカウントを削除 | 删除账号 | 刪除帳號 |  |
| This name can’t be used. Use 3 to 64 letters, numbers and . _ - @ +, without spaces. | この名前は使えません。文字、数字、. _ - @ + を使い、スペースなしで 3〜64 文字にしてください。 | 不能使用这个名称。请使用 3 至 64 个字母、文字、数字或 . _ - @ +，不含空格。 | 不能使用這個名稱。請使用 3 至 64 個字母、文字、數字或 . _ - @ +，不含空格。 | Name |
| Use at least 8 characters for the password. | パスワードは 8 文字以上にしてください。 | 密码至少需要 8 个字符。 | 密碼至少需要 8 個字元。 | Password |
| That name or password isn’t right. | アカウント名またはパスワードが正しくありません。 | 账号名或密码不正确。 | 帳號名稱或密碼不正確。 | Wrong |
| This name is taken. Choose another, or sign in if it is yours. | この名前はすでに使われています。別の名前を選ぶか、自分のものならサインインしてください。 | 这个名称已被使用。请换一个，如果是你的账号，请直接登录。 | 這個名稱已被使用。請換一個，如果是你的帳號，請直接登入。 | Taken |
| New accounts are made by the seller. Ask them for one. | 新しいアカウントは販売者が作成します。販売者にお問い合わせください。 | 新账号由卖家创建。请向卖家索取。 | 新帳號由賣家建立。請向賣家索取。 | Closed |
| To make an account, enter your Jellyfesh Pro code. | アカウントを作成するには、Jellyfesh Pro のコードを入力してください。 | 要创建账号，请输入你的 Jellyfesh Pro 激活码。 | 要建立帳號，請輸入你的 Jellyfesh Pro 啟用碼。 | CodeNeeded |
| This code can’t be used for an account. Check it, or ask the seller. | このコードはアカウントに使えません。コードを確認するか、販売者にお問い合わせください。 | 此激活码不能用于账号。请检查激活码，或询问卖家。 | 此啟用碼不能用於帳號。請檢查啟用碼，或詢問賣家。 | CodeInvalid |
| This code belongs to another account. Sign in to that one. | このコードは別のアカウントのものです。そのアカウントでサインインしてください。 | 此激活码属于另一个账号。请登录那个账号。 | 此啟用碼屬於另一個帳號。請登入那個帳號。 | CodeTaken |
| This account can’t sign in now. Ask the seller. | このアカウントは現在サインインできません。販売者にお問い合わせください。 | 此账号现在无法登录。请询问卖家。 | 此帳號現在無法登入。請詢問賣家。 | Blocked |
| Too many tries. Try again in {count} minutes. | 試行回数が多すぎます。{count} 分後にもう一度お試しください。 | 尝试次数过多。请在 {count} 分钟后再试。 | 嘗試次數過多。請在 {count} 分鐘後再試。 | TooManyTries; 1: in a minute, in the languages that need it |
| No new accounts can be made right now. Try again later, or enter a code. | 現在、新しいアカウントを作成できません。後でもう一度試すか、コードを入力してください。 | 目前无法创建新账号。请稍后再试，或输入激活码。 | 目前無法建立新帳號。請稍後再試，或輸入啟用碼。 | Full |
| Accounts aren’t set up yet. Enter a code instead. | アカウントはまだ用意されていません。代わりにコードを入力してください。 | 账号功能尚未设置。请改为输入激活码。 | 帳號功能尚未設定。請改為輸入啟用碼。 | NoServer |
| Couldn’t sign in: connect to the internet and try again. | サインインできませんでした。インターネットに接続して、もう一度お試しください。 | 无法登录：请连接互联网后再试。 | 無法登入：請連上網際網路後再試。 | Offline |
| Couldn’t sign in: the Jellyfesh Pro server didn’t answer. Try again later. | サインインできませんでした。Jellyfesh Pro サーバーが応答しませんでした。後でもう一度お試しください。 | 无法登录：Jellyfesh Pro 服务器没有响应。请稍后再试。 | 無法登入：Jellyfesh Pro 伺服器沒有回應。請稍後再試。 | Unavailable |
| Couldn’t sign in: the server’s answer couldn’t be verified. Update Jellyfesh, then try again. | サインインできませんでした。サーバーの応答を検証できませんでした。Jellyfesh をアップデートしてから、もう一度お試しください。 | 无法登录：无法验证服务器的响应。请更新 Jellyfesh，然后再试一次。 | 無法登入：無法驗證伺服器的回應。請更新 Jellyfesh，然後再試一次。 | Invalid |

#### Welcome Guide

| English | 日本語 | 简体中文 | 繁體中文 | Where |
|---|---|---|---|---|
| Unlock it with an account or a code: Settings › Extensions › Jellyfesh Pro. | アカウントまたはコードで有効にできます：設定 › 拡張機能 › Jellyfesh Pro。 | 可使用账号或激活码解锁：设置 › 扩展 › Jellyfesh Pro。 | 可使用帳號或啟用碼解鎖：設定 › 延伸功能 › Jellyfesh Pro。 | replaces the sentence about a code |
| No account needed, no analytics, no tracking: your library, settings and sign-ins stay on this device. | アカウントは不要で、解析もトラッキングもありません。ライブラリ、設定、サインイン情報はこのデバイスに保存されます。 | 不需要账号，没有统计分析，也没有追踪：你的资料库、设置和登录信息都保存在此设备上。 | 不需要帳號，沒有統計分析，也沒有追蹤：你的資料庫、設定和登入資訊都儲存在此裝置上。 | replaces “No account, …” |
| If you sign in to Jellyfesh Pro or enter a code, the Jellyfesh Pro server keeps this device’s details and your IP address to enforce the device limit. Without either, nothing is sent to it. | Jellyfesh Pro にサインインするかコードを入力すると、デバイスの上限を守るため、Jellyfesh Pro サーバーがこのデバイスの情報と IP アドレスを保存します。どちらもしなければ、何も送信されません。 | 如果你登录 Jellyfesh Pro 或输入激活码，Jellyfesh Pro 服务器会保存此设备的信息和你的 IP 地址，以执行设备上限。若都不使用，则不会向它发送任何内容。 | 如果你登入 Jellyfesh Pro 或輸入啟用碼，Jellyfesh Pro 伺服器會儲存此裝置的資訊和你的 IP 位址，以執行裝置上限。若都不使用，則不會向它傳送任何內容。 | where the build knows a Pro server (`signs_in`) |
