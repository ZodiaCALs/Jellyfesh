#!/usr/bin/env python3
"""Makes the main README's picture of a film: its poster at 1280 x 720 with a play button.

    python3 marketing/promo/tools/play_button.py POSTER.jpg OUT.jpg [--y 548] [--size 96]

GitHub plays no video in a README, so the README shows this picture and links it to the film on the
website. --y is the middle of the button and --size its width, in pixels of the picture; the button
is always in the middle across. Needs Pillow.
"""
import argparse

from PIL import Image, ImageDraw, ImageFilter

WIDTH, HEIGHT = 1280, 720
FINE = 4  # The button is drawn this many times larger, then reduced, for smooth edges.
INK = (27, 26, 44)  # The titles' ink in the v0.1.1 film.


def button(size):
    """A round play button of `size` pixels, with room around it for its shadow."""
    room = size // 2
    big = (size + 2 * room) * FINE
    middle, radius = big / 2, size * FINE / 2
    circle = (middle - radius, middle - radius, middle + radius, middle + radius)

    shadow = Image.new("RGBA", (big, big), INK + (0,))
    ImageDraw.Draw(shadow).ellipse([v + (FINE * size / 12 if i % 2 else 0) for i, v in enumerate(circle)], fill=INK + (90,))
    layer = shadow.filter(ImageFilter.GaussianBlur(size * FINE / 9))

    face = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    draw = ImageDraw.Draw(face)
    draw.ellipse(circle, fill=INK + (225,), outline=(255, 255, 255, 230), width=round(size * FINE / 28))
    # An equilateral triangle looks centred when its centroid, not its box, is in the middle.
    side = radius * 0.86
    left = middle - side * 0.866 / 3
    draw.polygon([(left, middle - side / 2), (left, middle + side / 2), (left + side * 0.866, middle)], fill=(255, 255, 255, 255))
    layer.alpha_composite(face)
    return layer.resize((big // FINE, big // FINE), Image.LANCZOS)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("poster")
    parser.add_argument("out")
    parser.add_argument("--y", type=int, default=548)
    parser.add_argument("--size", type=int, default=96)
    args = parser.parse_args()
    picture = Image.open(args.poster).convert("RGB").resize((WIDTH, HEIGHT), Image.LANCZOS).convert("RGBA")
    mark = button(args.size)
    picture.alpha_composite(mark, ((WIDTH - mark.width) // 2, args.y - mark.height // 2))
    picture.convert("RGB").save(args.out, quality=88, optimize=True, progressive=True)


if __name__ == "__main__":
    main()
