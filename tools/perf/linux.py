#!/usr/bin/env python3
"""What the Linux app costs with a large library: its start, each place's first and second visit,
scrolling Songs, Next, Now Playing with word-timed lyrics, resting, and memory.

    tools/perf/linux.py target/debug/jellyfesh [--only places,next] [--fluid] [--vinyl]

The library is the invented one that `cargo test -p jf-ffi --test scale -- --ignored` makes (50 000
songs, in /dev/shm/jf-perf or where JF_PERF_DIR says): run that first. The app runs in a display of
its own (Xvfb) on a session bus of its own, with a copy of the library's data, and is driven through
its `show` and `command` actions. Its frames are those JELLYFESH_FRAME_TIMES writes, and long lists are
scrolled by the `fling` action it has then: the same way each frame, as a finger or the scrollbar moves
them. (The wheel of xdotool is a button's press: on X11 each notch takes the pointer out of the window
and back in, which no real wheel does, and GTK then works out the styles of every row again.)

Times are processor time in ms: `main` is the thread that draws, `all` every thread's. Compare them
between two builds run one after the other on the same machine. The clock's times (`first`: when the
first frame after the step was done, `settled`: when the last was) also depend on what else the
machine does. A whole run takes about a minute and a half; needs xvfb, xdotool and dbus-daemon.
"""

import argparse
import json
import os
import re
import shutil
import signal
import sqlite3
import struct
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

APP = "org.jellyfesh.Jellyfesh"


def link_tree(source, target):
    """A copy of a folder whose files are links to the same ones."""
    target.mkdir(parents=True, exist_ok=True)
    for entry in os.scandir(source):
        if entry.is_dir():
            link_tree(Path(entry.path), target / entry.name)
        else:
            os.link(entry.path, target / entry.name)


def write_song(folder):
    """A minute of silence with lyrics whose every word is timed, beside it. Returns its path."""
    folder.mkdir(parents=True, exist_ok=True)
    seconds = 120
    song = folder / "word by word.wav"
    samples = seconds * 44_100 * 4
    with song.open("wb") as out:
        out.write(b"RIFF" + struct.pack("<I", 36 + samples) + b"WAVEfmt ")
        out.write(struct.pack("<IHHIIHH", 16, 1, 2, 44_100, 176_400, 4, 16))
        out.write(b"data" + struct.pack("<I", samples))
        out.truncate(44 + samples)
    words = "Down where the evening gathers every lantern by the water".split()

    def stamp(ms):
        return f"{ms // 60_000:02}:{ms % 60_000 / 1000:05.2f}"

    lines = []
    for line in range(seconds // 4):
        start = 500 + line * 4_000
        step = 3_600 // len(words)
        timed = " ".join(f"<{stamp(start + n * step)}>{word}" for n, word in enumerate(words))
        lines.append(f"[{stamp(start)}]{timed}")
    song.with_suffix(".lrc").write_text("\n".join(lines) + "\n")
    return song


class App:
    def __init__(self, binary, library, args):
        self.run = Path(tempfile.mkdtemp(prefix="linux-", dir=library))
        self.processes = []
        data, cache = self.run / "data", self.run / "cache"
        data.mkdir()
        shutil.copy(library / "data/library.sqlite", data)
        link_tree(library / "cache", cache)
        self.song = write_song(self.run / "songs")
        settings = {
            "welcome_seen": True,
            "plugin_guide_seen": True,
            "opening_animation": False,
            "check_for_updates": False,
            "vinyl": args.vinyl,
        }
        if args.fluid:
            settings["now_playing_background"] = "fluid"
        with sqlite3.connect(data / "session.sqlite") as session:
            session.execute("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            session.execute("INSERT INTO settings VALUES ('settings', ?)", (json.dumps(settings),))
        session.close()

        read, write = os.pipe()
        self.processes.append(
            subprocess.Popen(
                ["Xvfb", "-displayfd", str(write), "-screen", "0", "1600x1000x24", "-nolisten", "tcp"],
                pass_fds=[write],
                stderr=subprocess.DEVNULL,
            )
        )
        os.close(write)
        with os.fdopen(read) as display:
            number = display.readline().strip()
        bus = subprocess.Popen(
            ["dbus-daemon", "--session", "--nofork", "--print-address"],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        self.processes.append(bus)
        self.env = {
            **os.environ,
            "DISPLAY": f":{number}",
            "GDK_BACKEND": "x11",
            "DBUS_SESSION_BUS_ADDRESS": bus.stdout.readline().strip(),
            "HOME": str(self.run / "home"),
            "XDG_RUNTIME_DIR": str(self.run),
            "JF_DATA_DIR": str(data),
            "JF_CACHE_DIR": str(cache),
            "JELLYFESH_PLUGINS_DIR": str(self.run / "no-plugins"),
            "JELLYFESH_NULL_OUTPUT": "1",
            "JELLYFESH_FRAME_TIMES": "1",
            "JELLYFESH_PRO_PREVIEW": "1",
        }
        for gone in ("WAYLAND_DISPLAY", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME"):
            self.env.pop(gone, None)
        (self.run / "home").mkdir()
        # (when the frame ended, how long it took) and (when, what), in µs on the monotonic clock.
        self.frames, self.marks, self.said = [], [], []
        self.started = time.monotonic_ns() // 1000
        self.app = subprocess.Popen([binary], env=self.env, stderr=subprocess.PIPE, text=True)
        self.processes.append(self.app)
        threading.Thread(target=self.listen, daemon=True).start()

    def listen(self):
        for line in self.app.stderr:
            words = line.split()
            if line.startswith("jf-frame"):
                start, took = int(words[1]), int(words[2])
                self.frames.append((start + took, took))
            elif line.startswith("jf-mark"):
                self.marks.append((int(words[1]), " ".join(words[2:])))
            else:
                self.said.append(line.rstrip())

    def act(self, action, value):
        subprocess.run(
            ["gdbus", "call", "--session", "--dest", APP, "--object-path", "/org/jellyfesh/Jellyfesh"]
            + ["--method", "org.gtk.Actions.Activate", action, f"[<'{value}'>]", "{}"],
            env=self.env,
            check=True,
            stdout=subprocess.DEVNULL,
        )

    def show(self, what):
        self.act("show", what)

    def next(self):
        subprocess.run(
            ["gdbus", "call", "--session", "--dest", APP, "--object-path", "/org/jellyfesh/Jellyfesh"]
            + ["--method", "org.gtk.Actions.Activate", "next", "[]", "{}"],
            env=self.env,
            check=True,
            stdout=subprocess.DEVNULL,
        )

    def fling(self, name, step, frames):
        """Scrolls the page that shows by `step` px a frame, and says what a frame cost."""
        marks, drawn = len(self.marks), len(self.frames)
        main, every = self.processor()
        self.act("fling", f"{step}:{frames}")
        while not any(what == "fling done" for _, what in self.marks[marks:]):
            time.sleep(0.01)
        after_main, after_every = self.processor()
        took = [took / 1000 for _, took in self.frames[drawn:]]
        late = sum(ms > 1000 / 60 for ms in took)
        print(
            f"{name:<44} {after_main - main:>8.1f} {after_every - every:>8.1f} {len(took):>7}"
            f"   {(after_main - main) / max(len(took), 1):.1f} ms a frame, {late} late, the longest {max(took):.0f}",
            flush=True,
        )

    def pointer(self, *words):
        subprocess.run(["xdotool", *map(str, words)], env=self.env, check=True)

    def processor(self):
        """Processor time of the drawing thread and of all threads so far, in ms."""
        main = every = 0
        for task in Path(f"/proc/{self.app.pid}/task").iterdir():
            try:
                spent = int((task / "schedstat").read_text().split()[0])
            except (OSError, IndexError):
                continue
            every += spent
            if int(task.name) == self.app.pid:
                main = spent
        return main / 1e6, every / 1e6

    def switches(self):
        """How often each thread woke so far, by name."""
        woke = {}
        for task in Path(f"/proc/{self.app.pid}/task").iterdir():
            try:
                name = (task / "comm").read_text().strip()
                status = (task / "status").read_text()
            except OSError:
                continue
            count = sum(map(int, re.findall(r"voluntary_ctxt_switches:\s+(\d+)", status)))
            woke[(name, task.name)] = count
        return woke

    def memory(self):
        """Resident memory in MB: all of it, and what is the process's own."""
        text = Path(f"/proc/{self.app.pid}/status").read_text()
        return [int(re.search(rf"{name}:\s+(\d+)", text)[1]) / 1024 for name in ("VmRSS", "RssAnon")]

    def step(self, name, action, seconds=1.2):
        """Does something and says what the app did in the `seconds` after it."""
        main, every = self.processor()
        began, frames, marks = time.monotonic_ns() // 1000, len(self.frames), len(self.marks)
        action()
        time.sleep(seconds)
        after_main, after_every = self.processor()
        drawn = self.frames[frames:]
        if len(self.marks) > marks:
            began = self.marks[marks][0]
        first = f"{(drawn[0][0] - began) / 1000:.0f}" if drawn else "-"
        settled = f"{(drawn[-1][0] - began) / 1000:.0f}" if drawn else "-"
        longest = f"{max(took for _, took in drawn) / 1000:.0f}" if drawn else "-"
        print(
            f"{name:<44} {after_main - main:>8.1f} {after_every - every:>8.1f}"
            f" {len(drawn):>7} {first:>7} {settled:>8} {longest:>8}",
            flush=True,
        )

    def rest(self, name, seconds=10):
        """What the app does while nothing should happen."""
        before = self.switches()
        self.step(name, lambda: None, seconds)
        after = self.switches()
        woke = {}
        for (thread, task), count in after.items():
            more = count - before.get((thread, task), 0)
            if more:
                woke[thread] = woke.get(thread, 0) + more
        parts = [f"{thread} {count / seconds:.1f}" for thread, count in sorted(woke.items(), key=lambda w: -w[1])]
        print(f"    wake-ups a second: {', '.join(parts) or 'none'}", flush=True)

    def remember(self, when):
        resident, own = self.memory()
        print(f"{'memory ' + when:<44} {resident:>8.0f} MB resident, {own:.0f} its own", flush=True)

    def close(self):
        for process in reversed(self.processes):
            process.send_signal(signal.SIGTERM)
        for process in self.processes:
            try:
                process.wait(10)
            except subprocess.TimeoutExpired:
                process.kill()
        shutil.rmtree(self.run, ignore_errors=True)


PLACES = ["home", "albums", "artists", "songs", "playlists", "favourites", "search", "sources", "settings"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("binary")
    parser.add_argument("--only", default="places,scroll,next,lyrics,rest")
    parser.add_argument("--fluid", action="store_true", help="Now Playing Background: Fluid")
    parser.add_argument("--vinyl", action="store_true")
    parser.add_argument("--verbose", action="store_true", help="what the app wrote besides")
    args = parser.parse_args()
    wanted = set(args.only.split(","))
    library = Path(os.environ.get("JF_PERF_DIR", "/dev/shm/jf-perf"))
    if not (library / "made").exists():
        sys.exit(f"no library in {library}: run cargo test -p jf-ffi --test scale -- --ignored first")
    app = App(args.binary, library, args)
    try:
        while not app.frames:
            if app.app.poll() is not None or time.monotonic_ns() // 1000 - app.started > 60e6:
                sys.exit("the app did not start:\n" + "\n".join(app.said))
            time.sleep(0.01)
        print(f"{'':<44} {'main':>8} {'all':>8} {'frames':>7} {'first':>7} {'settled':>8} {'longest':>8}")
        first = (app.frames[0][0] - app.started) / 1000
        main_ms, every_ms = app.processor()
        print(f"{'start, to the first frame':<44} {main_ms:>8.1f} {every_ms:>8.1f} {'':>7} {first:>7.0f}")
        app.step("the 3 s after", lambda: None, 3)
        app.remember("after the start")
        if "places" in wanted:
            for visit in ("first", "second"):
                for place in PLACES if visit == "second" else PLACES[1:]:
                    app.step(f"{place}, {visit} visit", lambda place=place: app.show(place))
            app.remember("after a tour")
        if "scroll" in wanted:
            for place, opens in (
                ("Songs", "songs"),
                ("a playlist of 5 000", "playlist:1"),
                ("Albums", "albums"),
            ):
                app.show(opens)
                time.sleep(1.5)
                app.pointer("mousemove", 900, 600)
                app.fling(f"{place}, a slow fling", 40, 120)
                app.fling("a fast one", 400, 60)
                app.fling("the scrollbar, a screen a frame" if place == "Albums" else "the scrollbar", 9_000, 30)
            app.remember("after scrolling")
        if "next" in wanted:
            for place in ("songs", "albums", "home") if "places" not in wanted else ("home",):
                app.show(place)
                time.sleep(1)
            app.step("a playlist of 5 000 plays", lambda: app.act("command", "play-playlist:1"), 3)
            for time_of in ("Next, Home showing", "and again", "and again"):
                app.step(time_of, app.next, 2.5)
            app.step("Now Playing opens", lambda: app.show("now-playing:queue"), 2)
            app.step("Next, Now Playing's queue showing", app.next, 2.5)
            app.act("command", "pause")
            app.show("library")
            time.sleep(1)
        if "lyrics" in wanted:
            subprocess.run([args.binary, str(app.song)], env=app.env, check=True, timeout=30)
            time.sleep(1)
            app.show("now-playing:lyrics")
            time.sleep(2)
            app.step("10 s of word-timed lyrics", lambda: None, 10)
            app.show("library")
            time.sleep(1)
            app.step("10 s playing, the library showing", lambda: None, 10)
            app.act("command", "pause")
            time.sleep(2)
        if "rest" in wanted:
            app.rest("10 s paused")
        app.remember("at the end")
        if args.verbose and app.said:
            print("the app said:\n  " + "\n  ".join(app.said))
    finally:
        app.close()


if __name__ == "__main__":
    main()
