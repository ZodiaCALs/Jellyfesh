#!/usr/bin/env python3
"""The music of the v0.1.1 "Refrain" film: an original piece, composed for it and played here.

    python3 marketing/promo/music/make_music_v0.1.1.py OUT.wav [--samples DIR] [--stems DIR]

"Refrain" is a slow waltz in D flat major, 90 BPM in 3/4, so a beat is 2/3 s and a bar exactly
2 s; the film's scenes start on its bars (SECTIONS here, K.SCENES in scene-v0.1.1/stage.js).

The form follows the release's name. Everything grows from five notes, F A♭ E♭ D♭ C, one for each
of the film's five ribbons:

    bars  0-5    Intro     the five notes alone at the piano, one ribbon each
    bars  6-17   A         the refrain, piano over a quiet bass (twelve bars)
    bars 18-29   A'        the refrain in the violins, a counter-melody in the cellos
    bars 30-45   B         a flute melody that climbs by minor thirds, E, G, B flat, and arrives
                           home in D flat: each key's fifth is the next one's third, so the tune
                           holds one note while the harmony moves under it
    bars 46-53   C         vibraphone and clarinet over pizzicato strings
    bars 54-61   D         night: the refrain in B flat minor, one cello line over the piano
    bars 62-79   A''       the refrain for everyone, and its climb
    bars 80-86   Coda      the five notes again, alone

The notes are written out below; nothing is generated or borrowed. They are played with
single-note recordings from two public-domain libraries by Versilian Studios, VSCO 2 Community
Edition and VCSL (both CC0 1.0). samples_v0.1.1.json names each file with its commit, its SHA-256
and its measured pitch; missing files are fetched from the libraries' repositories into
build/instruments (never committed). The hall is synthetic: shaped noise, made here.

Needs numpy, scipy and soundfile (pip install numpy scipy soundfile).
"""
import argparse
import hashlib
import json
import os
import sys
import urllib.parse
import urllib.request
from concurrent.futures import ProcessPoolExecutor
from multiprocessing import get_context

import numpy as np
import soundfile as sf
from scipy.ndimage import minimum_filter1d
from scipy.signal import butter, fftconvolve, resample_poly, sosfilt, sosfiltfilt

HERE = os.path.dirname(os.path.abspath(__file__))
SR = 48000
BPM = 90
BEAT = 60 / BPM
BAR = 3 * BEAT
LEAD = 0.5  # Silence before the first note; the film's first bar starts here too.
BARS = 87
LENGTH = LEAD + BARS * BAR + 1.5  # 176 s: the last chord rings past the last bar.
SECTIONS = {"intro": 0, "a": 6, "a2": 18, "b": 30, "c": 46, "d": 54, "a3": 62, "climb": 74, "coda": 80}

rng = np.random.default_rng(20261224)

# ---------- Notes ----------
PC = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def n(name):
    """MIDI number of a note name: "Eb4", "F#5", "A3" (C4 is middle C)."""
    k = PC[name[0]]
    i = 1
    while name[i] in "b#":
        k += -1 if name[i] == "b" else 1
        i += 1
    return k + 12 * (int(name[i:]) + 1)


def ns(names):
    return [n(x) for x in names.split()]


# ---------- Instruments ----------
class Library:
    def __init__(self, folder):
        self.folder = folder
        with open(os.path.join(HERE, "samples_v0.1.1.json"), encoding="utf-8") as f:
            self.index = json.load(f)
        self.cache = {}

    def path(self, entry):
        """The file on disk, fetched once from the library's repository and checked."""
        lib = self.index["libraries"][entry["lib"]]
        out = os.path.join(self.folder, entry["lib"], entry["file"])
        if not os.path.exists(out):
            url = f"https://raw.githubusercontent.com/{lib['repo']}/{lib['commit']}/" + urllib.parse.quote(entry["file"])
            with urllib.request.urlopen(url, timeout=120) as r:
                data = r.read()
            os.makedirs(os.path.dirname(out), exist_ok=True)
            with open(out + ".part", "wb") as f:
                f.write(data)
            os.replace(out + ".part", out)
        with open(out, "rb") as f:
            digest = hashlib.sha256(f.read()).hexdigest()
        if digest != entry["sha256"]:
            raise SystemExit(f"{out}: not the file samples_v0.1.1.json names")
        return out

    def load(self, entry):
        key = (entry["lib"], entry["file"])
        if key not in self.cache:
            x, sr = sf.read(self.path(entry), always_2d=True, dtype="float32")
            if x.shape[1] == 1:
                x = np.repeat(x, 2, axis=1)
            x = x[entry["on"]:]
            if sr != SR:
                g = np.gcd(sr, SR)
                x = resample_poly(x, SR // g, sr // g, axis=0).astype(np.float32)
            self.cache[key] = x
        return self.cache[key]


def shift(x, semitones, count):
    """`count` samples of x played `semitones` higher (eight-point windowed-sinc interpolation)."""
    rate = 2 ** (semitones / 12)
    if abs(rate - 1) < 1e-6:
        return x[:count].copy()
    count = min(count, int((len(x) - 12) / rate))
    if count <= 0:
        return np.zeros((0, 2), np.float32)
    pos = np.arange(count) * rate + 4
    i = pos.astype(np.int64)
    fr = (pos - i).astype(np.float32)
    out = np.zeros((count, 2), np.float32)
    pad = np.concatenate([np.zeros((4, 2), np.float32), x[: int(count * rate) + 24]])
    if len(pad) < i[-1] + 6:
        pad = np.concatenate([pad, np.zeros((i[-1] + 6 - len(pad), 2), np.float32)])
    for k in range(-3, 5):
        d = fr - k
        w = np.sinc(d) * np.cos(np.pi * d / 8.6) ** 2
        out += pad[i + k] * w[:, None]
    return out


def flatten(x, amount):
    """A bowed note swells for a second or two before it is itself. This evens that out: the
    slow part of its level (a quarter of a second and longer) is divided out, by `amount`, so a
    line can be played with it. Vibrato and bow noise stay."""
    power = (x**2).mean(1)
    w = int(0.25 * SR)
    total = np.concatenate([[0.0], np.cumsum(power, dtype=np.float64)])
    at = np.arange(len(x))
    lo, hi = np.maximum(at - w // 2, 0), np.minimum(at + w // 2, len(x))
    env = np.sqrt((total[hi] - total[lo]) / (hi - lo) + 1e-14)
    ref = np.percentile(env[:: 480], 80)
    gain = np.clip(ref / env, 10 ** (-9 / 20), 10 ** (13 / 20)) ** amount
    return (x * gain[:, None]).astype(np.float32), ref


class Player:
    """One instrument of the score. play() writes a note down with the recording that will be
    used for it; render() plays them: tuned, shaped and in their place."""

    def __init__(self, lib, name, *, gain=0.0, pan=0.0, width=1.0, send=0.25, attack=0.004, release=0.2, skip=0.0, split=0.62, flat=0.0, level=True, eq=()):
        self.lib = lib
        self.name = name
        self.entries = lib.index["instruments"][name]
        self.layers = sorted({e["layer"] for e in self.entries})
        self.gain = 10 ** (gain / 20)
        self.pan = pan
        self.width = width
        self.send = send
        self.attack = attack
        self.release = release
        self.skip = skip
        self.split = split
        self.flat = flat
        self.level = level
        self.eq = eq
        self.turn = 0
        self.notes = []
        self.flattened = {}

    def pick(self, midi, layer):
        """The nearest recording; where there are several, they take turns."""
        rows = [e for e in self.entries if e["layer"] == layer]
        best = min(abs(e["pitch"] - midi) for e in rows)
        near = [e for e in rows if abs(e["pitch"] - midi) <= best + 0.35]
        self.turn += 1
        return near[self.turn % len(near)]

    def play(self, midi, beat, dur, vel=0.6, *, attack=None, release=None, skip=None, late=None, swell=None):
        """A note: `beat` from the first bar, `dur` in beats, `vel` 0…1. swell: (from, to) gains
        across the note."""
        attack = self.attack if attack is None else attack
        # People do not play on a grid: a few milliseconds, the same ones every time this runs. A
        # note that fades in starts early, so that it speaks on the beat.
        jitter = rng.normal(0, 0.005) if late is None else late
        start = LEAD + beat * BEAT + jitter - (0.42 * attack if attack > 0.03 else 0)
        if len(self.layers) > 1:
            up = min(1.0, max(0.0, (vel - self.split + 0.14) / 0.28))
            parts = [(self.layers[0], np.sqrt(1 - up)), (self.layers[-1], np.sqrt(up))]
        else:
            parts = [(self.layers[0], 1.0)]
        self.notes.append({
            "midi": midi, "beat": beat, "dur": dur, "vel": vel, "start": start, "hold": dur * BEAT, "attack": attack,
            "release": self.release if release is None else release, "skip": self.skip if skip is None else skip,
            "swell": swell, "parts": [(self.pick(midi, layer), g) for layer, g in parts if g > 0.02],
        })

    def line(self, bar, text, vel=0.6, *, octave=0, legato=0.12, shape=None, first=None):
        """A melody from a bar: "F4:1 Ab4:1 Eb5:1 | Db5:2 C5:1" (note:beats, "-" rests). Notes
        overlap by `legato` beats; after the first, a sustained instrument starts inside the
        note, as a bowed or blown line does."""
        beat = bar * 3
        notes = []
        for tok in text.replace("|", " ").split():
            name, d = tok.split(":")
            notes.append((None if name == "-" else n(name) + 12 * octave, float(d)))
        total = sum(d for _, d in notes)
        at = 0.0
        prev = None
        for m, d in notes:
            if m is not None:
                v = vel
                if shape is not None:
                    v += np.interp(at / total, [q for q, _ in shape], [g for _, g in shape])
                kw = {}
                if self.skip and prev is not None:
                    kw = {"attack": self.attack * 0.72, "skip": self.skip * 1.15}
                elif first is not None and prev is None:
                    kw = {"attack": first}
                self.play(m, beat + at, d + legato, v, **kw)
            prev = m
            at += d
        return beat + total

    def sound(self, e):
        """A recording at one level, so that the touch alone says how loud a note is."""
        x = self.lib.load(e)
        if not self.flat:
            return x, (0.1 / e["rms"] if self.level else 1.0)
        key = e["file"]
        if key not in self.flattened:
            y, ref = flatten(x, self.flat)
            self.flattened[key] = (y, 0.1 / ref)
        return self.flattened[key]

    def render(self, notes):
        out = np.zeros((int(LENGTH * SR), 2), np.float32)
        for q in notes:
            hold, release, attack = q["hold"], q["release"], q["attack"]
            size = int((hold + release * 4) * SR) + 64
            note = None
            for e, g in q["parts"]:
                x, level = self.sound(e)
                y = shift(x[int(q["skip"] * SR):], q["midi"] - e["pitch"], size) * (g * level)
                if note is None:
                    note = y
                else:
                    m = min(len(note), len(y))
                    note = note[:m] + y[:m]
            if note is None or len(note) == 0:
                continue
            t = np.arange(len(note), dtype=np.float32) / SR
            env = np.ones(len(note), np.float32)
            if attack > 0:
                a = np.clip(t / attack, 0, 1)
                env *= a * a * (3 - 2 * a)
            off = t > hold
            env[off] *= np.exp(-(t[off] - hold) / max(release, 1e-3) * 2.2)
            # The very end of every note is silence, whatever is left of it.
            tail = min(len(note), int(0.03 * SR))
            env[-tail:] *= np.linspace(1, 0, tail, dtype=np.float32)
            if q["swell"] is not None:
                p = np.clip(t / max(hold, 0.05), 0, 1)
                lo, hi = q["swell"]
                env *= lo + (hi - lo) * p * p * (3 - 2 * p)
            # Softer is quieter: 34 dB from the hardest touch to none.
            note = note * (env * self.gain * 10 ** ((q["vel"] - 1) * 34 / 20))[:, None]
            i = int(q["start"] * SR)
            if i < 0:
                note, i = note[-i:], 0
            m = min(len(note), len(out) - i)
            if m > 0:
                out[i : i + m] += note[:m]
        return out

    def place(self, x):
        """Its tone, its width and its seat."""
        for kind, f, db in self.eq:
            if kind == "bell":
                x = bell(x, f, db, 0.85)
            elif kind == "low":
                x = sosfilt(butter(2, f, "low", fs=SR, output="sos"), x, axis=0)
            else:
                x = shelf(x, f, db)
        mid = x.mean(1, keepdims=True)
        x = mid + (x - mid) * self.width
        a = (self.pan + 1) * np.pi / 4
        return (x * np.array([np.cos(a), np.sin(a)]) * np.sqrt(2)).astype(np.float32)


# ---------- The hall ----------
def hall(seconds, t60, *, seed, predelay=0.026, early=0.5):
    """A stereo impulse response: twelve early reflections, then noise that dies away faster the
    higher it is. Two ears hear different noise."""
    r = np.random.default_rng(seed)
    size = int(seconds * SR)
    out = np.zeros((size, 2))
    t = np.arange(size) / SR
    edges = [(20, 180), (180, 420), (420, 900), (900, 1900), (1900, 3900), (3900, 7600), (7600, 15000)]
    tilt = [0.9, 1.05, 1.0, 0.85, 0.62, 0.38, 0.2]
    for (lo, hi), rt, g in zip(edges, t60, tilt):
        sos = butter(2, [lo, hi], "band", fs=SR, output="sos")
        mid = r.standard_normal(size)
        for ch in range(2):
            noise = 0.72 * mid + 0.69 * r.standard_normal(size)
            out[:, ch] += sosfilt(sos, noise) * g * 10 ** (-3 * t / rt) * np.clip(t / 0.045, 0, 1)
    out /= np.sqrt((out**2).sum(0)).mean()
    for k in range(12):
        d = 0.009 + 0.075 * (k / 11) ** 1.3
        for ch in range(2):
            i = int((d + r.uniform(-0.0025, 0.0025)) * SR)
            out[i, ch] += early * 0.32 * r.choice([-1, 1]) * (1 - 0.65 * k / 11)
    pre = int(predelay * SR)
    return np.concatenate([np.zeros((pre, 2)), out])[:size].astype(np.float32)


def wet(x, ir):
    return np.stack([fftconvolve(x[:, c], ir[:, c])[: len(x)] for c in range(2)], 1).astype(np.float32)


def shelf(x, f, db, high=True):
    """A gentle shelf: x plus a filtered part of it."""
    sos = butter(1, f, "high" if high else "low", fs=SR, output="sos")
    return x + (10 ** (db / 20) - 1) * sosfilt(sos, x, axis=0)


def bell(x, f, db, q=0.9):
    """A peaking equaliser (RBJ)."""
    a = 10 ** (db / 40)
    w = 2 * np.pi * f / SR
    al = np.sin(w) / (2 * q)
    b = np.array([1 + al * a, -2 * np.cos(w), 1 - al * a])
    c = np.array([1 + al / a, -2 * np.cos(w), 1 - al / a])
    return sosfilt(np.concatenate([b / c[0], c / c[0]])[None], x, axis=0)


# ---------- The harmony ----------
# Each bar of the refrain: the bass, the left hand's six eighths, the strings' four voices, and
# the six eighths of the high arpeggio. "x>y" moves a voice on the third beat. The voicings keep
# semitones out of the held notes: the colour is in the wide intervals, so it stays calm.
REFRAIN = [
    ("Db2", "Db2 Ab2 F3 C4 Ab3 F3", "Db3 Ab3 C4 Eb4", "Ab4 C5 Eb5 F5 Eb5 C5"),  # D♭maj9
    ("F2", "F2 Db3 Ab3 Eb4 C4 Ab3", "F3 Ab3 Db4>C4 Eb4", "Ab4 Db5 Eb5 Ab5 C5 Eb5"),  # D♭/F → Fm7
    ("Bb1", "Bb1 F2 Db3 Ab3 F3 Db3", "Db3 F3 Ab3 F4", "F4 Ab4 C5 F5 C5 Ab4"),  # B♭m9
    ("Gb1", "Gb1 Db2 Bb2 F3 Db3 Bb2", "Db3 F3 Bb3 F4", "F4 Ab4 Bb4 Db5 Bb4 Ab4"),  # G♭maj9
    ("Eb2", "Eb2 Bb2 Gb3 Db4 Bb3 Gb3", "Gb3 Bb3 Db4 Eb4", "Bb4 Db5 F5 Bb5 F5 Db5"),  # E♭m9
    ("Ab1", "Ab1 Eb2 Db3 Gb3 Bb3 Gb3", "Eb3 Gb3 Bb3 Eb4", "Bb4 Db5 Eb5 Ab5 Eb5 Db5"),  # A♭9sus4
    ("F2", "F2 C3 Ab3 Eb4 C4 Ab3", "C3 Ab3 C4 Eb4", "Ab4 C5 Eb5 Ab5 Eb5 C5"),  # Fm7
    ("Bb1", "Bb1 F2 Ab2 F3 D3 F3", "F3 Ab3 Bb3 Eb4>D4", "F4 Ab4 Bb4 Eb5 D5 Bb4"),  # B♭7sus4 → B♭7
    ("Eb2", "Eb2 Bb2 Gb3 Db4 Bb3 Gb3", "Gb3 Bb3 Db4 Eb4", "Bb4 Db5 F5 Bb5 F5 Db5"),  # E♭m9
    ("Gb1", "Gb1 Db2 A2 Eb3 Db3 A2", "Gb3 A3 Db4 Eb4", "A4 Db5 Eb5 A5 Eb5 Db5"),  # G♭m6
    ("Ab1", "Ab1 Eb2 C3 F3 Ab3 C4", "F3 Ab3 C4 Eb4", "C5 Eb5 F5 Ab5 F5 Eb5"),  # D♭maj9/A♭
    ("Ab1", "Ab1 Eb2 Db3 Gb3 C4 Gb3", "Eb3 Gb3 Bb3 Db4>C4", "Bb4 Db5 Eb5 Ab5 C5 Eb5"),  # A♭9sus4 → A♭7
]
# The refrain's tune, and the line that answers it below.
TUNE = "F4:1 Ab4:1 Eb5:1 | Db5:2 C5:1 | Bb4:1 C5:1 F5:1 | Eb5:2 Db5:1 | Db5:1 Eb5:1 Ab5:1 | Gb5:2 F5:1 | Eb5:1.5 Db5:.5 C5:1 | Ab4:2 Bb4:1 | F5:2 Eb5:1 | Db5:1 Eb5:1 F5:1 | Ab5:2 F5:1 | Eb5:3"
ANSWER = "Ab3:3 | Ab3:1 Bb3:1 C4:1 | Db4:3 | Db4:1 C4:1 Bb3:1 | Bb3:3 | Bb3:1 C4:1 Db4:1 | C4:2 Ab3:1 | F3:1 Ab3:2 | Gb3:1 Ab3:1 Bb3:1 | A3:3 | Ab3:2 C4:1 | Bb3:2 Gb3:1"

# B: the four keys. Bass, the strings' voices, the harp's six eighths.
JOURNEY = [
    ("E2", "E3 G#3 B3 F#4", "E3 B3 F#4 G#4 F#4 B3"),  # E(add9)
    ("C#2", "G#3 B3 E4 G#4", "C#3 G#3 B3 E4 B3 G#3"),  # C♯m7
    ("F#2", "A3 C#4 E4 A4", "F#3 C#4 E4 A4 E4 C#4"),  # F♯m7
    ("B1", "A3 C#4 E4 F#4", "B2 F#3 C#4 E4 A4 E4"),  # B9sus4
    ("G2", "G3 B3 D4 A4", "G3 D4 A4 B4 A4 D4"),  # G(add9)
    ("E2", "G3 B3 E4 B4", "E3 B3 D4 B4 D4 B3"),  # Em7
    ("A1", "G3 C4 E4 A4", "A2 E3 C4 E4 G4 E4"),  # Am7
    ("D2", "G3 C4 E4 A4", "D3 A3 C4 E4 A4 E4"),  # D9sus4
    ("Bb1", "F3 A3 C4 D4", "Bb2 F3 C4 D4 A4 F4"),  # B♭maj9
    ("G1", "F3 Bb3 D4 F4", "G2 D3 Bb3 D4 F4 D4"),  # Gm7
    ("C2", "Eb3 G3 Bb3 D4", "C3 G3 D4 G4 Bb4 G4"),  # Cm9
    ("F1", "Eb3 G3 Bb3 D4", "F2 C3 G3 Bb3 D4 Bb3"),  # F13sus4
    ("Db2", "F3 Ab3 C4 Eb4", "Db3 Ab3 Eb4 F4 C5 Ab4"),  # D♭maj9
    ("Bb1", "F3 Ab3 Db4 F4", "Bb2 F3 Ab3 Db4 F4 Db4"),  # B♭m7
    ("Eb2", "Gb3 Bb3 Db4 F4", "Eb3 Bb3 F4 Bb4 Db5 Bb4"),  # E♭m9
    ("Ab1", "Gb3 Bb3 Db4>C4 F4", "Ab2 Eb3 Gb3 Bb3 F4 C4"),  # A♭13sus4 → A♭13
]
FLUTE = "G#5:1.5 F#5:.5 E5:1 | B5:2 G#5:1 | A5:1.5 G#5:.5 E5:1 | F#5:2 B5:1 | B5:1.5 A5:.5 F#5:1 | D6:2 B5:1 | C6:1.5 B5:.5 G5:1 | A5:2 D6:1"

# C: pizzicato. Bass, the plucked chord on the second and third beats, a quiet pair of violas.
GAME = [
    ("Gb2", "Db3 F3 Bb3", "F3 Bb3"),  # G♭maj7♯11
    ("Gb2", "Eb3 Ab3 C4", "Eb3 Ab3"),  # A♭/G♭
    ("F2", "Eb3 Ab3 C4", "Eb3 Ab3"),  # Fm7
    ("Bb1", "F3 Ab3 Db4", "F3 Ab3"),  # B♭m7
    ("Eb2", "Gb3 Bb3 Db4", "Gb3 Bb3"),  # E♭m7
    ("Ab1", "Gb3 C4 F4", "Gb3 C4"),  # A♭13
    ("Db2", "F3 Ab3 C4", "F3 C4"),  # D♭maj9
    ("F2", "Eb3 Bb3 C4", "Eb3 Bb3"),  # F7sus4 → F7
]
PLAY = "C5:1 Db5:.5 F5:.5 Bb5:1 | Ab5:2 Eb5:1 | C5:1 Eb5:.5 F5:.5 Ab5:1 | F5:2 Db5:1 | Bb4:1 Db5:.5 Eb5:.5 Gb5:1 | F5:2 C5:1 | Eb5:3 | Bb4:2 A4:1"

# D: night.
NIGHT = [
    ("Bb1", "Bb1 F2 Db3 F3 Db4 F3", "F3 Db4"),  # B♭m
    ("Gb1", "Gb1 Db2 Bb2 F3 Db4 F3", "Db3 Bb3"),  # G♭maj7
    ("Eb2", "Eb2 Bb2 Gb3 Db4 Bb3 Gb3", "Gb3 Db4"),  # E♭m7
    ("Db2", "Db2 Bb2 F3 Bb3 Db4 Bb3", "F3 Bb3"),  # B♭m/D♭
    ("Gb1", "Gb1 Db2 Bb2 F3 Ab3 F3", "Db3 Bb3"),  # G♭maj9
    ("Eb2", "Eb2 Bb2 Gb3 Db4 Bb3 Gb3", "Gb3 Db4"),  # E♭m7
    ("Ab1", "Ab1 Eb2 Db3 Gb3 Bb3 Gb3", "Gb3 Db4"),  # A♭9sus4
    ("Ab1", "Ab1 Eb2 Gb3 C4 Eb4 C4", "Gb3 C4"),  # A♭13
]
CELLO = "Db4:1 F4:1 C5:1 | Bb4:2 Ab4:1 | Gb4:1 Bb4:1 F5:1 | Eb5:2 Db5:1 | Db5:1 C5:1 Bb4:1 | Ab4:2 Gb4:1 | F4:3"

# The climb after the last refrain.
CLIMB = [
    ("Gb1", "Gb1 Db2 Bb2 F3 Ab3 Db4", "Db3 F3 Bb3 F4", "F4 Ab4 Bb4 Db5 F5 Ab5"),  # G♭maj9
    ("Gb1", "Gb1 Eb2 C3 Ab3 C4 Eb4", "Eb3 Ab3 C4 Eb4", "Ab4 C5 Eb5 Ab5 C6 Ab5"),  # A♭/G♭
    ("F1", "F1 C2 Ab2 Eb3 Ab3 C4", "C3 Ab3 C4 Eb4", "Ab4 C5 Eb5 Ab5 C6 Ab5"),  # Fm7
    ("Bb1", "Bb1 F2 Db3 Ab3 Db4 F4", "Db3 F3 Ab3 F4", "F4 Ab4 C5 F5 Ab5 C6"),  # B♭m9
    ("Eb2", "Eb2 Bb2 Gb3 Db4 F4 Bb4", "Gb3 Bb3 Db4 Eb4", "Bb4 Db5 F5 Bb5 Db6 Bb5"),  # E♭m9
    ("Ab1", "Ab1 Eb2 Db3 Gb3 Bb3 Eb4", "Eb3 Gb3 Bb3 Eb4", "Bb4 Db5 Eb5 Ab5 Bb5 Ab5"),  # A♭9sus4
]
RISE = "F5:2 Eb5:1 | Eb5:1 Ab5:2 | Ab5:2 Eb5:1 | F5:1 Ab5:1 C6:1 | Db6:2 Bb5:1 | Ab5:3"

# The harp's sixteenths under the last refrain and the climb.
FLOW = [
    "F3 C4 Eb4 F4 Ab4 C5 Eb5 C5 Ab4 F4 Eb4 C4", "Ab3 Db4 Eb4 Ab4 Db5 Eb5 Ab5 Eb5 C5 Ab4 Eb4 C4",
    "F3 Ab3 F4 Ab4 C5 F5 Ab5 F5 C5 Ab4 F4 Ab3", "F3 Bb3 F4 Ab4 Bb4 F5 Ab5 F5 Bb4 Ab4 F4 Bb3",
    "Gb3 Db4 F4 Bb4 Db5 F5 Bb5 F5 Db5 Bb4 F4 Db4", "Gb3 Bb3 Eb4 Ab4 Bb4 Eb5 Ab5 Eb5 Bb4 Ab4 Eb4 Bb3",
    "Ab3 C4 Eb4 Ab4 C5 Eb5 Ab5 Eb5 C5 Ab4 Eb4 C4", "Ab3 Bb3 Eb4 Ab4 Bb4 Eb5 Ab5 F5 D5 Bb4 Ab4 D4",
    "Gb3 Db4 F4 Bb4 Db5 F5 Bb5 F5 Db5 Bb4 F4 Db4", "A3 Db4 Eb4 A4 Db5 Eb5 A5 Eb5 Db5 A4 Eb4 Db4",
    "Ab3 C4 F4 Ab4 C5 F5 Ab5 F5 C5 Ab4 F4 C4", "Gb3 Bb3 Eb4 Ab4 Db5 Eb5 Ab5 Eb5 C5 Ab4 Eb4 C4",
    "F3 Bb3 F4 Ab4 Bb4 F5 Ab5 F5 Bb4 Ab4 F4 Bb3", "Ab3 C4 Eb4 Ab4 C5 Eb5 Ab5 C6 Ab5 Eb5 C5 Ab4",
    "Ab3 C4 Eb4 Ab4 C5 Eb5 Ab5 C6 Ab5 Eb5 C5 Ab4", "Ab3 Db4 F4 Ab4 Db5 F5 Ab5 C6 Ab5 F5 C5 Ab4",
    "Bb3 Db4 F4 Bb4 Db5 F5 Bb5 Db6 Bb5 F5 Db5 Bb4", "Bb3 Eb4 Ab4 Bb4 Db5 Eb5 Ab5 Eb5 Db5 Bb4 Ab4 Eb4",
]
# The tune an octave down, for the violas; it leaves the answer's note alone in its third bar.
LOW_TUNE = TUNE.replace("Bb4:1 C5:1 F5:1", "Bb4:1 Ab4:1 F5:1", 1)

# The five notes, one for each ribbon: (note, beat, length, touch).
FIVE = [("F4", 0, 3.0, 0.0), ("Ab4", 1, 3.0, -0.02), ("Eb5", 2, 3.0, 0.05), ("Db5", 3, 2.3, 0.02), ("C5", 5, 2.0, -0.03)]


def score(lib):
    """Everyone's part. Returns the players."""
    body = ("bell", 300, -1.5)
    P = {
        # Felt: the hammers a little further away.
        "piano": Player(lib, "piano", gain=1.5, width=0.45, send=0.27, release=0.42, split=0.74, eq=(("high", 3600, -2.5), ("bell", 260, -1.5))),
        "harp": Player(lib, "harp", gain=-3.0, pan=-0.24, width=0.38, send=0.34, release=0.6, eq=(body,)),
        "violins": Player(lib, "violins", gain=1.0, pan=-0.24, width=0.38, send=0.44, attack=0.15, release=0.26, skip=0.8, split=0.6, flat=0.85, eq=(("high", 5200, -2.0), ("bell", 2600, -1.5))),
        "violins2": Player(lib, "violins", gain=-5.0, pan=-0.1, width=0.45, send=0.48, attack=0.34, release=0.5, skip=0.8, split=0.8, flat=0.85, eq=(("high", 5200, -3.0), ("bell", 2600, -2.0))),
        "violas": Player(lib, "violas", gain=-4.0, pan=0.14, width=0.5, send=0.46, attack=0.34, release=0.5, skip=0.7, split=0.8, flat=0.85, eq=(body,)),
        "cellos": Player(lib, "cellos", gain=-2.0, pan=0.24, width=0.42, send=0.42, attack=0.2, release=0.4, skip=0.6, split=0.66, flat=0.85, eq=(body,)),
        "bass": Player(lib, "bass", gain=-3.0, pan=0.08, width=0.4, send=0.22, attack=0.16, release=0.4, skip=0.3, flat=0.8, eq=(("low", 420, 0),)),
        "flute": Player(lib, "flute", gain=-1.0, pan=0.08, width=0.34, send=0.42, attack=0.07, release=0.16, skip=0.12, flat=0.5),
        "clarinet": Player(lib, "clarinet", gain=-4.5, pan=-0.12, width=0.7, send=0.4, attack=0.07, release=0.16, skip=0.1, flat=0.5),
        "horn": Player(lib, "horn", gain=-5.5, pan=0.18, width=0.6, send=0.54, attack=0.13, release=0.3, skip=0.12, flat=0.6),
        "vibes": Player(lib, "vibes", gain=-2.5, pan=0.16, width=0.6, send=0.42, release=0.9),
        "bowed": Player(lib, "bowed", gain=-9.0, pan=-0.05, width=0.7, send=0.6, attack=1.0, release=1.4, skip=0.4, flat=0.7),
        "glock": Player(lib, "glock", gain=-14.0, pan=0.26, width=0.7, send=0.55, release=1.2),
        "pluck": Player(lib, "pluck-violins", gain=-4.0, pan=-0.18, width=0.45, send=0.34, release=0.25),
        "pluck2": Player(lib, "pluck-violas", gain=-4.0, pan=0.12, width=0.6, send=0.34, release=0.25),
        "pluck3": Player(lib, "pluck-cellos", gain=-2.5, pan=0.2, width=0.7, send=0.3, release=0.3),
        "shimmer": Player(lib, "shimmer", gain=-3.0, width=0.6, send=0.6, release=1.6, level=False),
    }

    def left(bar, text, vel, *, accent=0.05):
        """The piano's left hand: six eighths in one pedal, the first a little heavier."""
        for k, m in enumerate(ns(text)):
            P["piano"].play(m, bar * 3 + k * 0.5, 3 - k * 0.5 + 0.1, vel + (accent if k == 0 else -0.012 * k))

    def pad(bar, text, vel, *, who=("cellos", "violas", "violas", "violins2"), swell=None, dur=3.15):
        for voice, player in zip(text.split(), who):
            # The cellos sing more than the others: they sit further back when they hold.
            v = vel - (0.07 if player == "cellos" else 0)
            if ">" in voice:
                a, b = voice.split(">")
                P[player].play(n(a), bar * 3, 2.1, v, swell=swell)
                P[player].play(n(b), bar * 3 + 2, dur - 2, v - 0.02, attack=0.16)
            else:
                P[player].play(n(voice), bar * 3, dur, v, swell=swell)

    def run(player, bar, text, vel, *, start=0.0, step=0.5, hold=1.6, grow=0.0, over=0.2, until=None):
        """Notes one after another. They ring no further than the end of their bar, where the
        harmony moves on (or `until`, in beats of the bar)."""
        notes = ns(text)
        end = 3 + over if until is None else until
        for k, m in enumerate(notes):
            at = start + k * step
            P[player].play(m, bar * 3 + at, max(0.3, min(hold, end - at)), vel + grow * k / max(1, len(notes) - 1))

    def roll(player, bar, text, vel, *, start=0.0, spread=0.045, hold=3.0):
        """A rolled chord, from the bottom."""
        for k, m in enumerate(ns(text)):
            P[player].play(m, bar * 3 + start, hold, vel - 0.006 * k, late=k * spread)

    def bass(bar, name, vel, *, low=30, **kw):
        m = n(name)
        P["bass"].play(m + (12 if m < low else 0), bar * 3, 3.1, vel, **kw)

    def bells(bar, vel, *notes):
        for b, m in notes:
            P["glock"].play(n(m), bar * 3 + b, 3, vel)

    # ---------- Intro (bars 0-5): the five notes ----------
    piano = P["piano"]
    for m, b, d, v in FIVE:
        piano.play(n(m), b, d, 0.57 + v, late=0.0)
    roll("piano", 0, "Db2 Ab2", 0.42, hold=3.1)
    roll("piano", 1, "F2 Db3", 0.40, hold=3.0)
    piano.line(2, "Bb4:1 C5:1 F5:1 | Eb5:2 Db5:1", 0.57, legato=0.9)
    roll("piano", 2, "Bb1 F2 Db3", 0.41)
    roll("piano", 3, "Gb1 Db2 Bb2", 0.41)
    piano.line(4, "Ab5:2 Gb5:1 | F5:3", 0.56, legato=0.3)
    roll("piano", 4, "Eb2 Bb2 Gb3 Db4", 0.42)
    roll("piano", 5, "Ab1 Eb2 Db3 Bb3", 0.41)
    for bar, m in [(0, "Ab4"), (2, "F4"), (4, "Db5")]:
        P["bowed"].play(n(m), bar * 3, 5.5, 0.5)
    pad(4, REFRAIN[4][2], 0.42, swell=(0.35, 1.0))
    pad(5, REFRAIN[5][2], 0.48, swell=(0.8, 1.2))
    bass(4, "Eb2", 0.42, swell=(0.4, 1.0))
    bass(5, "Ab1", 0.48)
    run("harp", 4, "Eb3 Gb3 Bb3 Db4 Gb4 Bb4 Db5 Gb5", 0.42, step=0.25, start=0.5, hold=2.4)
    run("harp", 5, "Ab3 Db4 Eb4 Ab4 Bb4 Db5 Eb5 Ab5 Bb5 Db6 Eb6 Ab6", 0.40, step=1 / 6, start=0.98, hold=2.2, grow=0.05, over=0.5)
    # The mark tree peaks 1.15 s in: it starts that long before the bar it opens.
    P["shimmer"].play(60, 18 - 1.15 / BEAT, 5.0, 0.62, late=0.0)

    # ---------- A (bars 6-17): the piano ----------
    for i, (low, lh, voices, high) in enumerate(REFRAIN):
        bar = 6 + i
        rise = [0, 0, 0.01, 0.01, 0.03, 0.03, 0.02, 0, 0.03, 0.04, 0.05, 0.01][i]
        left(bar, lh, 0.37 + rise)
        bass(bar, low, 0.40 + rise, swell=(0.3, 1.0) if i == 0 else None)
        if i >= 2:
            pad(bar, voices, 0.38 + rise, swell=(0.8, 1.08))
    piano.line(6, TUNE, 0.57, legato=0.4, shape=[(0, 0), (0.35, 0.02), (0.45, 0.04), (0.62, 0), (0.86, 0.06), (1, 0)])
    # A soft note under the tune where it rests.
    for bar, m in [(7, "Ab4"), (9, "Bb4"), (11, "Db5"), (12, "Ab4"), (14, "Db5"), (15, "A4"), (16, "C5"), (17, "Gb4")]:
        piano.play(n(m), bar * 3, 2.0, 0.36)
    run("harp", 7, "Eb5 Ab5 C5", 0.42, start=1.0, hold=2.0)
    run("harp", 9, "Db5 F5 Ab5", 0.42, start=1.5, hold=2.0)
    run("harp", 11, "Bb4 Eb5 Ab5", 0.42, start=1.5, hold=2.0)
    run("harp", 13, "Ab4 D5 F5", 0.42, start=1.5, hold=2.0)
    run("harp", 16, "C5 Eb5 F5 Ab5 C6", 0.42, start=0.5, step=0.5, hold=2.0)
    run("harp", 17, "Ab3 Eb4 Gb4 Bb4 C5 Eb5 Gb5 Bb5", 0.42, start=1.0, step=0.25, hold=2.0, grow=0.05)
    P["bowed"].play(n("Ab4"), 18, 6.0, 0.42)
    P["bowed"].play(n("Db5"), 30, 6.0, 0.42)
    P["bowed"].play(n("Bb4"), 42, 2.9, 0.42)

    # ---------- A' (bars 18-29): the violins ----------
    for i, (low, lh, voices, high) in enumerate(REFRAIN):
        bar = 18 + i
        rise = [0, 0, 0.01, 0.01, 0.03, 0.03, 0.01, 0, 0.03, 0.04, 0.05, 0.02][i]
        left(bar, lh, 0.36 + rise)
        bass(bar, low, 0.50 + rise)
        P["pluck3"].play(n(low) + (12 if n(low) < 36 else 0), bar * 3, 2.0, 0.44)
        pad(bar, voices, 0.45 + rise, swell=(0.85, 1.1))
        run("piano", bar, high, 0.31 + rise, hold=1.2)
        if i % 2 == 0:
            run("harp", bar, " ".join(lh.split()[1:4]) + " " + " ".join(high.split()[:3]), 0.44, hold=2.4)
    tune = TUNE.rsplit("|", 1)[0] + "| Eb5:1 F5:1 Ab5:1"
    P["violins"].line(18, tune, 0.68, legato=0.16, first=0.28, shape=[(0, 0), (0.35, 0.02), (0.45, 0.05), (0.62, 0), (0.86, 0.07), (1, 0.03)])
    P["cellos"].line(18, ANSWER, 0.55, legato=0.14, first=0.3)
    bells(19, 0.44, (2, "C6"))
    bells(21, 0.44, (2, "Db6"))
    bells(23, 0.44, (2, "F6"))
    bells(26, 0.44, (2, "Eb6"))
    run("harp", 29, "Ab3 Eb4 Gb4 Bb4 C5 Eb5 Bb5 C6 Eb6 Ab6", 0.44, start=1.34, step=1 / 6, hold=1.6, grow=0.08, over=0.1)
    P["shimmer"].play(60, 90 - 1.15 / BEAT, 5.0, 0.54, late=0.0)

    # ---------- B (bars 30-45): away, and home ----------
    for i, (low, voices, arp) in enumerate(JOURNEY):
        bar = 30 + i
        rise = 0.025 * (i // 4) if i < 12 else 0.0
        m = n(low)
        P["pluck3"].play(m if m >= 36 else m + 12, bar * 3, 2.2, 0.54 + rise)
        bass(bar, low, 0.45 + rise)
        run("harp", bar, arp, 0.48 + rise, hold=2.0)
        pad(bar, voices, 0.42 + rise, swell=(0.85, 1.08))
        # The waltz: two quiet chords after each bass note.
        chord = [v.split(">")[0] for v in voices.split()]
        for b in (1, 2):
            for k, v in enumerate(chord[1:]):
                w = "C4" if b == 2 and ">" in voices and v == "Db4" else v
                piano.play(n(w) + 12, bar * 3 + b, 0.7, 0.27 + rise - 0.02 * (b - 1), late=0.004 * k)
        second = "C4" if ">" in voices else chord[2]
        P["pluck2"].play(n(chord[1]), bar * 3 + 1, 0.8, 0.44)
        P["pluck2"].play(n(second), bar * 3 + 2, 0.8, 0.41)
    P["flute"].line(30, FLUTE, 0.64, legato=0.08, shape=[(0, 0), (0.5, 0.02), (1, 0.05)])
    P["clarinet"].line(34, "G4:1.5 F#4:.5 D4:1 | F#4:2 G4:1 | E4:1.5 G4:.5 C4:1 | E4:2 F#4:1", 0.58, legato=0.08)
    # Home by way of the refrain itself, in B flat, then the flute brings it down.
    P["violins"].line(38, "D5:1 F5:1 C6:1 | Bb5:2 A5:1 | G5:1 A5:1 D6:1 | C6:2 F5:1", 0.66, legato=0.16, first=0.26, shape=[(0, 0), (0.6, 0.04), (1, 0)])
    P["flute"].line(40, "G5:1 A5:1 D6:1 | C6:2 F5:1 | F5:3 | Eb5:1 Db5:1 C5:1 | Bb4:1 Db5:1 F5:1 | Eb5:2 C5:1", 0.60, legato=0.08, shape=[(0, 0), (0.4, 0.02), (1, 0)])
    P["horn"].line(38, "F3:3 | D3:3 | Eb3:3 | F3:3", 0.52, legato=0.1)
    for bar, m in [(31, "G#6"), (33, "F#6"), (35, "B6"), (37, "A6"), (39, "D7"), (41, "C7"), (43, "Ab6")]:
        bells(bar, 0.44, (2, m))

    # ---------- C (bars 46-53): plucked ----------
    for i, (low, chord, quiet) in enumerate(GAME):
        bar = 46 + i
        m = n(low)
        P["pluck3"].play(m if m >= 36 else m + 12, bar * 3, 2.0, 0.66)
        bass(bar, low, 0.46)
        c = ns(chord)
        last = [n("A3") if i == 7 and x == n("Bb3") else x for x in c]
        P["pluck2"].play(c[0], bar * 3 + 1, 0.9, 0.54)
        P["pluck"].play(c[1] + 12, bar * 3 + 1, 0.9, 0.50)
        P["pluck2"].play(last[1], bar * 3 + 2, 0.9, 0.50)
        P["pluck"].play(last[2] + (12 if last[2] < 60 else 0), bar * 3 + 2, 0.9, 0.48)
        run("harp", bar, (low[:-1] + "2" if low[-1] == "1" else low) + " " + chord, 0.44, step=0.5, hold=2.0, until=2.0 if i == 7 else None)
        a, b = ns(quiet)
        P["violas"].play(a, bar * 3, 3.1, 0.40)
        if i == 7:
            P["violins2"].play(b, bar * 3, 2.05, 0.40)
            P["violins2"].play(n("A3"), bar * 3 + 2, 1.1, 0.40, attack=0.16)
        else:
            P["violins2"].play(b, bar * 3, 3.1, 0.40)
    P["vibes"].line(46, PLAY, 0.66, legato=0.5)
    P["clarinet"].line(46, PLAY, 0.62, octave=-1, legato=0.06)
    bells(47, 0.45, (2, "Eb6"))
    bells(49, 0.45, (2, "Db6"))
    bells(51, 0.45, (2, "C6"))
    bells(52, 0.45, (1, "Ab6"), (2, "Eb7"))

    # ---------- D (bars 54-61): night ----------
    for i, (low, lh, quiet) in enumerate(NIGHT):
        bar = 54 + i
        grow = [0, 0, 0, 0, 0.01, 0.02, 0.04, 0.08][i]
        left(bar, lh, 0.39 + grow)
        for v, who in zip(ns(quiet), ("violas", "violins2")):
            P[who].play(v, bar * 3, 3.2, 0.36 + grow * 1.3, swell=(0.85, 1.1))
        bass(bar, low, 0.45 + grow)
    P["cellos"].line(54, CELLO, 0.68, legato=0.16, first=0.3, shape=[(0, 0), (0.45, 0.04), (0.75, 0), (1, 0)])
    P["cellos"].play(n("F4"), 183, 3.1, 0.62, skip=0.7, swell=(0.9, 1.3))
    for bar, m, d in [(54, "F5", 6), (56, "Bb4", 6), (58, "F5", 3), (59, "Bb4", 3), (60, "Db5", 2.9)]:
        P["bowed"].play(n(m), bar * 3, d, 0.46)
    for bar, m in [(55, "Db6"), (57, "Bb5"), (59, "Db6")]:
        P["vibes"].play(n(m), bar * 3 + 1.5, 1.6, 0.44)
    pad(60, REFRAIN[5][2], 0.40, swell=(0.6, 1.1))
    pad(61, "Eb3 Gb3 C4 Eb4", 0.46, swell=(0.8, 1.4))
    run("harp", 61, "Ab3 C4 Eb4 Bb4 C5 Eb5 Bb5 C6 Eb6 Bb6", 0.44, start=1.34, step=1 / 6, hold=1.6, grow=0.1, over=0.1)
    P["shimmer"].play(60, 186 - 1.15 / BEAT, 5.0, 0.62, late=0.0)

    # ---------- A'' (bars 62-73): everyone ----------
    for i, (low, lh, voices, high) in enumerate(REFRAIN):
        bar = 62 + i
        rise = [0, 0, 0.01, 0.01, 0.03, 0.03, 0.01, 0.01, 0.04, 0.04, 0.05, 0.03][i]
        left(bar, lh, 0.40 + rise)
        bass(bar, low, 0.57 + rise)
        P["pluck3"].play(n(low) + (12 if n(low) < 36 else 0), bar * 3, 2.0, 0.50)
        pad(bar, voices, 0.52 + rise, swell=(0.88, 1.1))
        run("harp", bar, FLOW[i], 0.40 + rise, step=0.25, hold=1.0, over=0.1)
    swell = [(0, 0), (0.35, 0.02), (0.45, 0.04), (0.62, 0), (0.86, 0.06), (1, 0.03)]
    P["violins"].line(62, TUNE, 0.74, legato=0.16, first=0.22, shape=swell)
    P["violas"].line(62, LOW_TUNE, 0.60, octave=-1, legato=0.16, first=0.26, shape=swell)
    P["flute"].line(64, TUNE.split("|", 2)[2], 0.56, legato=0.08, shape=swell)
    P["horn"].line(62, ANSWER, 0.58, legato=0.12)
    P["cellos"].line(62, ANSWER, 0.55, legato=0.14, first=0.26)
    bells(62, 0.44, (0, "F6"), (1, "Ab6"), (2, "Eb7"), (3, "Db7"), (5, "C7"), (6, "Bb6"), (7, "C7"), (8, "F7"), (9, "Eb7"), (11, "Db7"))
    bells(70, 0.44, (0, "F7"), (2, "Eb7"), (6, "Ab7"), (8, "F7"))

    # ---------- The climb (bars 74-79) ----------
    for i, (low, lh, voices, high) in enumerate(CLIMB):
        bar = 74 + i
        rise = [0, 0.02, 0.03, 0.04, 0.05, -0.05][i]
        left(bar, lh, 0.41 + rise)
        bass(bar, low, 0.57 + rise)
        pad(bar, voices, 0.52 + rise, swell=(0.9, 1.1) if i < 5 else (1.0, 0.45))
        run("harp", bar, FLOW[12 + i], 0.41 + rise, step=0.25, hold=1.0, over=0.1)
    top = [(0, 0), (0.75, 0.05), (0.86, 0.03), (1, -0.1)]
    P["violins"].line(74, RISE, 0.76, legato=0.16, shape=top)
    P["violas"].line(74, RISE, 0.60, octave=-1, legato=0.16, shape=top)
    P["flute"].line(74, "Ab5:2 C6:1 | C6:1 C6:2 | C6:2 Ab5:1 | F5:1 Ab5:1 C6:1 | Db6:2 Bb5:1 | Ab5:3", 0.57, legato=0.08, shape=top)
    P["horn"].line(74, "Db4:2 C4:1 | C4:1 Eb4:2 | Eb4:2 C4:1 | Db4:1 C4:1 Ab3:1 | Bb3:2 Db4:1 | Db4:3", 0.60, legato=0.12, shape=top)
    P["cellos"].line(74, "Bb3:2 Ab3:1 | Ab3:3 | C4:2 Ab3:1 | Ab3:1 F3:1 Ab3:1 | Gb3:2 Bb3:1 | Gb3:3", 0.56, legato=0.14, shape=top)
    # The five notes pass to the bells.
    bells(74, 0.44, (0, "F6"), (0.5, "Ab6"), (1, "Eb7"), (4, "Ab6"), (4.5, "C7"), (5, "Eb7"), (7, "C7"), (8, "Ab6"), (9, "F7"), (10, "Ab7"), (11, "C8"), (12, "Db7"), (13, "Bb6"), (14, "Gb7"))

    # ---------- Coda (bars 80-86): the five notes ----------
    for m, b, d, v in FIVE:
        piano.play(n(m), 240 + b, d, 0.56 + v, late=0.0)
    roll("piano", 80, "Db2 Ab2", 0.42, hold=3.1)
    roll("piano", 81, "F2 Db3", 0.40)
    piano.line(82, "Bb4:1 C5:1 F5:1 | Eb5:2 Db5:1 | Gb5:1 F5:1 Eb5:1", 0.55, legato=0.4, shape=[(0, 0), (1, -0.02)])
    roll("piano", 82, "Bb1 F2 Db3 Ab3", 0.40)
    roll("piano", 83, "Gb1 Db2 Bb2 F3", 0.40)
    roll("piano", 84, "Ab1 Eb2 Db3 Bb3", 0.40)
    for bar, i, v in [(82, 2, 0.40), (83, 3, 0.41), (84, 5, 0.41)]:
        pad(bar, REFRAIN[i][2], v, swell=(0.8, 1.05))
        bass(bar, REFRAIN[i][0], 0.42)
    # Home: the chord opens upwards, and the first three notes answer once more, far above.
    roll("piano", 85, "Db2 Ab2 F3 C4 Eb4 Ab4", 0.44, spread=0.075, hold=8.0)
    pad(85, "Db3 Ab3 C4 Eb4", 0.40, swell=(1.0, 0.15), dur=6.5)
    P["bass"].play(n("Db2"), 255, 6.0, 0.44, swell=(1.0, 0.2))
    P["bowed"].play(n("Ab4"), 255, 6.0, 0.46)
    for b, m in [(1.5, "F5"), (2.0, "Ab5"), (2.5, "Eb6")]:
        P["harp"].play(n(m), 255 + b, 5.0, 0.44, late=0.0)
    P["glock"].play(n("Eb7"), 257.5, 4.0, 0.36, late=0.0)
    return P


# The last hand on the faders: (bar, dB), straight lines between.
RIDE = [(0, 0), (41, 0), (42, 1.5), (45, 1.5), (46, 0), (61, 0), (62, -0.8), (79, -0.8), (80, 0), (87, 0)]


PLAYERS = {}  # Set before the workers start, so they share the recordings' index.


def part(job):
    name, first, last = job
    p = PLAYERS[name]
    return name, p.place(p.render(p.notes[first:last]))


def mix(P, stems=None, workers=4):
    """The players in their places in the hall."""
    PLAYERS.update(P)
    size = 90
    jobs = [(name, i, i + size) for name, p in P.items() for i in range(0, len(p.notes), size)]
    total = (int(LENGTH * SR), 2)
    dry, send = np.zeros(total, np.float32), np.zeros(total, np.float32)
    parts = {name: np.zeros(total, np.float32) for name in P} if stems else None
    with ProcessPoolExecutor(workers, mp_context=get_context("fork")) as pool:
        for name, x in pool.map(part, jobs):
            dry += x
            send += x * P[name].send
            if parts:
                parts[name] += x
        if stems:
            for name, x in parts.items():
                sf.write(os.path.join(stems, f"{name}.flac"), np.clip(x * 0.5, -1, 1), SR, subtype="PCM_16")
    room = hall(3.6, [3.1, 3.0, 2.7, 2.3, 1.8, 1.2, 0.7], seed=11)
    send = sosfilt(butter(2, 140, "high", fs=SR, output="sos"), send, axis=0).astype(np.float32)
    x = dry + 0.92 * wet(send, room)
    bars, db = zip(*RIDE)
    return x * 10 ** (np.interp((np.arange(len(x)) / SR - LEAD) / BAR, bars, db) / 20)[:, None].astype(np.float32)


def loudness(x):
    """Integrated loudness (ITU-R BS.1770-4), in LUFS."""
    b1, a1 = [1.53512485958697, -2.69169618940638, 1.19839281085285], [1.0, -1.69065929318241, 0.73248077421585]
    b2, a2 = [1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621]
    y = sosfilt(np.array([b1 + a1, b2 + a2]), x, axis=0)
    size, hop = int(0.4 * SR), int(0.1 * SR)
    power = np.concatenate([np.zeros((1, 2)), np.cumsum(y**2, 0)])
    at = np.arange(0, len(y) - size, hop)
    z = ((power[at + size] - power[at]) / size).sum(1)
    l = -0.691 + 10 * np.log10(z + 1e-12)
    keep = l > -70
    gate = -0.691 + 10 * np.log10(z[keep].mean()) - 10
    keep &= l > gate
    return -0.691 + 10 * np.log10(z[keep].mean())


def master(x, target=-16.0, ceiling=-1.2):
    """A quiet master: the lowest rumble out, a little air, then a limiter that only catches the
    few highest peaks."""
    x = sosfiltfilt(butter(2, 30, "high", fs=SR, output="sos"), x, axis=0)
    x = bell(x, 240, -1.2, 0.7)
    x = shelf(x, 9000, 1.6)
    top = 10 ** (ceiling / 20)
    look = int(0.004 * SR)
    k = np.hanning(2 * look + 1)
    for _ in range(2):
        x = x * 10 ** ((target - loudness(x)) / 20)
        # True peaks: four times the rate. The lowest gain nearby, then smoothed, so the gain is
        # down before the peak arrives.
        peak = np.abs(resample_poly(x, 4, 1, axis=0)).max(1)[: len(x) * 4].reshape(-1, 4).max(1)
        want = minimum_filter1d(np.minimum(1.0, top / np.maximum(peak, 1e-9)), 2 * look + 1, mode="nearest")
        g = fftconvolve(np.pad(want, look, mode="edge"), k / k.sum(), "valid")
        x = x * np.minimum(g, 1.0)[:, None]
    # In from silence, out to silence.
    t = np.arange(len(x)) / SR
    fade = np.clip(t / 0.02, 0, 1) * np.clip((LENGTH - t) / 2.6, 0, 1) ** 1.6
    return (x * fade[:, None]).astype(np.float32)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out")
    ap.add_argument("--samples", default=os.path.join(os.path.dirname(HERE), "build", "instruments"))
    ap.add_argument("--stems", default=None, help="also write each player's part here")
    ap.add_argument("--lufs", type=float, default=-16.0)
    args = ap.parse_args()
    if args.stems:
        os.makedirs(args.stems, exist_ok=True)
    P = score(Library(args.samples))
    x = master(mix(P, args.stems), args.lufs)
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    sf.write(args.out, x, SR, subtype="PCM_24")
    notes = sum(len(p.notes) for p in P.values())
    print(f"{args.out}: {LENGTH:.1f} s, {notes} notes, {loudness(x):.1f} LUFS, sample peak {20 * np.log10(np.abs(x).max()):.1f} dBFS")


if __name__ == "__main__":
    sys.exit(main())
