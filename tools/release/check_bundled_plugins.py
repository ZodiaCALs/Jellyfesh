#!/usr/bin/env python3
"""Checks which plugins the built packages bundle (ADR-0033 §1):

    python3 tools/release/check_bundled_plugins.py [--direct PATH]... [--store PATH]...
    python3 tools/release/check_bundled_plugins.py --expected

* Every direct download (--direct: the macOS disk image and installer
  package, Windows Setup's installed app, the Linux Flatpak's files and
  tarball, the Android APK, Jellyfesh Web)
  holds each unofficial plugin of plugins/community, <id>.jfpkg with the id in
  its manifest.toml. The app installs them and keeps them off until Allow
  Unofficial Plugins is on.
* No store package (--store: the Mac App Store package, the Microsoft Store
  package, the Google Play App Bundle) holds any unofficial plugin
  (community.unofficial.*.jfpkg), as App Review, Google Play and the
  Microsoft Store require.

PATH is a folder (every file under it), a zip archive (.zip, .apk, .aab,
.msix, .msixbundle, .appx, .appxbundle, with the archives inside it read too),
a tarball (.tar.gz, .tgz: its names, nothing extracted), a disk image (.dmg:
attached read-only with hdiutil, on macOS only) or an installer package (.pkg:
expanded with pkgutil, on macOS only).

--expected prints the package names every direct download must hold, one per
line (ci.yml makes stand-in packages with them). Exits 1 and names each
problem. Runs on the Python 3 of every runner, 3.9 and later.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
COMMUNITY = os.path.join(ROOT, "plugins", "community")
# Every unofficial plugin's id starts so (plugins/release.sh names their packages after it).
UNOFFICIAL = "community.unofficial."
PACKAGE = ".jfpkg"
ARCHIVES = (".zip", ".apk", ".aab", ".msix", ".msixbundle", ".appx", ".appxbundle")


class Problem(Exception):
    """A package that cannot be read, or plugins/community without what the check needs."""


def expected(community=COMMUNITY):
    """The package names of plugins/community's plugins, sorted: <id>.jfpkg for each folder with a
    manifest.toml."""
    names = []
    for entry in sorted(os.listdir(community)):
        manifest = os.path.join(community, entry, "manifest.toml")
        if not os.path.isfile(manifest):
            continue
        with open(manifest, encoding="utf-8") as f:
            match = re.search(r'^id\s*=\s*"([^"]+)"', f.read(), re.MULTILINE)
        if not match:
            raise Problem(f"{manifest} has no id")
        if not match.group(1).startswith(UNOFFICIAL):
            raise Problem(f"{manifest}: the id {match.group(1)} does not start with {UNOFFICIAL}")
        names.append(match.group(1) + PACKAGE)
    if not names:
        raise Problem(f"{community} has no plugin (no manifest.toml)")
    return names


def packages(path):
    """The names of the .jfpkg files in path: a folder, a zip archive, a disk image or an installer
    package."""
    if os.path.isdir(path):
        return in_folder(path)
    if not os.path.isfile(path):
        raise Problem(f"{path} does not exist")
    lower = path.lower()
    if lower.endswith(ARCHIVES):
        try:
            with zipfile.ZipFile(path) as archive:
                return in_archive(archive)
        except zipfile.BadZipFile as e:
            raise Problem(f"{path} is not a zip archive ({e})")
    if lower.endswith((".tar.gz", ".tgz")):
        try:
            with tarfile.open(path, "r:gz") as archive:
                return {name.rsplit("/", 1)[-1] for name in archive.getnames() if name.endswith(PACKAGE)}
        except (tarfile.TarError, OSError) as e:
            raise Problem(f"{path} is not a gzipped tarball ({e})")
    if lower.endswith(".dmg"):
        return in_disk_image(path)
    if lower.endswith(".pkg"):
        return in_installer(path)
    raise Problem(f"{path} is not a folder, a zip archive, a tarball, a disk image or an installer package")


def in_folder(folder):
    """The .jfpkg files under folder. Links to folders are not followed (a disk image links to
    /Applications)."""
    found = set()
    for _, _, files in os.walk(folder):
        found.update(name for name in files if name.endswith(PACKAGE))
    return found


def in_archive(archive):
    """The .jfpkg files in a zip archive, and in the archives inside it (a .msixbundle holds an
    .msix per architecture)."""
    found = set()
    for name in archive.namelist():
        base = name.replace("\\", "/").rsplit("/", 1)[-1]
        if base.endswith(PACKAGE):
            found.add(base)
        elif base.lower().endswith(ARCHIVES):
            with tempfile.TemporaryDirectory() as scratch:
                inner = os.path.join(scratch, "inner.zip")
                with archive.open(name) as source, open(inner, "wb") as target:
                    shutil.copyfileobj(source, target)
                try:
                    with zipfile.ZipFile(inner) as nested:
                        found |= in_archive(nested)
                except zipfile.BadZipFile as e:
                    raise Problem(f"{name} inside the archive is not a zip archive ({e})")
    return found


def macos_only(path, tool):
    if sys.platform != "darwin":
        raise Problem(f"{path}: reading it needs macOS ({tool})")


def in_disk_image(path):
    """The .jfpkg files in a disk image, attached read-only for the time it takes (three tries:
    hdiutil sometimes answers "Resource temporarily unavailable" on CI runners)."""
    macos_only(path, "hdiutil")
    mount = tempfile.mkdtemp(prefix="jf-dmg-")
    try:
        attach = ["hdiutil", "attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", mount, path]
        for attempt in range(3):
            if attempt:
                time.sleep(5)
            done = subprocess.run(attach, stdout=subprocess.DEVNULL)
            if done.returncode == 0:
                break
        else:
            raise Problem(f"{path}: hdiutil could not attach it (exit {done.returncode})")
        try:
            return in_folder(mount)
        finally:
            if subprocess.run(["hdiutil", "detach", mount, "-quiet"]).returncode != 0:
                subprocess.run(["hdiutil", "detach", mount, "-force", "-quiet"])
    finally:
        try:
            os.rmdir(mount)
        except OSError:
            pass


def in_installer(path):
    """The .jfpkg files in an installer package, expanded with its payloads."""
    macos_only(path, "pkgutil")
    with tempfile.TemporaryDirectory(prefix="jf-pkg-") as scratch:
        expanded = os.path.join(scratch, "expanded")
        subprocess.run(["pkgutil", "--expand-full", path, expanded], check=True, stdout=subprocess.DEVNULL)
        return in_folder(expanded)


def check(direct, store, names):
    """What is wrong with the packages, as sentences; prints what each one holds."""
    problems = []
    for path in direct:
        found = packages(path)
        print(f"{path} (direct download): {', '.join(sorted(found)) or 'no plugins'}")
        missing = [name for name in names if name not in found]
        if missing:
            problems.append(f"{path} is a direct download without {', '.join(missing)}")
    for path in store:
        found = packages(path)
        print(f"{path} (store package): {', '.join(sorted(found)) or 'no plugins'}")
        if not found:
            print(f"warning: {path} holds no plugins at all; is it the package the store gets?", file=sys.stderr)
        unofficial = sorted(name for name in found if name.startswith(UNOFFICIAL))
        if unofficial:
            problems.append(f"{path} is a store package with {', '.join(unofficial)}")
    return problems


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--direct", action="append", default=[], metavar="PATH",
                        help="a direct download: must hold every unofficial plugin")
    parser.add_argument("--store", action="append", default=[], metavar="PATH",
                        help="a store package: must hold no unofficial plugin")
    parser.add_argument("--expected", action="store_true",
                        help="print the package names every direct download must hold")
    parser.add_argument("--community", default=COMMUNITY, help=argparse.SUPPRESS)
    args = parser.parse_args(argv)
    try:
        names = expected(args.community)
        if args.expected:
            print("\n".join(names))
            return 0
        if not args.direct and not args.store:
            parser.error("give --direct or --store (or --expected)")
        problems = check(args.direct, args.store, names)
    except (Problem, subprocess.CalledProcessError) as e:
        problems = [str(e)]
    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    if not problems:
        print(f"ok: every direct download holds {', '.join(names)}; no store package holds an unofficial plugin")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
