# ADR-0033: Allow Unofficial Plugins: the apps include them again, and one switch allows them all

* Status: **Accepted**
* Date: 2026-12-08
* Amends: ADR-0012 §2 and its v0.0.6 amendment (the disclosure per plugin),
  ADR-0021 §4 (what commercial builds bundle), ADR-0029 §3 (the warning per
  plugin before downloads) and §5 (what the Community Plugins download is for)

## Context

For v0.1.0, the first official release, the owner asked: "make a switch for
allowing all unofficial plugins when is on", and decided on 2026-12-07:
**"Include and allow all"**. Release builds include the unofficial plugins
again, and one switch turns all of them on after a single warning.

What v0.0.10 does:
* **Distribution** (ADR-0021 §4). Every build the release workflow makes is
  the commercial edition (`JF_EDITION=commercial`). `plugins/release.sh`
  writes the unofficial NetEase Cloud Music and QQ Music packages
  (`community.unofficial.netease`, `community.unofficial.qqmusic`) to
  `dist/community-plugins/`, so no app bundles them; they are a separate
  download, `Jellyfesh-<version>-Community-Plugins.zip`, installed with
  **Install from File…**. Builds from source (`JF_EDITION=community`) bundle
  them. Jellyfesh Web bundles neither (`build-plugins.mjs` lists the official
  plugins only); its page installs them from files and reaches the services
  through the person's own relay (ADR-0022 §7).
* **Store builds** (ADR-0021 §4, amended 2026-11-18) run only the official
  plugins they ship with: the core refuses plugins from files and keeps
  community plugins off; the apps hide **Install from File…** and **Allow
  Community Plugins**. App Review 2.5.2, 2.4.5(iv) and 4.7, Google Play's
  rule on downloaded code and the Microsoft Store's policy on dynamic code all
  restrict code that changes an app after review.
* **Questions.** Three kinds, each remembered in `<data>/plugins/consent.json`:
  * **Allow Community Plugins** shows ADR-0012's disclosure (may violate the
    service's terms, may break at any time, for personal use only);
  * turning on each community plugin the first time shows it again
    (`AcknowledgeUnofficial { id }`, `PluginSummary::needs_disclosure`); a
    bundled community package is not even installed until the switch is on;
  * the first download from each community plugin shows ADR-0029 §3's
    warning ("Downloading from {Service} breaks its terms. Download only songs
    your account can already play, and keep them for yourself.";
    `AcknowledgeDownloads { plugin }`, `PluginSummary::download_warning`).
* **Packaging.** Each app decides what it bundles from the edition: macOS
  `scripts/build.sh`, the Windows project's `JfBundledPluginsExclude` and
  `build.ps1`, the Android `bundlePlugins` task and Linux `install.sh` leave
  out `community.unofficial.*` in the commercial edition. The store packages
  (Mac App Store `.pkg`, Microsoft Store `.msixbundle`, Google Play `.aab`) are
  made in the same jobs from the same `plugins` artifact, so today they leave
  them out only because the direct downloads do. Nothing checks either.

## Decision

### 1. What each build includes

* **Direct downloads include both unofficial plugins**, installed but off
  until the switch is on: the macOS disk image, Windows Setup, the Linux
  Flatpak (and tarball), the Android APK, Jellyfesh Web (`-Web.zip`) and the
  Jellyfesh Web the website serves.
* **Store packages include none**, as their policies require: the Mac App
  Store package, the Microsoft Store package and the Google Play App Bundle.
* **The distribution decides, not the edition.** `plugins/release.sh` writes
  every package to `dist/plugins/`, whatever `JF_EDITION`. Each app's build
  leaves `community.unofficial.*` out of its store package only (macOS
  `JF_DISTRIBUTION=app-store`, Windows `JfDistribution=microsoft-store`,
  Android `jellyfesh.distribution=google-play`). Linux has no store build.
  `JF_EDITION` stays a label of the build (`JFEdition`, `BuildConfig.EDITION`
  and the like) and no longer changes what it bundles.
* **The core installs the bundled unofficial plugins at start**, as it does
  the official ones (and updates them when a build brings a newer version),
  while the switch is off too, and keeps them off. A store build installs no
  community package even if one were bundled.
* **A packaging check** (`tools/release/check_bundled_plugins.py`) reads the
  built packages: every direct download must hold each
  `community.unofficial.*` package of `plugins/community`, and no store
  package may hold one. The release workflow runs it on the packages it
  makes (the disk image and the App Store package, the app Windows Setup
  installed and the Store bundle, the APK and the App Bundle, the Web zip;
  the Flatpak's files with the same rule in shell, as its build image may
  have no Python). CI runs its tests and each app's choice of packages with
  stand-in packages: `install.sh` and the macOS `scripts/bundle-plugins.sh`
  in the packaging job, the Windows project's items and Android's
  `bundlePlugins` task in their jobs; web.yml checks Jellyfesh Web's build.

### 2. One switch: Allow Unofficial Plugins

Settings › Sources ends with **Unofficial Plugins**: "Official sources are
signed by Jellyfesh. Unofficial plugins use services without their permission
and are off unless you allow them." and the switch **Allow Unofficial
Plugins** (it was Allow Community Plugins: "unofficial" says what matters
about these plugins, and the two Jellyfesh ships are built in its own
repository, not by "others").

* **Off by default.** Unofficial plugins stay installed and show "Unofficial
  plugins are turned off"; they cannot be called, searched or turned on.
  Install from File… refuses an unofficial package while the switch is off.
* **Turning it on shows one warning**, the first time only:

  > **Allow Unofficial Plugins?**
  >
  > This turns on every unofficial plugin, those that come with Jellyfesh and
  > any you install from a file.
  > * They may break the terms of the service they connect to.
  > * They may stop working at any time.
  > * Use them for personal use only.
  > * Downloading from them breaks the service's terms. Download only songs
  >   your account can already play, and keep them for yourself.
  > * Plugins you install from files are not made or checked by Jellyfesh.
  >
  > Cancel · **I Understand, Allow**

  It holds ADR-0012's disclosure and ADR-0029 §3's warning. Accepting it is
  remembered for good.
* **On: every unofficial plugin is allowed**, bundled or installed from a
  file, and turns on, with no further question per plugin and none before
  downloads. A plugin installed while it is on starts on. Each plugin's own
  Enabled switch still turns one off, and on again, without a question.
* **Off: they all stop.** Their accounts, sign-ins and settings stay. On
  again, with no second warning, they all turn on again, those turned off by
  hand too.
* **Store builds** have no switch: the core refuses to turn it on.
* **An earlier version's switch** that was on comes back off, once: the person
  turns it on and sees the one warning, which covers downloads as the earlier
  questions did not. Accounts and settings stay.
* What downloads may do is unchanged (ADR-0029 §3): only songs the account
  can play, never a preview, never a protected file.

### 3. The rule lives in the core

* **`jf_plugin_model::community::Switch`** (`on`, `warning_accepted`) is the
  rule, shared by the native core and Jellyfesh Web: `set(on, store_build)`
  (off always works; on needs the warning accepted and is refused in store
  builds), `accept(store_build)` (the warning accepted: on, for good),
  `restored(store_build)` (as kept: on only with the warning accepted, never
  in a store build), `warning_due(store_build)` and `allows(official)`. A
  change says whether the switch `turned_on` (turn every community plugin on)
  or `turned_off`.
* **The native core:**
  * `Settings::allow_community_plugins` stays the switch. `SetSettings` turns
    it off, and on only once the warning was accepted.
  * **`Command::AllowCommunityPlugins`**: the person accepted the warning (now,
    or once before). Recorded in `consent.json`
    (`unofficial_warning_accepted`); the switch turns on, and with it every
    community plugin. Refused in store builds.
  * **`SourcesSnapshot::community_warning`**: the warning is due (true until it
    is accepted once; false in store builds). Apps show it when the person
    turns the switch on, then send `AllowCommunityPlugins`; without it due,
    they send it at once.
  * `PluginHost::install_bundled` installs a package the app ships while
    community plugins are off too; it stays off and cannot be called.
  * Gone: `AcknowledgeUnofficial`, `AcknowledgeDownloads`,
    `PluginSummary::needs_disclosure` and `PluginSummary::download_warning`,
    and the per-plugin consents in `consent.json` (read no more).
* **Jellyfesh Web** follows the same rule through jf-web
  (`community_switch`): its page keeps the switch and the accepted warning
  with its settings, bundles both unofficial plugins, and reaches their
  services through the person's relay as before (docs/web-relay.md).

### 4. Community Plugins zip and the update notice: kept

* **`Jellyfesh-<version>-Community-Plugins.zip` is still published.** A
  bundled plugin the person uninstalls stays uninstalled (the core never puts
  it back); installing its package from a file is the way back, and the zip is
  where that package is. Its README and the release's text now say the apps
  include the plugins and what the zip is for.
* **The update notice stays** (ADR-0029 §5): it is how an older copy installed
  from a file (from an earlier zip) learns that this release's zip has a newer
  one. With bundling it shows only until the next start, when the core puts
  the bundled, newer version in its place; no app needed a change for it.

## Consequences

* **FFI contract change:** new `Command::AllowCommunityPlugins` and
  `SourcesSnapshot::community_warning` (default false); removed
  `AcknowledgeUnofficial`, `AcknowledgeDownloads`,
  `PluginSummary::needs_disclosure` and `download_warning`. The golden and the
  C# contract change with them.
* **Every app** (macOS, Windows, Linux, Android, Jellyfesh Web): the switch
  with the one warning in the words above (translated into Japanese,
  Simplified and Traditional Chinese), no question when a plugin is turned on,
  none before a download.
* The Community Plugins download, the website and the README say the apps
  include the unofficial plugins.
* Store packages are unchanged for their reviews; the packaging check keeps
  them so.
* Turning the switch on runs code that uses services without their
  permission, as before; the warning says so once, and it is the person's
  choice.

## Tests

* **The rule** (`jf-plugin-model`): off by default; on allows every community
  plugin; off again stops them; store builds cannot turn it on; the warning
  is accepted once and stays accepted; an earlier version's switch waits for
  the warning.
* **The core:** a community package from a file refused while off; settings
  cannot turn the switch on before the warning; `AllowCommunityPlugins` turns
  it on and every community plugin with it; one installed while on starts on;
  off keeps accounts and settings; on again without a warning; a restart keeps
  both; bundled community plugins installed but off; store builds install
  none and refuse the switch; downloads need only the switch.
* **FFI:** both directions and the JSON contract.
* **jf-web and the apps' logic:** the same rule; each app's switch and its
  warning.
* **Packaging:** the check's own tests, each app's choice of packages with
  stand-in packages in CI, and the real packages in the release workflow.
