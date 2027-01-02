#!/usr/bin/env python3
"""The README's lyrics that light up word by word: writes website/assets/lyrics-sing.svg.

    pip install fonttools uharfbuzz
    python3 marketing/readme/lyrics.py [Inter-Bold.otf]

Four lines of the website's invented song, by the apps' own rules (ADR-0059): a word fills from its start to its
end and rises by 6 % of the text's size; one held for 900 ms or more swells letter by letter; then the lines
glide up, each 40 ms after the one above it. Everything is an outline of Inter Bold (SIL Open Font License), so
it looks alike wherever it is shown. Where less motion is asked for, the first line stands there, lit.
"""
import os
import sys

import uharfbuzz as hb
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(ROOT, "website", "assets", "lyrics-sing.svg")
FONT = sys.argv[1] if len(sys.argv) > 1 else "/usr/share/fonts/opentype/inter/Inter-Bold.otf"

# The words of each line and how long each is sung, ms (website/index.html, #new).
LINES = [
    ("Morning folds the harbour into light", [560, 520, 220, 680, 420, 1500]),
    ("Every rope and mast remembers night", [420, 440, 220, 520, 760, 1500]),
    ("Slow tide, carry what I couldn’t say", [560, 760, 520, 300, 200, 520, 1600]),
    ("Lanterns drifting out across the bay", [640, 560, 300, 520, 220, 1700]),
]
LEAD, PAUSE, REST, HELD, LATER = 700, 600, 2000, 900, 40
WIDTH, HEIGHT, LEFT, SIZE = 1080, 300, 44, 50
ACTIVE, STEP = 128, 82  # the current line's baseline, and how far the next one is below it
SOFT = 0.5 * SIZE  # the soft edge of the light
FLUID = "cubic-bezier(.22,1,.36,1)"

font = TTFont(FONT)
glyphs, names, units = font.getGlyphSet(), font.getGlyphOrder(), font["head"].unitsPerEm
face = hb.Font(hb.Face(hb.Blob.from_file_path(FONT)))
scale = SIZE / units


def shaped(text):
    """Each letter's outline at its place in the line, and its left and right edge."""
    buffer = hb.Buffer()
    buffer.add_str(text)
    buffer.guess_segment_properties()
    hb.shape(face, buffer, {"kern": True, "liga": False, "calt": False})
    x, out = 0.0, []
    for info, at in zip(buffer.glyph_infos, buffer.glyph_positions):
        pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
        glyphs[names[info.codepoint]].draw(TransformPen(pen, (scale, 0, 0, -scale, x + at.x_offset * scale, 0)))
        width = at.x_advance * scale - 0.02 * SIZE  # letter-spacing: -0.02em
        out.append((pen.getCommands(), x, x + width))
        x += width
    return out


clock, lines = LEAD, []
for text, lengths in LINES:
    letters, at, words, start = shaped(text), 0, [], clock
    for word, ms in zip(text.split(" "), lengths):
        part = letters[at : at + len(word)]
        words.append({"letters": part, "start": clock, "ms": ms, "left": part[0][1], "right": part[-1][2]})
        at += len(word) + 1
        clock += ms
    lines.append({"start": start, "end": clock, "words": words})
    clock += PAUSE
TOTAL = clock - PAUSE + REST

css, body, masks = [], [], []
pc = lambda ms: f"{max(0, min(100, ms / TOTAL * 100)):.3f}".rstrip("0").rstrip(".") + "%"


def moves(name, steps):
    """Keyframes from (ms, declarations) pairs; what a step says holds until the next one begins."""
    css.append(f"@keyframes {name}{{" + "".join(f"{pc(ms)}{{{what}}}" for ms, what in steps) + "}")


for i, line in enumerate(lines):
    # Where the line stands while each line is the current one, and how bright it is there.
    place = lambda k: ACTIVE + (i - k) * STEP
    bright = lambda k: 1 if k == i else (0.5 if k == i + 1 else 0.72 if k in (i - 1, i - 2) else 0)
    steps = [(0, f"transform:translateY({place(0)}px);opacity:{bright(0)}")]
    for k in range(1, len(lines)):
        late = lines[k]["start"] + max(0, i - k + 1) * LATER
        steps.append((late, f"transform:translateY({place(k - 1)}px);opacity:{bright(k - 1)};animation-timing-function:{FLUID}"))
        steps.append((late + 480, f"transform:translateY({place(k)}px);opacity:{bright(k)}"))
    steps.append((TOTAL, steps[-1][1]))
    moves(f"l{i}", steps)
    parts = []
    for w, word in enumerate(line["words"]):
        name, start, ms = f"{i}{w}", word["start"], word["ms"]
        left, width = word["left"] - 2, word["right"] - word["left"] + 4
        run = width + SOFT
        # The light: a bar with a soft right edge that comes from the left of the word.
        masks.append(f'<mask id="m{name}" maskUnits="userSpaceOnUse" x="{left - 4:.1f}" y="{-SIZE * 1.1:.1f}" width="{width + 12:.1f}" height="{SIZE * 1.5:.1f}">'
                     f'<rect class="f{name}{"" if i == 0 else " unlit"}" x="{left:.1f}" y="{-SIZE * 1.1:.1f}" width="{run:.1f}" height="{SIZE * 1.5:.1f}" fill="url(#soft{name})"/></mask>'
                     f'<linearGradient id="soft{name}" gradientUnits="userSpaceOnUse" x1="{left + width:.1f}" y1="0" x2="{left + run:.1f}" y2="0"><stop stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>')
        away, here = f"transform:translateX({-run:.1f}px)", "transform:none"
        moves(f"f{name}", [(0, away), (start, away), (start + ms, here), (TOTAL, here)])
        up = f"transform:translateY({-0.06 * SIZE:.1f}px)"
        gone = lines[i + 1]["start"] if i + 1 < len(lines) else TOTAL
        moves(f"u{name}", [(0, here), (start, f"{here};animation-timing-function:{FLUID}"), (start + max(300, ms), up), (min(gone, TOTAL - 1), up),
                           (min(gone + 480, TOTAL), here if gone < TOTAL else up)] + ([(TOTAL, here)] if gone < TOTAL else []))
        css.append(f".f{name}{{animation-name:f{name}}}.u{name}{{animation-name:u{name}}}")
        shapes = []
        for n, (path, a, b) in enumerate(word["letters"]):
            if ms < HELD:
                shapes.append(path)
                continue
            each = ms / 2
            begin = start + n * each / max(1, len(word["letters"]) - 1)
            letter = f"s{name}{n}"
            ease = "animation-timing-function:cubic-bezier(.37,0,.63,1)"
            moves(letter, [(0, here), (begin, f"{here};{ease}"), (begin + each / 2, f"transform:scale(1.08);{ease}"), (begin + each, here), (TOTAL, here)])
            css.append(f".{letter}{{animation-name:{letter};transform-origin:{(a + b) / 2:.1f}px {-0.2 * SIZE:.1f}px}}")
            shapes.append(f'<path class="{letter}" d="{path}"/>')
        ink = "".join(shapes) if ms >= HELD else f'<path d="{"".join(shapes)}"/>'
        parts.append(f'<g class="u{name}"><g opacity=".5">{ink}</g><g mask="url(#m{name})">{ink}</g></g>')
    css.append(f".l{i}{{animation-name:l{i}}}")
    body.append(f'<g class="l{i}" transform="translate(0 {ACTIVE + i * STEP})" opacity="{1 if i == 0 else 0.72 if i < 3 else 0}">{"".join(parts)}</g>')
moves("all", [(0, "opacity:0"), (350, "opacity:1"), (TOTAL - 350, "opacity:1"), (TOTAL, "opacity:0")])

spoken = "Lyrics that light up word by word: " + " / ".join(text for text, _ in LINES)
svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" width="{WIDTH}" height="{HEIGHT}" role="img" aria-label="{spoken}">
<!-- Made by marketing/readme/lyrics.py: an invented song, lit word by word as the apps do it (ADR-0059). -->
<style>
.unlit{{transform:translateX(-200%)}}
@media (prefers-reduced-motion:no-preference){{
.sings *{{animation-duration:{TOTAL}ms;animation-timing-function:linear;animation-iteration-count:infinite}}
.sings{{animation:all {TOTAL}ms linear infinite}}
}}
{chr(10).join(css)}
</style>
<defs>
<radialGradient id="a" cx=".1" cy="0" r=".75"><stop stop-color="#584aa8" stop-opacity=".85"/><stop offset="1" stop-color="#584aa8" stop-opacity="0"/></radialGradient>
<radialGradient id="b" cx="1" cy="1" r=".75"><stop stop-color="#126c80" stop-opacity=".85"/><stop offset="1" stop-color="#126c80" stop-opacity="0"/></radialGradient>
<linearGradient id="v" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#fff" stop-opacity="0"/><stop offset=".2" stop-color="#fff"/><stop offset=".72" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
<mask id="edge" maskUnits="userSpaceOnUse" x="0" y="0" width="{WIDTH}" height="{HEIGHT}"><rect width="{WIDTH}" height="{HEIGHT}" fill="url(#v)"/></mask>
<clipPath id="stage"><rect width="{WIDTH}" height="{HEIGHT}" rx="28"/></clipPath>
</defs>
<g clip-path="url(#stage)"><rect width="{WIDTH}" height="{HEIGHT}" fill="#0c0f16"/><rect width="{WIDTH}" height="{HEIGHT}" fill="url(#a)"/><rect width="{WIDTH}" height="{HEIGHT}" fill="url(#b)"/>
<g mask="url(#edge)"><g class="sings" fill="#fff"><defs>{"".join(masks)}</defs><g transform="translate({LEFT} 0)">{"".join(body)}</g></g></g></g>
</svg>
'''
open(OUT, "w", encoding="utf-8").write(svg)
print(f"{os.path.relpath(OUT, ROOT)}: {len(svg) / 1024:.0f} KB, {TOTAL / 1000:.1f} s, widest line {max(l['words'][-1]['right'] for l in lines) + 2 * LEFT:.0f} of {WIDTH}")
