#!/usr/bin/env python3
"""Tests for install_guide.py: the guides in the repository are the generator's (builds without the
Jellyfesh Pro server), every guide says what entering a code sends, and --pro-server's guides say
the device signs in with the server instead (ADR-0042, ADR-0043 §8), in the apps' own words.

    python3 tools/release/test_install_guide.py
"""
import json
import os
import re
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SCRIPT = os.path.join(HERE, "install_guide.py")
sys.path.insert(0, HERE)

import install_guide  # noqa: E402

# Which languages each guide holds: one per file, or all four in the README files.
LANG_OF_FILE = {"en": "en", "ja": "ja", "zh-Hans": "zh-Hans", "zh-Hant": "zh-Hant", "zh_CN": "zh-Hans", "zh_TW": "zh-Hant"}


def languages(path):
    """The languages of the guide at a path relative to the repository."""
    name = os.path.basename(path)
    folder = os.path.basename(os.path.dirname(path))
    if name in ("ReadMe.txt", "README.txt"):
        return install_guide.LANGS
    if folder.endswith(".lproj"):
        return [LANG_OF_FILE[folder[: -len(".lproj")]]]
    return [LANG_OF_FILE[os.path.splitext(name)[0]]]


def flat(text):
    """Text without white space, so that a sentence wrapped across lines (the tarball's guides) or
    marked up (the installer package's pages) is still found."""
    return re.sub(r"\s+", "", text)


class Guides(unittest.TestCase):
    def test_the_repository_holds_the_guides_of_builds_without_a_pro_server(self):
        result = subprocess.run([sys.executable, SCRIPT, "--check"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        for relative, content in install_guide.outputs().items():
            with open(os.path.join(ROOT, relative), encoding="utf-8") as fh:
                self.assertEqual(fh.read(), content, relative)

    def test_every_guide_says_what_a_code_sends_in_its_build(self):
        for server in (False, True):
            for relative, content in install_guide.outputs(server).items():
                if not relative.endswith(("readme.html", ".txt")):
                    continue  # the package's Introduction and Summary have no privacy part
                for lang in languages(relative):
                    words = install_guide.COMMON[lang]
                    said, unsaid = ((words["privacy_server"], words["privacy_code"]) if server
                                    else (words["privacy_code"], words["privacy_server"]))
                    self.assertIn(flat(said), flat(content), f"{relative} ({lang}, server={server})")
                    self.assertNotIn(flat(unsaid), flat(content), f"{relative} ({lang}, server={server})")

    def test_only_the_privacy_part_changes_with_a_pro_server(self):
        without, with_server = install_guide.outputs(), install_guide.outputs(True)
        self.assertEqual(without.keys(), with_server.keys())
        for relative in without:
            restored = flat(with_server[relative])
            for lang in languages(relative):
                words = install_guide.COMMON[lang]
                restored = restored.replace(flat(words["privacy_server"]), flat(words["privacy_code"]))
            self.assertEqual(restored, flat(without[relative]), relative)

    def test_the_sentences_are_the_apps_welcome_guides(self):
        # The apps' welcome guide says the same in every language (Jellyfesh Web's catalogue is the
        # reference, docs/translations.md).
        english = install_guide.COMMON["en"]
        for lang in ("ja", "zh-Hans", "zh-Hant"):
            with open(os.path.join(ROOT, "platforms", "web", "src", "lib", "i18n", f"{lang}.json"), encoding="utf-8") as fh:
                catalogue = json.load(fh)
            for key in ("privacy_code", "privacy_server"):
                self.assertEqual(catalogue.get(english[key]), install_guide.COMMON[lang][key], f"{lang} {key}")

    def test_an_unknown_option_is_refused(self):
        result = subprocess.run([sys.executable, SCRIPT, "--pro-sever"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn("unknown option --pro-sever", result.stderr)


if __name__ == "__main__":
    unittest.main()
