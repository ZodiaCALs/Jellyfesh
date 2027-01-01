#!/usr/bin/env python3
"""Writes the text of a GitHub release: a Download table with one row per file, then the
installation guide, Jellyfesh Pro and a link to the release notes (release.yml's publish job;
docs/github.md).

    python3 tools/release/release_body.py --version 0.0.7 --tag v0.0.7 --repository OWNER/NAME
        --files DIR [--notarized] [--pkg-notarized] [--windows-signed] [--pro-preview]
        [--notes docs/releases/v0.0.7.md] [--out FILE]

DIR holds the release's files, named Jellyfesh-<version>-<Platform>.<ext>: the macOS disk image and
installer package, Windows Setup, the Linux Flatpak and tarball, the Android APK, Jellyfesh Web, the
community plugins and the Pro server for a NAS, which is for whoever gives out Pro codes and has a
row only when it is there. Without Jellyfesh's Android signing key the APK is an unofficial build,
Jellyfesh-<version>-Android-Unofficial.apk, signed with a temporary key (release.yml), and its row
says so. A file that is missing says it is coming instead of linking to nothing. --notarized,
--pkg-notarized and --windows-signed say whether the macOS disk image and installer package are
notarized and the Windows installer signed; without them, the row says how to open an unsigned
download. --pro-preview says Pro features are free in these builds. The installation guide is the
website's install.html (the repository's GitHub Pages address) and docs/install.md (ADR-0042).

--notes names the release notes. A hotfix rebuilds a release's files under the same version, from the
tag moved to the fixed commit (docs/github.md, "A hotfix"), and the notes get a "## Hotfix, <date>"
section, the newest first; the text then starts by saying when the files were updated, linking to it,
and that Check for Updates doesn't offer the same version again.
"""
import argparse
import os
import re
import sys

# (row, file name after "Jellyfesh-<version>-", requirements)
ROWS = [
    ("macOS", "macOS.dmg", "macOS 14.2 or later, Apple silicon or Intel"),
    ("macOS installer", "macOS.pkg", "macOS 14.2 or later, Apple silicon or Intel"),
    ("Windows", "Windows-Setup.exe", "Windows 10 version 1809 or later, x64 or Arm64"),
    ("Linux", "Linux.flatpak", "x86_64, with Flatpak"),
    ("Linux tarball", "Linux-x86_64.tar.gz",
     "x86_64, GTK 4.14 and libadwaita 1.5 or later (Ubuntu 24.04, Debian 13, Fedora 40 or later)"),
    ("Android", "Android.apk", "Android 8.0 or later"),
    ("Web", "Web.zip", "A current browser; a web server of your own"),
    ("Community plugins", "Community-Plugins.zip", "The macOS, Windows, Linux or Android app"),
    ("Pro server", "Pro-Server.zip", "A NAS or computer with Docker or Node 22.16 or later"),
]
# Rows that are left out when their file is missing: nobody waits for these.
OPTIONAL = {"Pro server"}
# A platform's file when the release was built without Jellyfesh's signing key for it: an
# unofficial build, signed with a temporary key made for that build (release.yml).
UNOFFICIAL = {"Android": "Android-Unofficial.apk"}


def how_to(platform, name, args):
    """The 'How to install' cell of a platform whose file exists."""
    if platform == "macOS":
        text = "Open the disk image and drag Jellyfesh to Applications, or any folder you like."
        if not args.notarized:
            text += (" Not notarized yet: the first time, open System Settings › Privacy & Security"
                     " and choose Open Anyway.")
        return text
    if platform == "macOS installer":
        text = ("Open it: its steps show the guide, then install Jellyfesh for you only (~/Applications) or"
                " for all users (/Applications). For another folder, use the disk image.")
        if not args.pkg_notarized:
            text += (" Not signed and notarized yet: if macOS won't open it, choose Open Anyway in System"
                     " Settings › Privacy & Security.")
        return text
    if platform == "Windows":
        text = ("Run it: after the guide, choose for you only (no administrator rights) or for all users,"
                " and the folder; it adds a Start menu shortcut and updates an earlier version where it is.")
        if not args.windows_signed:
            text += " Not signed yet: if SmartScreen appears, choose More info, then Run anyway."
        return text
    if platform == "Linux":
        return f"`flatpak install --user {name}`; the GNOME runtime comes from Flathub."
    if platform == "Linux tarball":
        return ("Unpack it and run `./install.sh`: it shows the guide, asks where to install (`~/.local` by"
                " default, `/usr/local` with sudo, or another folder), adds Jellyfesh to the applications"
                " menu and writes an uninstall script. Its README lists the packages it needs.")
    if platform == "Android":
        return "Open it on your device and allow installing apps from this source when Android asks."
    if platform == "Web":
        return "Unzip it onto any web server, at any path."
    if platform == "Community plugins":
        return ("The unofficial NetEase Cloud Music and QQ Music plugins as files. The apps above include"
                " them, off until Settings › Sources › Allow Unofficial Plugins is on; the zip is for"
                " installing one again with Install from File… (see the README inside).")
    if platform == "Pro server":
        return ("No app: only whoever gives out Jellyfesh Pro codes needs it, to run the Pro server at home."
                " The guide is inside; most systems get the same server from GitHub by themselves.")
    raise ValueError(platform)


def how_to_unofficial(platform):
    """The 'How to install' cell of a platform whose file is an unofficial build."""
    if platform == "Android":
        return ("**Unofficial build**, signed with a temporary key made for this release, not Jellyfesh's"
                " Android release key. Open it on your device and allow installing apps from this source"
                " when Android asks. A later version can't install over it: uninstall this one first,"
                " which removes Jellyfesh's settings and sign-ins on the device.")
    raise ValueError(platform)


def coming(platform):
    return "Coming soon: not in this release yet."


def hotfixes(path):
    """The "## Hotfix, <date>" headings of the release notes at path, in their order (the newest
    first); none when there is no such file."""
    if not path or not os.path.isfile(path):
        return []
    with open(path, encoding="utf-8") as fh:
        return [line[3:].strip() for line in fh if re.match(r"## Hotfix\b", line)]


def anchor(heading):
    """GitHub's link anchor for a heading: lower case, without punctuation, spaces as hyphens."""
    return re.sub(r"[^\w\- ]", "", heading.lower()).replace(" ", "-")


def updated(headings, version, notes, unofficial_android):
    """The paragraph that opens the text of a release whose files a hotfix replaced, or None."""
    if not headings:
        return None
    latest = headings[0]
    date = re.search(r"\d{4}-\d{2}-\d{2}", latest)
    when = f"on {date.group(0)}" if date else "after the release"
    text = (f"**Updated {when}** with fixes, still version {version} ([what changed]({notes}#{anchor(latest)}))."
            f" Check for Updates doesn't offer the same version again: if you downloaded {version} before"
            f" then, download it again here.")
    if unofficial_android:
        text += " On Android, uninstall the earlier one first: each unofficial build has a key of its own."
    return text


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--version", required=True, help="the version in the file names, e.g. 0.0.7")
    parser.add_argument("--tag", required=True, help="the release's tag, e.g. v0.0.7")
    parser.add_argument("--repository", required=True, help="OWNER/NAME on GitHub")
    parser.add_argument("--files", required=True, help="the folder with the release's files")
    parser.add_argument("--notarized", action="store_true")
    parser.add_argument("--pkg-notarized", action="store_true")
    parser.add_argument("--windows-signed", action="store_true")
    parser.add_argument("--pro-preview", action="store_true")
    parser.add_argument("--notes", help="the release notes, docs/releases/<tag>.md: their hotfixes")
    parser.add_argument("--out", help="write here instead of standard output")
    args = parser.parse_args()

    base = f"https://github.com/{args.repository}/releases/download/{args.tag}"
    notes = f"https://github.com/{args.repository}/blob/{args.tag}/docs/releases/{args.tag}.md"
    lines = []
    unofficial_android = (not os.path.isfile(os.path.join(args.files, f"Jellyfesh-{args.version}-Android.apk"))
                          and os.path.isfile(os.path.join(args.files,
                                                          f"Jellyfesh-{args.version}-{UNOFFICIAL['Android']}")))
    hotfix = updated(hotfixes(args.notes), args.version, notes, unofficial_android)
    if hotfix:
        lines += [hotfix, ""]
    lines += [
        "## Download",
        "",
        "| | File | Requirements | How to install |",
        "| --- | --- | --- | --- |",
    ]
    for platform, suffix, requirements in ROWS:
        name = f"Jellyfesh-{args.version}-{suffix}"
        unofficial = f"Jellyfesh-{args.version}-{UNOFFICIAL[platform]}" if platform in UNOFFICIAL else None
        title = f"**{platform}**"
        if os.path.isfile(os.path.join(args.files, name)):
            cell, install = f"[{name}]({base}/{name})", how_to(platform, name, args)
        elif unofficial and os.path.isfile(os.path.join(args.files, unofficial)):
            title += " (unofficial)"
            cell, install = f"[{unofficial}]({base}/{unofficial})", how_to_unofficial(platform)
        elif platform in OPTIONAL:
            continue
        else:
            cell, install = "—", coming(platform)
        lines.append(f"| {title} | {cell} | {requirements} | {install} |")
    owner, _, repository_name = args.repository.partition("/")
    guide = f"https://{owner.lower()}.github.io/{repository_name}/install.html"
    lines += [
        "",
        f"**Installing:** where each file installs, how to choose another place, and how to uninstall"
        f" it are in [the installation guide]({guide})"
        f" ([docs/install.md](https://github.com/{args.repository}/blob/{args.tag}/docs/install.md)).",
        "",
        "Every file's SHA-256 is in [SHA256SUMS.txt]"
        f"({base}/SHA256SUMS.txt): check a download with `sha256sum -c --ignore-missing SHA256SUMS.txt`"
        " on Linux, `shasum -a 256 FILE` on macOS or `Get-FileHash FILE` on Windows.",
        "",
    ]
    if args.pro_preview:
        lines.append("**Jellyfesh Pro** (AI Lyrics, AI Sorting and Customize) is free in these preview builds"
                     " (Pro Preview). In full releases it is a one-time purchase: in the app stores, or with"
                     " a Pro code, which is the only way on Linux and in Jellyfesh Web.")
    else:
        lines.append("**Jellyfesh Pro** (AI Lyrics, AI Sorting and Customize) is a one-time purchase, unlocked in these apps"
                     " with a Pro code (Settings › Extensions › Jellyfesh Pro › Enter Code…); on Linux and in"
                     " Jellyfesh Web a code is the only way. Apps with a code check it on GitHub when they open.")
    lines += ["", f"[What's new in Jellyfesh {args.version}: the release notes]({notes})", ""]
    text = "\n".join(lines)
    if args.out:
        with open(args.out, "w", encoding="utf-8") as fh:
            fh.write(text)
    else:
        sys.stdout.write(text)


if __name__ == "__main__":
    main()
