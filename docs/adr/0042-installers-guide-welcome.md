# ADR-0042: Installers that let you choose where, an installation guide, and a first-launch welcome

* Status: **Accepted**
* Date: 2026-12-16
* Amends: ADR-0016 (channels and builds: the macOS installer package and the
  Linux tarball join the release files), ADR-0021 §6 and §7 (the legal texts
  are also linked from the installers and the welcome guide, and accepted
  nowhere until final; the installer package's own signing identity); keeps
  ADR-0033 §1 (every direct download includes the unofficial plugins)
* Amended: 2026-12-19, with ADR-0043 §8 (builds made with the Pro server
  say so in the welcome guide and the installers' guides, §1 and §2)
* Amended: 2026-12-21, v0.1.1 hotfix (§3, Windows Setup): the destination
  page shows at an update too, so the folder can be changed after the first
  install ("still cant choose the folder")

## Context

For v0.1.1 the owner asked: "allow users to choose the installation path for
each platform, add a installation guide to show the path, legal information,
pro claims, etc", and answered the questions that followed:

* **Mac: both.** An installer package whose steps show the guide and let the
  person choose where Jellyfesh goes (for them only, for all users, or a
  folder through Customize), and the disk image too, with the guide in its
  window and a Read Me. The package is signed with a Developer ID Installer
  certificate when one is given, and notarized as the disk image is.
* **Windows:** the destination page on, for just the person or for all users,
  the guide before it, the path on the Ready page, the guide translated into
  Setup's languages.
* **Linux:** a tarball besides the Flatpak, whose install script shows the
  guide, asks where to install (`~/.local`, or `/usr/local` with sudo), adds
  the menu entry, icons and metainfo, and writes an uninstall script; the
  system packages and the glibc documented.
* **Android:** `installLocation="auto"`.
* **A first-launch welcome in every app**, shown once and reopenable from
  Settings › About, with where Jellyfesh is installed, what is free, what
  Jellyfesh Pro adds and how it is unlocked, privacy in short, and the legal
  links. Whether it has been seen is a core setting, so all apps behave alike.
* **Legal texts: "links only until final."** `legal/*.md` are drafts with
  blanks awaiting a lawyer: link to the website's legal pages, never show them
  as an agreement to accept, add no licence step.

What was checked (2026-12-15/16, V: read in a primary source):

* Inno Setup's documentation in its repository (`jrsoftware/issrc`, the 7.2
  development line; jrsoftware.org was out of reach): `DisableDirPage`
  (`auto` shows the page unless a previous installation is found),
  `PrivilegesRequiredOverridesAllowed=dialog` (a suppressible dialog chooses
  the install mode from the script's default, and allows `/ALLUSERS` and
  `/CURRENTUSER`), `UsePreviousPrivileges` and `UsePreviousAppDir` (on by
  default), `AlwaysShowDirOnReadyPage`, `InfoBeforeFile` per language in
  `[Languages]` (UTF-8 with or without a BOM since 6.3), `NextButtonClick`
  (also called in silent installs, which then end), `PrepareToInstall`
  (a returned message stops Setup, exit code 7), `UpdateReadyMemo`, Check
  functions with `ExpandConstant`, and `postinstall` running as the original
  user by default. Inno Setup 7.0 made Simplified and Traditional Chinese
  official translations; the release runner's compiler is Inno Setup 6.7.1. (V)
* Apple's Distribution XML Reference: `domains` (`enable_currentUserHome`
  installs as the user, never writing outside the home folder;
  `enable_localSystem`), `choice` `customLocation` ("implies the user can
  choose a different location"), `options` `customize`, `welcome`, `readme`,
  `license` and `conclusion` with `mime-type`, and `allowed-os-versions`. (V)
  What the reference leaves open, a macOS runner showed (2026-12-16): with
  `customLocation="/Applications"`, `installer -target
  CurrentUserHomeDirectory` reported the home folder as its base path and
  success, yet left no app in `~/Applications`; without a `customLocation`
  the app lands there. CI and the release install the package both ways and
  check where the app lands (`scripts/test-pkg.sh`).
* Android's "App install location" guide: `auto` lets the system choose and
  the person move the app; private data stays internal; apps installed on the
  card are stopped while it is unmounted, and services are among the features
  the guide advises against on external storage. (V)
* dmgbuild on PyPI: 2.0.0 (2026-11-16) moved to `diskutil`'s image tools;
  1.6.7 (2026-01-15) is the last that makes images with `hdiutil`, with
  ds_store 1.3.3 and mac_alias 2.2.3. Both write Finder's window layout
  themselves, without scripting Finder. (V)

## Decision

### 1. The welcome guide: one core setting, the words in each app

`Settings::welcome_seen` (off by default, and for settings saved before
v0.1.1, which therefore see the guide once after updating) says whether the
guide has been seen. Every app opens the guide at launch while it is off, as
soon as the core's settings are in, and sends the settings with it on when the
guide closes, however it is closed. **Once on, the core keeps it on**: a
`SetSettings` copy made before the guide closed cannot turn it off again. The
FFI carries it (the goldens regenerated; the C#, Kotlin and Swift models map
it), and Jellyfesh Web keeps it in its settings with the core's name and
default. Settings › About › **Welcome Guide…** opens the guide again and
changes nothing.

What the guide says is each app's view logic, with tests: the install path on
desktops (the app bundle on macOS, Setup's folder on Windows, the executable
or the Flatpak's host folder on Linux), Android's SD-card note, the page's
address on the web; and how Pro is unlocked, from the `Pro` slice (free under
Pro Preview; else a code where the build takes codes, the store where it sells
Pro, and in builds sold in no store a line that App Store and Google Play
copies sell Pro in their store and take no code); and what entering a code
sends, from the slice's `signs_in`: the public list's check ("A Pro code is
checked against a public list on GitHub. …"), or in builds made with the
Jellyfesh Pro server (ADR-0043 §8) "If you enter a Jellyfesh Pro code, this
device signs in with the Jellyfesh Pro server, which keeps its details and
your IP address to enforce the code’s device limit. Without a code, nothing is
downloaded." The words are in four languages in each app
(docs/translations.md). Automated runs keep the guide shut: XCTest, Windows'
`--smoke-test` (which opens and closes it as a step), the web's `?e2e` (unless
`&welcome`), the Android screenshot test's fake core.

### 2. One guide for the installers

`tools/release/install_guide.py` writes every installer's guide from one
source in English, Japanese, Simplified and Traditional Chinese: Setup's
information pages, the installer package's Introduction, Read Me and Summary,
the disk image's Read Me, and the tarball's README and the pages its
`install.sh` shows. CI checks them (`--check`). The repository's are the
guides of builds without the Pro server; `release.yml` writes them again with
`--pro-server` before it packs a build made with the server
(`JF_PRO_SERVER_URL`), whose privacy part then says what the apps' welcome
guide says there. The website's `install.html` (four languages) and
`docs/install.md` say the same at more length; the download page and every
release's text link them.

### 3. Each platform's installer

* **Windows Setup:** for the current user by default, or for all users from
  Setup's first dialog; the guide before the folder; the destination page at
  every install (`DisableDirPage=no`), at an update suggesting the folder
  Jellyfesh is in. Another folder there moves Jellyfesh: a copy still running
  from the earlier folder is closed first, after asking
  (`RegisterExtraCloseApplicationsResource`), and the earlier folder is
  removed once the new one holds Jellyfesh (`CurStepChanged`, `ssPostInstall`;
  never when one folder is inside the other). Until the 2026-12-21 hotfix the
  page showed at the first install only (`auto`), and the owner found no way
  to change the folder afterwards. Because an update
  empties Jellyfesh's folder, Setup accepts only a new, empty or earlier
  Jellyfesh folder, on the page and again in `PrepareToInstall`, and empties a
  folder only when it holds `Jellyfesh.exe`. The Ready page shows the folder,
  for whom, and where the settings stay, its long lines wrapped. Chinese joins
  once the compiler has it (Inno Setup 7); the guide is ready in all four
  languages.
* **macOS:** `Jellyfesh-<version>-macOS.pkg` (`productbuild`): no licence
  step; Install for me only (`~/Applications`) or for all users
  (`/Applications`); the component never relocated onto another copy. The
  owner's "custom folder through Customize's location, if it works" does
  not: a `customLocation` kept Install for me only out of `~/Applications`,
  so the package has none, and another folder is the disk image's. Signed with a Developer ID Installer
  identity from the new optional secrets `APPLE_DEVELOPER_ID_INSTALLER_P12`
  and `APPLE_DEVELOPER_ID_INSTALLER_PASSWORD`; without them unsigned, with a
  notice; notarized and stapled when both it and the app are signed. The disk
  image's window says "Drag Jellyfesh to Applications, or any folder you
  like" in four languages, with the icons placed and Read Me.txt beside them
  (dmgbuild 1.6.7, pinned).
* **Linux:** `Jellyfesh-<version>-Linux-x86_64.tar.gz`, built on Ubuntu 24.04
  (GTK 4.14, libadwaita 1.5), reusing `packaging/install.sh` for its files.
  Its `install.sh` asks where (`~/.local`, `/usr/local` with sudo, another
  folder), points the menu entry at the installed binary, and writes an
  uninstall script that removes exactly what it made; the README states the
  glibc the binary needs, read with `objdump`. The bundled plugins move to
  `share/org.jellyfesh.Jellyfesh/plugins`: under `~/.local`,
  `share/jellyfesh` is the core's own data folder. The Flatpak stays.
* **Android:** `android:installLocation="auto"`, with the trade-off above
  documented: the playback service stops while the card is out.

### 4. Release files and checks

The release gains `Jellyfesh-<version>-macOS.pkg` and
`Jellyfesh-<version>-Linux-x86_64.tar.gz`, named in the existing scheme;
`release_body.py`, `build_site.py` and the website label them (in the
visitor's language), with tests. CI lints and dry-runs the tarball's install,
update and uninstall, installs Setup silently into a chosen folder, for all
users and into a folder it must refuse, and installs the macOS package for the
user and for all users; the release repeats the package and tarball checks on
the real files.

### 5. The legal texts: links only, until final

No installer and no app shows the Licence Agreement, the Privacy Policy or the
Terms of Sale as something to accept: they are linked from the guide, the
installers and Settings › About. **Once a lawyer has reviewed them and they
are final, the installers gain a licence step** (Inno Setup's `LicenseFile`
per language, the package's `<license>`, a line in the tarball's install.sh)
and this record is amended.

## Consequences

* People choose where Jellyfesh goes on every desktop, read what it is, what
  is free and what Pro adds before installing, and see it again at the first
  launch. Existing users see the guide once after updating to v0.1.1.
* A Windows install for all users lives in Program Files with its own
  uninstall entry; moving between the two ways means uninstalling first.
* An unsigned installer package is blocked by Gatekeeper until allowed in
  System Settings, as the unsigned disk image is; the release's text says so.
* Setup is in English and Japanese until the release runner compiles with
  Inno Setup 7.

## Revisit when

* the legal texts are final (§5);
* the runner's Inno Setup is 7.0 or later, or it is installed for the
  release (Chinese Setup);
* dmgbuild 2.x is worth its newer image tools, or macOS drops `hdiutil`'s
  options it uses;
* the Linux build's base moves past Ubuntu 24.04 (the glibc and GTK the
  tarball needs);
* Android store builds need `internalOnly` for a feature the guide lists.
