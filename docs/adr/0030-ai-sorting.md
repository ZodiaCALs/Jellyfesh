# ADR-0030: AI Sorting: groups by language, singer, style and mood, with a text model on the device

* Status: **Accepted** (2026-11-29, with the decisions at the end)
* Date: 2026-11-29
* Amends: ADR-0004 (a `text` permission), ADR-0019 §5 (the model store is
  shared), ADR-0021 §1 (a third Pro capability), ADR-0029 §2 (API 1.4 gains
  `text` and `sorter`)
* Amended for v0.2.0 (2027-01-01): the model of §5 is chosen in the app's list, as AI Lyrics' are
  (`docs/models.md`); there is still one to choose

## Context

On 2026-11-29 the owner asked: "add automatic song classification using
local ai model in the playlist (by language, style, singer, feeling, etc),
make it as plugin". Their answers:

* **Text, not audio.** Classify from tags, titles and lyrics with a small
  text model on the device.
* **Pro.** AI Sorting is part of Jellyfesh Pro, like AI Lyrics and
  Customize.

The v0.0.10 UI spec (`docs/ui.md`, AI Sorting) already draws the sheet.
**Sort…** in a Jellyfesh playlist's More menu opens "Sort “{name}”" with:
* **Group By**: Language, Singer, Style or Mood;
* "Sorting… 42%" and **Cancel**;
* the groups with their counts;
* **Sort Playlist** and **Make a Playlist for Each Group** ("{name} –
  {group}").

The spec marks the core's part *(core)*. This record is that contract.

What exists:
* **The sandbox** (ADR-0004): plugins get no files, no network outside the
  manifest's allowlist, and 200 ms of CPU per call.
* **AI Lyrics' pattern** (ADR-0019). A Pro plugin decides. A host import
  (`speech`) runs a native model: Whisper through whisper-rs, downloaded on
  request into `<data>/speech-models/` and verified.
* **The core's lyrics.** Library songs: sidecar files and tags. Source
  songs: their source's `lyrics` export. Any song: the lyrics AI Lyrics made.
* **Genres and languages.** The library keeps each file's genre tag
  (`Track::genre`). The `details` facts give Genre for songs from Jellyfin,
  Subsonic and QQ Music (Unofficial), and Language from QQ Music
  (Unofficial).
* **Playlists and artists.** `Collection` and `AddCollectionToPlaylist`
  (ADR-0028). `primary_artist` in `jf-plugin-model`'s merge rules.

### Facts checked on 2026-11-29

huggingface.co was not reachable from this session. The model facts below
come from the model cards as search results quote them. File sizes and
hashes still have to be read from the repositories.

**Language detection**

* **`whatlang` 0.18.0** (crates.io, 2025-10-16):
  * MIT; a derivative of Franc (MIT); 70 languages;
  * one dependency, `hashbrown` 0.15; an 83 KB package;
  * it finds the script first, and a language that owns the main script is
    the answer: Hangul is Korean, Hiragana or Katakana is Japanese;
  * Han text is Mandarin, unless kana are over 5 % of its CJK characters
    (its `core/detect.rs`);
  * it has no Cantonese.
* **We ran it on 21 short texts** written for the test:
  * right and reliable: Chinese (Simplified and Traditional), Korean, and
    Japanese with kana;
  * wrong: a kanji-only Japanese title (`桜吹雪` → Mandarin, marked
    reliable); colloquial Cantonese (→ Mandarin); a Korean line and a
    Japanese line with English hooks (→ English, the Japanese one marked
    reliable);
  * Latin-script titles wrong or unreliable: "Love Story" → Slovenian,
    "Hello" → Danish, a Spanish line → Esperanto;
  * with an allowlist of 13 languages, full English and German lines become
    reliable. Titles stay unreliable and often wrong ("Yesterday Once
    More" → French).
* **The others:**
  * `lingua` 1.8.0 (2026-03-09, Apache-2.0) is built for short text, but
    its package is 3.3 MB plus a model crate per language (English 1.3.0:
    2.6 MB packed);
  * `whichlang` 0.1.1 (MIT) knows 16 languages and gives no confidence.

**Text models.** Their licences must allow redistribution and commercial
use.

| Model | Licence | Shape | Languages | Notes |
| --- | --- | --- | --- | --- |
| IBM `granite-embedding-107m-multilingual` (2024-12-18) | Apache-2.0 | XLM-RoBERTa-style encoder, 6 layers, 384 dimensions, CLS pooling, 512 tokens, 107M parameters | 12, among them English, Chinese, Japanese, Korean | trained without MS MARCO "due to its non-commercial license" |
| IBM `granite-embedding-97m-multilingual-r2` (2026, arXiv 2605.13521) | Apache-2.0 | ModernBERT, 12 layers, 384 dimensions, a 180k-token vocabulary, 32k tokens, 97M parameters (28M outside the embeddings) | 200+ | IBM reports +14.6 points on average over the 107M |
| `intfloat/multilingual-e5-small` | MIT | 12 layers, 384 dimensions, from Multilingual-MiniLM-L12-H384 | about 100 | needs "query: " prefixes |
| MinishLab `potion-multilingual-128M` (2025-05) | MIT | static embeddings (a lookup and an average), 256 dimensions | 101 | MMTEB mean 47.31 against LaBSE's 52.07 (its authors' figures) |

* **Size.** In each of them, most parameters are the vocabulary's
  embedding table:
  * Granite 107M is about 96M of embeddings (an XLM-R-sized vocabulary
    × 384) and about 11M in its six layers;
  * as published, that is about 430 MB at 32 bits or 215 MB at 16 bits;
  * "tens of MB" needs a smaller copy: 4-bit embedding rows and 8-bit
    layers make it about 70 MB.
* **Mood from lyrics.**
  * A 2022 study (arXiv 2207.05680) found zero-shot mood labels from lyrics
    precise but low in recall. Lyrics matter more for some moods than for
    others.
  * Multilingual Sentence-BERT carries genre-from-lyrics across languages
    (arXiv 2501.03769).
  * Nothing published gives these models' mood accuracy on Chinese or
    Japanese lyrics: we have to measure it ourselves.

**Runtimes**

* **llama.cpp.** whisper-rs binds Whisper only. llama.cpp runs BERT-type
  embedding models, but it vendors its own ggml. Linking `llama-cpp-sys-2`
  and `whisper-rs-sys` into one binary fails on duplicate ggml symbols
  (users.rust-lang.org, "Bindings linking conflicts").
* **Rust runtimes.**
  * `tract-onnx` 0.23.11 (2026-11-27, MIT OR Apache-2.0) is pure Rust. It
    brings prost, nom, ndarray, rustfft, memmap2, and `tract-linalg`, which
    builds with cc.
  * `candle-transformers` 0.11.1 needs `candle-core`, `candle-nn` and a
    tokenizer (`tokenizers` 0.23.2).
  * `ort` binds the native ONNX Runtime.
* **Writing our own.** A BERT-family encoder is little code: embeddings,
  attention, layer norm, GELU and pooling.
  * Its weights come as safetensors: an 8-byte length, a JSON header, then
    raw tensors.
  * XLM-R's tokenizer is SentencePiece unigram.

## Decision

### 1. What the person gets

* **Sort…** groups the songs of a Jellyfesh playlist or a source's
  playlist (`docs/ui.md`):
  * **Language**: a language tag, or the source's word for it; else the
    lyrics; else the title, album and artist name. Cantonese is a group of
    its own.
  * **Singer**: the primary artist, from the metadata.
  * **Style**: genre tags or the source's genre; else, with the model, a
    guess from the lyrics and title, marked as a guess.
  * **Mood**: Calm, Upbeat, Sad or Romantic, from the lyrics, with the
    model.
* **What follows.** On a Jellyfesh playlist: **Sort Playlist** and **Make
  a Playlist for Each Group**. On a source's playlist only **Make a
  Playlist for Each Group**: Jellyfesh never changes a service's
  playlists.
* **Songs that can't be placed** get groups of their own: Unknown Language,
  Instrumental, Unknown Singer, Unknown Style, No Lyrics, and Unclear
  (lyrics without one clear mood).
* **On the device.** Every classification runs on the device. There is no
  online mode. The plugin cannot reach the network at all. The only new
  download is the model, and only when the person asks for it.

### 2. The pieces

| Part | Kind | Does |
| --- | --- | --- |
| **AI Sorting** (`org.jellyfesh.ai-sorting`) | WASM plugin: official, signed, bundled, Pro | Decides Language, Style and Mood for batches of songs. Holds the rules, the style list and its synonyms, the mood anchors and thresholds, its settings and translations. |
| **`text`** | host import | Sentence vectors from the on-device model, only during `sorter.classify`. |
| **`core/jf-text`** | native crate, in every app | The model catalogue, verified downloads, the tokenizer and the encoder. |
| **The core** | `jf-core` | Gathers each song's text (metadata, tags, the source's facts, lyrics). Calls the plugin. Decides Singer. Groups, caches, publishes `AiSorting`, reorders and makes playlists. |
| **The apps** | | Draw the sheet. Word the group keys: language names from the platform, moods and styles from their own strings. |

**Singer is the core's.** It needs no model, and the core already has the
artist rules (`primary_artist`), so the groups match how Jellyfesh merges
artists elsewhere.

### 3. Plugin API 1.4: `text` and `sorter`

* **Where.** In `jellyfesh:plugin@1.4.0`, beside ADR-0029's `streaming`,
  in WIT files of their own: `plugins/wit/text.wit` and
  `plugins/wit/sorter.wit`. WIT changes go through the coordinator.
* **The manifest.**
  * Capability `sort_songs` (export `sorter`), a Pro capability.
  * Permission `text` (import `text`).
  * Both need `api_version = "1.4"`.
  * `jf-plugin pack` refuses a component that imports `text` without the
    permission. The install screen lists the permission.
* **The worlds.**
  * World `plugin` adds `import text` and `export sorter`.
  * The host looks the export up through world
    `sorter-part { import text; export sorter; }`.
  * Plugins that never call `text` don't import it, so they load unchanged.

```wit
/// Text understanding in the app (permission `text`, ADR-0030): a
/// multilingual sentence-embedding model running on the device, downloaded
/// in the app. Nothing leaves the device.
interface text {
    record model {
        /// Stable id: `granite-107m-multilingual`.
        id: string,
        /// The name people see ("Granite Multilingual").
        name: string,
        /// Its download size in bytes.
        bytes: u64,
        /// Downloaded, verified and ready to use.
        ready: bool,
        /// The length of its vectors (384).
        dimensions: u32,
        /// The most tokens it reads of one text (256); the rest is cut.
        max-tokens: u32,
    }
    variant text-error {
        /// The manifest does not declare the `text` permission.
        not-declared,
        /// This model is not downloaded (its id).
        model-missing(string),
        /// No model runs here (Jellyfesh Web, a build without it), or this
        /// is not a `sorter.classify` call. The text says which.
        unavailable(string),
        /// More than 64 texts, or one longer than 4 KiB.
        too-large,
        /// The person cancelled: return quickly.
        cancelled,
        failed(string),
    }
    /// The models the app offers. Empty without the permission. Cheap.
    models: func() -> list<model>;
    /// One unit-length vector per text, in order, so that a dot product is
    /// the cosine similarity. Only during `sorter.classify`. The time spent
    /// here never counts against the plugin's CPU budget.
    embed: func(model: string, texts: list<string>) -> result<list<list<f32>>, text-error>;
}

/// Grouping songs (capability `sort_songs`, a Jellyfesh Pro capability;
/// ADR-0030). The core decides Singer itself.
interface sorter {
    use types.{plugin-error};
    enum facet { language, style, mood }
    variant need {
        nothing,
        /// This text model (an id from `text.models`) must be downloaded.
        model(string),
        unavailable(string),
    }
    record facet-plan { facet: facet, need: need }
    record sorter-plan {
        /// "Granite Multilingual on this device".
        engine: string,
        facets: list<facet-plan>,
        /// Whether `classify` wants the songs' lyrics.
        lyrics: bool,
    }
    /// One song, as text only.
    record song {
        /// The core's number for the song in this call.
        key: u32,
        title: string,
        artist: option<string>,
        album: option<string>,
        /// As tagged, or as the source states them ("J-Pop", "流行").
        genres: list<string>,
        /// As tagged (ISO 639, BCP 47), or as the source states it ("国语").
        language: option<string>,
        /// Plain lyrics without times, at most 8 KiB.
        lyrics: option<string>,
    }
    /// What decided a verdict (`stated`: the song's tags or its source say
    /// so; the core knows which).
    enum basis { stated, lyrics, title, model }
    record verdict {
        key: u32,
        /// Language: a BCP 47 primary tag ("ja", "zh", "yue"), "zxx" for no
        /// vocals, "und" when unknown. Style: a style key ("pop", "rock", …),
        /// "tag:" and a tag as written, or "und". Mood: "calm", "upbeat",
        /// "sad", "romantic", "unclear", "zxx" or "no-lyrics".
        group: string,
        basis: basis,
        /// 0–1.
        confidence: f32,
    }
    /// What `classify` can do now. Cheap; no network.
    plan: func() -> result<sorter-plan, plugin-error>;
    /// One verdict per song, in order. At most 64 songs.
    classify: func(facet: facet, songs: list<song>) -> result<list<verdict>, plugin-error>;
}
```

### 4. The AI Sorting plugin

* **Manifest.** `capabilities = ["sort_songs"]`, `permissions = ["text"]`,
  and **no `[network]` table**: the host refuses every HTTP request it
  makes.
* **`plan`.** Cheap; it calls only `text.models()`.
  * The engine, in words.
  * What each facet needs: Language never needs the model; Style needs it
    only for guesses; Mood always needs it.
  * Whether it wants lyrics.
* **Language**, in this order:
  1. **Stated.** A language tag (ISO 639-1, -2 or -3, or BCP 47, reduced to
     its primary tag), or the source's word for it ("国语", "普通话" → zh;
     "粤语" → yue; "日语" → ja; "韩语" → ko; "英语" → en; "纯音乐" → zxx).
     Basis stated.
  2. **No vocals.** Lyrics that only say so ("纯音乐，请欣赏",
     "Instrumental"), or a title marked "(Instrumental)", "(Inst.)", "(Off
     Vocal)", "伴奏", "オフボーカル" or "Karaoke" → zxx.
  3. **Lyrics,** with credit lines removed ("作词 : …", "Lyrics by …"), when
     at least 20 letters remain. Letters are counted by script, a CJK
     character as three letters.
     * At least 25 % CJK:
       * Hangul → ko;
       * kana over 5 % of the Han and kana → ja (whatlang's own rule);
       * otherwise Han → zh, or yue when at least three distinct
         written-Cantonese characters show (嘅, 咗, 喺, 唔, 冇, 佢, 哋, 嘢…)
         and the Cantonese setting is on.
     * Otherwise whatlang, with an allowlist of the languages music
       libraries hold: its answer if reliable, else und.
  4. **No lyrics.** The same on the title, then the album, then the artist
     name, with lower confidence (0.6, 0.4, 0.3).
     * A Han-only title gives zh at 0.4.
     * A Latin-script title takes only a reliable whatlang answer.
     * The core's artist consensus fills in the rest (§6).
* **Style:**
  1. **Tags and the source's genres.** Split at `;`, `/`, `,`, `、` and `|`,
     but keep "R&B". ID3v1 numbers ("(17)") become their names. The first
     value that maps to a style wins. The styles: pop, rock, metal, hip-hop,
     rnb, electronic, jazz, blues, classical, folk, country, latin, reggae,
     soundtrack (film, TV, games, anime), world, easy-listening (new age,
     ambient, 轻音乐). Synonyms are listed in English, Chinese and
     Japanese. A tag that maps to none stays a group of its own, as
     written ("tag:City Pop").
  2. **No genre.** With the model and **Guess Missing Styles** on: the
     song's vector against each style's anchors, accepted only above a
     threshold (basis model), else und.
* **Mood:**
  1. **Instrumental** (as above) → zxx.
  2. **No lyrics,** or **Use Lyrics** off: the title alone, with a stricter
     threshold, else no-lyrics.
  3. **Lyrics.**
     * Repeated lines are kept once.
     * The lines are cut into chunks of whole lines (at most 200 CJK
       characters or 120 words), at most 8 chunks a song.
     * The chunks are embedded, and the song's vector is their mean,
       weighted by length and normalised.
  4. **Anchors.** Each mood has 15 short ideas written for this plugin, each
     in English, Simplified and Traditional Chinese, Japanese and Korean (75
     anchor phrases), chosen with the evaluation (Tests) from a larger pool.
     Their mean vector is the mood's prototype, embedded once per model and
     kept in `kv`.
  5. **Choosing.**
     * Scores are `softmax(cos(song, prototype) / τ)`.
     * The top mood wins if it scores at least θ and leads the next by δ;
       else unclear.
     * A tagged style can shift energy by ε: Metal, Electronic, Hip-Hop and
       Rock towards Upbeat; Classical and Easy Listening towards Calm.
     * τ, θ, δ and ε come from the evaluation passages (Tests) and are
       written down in the plugin's README.
* **Settings** (schema profile 1.2):
  * **Moods**: an ordered checklist of the four, all on;
  * **Use Lyrics**: on;
  * **Guess Missing Styles**: on;
  * **Cantonese** ("Group Cantonese songs apart from Mandarin when their
    lyrics are written in Cantonese."): on.
  * In English, Simplified Chinese, Traditional Chinese and Japanese.

### 5. `jf-text`: the model on the device

* **The crate.** `core/jf-text` is safe Rust with standard threads and
  **no new dependency**: serde_json, unicode-normalization, sha2, ureq and
  blake3 are already in the workspace. It builds for every app, wasm32
  included. No C++ build is added.
* **The catalogue.** One model to begin with.
  * Id `granite-107m-multilingual`, name "Granite Multilingual".
  * File `granite-embedding-107m-multilingual-jf1.safetensors`, about 70 MB.
  * Its SHA-256 and licence.
  * The upstream revision and the upstream files' SHA-256 it was made from.
* **The file is our conversion.**
  * Linear layers: 8-bit, one scale per row.
  * Embedding rows: 4-bit, one 16-bit scale per 32 values.
  * Norms and biases: 32-bit.
  * The tokenizer's pieces and scores travel in the same file.
  * If the 4-bit rows miss the quality bar (Tests), the rows go to 8 bits
    (about 120 MB).
* **How the file is made and published: by CI, never by hand.**
  * `tools/jf-text-model` makes the file from the official
    `model.safetensors`, `tokenizer.json` and configuration at a pinned
    revision. It checks their SHA-256 first, and its output is
    byte-identical on every run.
  * A workflow that `release.yml` calls runs it where huggingface.co is
    reachable. It checks the output's SHA-256 against a committed checksum
    file and attaches the file to the release.
  * Its first run prints the revision and the checksums, to be committed.
  * The app downloads from the release URL and verifies the SHA-256.
* **Downloads.**
  * jf-speech's download code is shared, not copied: it moves to a small
    internal crate, `core/jf-models`, which both use.
  * Files go to `<data>/text-models/`, only on request.
  * Downloads resume, are verified by SHA-256 before use, and can be
    cancelled and deleted.
* **The engine:**
  * a SentencePiece-unigram tokenizer: Viterbi over the vocabulary's
    scores, with NFKC normalisation;
  * the XLM-R encoder: absolute positions, post-norm, GELU;
  * CLS pooling, then normalisation;
  * 8-bit weights against 32-bit activations;
  * embedding rows read from the file as needed (about 40 MB of memory in
    all, an estimate);
  * texts cut at 256 tokens;
  * at most `min(4, cores − 1)` threads, and one batch at a time.

### 6. The core

* **The slice `AiSorting`:**
  * `available`: an AI Sorting plugin is installed and on (Pro may still be
    needed);
  * `plugin`, and `plan` (per facet: what is needed first);
  * `models`, with their download state;
  * `grouping`: the current grouping, or none. It holds the collection,
    `by`, the state (Running with `progress` 0–1, Done, Failed with a
    message, or Cancelled), `can_sort_playlist`, `can_make_playlists`, and
    the groups.
  * **A group:** its key, a name for singers and tags as written, and its
    songs.
  * **A song in a group:** its position in the collection, its `TrackRef`,
    its playlist entry, its basis (tag, source, lyrics, title, model,
    artist, metadata) and its confidence.
* **Commands:**
  * `GroupSongs { collection, by }` (Language, Singer, Style, Mood). It
    takes any `Collection`. A new grouping cancels the running one.
  * `CancelGrouping`.
  * `SortPlaylistByGroups { id }` is **Sort Playlist**, for Jellyfesh
    playlists only: the playlist's entries in group order, in one
    transaction. It is refused when the playlist's entries changed since it
    was grouped: "The playlist changed after it was grouped."
  * `MakeGroupPlaylists { names }` is **Make a Playlist for Each Group**.
    The app words each group's playlist name ("{name} – {group}"). One
    playlist per group, in group order, songs in the collection's order,
    each answered by `PlaylistCreated`. Songs from a remote source are
    refused (ADR-0028).
  * `DownloadTextModel { id }`, `CancelTextModelDownload { id }`,
    `DeleteTextModel { id }`.
  * `ClearSortingResults`.
* **Gathering**, off the actor, only what the facet needs:
  * **Songs:** the collection's songs, at most 10 000. A source's
    collection is fetched as `AddCollectionToPlaylist` fetches it, every
    song kept.
  * **Library songs:**
    * title, artist and album;
    * `Track::genre`;
    * for Language, the file's language tag (`read_file_details`);
    * lyrics from the sidecar or the tags, else the lyrics AI Lyrics made.
  * **Source songs:**
    * the stored item;
    * genre and language from `details` facts, for Style and Language,
      when the plugin declares `details`;
    * lyrics from its `lyrics` export when declared, else made lyrics;
    * at most two requests at a time per source, within its `max_rps`, in
      the active account (ADR-0029).
  * **Lyrics** reach the plugin as plain text: repeated lines once, at most
    8 KiB of whole lines.
* **Classifying.** Batches of at most 64 songs and 1 MiB of text go to
  `sorter.classify`. Cached verdicts are reused (below).
* **Singer.** `primary_artist` of the song's artist, folded as merging
  folds it. Shown with its most common spelling. Without an artist: Unknown
  Singer.
* **Artist consensus,** for Language and Style only:
  * applies to a verdict that is und or below 0.5;
  * it takes the group that at least two thirds of the same singer's songs
    at 0.8 or more share, when there are at least two such songs;
  * the new verdict has basis artist and confidence 0.6.
* **Groups and progress.**
  * Largest first, ties by key. Unknown, Instrumental, Unclear and No
    Lyrics come last.
  * Songs stay in the collection's order.
  * The groups grow as batches finish, published at most twice a second.
  * `progress` counts each song's gathering and classifying.
* **The cache,** `<data>/ai-sorting/verdicts.json`:
  * keyed by the song's identity (as `made-lyrics` keys songs) and the
    facet;
  * it holds the verdict, and a blake3 fingerprint of the song's text, the
    plugin's id, version and settings, and, for Mood and Style, the text
    model (its id and checksum; none in Jellyfesh Web);
  * a song whose fingerprint changed is classified again;
  * songs from sources with `library_storage = "none"` are cached in memory
    only, and `metadata_ttl` expires entries;
  * at most 100 000 verdicts are kept, the oldest dropped first;
  * Singer is never cached;
  * lyrics themselves are never stored, only inside the fingerprint's hash.

### 7. Limits

* **`sorter.classify`:**
  * at most 64 songs and 1 MiB of text a call;
  * 5 minutes of wall-clock time;
  * 5 s of plugin CPU (time inside `text.embed` doesn't count);
  * 128 MiB of memory;
  * an instance of its own, so other calls go on;
  * cancellable: imports answer `cancelled`, and the plugin is stopped at
    the next tick.
* **`sorter.plan`:** ADR-0004's limits.
* **`text.embed`:**
  * at most 64 texts of at most 4 KiB each, cut at 256 tokens;
  * only during `sorter.classify`.

### 8. Privacy and licences

* **The plugin sends nothing.**
  * AI Sorting has no allowlist, so it cannot send anything; the host
    enforces this.
  * It has neither `audio` nor `speech`.
  * It gets text only: titles, artists, albums, tags and plain lyrics.
* **Sources.** A source song's lyrics and facts come from its own source,
  with the person's account, as when the song plays.
* **The device.**
  * The model download goes to GitHub, only when the person asks, and is
    verified.
  * Results stay on the device. Settings › Extensions › AI Sorting offers
    **Clear Sorting Results**.
  * The privacy policy adds the model download and the stored results.
* **Licences.**
  * `whatlang` (MIT, from Franc, MIT) goes into THIRD_PARTY_NOTICES.
  * The model is Apache-2.0. The app shows its licence and IBM's notices
    with the model and in Licences, and says what Jellyfesh changed
    (quantised, vocabulary repacked).
  * The anchors and the style tables are our own.

### 9. Pro

* **Gating.**
  * `sort_songs` joins `Capability::requires_pro`.
  * The host answers `pro-required` to `sorter.*` while Pro is off, so
    `text.embed` cannot run either.
  * **Sort…** opens the Pro sheet (`docs/ui.md`).
  * Turning Pro off cancels a running grouping. Nothing is deleted.
* **Words.** The Pro sheet and Settings › Extensions › Jellyfesh Pro name
  AI Sorting next to AI Lyrics and Customize.

### 10. Jellyfesh Web

* **What works.** The web bundles the plugin, as it does AI Lyrics and
  Customize. Language, Singer and tagged Style work.
* **What doesn't.** `text` answers `unavailable` there, so the plan says
  Mood is unavailable and Style makes no guesses.
* **Later.** `jf-text` builds for wasm32, so a later version can run the
  model in a worker.

## Consequences

* **Mood comes from words, not sound.**
  * Songs without lyrics land in No Lyrics, and instrumentals in
    Instrumental.
  * Lyrics show sad or romantic better than calm or upbeat, so those
    groups will be rougher. That is why Upbeat and Energetic are one
    mood.
  * Grouping again after changes is cheap (cached).
* **Style guesses from lyrics are weak.** They appear only above a
  threshold, marked as guesses. Tags and Jellyfin or Subsonic genres carry
  most of Style.
* **Cost** (estimates until measured):
  * the first Mood grouping downloads about 70 MB;
  * it uses about 40 MB of memory while it runs.
* **Source playlists take time.** Grouping one by Language or Mood asks
  the source for each song's lyrics, as playing does, under its rate
  limits.
* **Ours to keep.** The model file format and the encoder are ours to
  maintain. A new model means a new conversion, release asset and
  catalogue entry.

## Tests

* **Golden language tests** (`plugins/ai-sorting/tests/golden/language.json`).
  Every text is invented: no lyrics from real songs.
  * Chinese: Simplified, Traditional, and colloquial Cantonese with the
    setting on and off.
  * Japanese: with kana, kanji-heavy, and a kanji-only title with and
    without the artist's other Japanese songs (consensus).
  * Korean, and Korean and Japanese lines with English hooks.
  * English, Spanish, French and German.
  * Latin-script titles alone (→ und).
  * Tags (`jpn`, `zh-Hant`, `mul`) and the sources' words (国语, 粤语).
  * Instrumental markers, and credit lines removed.
  * The whatlang results above stay in the file as the baseline the rules
    must beat.
* **Style:**
  * the synonyms in English, Chinese and Japanese;
  * ID3v1 numbers and multiple values;
  * unknown tags kept as written;
  * guesses only above the threshold (a fake `text`).
* **Mood,** with a fake `text` import that serves fixed vectors:
  * chunking, repeated lines and weighting;
  * thresholds, Unclear and No Lyrics;
  * the prototypes kept in `kv` per model;
  * `model-missing` showing as the plan's need.
* **`jf-text`:**
  * the safetensors reader: malformed headers, offsets outside the file,
    wrong dtypes, an oversized header;
  * tokenizer ids equal to the reference tokenizer's on the golden texts;
  * vectors within cosine 0.999 (32-bit) and 0.99 (the shipped file) of
    the reference implementation's on 30 texts. The reference vectors are
    made once with the model's own code and stored with the versions used.
  * 4- and 8-bit round trips;
  * the conversion tool's output identical across runs.
* **Model checksums and downloads** (the shared store against a local
  server):
  * resumed and verified downloads;
  * a wrong SHA-256 refused and the file removed;
  * cancel, delete and unknown ids;
  * the catalogue's URL, size and 64-hex SHA-256;
  * in CI, a job that downloads the published file, checks its SHA-256 and
    runs the mood evaluation. It is skipped locally unless `JF_TEXT_MODEL`
    is set.
* **The mood evaluation** (`plugins/ai-sorting/tests/eval/`):
  * passages written for it: ten per mood per language, in English,
    Simplified and Traditional Chinese (some of it Cantonese) and Japanese,
    labelled by their writer, and ten per language that say nothing about a
    mood, to be left unclear;
  * candidate anchors written for it, and a matrix of their similarities to
    the passages, from which the anchors and the lead are chosen offline;
  * accuracy reported in the README as measured on these invented
    passages;
  * a regression bar in the CI job.
* **Sandbox and limits** (plugin host):
  * `text` without the permission: `not-declared`, and `models` empty;
  * `embed` outside `classify`: `unavailable`;
  * 65 texts or a 5 KiB text: `too-large`;
  * cancellation during `embed`;
  * the CPU budget excluding import time, and the wall-clock and memory
    caps;
  * `pro-required` while Pro is off;
  * the manifest refusing `sort_songs` and `text` below 1.4, and `pack`
    refusing an undeclared `text` import;
  * AI Sorting's HTTP calls refused.
* **The core,** with a fake engine and a test plugin:
  * gathering under the concurrency cap, and progress;
  * consensus and group order;
  * cache hits and misses, memory-only verdicts for `none`, and TTL expiry;
  * cancellation;
  * Sort Playlist, and its refusal after the playlist changed;
  * Make a Playlist for Each Group, with a remote source refused;
  * FFI contract vectors for the new types.

## Decisions on the open questions (2026-11-29)

1. **Model:** Granite 107M multilingual (6 layers).
2. **The file:** our reproducible conversion (about 70 MB), made and
   attached to the release by CI (§5).
3. **Dependencies:** `whatlang` 0.18.0 in the plugin. Our own safe-Rust
   encoder and tokenizer in `core/jf-text`, not tract or candle: the apps
   stay light. jf-speech's download code is shared.
4. **No online mode.** `docs/ui.md` loses its consent bullet for online
   providers.
5. **Playlists:** both Jellyfesh and source playlists. A source's playlist
   gets grouping and Make a Playlist for Each Group, but no Sort Playlist.
6. **Moods:** Calm, Upbeat (Upbeat and Energetic in one), Sad and Romantic,
   plus Unclear, No Lyrics and Instrumental.
7. **Cantonese** is a group of its own, on by default.
8. **Network:** the conversion runs only in CI.
9. **API 1.4:** `text`, `sorter`, `sort_songs` and the `text` permission
   join ADR-0029's changes.

## Revisit when

* The evaluation's mood accuracy, or the speed bar, is missed. The bar: a
  300-song playlist by Mood in under five minutes the first time, on a
  mid-range phone.
* A smaller permissively licensed multilingual encoder appears, or
  R2-class models are worth their compute.
* Browsers can hold the model (Mood in Jellyfesh Web).
* Audio features (tempo, energy) are wanted; they would reuse AI Lyrics'
  decoding.
