#!/usr/bin/env python3
"""Tests of release_kind.py (docs/github.md, "Full release or pre-release"), and of how
release.yml and web.yml use it:

    python3 tools/release/test_release_kind.py
"""
import contextlib
import io
import json
import os
import re
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import release_kind as kind  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
KEYS = "1:" + "ab" * 32
# Full releases of versions PRO_FREE leaves off, which keep the rules of a release that requires a
# code (ProFree checks they are off the list).
UNLISTED = ("v0.1.1", "v0.2.0", "v1.0.0", "v1.2.3")


def run(*argv, env=None):
    """main()'s exit code and what it printed, with GITHUB_OUTPUT as env says (unset by default)."""
    out = io.StringIO()
    environment = {k: v for k, v in os.environ.items() if k != "GITHUB_OUTPUT"}
    environment.update(env or {})
    with mock.patch.dict(os.environ, environment, clear=True), contextlib.redirect_stdout(out):
        code = kind.main(list(argv))
    return code, out.getvalue()


def lines(path):
    with open(path, encoding="utf-8") as f:
        return f.read().splitlines()


class FullRelease(unittest.TestCase):
    def test_vxyz_of_0_1_0_or_later_is_a_full_release(self):
        for tag in ("v0.1.0", "v0.1.1", "v0.2.0", "v0.10.0", "v1.0.0", "v10.20.30"):
            self.assertTrue(kind.is_full_release(tag), tag)

    def test_0_0_x_and_tags_with_a_pre_release_part_are_not(self):
        for tag in ("v0.0.1", "v0.0.10", "v0.0.11", "v0.1.1-beta.1", "v0.1.0-rc.1", "v1.0.0-alpha"):
            self.assertFalse(kind.is_full_release(tag), tag)

    def test_anything_but_exactly_vxyz_is_not(self):
        for tag in ("0.1.0", "V0.1.0", "v0.1", "v0.1.0.1", "v0.01.0", "v00.1.0", "v0.1.0+build.1",
                    "v0.1.0\n", " v0.1.0", "v0.1.0-main-abc1234", "text-models-1", "main", ""):
            self.assertFalse(kind.is_full_release(tag), repr(tag))


class ProFree(unittest.TestCase):
    """PRO_FREE: the versions whose full release ships with every Pro feature free for everyone."""

    def test_v0_1_0_ships_with_pro_free_for_everyone(self):
        # The owner's decision of 2026-12-14: "first release with all pro functions available".
        self.assertIn("0.1.0", kind.PRO_FREE)
        self.assertTrue(kind.pro_free("v0.1.0"))

    def test_every_listed_version_is_one_a_full_release_can_have(self):
        for version in kind.PRO_FREE:
            self.assertTrue(kind.is_full_release("v" + version), version)

    def test_the_unlisted_versions_these_tests_use_are_off_the_list(self):
        for tag in UNLISTED:
            self.assertNotIn(tag[1:], kind.PRO_FREE, tag)
            self.assertFalse(kind.pro_free(tag), tag)

    def test_only_a_full_release_of_a_listed_version_is_pro_free(self):
        for tag in ("v0.1.0-rc.1", "v0.1.0-beta.1", "0.1.0", "V0.1.0", "v0.1.0.1", "v0.01.0", "v0.1.0+build.1",
                    " v0.1.0", "v0.1.0-main-abc1234", "v0.0.10", "text-models-1", ""):
            self.assertFalse(kind.pro_free(tag), repr(tag))


class Release(unittest.TestCase):
    def test_a_pushed_full_release_of_a_listed_version_is_built_with_pro_preview(self):
        outputs, notices, errors = kind.release("v0.1.0", True, None, True, KEYS)
        self.assertEqual(outputs, {"kind": "full", "prerelease": "false", "make_latest": "true", "pro_preview": "1"})
        self.assertEqual((notices, errors), ([], []))

    def test_a_listed_full_release_needs_no_public_keys_and_gives_a_notice_instead(self):
        for keys in ("", "  "):
            outputs, notices, errors = kind.release("v0.1.0", True, None, True, keys)
            self.assertEqual((outputs["kind"], outputs["pro_preview"], errors), ("full", "1", []))
            self.assertEqual([title for title, _ in notices], ["JF_LICENCE_PUBLIC_KEYS"])
            message = notices[0][1]
            for words in ("free for everyone", "no Pro code", "variable JF_LICENCE_PUBLIC_KEYS",
                          "not set", "docs/github.md"):
                self.assertIn(words, message)

    def test_a_listed_full_release_still_needs_the_plugin_signing_key(self):
        _, notices, errors = kind.release("v0.1.0", True, None, False, KEYS)
        self.assertEqual(([title for title, _ in errors], notices), (["JF_PLUGIN_SIGNING_KEY"], []))
        # Without either setting, only the secret stops it; the keys are a notice.
        _, notices, errors = kind.release("v0.1.0", True, None, False, "")
        self.assertEqual([title for title, _ in errors], ["JF_PLUGIN_SIGNING_KEY"])
        self.assertEqual([title for title, _ in notices], ["JF_LICENCE_PUBLIC_KEYS"])

    def test_a_pushed_full_release_of_an_unlisted_version_keeps_the_rules_of_one_that_requires_a_code(self):
        for tag in UNLISTED:
            outputs, notices, errors = kind.release(tag, True, None, True, KEYS)
            self.assertEqual(outputs, {"kind": "full", "prerelease": "false", "make_latest": "true",
                                       "pro_preview": "0"}, tag)
            self.assertEqual((notices, errors), ([], []))

    def test_a_full_release_without_the_plugin_signing_key_fails_and_says_why(self):
        for tag in ("v0.1.0", "v0.1.1"):
            _, _, errors = kind.release(tag, True, None, False, KEYS)
            self.assertEqual([title for title, _ in errors], ["JF_PLUGIN_SIGNING_KEY"], tag)
            message = errors[0][1]
            for words in ("secret JF_PLUGIN_SIGNING_KEY is not set", "unofficial", "turned off", "docs/github.md"):
                self.assertIn(words, message)

    def test_an_unlisted_full_release_without_the_public_keys_fails_and_says_why(self):
        for keys in ("", "  "):
            _, notices, errors = kind.release("v0.1.1", True, None, True, keys)
            self.assertEqual(([title for title, _ in errors], notices), (["JF_LICENCE_PUBLIC_KEYS"], []))
            message = errors[0][1]
            for words in ("variable JF_LICENCE_PUBLIC_KEYS is not set", "Pro code", "docs/github.md"):
                self.assertIn(words, message)

    def test_a_full_release_without_either_names_both(self):
        _, _, errors = kind.release("v1.2.3", True, None, False, "")
        self.assertEqual([title for title, _ in errors], ["JF_PLUGIN_SIGNING_KEY", "JF_LICENCE_PUBLIC_KEYS"])

    def test_pushed_pre_releases_keep_pro_preview_and_need_no_setting(self):
        for tag in ("v0.1.1-beta.1", "v0.0.11", "v1.0.0-rc.2", "v0.1.0.1"):
            outputs, notices, errors = kind.release(tag, True, None, False, "")
            self.assertEqual(outputs, {"kind": "pre-release", "prerelease": "true", "make_latest": "false",
                                       "pro_preview": "1"}, tag)
            self.assertEqual((notices, errors), ([], []))

    def test_a_pre_release_published_by_hand_follows_the_box(self):
        self.assertEqual(kind.release("v0.1.1-beta.1", True, True)[0]["pro_preview"], "1")
        self.assertEqual(kind.release("v0.1.1-beta.1", True, False)[0]["pro_preview"], "0")

    def test_an_unlisted_full_release_published_by_hand_is_built_without_pro_preview_whatever_the_box(self):
        outputs, notices, errors = kind.release("v0.1.1", True, True, True, KEYS)
        self.assertEqual((outputs["kind"], outputs["pro_preview"], errors), ("full", "0", []))
        self.assertEqual([title for title, _ in notices], ["Pro Preview off"])
        outputs, notices, _ = kind.release("v0.1.1", True, False, True, KEYS)
        self.assertEqual((outputs["pro_preview"], notices), ("0", []))
        # By hand it needs the same settings as pushed.
        self.assertEqual(len(kind.release("v0.1.1", True, False, False, "")[2]), 2)

    def test_a_listed_full_release_published_by_hand_is_built_with_pro_preview_whatever_the_box(self):
        outputs, notices, errors = kind.release("v0.1.0", True, False, True, KEYS)
        self.assertEqual((outputs["kind"], outputs["pro_preview"], errors), ("full", "1", []))
        self.assertEqual([title for title, _ in notices], ["Pro Preview on"])
        self.assertIn("free for everyone", notices[0][1])
        outputs, notices, _ = kind.release("v0.1.0", True, True, True, KEYS)
        self.assertEqual((outputs["pro_preview"], notices), ("1", []))
        # By hand it needs the same settings as pushed: the secret, and no public keys.
        _, notices, errors = kind.release("v0.1.0", True, True, False, "")
        self.assertEqual([title for title, _ in errors], ["JF_PLUGIN_SIGNING_KEY"])
        self.assertEqual([title for title, _ in notices], ["JF_LICENCE_PUBLIC_KEYS"])

    def test_test_builds_follow_the_box_and_need_no_setting(self):
        for name in ("v0.1.0", "v0.1.1-beta.1", "v0.0.10-main-abc1234"):
            for box, preview in ((True, "1"), (False, "0")):
                outputs, notices, errors = kind.release(name, False, box, False, "")
                self.assertEqual(outputs, {"kind": "test", "prerelease": "true", "make_latest": "false",
                                           "pro_preview": preview}, name)
                self.assertEqual((notices, errors), ([], []))


class ReleaseCommand(unittest.TestCase):
    def test_writes_the_outputs_and_says_what_it_decided(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "output")
            code, out = run("release", "--tag", "v0.1.1", "--publish", "true", "--plugin-signing-key", "true",
                            "--licence-public-keys", KEYS, "--output", path)
            self.assertEqual(code, 0, out)
            self.assertEqual(lines(path), ["kind=full", "prerelease=false", "make_latest=true", "pro_preview=0"])
            self.assertIn("v0.1.1: a full release", out)
            self.assertIn("Pro Preview off", out)

    def test_a_listed_full_release_without_public_keys_writes_pro_preview_on_with_a_notice(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "output")
            code, out = run("release", "--tag", "v0.1.0", "--publish", "true", "--plugin-signing-key", "true",
                            "--licence-public-keys", "", "--output", path)
            self.assertEqual(code, 0, out)
            self.assertEqual(lines(path), ["kind=full", "prerelease=false", "make_latest=true", "pro_preview=1"])
            self.assertRegex(out, r"(?m)^::notice title=JF_LICENCE_PUBLIC_KEYS::v0\.1\.0 ships with Pro free")
            self.assertNotIn("::error", out)
            self.assertIn("v0.1.0: a full release, published as the latest release (not a pre-release); Pro Preview on",
                          out)

    def test_appends_to_githubs_output_file(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "github_output")
            with open(path, "w", encoding="utf-8") as f:
                f.write("name=v0.1.1-beta.1\n")
            code, out = run("release", "--tag", "v0.1.1-beta.1", "--publish", "true", "--pro-preview-box", "",
                            env={"GITHUB_OUTPUT": path})
            self.assertEqual(code, 0, out)
            self.assertEqual(lines(path), ["name=v0.1.1-beta.1", "kind=pre-release", "prerelease=true",
                                           "make_latest=false", "pro_preview=1"])

    def test_without_an_output_file_prints_the_outputs(self):
        code, out = run("release", "--tag", "v0.0.10-main-abc1234", "--publish", "false",
                        "--pro-preview-box", "false")
        self.assertEqual(code, 0, out)
        self.assertIn("kind=test\n", out)
        self.assertIn("pro_preview=0\n", out)

    def test_a_missing_setting_is_an_error_annotation_and_writes_nothing(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "output")
            code, out = run("release", "--tag", "v0.1.1", "--publish", "true", "--output", path)
            self.assertEqual(code, 1)
            self.assertFalse(os.path.exists(path))
            self.assertRegex(out, r"(?m)^::error title=JF_PLUGIN_SIGNING_KEY::v0\.1\.1 is a full release")
            self.assertRegex(out, r"(?m)^::error title=JF_LICENCE_PUBLIC_KEYS::v0\.1\.1 is a full release")

    def test_a_listed_full_release_without_the_signing_key_is_an_error_and_writes_nothing(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "output")
            code, out = run("release", "--tag", "v0.1.0", "--publish", "true", "--output", path)
            self.assertEqual(code, 1)
            self.assertFalse(os.path.exists(path))
            self.assertRegex(out, r"(?m)^::error title=JF_PLUGIN_SIGNING_KEY::v0\.1\.0 is a full release")
            self.assertRegex(out, r"(?m)^::notice title=JF_LICENCE_PUBLIC_KEYS::")
            self.assertNotIn("::error title=JF_LICENCE_PUBLIC_KEYS", out)

    def test_the_box_on_a_full_release_is_a_notice(self):
        code, out = run("release", "--tag", "v0.1.1", "--publish", "true", "--pro-preview-box", "true",
                        "--plugin-signing-key", "true", "--licence-public-keys", KEYS)
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^::notice title=Pro Preview off::")
        self.assertIn("pro_preview=0\n", out)
        code, out = run("release", "--tag", "v0.1.0", "--publish", "true", "--pro-preview-box", "false",
                        "--plugin-signing-key", "true", "--licence-public-keys", KEYS)
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^::notice title=Pro Preview on::v0\.1\.0 ships with Pro free for everyone")
        self.assertIn("pro_preview=1\n", out)

    def test_a_boolean_that_is_not_true_or_false_is_an_error(self):
        code, out = run("release", "--tag", "v0.1.0", "--publish", "yes")
        self.assertEqual(code, 1)
        self.assertIn("::error::--publish must be true or false", out)


def gh(*releases):
    """A release list as `gh release list --json tagName,isPrerelease` prints it, newest first:
    (tag, prerelease) pairs, invented."""
    return [{"tagName": tag, "isPrerelease": prerelease} for tag, prerelease in releases]


class Website(unittest.TestCase):
    def test_the_betas_keep_pro_preview_and_text_models_1_is_not_a_jellyfesh_release(self):
        # As on GitHub before 0.1.0: text-models-1 is a full release, newer than v0.0.10.
        releases = gh(("text-models-1", False), ("v0.0.10", True), ("v0.0.9", True))
        self.assertEqual(kind.website(releases)[0], {"tag": "v0.0.10", "pro_preview": "1"})

    def test_before_the_first_full_release_the_newest_release_is_followed(self):
        releases = gh(("v0.1.0-rc.2", True), ("text-models-1", False), ("v0.0.10", True))
        outputs, why = kind.website(releases)
        self.assertEqual(outputs, {"tag": "v0.1.0-rc.2", "pro_preview": "1"})
        self.assertIn("no full release yet", why)

    def test_a_listed_full_release_is_followed_with_pro_preview_on(self):
        releases = gh(("v0.1.0", False), ("text-models-1", False), ("v0.0.10", True))
        outputs, why = kind.website(releases)
        self.assertEqual(outputs, {"tag": "v0.1.0", "pro_preview": "1"})
        self.assertIn("v0.1.0 is the newest full release", why)
        self.assertIn("free for everyone", why)
        # A newer text model's release changes nothing.
        releases = gh(("text-models-2", False), ("v0.1.0", False), ("text-models-1", False))
        self.assertEqual(kind.website(releases)[0], {"tag": "v0.1.0", "pro_preview": "1"})

    def test_an_unlisted_full_release_is_followed_without_pro_preview(self):
        releases = gh(("v0.1.1", False), ("text-models-1", False), ("v0.1.0", False), ("v0.0.10", True))
        outputs, why = kind.website(releases)
        self.assertEqual(outputs, {"tag": "v0.1.1", "pro_preview": "0"})
        self.assertIn("v0.1.1 is the newest full release", why)
        self.assertNotIn("free for everyone", why)
        releases = gh(("v0.2.0", False), ("text-models-1", False))
        self.assertEqual(kind.website(releases)[0], {"tag": "v0.2.0", "pro_preview": "0"})

    def test_a_later_pre_release_changes_neither_the_downloads_nor_pro_preview(self):
        releases = gh(("v0.1.1-beta.1", True), ("v0.1.0", False))
        self.assertEqual(kind.website(releases)[0], {"tag": "v0.1.0", "pro_preview": "1"})
        releases = gh(("v0.2.0-rc.1", True), ("v0.1.2-beta.3", True), ("text-models-2", False),
                      ("v0.1.1", False), ("v0.1.1-beta.1", True), ("v0.1.0", False), ("v0.0.10", True))
        self.assertEqual(kind.website(releases)[0], {"tag": "v0.1.1", "pro_preview": "0"})

    def test_the_newest_full_release_is_the_highest_version(self):
        # A fix to an older line, published after the newer one.
        releases = gh(("v0.1.5", False), ("v0.2.0", False), ("v0.1.4", False))
        self.assertEqual(kind.website(releases)[0], {"tag": "v0.2.0", "pro_preview": "0"})

    def test_a_full_release_needs_both_its_tag_and_githubs_mark(self):
        # Until one has both, the newest release is followed, with Pro Preview, as before.
        for tag, prerelease in (("v0.1.0", True), ("v0.1.1-beta.1", False), ("v0.0.10", False)):
            self.assertEqual(kind.website(gh((tag, prerelease)))[0], {"tag": tag, "pro_preview": "1"})
        # A newer release with a full release's tag but marked pre-release is passed over.
        releases = gh(("v0.2.1", True), ("v0.2.0", False))
        self.assertEqual(kind.website(releases)[0], {"tag": "v0.2.0", "pro_preview": "0"})
        releases = gh(("v0.1.1", True), ("v0.1.0", False))
        self.assertEqual(kind.website(releases)[0], {"tag": "v0.1.0", "pro_preview": "1"})

    def test_without_a_jellyfesh_release_pro_preview_stays_on(self):
        self.assertEqual(kind.website([])[0], {"tag": "", "pro_preview": "1"})
        self.assertEqual(kind.website(gh(("text-models-1", False)))[0], {"tag": "", "pro_preview": "1"})

    def test_drafts_are_skipped(self):
        draft = [{"tagName": "v0.2.0", "isPrerelease": False, "isDraft": True}]
        self.assertEqual(kind.website(draft + gh(("v0.1.1-beta.1", True)))[0],
                         {"tag": "v0.1.1-beta.1", "pro_preview": "1"})
        self.assertEqual(kind.website(draft + gh(("v0.1.1", False)))[0], {"tag": "v0.1.1", "pro_preview": "0"})
        self.assertEqual(kind.website(draft + gh(("v0.1.0", False)))[0], {"tag": "v0.1.0", "pro_preview": "1"})

    def test_a_set_variable_wins(self):
        full, free, beta = gh(("v0.1.1", False)), gh(("v0.1.0", False)), gh(("v0.0.10", True))
        self.assertEqual(kind.website(beta, "0")[0]["pro_preview"], "0")
        self.assertEqual(kind.website(full, "1")[0]["pro_preview"], "1")
        self.assertEqual(kind.website([], "0")[0], {"tag": "", "pro_preview": "0"})
        # Over a listed full release too: 0 turns Pro Preview off there.
        self.assertEqual(kind.website(free, "0")[0], {"tag": "v0.1.0", "pro_preview": "0"})
        self.assertIn("variable JF_PRO_PREVIEW", kind.website(free, "0")[1])
        # As every build reads JF_PRO_PREVIEW, only 1 turns it on.
        self.assertEqual(kind.website(beta, "yes")[0]["pro_preview"], "0")
        self.assertEqual(kind.website(free, "yes")[0]["pro_preview"], "0")
        self.assertIn("variable JF_PRO_PREVIEW", kind.website(full, "1")[1])
        # The variable decides Pro Preview only: the downloads still follow the full release.
        releases = gh(("v0.1.2-beta.1", True), ("v0.1.1", False))
        self.assertEqual(kind.website(releases, "1")[0], {"tag": "v0.1.1", "pro_preview": "1"})
        releases = gh(("v0.1.1-beta.1", True), ("v0.1.0", False))
        self.assertEqual(kind.website(releases, "0")[0], {"tag": "v0.1.0", "pro_preview": "0"})

    def test_a_list_it_cannot_read_is_a_problem(self):
        for releases in ({"tagName": "v0.1.0"}, [{"name": "v0.1.0"}], [{"tagName": "v0.1.0"}]):
            with self.assertRaises(kind.Problem):
                kind.website(releases)


class WebsiteCommand(unittest.TestCase):
    def test_reads_gh_s_list_and_writes_the_outputs(self):
        with tempfile.TemporaryDirectory() as d:
            listing, path = os.path.join(d, "releases.json"), os.path.join(d, "output")
            with open(listing, "w", encoding="utf-8") as f:
                json.dump(gh(("v0.1.0", False), ("text-models-1", False)), f)
            code, out = run("website", "--releases", listing, "--variable", "", "--output", path)
            self.assertEqual(code, 0, out)
            self.assertEqual(lines(path), ["tag=v0.1.0", "pro_preview=1"])
            self.assertIn("The website follows v0.1.0; Pro Preview on in its Jellyfesh Web", out)

    def test_an_unlisted_full_release_is_written_with_pro_preview_off(self):
        with tempfile.TemporaryDirectory() as d:
            listing, path = os.path.join(d, "releases.json"), os.path.join(d, "output")
            with open(listing, "w", encoding="utf-8") as f:
                json.dump(gh(("v0.1.1", False), ("v0.1.0", False)), f)
            code, out = run("website", "--releases", listing, "--variable", "", "--output", path)
            self.assertEqual(code, 0, out)
            self.assertEqual(lines(path), ["tag=v0.1.1", "pro_preview=0"])
            self.assertIn("The website follows v0.1.1; Pro Preview off in its Jellyfesh Web", out)

    def test_a_list_that_is_not_json_is_an_error(self):
        with tempfile.TemporaryDirectory() as d:
            listing = os.path.join(d, "releases.json")
            with open(listing, "w", encoding="utf-8") as f:
                f.write("HTTP 502")
            code, out = run("website", "--releases", listing, "--output", os.path.join(d, "output"))
            self.assertEqual(code, 1)
            self.assertIn("::error::", out)


def jobs(workflow):
    """A workflow's jobs as {id: text}, read from the file's indentation (no YAML library on every
    runner)."""
    with open(os.path.join(ROOT, ".github", "workflows", workflow), encoding="utf-8") as f:
        text = f.read()
    found, current = {}, None
    for line in text.split("jobs:\n", 1)[1].splitlines():
        match = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", line)
        if match:
            current = match.group(1)
            found[current] = ""
        elif current:
            found[current] += line + "\n"
    return text, found


class Workflows(unittest.TestCase):
    """The workflows take their decisions from release_kind.py."""

    PREVIEW = "JF_PRO_PREVIEW: ${{ needs.check.outputs.pro_preview }}"

    def test_release_yml_decides_in_its_first_job(self):
        text, found = jobs("release.yml")
        self.assertIn("tools/release/release_kind.py release", found["check"])
        for output in ("prerelease", "make_latest", "pro_preview"):
            self.assertIn(f"{output}: ${{{{ steps.kind.outputs.{output} }}}}", found["check"])
        # One Pro Preview for the whole run, the first job's: none for the workflow as a whole.
        self.assertNotRegex(text.split("jobs:\n", 1)[0].split("\nenv:\n", 1)[1], r"(?m)^  JF_PRO_PREVIEW:")

    def test_every_job_that_builds_an_app_takes_the_first_jobs_pro_preview(self):
        _, found = jobs("release.yml")
        for job in ("macos-app", "windows-app", "android-app", "web-app", "flatpak", "publish"):
            self.assertIn(self.PREVIEW, found[job], job)

    def test_the_release_is_published_as_the_first_job_decided(self):
        _, found = jobs("release.yml")
        publish = found["publish"]
        self.assertIn("softprops/action-gh-release@", publish)
        self.assertIn("prerelease: ${{ needs.check.outputs.prerelease }}", publish)
        self.assertIn("make_latest: ${{ needs.check.outputs.make_latest }}", publish)

    def test_web_yml_picks_the_release_it_follows_before_it_builds_jellyfesh_web(self):
        _, found = jobs("web.yml")
        deploy = found["deploy"]
        decide = deploy.index("tools/release/release_kind.py website")
        build = deploy.index("npm ci && npm run build")
        self.assertLess(decide, build)
        self.assertIn("JF_PRO_PREVIEW: ${{ steps.followed.outputs.pro_preview }}", deploy[decide:build])
        self.assertIn("PRO_PREVIEW_VARIABLE: ${{ vars.JF_PRO_PREVIEW }}", deploy[:decide])
        # The job's own JF_PRO_PREVIEW would apply before the first step decides.
        self.assertNotRegex(deploy, r"(?m)^      JF_PRO_PREVIEW:")

    def test_web_yml_lists_the_downloads_of_the_release_it_follows(self):
        _, found = jobs("web.yml")
        deploy = found["deploy"]
        # The one release list is the script's; the download list takes its tag from there.
        self.assertEqual(deploy.count("gh release list"), 1)
        self.assertLess(deploy.index("gh release list"), deploy.index("tools/release/release_kind.py website"))
        listing = deploy[deploy.index("id: release\n"):]
        self.assertIn("TAG: ${{ steps.followed.outputs.tag }}", listing)
        self.assertIn('tag="$TAG"', listing)


if __name__ == "__main__":
    unittest.main()
