#!/usr/bin/env python3
"""Full release or pre-release: what release.yml makes of a tag, and the Pro Preview of the
Jellyfesh Web the website serves (docs/github.md, "Full release or pre-release"):

    python3 tools/release/release_kind.py release --tag NAME --publish true|false
        [--pro-preview-box true|false] [--plugin-signing-key true|false]
        [--licence-public-keys VALUE] [--output FILE]
    python3 tools/release/release_kind.py website --releases FILE [--variable VALUE]
        [--output FILE]

* A full release is a tag vX.Y.Z of 0.1.0 or later with no pre-release part (v0.1.0, v1.2.3).
  It is published as a GitHub release that is not a pre-release and is marked latest, it is
  built without Pro Preview (JF_PRO_PREVIEW=0), and it needs two settings, checked before
  anything is built: the secret JF_PLUGIN_SIGNING_KEY (without it the official plugins are
  unsigned, count as unofficial and start turned off behind Allow Unofficial Plugins) and the
  variable JF_LICENCE_PUBLIC_KEYS (without it no Pro code can unlock Jellyfesh Pro).
* Every other version tag (v0.0.11, v0.1.1-beta.1) is a pre-release, as every release before
  0.1.0 was: marked pre-release and not latest, with Pro Preview on for a pushed tag and as the
  Run workflow box says when started by hand.
* A run that publishes nothing (Run workflow without "Publish") is a test build: the box decides
  Pro Preview, and no setting is required.

`release` (release.yml's first job) takes the build's name, whether it is published, the box
(empty for a pushed tag), whether the secret is set (never its value) and the variable. It writes
kind (full, pre-release or test), prerelease, make_latest and pro_preview as name=value lines,
and exits 1 with an error naming each setting a full release is missing.

`website` (web.yml's deploy) takes `gh release list --exclude-drafts --json
tagName,isPrerelease`, newest first. The newest Jellyfesh release is the first whose tag is a
version (v and a digit): text-models-1, the release AI Sorting's model comes from, is not one. A
set repository variable JF_PRO_PREVIEW (--variable) wins; otherwise Pro Preview is off once the
newest Jellyfesh release is a full release (not marked pre-release on GitHub, with a full
release's tag), and on while it is a pre-release or there is none. It writes tag (the newest
release's, or nothing) and pro_preview.

Both write to FILE, by default $GITHUB_OUTPUT when it is set, else standard output, and print
what they decided. Runs on the Python 3 of every runner, 3.9 and later.
"""
import argparse
import json
import os
import re
import sys

# A full release's tag: vX.Y.Z and nothing after it, without leading zeros (SemVer 2.0.0 §2).
FULL_TAG = re.compile(r"v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
# The first version that is a full release; every release before it was a public beta.
FIRST_FULL = (0, 1, 0)
# A tag web.yml takes for one of Jellyfesh's own releases (v0.0.10, v0.1.0, …).
JELLYFESH_TAG = re.compile(r"v[0-9]")
DOCS = "docs/github.md"


class Problem(Exception):
    """Input the script cannot decide from."""


def is_full_release(tag):
    """Whether a tag names a full release: vX.Y.Z of 0.1.0 or later, with no pre-release part."""
    match = FULL_TAG.fullmatch(tag)
    return bool(match) and tuple(int(part) for part in match.groups()) >= FIRST_FULL


def boolean(text, name):
    """'true' or 'false', as GitHub Actions writes a boolean, as a bool."""
    if text in ("true", "false"):
        return text == "true"
    raise Problem(f"{name} must be true or false, not {text!r}")


def release(tag, publish, box=None, signing_key=False, public_keys=""):
    """What release.yml makes of a build: (outputs, notices, errors).

    tag is the build's name (a version tag, or a test build's name), publish whether it is
    published, box the Run workflow box (None for a pushed tag), signing_key whether the secret
    JF_PLUGIN_SIGNING_KEY is set and public_keys the variable JF_LICENCE_PUBLIC_KEYS. notices
    and errors are (title, message) pairs."""
    notices, errors = [], []
    if not publish:
        kind = "test"
    elif is_full_release(tag):
        kind = "full"
    else:
        kind = "pre-release"
    full = kind == "full"
    if full:
        preview = "0"
        if box:
            notices.append(("Pro Preview off", f"{tag} is a full release, built without Pro Preview whatever the"
                            f" Pro Preview box says ({DOCS})"))
        if not signing_key:
            errors.append(("JF_PLUGIN_SIGNING_KEY", f"{tag} is a full release and the repository secret"
                           " JF_PLUGIN_SIGNING_KEY is not set. Without it the official plugins are unsigned,"
                           " so every app would count them as unofficial and start them turned off, behind"
                           f" Allow Unofficial Plugins. Add the secret ({DOCS}, \"Secrets and variables\")"
                           " and run the release again"))
        if not public_keys.strip():
            errors.append(("JF_LICENCE_PUBLIC_KEYS", f"{tag} is a full release and the repository variable"
                           " JF_LICENCE_PUBLIC_KEYS is not set. Without it the apps accept no Pro code, so"
                           " nothing could unlock Jellyfesh Pro in a release built without Pro Preview. Set"
                           f" the variable ({DOCS}, \"Jellyfesh Pro codes: the owner's steps\") and run the"
                           " release again"))
    else:
        # A pushed tag has no box: Pro Preview on, as for every release before 0.1.0.
        preview = "1" if box is None or box else "0"
    outputs = {
        "kind": kind,
        "prerelease": "false" if full else "true",
        "make_latest": "true" if full else "false",
        "pro_preview": preview,
    }
    return outputs, notices, errors


def describe_release(tag, outputs):
    on = "on" if outputs["pro_preview"] == "1" else "off"
    if outputs["kind"] == "full":
        return f"{tag}: a full release, published as the latest release (not a pre-release); Pro Preview off"
    if outputs["kind"] == "pre-release":
        return f"{tag}: a pre-release, published marked pre-release and not as the latest release; Pro Preview {on}"
    return f"{tag}: a test build, nothing is published; Pro Preview {on}"


def newest_release(releases):
    """The newest of Jellyfesh's own releases in gh's list (newest first): the first that is not a
    draft and whose tag is a version. None when there is none."""
    if not isinstance(releases, list):
        raise Problem("the release list is not a JSON array (gh release list --json tagName,isPrerelease)")
    for entry in releases:
        if not isinstance(entry, dict) or not isinstance(entry.get("tagName"), str):
            raise Problem(f"a release without a tagName in the list: {entry!r}")
        if entry.get("isDraft"):
            continue
        if JELLYFESH_TAG.match(entry["tagName"]):
            if not isinstance(entry.get("isPrerelease"), bool):
                raise Problem(f"{entry['tagName']} has no isPrerelease in the list"
                              " (gh release list --json tagName,isPrerelease)")
            return entry
    return None


def website(releases, variable=""):
    """The Pro Preview of the Jellyfesh Web the website serves: (outputs, what decided it)."""
    newest = newest_release(releases)
    tag = newest["tagName"] if newest else ""
    if variable:
        # As every build reads JF_PRO_PREVIEW: only 1 turns Pro Preview on.
        preview = "1" if variable == "1" else "0"
        why = f"the repository variable JF_PRO_PREVIEW is {variable!r}"
    elif newest is None:
        preview, why = "1", "there is no Jellyfesh release yet"
    elif not newest["isPrerelease"] and is_full_release(tag):
        preview, why = "0", f"the newest Jellyfesh release, {tag}, is a full release"
    else:
        preview, why = "1", f"the newest Jellyfesh release, {tag}, is a pre-release"
    return {"tag": tag, "pro_preview": preview}, why


def escape(text):
    """A workflow command's message, escaped as the runner reads it."""
    return text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def write(outputs, path):
    """The outputs as name=value lines, appended to path (GitHub's output file) or printed."""
    if any("\n" in value or "\r" in value for value in outputs.values()):
        raise Problem("an output holds a line break")
    lines = "".join(f"{name}={value}\n" for name, value in outputs.items())
    if path:
        with open(path, "a", encoding="utf-8") as f:
            f.write(lines)
    else:
        sys.stdout.write(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    one = commands.add_parser("release", help="what release.yml makes of a build")
    one.add_argument("--tag", required=True, help="the build's name: a version tag, or a test build's name")
    one.add_argument("--publish", required=True, help="true when the build is published")
    one.add_argument("--pro-preview-box", default="",
                     help="the Run workflow box, true or false; empty for a pushed tag")
    one.add_argument("--plugin-signing-key", default="false", help="true when the secret JF_PLUGIN_SIGNING_KEY is set")
    one.add_argument("--licence-public-keys", default="", help="the variable JF_LICENCE_PUBLIC_KEYS")
    one.add_argument("--output", help="where to write the outputs (default: $GITHUB_OUTPUT, else standard output)")
    site = commands.add_parser("website", help="the Pro Preview of the website's Jellyfesh Web")
    site.add_argument("--releases", required=True, help="gh release list --exclude-drafts --json tagName,isPrerelease")
    site.add_argument("--variable", default="", help="the repository variable JF_PRO_PREVIEW")
    site.add_argument("--output", help="where to write the outputs (default: $GITHUB_OUTPUT, else standard output)")
    args = parser.parse_args(argv)
    output = args.output or os.environ.get("GITHUB_OUTPUT")
    try:
        if args.command == "release":
            box = boolean(args.pro_preview_box, "--pro-preview-box") if args.pro_preview_box else None
            outputs, notices, errors = release(args.tag, boolean(args.publish, "--publish"), box,
                                               boolean(args.plugin_signing_key, "--plugin-signing-key"),
                                               args.licence_public_keys)
            for title, message in notices:
                print(f"::notice title={title}::{escape(message)}")
            for title, message in errors:
                print(f"::error title={title}::{escape(message)}")
            if errors:
                return 1
            print(describe_release(args.tag, outputs))
        else:
            with open(args.releases, encoding="utf-8") as f:
                releases = json.load(f)
            outputs, why = website(releases, args.variable)
            on = "on" if outputs["pro_preview"] == "1" else "off"
            print(f"Pro Preview {on} in the website's Jellyfesh Web: {why}")
        write(outputs, output)
    except (Problem, OSError, ValueError) as e:
        print(f"::error::{escape(str(e))}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
