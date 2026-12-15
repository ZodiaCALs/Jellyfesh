# ADR-0041: Choose at each download: the Download sheet, Ask Each Time, and the Flatpak's downloads folder

* Status: **Accepted** (the owner's choice of "Choose at each download")
* Date: 2026-12-14
* Amends: ADR-0025 §2 (the Linux default folder and the Flatpak's
  permission) and §5, ADR-0034 §4 (Jellyfesh Web's Download);
  [`../ui.md`](../ui.md) (Download, Settings › Downloads, Allowed
  differences), [`../core-api.md`](../core-api.md) ("Downloads")

## Context

For v0.1.1 the owner asked to "allow customize download path, content
(cover, singer, etc), and quality". Settings › Downloads already has all of
it (ADR-0025, ADR-0034): Folder, Quality, File Names, the tags written, and
the lyrics and cover files. What was missing is choosing them **for one
download**. Asked how, the owner chose **"Choose at each download"**: when
you download, a sheet asks for the folder, the quality and what to include,
with the settings as its defaults.

Two smaller problems came with it:
* Every download used the settings as they were when it started, and a
  download could not go anywhere but the one downloads folder.
* The Linux Flatpak has `--filesystem=xdg-music:ro`, so the default
  downloads folder, `Jellyfesh` in the Music folder, can be neither made nor
  written: downloads fail there until the person chooses another folder.

### Facts checked on 2026-12-14

* **Flatpak** (its sources at `7f83d9ed`, 2026-12-03:
  `doc/flatpak-metadata.xml`, `doc/flatpak-run.xml`,
  `common/flatpak-context.c`, `common/flatpak-exports.c`,
  `tests/test-exports.c`; docs.flatpak.org could not be reached from this
  session):
  * `xdg-music/path` gives a subfolder of the Music folder ("Subdirectories
    of freedesktop.org special directories", since 0.4.13). `:ro` is read
    only; `:rw` (the default) reads and writes; `:create` reads and writes
    and makes the folder when it is missing.
  * `:create` makes the folder on the host, before the sandbox starts
    (`g_mkdir_with_parents (subpath, 0755)`), so a read-only Music folder
    in the sandbox does not stop it.
  * Flatpak sorts what it shares by path before it hands the mounts to
    bubblewrap (`compare_eps`), so a parent is mounted before its children
    and a child's own mount wins: `--ro-bind ~/Music`, then `--bind
    ~/Music/Jellyfesh`. Its test suite checks the same order with a
    `--tmpfs` below a read-only folder.
  * We ran that order through bubblewrap 0.9.0 here: the child folder took
    new folders and files; the parent refused a new file and a deletion.
  * An xdg folder set to the home folder (xdg-user-dirs' way of turning one
    off) or not set at all is skipped, and with it every permission below
    it.
  * Inside the sandbox, Flatpak writes `user-dirs.dirs` with the real path
    of each xdg folder the app may use, so GLib's
    `g_get_user_special_dir (G_USER_DIRECTORY_MUSIC)` names the person's
    Music folder there, whatever its name (`~/音楽`, `~/音乐`, `~/Musik`).
* **The core's default folder on Linux** was `$XDG_MUSIC_DIR/Jellyfesh`
  only where that is an environment variable, which desktops rarely set
  (xdg-user-dirs keeps it in `user-dirs.dirs`). Otherwise it was
  `~/Music/Jellyfesh`, even where the Music folder has another name, as it
  has by default in Japanese and Chinese.
* **UniFFI 0.32.2** reads `#[uniffi(default)]` on an enum variant's field
  (`uniffi_macros::enum_`), so Swift and Kotlin get `choices` as an
  optional argument with a default of `nil` and `null`.

## Decision

### 1. The Download sheet

When the person chooses **Download** on a song, an album or a playlist,
and Ask Each Time is on (§3), a sheet opens before anything downloads. It
starts from Settings › Downloads (`DownloadChoices::from_settings`), and
its rows are, in this order:

1. The title **Download “{name}”**, the song's, album's or playlist's name
   (on macOS, a selection of several songs is "{n} songs").
2. **Folder**: the folder in use (`DownloadsSnapshot::folder`) with
   **Change…**, which picks another folder for this download.
3. **Quality**: Original, High, Normal, Low, with the notes of Settings.
4. **What to Include**:
   * **Tags**, with Settings' caption: **Add Missing Tags**, then a
     checkbox per tag (Title, Artist, Album, Album Artist, Track Number,
     Disc Number, Year, Genre, Cover, Lyrics). The checkboxes are greyed
     while they change nothing, at Original quality with Add Missing Tags
     off, by the rule Settings uses (ADR-0034 §3);
   * **Lyrics and Cover Files**: **Save .lrc Files** and **Save Cover
     Image**.
5. **File Names**: "Preview: Album Artist/Album/01 Title.flac", the
   template's preview as Settings shows it. The template itself is changed
   only in Settings.
6. **Use These Settings Next Time** (off).
7. **Don't Ask Again** (off). Ticked, it ticks and greys Use These Settings
   Next Time, and says "Later downloads start at once with these settings.
   You can turn Ask Each Time back on in Settings › Downloads."
8. **Cancel** and **Download** (in the desktop apps the default button:
   Return downloads).

**For this download only.** The choices apply to the download Download
starts, and to nothing else: Settings › Downloads stay as they were. A
download keeps its choices until it finishes, across a restart too, and
Try Again uses them again. An album or a playlist uses them for each of its
songs.

**Use These Settings Next Time** makes the choices the settings as well
(the folder only when one was chosen): the next sheet starts from them.

**Don't Ask Again** turns Ask Each Time off, and keeps the choices too.
Without the sheet, later downloads use the settings; if the choices were
not kept, the next download would quietly use something other than what
the person just chose. Someone who wants this one download different and
the sheet gone can untick Don't Ask Again and turn Ask Each Time off in
Settings afterwards.

**A folder chosen for one download** joins the library as the downloads
folder does (ADR-0025 §4): it becomes one of the library's music folders,
so its songs show in the Library, play offline and show the Downloaded mark;
Settings › Library lists it, and Remove Folder… takes it out.

### 2. The core

* `Command::Download { target, choices }`: `Option<Box<DownloadChoices>>`
  in Rust (boxed, so that every command stays the size it was: unboxed, the
  choices made `Command` 40 bytes larger and tripped clippy's
  `large_enum_variant` in an app enum holding a command), a plain optional
  record across the FFI. `None` (Ask Each Time off, or an app without the
  sheet) downloads with the settings as they are when the download starts,
  as before.
* `DownloadChoices { folder, quality, add_missing_tags, tags,
  save_lrc_files, save_cover_image, use_next_time, dont_ask_again }`.
  `folder: None` keeps the settings' folder.
  * `from_settings(settings)`: the sheet's first choices.
  * `applied_to(settings)`: what one download uses. The name template,
    Pause on Metered Connections and Downloads at Once stay the settings'.
  * `settings_after(settings)`: the settings the kept choices make (§1),
    or `None` when they keep nothing or change nothing.
* The core keeps the choices only once the source can download (the same
  checks as before), then queues the download with them, saved and
  published as `SetSettings` would.
* Each queued download keeps its choices in `downloads.json` (entries from
  before have none and follow the settings). A failed download asked again
  takes the new choices; if they differ, its partial file goes and it is
  named afresh. One already queued, running or finished keeps its own.
* `DownloadSettings::ask_each_time` (§3).

### 3. Ask Each Time

Settings › Downloads gains **Ask Each Time**, first in its Folder group:
"Choose the folder, quality and what to include each time you download."
(Jellyfesh Web: "Choose the folder and what to include each time you
download."; Android: "Choose the quality and what to include each time you
download."). Off, Download starts at once with the settings, as in
v0.1.0.

**On by default**, and for settings saved before it existed:
* The owner chose "Choose at each download": asking is the feature.
* Without the sheet, nobody learns that one download can go elsewhere or
  include something else.
* People upgrading from v0.1.0 see the sheet once, already filled in with
  their own settings, with Don't Ask Again right there: one more click for
  that download, and none after it if they tick it.
* On a desktop, Return downloads with what the sheet shows, so the extra
  step costs one key.

The core keeps the setting; each app decides whether to show the sheet
(its logic layer, tested).

### 4. Each app

* **macOS, Windows, Linux:** the whole sheet. In the Mac App Store build
  (sandboxed), a folder chosen in the sheet is kept with a
  security-scoped bookmark among the music folders (it becomes one, §1), so
  a download that resumes after a relaunch can still write there.
* **Android:** the folder is Music/Jellyfesh in shared storage, as in
  Settings (ADR-0025 §2: the core writes there by path, with no all-files
  access): the sheet shows it without Change…. The rest is the same. On
  Android 8 and 9 the storage question still comes before the download,
  after the sheet.
* **Jellyfesh Web** (ADR-0034 §4) saves original files one song at a
  time, so its sheet has the Folder, What to Include and File Names, and
  no Quality:
  * Folder: the chosen folder or "Your browser’s downloads", with
    **Change…** (or **Choose Folder…**) and **Use Browser Downloads**
    where the browser can save into a folder (Chrome and Edge on a
    computer). A folder chosen there is used for this download, and kept
    (in IndexedDB) only with Use These Settings Next Time or Don't Ask
    Again. Elsewhere the row says the browser's downloads are used, as
    Settings does.
  * Without a folder, the preview is the template's last part, as
    Settings says ("Without a folder, only the part after the last / names
    the file.").
  * The tags' checkboxes are greyed while Add Missing Tags is off (the web
    saves originals only).
  * `WebDownloadSettings::ask_each_time`, on by default; the sheet's
    choices go into `download_plan` as the settings of that download.
  * The permission prompt for a kept folder still comes during the
    Download click (now the sheet's), before anything is fetched.

### 5. The Linux Flatpak's downloads folder

* The manifest adds `--filesystem=xdg-music/Jellyfesh:create`: Flatpak makes
  `Jellyfesh` in the Music folder, and the app may write there and only
  there. `--filesystem=xdg-music:ro` stays, so the rest of the Music folder
  stays read-only (the library still reads it).
* The Linux app passes `Config::downloads_dir` as GLib's Music folder
  joined with `Jellyfesh` (`logic::downloads::default_folder`), so the
  folder the core uses is the one the Flatpak makes writable, under the
  Music folder's own name. Outside the Flatpak it is the folder ADR-0025
  §2 always meant (`$XDG_MUSIC_DIR/Jellyfesh`). Downloads made before stay
  where they are.
* Where the Music folder is turned off (set to the home folder) or not
  set, Flatpak shares nothing below it: downloads need a folder chosen with
  Change…, which the file chooser portal makes writable.
* Documented in [`../linux.md`](../linux.md).

### 6. Words

New strings, in English, ja, zh-Hans and zh-Hant in every app
([`../translations.md`](../translations.md), "Choose at each download
(v0.1.1, ADR-0041)"): Download “{name}”, What to Include, Use These
Settings Next Time, Don't Ask Again, its note, Ask Each Time and its three
captions. Everything else in the sheet already had its words in Settings ›
Downloads.

## Consequences

* **FFI contract change:** `Command::Download` gains `choices` (Swift and
  Kotlin default `nil`/`null`; C# `Choices = null`; JSON without it reads as
  `None`); new record `DownloadChoices`; `DownloadSettings::ask_each_time`
  (`#[uniffi(default = true)]`, C# `AskEachTime = true`). The golden and the
  apps' mappings change with them.
* Downloads take one more step by default; Don't Ask Again and Ask Each
  Time take it away.
* A folder chosen in the sheet becomes a music folder of the library.
* The Flatpak can write one folder in the Music folder.

## Tests

* **Core** (`jf-core`): the choices' defaults, what one download uses,
  what is kept with Use These Settings Next Time and Don't Ask Again;
  settings saved before Ask Each Time read it as on; the queue keeps each
  download's choices across a restart, and a failed download asked again
  takes new ones; and a download over a local HTTP server into another
  folder at another quality with a cover file, the settings untouched, that
  folder joining the library, then the choices kept.
* **FFI:** both directions, a command without choices, settings without
  `ask_each_time`, and the golden.
* **Apps' logic** (Linux, Android, the Windows view model, the macOS store,
  the web's `src/lib`): whether Download asks, the sheet's first choices,
  the greyed tags, Don't Ask Again ticking Use These Settings Next Time, the
  command or the web's plan the sheet sends; the Linux default folder.
* **Jellyfesh Web:** Playwright, the downloads spec: the sheet opens with
  the settings, a choice applies to that download only, and Don't Ask Again
  stops the sheet.
