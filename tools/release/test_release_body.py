#!/usr/bin/env python3
"""Tests for release_body.py: the Download table's rows, the Android APK official, unofficial or
missing, the macOS installer package and the Linux tarball, the installation guide, and the
Jellyfesh Pro line.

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


if __name__ == "__main__":
    unittest.main()
