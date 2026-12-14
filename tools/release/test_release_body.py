#!/usr/bin/env python3
"""Tests for release_body.py: the Download table's rows, the Android APK official, unofficial or
missing, and the Jellyfesh Pro line.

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
