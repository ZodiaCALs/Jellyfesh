# The Linux app

GTK 4 and libadwaita in Rust (`platforms/linux`, the crate `jellyfesh-gtk`),
on the core directly (no FFI; ADR-0001, ADR-0006). It runs on GTK 4.14 and
libadwaita 1.5 or later; the release builds a Flatpak on the GNOME 51
runtime and, from v0.1.1, a tarball with a guided installer (ADR-0042). Its
view logic is plain Rust in `src/logic/`, unit-tested on every platform; the
GTK code in `src/ui/` only turns its results into widgets. The interface is
[`ui.md`](ui.md)'s.

## Build and run

Needs GTK 4.14 or later, libadwaita 1.5 or later, the ALSA headers, gettext
(the translations), CMake and libclang (whisper.cpp for on-device AI Lyrics):
on Ubuntu 24.04, `sudo apt install libgtk-4-dev libadwaita-1-dev libasound2-dev
gettext cmake libclang-dev`.

```bash
cargo run --release -p jellyfesh-gtk      # the app
cargo test -p jellyfesh-gtk               # its logic tests
platforms/linux/po/update.sh              # the translation template from the sources
```

Data lives in `$XDG_DATA_HOME/jellyfesh` (`~/.local/share/jellyfesh`), artwork
and backdrops in `$XDG_CACHE_HOME/jellyfesh` (`~/.cache/jellyfesh`);
`JF_DATA_DIR` and `JF_CACHE_DIR` move them. The Flatpak keeps both under
`~/.var/app/org.jellyfesh.Jellyfesh/`.

Look at a change on X11 and on Wayland (`GDK_BACKEND=x11` or `wayland`): only X11
places windows. Without a desktop, `weston --backend=x11 --renderer=pixman` is a
Wayland desktop in a window under Xvfb.

* **The text size** (`gtk-xft-dpi`) comes from the desktop's settings on Wayland,
  through the portal or GNOME's schemas, and a plain compositor may have neither.
  libadwaita counts columns and breakpoints in it, so `style::know_text_size`
  sets GTK's usual one where none is known.
* **The renderer** is GTK's choice, and on 4.14 they differ: `GSK_RENDERER=ngl`
  is what a graphics card gets, `gl` what a virtual machine without one gets (and
  Xvfb). Look at drawing in both.
  * Up to 4.14.5 (Ubuntu 24.04 has it) `ngl` draws a tinted shadow as a glow:
    `style::meet_renderer` makes the shadows black there.
  * `gl` cuts wide shadows into blocks (`logic::tokens_css`, `DRAWN`), and drew a
    cover's picture square when a part of it was drawn again (`widgets::art`).
* **Customize's Text Size** (`src/logic/look.rs`) reaches every text: the tokens'
  sizes, the sheets' own in px (written `font-size: 13px`), and what has none,
  which is the desktop's or libadwaita's, in a sheet of its own below the app's.
  Look at a new page at 130 % in a window 360 px wide.
* **Names start where their line does** in every script: `rows::from_the_start`. In
  a label wider than its words GTK sets words written from right to left at the
  far end.

## Buttons

One shape and one size for each kind, as [`ui.md`](ui.md), "Buttons (v0.1.2)",
gives them. A view takes a kind from `src/ui/widgets/buttons.rs` and never sets
a size; `data/css/style.css`, "Buttons", draws them all.

| Kind | Made with |
| --- | --- |
| Button on a card, a sheet, a settings row | `gtk::Button::with_label`: GTK's own class `text-button` is enough |
| … on a page itself (Mist, with its edge) | `page_pill`, or `pill` with a glyph before the words |
| … in a row, a notice, a heading | `small_pill` |
| Icon button | `icon`, `icon_menu`, `icon_toggle` with a `Circle`: `Stage` 44, `Bar` 40, `Page` 36, `Heart` 32, `Small` 28 |
| Choices side by side | the classes `segmented` and `segment`; `pages::pill_tabs` for a page's tabs, `pages::tabs_track` where they may have to scroll |
| A choice from a list, in a settings row | `prefs::choice` makes a combo row's value the capsule with its chevron |
| A choice in a popover of the app's own | `menu_row` |

* The app's rules go by GTK's own classes, so what libadwaita draws in the
  window has them too: its questions' answers, a spin row's − and +, a toast's
  Cancel. Menus are the toolkit's.
* **A glyph's box is a third larger than the icon it shows**: the glyphs fill 18
  of their 24 units, so an 18 px icon is a `Glyph` of 24. `Circle::glyph` has
  the boxes.
* **What a finger hits is 44 px** in the phone layout, while the shape keeps its
  size: a clear border that the fill leaves out and a negative margin takes back
  from the layout. The border must be as wide on every side: GTK 4.14 takes a
  border's top width from the corner's width and its side width from the corner's
  height.
* The tests in `buttons.rs` hold the sheet to the design's numbers.

## Page layouts (v0.1.2, ADR-0050)

Settings › Appearance › Layout: where the places are in a window 761 px or
wider (`Settings::navigation`), and how Home is laid out
(`Settings::home_layout`). Both are tried looks.

* **`src/ui/navigation.rs`** has the three views of the places: the sidebar
  panel, the Icon Rail (the same panel, icons alone) and the Top Bar
  (`topbar.rs`). The window keeps one of them in a bin beside or above the
  pages; the phone layout hides the bin. `logic/nav.rs` has the places, their
  order and how the bar shares its width.
* **The Top Bar** is a `GtkWindowHandle`, so it moves the window, with
  `GtkWindowControls` at both ends: the desktop's setting says which has the
  buttons. The pages' header bars then have only their own (Back, Sort,
  Refresh) and go when they have none.
* **One search field.** The bar's and Search's own hold the same words
  (`pages/search.rs`), and only the bar's shows: typing in it opens Search.
  Ctrl+F puts the focus in it, Escape clears it, and again goes back.
* In the narrowest windows that have the bar (761 to about 860 px with three
  window buttons) the field gets less than its 200 px.
* **Compact Home**: `widgets/compactgrid.rs`, laid out by `layout::CompactGrid`.
* To try one from a script: `gapplication action org.jellyfesh.Jellyfesh command
  "'navigation:top-bar'"` (`sidebar`, `rail`), `"'home-layout:compact'"`.

## Long lists (v0.2.0)

Songs, a playlist, a source's liked songs and Albums are GTK's list and grid views,
which keep some two hundred rows around what they show. What one row costs decides how
they scroll.

* **A row makes and fills itself when it is seen** (`src/ui/rows.rs`, `cards.rs`): GTK
  maps a row as it comes into view. The others are filled when there is time between two
  frames (`later.rs`), so they have their words and covers by then.
* **Nothing a row shows makes it ask for other room.** It places its parts itself
  (`logic::rows::place_row`), and its words are `widgets::textcell::TextCell`s: a
  `GtkLabel` whose text changes has every widget around it measured again, up to the
  window. A row without words yet is as high as one with them.
* **No rule looks at the `:hover` of a row, a card or anything around one.** When the
  pointer goes from one widget to another, which it does in every frame while a list
  scrolls under it, GTK takes the hover from the whole window and gives it back, and
  works out again the style of every node for which some rule looks at an ancestor's
  hover. What shows while the pointer or the keyboard is on a row or a card has the class
  `pointed`, which the row gives it, and is made only then (Play, More). For the same
  reason rows and cards have node names of their own: libadwaita's rules for `box` look at
  a hover too, and GTK counts a rule for every node that its last part fits.
* **What was only scrolled past is not loaded**: pages wait their turn, two at a time,
  and are asked for only while somebody looks at them (`logic::paging::Pages::next`); a
  row that shows another song drops its cover's `Ticket` (`thumbs.rs`), which takes the
  request back, from the core too.
* **Measure it** with `tools/perf/linux.py BINARY --only places,scroll` (its header says
  what it needs), two builds one after the other. On a machine without a graphics card,
  after a visit to every page, main thread, in ms a frame:

  | | 40 px a frame | 400 px a frame | the scrollbar |
  | --- | --- | --- | --- |
  | Songs, 50 000 | 12.9 → 5.1 | 31.2 → 7.3 | 40.0 → 7.2 |
  | a playlist of 5 000 | 13.9 → 5.1 | 37.9 → 8.8 | 32.3 → 6.8 |
  | Albums | 8.7 → 4.8 | 33.9 → 8.5 | 18.6 → 6.0 |

  The first number of each pair is from just before the rows were made this way. v0.1.2
  has no `fling`; with the same pointer on the wheel and on the scrollbar, a frame of it
  cost 28 to 34 and 33 to 35 ms in Songs (now 3 to 4 and 6), 47 to 56 and 29 to 32 in
  the playlist (4 and 7), 21 to 25 and 24 to 25 in Albums (5 and 6), and its rows were
  still empty when the scrollbar stopped.

## Movement (v0.2.0, ADR-0056)

`src/logic/motion.rs` says what each movement of [`ui.md`](ui.md) is for a level
(Lively, Calm, fades, none), tested against `tests/contract/movement.json`. A view asks
it, and has no number of its own.

* **Nothing is laid out for a movement.** `widgets/motion.rs` draws the finished picture
  of something through another transform: `MotionBin` around a child, `Mover` in a widget
  that draws itself (rows, covers). The child is in its place from the first frame and
  takes clicks there. GTK throws a widget's own picture away, and those of everything
  around it, as soon as anything in it is drawn again, so the bin keeps one.
* `flight.rs` has the covers that fly from a page to the next and the pictures of what
  closes; `popups.rs` opens and closes the toolkit's menus, sheets and notices at once and
  lets them grow by the stylesheet; `rowmoves.rs` lets rows come one after another and
  make room.
* What the stylesheet moves (held down, pointed at) is in a sheet of its own over the
  others (`motion::css`): a transition that another sheet gives the same button does not
  count.
* **A spring in the stylesheet** is a curve that passes its end only in a transition. What
  opens has keyframes, and those go along the spring in steps of even time
  (`motion::keyframes`): GTK divides by zero where the curve of an animation is below 0 or
  above 1, what opens is then infinitely large, and the GL renderer ends the app.
* **Look at it**: a picture at rest shows nothing. `JELLYFESH_SLOW=10` makes a debug build
  take ten times as long for every movement: take some pictures a second and put them side
  by side.
* libadwaita moves its sheets at a phone's width, its expander rows and its switches, and
  GTK shows tooltips at once.

## The lyrics' menu, and words one by one (v0.2.0, ADR-0059)

* `src/ui/lyricslook.rs` makes the rows once, for Settings and for the menu (`Place`). The
  menu opens over the artwork where it would cover the lyrics, and is a low sheet without
  dimming at a phone's width, where Show Translations leaves the top bar for it.
* The lyrics' font, weight and colour are a sheet of their own
  (`logic::look::lyrics_css`), so choosing one does not make the app's again.
* Words light, rise and swell from the time alone (`logic/words.rs`). `LyricLine` draws
  the current line's words apart, from the glyphs of its one layout: no line is laid out
  again, and the others are drawn as ever.
* A word half sung fades by its colour's alpha: the older `gl` renderer does not fade a
  mask inside an opacity group.

## Language and network (v0.2.0, ADR-0055, [`proxy.md`](proxy.md))

* Another language needs a start: GLib, GTK and Pango read it once. `i18n::restart` does
  it in place, in the Flatpak too, and opens the page that was open.
* The desktop's proxies are GIO's answer for each address (`src/ui/proxy.rs`), which runs
  a PAC script and asks the portal in the Flatpak.

## Accounts and on-device models (v0.2.0, [`accounts.md`](accounts.md), [`models.md`](models.md))

* `logic/account.rs` says what Settings and the sheets show, `src/ui/account.rs` has them.
  A password is in its field and in the command, nowhere else.
* To look at a state that is hard to come by, in a debug build, with the action `command`:
  `"'pretend-account:on,devices'"`. Its parts: `none`, `on`, `ends`, `temporary`, `no-pro`,
  `checking`, `unchecked`, `paused`, `expired`, `signed-out`, `code`, `devices`, `limit`,
  `wrong`, `tries`, `no-server`, `signing-in`, `making`, `loading`, `with-code`, `closed`,
  `open`. `sign-in:NAME` and `your-account:` open the sheets.
* To try it with the real server: `npm run build:nas` in `server/pro`, a list of codes
  signed with the tests' key that names the server
  (`platforms/web/tests/mock/procodes.mjs` has one), and a build of the app with that key
  and the list's address (`JF_LICENCE_PUBLIC_KEYS`, `JF_PRO_CODES_URL`).
* The rows of the models (`src/ui/modelrows.rs`) are made once and follow the core, so the
  list stays as it is while one downloads.

## The mini player (v0.1.2, ADR-0049)

A window of its own (`src/ui/miniwindow.rs`), drawn at the lengths the core has
for it (`LookSnapshot::mini_window`) by `widgets/miniview.rs`, whose parts
`logic/miniwindow.rs` places. Its shape is drawn: the window itself is clear.

* **On X11** the app places its windows (`src/ui/x11.rs`, with x11rb beside
  GTK): the mini player opens where it was (`mini-player-place` in the data
  folder), every edge can be dragged, and it hides at the screen's edge
  (`src/ui/miniedge.rs`). Moving it is the window manager's, which keeps the
  pointer meanwhile and says nothing when it lets go: the app looks every 60 ms
  whether the button is up.
  * Hidden, the window is as good as clear and takes no clicks: some window
    managers keep a strip of every window on the screen.
  * It counts as used by the keyboard, and does not hide, while its focus ring
    shows; a click alone, which also makes it the active window, does not keep
    it.
  * Without a compositor the window is cut to its outline (the SHAPE
    extension), without smooth edges.
  * A place on a display that is gone or smaller now is forgotten, when the window
    opens and while it is open: pushed to the edge of another it would hide there.
    `xrandr --newmode`, `--addmode` and `--output screen --mode` make Xvfb's
    smaller.
* **On Wayland** no app can place its windows or keep one above the others: the
  desktop chooses where it opens, only the right and bottom edges can be dragged,
  and Hide at the Screen's Edge and the switch Keep on Top are not offered.
  * **Keep on Top…**, beside Close and first in the window's menu, opens the
    desktop's window menu where the desktop has one (`logic::miniwindow::on_top`):
    GTK knows it from 4.20 on, and before that the desktop's name says it.
  * GNOME opens its menu only for the last press, and while the pointer is on that
    window itself. So this choice is beside the pointer, the app asks once its own
    menu is gone, and Settings, which is another window, has no row for it. Asked
    for from the keyboard there is no press, and the choice is grey.
  * To try it, `kwin_wayland --x11-display` in a window under Xvfb has the menu
    (`XDG_CURRENT_DESKTOP=KDE` for the app); Weston has none.
* To picture one from a script: `"'mini-player-look:cover capsule large'"` with
  the action `command`.

## Shortcut keys (v0.1.2, ADR-0052)

[`shortcut-keys.md`](shortcut-keys.md) has the contract. The app has no table of
keys: `src/ui/keys.rs` reads each press as a `PressedKey`, asks the core which
command it is for (`Core::shortcut_for`), and does it. The main window has every
command, the mini player's the music's and its own.

* **Two controllers on the window**, one in the capture phase and one in the
  bubble phase. Keys with Ctrl, Alt or Super, F keys and the arrows with Shift
  are the app's first; Escape and the characters only when the focused control
  left them.
* **Space** is the focused control's only when the keyboard moved the focus there
  (`src/logic/keys.rs`): GTK gives the focus to what is clicked too, and after a
  click on Shuffle Space plays and pauses. Whether the focus ring shows is no
  answer: GTK hides it after three seconds. Menus and dialogs keep their Space. A
  row of a `ListView` does not: GTK takes it to select the row, and nothing is
  selected.
* **GTK does not say that a press repeats**, so the codes of the keys held are
  kept until they are let go of or the window is left. A held Space plays or
  pauses once, also when it presses the focused play button; the volume and the
  skips go on.
* **Under a dialog** no key turns to another page, and Back closes the dialog.
* **The application's accelerators** (`ui::mod`, `set_accels_for_action`) are only
  what nobody records: Ctrl+?, Ctrl+Q, Ctrl+W and the media keys. A menu item
  shows its key by the `accel` attribute (`shortcuts::accelerator`), from the look.
* **Customize's rows** (`src/ui/shortcuts.rs`): while one listens, the capture
  controller gives it every press and nothing else hears it, Ctrl+Q and the media
  keys included. It stops with a click elsewhere, when its focus or the window's
  goes, and when the page is left. The other rows ask the core again after every
  change of the form's settings, tried ones too.

## The lyrics (v0.1.2, ADR-0051)

* **Which line is the current one**, in the pauses too, is the core's
  (`LyricTimeline::place`), and so is what a line without text is (`LineKind`):
  dots in a pause the lyrics mark, else not shown. `src/ui/nowplaying/lyrics.rs`
  only colours the lines; the player bar, the mini player, the line under the cover
  and Desktop Lyrics share `src/ui/lyricsbar.rs`.
* **A line has one Pango layout** (`widgets/lyricline.rs`), made for its width and
  its font and never for its state. What is sung is the same layout drawn again in
  the sung colour through a clip, so nothing moves while a line is sung.
* **A timed line is a button** around its words: a click anywhere on it, or Enter,
  seeks there and plays. A press that moves is a scroll or a drag. The lines take
  one stop of the Tab key, at the current line, and Up and Down go from one to the
  next, which pauses following as scrolling by hand does.
* **Gradual Change** (`Settings::lyrics_gradual`, a tried look): the classes
  `gradual` and `still` on the column give the colours' time (style.css), the
  sung part's soft edge is a gradient mask on the current word alone
  (`logic::sweep::soft_spans`), and the pane's ends fade by a mask around the
  whole pane (`widgets/fade.rs`). A line too tall for its place at 38 % begins
  where the fade ends (`logic::lyrics::scroll_target`).
* With reduced motion the whole line lights at once and the lines jump.

## The opening animation (v0.1.2, ADR-0047)

`src/ui/opening.rs` is one widget over everything in the window, drawn as GSK
paths and gradients from the tokens (`jf_tokens::opening`), so it is sharp at
every scale; `logic::opening` says how it looks at each moment.

* The window is built after the core has started, so the settings are known: the
  app keeps no copy of them for the animation.
* It goes by the window's frame clock and starts with the first frame that comes
  soon after the one before: a window's first frames take long. What a slow frame
  takes later is not cut from it, up to half a second in all
  (`logic::opening::Pace`).
* A click on it is taken, and what comes after it goes to the window. Keys are only
  watched, in the capture phase.
* With the system's animations off, or Reduce Motion and Transparency, the finished
  icon fades in and out.
* The name's letters are the brand's artwork (`design/brand/wordmark/type-*.svg`),
  made at the size and scale they are shown at.

## The Flatpak's permissions

`platforms/linux/packaging/org.jellyfesh.Jellyfesh.json` asks for:

| Permission | Why |
| --- | --- |
| `--share=network` | sources, covers, lyrics, plugin updates |
| `--share=ipc`, `--socket=wayland`, `--socket=fallback-x11`, `--device=dri` | the window, drawn with the GPU |
| `--socket=pulseaudio` | sound (PipeWire answers it too) |
| `--filesystem=xdg-music:ro` | the Music folder, read only: the library reads it |
| `--filesystem=xdg-music/Jellyfesh:create` | the downloads folder, read and write (v0.1.1, below) |
| `--own-name=org.mpris.MediaPlayer2.Jellyfesh` | MPRIS, for the desktop's media controls |
| `--talk-name=org.freedesktop.secrets` | sign-ins in the Secret Service (ADR-0015) |

Any other folder (a music folder elsewhere, or a downloads folder chosen
with Change…) comes through the file chooser portal, which makes the folder
the person picks available to the app, read and write, and keeps it so
across restarts.

### The downloads folder (v0.1.1, ADR-0041 §5)

Until v0.1.0 the Flatpak could only read the Music folder, so the default
downloads folder, `Jellyfesh` in it, could be neither made nor written, and
downloads failed until the person chose another folder.

* **`--filesystem=xdg-music/Jellyfesh:create`** gives that one folder,
  read and write, and makes it when it is missing. The rest of the Music
  folder stays read only.
* **How it works** (Flatpak's own sources, checked on 2026-12-14; see
  ADR-0041 for the details):
  * `xdg-music/<path>` is a folder below the Music folder; `:create`
    reads, writes and makes the folder;
  * Flatpak makes it on the host before the sandbox starts, so the
    read-only Music folder above it does not get in the way;
  * it mounts what it shares in path order, parents first, so the folder's
    own read-write mount covers the read-only one from the Music folder.
* **Which folder.** The app asks GLib for the Music folder
  (`user-dirs.dirs`; Flatpak writes the real path into the sandbox's copy)
  and downloads to `Jellyfesh` in it (`logic::downloads::default_folder`),
  whatever the Music folder is called (`~/音楽`, `~/音乐`, `~/Musik`). Before
  v0.1.1 the core used `~/Music/Jellyfesh` unless `XDG_MUSIC_DIR` was set
  in the environment; downloads made there stay where they are, and the
  folder stays in the library.
* **No Music folder.** Where xdg-user-dirs turns the Music folder off (it
  is set to the home folder) or it is not set, Flatpak skips both
  permissions: choose a downloads folder in Settings › Downloads (or in
  the Download sheet), and the portal makes it writable.
* **Check it** on an installed Flatpak: `flatpak info --show-permissions
  org.jellyfesh.Jellyfesh` lists `xdg-music:ro` and
  `xdg-music/Jellyfesh:create` under `filesystems`. Someone who wants less
  can take the folder away with `flatpak override --user
  --nofilesystem=xdg-music/Jellyfesh org.jellyfesh.Jellyfesh`, then choose a
  downloads folder through the portal.

## Packaging (`platforms/linux/packaging/`)

**`install.sh`** installs the app into a prefix, as the Flatpak build and the
tarball both use it:

```bash
platforms/linux/packaging/install.sh --binary target/release/jellyfesh --prefix /usr/local [--destdir DIR]
```

| Installed | From |
| --- | --- |
| `bin/jellyfesh` | the binary |
| `share/applications/org.jellyfesh.Jellyfesh.desktop` | `data/` |
| `share/metainfo/org.jellyfesh.Jellyfesh.metainfo.xml` | `data/` (AppStream) |
| `share/icons/hicolor/{scalable,symbolic}/apps/` | `data/icons/` |
| `share/locale/<language>/LC_MESSAGES/jellyfesh.mo` | `po/*.po` (with msgfmt) |
| `share/org.jellyfesh.Jellyfesh/plugins/*.jfpkg` | `dist/plugins/` (`plugins/release.sh`) |
| `share/doc/jellyfesh/THIRD_PARTY_NOTICES.md` | the repository's root, when it is there |

The app finds its files next to its binary (`<prefix>/bin/jellyfesh` →
`<prefix>/share/...`). From v0.1.1 the bundled plugins are in
`share/org.jellyfesh.Jellyfesh/plugins` (they were in `share/jellyfesh/plugins`):
under the prefix `~/.local`, `share/jellyfesh` is the core's own data folder,
whose `plugins` folder holds the installed plugins (ADR-0042 §3).

**The Flatpak**, `Jellyfesh-<version>-Linux.flatpak`, is built by the release
workflow from `org.jellyfesh.Jellyfesh.json` (the GNOME 51 runtime, which
`flatpak install --user` fetches from Flathub). Flatpak decides where it goes
(`~/.local/share/flatpak` for `--user`); `flatpak uninstall
org.jellyfesh.Jellyfesh` removes it, and `--delete-data` its data too. The
translations stay in the app (`separate-locales` is off in the manifest):
flatpak-builder otherwise moves them into an extension of their own,
`org.jellyfesh.Jellyfesh.Locale`, which a bundle does not carry, so the Flatpaks
up to v0.1.2 were in English only.

**The tarball**, `Jellyfesh-<version>-Linux-x86_64.tar.gz` (v0.1.1,
ADR-0042), is built by `make-tarball.sh` on Ubuntu 24.04 in the release
workflow's `linux-tarball` job:

```text
Jellyfesh-<version>-Linux-x86_64/
  install.sh   the guided installer (tarball/install.sh)
  README.txt   the guide in English, Japanese and both Chinese, with the version and the glibc
  guide/       what install.sh shows, one file per language (en, ja, zh_CN, zh_TW)
  files/       the prefix tree install.sh above makes
```

`./install.sh` shows the guide in the terminal's language (`LC_ALL`,
`LC_MESSAGES` or `LANG`: Japanese, Simplified or Traditional Chinese, else
English), then asks where to install:

1. for you only: `~/.local` (the default, no password);
2. for everyone on this computer: `/usr/local`, with sudo;
3. another folder, such as `~/Applications/jellyfesh` or `/opt/jellyfesh`.

`--prefix DIR` (or `--system` for `/usr/local`) installs without asking, and
`--yes`, or no terminal to ask in, takes `~/.local`. It uses sudo whenever the
folder is not writable. It copies `files/`, points the menu entry's `Exec` at
the installed binary (the prefix's `bin` may not be on `PATH`), and, when the
prefix's `share` is not one of the XDG data folders, adds a menu entry with
absolute `Exec` and `Icon` paths to `~/.local/share/applications` (or, for an
install for everyone, `/usr/local/share/applications`). Desktop and icon caches
are refreshed only where they already exist, so an uninstall leaves nothing
behind. A folder whose path has quotes, backslashes, `$`, a backtick, `%` or a
line break is refused (a menu entry's `Exec` cannot carry them plainly).

It then writes `<prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh`, which
removes every file it installed and every folder it made, never the settings
and library. Running `install.sh` again into the same prefix runs the earlier
version's uninstall script first, so an update leaves no stale files.

**What the binary needs.** It is built against Ubuntu 24.04's GTK 4.14 and
libadwaita 1.5, the oldest the app supports, and links ALSA (`libasound`),
libstdc++ (whisper.cpp) and glibc: `make-tarball.sh` reads the newest glibc
symbol version the binary needs with `objdump -T` (leaving out weak symbols,
which are looked up when it runs) and writes it into the README and the guide,
and prints the libraries the binary needs. The packages: `libgtk-4-1
libadwaita-1-0 libasound2t64` on Ubuntu 24.04 and Debian 13, `gtk4 libadwaita
alsa-lib` on Fedora 40 or later and on Arch. Sign-ins are kept by the
desktop's Secret Service (GNOME Keyring or KWallet).

**Tests.** `test-tarball.sh [TARBALL]` installs a tarball with `HOME` in a
temporary folder: into `~/.local` with no terminal, again over it, then the
uninstall script, which must leave only the person's own files; then into a
folder with a space in its path (the menu entry goes into
`~/.local/share/applications`); and it checks that a folder with a quote in
its path is refused. CI runs it on a tarball made from a stand-in binary and
stand-in plugins, the release on the real one.

## What opens by itself

`src/ui/byitself.rs` opens one sheet at a time over the window, in the order of
`logic::byitself`, never over the opening animation or a dialog that is open:

1. **The welcome guide** (`src/ui/welcome.rs`), at the first launch while the
   core's `welcome_seen` is off (docs/ui.md, "Welcome Guide"): the executable's
   path, or in the Flatpak the app's folder on the host (`/.flatpak-info`'s
   `app-path`), what is free, Jellyfesh Pro, privacy in short and the legal
   links. `logic::welcome` decides what it says; Settings › About › Welcome
   Guide… opens it again.
2. **The plugin guide** (`src/ui/pluginguide.rs`, ADR-0048), while
   `plugin_guide_seen` is off. Its lists are the ones of Settings
   (`sources_ui::{preset_row, unofficial_switch}`), so they do and say the same.
   Plugin Guide… in Settings › Sources, Extensions and About opens it again.
3. **Sign In This Device** (`src/ui/prosignin.rs`, ADR-0054;
   [`sign-in-this-device.md`](sign-in-this-device.md)), while the core says that
   the person has not seen the offer. Settings › Extensions and the Pro sheet
   open it again.

A test run that wants none of them sets `welcome_seen` and `plugin_guide_seen` in
its data folder's settings.
