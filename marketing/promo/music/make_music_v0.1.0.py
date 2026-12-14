#!/usr/bin/env python3
"""The v0.1.0 film's music: an original piece synthesised here, with numpy only.

    python3 marketing/promo/music/make_music_v0.1.0.py OUT.wav

48 kHz, 16-bit stereo, 148.8 s. 100 BPM, so a beat is 0.6 s and a bar 2.4 s:
the grid of scene-v0.1.0/ (K.SCENES), whose cuts land on these bars. F major,
in sections that follow the film: a quiet cold open, a warm groove under the
listening scenes, a sparer passage for AI Lyrics and the unofficial plugins,
a driving one for "Faster" and Customize, a breath at Jellyfesh Pro, the
fullest bars under the feature wall, and a resolve under the end card. Bells
mark what the screens do. No samples and no recordings: every sound is made
below from sine waves and noise with a fixed seed, so the file is the same
each time. The voices are those of make_music.py (the v0.0.7 film's bed).
"""
import sys
import wave

import numpy as np

SR = 48000
BPM = 100
BEAT = 60 / BPM            # 0.6 s
BAR = 4 * BEAT             # 2.4 s
BARS = 62
LENGTH = BARS * BAR        # 148.8 s
N = int(round(LENGTH * SR))
rng = np.random.default_rng(20261214)


def hz(midi):
    return 440.0 * 2 ** ((midi - 69) / 12)


def env_adsr(n, a, d, s, r, total):
    """An envelope n samples long: attack a, decay d to level s, release r (seconds)."""
    t = np.arange(n) / SR
    e = np.ones(n) * s
    e = np.where(t < a, t / max(a, 1e-4), e)
    dmask = (t >= a) & (t < a + d)
    e = np.where(dmask, 1 - (1 - s) * (t - a) / max(d, 1e-4), e)
    rel_start = total - r
    rmask = t >= rel_start
    return np.where(rmask, e * np.clip(1 - (t - rel_start) / max(r, 1e-4), 0, 1), e)


def tail(sig, ms=20):
    """Fades the last `ms` of a voice to silence, so a cut-off tail never clicks."""
    n = min(len(sig), int(ms / 1000 * SR))
    ramp = 0.5 + 0.5 * np.cos(np.linspace(0, np.pi, n))
    sig = sig.copy()
    if sig.ndim == 1:
        sig[-n:] *= ramp
    else:
        sig[-n:] *= ramp[:, None]
    return sig


def place(buf, start, sig, pan=0.0):
    """Adds a mono or stereo signal into the stereo buffer at `start` seconds, panned."""
    i = int(round(start * SR))
    if i >= N:
        return
    if sig.ndim == 1:
        sig = np.stack([sig * np.sqrt(0.5 * (1 - pan)), sig * np.sqrt(0.5 * (1 + pan))], axis=1)
    if i < 0:
        sig = sig[-i:]
        i = 0
    j = min(N, i + len(sig))
    buf[i:j] += sig[: j - i]


def fft_filter(x, lo=None, hi=None, slope=0.25):
    """A zero-phase band filter by FFT, with raised-cosine edges (`slope` octaves wide)."""
    n = len(x)
    spec = np.fft.rfft(x, axis=0)
    f = np.fft.rfftfreq(n, 1 / SR)
    g = np.ones_like(f)
    with np.errstate(divide="ignore"):
        lf = np.log2(np.maximum(f, 1e-3))
    if lo:
        g *= np.clip((lf - np.log2(lo)) / slope + 0.5, 0, 1)
    if hi:
        g *= np.clip((np.log2(hi) - lf) / slope + 0.5, 0, 1)
    g = 0.5 - 0.5 * np.cos(np.pi * g)
    if x.ndim == 2:
        g = g[:, None]
    return np.fft.irfft(spec * g, n=n, axis=0)


# ---------- Voices ----------

def pad_note(midi, dur, amp=1.0, bright=1.0):
    """A soft pad: three slightly detuned additive voices, slow attack and release."""
    n = int((dur + 1.4) * SR)
    t = np.arange(n) / SR
    out = np.zeros((n, 2))
    f0 = hz(midi)
    for k, (cents, pan) in enumerate([(-7, -0.6), (0, 0.0), (6, 0.6)]):
        f = f0 * 2 ** (cents / 1200)
        vib = 1 + 0.0015 * np.sin(2 * np.pi * (0.21 + 0.07 * k) * t + k)
        phase = 2 * np.pi * f * np.cumsum(vib) / SR
        v = np.zeros(n)
        for h in range(1, 9):
            if f * h > 9000:
                break
            v += np.sin(h * phase + 0.3 * h * k) * (1 / h ** (1.9 - 0.5 * bright))
        out[:, 0] += v * np.sqrt(0.5 * (1 - pan))
        out[:, 1] += v * np.sqrt(0.5 * (1 + pan))
    e = env_adsr(n, 0.8, 0.6, 0.85, 1.3, n / SR)
    return out * e[:, None] * amp * 0.06


def air_note(midi, dur):
    """A soft sine an octave or two above the pad, with a slow tremolo: the mix's air."""
    n = int((dur + 1.4) * SR)
    t = np.arange(n) / SR
    v = np.sin(2 * np.pi * hz(midi) * t) * (0.75 + 0.25 * np.sin(2 * np.pi * 0.4 * t + midi))
    e = env_adsr(n, 1.0, 0.5, 0.9, 1.3, n / SR)
    return np.stack([v * e, np.roll(v, 240) * e], axis=1) * 0.012


def bell(midi, amp=1.0, decay=1.6):
    """A glassy bell: FM with an inharmonic modulator and a quick shimmer."""
    n = int(decay * 4 * SR)
    t = np.arange(n) / SR
    f = hz(midi)
    mod = np.sin(2 * np.pi * f * 3.5 * t) * 1.4 * np.exp(-t / 0.35)
    car = np.sin(2 * np.pi * f * t + mod)
    car += 0.35 * np.sin(2 * np.pi * f * 2.0 * t) * np.exp(-t / (decay * 0.5))
    a = np.minimum(t / 0.004, 1) * np.exp(-t / decay)
    return tail(car * a * amp * 0.09, 60)


def pluck(midi, amp=1.0, decay=0.42):
    """A soft plucked note: harmonics that fade faster the higher they are."""
    n = int(decay * 5 * SR)
    t = np.arange(n) / SR
    f = hz(midi)
    v = np.zeros(n)
    for h in range(1, 10):
        if f * h > 12000:
            break
        v += np.sin(2 * np.pi * f * h * t + h) * np.exp(-t * (1 / decay) * (1 + 0.55 * (h - 1))) / h
    return tail(v * np.minimum(t / 0.003, 1) * amp * 0.11, 40)


def bass_note(midi, dur, amp=1.0):
    n = int((dur + 0.12) * SR)
    t = np.arange(n) / SR
    f = hz(midi)
    v = np.sin(2 * np.pi * f * t) + 0.32 * np.sin(2 * np.pi * 2 * f * t) + 0.08 * np.sin(2 * np.pi * 3 * f * t)
    v = np.tanh(1.4 * v) / np.tanh(1.4)
    return v * env_adsr(n, 0.008, 0.25, 0.7, 0.1, n / SR) * amp * 0.22


def kick(amp=1.0):
    n = int(0.6 * SR)
    t = np.arange(n) / SR
    f = 46 + 110 * np.exp(-t / 0.035)
    v = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t / 0.2)
    click = fft_filter(rng.standard_normal(n), lo=1500, hi=6000) * np.exp(-t / 0.004) * 0.1
    return tail((v + click) * np.minimum(t / 0.001, 1) * amp * 0.5, 60)


NOISE = rng.standard_normal(SR * 2)
CLAP_NOISE = fft_filter(NOISE, lo=1100, hi=6000)
HAT_NOISE = fft_filter(NOISE, lo=6500)
AIR_NOISE = fft_filter(NOISE, lo=300, hi=9000)


def clap(amp=1.0):
    n = int(0.35 * SR)
    t = np.arange(n) / SR
    e = np.zeros(n)
    for k, d in enumerate([0.0, 0.009, 0.019]):
        e += np.where(t >= d, np.exp(-(t - d) / (0.006 if k < 2 else 0.07)), 0) * (0.7 if k < 2 else 1.0)
    return tail(CLAP_NOISE[:n] * e * amp * 0.16)


def hat(amp=1.0, decay=0.028):
    n = int(0.2 * SR)
    t = np.arange(n) / SR
    return tail(HAT_NOISE[1000 : 1000 + n] * np.exp(-t / decay) * np.minimum(t / 0.0015, 1) * amp * 0.07)


def impact(amp=1.0):
    """A soft boom for a new chapter: a falling sub, a breath of air, and a bright edge."""
    n = int(3.0 * SR)
    t = np.arange(n) / SR
    f = 34 + 40 * np.exp(-t / 0.18)
    sub = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t / 0.7)
    air = np.resize(AIR_NOISE, n)
    air = fft_filter(air, lo=200, hi=3500) * np.exp(-t / 0.45) * 0.35
    return tail((sub * 0.9 + air) * np.minimum(t / 0.004, 1) * amp * 0.55, 200)


def riser(dur, amp=1.0):
    """Air that brightens and swells towards the next chapter."""
    n = int(dur * SR)
    x = np.arange(n) / SR / dur
    bands = [(400, 900), (900, 2000), (2000, 4500), (4500, 10000)]
    noise = rng.standard_normal(n)
    out = np.zeros(n)
    for k, (lo, hi) in enumerate(bands):
        centre = (k + 0.5) / len(bands)
        out += fft_filter(noise, lo=lo, hi=hi) * np.exp(-((x - centre * 0.9 - 0.05) / 0.28) ** 2)
    return out * x ** 2.2 * np.minimum((1 - x) / 0.02, 1) * amp * 0.12


def whoosh(dur=0.6, amp=1.0):
    """A short swell of air into a cut."""
    r = riser(dur, amp * 0.8)
    return np.stack([r, np.roll(r, 180)], axis=1)


# ---------- The arrangement ----------
CHORDS = {
    "Fmaj9": [53, 57, 60, 64, 67],
    "Dm9": [50, 57, 60, 64, 65],
    "Bbmaj9": [46, 53, 57, 60, 62],
    "C": [48, 55, 62, 64, 67],
    "Am7": [45, 52, 55, 60, 64],
    "Gm9": [43, 50, 53, 57, 58],
}
ROOTS = {"Fmaj9": 41, "Dm9": 38, "Bbmaj9": 34, "C": 36, "Am7": 33, "Gm9": 31}

# One chord a bar, in sections that follow the film's scenes (scene-v0.1.0/kit.js, K.SCENES).
SECTIONS = [
    # name,        bars, chords,                                        energy
    ("open",       3, ["Fmaj9", "Dm9", "Bbmaj9"],                         0),
    ("radio",      5, ["Fmaj9", "Am7", "Bbmaj9", "C", "Fmaj9"],          2),
    ("foryou",     3, ["Dm9", "Bbmaj9", "C"],                             2),
    ("ailyrics",   4, ["Dm9", "Bbmaj9", "Fmaj9", "C"],                    1),
    ("lyricsbar",  3, ["Gm9", "Bbmaj9", "C"],                             2),
    ("sound",      2, ["Dm9", "C"],                                       2),
    ("sources",    3, ["Fmaj9", "Am7", "Bbmaj9"],                         3),
    ("qr",         3, ["C", "Dm9", "Bbmaj9"],                             3),
    ("api",        2, ["Gm9", "C"],                                       3),
    ("unofficial", 3, ["Dm9", "Bbmaj9", "C"],                             1),
    ("downloads",  5, ["Fmaj9", "Am7", "Bbmaj9", "Gm9", "C"],            3),
    ("faster",     3, ["Dm9", "Bbmaj9", "C"],                             4),
    ("customize",  3, ["Fmaj9", "Dm9", "Bbmaj9"],                         4),
    ("corners",    2, ["Gm9", "C"],                                       3),
    ("mac",        2, ["Am7", "Dm9"],                                     3),
    ("platforms",  2, ["Bbmaj9", "C"],                                    3),
    ("sorting",    3, ["Fmaj9", "Am7", "Bbmaj9"],                         2),
    ("pro",        3, ["Gm9", "Bbmaj9", "C"],                             1),
    ("wall",       5, ["Fmaj9", "Dm9", "Bbmaj9", "Gm9", "C"],            5),
    ("end",        3, ["Fmaj9", "Fmaj9", "Fmaj9"],                        0),
]
PLAN = []          # (bar, name of section, chord, energy)
STARTS = {}        # section → first bar
for name, bars, chords, energy in SECTIONS:
    STARTS[name] = len(PLAN)
    assert len(chords) == bars, name
    for c in chords:
        PLAN.append((len(PLAN), name, c, energy))
assert len(PLAN) == BARS, len(PLAN)


def at(section, beats=0.0):
    """The time of `beats` after a section's first bar."""
    return STARTS[section] * BAR + beats * BEAT


def build():
    pad = np.zeros((N, 2))
    air = np.zeros((N, 2))
    keys = np.zeros((N, 2))      # bells and plucks
    bass = np.zeros((N, 2))
    drums = np.zeros((N, 2))
    fx = np.zeros((N, 2))
    kick_env = np.zeros(N)

    def add_kick(t0, amp):
        place(drums, t0, kick(amp))
        i = int(t0 * SR)
        n = min(N - i, int(0.35 * SR))
        if n > 0:
            kick_env[i : i + n] = np.maximum(kick_env[i : i + n], np.exp(-np.arange(n) / SR / 0.12))

    for b, sec, name, energy in PLAN:
        t0 = b * BAR
        chord = CHORDS[name]
        # The pad: every bar, held into the next; the end card's chord held to the fade.
        if sec == "end":
            dur = LENGTH - t0 - 1.5 if b == STARTS["end"] else 0
        else:
            dur = BAR + 0.15
        if dur > 0:
            bright = 0.6 if energy <= 1 else 0.85 if energy <= 3 else 1.0
            amp = 0.7 if sec == "open" and b == 0 else 1.0
            place(pad, t0, pad_note(chord[0] + 12, dur, amp * 0.5, bright))
            for m in chord[1:]:
                place(pad, t0, pad_note(m + (12 if energy >= 4 and m < 52 else 0), dur, amp, bright))
            for m in chord[-2:]:
                place(air, t0, air_note(m + 24, dur))
        if energy == 0:
            continue
        root = ROOTS[name]
        # The bass: beat 1 and the "and" of 2; a push on 4 from energy 3.
        place(bass, t0, bass_note(root, BEAT * 1.4, 1.0 if energy > 1 else 0.7))
        place(bass, t0 + BEAT * 1.5, bass_note(root, BEAT * 0.9, 0.75 if energy > 1 else 0.5))
        if energy >= 3:
            place(bass, t0 + BEAT * 3, bass_note(root + 7, BEAT * 0.5, 0.6))
            place(bass, t0 + BEAT * 3.5, bass_note(root + 12, BEAT * 0.45, 0.55))
        # Drums: energy 1 a soft kick on 1; 2 kicks on 1 and 3, claps on 2 and 4; 4 and up four
        # on the floor with sixteenth hats.
        for beat in range(4):
            bt = t0 + beat * BEAT
            if energy == 1:
                if beat == 0:
                    add_kick(bt, 0.6)
            elif energy <= 3:
                if beat in (0, 2):
                    add_kick(bt, 0.9 if beat == 0 else 0.75)
                if beat in (1, 3):
                    place(drums, bt, clap(0.55 if energy == 2 else 0.7), pan=0.05)
            else:
                add_kick(bt, 0.9 if beat in (0, 2) else 0.78)
                if beat in (1, 3):
                    place(drums, bt, clap(0.8), pan=0.05)
            steps = 4 if energy >= 4 else 2
            for s in range(steps):
                st = bt + s * BEAT / steps
                accent = 1.0 if s % 2 == 1 else 0.55
                level = {1: 0.4, 2: 0.65, 3: 0.75, 4: 0.85, 5: 0.95}[energy]
                place(drums, st, hat(accent * level), pan=0.35 if s % 2 else -0.2)
        # The plucked arpeggio: eighths, sixteenths from energy 4.
        tones = sorted(chord)[1:] + [chord[2] + 12, chord[3] + 12]
        pattern = [0, 2, 3, 1, 4, 2, 5, 3]
        per = 16 if energy >= 4 else 8
        if energy >= 2:
            for s in range(per):
                st = t0 + s * BAR / per
                m = tones[pattern[s % len(pattern)] % len(tones)] + 12
                vel = (0.75 if s % 2 == 0 else 0.5) * (0.8 if per == 16 else 1.0)
                place(keys, st, pluck(m, vel, 0.33 if per == 16 else 0.45), pan=-0.35 if s % 2 else 0.35)
        elif sec in ("ailyrics", "unofficial", "pro"):
            # The sparer passages: a pluck on each beat, high and soft.
            for s in range(4):
                place(keys, t0 + s * BEAT, pluck(tones[(s * 2) % len(tones)] + 24, 0.4, 0.6), pan=0.3 - 0.2 * s)

    # ---- The cold open: a note for each line, then the lettering's glass arpeggio.
    for k, m in enumerate([72, 76, 79]):
        place(keys, at("open", 1 + k), bell(m, 0.85, 1.8), pan=-0.2 + 0.2 * k)
    for k, m in enumerate([60, 64, 67, 72, 76, 79, 84, 88]):
        place(keys, at("open", 4) + k * 0.16, bell(m, 0.5 + 0.04 * k, 1.4), pan=-0.5 + k * 0.14)
    place(keys, at("open", 7), bell(91, 0.45, 2.2), pan=0.2)

    # ---- What the screens do.
    accents = [
        ("radio", 6, 84, 0.6), ("radio", 7, 79, 0.35), ("radio", 9, 81, 0.35), ("radio", 11, 84, 0.35),
        ("radio", 15.1, 88, 0.5), ("radio", 16.1, 84, 0.6), ("radio", 16.1, 88, 0.4),
        ("ailyrics", 5, 84, 0.55), ("ailyrics", 7.85, 81, 0.5), ("ailyrics", 7.85, 88, 0.4),
        ("lyricsbar", 4.6, 88, 0.45), ("lyricsbar", 8.1, 84, 0.4),
        ("sound", 1.8, 86, 0.5), ("sound", 4, 81, 0.45),
        ("sources", 5.6, 84, 0.4), ("sources", 9, 86, 0.45),
        ("qr", 3.4, 79, 0.4), ("qr", 5.8, 84, 0.6), ("qr", 6.8, 86, 0.6), ("qr", 7.8, 89, 0.65), ("qr", 8.6, 91, 0.5),
        ("api", 1.9, 84, 0.45), ("api", 4, 74, 0.5),
        ("unofficial", 4.6, 81, 0.45), ("unofficial", 7.3, 84, 0.5), ("unofficial", 7.9, 88, 0.45),
        ("downloads", 12.8, 84, 0.45), ("downloads", 13.4, 86, 0.45), ("downloads", 17.6, 88, 0.5),
        ("faster", 4, 84, 0.55), ("faster", 5, 86, 0.55), ("faster", 6, 88, 0.55), ("faster", 7, 91, 0.6),
        ("corners", 2.2, 81, 0.4), ("corners", 2.7, 84, 0.4), ("corners", 3.2, 86, 0.4),
        ("corners", 3.7, 88, 0.4), ("corners", 4.2, 91, 0.4), ("corners", 4.7, 93, 0.4),
        ("mac", 2.2, 84, 0.45), ("mac", 4.2, 88, 0.5),
        ("sorting", 4.4, 81, 0.4), ("sorting", 5.8, 84, 0.45), ("sorting", 7, 86, 0.4), ("sorting", 8.8, 88, 0.5),
        ("pro", 5, 84, 0.45), ("pro", 7.1, 86, 0.5),
    ]
    for sec, beats, m, amp in accents:
        place(keys, at(sec, beats), bell(m, amp, 1.2), pan=0.25)
    # The file names' parts, two by two (downloads).
    for k, beats in enumerate([4.5, 5.3, 6.1, 6.9]):
        place(keys, at("downloads", beats), bell(79 + 2 * k, 0.4, 0.8), pan=-0.3 + 0.2 * k)
        place(keys, at("downloads", beats + 0.12), bell(84 + 2 * k, 0.3, 0.6), pan=0.2)
    # Customize: the typefaces and the layouts.
    for k, beats in enumerate([6.8, 7.2, 7.6, 8]):
        place(keys, at("customize", beats), bell(84 + 2 * k, 0.42, 0.6), pan=0.3)
    for k, beats in enumerate([10, 10.8, 11.5]):
        place(keys, at("customize", beats), bell(81 + 3 * k, 0.5, 1.0), pan=-0.2)
    # The five apps, one by one.
    for k in range(5):
        place(keys, at("platforms", 1 + 0.75 * k), bell(76 + [0, 2, 4, 7, 9][k], 0.65, 1.3), pan=-0.6 + 0.3 * k)
    # Pro: "AI Lyrics. AI Sorting. Customize.", then the code taken.
    for k, m in enumerate([79, 83, 86]):
        place(keys, at("pro", 1.5 + 0.5 * k), bell(m, 0.7, 1.6), pan=-0.3 + 0.3 * k)
    place(keys, at("pro", 8.2), bell(88, 0.85, 2.0))
    place(keys, at("pro", 8.2), bell(91, 0.5, 2.0), pan=0.3)
    # The wall: a bright figure on every bar.
    for b in range(5):
        t0 = at("wall", 4 * b)
        for k, m in enumerate([84, 88, 91, 93]):
            place(keys, t0 + k * BEAT / 2, bell(m - (2 if b == 3 else 0), 0.32, 0.7), pan=-0.4 + 0.27 * k)
    # The end: a falling arpeggio over the last chord.
    for k, m in enumerate([88, 84, 81, 76, 72, 69]):
        place(keys, at("end", 1.5) + k * 0.42, bell(m, 0.55 - 0.05 * k, 2.2), pan=0.4 - 0.16 * k)

    # ---- Chapters: an impact, and air rising into it; a whoosh into the other cuts.
    chapters = ["radio", "ailyrics", "sources", "downloads", "faster", "customize", "pro", "wall", "end"]
    for sec, *_ in SECTIONS[1:]:
        t = at(sec)
        if sec in chapters:
            place(fx, t, impact(0.85 if sec == "end" else 1.0))
            place(fx, t - 1.8, np.stack([riser(1.8, 0.9), riser(1.8, 0.9)], axis=1))
        else:
            place(fx, t - 0.6, whoosh(0.6, 0.7))
    place(fx, at("pro", 8.2), impact(0.7))
    place(fx, at("pro", 8.2) - 1.2, np.stack([riser(1.2, 0.8), riser(1.2, 0.8)], axis=1))

    # Pad and bass make room for the kick (a gentle pump).
    pad *= (1 - 0.3 * kick_env)[:, None]
    bass *= (1 - 0.45 * kick_env)[:, None]
    return pad + air, keys, bass, drums, fx


def reverb(x, seconds=2.6, bright=0.5):
    """A stereo hall: exponentially decaying, slightly different noise in each ear."""
    n = int(seconds * SR)
    t = np.arange(n) / SR
    ir = np.zeros((n, 2))
    for ch in range(2):
        noise = fft_filter(rng.standard_normal(n), lo=180, hi=7000 * bright + 1500)
        ir[:, ch] = noise * np.exp(-t / (seconds / 6.5))
    ir[: int(0.012 * SR)] = 0
    ir /= np.sqrt((ir ** 2).sum(axis=0))
    size = 1 << int(np.ceil(np.log2(len(x) + n)))
    out = np.zeros_like(x)
    for ch in range(2):
        out[:, ch] = np.fft.irfft(np.fft.rfft(x[:, ch], size) * np.fft.rfft(ir[:, ch], size), size)[: len(x)]
    return out


def eq(x):
    """The mix's tone: less low-mid mud, a little presence and air."""
    n = len(x)
    spec = np.fft.rfft(x, axis=0)
    lf = np.log2(np.maximum(np.fft.rfftfreq(n, 1 / SR), 1.0))
    db = -3.0 * np.exp(-((lf - np.log2(280)) / 0.9) ** 2)
    db += 2.0 * np.exp(-((lf - np.log2(4200)) / 1.1) ** 2)
    db += 1.5 / (1 + np.exp(-(lf - np.log2(9500)) * 3))
    return np.fft.irfft(spec * (10 ** (db / 20))[:, None], n=n, axis=0)


def compress(x, threshold_db=-16.0, ratio=1.6, attack=0.01, release=0.18):
    """Gentle bus compression from a smoothed level (10 ms blocks, then per sample)."""
    block = int(0.01 * SR)
    m = len(x) // block
    level = np.sqrt((x[: m * block] ** 2).mean(axis=1).reshape(m, block).mean(axis=1) + 1e-12)
    gain_db = -np.maximum(20 * np.log10(level) - threshold_db, 0) * (1 - 1 / ratio)
    smooth = np.zeros(m)
    g = 0.0
    a_att = np.exp(-0.01 / attack)
    a_rel = np.exp(-0.01 / release)
    for i in range(m):
        coef = a_att if gain_db[i] < g else a_rel
        g = coef * g + (1 - coef) * gain_db[i]
        smooth[i] = g
    gains = np.interp(np.arange(len(x)), np.arange(m) * block + block / 2, smooth)
    return x * (10 ** (gains / 20))[:, None]


def main():
    out_path = sys.argv[1] if len(sys.argv) > 1 else "music-v0.1.0.wav"
    pad, keys, bass, drums, fx = build()
    dry = pad * 0.9 + keys * 0.85 + bass * 0.95 + drums * 0.9 + fx * 0.8
    send = pad * 0.35 + keys * 0.6 + drums * 0.08 + fx * 0.35
    mix = dry + reverb(send, 2.8, 0.55) * 0.55
    mix = fft_filter(mix, lo=28, slope=0.5)
    mix = eq(mix)
    mix = compress(mix)
    # The shape: a quieter cold open that grows into Radio, breaths at AI Lyrics, the unofficial
    # plugins and Pro, the wall at full level.
    t = np.arange(N) / SR
    keys_t = [0, at("open", 7), at("radio") - 0.2, at("radio"),
              at("ailyrics"), at("ailyrics", 14), at("lyricsbar"),
              at("unofficial"), at("unofficial", 11), at("downloads"),
              at("pro"), at("pro", 8), at("pro", 8.2), at("wall") - 0.1, at("wall"), at("end"), LENGTH]
    keys_db = [-5, -3.5, -1.5, 0,
               -1.5, -1.0, 0,
               -1.2, -0.8, 0,
               -2.5, -2.0, -0.5, -0.5, 0.5, 0, 0]
    mix *= (10 ** (np.interp(t, keys_t, keys_db) / 20))[:, None]
    fade = np.clip(t / 0.03, 0, 1) * np.clip((LENGTH - 0.05 - t) / 3.0, 0, 1) ** 1.6
    mix *= fade[:, None]
    # Loudness about -16 LUFS for the web, peaks kept under -1.5 dBFS with a soft knee.
    rms = np.sqrt((mix[int(at("radio") * SR) : int(at("end") * SR)] ** 2).mean())
    mix *= 0.135 / max(rms, 1e-9)
    knee = 10 ** (-3.0 / 20)
    a = np.abs(mix)
    over = a > knee
    mix[over] = np.sign(mix[over]) * (knee + (1 - knee) * np.tanh((a[over] - knee) / (1 - knee)))
    peak = np.abs(mix).max()
    ceiling = 10 ** (-1.5 / 20)
    if peak > ceiling:
        mix *= ceiling / peak
    pcm = np.clip(np.round(mix * 32767), -32768, 32767).astype("<i2")
    with wave.open(out_path, "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())
    print(f"{out_path}: {LENGTH:.1f} s, peak {20 * np.log10(np.abs(mix).max()):.2f} dBFS")


if __name__ == "__main__":
    main()
