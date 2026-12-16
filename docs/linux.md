# The Linux app (v0.1.1)

Jellyfesh for Linux is a GTK 4 and libadwaita app in Rust over the core
facade (`platforms/linux`, the crate `jellyfesh-gtk`; ADR-0001, ADR-0006),
with the same places, words and layout as the other apps (docs/ui.md). Its
view logic is plain Rust in `src/logic/`, unit-tested on every platform; the
GTK code in `src/ui/` only turns its results into widgets.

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
org.jellyfesh.Jellyfesh` removes it, and `--delete-data` its data too.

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

## The welcome guide

At the first launch while the core's `welcome_seen` is off, the app opens its
welcome guide over the window (docs/ui.md, "Welcome Guide"): the executable's
path, or in the Flatpak the app's folder on the host (`/.flatpak-info`'s
`app-path`), what is free, Jellyfesh Pro, privacy in short and the legal
links. `logic::welcome` decides what it says; Settings › About › Welcome
Guide… opens it again.
