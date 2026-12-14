#!/usr/bin/env python3
"""Full release or pre-release: what release.yml makes of a tag, and the release the website
follows, for its downloads and its Jellyfesh Web's Pro Preview (docs/github.md, "Full release or
pre-release"):

    python3 tools/release/release_kind.py release --tag NAME --publish true|false
        [--pro-preview-box true|false] [--plugin-signing-key true|false]
        [--licence-public-keys VALUE] [--output FILE]
    python3 tools/release/release_kind.py website --releases FILE [--variable VALUE]
        [--output FILE]

* A full release is a tag vX.Y.Z of 0.1.0 or later with no pre-release part (v0.1.0, v1.2.3).
  It is published as a GitHub release that is not a pre-release and is marked latest, and it
  needs the secret JF_PLUGIN_SIGNING_KEY, checked before anything is built (without it the
  official plugins are unsigned, count as unofficial and start turned off behind Allow
  Unofficial Plugins). PRO_FREE, below, lists the versions that ship with every Pro feature free
  for everyone, and decides the rest, whatever the Run workflow box says:
  - a full release of a listed version (v0.1.0) is built with Pro Preview (JF_PRO_PREVIEW=1)
    and needs no Pro code, so without the variable JF_LICENCE_PUBLIC_KEYS it gets a notice, not
    an error;
  - a full release of any other version is built without Pro Preview (JF_PRO_PREVIEW=0) and also
    needs the variable JF_LICENCE_PUBLIC_KEYS (without it no Pro code can unlock Jellyfesh Pro).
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
tagName,isPrerelease`, newest first, and picks the release the website follows: its download
list, and the Pro Preview of the Jellyfesh Web it serves. Jellyfesh's own releases are those whose
tag is a version (v and a digit): text-models-1, the release AI Sorting's model comes from, is not
one. Once there is a full release (not marked pre-release on GitHub, with a full release's tag),
the website follows the newest full release, the highest version, with Pro Preview on when
PRO_FREE lists its version and off otherwise: a later pre-release changes neither. Before the
first one, it follows the newest Jellyfesh release, pre-releases included, with Pro Preview on. A
set repository variable JF_PRO_PREVIEW (--variable) decides Pro Preview whatever the releases
are. It writes tag (the release followed, or nothing) and pro_preview.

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
# The versions that ship with every Pro feature (AI Lyrics, AI Sorting, Customize) free for
# everyone, with no code needed. The owner's decision of 2026-12-14: "first release with all pro
# functions available", so v0.1.0, the first full release, is one. A full release of a listed
# version is built with Pro Preview (JF_PRO_PREVIEW=1; ADR-0021 §2, ADR-0032 §3: Preview comes
# first) and needs no JF_LICENCE_PUBLIC_KEYS, and the website follows it with Pro Preview on. The
# Pro codes (ADR-0032) stay for later versions: a full release of a version left off this list
# requires a code (docs/github.md, "Full release or pre-release").
PRO_FREE = {"0.1.0"}
DOCS = "docs/github.md"


class Problem(Exception):
    """Input the script cannot decide from."""


def full_version(tag):
    """(X, Y, Z) of a tag that is exactly vX.Y.Z, else None."""
    match = FULL_TAG.fullmatch(tag)
    return tuple(int(part) for part in match.groups()) if match else None


def is_full_release(tag):
    """Whether a tag names a full release: vX.Y.Z of 0.1.0 or later, with no pre-release part."""
    version = full_version(tag)
    return version is not None and version >= FIRST_FULL


def pro_free(tag):
    """Whether a tag names a full release of a version that ships with Pro free for everyone
    (PRO_FREE)."""
    return is_full_release(tag) and tag[1:] in PRO_FREE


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
        free = pro_free(tag)
        preview = "1" if free else "0"
        if free and box is False:
            notices.append(("Pro Preview on", f"{tag} ships with Pro free for everyone (PRO_FREE in"
                            " tools/release/release_kind.py), so it is built with Pro Preview whatever the"
                            f" Pro Preview box says ({DOCS})"))
        elif not free and box:
            notices.append(("Pro Preview off", f"{tag} is a full release, built without Pro Preview whatever the"
                            f" Pro Preview box says ({DOCS})"))
        if not signing_key:
            errors.append(("JF_PLUGIN_SIGNING_KEY", f"{tag} is a full release and the repository secret"
                           " JF_PLUGIN_SIGNING_KEY is not set. Without it the official plugins are unsigned,"
                           " so every app would count them as unofficial and start them turned off, behind"
                           f" Allow Unofficial Plugins. Add the secret ({DOCS}, \"Secrets and variables\")"
                           " and run the release again"))
        if not public_keys.strip():
            if free:
                notices.append(("JF_LICENCE_PUBLIC_KEYS", f"{tag} ships with Pro free for everyone and needs no"
                                " Pro code, so it is built without the repository variable JF_LICENCE_PUBLIC_KEYS,"
                                " which is not set: its apps accept no Pro code. Set the variable before a release"
                                f" that requires codes ({DOCS}, \"Jellyfesh Pro codes: the owner's steps\")"))
            else:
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
        free = ", as Pro is free for everyone in this version" if on == "on" else ""
        return f"{tag}: a full release, published as the latest release (not a pre-release); Pro Preview {on}{free}"
    if outputs["kind"] == "pre-release":
        return f"{tag}: a pre-release, published marked pre-release and not as the latest release; Pro Preview {on}"
    return f"{tag}: a test build, nothing is published; Pro Preview {on}"


def jellyfesh_releases(releases):
    """Jellyfesh's own releases in gh's list, in its order (newest first): those that are not
    drafts and whose tag is a version."""
    if not isinstance(releases, list):
        raise Problem("the release list is not a JSON array (gh release list --json tagName,isPrerelease)")
    found = []
    for entry in releases:
        if not isinstance(entry, dict) or not isinstance(entry.get("tagName"), str):
            raise Problem(f"a release without a tagName in the list: {entry!r}")
        if entry.get("isDraft") or not JELLYFESH_TAG.match(entry["tagName"]):
            continue
        if not isinstance(entry.get("isPrerelease"), bool):
            raise Problem(f"{entry['tagName']} has no isPrerelease in the list"
                          " (gh release list --json tagName,isPrerelease)")
        found.append(entry)
    return found


def is_full(entry):
    """Whether a release in gh's list is a full release: not marked pre-release on GitHub, and
    with a full release's tag."""
    return not entry["isPrerelease"] and is_full_release(entry["tagName"])


def followed_release(releases):
    """The release the website follows, for its downloads and Pro Preview: once there is a full
    release, the newest one (the highest version), so a later pre-release changes nothing; before
    that, the newest Jellyfesh release, pre-releases included. None when there is none."""
    ours = jellyfesh_releases(releases)
    full = [entry for entry in ours if is_full(entry)]
    if full:
        return max(full, key=lambda entry: full_version(entry["tagName"]))
    return ours[0] if ours else None


def website(releases, variable=""):
    """The release the website follows and the Pro Preview of the Jellyfesh Web it serves:
    (outputs, what decided Pro Preview)."""
    followed = followed_release(releases)
    tag = followed["tagName"] if followed else ""
    if variable:
        # As every build reads JF_PRO_PREVIEW: only 1 turns Pro Preview on.
        preview = "1" if variable == "1" else "0"
        why = f"the repository variable JF_PRO_PREVIEW is {variable!r}"
    elif followed is None:
        preview, why = "1", "there is no Jellyfesh release yet"
    elif is_full(followed) and pro_free(tag):
        preview, why = "1", f"{tag} is the newest full release, and it ships with Pro free for everyone (PRO_FREE)"
    elif is_full(followed):
        preview, why = "0", f"{tag} is the newest full release"
    else:
        preview = "1"
        why = f"there is no full release yet, and the newest Jellyfesh release, {tag}, is a pre-release"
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
            print(f"The website follows {outputs['tag'] or 'no release'}; Pro Preview {on} in its Jellyfesh Web:"
                  f" {why}")
        write(outputs, output)
    except (Problem, OSError, ValueError) as e:
        print(f"::error::{escape(str(e))}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
