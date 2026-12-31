#!/usr/bin/env python3
"""Draw the press kit's logo, key art and large portraits.

Writes PNGs to site/static/generated/press/: the wordmark in the game's
title font on a transparent background, key art (the wordmark over a scene
from site/static/generated/renders/) and each minister's portrait at 16x.
Everything is scaled by whole numbers, so the pixels stay square. Needs
Pillow. scripts/site-assets.sh runs it; to run it alone:

    python3 scripts/gen-press-art.py
"""

import re
import tomllib
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
GENERATED = ROOT / "site/static/generated"
OUT = GENERATED / "press"
FONT = ROOT / "crates/game/assets/fonts/Silkscreen-Regular.ttf"
KEY_SCENE = GENERATED / "renders/parliament-high-senate.png"


def palette():
    """The standard palette, from the CSS the game exports."""
    css = (GENERATED / "palette.css").read_text()
    found = {}
    for name, value in re.findall(r"--([a-z-]+): (#[0-9a-f]{6});", css):
        found.setdefault(name, value)  # standard comes first
    return found


def wordmark(lines, scale, colours):
    """Gold letters with a dark outline and a hard shadow, `scale` px a dot."""
    font = ImageFont.truetype(str(FONT), 8)  # Silkscreen's native size
    masks = []
    for line in lines:
        mask = Image.new("1", (len(line) * 9 + 8, 12))
        draw = ImageDraw.Draw(mask)
        draw.fontmode = "1"  # no smoothing
        x = 0
        for ch in line:
            draw.text((x, 0), ch, font=font, fill=1)
            x += round(font.getlength(ch))
        masks.append(mask.crop(mask.getbbox()))
    gap, pad = 3, 2
    width = max(m.width for m in masks) + 2 * pad
    height = sum(m.height for m in masks) + gap * (len(masks) - 1) + 2 * pad
    art = Image.new("RGBA", (width, height))
    y = pad
    spots = []
    for m in masks:
        spots.append((m, (width - m.width) // 2, y))
        y += m.height + gap
    around = [(dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1, 2)]
    for m, x, y in spots:
        for dx, dy in around:
            art.paste(colours["outline"], (x + dx, y + dy), m)
    for m, x, y in spots:
        art.paste(colours["gold"], (x, y), m)
    return art.resize((width * scale, height * scale), Image.NEAREST)


def key_art(name, size, logo, top, focus):
    """`KEY_SCENE` cropped to `size` around `focus` (0..1), logo on top."""
    scene = Image.open(KEY_SCENE).convert("RGBA")
    w, h = size
    zoom = -(-max(w / scene.width, h / scene.height) // 1)  # whole numbers
    scene = scene.resize((int(scene.width * zoom), int(scene.height * zoom)), Image.NEAREST)
    left = round((scene.width - w) * focus[0])
    upper = round((scene.height - h) * focus[1])
    art = scene.crop((left, upper, left + w, upper + h))
    art.alpha_composite(logo, ((w - logo.width) // 2, top))
    save(art.convert("RGB"), name)


def save(image, name):
    path = OUT / name
    path.parent.mkdir(parents=True, exist_ok=True)
    image.save(path, optimize=True)
    print(f"wrote {path.relative_to(ROOT)} {image.width}x{image.height}")


def main():
    colours = palette()
    wide = ["THE WEIGHT OF OFFICE"]
    stacked = ["THE WEIGHT", "OF OFFICE"]
    save(wordmark(wide, 14, colours), "logo-wide.png")
    save(wordmark(stacked, 20, colours), "logo-stacked.png")
    if KEY_SCENE.exists():
        key_art("key-art-wide.png", (1920, 1080), wordmark(wide, 10, colours), 90, (0.5, 0.3))
        key_art("key-art-square.png", (1080, 1080), wordmark(stacked, 11, colours), 45, (0.5, 0.3))
    world = tomllib.loads((ROOT / "content/world.toml").read_text())
    for minister in world["advisors"]:
        face = Image.open(ROOT / f"content/portraits/{minister['id']}.png").convert("RGBA")
        big = face.resize((face.width * 16, face.height * 16), Image.NEAREST)
        save(big, f"cast/{minister['id']}.png")


if __name__ == "__main__":
    main()
