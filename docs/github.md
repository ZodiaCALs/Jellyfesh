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
| `release.yml` | a version tag (`v0.1.0`), or Run workflow | one installation file per platform and `SHA256SUMS.txt`; for a pushed tag (or with "Publish" ticked) a GitHub release with them and a Download table, a full release for `vX.Y.Z` of 0.1.0 or later and a pre-release for any other tag ([Full release or pre-release](#full-release-or-pre-release)), otherwise one download on the run's page; the app stores' packages as run artifacts when their secrets are set |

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
   | `ANDROID_KEYSTORE_BASE64` | `android-release-keystore/ANDROID_KEYSTORE_BASE64.txt` | No APK in the release (its text says the APK is coming) |
   | `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_PASSWORD` | `android-release-keystore/keystore-password.txt` (both) | No APK |
   | `ANDROID_KEY_ALIAS` | `jellyfesh` | No APK |

   Selling Jellyfesh adds the secrets and variables of
   [Secrets and variables](#secrets-and-variables) (Apple, Windows, the
   Microsoft Store, Google Play and Pro codes). Every one is optional but
   the variable `JF_LICENCE_PUBLIC_KEYS`, which a full release that requires
   Pro codes needs as every full release needs `JF_PLUGIN_SIGNING_KEY`
   ([Full release or pre-release](#full-release-or-pre-release); v0.1.0,
   with Pro free for everyone, needs only the secret): a release without one
   of the others is still built and published, and the step that needed it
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
that requires Pro codes (`v0.1.1` or later, as `PRO_FREE` stands; not
`v0.1.0`, which ships with Pro free), it also needs the variable
`JF_LICENCE_PUBLIC_KEYS`, which the script does not set: set it first
([Jellyfesh Pro codes: the owner's
steps](#jellyfesh-pro-codes-the-owners-steps)), or the release stops at its
first job and says so.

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
  website lists the new files. A full release first checks the settings it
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

One file for each platform, named after the version, and nothing else:

| File | What it is |
| --- | --- |
| `Jellyfesh-<version>-macOS.dmg` | The app for Apple silicon and Intel Macs; signed with the Developer ID and notarized when the Apple secrets are set |
| `Jellyfesh-<version>-Windows-Setup.exe` | One installer for x64 and Arm64 PCs (Inno Setup, `platforms/windows/installer/`): for the current user without administrator rights, with a Start menu shortcut and an uninstaller, over any earlier version; signed when the Windows secrets are set |
| `Jellyfesh-<version>-Linux.flatpak` | The Flatpak bundle: `flatpak install --user` fetches its GNOME runtime from Flathub (`flatpak build-bundle --runtime-repo`) |
| `Jellyfesh-<version>-Android.apk` | Signed with Jellyfesh's own release key. Without the Android secrets there is none, and the release's text says the APK is coming: it is never signed with another key |
| `Jellyfesh-<version>-Web.zip` | Jellyfesh Web to host yourself |
| `Jellyfesh-<version>-Community-Plugins.zip` | The unofficial NetEase Cloud Music and QQ Music plugins as files. The downloads above bundle them, off until **Allow Unofficial Plugins** is on (ADR-0033); the zip, with its README, is for installing one again with Install from File… after uninstalling it, or into an older version |
| `SHA256SUMS.txt` | The SHA-256 of each file above |

The release's text is a **Download** table, one row per platform with its
file, requirements and how to install it, then a link to
`docs/releases/vX.Y.Z.md` (`tools/release/release_body.py`). The website's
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
| `vX.Y.Z` of a version that ships with Pro free for everyone, listed in the script's `PRO_FREE` (`v0.1.0`) | a full release, marked as the repository's latest release | on (`JF_PRO_PREVIEW=1`), whatever the **Pro Preview** box says | the secret `JF_PLUGIN_SIGNING_KEY` |
| any other `vX.Y.Z` of 0.1.0 or later, with no pre-release part (`v0.1.1`, `v0.2.3`) | a full release, marked as the repository's latest release | off (`JF_PRO_PREVIEW=0`), whatever the **Pro Preview** box says | the secret `JF_PLUGIN_SIGNING_KEY` and the variable `JF_LICENCE_PUBLIC_KEYS` |
| any other version tag: one with a pre-release part (`v0.1.1-beta.1`), or 0.0.x | a pre-release, never the latest release | on for a pushed tag; by hand, as the **Pro Preview** box says | nothing more |

*Amended by v0.1.0, the first full release:* every release before it was a
pre-release built with Pro Preview, and a missing secret never stopped one.
A full release checks its settings before anything is built and stops
with an error that names the one it lacks and points here:

* without `JF_PLUGIN_SIGNING_KEY` its official plugins would be unsigned,
  so every app would count them as unofficial and start every official
  source and Pro plugin turned off, behind **Allow Unofficial Plugins**
  (ADR-0033);
* without `JF_LICENCE_PUBLIC_KEYS` the apps accept no Pro code (ADR-0032),
  so nothing could unlock Pro in a build without Pro Preview. A full
  release of a version in `PRO_FREE` carries on with a notice instead.

*Amended by the owner's decision of 2026-12-14,* "first release with all
pro functions available": v0.1.0 ships with every Pro feature free for
everyone, with no code needed. `PRO_FREE` in `tools/release/release_kind.py`
lists the versions that do, with a comment citing the decision; it holds
`"0.1.0"`. A full release of a listed version is built with Pro Preview, so
Pro is active in every app and Enter Code… doesn't show, and it needs only
`JF_PLUGIN_SIGNING_KEY`: without `JF_LICENCE_PUBLIC_KEYS` it says so in a
notice and carries on. The website follows it with Pro Preview on.

**To make a later release require codes**, leave its version off
`PRO_FREE`: the list holds only 0.1.0, so v0.1.1 and later are off it
already. Before you tag it, make the key pair and set
`JF_LICENCE_PUBLIC_KEYS` ([Jellyfesh Pro codes: the owner's
steps](#jellyfesh-pro-codes-the-owners-steps)). Its full release is then
built without Pro Preview, stops at its first job without the variable, and
its apps offer Enter Code…; once it is the newest full release, the
website's Jellyfesh Web takes codes too. To ship another version with Pro
free for everyone instead, add it to `PRO_FREE` before you tag it
(`tools/release/test_release_kind.py` checks the list).

The Apple, Windows and Android signing secrets stay optional for every
release, each with its notice. A run by hand that publishes nothing is a
test build: the box decides Pro Preview and nothing is required. Apps from
a full release offer only newer full releases as updates; apps from a
pre-release offer pre-releases too (ADR-0021 §5).

The website follows one release, for its download list and for the Pro
Preview of the Jellyfesh Web it serves (`web.yml`, with
`tools/release/release_kind.py`):

* once there is a full release, the newest one (the highest version), with
  Pro Preview off, or on when its version is in `PRO_FREE` (`v0.1.0`): a
  later pre-release such as `v0.1.1-beta.1` changes neither the downloads
  nor Pro Preview;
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
| `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` | secrets | Jellyfesh's Android release keystore (above); it also signs the Google Play bundle as its upload key | No APK (the release says it is coming) and no Google Play bundle |
| `PLAY_LICENSE_KEY` | secret or variable | Play Console → Monetize with Play → Monetization setup → Licensing: the app's base64 public key (not secret) | `BuildConfig.PLAY_LICENSE_KEY` is empty and the app cannot check the signatures of Play purchases |
| `APPLE_DEVELOPER_ID_P12`, `APPLE_DEVELOPER_ID_PASSWORD` | secrets | the Developer ID Application certificate with its private key (.p12, base64) and its password | The macOS app is ad-hoc signed and not notarized |
| `APPLE_TEAM_ID` | secret | the 10-character team ID | The identities of any team in the .p12 files are used |
| `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER_ID`, `APPLE_NOTARY_KEY` | secrets | an App Store Connect API key (Users and Access → Integrations → App Store Connect API, role Developer): its key ID, the issuer ID and the text of its `AuthKey_<id>.p8` | Not notarized |
| `APPLE_MAS_APP_P12`, `APPLE_MAS_INSTALLER_P12`, `APPLE_MAS_PASSWORD` | secrets | the Apple Distribution and Mac Installer Distribution certificates (.p12, base64) and their password | No Mac App Store package |
| `APPLE_MAS_PROFILE` | secret | the Mac App Store provisioning profile of `org.jellyfesh.Jellyfesh` (base64) | No Mac App Store package |
| `WINDOWS_SIGNING_PFX`, `WINDOWS_SIGNING_PASSWORD` | secrets | a code-signing certificate with its private key (.pfx, base64) and its password | The Windows app and installer are unsigned |
| `MS_STORE_IDENTITY_NAME`, `MS_STORE_PUBLISHER`, `MS_STORE_PUBLISHER_NAME` | secrets | Partner Center → the app → Product identity: Package/Identity/Name, Package/Identity/Publisher (`CN=…`) and Package/Properties/PublisherDisplayName | No Microsoft Store package |
| `JF_LICENCE_PUBLIC_KEYS` | variable | the public keys the list of Pro codes is checked with: `id:hex` entries (a key id of 0 to 255 and 64 hex digits) separated by commas, without spaces, the line `jf-licence keygen` prints (ADR-0032; public keys are not secret) | A full release that requires codes stops at its first job; other builds accept no Pro code, and a full release with Pro free (`PRO_FREE`, v0.1.0) says so in a notice. A malformed value stops any release at its first job |
| `JF_PRO_CODES_URL` | variable | where the apps read the list of Pro codes, an `https://` address; only to move the list elsewhere (ADR-0032 §2) | The list on this repository's `pro-codes` branch, `https://raw.githubusercontent.com/OWNER/NAME/pro-codes/pro-codes.json` |
| `JF_PRO_PREVIEW` | variable | Pro Preview in the Jellyfesh Web the website serves (`web.yml`): `1` on, anything else (`0`) off, whatever the releases are | Pro Preview there is on before the first full release; after it, on while the newest full release ships with Pro free for everyone (v0.1.0) and off once it requires codes ([Full release or pre-release](#full-release-or-pre-release)) |

The signing key (`jf-licence keygen`, below) never goes into the repository
or a workflow: no workflow signs anything with it. Keep it in a password
manager.

## Jellyfesh Pro codes: the owner's steps

Codes unlock Jellyfesh Pro in the direct downloads and Jellyfesh Web
(ADR-0032). v0.1.0 ships with every Pro feature free for everyone, so its
apps take no code: these steps prepare the first release that requires
codes ([Full release or pre-release](#full-release-or-pre-release)). You
manage them on the website's controller page,
`https://OWNER.github.io/NAME/admin/`, which publishes a signed list of the
codes' hashes on the branch `pro-codes`. Apps read that list when someone
enters a code and, while the controller's switch is on, at every launch.
Nothing else is needed: no server, no account but GitHub.

1. **Make the signing key pair** once, on your own computer, outside any
   git folder (the tool refuses to write the key inside one):

   ```bash
   cargo run -p jf-licence-tool -- keygen --key-id 1 --out ~/keys/jellyfesh-pro.key
   ```

   It writes the private key (64 hex digits, readable only by you) and
   prints the public line, `1:` and 64 hex digits. Keep the key file in a
   password manager; losing it means a new key pair and a new release.
2. **Give the builds the public key**: Settings → Secrets and variables →
   Actions → Variables → New repository variable `JF_LICENCE_PUBLIC_KEYS`
   with that line (or `gh variable set JF_LICENCE_PUBLIC_KEYS --body
   "1:…"`). Releases built after this, and the website's Jellyfesh Web at
   its next deploy, accept lists signed by the key.
3. **Make a GitHub token for the controller**: your avatar → Settings →
   Developer settings → Personal access tokens → Fine-grained tokens →
   Generate new token. Resource owner: the account that owns the
   repository; an expiry date; Repository access: **Only select
   repositories** and this repository; Permissions → Repository permissions
   → **Contents: Read and write** (GitHub adds Metadata: Read-only by
   itself). Nothing else. Copy the token; GitHub shows it once. Contents
   write reaches every branch of the repository, `main` included, so treat
   the token like a password and give it a short expiry.
4. **Open the controller**, `https://OWNER.github.io/NAME/admin/`. No page
   links to it and search engines are asked to leave it out, so bookmark it.
   Paste the token and the key (or choose the key file), then **Open**. The
   key id is found among the public keys the site was built with. The key
   and the token stay in that tab's memory only, so the next visit asks for
   both, unless you tick **Remember the token on this device**. Then the
   token is stored in the browser encrypted with a key made from your
   signing key: other pages at the site's address (on GitHub Pages,
   `https://OWNER.github.io` for all your project sites, Jellyfesh Web at
   `/app/` included) can't read it. The next visit says a token is
   remembered and opens it when you enter the signing key. If it doesn't
   open (another key, or changed) or GitHub refuses it, the page forgets it
   and asks for the token. **Forget Token** removes it; **Sign Out** leaves
   it encrypted for the next visit.
5. **Add Code** makes a code and publishes the list; the first one makes the
   `pro-codes` branch (with nothing else on it, so it starts no workflow).
   The code is shown once: copy it and give it to its holder. The note you
   type (who has it) is encrypted with your key: only the controller can
   read it. **Remove** takes a code off the list; **Check a Code** says
   whether a code is listed. Changes reach the apps within about 5 minutes
   (GitHub's cache).
6. **The switch**, "Check codes at every launch": on, every launch checks
   the code, a removed code turns Pro off, and a device that can't check
   keeps Pro for 14 days from its last successful check. Off, apps stop
   checking and keep their last answer (they read the list at most once a
   day to see the switch).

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
controller with the new key and turn the switch on again. Apps of older
releases can't verify the new lists: with the switch on they keep Pro for
14 days, then pause it until they update. If the old key is lost, the list
can't change at all until a release knows the new key.

Publicly trusted code-signing certificates issued since June 2023 keep
their private key in hardware (the CA/Browser Forum's baseline
requirements), so they cannot be exported as a .pfx: `WINDOWS_SIGNING_PFX`
suits a certificate held as a file. A hardware token or a cloud signing
service needs its own signing step ([`docs/store-release.md`](store-release.md)).

## Build settings: edition, distribution and Pro

These variables decide what a build is. The release workflow sets them; a
build without them is the community edition from source, without Pro
Preview and accepting no Pro codes.

| Variable | Values | Set by | Read by |
| --- | --- | --- | --- |
| `JF_EDITION` | `community` (the default), `commercial` | `release.yml` for every job; `web.yml`'s deploy | the apps; it no longer changes which plugins a build bundles (ADR-0033 §1) |
| `JF_DISTRIBUTION` | `source` (the default), `direct`, `app-store`, `microsoft-store`, `google-play`, `web` | `release.yml` for each app; the store builds set their own | the apps, which give it to the core (`CoreConfig.distribution`); the store distributions' builds bundle no `community.unofficial.*` package (`tools/release/check_bundled_plugins.py` checks every package) |
| `JF_PRO_PREVIEW` | `1` turns Pro Preview on; anything else, or nothing, leaves it off | `release.yml` from the tag: `1` for a full release of a version in `PRO_FREE` (v0.1.0), `0` for any other full release, `1` for a pushed pre-release tag, else the **Pro Preview** box; `web.yml` from the variable `JF_PRO_PREVIEW`, else as the newest full release has it once there is one, and `1` before | every Rust build (the core), with `option_env!` |
| `JF_LICENCE_PUBLIC_KEYS` | `id:hex,id:hex` | the variable of the same name | every Rust build (`core/jf-licence`), and the website's controller (`admin/config.json`) |
| `JF_PRO_CODES_URL` | an `https://` address | `release.yml` and `web.yml`'s deploy, from the variable of the same name, else this repository's `pro-codes` branch | every Rust build (`core/jf-licence`; outside GitHub Actions, the default is `ZodiaCALs/Jellyfesh`'s list), the Flatpak manifest, and the controller |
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
plugins, and replaces the release's files and text. Likewise for the Android
keystore secrets, without which a release has no APK, and for the Apple and
Windows signing secrets. A full release is built again with the Pro Preview
its version has (on for a version in `PRO_FREE`, such as v0.1.0, off
otherwise) whatever the box says; for a pre-release, leave **Pro Preview**
as the release was built. Publishing an older full release again makes it
the latest release: afterwards, make the newest one latest again (its
release page → Edit → Set as the latest release).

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
pre-release](#full-release-or-pre-release)). A full release requires Pro
codes unless its version is in `PRO_FREE`, which holds only 0.1.0: set
`JF_LICENCE_PUBLIC_KEYS` before you tag v0.1.1 or later.
