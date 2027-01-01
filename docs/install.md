# Installing Jellyfesh

How to install Jellyfesh on each system, where it goes and how to choose
another place, and how to remove it (v0.1.1, ADR-0042). The website's
[installation guide](https://zodiacals.github.io/Jellyfesh/install.html) says
the same in English, Japanese, Simplified and Traditional Chinese, and each
installer shows the same points before it installs anything.

Your settings, library and sign-ins are always kept apart from the app, so
removing or moving the app keeps them (on Android, uninstalling removes them
with the app). Every app opens a **welcome guide** at its first launch with
where it is installed, what is free, what Jellyfesh Pro adds and how it is
unlocked, privacy in short and the legal texts; **Settings › About › Welcome
Guide…** opens it again (docs/ui.md, "Welcome Guide").

The downloads are on the [releases page](https://github.com/ZodiaCALs/Jellyfesh/releases)
and the website's [download page](https://zodiacals.github.io/Jellyfesh/download.html)
(docs/github.md, "What a release holds"). Check a download against
`SHA256SUMS.txt`: `sha256sum -c --ignore-missing SHA256SUMS.txt` on Linux,
`shasum -a 256 FILE` on macOS, `Get-FileHash FILE` on Windows.

## macOS

macOS 14.2 or later, on a Mac with Apple silicon or an Intel processor. Two
downloads hold the same app:

* **The disk image**, `Jellyfesh-<version>-macOS.dmg`: open it and drag
  Jellyfesh to Applications, or to any folder you like, as its window says.
  The Applications folder in your home folder (`~/Applications`) keeps it for
  you only. Its **Read Me.txt** has this guide in four languages.
* **The installer package**, `Jellyfesh-<version>-macOS.pkg`: open it and
  follow its steps; the Introduction, Read Me and Summary show this guide.
  On **Destination Select** (or **Installation Type › Change Install
  Location…**) choose:
  * **Install for me only**: `~/Applications`, without an administrator's
    password;
  * **Install for all users of this computer**: `/Applications`, with an
    administrator's password.

  For another folder, use the disk image. There is no licence to accept.

**Not signed or notarized yet?** The release notes say when a download is not
yet signed and notarized by Apple. macOS then says it can't check it: choose
**Open Anyway** in System Settings › Privacy & Security, once.

**Uninstall:** drag Jellyfesh from its folder to the Trash. Your settings and
library stay in `~/Library/Application Support/Jellyfesh` (and artwork in
`~/Library/Caches/Jellyfesh`); delete those folders too to remove them.
Sign-ins are in the Keychain.

## Windows

Windows 10 version 1809 or later, on an x64 or Arm64 PC. Run
`Jellyfesh-<version>-Windows-Setup.exe`:

1. **For whom.** Setup asks whether to install for you only, the default,
   without administrator rights (in `%LOCALAPPDATA%\Programs\Jellyfesh`), or
   for all users (in `C:\Program Files\Jellyfesh`; Windows asks for an
   administrator's permission, and the Start menu shortcut is for everyone).
2. **The guide**, in Setup's language.
3. **The folder.** Keep the one Setup suggests or choose **Browse…**. Choose a
   new or empty folder: an update replaces everything in Jellyfesh's folder,
   so Setup refuses a folder that holds other files.
4. **Ready to Install** shows the folder, for whom, and where your settings
   stay, before anything is copied.

Jellyfesh's folder then holds **Jellyfesh.exe**, which starts it, and four
folders: **App** (everything the app needs), **Licences** (what Jellyfesh is made
with), **Plugins** (the plugins that come with it) and **Uninstall**. Leave them
beside Jellyfesh.exe; to have Jellyfesh in another place, choose another folder at
an update, as below. Versions up to v0.1.2 had hundreds of files side by side in
it: an update tidies the folder, and your shortcuts and a Jellyfesh pinned to the
taskbar go on working.

An update installs in the same way (for you or for everyone) and asks for the
folder again, suggesting the one Jellyfesh is in. Choose another folder to
move Jellyfesh there: once it is in the new folder, Setup removes the earlier
one (a Jellyfesh still running from it is closed first, after asking). Your
settings, library and sign-ins stay where they are. If SmartScreen appears for
a Setup that is not signed yet, choose **More info**, then **Run anyway**.

For scripts, Setup takes Inno Setup's options, among them:

```powershell
Jellyfesh-<version>-Windows-Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /CURRENTUSER /DIR="D:\Apps\Jellyfesh"
Jellyfesh-<version>-Windows-Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /ALLUSERS
```

A silent install into a folder that holds other files stops with a non-zero
exit code and copies nothing.

**Uninstall:** Settings › Apps › Installed apps › Jellyfesh › Uninstall (or
`Uninstall\unins000.exe /VERYSILENT` in Jellyfesh's folder). Your settings and
library stay in `%APPDATA%\Jellyfesh` and `%LOCALAPPDATA%\Jellyfesh`; sign-ins are
in Windows Credential Manager.

## Linux

Two downloads, both for x86_64:

**The Flatpak**, `Jellyfesh-<version>-Linux.flatpak`, on any distribution with
Flatpak. The GNOME runtime comes from Flathub, and Flatpak keeps the app in its
own folders (`~/.local/share/flatpak` with `--user`):

```bash
flatpak install --user Jellyfesh-<version>-Linux.flatpak
flatpak uninstall org.jellyfesh.Jellyfesh               # add --delete-data to remove its data too
```

Its settings and library are in `~/.var/app/org.jellyfesh.Jellyfesh/`.

**The tarball**, `Jellyfesh-<version>-Linux-x86_64.tar.gz`, for distributions
with GTK 4.14 and libadwaita 1.5 or later and ALSA: Ubuntu 24.04, Debian 13,
Fedora 40 or later. Install those first:

```bash
sudo apt install libgtk-4-1 libadwaita-1-0 libasound2t64   # Ubuntu, Debian
sudo dnf install gtk4 libadwaita alsa-lib                   # Fedora
sudo pacman -S gtk4 libadwaita alsa-lib                     # Arch
```

The README in the tarball names the glibc the binary needs. Then:

```bash
tar xzf Jellyfesh-<version>-Linux-x86_64.tar.gz
cd Jellyfesh-<version>-Linux-x86_64
./install.sh
```

`install.sh` shows the guide in your terminal's language and asks where to
install:

1. for you only: `~/.local` (the default, no password);
2. for everyone on this computer: `/usr/local`, with sudo;
3. another folder you name, such as `~/Applications/jellyfesh` or
   `/opt/jellyfesh`.

It adds Jellyfesh to the applications menu with its icon and its AppStream
metadata, and writes an uninstall script. `./install.sh --prefix DIR` installs
into `DIR` without asking, `--system` into `/usr/local`, `--yes` into
`~/.local`; `./install.sh --help` lists them. Running it again updates
Jellyfesh in place. If the prefix's `bin` is not on your `PATH`, start
Jellyfesh from the applications menu or with its full path, which install.sh
prints.

**Uninstall:** run the script install.sh names,
`<prefix>/share/org.jellyfesh.Jellyfesh/uninstall.sh`. It removes what
install.sh installed; your settings and library stay in
`~/.local/share/jellyfesh` and `~/.cache/jellyfesh`, and sign-ins in your
desktop's Secret Service (GNOME Keyring or KWallet).

## Android

`Jellyfesh-<version>-Android.apk` (or `-Android-Unofficial.apk`), for Android
8.0 or later: open it on your phone and allow installing apps from this
source when Android asks.

Android decides where it installs Jellyfesh. On phones with an SD card that
allow it, Android's settings (Apps › Jellyfesh › Storage) can move it there;
while the card is out, Jellyfesh can't run.

**The unofficial APK.** Without Jellyfesh's Android release key, a release's
APK is an unofficial build, `Jellyfesh-<version>-Android-Unofficial.apk`,
signed with a temporary key made for that build and thrown away, never with a
key that could pass for Jellyfesh's own. Android installs an update only over
an app signed with the same key, so a later version can't install over it:
uninstall it first, which removes Jellyfesh's settings and sign-ins on the
phone.

**Uninstall:** Android's settings › Apps › Jellyfesh › Uninstall. Android
removes its settings and library with it.

## Jellyfesh Web

Nothing to install: open Jellyfesh Web on the website (`/app/`), and add it
to your home screen or dock if you like. Your library, settings and sign-ins
are kept in that browser; clearing the site's data removes them.
`Jellyfesh-<version>-Web.zip` is the same app, to unzip onto any web server,
at any path.

## What's free, and Jellyfesh Pro

Everything but Jellyfesh Pro is free: your library and sources, lyrics,
Radio, downloads, the equalizer and every setting. **Jellyfesh Pro** adds AI
Lyrics, AI Sorting and Customize (ADR-0021, ADR-0032):

* In the apps from the website and the releases page, and in Jellyfesh Web,
  unlock it with a code or an account: **Settings › Extensions › Jellyfesh
  Pro › Enter Code…** or **Sign In…**. The apps take codes; they don't sell
  them.
* App Store and Google Play copies sell Pro in their store and take no code;
  none is published yet. A Microsoft Store copy sells it in the Store and
  takes codes too.
* Pre-releases and test builds with Pro Preview have every Pro feature free.

A code is checked against the project's public, signed list on GitHub when
you enter it and, while the project's launch check is on, each time the app
opens. The check sends no code and nothing that identifies you; without a
code, nothing is downloaded. If the code signs devices in, Jellyfesh asks you
first. A device that can't check keeps Pro for 14 days from its last
successful check.

From v0.1.2, once the seller has set up the Jellyfesh Pro server, a code
signs your device in with it, so that each code stays within its device
limit: Jellyfesh sends a fingerprint of the code (never the code), a random ID
for the installation, the device's system and model and the Jellyfesh version,
and the server sees your IP address and approximate location (ADR-0043,
ADR-0054). If you entered your code earlier, Jellyfesh asks you first and
sends nothing until you agree; Pro stays on for 14 days without it, then
pauses until you sign in (Settings › Extensions › Jellyfesh Pro › Sign In
This Device…). In every version, a code can have an expiry date.

From v0.2.0, once the seller has set up that server, you can also **sign in**
with a name and a password instead of entering a code (ADR-0057): Settings ›
Extensions › Jellyfesh Pro › **Sign In…**. Who has a code makes an account
with it there, and signs in with the name and the password on their other
devices. The password never leaves the device. **Your Account…** lists the
devices, signs any of them out, changes the password and deletes the account.
Codes go on working as before.

## Privacy

Jellyfesh needs no account, and has no analytics and no tracking: your
library, settings and sign-ins stay on your device. What leaves it, and when
(your sources, AI Lyrics' online mode, the update check, the check of a Pro
code or account), is on the website's [privacy page](https://zodiacals.github.io/Jellyfesh/privacy.html)
and in the [Privacy Policy](https://zodiacals.github.io/Jellyfesh/legal/privacy.html).

## Legal texts

* [Licence Agreement](https://zodiacals.github.io/Jellyfesh/legal/eula.html)
* [Privacy Policy](https://zodiacals.github.io/Jellyfesh/legal/privacy.html)
* [Terms of Sale](https://zodiacals.github.io/Jellyfesh/legal/terms-of-sale.html)

They are drafts until a lawyer has reviewed them (legal/README.md), so the
installers and the welcome guide link to them and ask no one to accept them;
the installers gain a licence step once the texts are final (ADR-0042 §5).
