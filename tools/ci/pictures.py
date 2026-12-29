#!/usr/bin/env python3
"""Small copies of a CI run's pictures, by way of its log.

The apps' pictures (docs/testing.md, "Screenshots") are kept as artifacts. Where artifacts cannot
be downloaded, a run by hand can print small copies of chosen ones into the job's log, which the
GitHub API serves as text:

    gh workflow run ci.yml --ref BRANCH -f jobs=windows-smoke -f pictures='home*,now-playing*'
    gh api repos/OWNER/REPO/actions/jobs/JOB/logs > job.log
    python3 tools/ci/pictures.py read job.log FOLDER

Usage:
    pictures.py print FOLDER PATTERNS [--width N] [--limit N]   (in CI)
    pictures.py read LOG FOLDER

PATTERNS are file names with * and ?, separated by commas, matched without regard to case; "*" is
every picture. The pictures show an invented library, never anyone's music.
"""

import argparse
import base64
import fnmatch
import io
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import zlib

LINE = 3000  # characters of base64 in a line of the log
MARK = "jf-picture"


def small_copy(path: pathlib.Path, width: int) -> bytes:
    """The picture as a JPEG at most `width` wide: with Pillow, or with sips on a Mac without it."""
    try:
        from PIL import Image
    except ImportError:
        if not shutil.which("sips"):
            sys.exit("pictures.py needs Pillow (python -m pip install pillow)")
        with tempfile.TemporaryDirectory() as folder:
            out = pathlib.Path(folder) / "small.jpg"
            size = subprocess.run(["sips", "-g", "pixelWidth", str(path)], capture_output=True, text=True, check=True)
            wide = int(size.stdout.split()[-1])
            resize = ["--resampleWidth", str(width)] if wide > width else []
            subprocess.run(
                ["sips", *resize, "-s", "format", "jpeg", "-s", "formatOptions", "72", str(path), "--out", str(out)],
                capture_output=True,
                check=True,
            )
            return out.read_bytes()
    with Image.open(path) as image:
        image = image.convert("RGB")
        if image.width > width:
            image = image.resize((width, max(1, round(image.height * width / image.width))), Image.Resampling.LANCZOS)
        out = io.BytesIO()
        image.save(out, "JPEG", quality=72, optimize=True)
        return out.getvalue()


def print_pictures(folder: pathlib.Path, patterns: str, width: int, limit: int) -> None:
    wanted = [p.strip().lower() for p in patterns.split(",") if p.strip()]
    found = sorted(
        p
        for p in folder.rglob("*")
        if p.suffix.lower() in (".png", ".jpg", ".jpeg")
        and any(fnmatch.fnmatch(p.name.lower(), w) or fnmatch.fnmatch(p.stem.lower(), w) for w in wanted)
    )
    print(f"{len(found)} pictures match {patterns!r} in {folder}" + (f"; the first {limit}" if len(found) > limit else ""))
    for path in found[:limit]:
        name = path.relative_to(folder).as_posix().replace("/", "--").replace(" ", "_")
        data = small_copy(path, width)
        text = base64.b64encode(data).decode("ascii")
        parts = [text[i : i + LINE] for i in range(0, len(text), LINE)]
        for number, part in enumerate(parts, 1):
            print(f"{MARK} {name} {number}/{len(parts)} {zlib.crc32(data):08x} {part}")
    sys.stdout.flush()


def read_pictures(log: pathlib.Path, folder: pathlib.Path) -> None:
    pictures: dict[str, dict[int, str]] = {}
    totals: dict[str, tuple[int, str]] = {}
    line = re.compile(rf"{MARK} (\S+) (\d+)/(\d+) ([0-9a-f]{{8}}) (\S+)")
    for text in log.read_text(encoding="utf-8", errors="replace").splitlines():
        if match := line.search(text):
            name, number, total, crc, part = match.groups()
            pictures.setdefault(name, {})[int(number)] = part
            totals[name] = (int(total), crc)
    folder.mkdir(parents=True, exist_ok=True)
    bad = 0
    for name, parts in sorted(pictures.items()):
        total, crc = totals[name]
        data = base64.b64decode("".join(parts.get(i, "") for i in range(1, total + 1)))
        if len(parts) != total or f"{zlib.crc32(data):08x}" != crc:
            print(f"{name}: incomplete ({len(parts)} of {total} lines)")
            bad += 1
            continue
        out = folder / (pathlib.PurePosixPath(name).name.rsplit(".", 1)[0] + ".jpg")
        out.write_bytes(data)
        print(f"{out} ({len(data) // 1024} KB)")
    if not pictures:
        print("no pictures in this log")
    sys.exit(1 if bad else 0)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    printer = commands.add_parser("print")
    printer.add_argument("folder", type=pathlib.Path)
    printer.add_argument("patterns")
    printer.add_argument("--width", type=int, default=1200)
    printer.add_argument("--limit", type=int, default=200)
    reader = commands.add_parser("read")
    reader.add_argument("log", type=pathlib.Path)
    reader.add_argument("folder", type=pathlib.Path)
    arguments = parser.parse_args()
    if arguments.command == "print":
        print_pictures(arguments.folder, arguments.patterns, arguments.width, arguments.limit)
    else:
        read_pictures(arguments.log, arguments.folder)


if __name__ == "__main__":
    main()
