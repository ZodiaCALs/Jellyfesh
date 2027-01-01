#!/usr/bin/env python3
"""Tests for release_body.py: the Download table's rows, the Android APK official, unofficial or
missing, the macOS installer package and the Linux tarball, the Pro server, the installation guide,
the Jellyfesh Pro line, and the paragraph a hotfix adds.

    python3 tools/release/test_release_body.py
"""
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "release_body.py")


def body(files, *flags):
    """The release text for a folder holding the given file names (empty files)."""
    with tempfile.TemporaryDirectory() as folder:
        for name in files:
            open(os.path.join(folder, name), "w").close()
        result = subprocess.run(
            [sys.executable, SCRIPT, "--version", "0.1.0", "--tag", "v0.1.0", "--repository", "OWNER/NAME",
             "--files", folder, *flags],
            check=True, capture_output=True, text=True)
        return result.stdout


def row(text, platform):
    """The table row of a platform."""
    rows = [line for line in text.splitlines() if line.startswith(f"| **{platform}**")]
    assert len(rows) == 1, (platform, rows)
    return rows[0]


class AndroidRow(unittest.TestCase):
    def test_signed_with_the_release_key(self):
        android = row(body(["Jellyfesh-0.1.0-Android.apk"]), "Android")
        self.assertIn("[Jellyfesh-0.1.0-Android.apk](https://github.com/OWNER/NAME/releases/download/v0.1.0/"
                      "Jellyfesh-0.1.0-Android.apk)", android)
        self.assertTrue(android.startswith("| **Android** |"))
        self.assertNotIn("nofficial", android)

    def test_an_unofficial_build(self):
        android = row(body(["Jellyfesh-0.1.0-Android-Unofficial.apk"]), "Android")
        self.assertTrue(android.startswith("| **Android** (unofficial) |"))
        self.assertIn("[Jellyfesh-0.1.0-Android-Unofficial.apk](https://github.com/OWNER/NAME/releases/download/"
                      "v0.1.0/Jellyfesh-0.1.0-Android-Unofficial.apk)", android)
        self.assertIn("temporary key", android)
        self.assertIn("A later version can't install over it", android)

    def test_the_release_key_wins_over_an_unofficial_build(self):
        android = row(body(["Jellyfesh-0.1.0-Android.apk", "Jellyfesh-0.1.0-Android-Unofficial.apk"]), "Android")
        self.assertTrue(android.startswith("| **Android** |"))
        self.assertNotIn("Unofficial.apk", android)

    def test_no_apk_is_coming(self):
        android = row(body(["Jellyfesh-0.1.0-macOS.dmg"]), "Android")
        self.assertIn("| — |", android)
        self.assertIn("Coming soon", android)


class ProServerRow(unittest.TestCase):
    """The Pro server for a NAS (ADR-0058 §2)."""

    def test_it_says_whom_it_is_for(self):
        server = row(body(["Jellyfesh-0.1.0-Pro-Server.zip"]), "Pro server")
        self.assertIn("[Jellyfesh-0.1.0-Pro-Server.zip](https://github.com/OWNER/NAME/releases/download/v0.1.0/"
                      "Jellyfesh-0.1.0-Pro-Server.zip)", server)
        self.assertIn("only whoever gives out Jellyfesh Pro codes", server)

    def test_without_it_there_is_no_row(self):
        text = body(["Jellyfesh-0.1.0-macOS.dmg"])
        self.assertNotIn("Pro server", text)
        self.assertIn("Coming soon", row(text, "Web"))


class InstallerRows(unittest.TestCase):
    """The macOS installer package and the Linux tarball (ADR-0042)."""

    def test_the_macos_installer_package(self):
        text = body(["Jellyfesh-0.1.0-macOS.dmg", "Jellyfesh-0.1.0-macOS.pkg"])
        pkg = row(text, "macOS installer")
        self.assertIn("[Jellyfesh-0.1.0-macOS.pkg](https://github.com/OWNER/NAME/releases/download/v0.1.0/"
                      "Jellyfesh-0.1.0-macOS.pkg)", pkg)
        self.assertIn("for you only (~/Applications) or for all users (/Applications)", pkg)
        self.assertIn("Open Anyway", pkg)
        dmg = row(text, "macOS")
        self.assertIn("Jellyfesh-0.1.0-macOS.dmg)", dmg)
        self.assertIn("or any folder you like", dmg)
        self.assertNotIn(".pkg", dmg)
        notarized = row(body(["Jellyfesh-0.1.0-macOS.pkg"], "--pkg-notarized"), "macOS installer")
        self.assertNotIn("Open Anyway", notarized)

    def test_the_linux_tarball(self):
        text = body(["Jellyfesh-0.1.0-Linux.flatpak", "Jellyfesh-0.1.0-Linux-x86_64.tar.gz"])
        tarball = row(text, "Linux tarball")
        self.assertIn("[Jellyfesh-0.1.0-Linux-x86_64.tar.gz](https://github.com/OWNER/NAME/releases/download/"
                      "v0.1.0/Jellyfesh-0.1.0-Linux-x86_64.tar.gz)", tarball)
        self.assertIn("`./install.sh`", tarball)
        self.assertIn("`~/.local` by default, `/usr/local` with sudo", tarball)
        self.assertIn("GTK 4.14 and libadwaita 1.5", tarball)
        self.assertIn("flatpak install --user Jellyfesh-0.1.0-Linux.flatpak", row(text, "Linux"))

    def test_missing_installers_are_coming(self):
        text = body(["Jellyfesh-0.1.0-macOS.dmg"])
        self.assertIn("Coming soon", row(text, "macOS installer"))
        self.assertIn("Coming soon", row(text, "Linux tarball"))

    def test_the_installation_guide_is_linked(self):
        text = body([])
        self.assertIn("[the installation guide](https://owner.github.io/NAME/install.html)", text)
        self.assertIn("[docs/install.md](https://github.com/OWNER/NAME/blob/v0.1.0/docs/install.md)", text)

    def test_windows_setup_says_where_it_installs(self):
        windows = row(body(["Jellyfesh-0.1.0-Windows-Setup.exe"]), "Windows")
        self.assertIn("for you only (no administrator rights) or for all users", windows)
        self.assertIn("SmartScreen", windows)
        self.assertNotIn("SmartScreen", row(body(["Jellyfesh-0.1.0-Windows-Setup.exe"], "--windows-signed"), "Windows"))


class OtherRows(unittest.TestCase):
    def test_only_android_has_an_unofficial_build(self):
        text = body(["Jellyfesh-0.1.0-Windows-Setup.exe"])
        self.assertTrue(row(text, "Windows").startswith("| **Windows** |"))
        self.assertIn("Coming soon", row(text, "macOS"))

    def test_jellyfesh_pro(self):
        self.assertIn("unlocked in these apps with a Pro code", body([]))
        self.assertIn("free in these preview builds", body([], "--pro-preview"))


def body_with_notes(notes, files=(), *flags):
    """The release text when the release notes say notes."""
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "v0.1.0.md")
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(notes)
        return body(list(files), "--notes", path, *flags)


NOTES = "# Jellyfesh v0.1.0\n\nReleased **2026-12-19**.\n\n## Highlights\n\n- Things.\n"


class Hotfix(unittest.TestCase):
    """A hotfix replaces a release's files under the same version (docs/github.md, "A hotfix")."""

    def test_no_hotfix_starts_with_the_downloads(self):
        self.assertTrue(body_with_notes(NOTES).startswith("## Download\n"))
        self.assertTrue(body([], "--notes", "/nonexistent/v0.1.0.md").startswith("## Download\n"))
        self.assertTrue(body([]).startswith("## Download\n"))

    def test_a_hotfix_says_when_and_links_to_it(self):
        notes = NOTES.replace("## Highlights", "## Hotfix, 2026-12-23\n\nFixed things.\n\n## Highlights")
        text = body_with_notes(notes, ["Jellyfesh-0.1.0-Android.apk"])
        first = text.split("\n\n")[0]
        self.assertTrue(first.startswith(
            "**Updated on 2026-12-23** with fixes, still version 0.1.0 ([what changed]"
            "(https://github.com/OWNER/NAME/blob/v0.1.0/docs/releases/v0.1.0.md#hotfix-2026-12-23))."), first)
        self.assertIn("Check for Updates doesn't offer the same version again", first)
        self.assertIn("download it again here.", first)
        self.assertNotIn("Android", first)
        self.assertIn("\n\n## Download\n", text)

    def test_the_newest_hotfix_comes_first(self):
        notes = NOTES.replace("## Highlights",
                              "## Hotfix, 2027-01-05\n\nMore.\n\n## Hotfix, 2026-12-23\n\nFixed.\n\n## Highlights")
        first = body_with_notes(notes).split("\n\n")[0]
        self.assertIn("**Updated on 2027-01-05**", first)
        self.assertIn("#hotfix-2027-01-05)", first)

    def test_an_unofficial_apk_is_uninstalled_first(self):
        notes = NOTES.replace("## Highlights", "## Hotfix, 2026-12-23\n\n## Highlights")
        first = body_with_notes(notes, ["Jellyfesh-0.1.0-Android-Unofficial.apk"]).split("\n\n")[0]
        self.assertIn("On Android, uninstall the earlier one first", first)

    def test_a_heading_that_only_starts_alike_is_no_hotfix(self):
        notes = NOTES.replace("## Highlights", "## Hotfixes planned\n\n## Highlights")
        self.assertTrue(body_with_notes(notes.replace("Hotfixes", "Hotfixing")).startswith("## Download\n"))


if __name__ == "__main__":
    unittest.main()
