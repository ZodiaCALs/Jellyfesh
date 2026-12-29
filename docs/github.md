# Putting Jellyfesh on GitHub

This repository is ready to push as it is: its workflows build, test and
publish everything once it is on GitHub. This page takes you from the
download pack (or any clone) to a repository whose **CI** checks every push,
whose **release workflow** builds and publishes each version, and whose
**website** (with Jellyfesh Web at `/app/`) is served by GitHub Pages.

| Workflow | Runs on | Does |
| --- | --- | --- |
| `ci.yml` | pushes and pull requests | Rust checks and tests on Linux, macOS and Windows, licences, the audio check, the bindings, and the macOS, Windows and Android app builds |
| `web.yml` | pushes and pull requests; on `main`, by hand, and after each release it also deploys | Jellyfesh Web's build and tests; the website on GitHub Pages |
| `release.yml` | a version tag (`v0.1.0`), or Run workflow | the installation files of every platform and `SHA256SUMS.txt`; for a pushed tag (or with "Publish" ticked) a GitHub release with them and a Download table, a full release for `vX.Y.Z` of 0.1.0 or later and a pre-release for any other tag ([Full release or pre-release](#full-release-or-pre-release)), otherwise one download on the run's page; the app stores' packages as run artifacts when their secrets are set |
| `pro-server.yml` | pushes and pull requests that change `server/pro`; on `main`, by hand, it also deploys | the Pro server's tests; the server on your Cloudflare account, once its secrets are set ([The Pro server on Cloudflare](#the-pro-server-on-cloudflare)) |

## Before you push

1. **A GitHub account**, and git. The GitHub CLI (`gh`, signed in with
   `gh auth login`) lets the script below do every step for you.
2. **Public or private?** The licence is still "all rights reserved"
   (ADR-0016): a public repository lets everyone read the code, but not
   reuse it. On GitHub Free, **GitHub Pages works only for public
   repositories** (paid plans can publish Pages from a private one), and a
   private repository spends a monthly allowance of Actions minutes, which
   macOS and Windows runners use up faster; a release builds on both.
3. **The private keys archive** (`jellyfesh-v0.0.3-signing-keys-PRIVATE.zip`,
   kept apart from everything else, never in the repository). Unzip it
   somewhere outside the repository. The release workflow reads these
   repository secrets:

   | Secret | Value | Without it |
   | --- | --- | --- |
   | `JF_PLUGIN_SIGNING_KEY` | `plugin-release-key/jellyfesh-release-signing-key.hex` | A full release stops before anything is built; other builds' plugins ship unsigned and count as unofficial |
   | `JF_SPOTIFY_CLIENT_ID` | the Client ID of your Spotify app (see `docs/plugins/spotify.md`) | The Spotify plugin asks each person for their own Client ID |
   | `ANDROID_KEYSTORE_BASE64` | `android-release-keystore/ANDROID_KEYSTORE_BASE64.txt` | An unofficial APK, signed with a temporary key (`Jellyfesh-<version>-Android-Unofficial.apk`) |
   | `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_PASSWORD` | `android-release-keystore/keystore-password.txt` (both) | An unofficial APK |
   | `ANDROID_KEY_ALIAS` | `jellyfesh` | An unofficial APK |

   Selling Jellyfesh adds the secrets and variables of
   [Secrets and variables](#secrets-and-variables) (Apple, Windows, the
   Microsoft Store, Google Play and Pro codes). Every one is optional but
   the variable `JF_LICENCE_PUBLIC_KEYS`, which a full release needs as it
   needs `JF_PLUGIN_SIGNING_KEY` ([Full release or
   pre-release](#full-release-or-pre-release)): a release without one of
   the others is still built and published, and the step that needed it
   says so in a notice.

## The one command

From the repository's folder (`jellyfesh/` in the download pack), with the
path to the unzipped keys folder:

```bash
tools/release/push-to-github.sh YOUR-NAME/jellyfesh --create public --keys PATH/TO/jellyfesh-signing-keys-PRIVATE
```

It makes the repository (`--create public` or `--create private`), sets the
five secrets from the key files (their values go straight to `gh` and are
never printed), turns on GitHub Pages with GitHub Actions as the source,
pushes `main`, and then pushes the newest version tag **on its own**, which
starts the release. Add `--dry-run` first to see every step without changing
anything, `--all-tags` to push the older tags too (in one push, for which
GitHub starts no workflow, so old releases are not rebuilt), `--ssh` to push
over SSH. `--help` lists the options. When the newest tag is a full release
(`v0.1.0` or later), it also needs the variable `JF_LICENCE_PUBLIC_KEYS`,
which the script does not set: set it first ([Jellyfesh Pro codes: the
owner's steps](#jellyfesh-pro-codes-the-owners-steps)), or the release stops
at its first job and says so.

## Without a terminal (GitHub Desktop and the website)

Everything below happens in [GitHub Desktop](https://desktop.github.com)
and on github.com; no command line.

1. **Use the repository folder itself.** Publish the `jellyfesh` folder of
   the download pack as it is (it holds the history in a hidden `.git`
   folder). Do not upload its files through the website or copy them into
   another folder with Finder or Explorer: both leave out the hidden folders
   (`.github` with the workflows, `.cargo`) and the scripts' permission to
   run, and without them GitHub runs nothing.
2. **If a repository with that name is already on GitHub** (from an upload),
   move it out of the way first: its Settings → General → Repository name →
   rename it (or delete it at the bottom of that page if nothing in it is
   needed).
3. **Publish:** in GitHub Desktop, File → Add Local Repository → choose the
   `jellyfesh` folder → Publish repository → name it `jellyfesh`, untick
   "Keep this code private" if the website should work on GitHub Free →
   Publish Repository. GitHub Desktop sends `main` and every tag. CI and Web
   start at once (Web skips its deploy, with a warning, until step 5).
4. **Secrets:** on github.com, the repository's Settings → Secrets and
   variables → Actions → New repository secret, once for each secret in the
   table above (paste each file's text; `ANDROID_KEY_ALIAS` is `jellyfesh`).
5. **Website:** Settings → Pages → Build and deployment → Source: **GitHub
   Actions**. Then Actions → **Web** → Run workflow.
6. **Release:** Actions → **Release** → Run workflow → type `v0.0.6` → Run
   workflow. (GitHub starts no workflow for the tags themselves, because
   they arrived together; this button builds the one you name. Its first
   job checks that the tag is on GitHub and says so if it is not.)

## By hand (without the GitHub CLI)

1. On github.com, create an empty repository (no README, licence or
   `.gitignore`).
2. Settings → Secrets and variables → Actions → New repository secret, for
   each secret in the table above (paste the file's contents).
3. Settings → Pages → Build and deployment → Source: **GitHub Actions**.
4. Push, `main` first and the release tag alone:

   ```bash
   git remote add origin https://github.com/YOUR-NAME/jellyfesh.git
   ```

   ```bash
   git push -u origin main
   ```

   ```bash
   git push origin v0.0.6
   ```

   Push the tag by itself: GitHub starts no workflow for a push of more than
   three tags, so `git push --tags` would build no release. If the tag is
   already on GitHub, start the release from Actions → Release → Run
   workflow instead, with the tag's name.

## What happens next

* **CI** starts on the push of `main`. The macOS, Windows and Android apps
  were never compiled before their first CI run (there is no Xcode, Windows
  or Android SDK where they were written): expect their jobs to need fixes.
* **The website**: `web.yml` builds Jellyfesh Web and deploys the site to
  `https://YOUR-NAME.github.io/jellyfesh/`, with the player at `/app/`.
* **The release**: `release.yml` builds every file (about an hour, mostly
  the macOS, Windows and Android jobs), publishes them, as a full release
  or a pre-release as the tag says, with a text that is a Download table
  and a link to `docs/releases/v0.1.0.md` ([What a release
  holds](#what-a-release-holds)), and starts `web.yml` again so the
  website lists the new files. If that run's **Deploy the website** job
  fails, start a fresh one (Actions → **Web** → Run workflow on `main`)
  instead of re-running it: a re-run finds the first attempt's site
  package as well and stops ("Multiple artifacts named github-pages"), as
  after the v0.1.1 hotfix, when GitHub briefly couldn't find the package it
  had just stored. A full release first checks the settings it
  needs and stops, before anything is built, naming the one it lacks. It
  starts when the tag is pushed alone, or from Actions → Release → Run
  workflow with the tag's name. A job that
  fails leaves no release: fix it on `main`, delete the tag on GitHub, move
  it to the fixed commit and push it again (after a failure outside the
  code, such as a network error, just run the workflow again):

  ```bash
  git push origin --delete v0.0.6
  ```

  ```bash
  git tag -fa v0.0.6 -m "v0.0.6"
  ```

  ```bash
  git push origin v0.0.6
  ```

## What a release holds

These files, named after the version, and nothing else; where each installs
and how to choose another place is in [`install.md`](install.md) (ADR-0042):

| File | What it is |
| --- | --- |
| `Jellyfesh-<version>-macOS.dmg` | The app for Apple silicon and Intel Macs, in a window that says to drag it to Applications or any folder, with a Read Me; signed with the Developer ID and notarized when the Apple secrets are set |
| `Jellyfesh-<version>-macOS.pkg` | The same app as an installer package (from v0.1.1): the guide in its steps, then for this user (`~/Applications`) or for all users (`/Applications`); signed with the Developer ID Installer when `APPLE_DEVELOPER_ID_INSTALLER_P12` is set, and then notarized with the Apple notary secrets |
| `Jellyfesh-<version>-Windows-Setup.exe` | One installer for x64 and Arm64 PCs (Inno Setup, `platforms/windows/installer/`): the guide first, then for the current user without administrator rights (the default) or for all users, in the folder the person chooses, with a Start menu shortcut and an uninstaller, over any earlier version where it is; signed when the Windows secrets are set |
| `Jellyfesh-<version>-Linux.flatpak` | The Flatpak bundle: `flatpak install --user` fetches its GNOME runtime from Flathub (`flatpak build-bundle --runtime-repo`) |
| `Jellyfesh-<version>-Linux-x86_64.tar.gz` | The Linux app as a tarball (from v0.1.1, docs/linux.md): `./install.sh` shows the guide, asks where to install (`~/.local`, `/usr/local` with sudo, or another folder), adds the menu entry and writes an uninstall script; built on Ubuntu 24.04 (GTK 4.14, libadwaita 1.5), its README names the glibc it needs |
| `Jellyfesh-<version>-Android.apk` | Signed with Jellyfesh's own release key |
| `Jellyfesh-<version>-Android-Unofficial.apk` | In place of the one above when the Android secrets are not set (the owner's decision of 2026-12-14, "make android release unofficial for now"): an unofficial build, signed with a key the workflow makes for that build and throws away, never with a key that could pass for Jellyfesh's own. Android installs an update only over an app signed with the same key, so a later version can't install over it: the release's text and the website say to uninstall it first, which removes its settings and sign-ins. There is no Google Play bundle then |
| `Jellyfesh-<version>-Web.zip` | Jellyfesh Web to host yourself |
| `Jellyfesh-<version>-Community-Plugins.zip` | The unofficial NetEase Cloud Music and QQ Music plugins as files. The downloads above bundle them, off until **Allow Unofficial Plugins** is on (ADR-0033); the zip, with its README, is for installing one again with Install from File… after uninstalling it, or into an older version |
| `SHA256SUMS.txt` | The SHA-256 of each file above |

The release's text is a **Download** table, one row per file with its
requirements and how to install it, a link to the installation guide (the
website's `install.html` and `docs/install.md`), then a link to
`docs/releases/vX.Y.Z.md` (`tools/release/release_body.py`); after a hotfix it
starts by saying when the files were updated ([A hotfix](#a-hotfix)). The website's
download page lists the same files: `web.yml` reads them, with their
checksums, from the release the website follows: the newest full release
once there is one, before that the newest release ([Full release or
pre-release](#full-release-or-pre-release)).

The apps carry their third-party notices, the official plugins come inside
every app, and the website is deployed by `web.yml`, so releases carry none
of them. The app stores' packages are not release files either: when their
secrets are set, a run keeps `Jellyfesh-<version>-Mac-App-Store.pkg`,
`-Microsoft-Store.msixbundle` and `-Google-Play.aab` on its page as the
artifacts `store-macos`, `store-windows` and `store-android`, to upload as
[`docs/store-release.md`](store-release.md) describes. The Windows portable
zips stay on the run's page for two weeks (`windows-portable-zips`), for
testing.

### Full release or pre-release

The tag decides, in the release's first job (`tools/release/release_kind.py`):

| Tag | GitHub release | Pro Preview | Needs |
| --- | --- | --- | --- |
| `vX.Y.Z` of 0.1.0 or later, with no pre-release part (`v0.1.0`, `v0.2.3`) | a full release, marked as the repository's latest release | off (`JF_PRO_PREVIEW=0`), whatever the **Pro Preview** box says | the secret `JF_PLUGIN_SIGNING_KEY` and the variable `JF_LICENCE_PUBLIC_KEYS` |
| any other version tag: one with a pre-release part (`v0.1.1-beta.1`), or 0.0.x | a pre-release, never the latest release | on for a pushed tag; by hand, as the **Pro Preview** box says | nothing more |

*Amended by v0.1.0, the first full release:* every release before it was a
pre-release built with Pro Preview, and a missing secret never stopped one.
A full release checks its two settings before anything is built and stops
with an error that names the one it lacks and points here:

* without `JF_PLUGIN_SIGNING_KEY` its official plugins would be unsigned,
  so every app would count them as unofficial and start every official
  source and Pro plugin turned off, behind **Allow Unofficial Plugins**
  (ADR-0033);
* without `JF_LICENCE_PUBLIC_KEYS` the apps accept no Pro code (ADR-0032),
  so nothing could unlock Pro in a build without Pro Preview.

The Apple, Windows and Android signing secrets stay optional for every
release, each with its notice. A run by hand that publishes nothing is a
test build: the box decides Pro Preview and nothing is required. Apps from
a full release offer only newer full releases as updates; apps from a
pre-release offer pre-releases too (ADR-0021 §5).

The website follows one release, for its download list and for the Pro
Preview of the Jellyfesh Web it serves (`web.yml`, with
`tools/release/release_kind.py`):

* once there is a full release, the newest one (the highest version), with
  Pro Preview off: a later pre-release such as `v0.1.1-beta.1` changes
  neither the downloads nor Pro Preview;
* before the first full release, the newest release, pre-releases
  included, with Pro Preview on.

A set variable `JF_PRO_PREVIEW` decides Pro Preview there whatever the
releases are; the downloads still follow the rule above.

## Secrets and variables

Settings → Secrets and variables → Actions. A file's secret holds the file
in base64 (`base64 < FILE | gh secret set NAME`, or paste the output of
`base64 -i FILE` on a Mac).

| Name | Kind | Value | Without it |
| --- | --- | --- | --- |
| `JF_PLUGIN_SIGNING_KEY` | secret | the plugin release key (above) | A full release stops at its first job; other builds' official plugins are unsigned and count as unofficial, off until Allow Unofficial Plugins is on |
| `JF_SPOTIFY_CLIENT_ID` | secret | the Client ID of Jellyfesh's Spotify app | Each person enters their own Client ID |
| `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` | secrets | Jellyfesh's Android release keystore (above); it also signs the Google Play bundle as its upload key | The APK is an unofficial build signed with a temporary key (`Jellyfesh-<version>-Android-Unofficial.apk`), and there is no Google Play bundle |
| `PLAY_LICENSE_KEY` | secret or variable | Play Console → Monetize with Play → Monetization setup → Licensing: the app's base64 public key (not secret) | `BuildConfig.PLAY_LICENSE_KEY` is empty and the app cannot check the signatures of Play purchases |
| `APPLE_DEVELOPER_ID_P12`, `APPLE_DEVELOPER_ID_PASSWORD` | secrets | the Developer ID Application certificate with its private key (.p12, base64) and its password | The macOS app is ad-hoc signed and not notarized |
| `APPLE_DEVELOPER_ID_INSTALLER_P12`, `APPLE_DEVELOPER_ID_INSTALLER_PASSWORD` | secrets | the Developer ID Installer certificate with its private key (.p12, base64) and its password; the password may be left out when it is `APPLE_DEVELOPER_ID_PASSWORD`'s | The macOS installer package is unsigned and not notarized (a notice says so): macOS asks to allow it in System Settings › Privacy & Security before it opens |
| `APPLE_TEAM_ID` | secret | the 10-character team ID | The identities of any team in the .p12 files are used |
| `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER_ID`, `APPLE_NOTARY_KEY` | secrets | an App Store Connect API key (Users and Access → Integrations → App Store Connect API, role Developer): its key ID, the issuer ID and the text of its `AuthKey_<id>.p8` | Not notarized |
| `APPLE_MAS_APP_P12`, `APPLE_MAS_INSTALLER_P12`, `APPLE_MAS_PASSWORD` | secrets | the Apple Distribution and Mac Installer Distribution certificates (.p12, base64) and their password | No Mac App Store package |
| `APPLE_MAS_PROFILE` | secret | the Mac App Store provisioning profile of `org.jellyfesh.Jellyfesh` (base64) | No Mac App Store package |
| `WINDOWS_SIGNING_PFX`, `WINDOWS_SIGNING_PASSWORD` | secrets | a code-signing certificate with its private key (.pfx, base64) and its password | The Windows app and installer are unsigned |
| `MS_STORE_IDENTITY_NAME`, `MS_STORE_PUBLISHER`, `MS_STORE_PUBLISHER_NAME` | secrets | Partner Center → the app → Product identity: Package/Identity/Name, Package/Identity/Publisher (`CN=…`) and Package/Properties/PublisherDisplayName | No Microsoft Store package |
| `JF_LICENCE_PUBLIC_KEYS` | variable | the public keys the list of Pro codes is checked with: `id:hex` entries (a key id of 0 to 255 and 64 hex digits) separated by commas, without spaces, the line `jf-licence keygen` prints (ADR-0032; public keys are not secret) | A full release stops at its first job; other builds accept no Pro code. A malformed value stops any release at its first job |
| `JF_PRO_CODES_URL` | variable | where the apps read the list of Pro codes, an `https://` address; only to move the list elsewhere (ADR-0032 §2) | The list on this repository's `pro-codes` branch, `https://raw.githubusercontent.com/OWNER/NAME/pro-codes/pro-codes.json` |
| `JF_PRO_PREVIEW` | variable | Pro Preview in the Jellyfesh Web the website serves (`web.yml`): `1` on, anything else (`0`) off, whatever the releases are | Pro Preview there is off once there is a full release, and on before ([Full release or pre-release](#full-release-or-pre-release)) |
| `CLOUDFLARE_API_TOKEN` | secret | a Cloudflare API token with Account → Workers Scripts: Edit and Account → D1: Edit, for your account only ([The Pro server on Cloudflare](#the-pro-server-on-cloudflare)) | The Pro server workflow tests the server but doesn't deploy it, and says so in a notice |
| `CLOUDFLARE_ACCOUNT_ID` | secret | your Cloudflare account's ID | The same |
| `JF_PRO_SERVER_URL` | variable | not needed since v0.1.2: the apps learn the server from the signed list. An `https://` address without a path, for builds that should know a server even while the list names none, or for a server that isn't at `workers.dev` (the control panel may then reach it) | Builds know the server the list names, or none. Set with `JF_PRO_SERVER_KEYS` or not at all: a release with one of the two stops at its first job |
| `JF_PRO_SERVER_KEYS` | variable | that server's public key, `1:` and 64 hex digits (`1:…,2:…` while changing keys) | The same |
| `JF_PRO_SERVER_SIGNING_KEY` | secret | only to choose the Pro server's signing key yourself: a key id, `:` and the 64 hex digits of a key file from `jf-licence keygen` | The first deploy makes a key and keeps it in the Worker only; later deploys keep it |
| `JF_PRO_ADMIN_ORIGIN` | variable | the control panel's origin, `https://HOST`, when the website isn't at `https://OWNER.github.io` | `https://OWNER.github.io` (owner in lower case) |

The signing key (`jf-licence keygen`, below) never goes into the repository
or a workflow: no workflow signs anything with it. Keep it in a password
manager. The Pro server's own signing key is a different key: it lives only
in Cloudflare, as the Worker's secret.

## Jellyfesh Pro codes: the owner's steps

Codes unlock Jellyfesh Pro in the direct downloads and Jellyfesh Web
(ADR-0032). You manage them in the website's control panel,
`https://OWNER.github.io/NAME/admin/`, which publishes a signed list of the
codes' hashes on the branch `pro-codes`. Apps read that list when someone
enters a code and, while the panel's switch is on, at every launch. That is
all codes need, expiry dates included. Device limits, and seeing where each
code is used, need the Pro server on your free Cloudflare account
([The Pro server on Cloudflare](#the-pro-server-on-cloudflare)): the
panel's **Server** page sets it up with you.

Once:

1. **Make the signing key pair** on your own computer, outside any git
   folder (the tool refuses to write the key inside one):

   ```bash
   cargo run -p jf-licence-tool -- keygen --key-id 1 --out ~/keys/jellyfesh-pro.key
   ```

   It writes the private key (64 hex digits, readable only by you) and
   prints the public line, `1:` and 64 hex digits. Keep the key file in a
   password manager; losing it means a new key pair and a new release.
2. **Give the builds the public key**: Settings → Secrets and variables →
   Actions → Variables → New repository variable `JF_LICENCE_PUBLIC_KEYS`
   with that line (or `gh variable set JF_LICENCE_PUBLIC_KEYS --body
   "1:…"`). Releases built after this, and the website at its next deploy,
   accept lists signed by the key.
3. **Make a GitHub token**: open the panel and choose **Make One on
   GitHub**. GitHub's form opens filled in; under **Repository access**
   choose **Only select repositories** and this repository, then **Generate
   token**, and copy it: GitHub shows it once. It asks for three permissions:

   | Permission | For |
   | --- | --- |
   | Contents: Read and write | publishing the list; the only one you need |
   | Actions: Read and write | starting the Pro server's deploy from the panel |
   | Secrets: Read-only | seeing whether the two Cloudflare secrets are there (names only) |

   Without the last two, the Server page links you to GitHub for those
   steps. Contents write reaches every branch, `main` included, so treat the
   token like a password and give it an expiry date.

Each time:

4. **Sign in**: paste the token and the key (or choose the key file), then
   **Open**. No page links to the panel and search engines are asked to leave
   it out, so bookmark it. The key and the token stay in that tab's memory. With
   **Remember the Token on This Device** the token is kept in the browser,
   encrypted with a key made from your signing key: other pages at the site's
   address can't read it, and the next visit needs only the signing key.
   **Settings** has **Forget Token** and **Sign Out**.
5. **Codes** lists them, with a search (a note, or a whole code) and a filter.
   **New Code** asks who it is for (the note, which only you can read), its
   **Device Limit** (3 unless you change it; empty for none) and, if it should
   end, the last day it works (UTC). Then it shows the code: copy it and give it to
   its holder. The first code makes the `pro-codes` branch. **Check a Code**
   says what the list says about one that someone holds. Changes reach the apps
   within about 5 minutes (GitHub's cache).
6. **A code's page** (choose it in the list) shows the code again (**Show
   Code**), and changes its note, expiry and device limit. With the Pro server
   it lists the code's **sessions**: each device's model, system, Jellyfesh
   version, place, IP address, first sign-in and last use, with **Sign Out**
   for one or all of them; then its uses per day and its history. **Remove
   Code** takes it off for apps but keeps it in the list, so **Restore Code**
   can bring it back; **Delete for Good** then deletes it, and the server
   forgets its devices and history.
7. **Sessions** lists the devices of all codes, with a search and filters (code,
   system, place, state, last use), and **Activity** how much the codes are used,
   day by day, and everything that happened.
8. **Settings › Check Codes at Every Launch**: on, every launch checks the code
   (for a signed-in device, whether it still is), a removed code or a
   signed-out device turns Pro off, and a device that can't check keeps Pro
   for 14 days from its last successful check, never past the code's expiry.
   Off, apps keep their last answer until the expiry; they read the list at most
   once a day to see the switch, and send the Pro server nothing.

**Codes made before v0.1.1** have no lock: they work, but no device limit can
apply, since the server can't tell their holder from someone who only read the
public list. You don't have to send new ones: open the code's page and choose
**Add the Lock…**, and paste the code once. If you don't have it any more but know
the devices signed in with it, **Lock to These Devices…**; else **Make a
Replacement…**.

The first change to a list of v0.1.0 publishes it in format 2, with expiry
dates and limits. Apps of v0.1.0 can't read format 2: while the switch is on
they keep Pro for 14 days, then pause it and ask the person to update. To
spare them, turn the switch off before that change and on again once most
people have a newer version.

The list is public: anyone can count the codes and see the days they were
added, never the codes or the notes. Keep the branch: without the list,
apps can't check codes, and after 14 days they pause Pro. Apps read the
list only from the repository, so the key alone can't change what they
read; the token can, so give it an expiry date and revoke it if it leaks.

**A new key.** Apps accept only lists signed by a key their release knows.
To replace the key: while you still have the old one, turn the switch off
(apps then keep their answer however long the change takes); make a new
pair with another key id; add its line to `JF_LICENCE_PUBLIC_KEYS`
(`1:…,2:…`) and release; once most people have that release, sign in to the
panel with the new key and turn the switch on again. With the Pro server,
deploy it again too: it checks the list and your requests with the same
variable. Apps of older
releases can't verify the new lists: with the switch on they keep Pro for
14 days, then pause it until they update. If the old key is lost, the list
can't change at all until a release knows the new key.

Publicly trusted code-signing certificates issued since June 2023 keep
their private key in hardware (the CA/Browser Forum's baseline
requirements), so they cannot be exported as a .pfx: `WINDOWS_SIGNING_PFX`
suits a certificate held as a file. A hardware token or a cloud signing
service needs its own signing step ([`docs/store-release.md`](store-release.md)).

## The Pro server on Cloudflare

The Pro server (`server/pro`, ADR-0043, ADR-0054) signs devices in with a
code, keeps each code within its device limit, and shows you where each code is
used. It is optional: without it codes and expiry dates work, and device limits
don't. It runs on your own Cloudflare account, and the free plan is enough: no
domain, no payment details.

You do this once, on the panel's **Server** page. Each step there says where it
stands, and has the links.

1. **Make a Cloudflare token.** **Open the Token Form** opens Cloudflare's own
   page with the name and the two permissions filled in (Account → Workers
   Scripts: Edit, Account → D1: Edit). Sign in, or sign up and confirm your email
   address. **Continue to summary** → **Create token**, and copy the token:
   Cloudflare shows it once. Then **Open Workers & Pages** and copy the
   **Account ID** under Account Details.
2. **Add two secrets on GitHub.** **New Secret** opens GitHub's form. Make
   `CLOUDFLARE_API_TOKEN` with the token, and `CLOUDFLARE_ACCOUNT_ID` with the
   account ID. Then **Check Again**. The token goes from Cloudflare to GitHub: never
   paste it into the panel or anywhere else.
3. **Deploy the server**: **Start the Deploy**, and wait until it says Done. The
   first deploy makes the database `jellyfesh-pro`, a workers.dev name if your
   account has none, and the server's own signing key, which stays in
   Cloudflare. (By hand: Actions → **Pro server** → **Run workflow**, on `main`.)
4. **Use this server**: choose **Use This Server**. The panel checks the address and
   the public key with the server itself, then publishes both in your signed
   list.
5. **Test the connection**: it runs by itself. Five ticks, and you are done.

Afterwards the workflow deploys the server again by itself whenever `server/pro`
changes on `main`.

**What the apps do then.** Jellyfesh v0.1.2 and later learn the server from the list at
their next launch; no new release is needed. A code entered from then on signs its
device in. Someone whose code was entered before is asked once, **Sign In This
Device**, with what is kept, and has 14 days; then Pro waits until they do. Their
music is never affected. v0.1.1 and earlier don't know the server: they go on
checking the list and don't show in Sessions.

**What it keeps** (legal/PRIVACY.md): for each device signed in with a
code, its random install ID, platform, system and model, Jellyfesh version,
first sign-in and last check, until 90 days after its last check (signed-out
devices 90 days after the sign-out); the IP address and the country and
city Cloudflare gives for it for 30 days; each code's history, and how often it
was used on each day, for 90 days. It deletes what is past its time once a day
by itself, and Delete for Good deletes a code's records at once. When a buyer
asks to have a device removed, **Sign Out** the device on the code's page. The free
plan allows 100,000 requests and 100,000 database rows written a day: each launch
uses one request and a few rows.

**If something fails**, the Server page says what the deploy said:

| It says | Do this |
| --- | --- |
| Not set at the last run | make the secret that is named (step 2), then deploy again |
| `CLOUDFLARE_API_TOKEN` | the token is mistyped, has ended, or lacks a permission: make a new one (step 1), replace the secret, deploy again |
| `CLOUDFLARE_ACCOUNT_ID` | the ID isn't the account's, or the token is for another account: copy it again |
| `No workers.dev name` | open Workers & Pages in the Cloudflare dashboard once and choose a name, then deploy again |
| `JF_LICENCE_PUBLIC_KEYS` | set that variable (codes, step 2) |
| `The server did not answer` | a new address can take a few minutes: deploy again |
| Not Answering | choose **Test Again**; if it stays, look at the Worker in the Cloudflare dashboard, or deploy again |

**A new server key.** The server keeps its key across deploys. To replace it (if
it leaked), make a pair with `cargo run -p jf-licence-tool -- keygen --key-id 2
--out ~/keys/jellyfesh-pro-server-2.key`. On the Server page, step 4, **Enter Them by
Hand…**: the same address, and both public keys, `1:…,2:…`. Then set the secret
`JF_PRO_SERVER_SIGNING_KEY` to `2:` followed by the key file's 64 hex digits, and
deploy again. Devices that check in between go on without a word; once most have,
name the new key alone.

**Another address.** If only your workers.dev name changed, deploy again and
choose **Use This Server**: signed-in devices follow by themselves. On another
Cloudflare account the server starts with an empty database and a new key: every
device is asked once more to sign in.

**Stopping the server**: **Stop Using This Server…** on the Server page, then delete
the Worker `jellyfesh-pro` (Workers & Pages → the Worker → Settings) and the
database (D1 SQL database → the database → Settings) in the Cloudflare dashboard.
Apps go back to checking the list.

## Build settings: edition, distribution and Pro

These variables decide what a build is. The release workflow sets them; a
build without them is the community edition from source, without Pro
Preview and accepting no Pro codes.

| Variable | Values | Set by | Read by |
| --- | --- | --- | --- |
| `JF_EDITION` | `community` (the default), `commercial` | `release.yml` for every job; `web.yml`'s deploy | the apps; it no longer changes which plugins a build bundles (ADR-0033 §1) |
| `JF_DISTRIBUTION` | `source` (the default), `direct`, `app-store`, `microsoft-store`, `google-play`, `web` | `release.yml` for each app; the store builds set their own | the apps, which give it to the core (`CoreConfig.distribution`); the store distributions' builds bundle no `community.unofficial.*` package (`tools/release/check_bundled_plugins.py` checks every package) |
| `JF_PRO_PREVIEW` | `1` turns Pro Preview on; anything else, or nothing, leaves it off | `release.yml` from the tag: `0` for a full release, `1` for a pushed pre-release tag, else the **Pro Preview** box; `web.yml` from the variable `JF_PRO_PREVIEW`, else `0` once there is a full release and `1` before | every Rust build (the core), with `option_env!` |
| `JF_LICENCE_PUBLIC_KEYS` | `id:hex,id:hex` | the variable of the same name | every Rust build (`core/jf-licence`), and the website's control panel (`admin/config.json`) |
| `JF_PRO_CODES_URL` | an `https://` address | `release.yml` and `web.yml`'s deploy, from the variable of the same name, else this repository's `pro-codes` branch | every Rust build (`core/jf-licence`; outside GitHub Actions, the default is `ZodiaCALs/Jellyfesh`'s list), the Flatpak manifest, and the control panel |
| `JF_PRO_SERVER_URL` | an `https://` origin (`http://` only for 127.0.0.1 and localhost, in tests) | `release.yml` and `web.yml`'s deploy, from the variable of the same name; nothing without it, and the server the signed list names wins over it (ADR-0054) | every Rust build (`core/jf-licence`), the Flatpak manifest, the control panel (`admin/config.json`, and its `connect-src` when the server isn't at `workers.dev`), and the installers' guides (`release.yml` runs `tools/release/install_guide.py --pro-server` when it is set, so they say a code signs the device in with the server) |
| `JF_PRO_SERVER_KEYS` | `id:hex,id:hex` | the same | every Rust build (`core/jf-licence`) and the Flatpak manifest; with `JF_PRO_SERVER_URL`, both or neither |
| `PLAY_LICENSE_KEY` | Play's base64 public key | the secret or variable of the same name | the Android build (`BuildConfig.PLAY_LICENSE_KEY`) |
| `GGML_NATIVE` | `OFF` | `release.yml`, the build scripts, the Flatpak manifest | whisper.cpp's build: code for every CPU of the architecture, never the build machine's alone |

How each app sees the edition and the distribution:

| App | Edition and distribution | Distributions |
| --- | --- | --- |
| macOS | the Info.plist keys `JFEdition` and `JFDistribution`, and the Swift conditions `JF_EDITION_COMMUNITY` or `JF_EDITION_COMMERCIAL` and `JF_DISTRIBUTION_SOURCE`, `_DIRECT` or `_APP_STORE` (`project.yml`; `scripts/build.sh` sets them from the environment) | `source`, `direct`, `app-store` |
| Windows | the constants `JF_EDITION_*` and `JF_DISTRIBUTION_*` (for example `JF_DISTRIBUTION_MICROSOFT_STORE`) and the assembly metadata `JfEdition` and `JfDistribution` (`Directory.Build.props` and `.targets`; MSBuild properties `JfEdition` and `JfDistribution`, else the environment) | `source`, `direct`, `microsoft-store` (`build.ps1 -StorePackage`) |
| Android | `BuildConfig.EDITION` and `BuildConfig.DISTRIBUTION` (the Gradle properties `jellyfesh.edition` and `jellyfesh.distribution`, else the environment) | `source`, `direct` (the APK), `google-play` (`build.sh --play-bundle`) |
| Linux | `option_env!("JF_EDITION")` and `option_env!("JF_DISTRIBUTION")` in the app's Rust code (the Flatpak build gets them through its manifest) | `source`, `direct` |
| Jellyfesh Web | `import.meta.env.VITE_JF_EDITION` and `import.meta.env.VITE_JF_DISTRIBUTION` (Vite passes on the build environment's `VITE_*` variables) | `web` |

## Signing a release after the fact

Without the `JF_PLUGIN_SIGNING_KEY` secret, a pre-release's official plugins
are unsigned (a full release is not published without it): every app counts
them as unofficial and Add a Source lists no services. To fix a published
release, add the secret (Secrets, above), then Actions → **Release** → Run
workflow → type its tag (for example `v0.0.7`), tick **Publish a GitHub
release** → Run workflow. It builds every file again, now with signed
plugins, and replaces the release's files and text. Likewise for the
Android keystore secrets, without which a release's APK is an unofficial build, and for the
Apple and Windows signing secrets. A full release is
built again without Pro Preview whatever the box says; for a pre-release,
leave **Pro Preview** as the release was built. Publishing an older full
release again makes it the latest release: afterwards, make the newest one
latest again (its release page → Edit → Set as the latest release).

## A hotfix

A hotfix fixes a published release without a new version: the same tag, the
same version and build numbers, new files. It is for fixes people need
before the next version; anything more is a new version ([Later
releases](#later-releases)).

1. Put the fixes on `main` as usual, changing no version or build number.
2. In `docs/releases/vX.Y.Z.md`, add a `## Hotfix, YYYY-MM-DD` section after
   the opening paragraphs, the newest first, saying what it fixes and how to
   get it. Move the fixes' `CHANGELOG.md` entries from Unreleased to a
   `### Hotfix, YYYY-MM-DD` part at the top of the version's entry. The
   release's text then starts by saying when its files were updated, with a
   link to that section (`tools/release/release_body.py --notes`).
3. Move the tag to the fixed commit and push it alone:

   ```bash
   git fetch origin
   git tag -f vX.Y.Z origin/main
   git push -f origin refs/tags/vX.Y.Z
   ```

   The push starts the Release workflow as a new tag does: it builds every
   file again, replaces the release's files and text, and deploys the
   website again. The release keeps its name; GitHub dates it from the
   moved tag (the v0.1.1 hotfix moved its date from 2026-12-19 to
   2026-12-22). If no run starts, run it by hand:
   Actions → **Release** → Run workflow → type the tag, tick **Publish a
   GitHub release**.

What a hotfix can't do:

* Apps that already have vX.Y.Z don't offer it: Check for Updates offers
  only a higher version, so people download it again. The release's text
  and the notes say so. The unofficial Android build is signed with a new
  key each time, so it installs only after the earlier one is uninstalled.
* A release that GitHub made immutable takes no new files; its fixes need a
  new version.
* A tag such as `vX.Y.Z.1` or `vX.Y.Z-hotfix.1` is no hotfix: it publishes a
  pre-release built with Pro Preview, Pro free ([Full release or
  pre-release](#full-release-or-pre-release)).
* Clones that fetched the tag before keep the old one until
  `git fetch --tags --force`.

## The installation files without a release

Actions → **Release** → Run workflow, leave **tag** empty and **Publish a
GitHub release** unticked, choose the branch (normally `main`) and run it.
Every app is built from that branch and nothing is published: when the run
ends, its page has one download under **Artifacts**,
`Jellyfesh-v0.0.7-main-<commit>`, with the release's files (named
`Jellyfesh-0.0.7-main-<commit>-macOS.dmg` and so on) and `SHA256SUMS.txt`,
next to the store packages the secrets allowed. It is there for 30 days, and
it holds whatever was built even when some platforms failed (their jobs show
red). Type a tag such as `v0.0.7` instead to build that version without
publishing it.

## Later releases

Raise the version in `Cargo.toml` (`[workspace.package]`),
`platforms/web/package.json`, the Linux metainfo,
`platforms/macos/project.yml` (`MARKETING_VERSION`, and
`CURRENT_PROJECT_VERSION` one higher), `platforms/windows/Directory.Build.props`
and `platforms/android/app/build.gradle.kts` (`versionName`, and
`versionCode` one higher: the stores refuse a build number they have seen),
write `docs/releases/vX.Y.Z.md` and the `CHANGELOG.md` entry, commit, tag
(`git tag -a vX.Y.Z -m "..."`) and push the tag alone. A tag `vX.Y.Z` of
0.1.0 or later publishes a full release; give the tag a pre-release part
(`v0.1.1-beta.1`) to publish a pre-release instead ([Full release or
pre-release](#full-release-or-pre-release)).
