# ADR-0034: Download customization: name parts, lyrics and cover files, the tags written, and Downloads on the web

* Status: **Accepted** (the owner's decisions of 2026-12-07)
* Date: 2026-12-08
* Amends: ADR-0025 §2 (File Names, Tags), §4 (Remove Download… also
  deletes the files saved beside a song), §5 (Jellyfesh Web gets Settings ›
  Downloads); [`../ui.md`](../ui.md) (Settings › Downloads, Allowed
  differences), [`../web.md`](../web.md) (Download)
* Numbered 0034: ADR-0032 is Pro codes, and 0033 is kept for unofficial
  plugins.
* Amended by: ADR-0041 (v0.1.1: the Download sheet chooses the folder, the
  quality, the tags written and the lyrics and cover files for one
  download, starting from these settings; Settings › Downloads gains Ask
  Each Time; §4: Jellyfesh Web's Download opens the sheet too, with the
  folder, the tags and the files)

## Context

For v0.1.0, the first official release, the owner asked: "allow customize
the elements of downloading and the path of downloading". On 2026-12-07
they chose all four of these:

1. **Pick name parts:** choose and order the parts of each file's name and
   folders (artist, album, track number, title…) with buttons, instead of
   typing a template.
2. **Lyrics and cover files:** also save the lyrics (`.lrc`) and the cover
   image as files next to each song.
3. **Choose the tags written:** choose which tags go into downloaded files.
4. **Downloads settings on the web:** Jellyfesh Web gets the same settings;
   it has none today.

All of it is free, not Pro (ADR-0032: everything but AI Lyrics, AI Sorting
and Customize is free, download settings included).

What exists (ADR-0025): every app but the web has Settings › Downloads with
a Folder, Quality, File Names (a typed template with a live preview), Tags
(Add Missing Cover and Lyrics, Lyrics, Save .lrc Files), Pause on Metered
Connections and Downloads at Once. Jellyfesh Web saves the original file
through the browser, named by the default template's last part.

### Facts checked on 2026-12-08

* **lofty 0.25.5** (the workspace's version):
  * `TagExt::save_to` writes a tag into anything `FileLike`, `Cursor<Vec<u8>>`
    included, so Jellyfesh Web's media worker (wasm, lofty already there for
    dropped files) can write tags into a downloaded file's bytes before the
    browser saves them.
  * ID3v2 has no `ItemKey::Lyrics`: unsynced lyrics are `UnsyncLyrics`
    (USLT). `Tag::insert_text` refuses a key the tag type does not take, so
    converted MP3 downloads (and WAV, whose main tag is ID3v2) got no lyrics
    until now.
  * `ItemKey` is `Copy`; `ItemKey::supported_keys(tag_type)` lists what a
    tag type takes.
* **The File System Access API's folder picker** (caniuse and the Chrome
  developer blog, through a web search; MDN and developer.chrome.com could
  not be fetched from this session):
  * `window.showDirectoryPicker()` is in Chromium only: Chrome and Edge 86
    and later, on computers. Firefox does not have it (Mozilla's position is
    negative) and Safari does not (Apple opposes it, citing security), on
    any version listed.
  * A `FileSystemDirectoryHandle` can be kept in IndexedDB. On a later visit
    `queryPermission({mode: 'readwrite'})` usually answers `prompt`, and
    `requestPermission` must be called during a user gesture.
  * Since Chrome 122 (persistent permissions), that prompt offers "Allow
    this time", "Allow on every visit" and "Don't allow"; with "Allow on
    every visit" the permission stays until the person revokes it. An
    installed web app keeps the permission once it is granted. Permissions
    granted only for a visit go some time after the tab is in the
    background.
* **The browser's own downloads:** an `<a download>` click saves one file
  in the browser's downloads folder and cannot make folders (a `/` in the
  name becomes `_`). Chrome asks "Download multiple files?" when a page
  starts a second download without a new click, so one click should save
  one file.
* **Genres:** sources give a song's genre only through the `details` export
  (`FactKey::Genre`): the Jellyfin and Subsonic plugins answer it, and both
  community plugins that download declare `details`.
* **Folder art:** the library reads a folder's cover from `cover`, `folder`,
  `front`, `album` or `artwork`, as JPEG, PNG, WebP or GIF, any case
  (`jf_library::folder_art_among`).

## Decision

### 1. Pick name parts

* **The model is the core's** (`jf_plugin_model::filenames::template`,
  shared with Jellyfesh Web; `jf_core::download_template`,
  `edit_download_template`):
  * a template is a list of parts: the eight fields, **folder breaks** (`/`,
    and `\` as the names already read it), the **separators** (a space,
    `" - "` and `.`), and any other **text** as it was typed;
  * `parse` and `build` round-trip every template (a `\` comes back as
    `/`), and every list of the picker's own parts;
  * an unknown field (`{nope}`) and a `{` without `}` stay text, as they
    stay in the names;
  * `edit` adds a part at the end, removes one, or moves one (Move Left and
    Move Right);
  * `check` returns the issues, errors first:

    | Issue | Error? | Words |
    | --- | --- | --- |
    | `Empty` (no field and no text) | yes | Add at least one part. |
    | `UnknownField { name }` | yes | Jellyfesh doesn't know {field}. (`{field}` with its braces) |
    | `Unclosed` | yes | A { has no closing }. |
    | `EmptyFolder` (a leading `/`, `//`) | yes | A folder has no name: remove the extra /. |
    | `EndsWithFolder` | yes | The name ends with a folder: add a part after the last /. |
    | `NoTitle` (the file's name has no `{title}`) | no, a warning | Without the title, songs may get the same name. |

  * `DownloadTemplate { parts, issues, valid, preview }` is what the apps
    draw; `preview` is empty while there is no part.
* **The picker**, in every app's File Names, web included:
  * the template's parts as chips, in order. A field chip shows the field's
    name (Artist, Album Artist, Album, Title, Track Number, Disc Number,
    Year, Source);
    separators and folder breaks show as `/`, `␣`, `-` and `.`, named
    Folder, Space, Dash and Dot for screen readers; text shows in quotes.
    Each chip opens a menu with **Move Left**, **Move Right** and
    **Remove**;
  * **Add**: one button per field, then Folder, Space, Dash and Dot. Each
    adds its part at the end;
  * the live preview, "Preview: Album Artist/Album/01 Title.flac", and under
    it the first issue, if any;
  * **Edit as Text** shows the template's text field, for what the picker
    cannot add (other text, such as "Disc ");
  * **Use Default** while the template is not the default.
* **Saving.** Each change is saved at once when the template is valid. A
  template with an error stays a draft in the app, with its issue shown,
  and the saved one is kept. The core keeps any template it is sent (older
  apps and settings files may hold one with an unknown field: it names
  files as before) and saves a blank one as the default.

### 2. Lyrics and cover files

* **Save .lrc Files** is unchanged (ADR-0025 §2): synced lyrics in an
  `.lrc` named after the song, beside it. It is now offered in every app,
  Jellyfesh Web included.
* **Save Cover Image** (off by default) saves the song's cover as a file:
  * **Where.** In the album's folder as `cover.<ext>` when a folder of the
    template uses `{album}` and the song has an album
    (`filenames::cover_place`). Otherwise (the template gives albums no
    folder of their own, such as `{artist}/{title}`, or the song has no
    album) it is named after the song file, beside it: "07 Title.jpg"
    beside "07 Title.flac", like the `.lrc`.
  * **Size.** The source's picture asked at 1200 px, as the source scales
    it; a smaller original stays its size. (The cover embedded in tags stays
    at 600 px, as before.)
  * **Format.** As the source gives it, never re-encoded: JPEG as `.jpg`,
    PNG as `.png`, and WebP and GIF as `.webp` and `.gif`, which the library
    and most players read. Anything else is not saved.
  * **No cover.** When the source has none, or fetching it fails, nothing is
    saved, and the download still finishes. A later song of the album may
    save it.
  * **A second song of the same album** finds the folder's cover there and
    saves nothing. A folder that already has any cover (`cover`, `folder`,
    `front`, `album` or `artwork`, the person's own too) keeps it: Jellyfesh
    never replaces a file. Two downloads that finish together cannot both
    write it (the file is created only if it does not exist).
  * **Two albums with the same name** in one folder (a template such as
    `{album}/{title}` without the artist) share the first one's cover; the
    default template keeps albums apart by album artist.
  * **Originals stay byte for byte:** the cover file is beside the song, not
    in it.
* **Removing.** A download remembers the files it saved beside its song.
  **Remove Download…** deletes the song's own `.lrc` and cover image with
  it; an album's `cover.<ext>` goes with the last download in that folder
  (until then it passes to another download there). **Remove All
  Downloads…** deletes them all. A cover Jellyfesh did not save is never
  deleted.

### 3. The tags written

* **Settings.** `DownloadSettings.tags: DownloadTags` has a switch for each
  of **title, artist, album, album artist, track, disc, year, genre, cover
  and lyrics**, all on by default. The Tags group shows them as checkboxes,
  in that order. **Lyrics** (`lyrics_in_tags`) becomes the Lyrics checkbox.
  *Added in v0.1.0's release prep:* the apps grey the checkboxes while they
  change nothing, at Original quality with Add Missing Tags off, as
  Jellyfesh Web greys them while Add Missing Tags is off (§4); each app's
  logic holds the rule, with its tests.
* **Add Missing Tags** replaces Add Missing Cover and Lyrics
  (`add_missing_cover_and_lyrics` becomes `add_missing_tags`, off by
  default): "Original files are kept as they are unless this is on."
* **Where tags are written:**
  * **Converted files** (High, Normal, Low) always get the checked tags,
    each written over the server's own when Jellyfesh knows it (a checked
    tag Jellyfesh does not know, such as a genre the source does not give,
    keeps the server's). Unchecked tags are removed, so a file has only
    what the person chose.
  * **Originals** stay byte for byte unless Add Missing Tags is on. Then
    they gain the checked tags they lack, and nothing they have changes.
  * A file nothing changes in is not written at all, so it stays byte for
    byte (`jf_library::write_song_tags` returns whether it wrote).
* **Where the values come from:** the song as the source lists it (title,
  artist, album, track, disc, year; the album artist is the artist, as
  before), the cover at 600 px, the lyrics (synced ones as LRC text), and
  the genre from the source's `details` (`FactKey::Genre`), asked only when
  Genre is checked and tags are written.
* **Lyrics** go under the first key the file's tag takes: `Lyrics`, or
  `UnsyncLyrics` (USLT) in ID3v2.
* Tags are written in the file's main tag.

### 4. Jellyfesh Web: Settings › Downloads

*Amended by ADR-0041 §4:* Download opens the Download sheet first while Ask
Each Time is on (`WebDownloadSettings::ask_each_time`, on by default): its
folder, tags and lyrics and cover files go with that song only, and a folder
picked there is kept only when the person keeps the choices.

* **The section** sits where the apps have it: Appearance · Playback ·
  Library · **Downloads** · Sources · Extensions · About. Its settings are
  kept with the others (`WebSettings.downloads`: `name_template`,
  `add_missing_tags`, `tags`, `save_lrc_files`, `save_cover_image`, with the
  core's names, defaults and JSON).
* **Folder:**
  * Where the browser has `showDirectoryPicker` (Chrome and Edge on a
    computer): **Choose Folder…** asks for a folder with read and write
    access. Songs are then saved in it, in the folders their names make,
    with their `.lrc` and cover files beside them (the same rules as the
    apps, including " (2)" for a taken name).
  * The folder's handle is kept in IndexedDB (`jellyfesh-downloads`). When
    the browser has kept the permission ("Allow on every visit", or an
    installed app), downloads go straight there. Otherwise the folder's row
    says "Jellyfesh asks again for permission to save in “{folder}” when
    you download.", and the next **Download** asks, during its click,
    before anything is fetched. If the person refuses, the song is saved
    through the browser instead.
  * **Use Browser Downloads** forgets the folder.
  * Elsewhere (Firefox, Safari, phones) the section says so plainly: "This
    browser saves each file in its own downloads folder, without folders.
    Chrome and Edge on a computer can save into a folder you choose."
* **Without a folder** the song is saved through the browser, named by the
  template's last part (folders cannot be made). Its `.lrc` and cover,
  when those settings are on, are **offered plainly**: a sheet "Save the
  Lyrics and Cover?" with **Save .lrc File** and **Save Cover Image**, one
  file per click (so the browser does not ask about multiple downloads).
  The cover is named after the song, as there are no album folders.
* **Tags.** Jellyfesh Web downloads only originals (its plugins are asked
  for `original`), so they stay byte for byte unless Add Missing Tags is on.
  Then the media worker (`jf_web_media::write::write`, which mirrors
  `jf_library::apply_song_tags`; a test compares them) adds the checked tags
  each file lacks, from the song, its cover, its lyrics and its details.
  The checkboxes are greyed while Add Missing Tags is off, and the section
  says why.
* **No Quality, Pause on Metered Connections, Downloads at Once, Space Used
  or Remove All Downloads…** on the web: it has no queue and no downloads
  library (an allowed difference, as before).

### 5. Words

Every app uses the same words, translated into ja, zh-Hans and zh-Hant
([`../translations.md`](../translations.md), "Downloads (v0.1.0)").

## Consequences

* **FFI contract change:**
  * `DownloadSettings`: `add_missing_cover_and_lyrics` becomes
    `add_missing_tags`; `lyrics_in_tags` gives way to `tags: DownloadTags`;
    `save_cover_image` is new;
  * new types `DownloadTemplate`, `TemplatePart`, `TemplateField`,
    `TemplateSeparator`, `TemplateIssue`, `TemplateEdit`;
  * new functions `download_template(template)` and
    `edit_download_template(template, edit)` (UniFFI) and
    `jf_download_template`, `jf_edit_download_template` (C ABI; C#
    `JellyfeshMethods.DownloadTemplate`, `EditDownloadTemplate`);
  * the JSON golden and the C# contract tests change with them.
* **Settings files** saved before v0.1.0 read as before:
  `add_missing_cover_and_lyrics` as `add_missing_tags`, and `lyrics_in_tags`
  off as the Lyrics tag off.
* Downloads with Genre checked ask the source's `details` once per song.
* `downloads.json` entries remember the files saved beside each song
  (older entries have none, and their `.lrc` is deleted as before).

## Tests

* **Template parts** (`jf-plugin-model`): parsing (fields, separators,
  folder breaks, text, unknown fields, unclosed braces), building, round
  trips (every template, and every sequence of three picker parts), edits,
  checks, album folders, and the JSON shapes the web reads.
* **Safe names:** the golden table (ADR-0025), and the names beside a song.
* **Cover files** (`jf-plugin-model`, `jf-core`): album folder or beside the
  song; the format's extension; a folder's existing cover kept; a second
  song saves nothing; no cover, no file; Remove Download… and the album's
  cover passing on.
* **Tag selection** (`jf-library`, `jf-core`): converted files get only the
  checked tags; originals untouched with Add Missing Tags off, and gaining
  only what they lack with it on, compared byte for byte; lyrics in ID3v2;
  a file nothing changes in is not written.
* **Settings:** the migration of older settings files.
* **FFI:** both directions, the golden, the C ABI over JSON, and the C#
  contract and binding tests.
* **Jellyfesh Web:** the core's rules mirrored (settings, tags), unit tests
  for the folder and the offers, and Playwright: the picker, the preview,
  the settings kept after a reload, and a download into a chosen folder.
* **The apps' logic tests** (the Linux logic, the macOS draft and words,
  the Windows view model and mapping, the Android model and its FFI check
  against the core) for the picker's state, its edits and the tags.
