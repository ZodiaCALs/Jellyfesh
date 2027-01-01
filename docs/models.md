# On-Device Models in the apps (v0.2.0)

For whoever works on one of the apps: the list of the models AI Lyrics and AI
Sorting run on the device, which is also where one is chosen. What the core says,
what a row shows, what the app sends, the words in four languages. Where the models
come from and how they were measured: [`core/jf-speech/README.md`](../core/jf-speech/README.md)
and [ADR-0030](adr/0030-ai-sorting.md) §5.

The model is a setting of each plugin (**Model**), but no settings form shows it: the
core leaves it out of `settings_schema_json` and `localized_settings_schema`, and
settings sent without it keep the model chosen. The list **is** the choice. Everything
it needs is worked out in the core: what this computer or phone can run, which model
suits it, which one is used, and what happens while another downloads.

## What the core says

`AiLyricsSnapshot.models` (speech models) and `AiSortingSnapshot.models` (text models):
rows of the same shape, in the order to list them, the quickest first and the most
exact last. Show each row that is there and no other: a phone is not sent what it cannot
run. An empty list (a build without on-device recognition) has no heading either.

| Field | |
|---|---|
| `id`, `name`, `bytes` | as before. The name is the same in every language |
| `state` | `NotDownloaded`, `Downloading { fraction }`, `Ready`, `Failed { message }`, as before |
| `kept_bytes` | with `NotDownloaded` or `Failed`: what an interrupted download left. Download goes on from there, Delete… removes it. Else 0 |
| `note` | what it is good at: the line under its name, by the table below |
| `memory_bytes` | the memory it takes while it works, at its most |
| `languages` | how many languages it understands |
| `language` | the one language it understands (a BCP 47 tag), when it is one alone |
| `recommended` | the one that suits this device. None is, when the list has one model |
| `in_use` | the round mark. One row has it, whether it is downloaded or not: lyrics are made, or songs sorted, with that model, and it is the one `need` asks to download. No row has it when a plugin of someone else's chooses its model itself: show no marks then |
| `next` | chosen, and used as soon as its download is done. Until then the one `in_use` works on |

## What a row shows

```
(•)  Small Compact · 190 MB                         Recommended for this device
     More exact than Base, and light enough for a phone.
     99 languages · needs 650 MB of memory                            [Download]
```

1. The round mark (a radio button of the platform), full for `in_use`.
2. `name` and its size, as today.
3. The line for `note`.
4. In small type: `{count} languages · needs {memory} of memory`, or with `language`
   `{language} only · needs {memory} of memory`, the language named by the platform as AI
   Sorting's groups are. The size format is the one file sizes have.
5. **Recommended for this device** as a quiet label.
6. On the right, by `state`, the words as today: **Download**; "Downloading… 35%" and
   **Cancel**; "Ready" and **Delete…**; the message and **Download**. The core says the message
   in the language the app told it (`set_language`). With `kept_bytes`,
   "Stopped at 40%" (`kept_bytes` of `bytes`), **Download** and **Delete…**. With `next`,
   "Used when it is ready" beside it.

The heading stays **On-Device Models**, with one line under it: for AI Lyrics "Larger models
recognise singing better and take longer.", for AI Sorting "The text model reads titles and
lyrics, for Mood and for guessed styles."

The rows are one group of radio buttons for the keyboard and for screen readers: the arrows
move, and a row is read as its name, its line and its state.

## What the app sends

| The person | The app |
|---|---|
| chooses a row that is `Ready` or `Downloading` | `ChooseSpeechModel { id }` or `ChooseTextModel { id }` |
| chooses one that is `NotDownloaded` or `Failed` | asks first (below), then sends the same. The core downloads it and uses it once it is ready |
| presses Download | `DownloadSpeechModel { id }` or `DownloadTextModel { id }`, as today. It does not change the mark, unless the model in use is not there |
| presses Cancel | `CancelSpeechModelDownload`, `CancelTextModelDownload`. It also takes the choice back |
| presses Delete… | asks as today, then `DeleteSpeechModel`, `DeleteTextModel`. When it was the one in use and another is there, the core goes on with the nearest |

The question before a download: **Download the {model} Model?**, "{size}. {current} is used
until it is ready." where the row `in_use` is `Ready`, else "{size}, downloaded once."; Cancel,
**Download**.

Nothing else changes: `need` and its prompts in the lyrics and in the Sort sheet are as they
were, and name the model in use.

**Swift**
```swift
ai.models.map { ($0.name, $0.progress, $0.facts.inUse, $0.facts.strength) }
send(.chooseSpeechModel(id: model.id))      // AI Sorting: .chooseTextModel(id:)
```
**Kotlin**
```kotlin
ai.models.forEach { row(it.name, it.state, it.facts.inUse, it.facts.note) }
graph.send(Command.ChooseSpeechModel(model.id))    // Command.ChooseTextModel
```
**C#**
```csharp
foreach (var m in ai.Models) Row(m.Name, m.State, m.Facts.InUse, m.Facts.Note);
s.Send(new CoreCommand.ChooseSpeechModel(model.Id));    // CoreCommand.ChooseTextModel
```
**Rust (Linux)**
```rust
for m in &ai.models { row(&m.name, &m.state, m.in_use, m.note); }
app().send(Command::ChooseSpeechModel { id });    // Command::ChooseTextModel
```
**Jellyfesh Web** runs no model: there is no list, the page never gets the setting, and AI
Sorting says what it says today.

In the apps' own models of the core the new fields are together in `facts` (`ModelFacts`:
`keptBytes`, `note` (in Swift `strength`, a `ModelStrength`), `memoryBytes`, `languages`,
`language`, `recommended`, `inUse`, `next`), the same type for both kinds of model, so that one
view draws both lists.

## The words

New; the others are there already. `{…}` in each platform's syntax. Names of models are not
translated.

| English | ja | zh-Hans | zh-Hant |
|---|---|---|---|
| Larger models recognise singing better and take longer. | 大きいモデルほど歌声を正確に認識しますが、時間がかかります。 | 模型越大，识别歌声越准确，耗时也越长。 | 模型越大，辨識歌聲越準確，所需時間也越長。 |
| The text model reads titles and lyrics, for Mood and for guessed styles. | テキストモデルは、ムードとスタイルの推測のためにタイトルと歌詞を読み取ります。 | 文本模型读取标题和歌词，用于情绪分组和推测风格。 | 文字模型讀取標題和歌詞，用於情緒分組和推測風格。 |
| Recommended for this device | このデバイスにおすすめ | 推荐用于此设备 | 推薦用於此裝置 |
| {count} languages · needs {memory} of memory | {count} 言語 · メモリ {memory} が必要 | {count} 种语言 · 需要 {memory} 内存 | {count} 種語言 · 需要 {memory} 記憶體 |
| {language} only · needs {memory} of memory | {language}のみ · メモリ {memory} が必要 | 仅{language} · 需要 {memory} 内存 | 僅{language} · 需要 {memory} 記憶體 |
| Stopped at {percent}% | {percent}% で停止中 | 已停在 {percent}% | 已停在 {percent}% |
| Used when it is ready | 準備ができたら使用します | 就绪后使用 | 就緒後使用 |
| Download the {model} Model? | {model} モデルをダウンロードしますか？ | 要下载 {model} 模型吗？ | 要下載 {model} 模型嗎？ |
| {size}. {current} is used until it is ready. | {size}。準備ができるまでは {current} を使います。 | {size}。在它就绪之前使用 {current}。 | {size}。在它就緒之前使用 {current}。 |
| {size}, downloaded once. | {size}。ダウンロードは一度だけです。 | {size}，只需下载一次。 | {size}，只需下載一次。 |

`note` (`ModelNote`):

| `note` | Model | English | ja | zh-Hans | zh-Hant |
|---|---|---|---|---|---|
| `Quickest` | Tiny | The quickest. It misses many words. | 最も速いモデルです。聞き逃す言葉が多くなります。 | 速度最快，但会漏掉很多词。 | 速度最快，但會漏掉很多詞。 |
| `Quick` | Base | Quick, for a phone or an older computer. | 速いので、スマートフォンや古いパソコンに向いています。 | 速度快，适合手机或较旧的电脑。 | 速度快，適合手機或較舊的電腦。 |
| `QuickEnglish` | Base English | As quick as Base, and better at songs in English. | Base と同じ速さで、英語の曲にはより正確です。 | 与 Base 一样快，对英语歌曲更准确。 | 與 Base 一樣快，對英文歌曲更準確。 |
| `Light` | Small Compact | More exact than Base, and light enough for a phone. | Base より正確で、スマートフォンでも使える軽さです。 | 比 Base 更准确，体积小，手机也能用。 | 比 Base 更準確，體積小，手機也能用。 |
| `Balanced` | Small | A good balance of speed and exactness. | 速さと正確さのバランスがよいモデルです。 | 速度与准确度兼顾。 | 速度與準確度兼顧。 |
| `Exact` | Medium Compact | More exact than Small, and slower. | Small より正確で、時間がかかります。 | 比 Small 更准确，也更慢。 | 比 Small 更準確，也更慢。 |
| `ExactQuick` | Large Turbo Compact | Nearly as exact as Large, and quicker. | Large に近い正確さで、より速く終わります。 | 准确度接近 Large，速度更快。 | 準確度接近 Large，速度更快。 |
| `ExactFull` | Large Turbo | Large Turbo Compact at full precision, in twice the memory. | Large Turbo Compact の完全精度版で、メモリを 2 倍使います。 | Large Turbo Compact 的完整精度版，内存占用为两倍。 | Large Turbo Compact 的完整精度版，記憶體用量為兩倍。 |
| `MostExactLight` | Large Compact | Nearly as exact as Large, in half the memory. Slow. | Large に近い正確さで、メモリは半分です。時間がかかります。 | 准确度接近 Large，内存减半。速度慢。 | 準確度接近 Large，記憶體減半。速度慢。 |
| `MostExact` | Large | The most exact, and the slowest. | 最も正確で、最も時間がかかります。 | 最准确，也最慢。 | 最準確，也最慢。 |
| `Texts` | Granite Multilingual | Small and quick, for moods and guessed styles. | 小さくて速く、ムードとスタイルの推測に使います。 | 小而快，用于情绪分组和推测风格。 | 小而快，用於情緒分組和推測風格。 |
