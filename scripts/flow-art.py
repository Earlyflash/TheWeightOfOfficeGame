#!/usr/bin/env python3
"""Draw the pictures in docs/HOW_WE_BUILD.md, in the game's pixel-art style.

Writes docs/images/how-we-build/*.png. Colours come from the game itself
(`style.rs`'s art set and the site's generated palette.css), the portraits and
event picture from content/, the fonts from crates/game/assets/fonts. Art is
drawn small and scaled up by a whole number, as docs/ART.md asks; only the
captions are drawn at full size. Change a label or a scene here and re-run:

    pip install pillow
    python3 scripts/flow-art.py            # every picture
    python3 scripts/flow-art.py route      # just one

If the flow changes, change the page and its alt text too.
"""

import re
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "images" / "how-we-build"
FONTS = ROOT / "crates" / "game" / "assets" / "fonts"
S = 4  # output pixels per art pixel
W = 480


def load_colours():
    css = (ROOT / "site/static/generated/palette.css").read_text()
    standard = css.split("}")[0]
    out = {
        k.replace("-", "_"): tuple(int(v[i : i + 2], 16) for i in (0, 2, 4))
        for k, v in re.findall(r"--([\w-]+): #(\w{6});", standard)
    }
    rs = (ROOT / "crates/game/src/style.rs").read_text()
    art = rs[rs.index("mod art {") :]
    for name, r, g, b in re.findall(
        r"const (\w+): Color32 = Color32::from_rgb\((\d+), (\d+), (\d+)\)", art
    ):
        out[name.lower()] = (int(r), int(g), int(b))
    return out


C = load_colours()
PIXEL = ImageFont.truetype(str(FONTS / "Silkscreen-Regular.ttf"), 8)


def body_font(size):
    return ImageFont.truetype(str(FONTS / "AtkinsonHyperlegible-Regular.ttf"), size)


def mix(a, b, k):
    return tuple(round(x + (y - x) * k) for x, y in zip(a, b))


def h2(a, b):
    """A small fixed hash, so the scenery is the same every time."""
    x = (a * 374761393 + b * 668265263) & 0xFFFFFFFF
    x = ((x ^ (x >> 13)) * 1274126177) & 0xFFFFFFFF
    return x ^ (x >> 16)


class Art:
    def __init__(self, h, fill="night"):
        self.h = h
        self.img = Image.new("RGB", (W, h), C[fill])
        self.d = ImageDraw.Draw(self.img)
        self.d.fontmode = "1"
        self.captions = []

    def rect(self, x, y, w, h, c):
        if w > 0 and h > 0:
            c = C[c] if isinstance(c, str) else c
            self.d.rectangle((x, y, x + w - 1, y + h - 1), fill=c)

    def box(self, x, y, w, h, c, edge="outline"):
        self.rect(x, y, w, h, edge)
        self.rect(x + 1, y + 1, w - 2, h - 2, c)

    def label(self, x, y, text, c="parchment", centre=False):
        """Silkscreen at its native 8px: 5px capitals starting at y."""
        if centre:
            x -= round(self.d.textlength(text, font=PIXEL) / 2)
        self.d.text((x, y - 4), text, font=PIXEL, fill=C[c])

    def caption(self, x, y, text, c="parchment", size=31):
        """Reading text, centred on x, drawn at full size after scaling."""
        self.captions.append((x, y, text, C[c], size))

    def paste(self, path, x, y):
        im = Image.open(ROOT / path).convert("RGBA")
        self.img.paste(im, (x, y), im)

    def glow(self, cx, cy, r, c, k):
        """A soft round light: three flat steps, like the game's lamps."""
        px = self.img.load()
        for y in range(max(0, cy - r), min(self.h, cy + r + 1)):
            for x in range(max(0, cx - r), min(W, cx + r + 1)):
                d = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5 / r
                if d < 1:
                    step = 1.0 if d < 0.4 else 0.6 if d < 0.7 else 0.3
                    px[x, y] = mix(px[x, y], C[c], k * step)

    def sprite(self, x, y, rows, key):
        for j, row in enumerate(rows):
            for i, ch in enumerate(row):
                if ch in key:
                    self.rect(x + i, y + j, 1, 1, key[ch])

    def crop_top(self, n):
        self.h -= n
        self.img = self.img.crop((0, n, W, n + self.h))
        self.d = ImageDraw.Draw(self.img)
        self.captions = [(x, y - n, *rest) for x, y, *rest in self.captions]

    def frame(self):
        self.d.rectangle((0, 0, W - 1, self.h - 1), outline=C["outline"])
        self.d.rectangle((1, 1, W - 2, self.h - 2), outline=C["gold"])
        self.d.rectangle((2, 2, W - 3, self.h - 3), outline=C["outline"])

    def save(self, name):
        big = self.img.resize((W * S, self.h * S), Image.NEAREST)
        d = ImageDraw.Draw(big)
        for x, y, text, c, size in self.captions:
            font = body_font(size)
            width = d.textlength(text, font=font)
            assert width <= W * S, f"caption too long: {text}"
            d.text((x * S, y * S), text, font=font, fill=c, anchor="ma")
        OUT.mkdir(parents=True, exist_ok=True)
        path = OUT / f"{name}.png"
        big.quantize(255, dither=Image.Dither.NONE).save(path, optimize=True)
        print(f"wrote {path.relative_to(ROOT)} {big.size} {path.stat().st_size // 1024} KB")


# ---- props -----------------------------------------------------------------

ROBOT = [
    ".....g.....",
    ".....o.....",
    ".ooooooooo.",
    ".osssssslo.",
    ".oswsswslo.",
    ".osssssslo.",
    ".ossskkslo.",
    ".ooooooooo.",
    "....oo.....",
    ".ooooooooo.",
    "ovvvtptvvvo",
    "ovvvtttvvvo",
    "oovvvtvvvoo",
    "osovvvvvoso",
    ".oovvvvvoo.",
    "..ooooooo..",
    "..odo.odo..",
    "..ooo.ooo..",
]


def robot(a, x, y, vest="leather"):
    """One of the fleet: a brass clerk in a waistcoat. 11x18."""
    a.sprite(x, y, ROBOT, {
        "o": "outline", "g": "good", "s": "brass", "l": "gold", "w": "lamp_light",
        "k": "wood_dark", "d": "wood_dark", "v": vest, "t": "parchment", "p": "stamp",
    })


def folder(a, x, y, w=16, h=11, tab=None):
    a.rect(x, y - 2, w // 2, 3, "outline")
    a.rect(x + 1, y - 1, w // 2 - 2, 2, tab or "folder")
    a.box(x, y, w, h, "folder")
    a.rect(x + 1, y + h - 2, w - 2, 1, "folder_shade")
    if tab:
        a.rect(x + 1, y + 1, w - 2, 1, tab)


def letter(a, x, y):
    a.box(x, y, 13, 9, "paper")
    for i in range(1, 6):
        a.rect(x + i, y + i, 1, 1, "paper_shade")
        a.rect(x + 12 - i, y + i, 1, 1, "paper_shade")
    a.rect(x + 6, y + 5, 1, 1, "stamp")


def paper(a, x, y, w, h, lines=3, tone="paper"):
    a.box(x, y, w, h, tone)
    for i in range(lines):
        a.rect(x + 3, y + 3 + i * 3, w - 6 - (i % 2) * 3, 1, "paper_shade")


def tick(a, x, y, c="good"):
    for dx, dy in [(0, 3), (1, 4), (2, 5), (3, 4), (4, 3), (5, 2), (6, 1)]:
        a.rect(x + dx, y + dy - 1, 1, 2, c)


def arrow(a, x, y, c="gold"):
    """A right-pointing chevron badge, centred on x, y."""
    a.box(x - 7, y - 6, 14, 13, "menu_well", "gold")
    a.d.rectangle((x - 8, y - 7, x + 7, y + 7), outline=C["outline"])
    a.rect(x - 4, y - 1, 5, 3, c)
    for i in range(4):
        a.rect(x + i, y - 3 + i, 1, 7 - 2 * i, c)


def lamp(a, x, y):
    a.glow(x + 4, y + 5, 15, "lamp_halo", 0.35)
    a.rect(x, y, 9, 3, "lamp_green")
    a.rect(x + 1, y + 3, 7, 1, "lamp_light")
    a.rect(x + 4, y + 4, 1, 6, "brass")
    a.rect(x + 2, y + 10, 5, 1, "brass")


def table(a, x, y, w, h):
    a.rect(x, y, w, 1, "manila_dark")
    a.rect(x, y + 1, w, 2, "wood")
    a.rect(x, y + 3, w, 1, "outline")
    a.rect(x + 2, y + 4, w - 4, h - 4, "wood_dark")


def stamped(a, x, y, w, text, c="stamp"):
    a.d.rectangle((x, y, x + w - 1, y + 10), outline=C[c])
    a.label(x + w // 2 + 1, y + 3, text, c, centre=True)


def red_box(a, x, y, w=46, full=True):
    """The leader's red box, lid up, with folders standing in it."""
    a.box(x + 2, y, w - 4, 15, "leather")
    a.rect(x + 4, y + 2, w - 8, 11, "wood_dark")
    a.rect(x + w // 2 - 3, y + 4, 6, 4, "gold")
    if full:
        for i in range((w - 8) // 7):
            top = y + 8 + (i * 5) % 4
            a.box(x + 4 + i * 7, top, 9, 14, "folder")
            a.rect(x + 5 + i * 7, top + 1, 7, 2, ["teal", "stamp", "icon_blue", "good"][i % 4])
    a.box(x, y + 17, w, 17, "stamp")
    a.rect(x + 1, y + 18, w - 2, 1, "tile_lit")
    a.rect(x + 1, y + 31, w - 2, 2, "leather")
    a.box(x + w // 2 - 4, y + 21, 8, 6, "gold")
    a.rect(x + w // 2 - 1, y + 23, 2, 2, "outline")


def monitor(a, x, y, w=20, h=14):
    a.box(x, y, w, h, "slate")
    a.rect(x + 2, y + 2, w - 4, h - 4, "night")
    for i in range((h - 5) // 2):
        n = 3 + h2(x, i) % (w - 9)
        a.rect(x + 3 + (i % 2) * 2, y + 3 + i * 2, n, 1, ["good", "gold", "teal", "echo"][h2(i, y) % 4])
    a.rect(x + w // 2 - 2, y + h, 4, 2, "outline")


def window(a, x, y, w, h, tone="menu_lit"):
    a.box(x, y, w, h, "stone_shade")
    a.rect(x + 2, y + 2, w - 4, h - 4, tone)
    for i in range(w // 5):
        a.rect(x + 3 + h2(i, x) % (w - 6), y + 3 + h2(i, y) % (h // 2), 1, 1, "star")
    a.rect(x + w // 2, y + 2, 1, h - 4, "stone_shade")
    a.rect(x + 2, y + h // 2, w - 4, 1, "stone_shade")


def signature(a, x, y):
    pts = [(0, 3), (2, 0), (3, 4), (5, 1), (6, 3), (8, 2), (9, 4), (11, 2), (13, 3), (18, 2)]
    a.d.line([(x + i, y + j) for i, j in pts], fill=C["ink_echo"])


def pen(a, x, y):
    for i in range(14):
        a.rect(x + i, y - i, 3, 2, "outline" if i > 2 else "gold")
    a.rect(x - 1, y + 1, 2, 2, "ink")


def stamp_tool(a, x, y):
    a.box(x + 4, y, 8, 5, "wood")
    a.box(x + 6, y + 4, 4, 6, "wood_dark")
    a.box(x, y + 9, 16, 5, "wood")
    a.rect(x + 1, y + 13, 14, 2, "stamp")


def scales(a, x, y):
    a.rect(x + 11, y, 2, 24, "gold")
    a.rect(x + 7, y + 24, 10, 2, "brass")
    a.rect(x, y + 3, 24, 1, "gold")
    for px in (0, 19):
        for i in range(5):
            a.rect(x + px + 2 - i // 2, y + 4 + i, 1, 1, "brass")
            a.rect(x + px + 2 + i // 2, y + 4 + i, 1, 1, "brass")
        a.rect(x + px - 2, y + 9, 9, 2, "gold")


# ---- scenery ---------------------------------------------------------------


def dusk(a, ground):
    bands = ["night", "menu_hover", "plum", "menu_edge", "pool_rim", "tile_dark", "cloud", "sun_low", "ember"]
    step = ground / len(bands)
    for i, c in enumerate(bands):
        top = round(i * step)
        a.rect(0, top, W, ground - top, c)
        if i:
            for x in range(top % 2, W, 2):
                a.rect(x, top - 1, 1, 1, c)
    for i in range(60):
        a.rect(h2(i, 1) % W, h2(i, 2) % max(1, ground // 2), 1, 1, "parchment" if i % 9 == 0 else "star")


def skyline(a, ground, seed, low, high, c, lit=True):
    x, i = 0, 0
    while x < W:
        w = 8 + h2(seed, i) % 16
        t = low + h2(seed + 1, i) % (high - low)
        a.rect(x, ground - t, w, t, c)
        if h2(seed + 2, i) % 4 == 0:
            a.rect(x + w // 2, ground - t - 4, 1, 4, c)
        if lit:
            for wy in range(ground - t + 3, ground - 3, 4):
                for wx in range(x + 2, x + w - 2, 3):
                    if h2(wx, wy) % 5 == 0:
                        a.rect(wx, wy, 1, 1, "window_lit")
        x += w + h2(seed + 3, i) % 3
        i += 1


def dome(a, cx, base, r):
    """Parliament's green dome with its lantern, sitting on a drum."""
    top = base - r - 8
    for dy in range(r):
        half = round((r * r - (r - dy) ** 2) ** 0.5)
        y = base - 8 - r + dy
        a.rect(cx - half - 1, y, half * 2 + 2, 1, "outline")
        a.rect(cx - half, y, half * 2, 1, "dome")
        a.rect(cx - half + half // 3, y, max(1, half // 4), 1, "dome_lit")
        for rib in (-2, 0, 2):
            a.rect(cx + rib * half // 3, y, 1, 1, "dome_rib")
    a.rect(cx - r - 2, base - 8, r * 2 + 4, 2, "stone_lit")
    a.rect(cx - r, base - 6, r * 2, 6, "stone")
    for x in range(cx - r + 3, cx + r - 3, 6):
        a.rect(x, base - 6, 2, 6, "stone_shade")
    a.box(cx - 4, top - 6, 8, 8, "stone_lit")
    a.rect(cx - 2, top - 4, 4, 4, "window_lit")
    a.rect(cx - 5, top - 8, 10, 2, "stone_shade")


def flag(a, x, y, h=30):
    a.rect(x, y, 1, h, "parchment")
    a.rect(x - 1, y - 1, 3, 1, "gold")
    for col in range(18):
        dy = [0, 0, 0, 1, 1, 2, 2, 1, 1, 0, 0, 0, 1, 1, 2, 2, 1, 1][col]
        shade = col % 9 > 5
        for row in range(11):
            gold = 4 <= row < 7
            c = ("brass" if shade else "gold") if gold else ("teal_dark" if shade else "teal")
            a.rect(x + 1 + col, y + 1 + row + dy, 1, 1, c)


def room(a, x, y, w, h, wall="wall", floor="wood_dark"):
    a.rect(x, y, w, h, wall)
    dark = mix(C[wall], C["wall_dark"], 0.6)
    for i in range(6, w, 12):
        a.rect(x + i, y, 1, h, dark)
    a.rect(x, y, w, 2, mix(C[wall], (0, 0, 0), 0.35))
    a.rect(x, y + h - 9, w, 1, "outline")
    a.rect(x, y + h - 8, w, 8, floor)
    for i in range(0, w, 16):
        a.rect(x + i, y + h - 8, 1, 8, mix(C[floor], (0, 0, 0), 0.25))


def plate(a, x, y, w, number, title):
    """A brass nameplate with a step number."""
    a.box(x, y, w, 11, "menu_well", "brass")
    if number:
        a.rect(x, y, 13, 11, "gold")
        a.label(x + 7, y + 3, str(number), "ink", centre=True)
        a.label(x + 17, y + 3, title, "gold")
    else:
        a.label(x + w // 2 + 1, y + 3, title, "gold", centre=True)


# ---- the scenes of the main picture (148 x 58 each) ------------------------

RW, RH = 148, 58


def s_idea(a, x, y):
    a.box(x + 8, y + 6, 66, 32, "wood", "wood_dark")
    a.rect(x + 10, y + 8, 62, 28, "manila")
    notes = [(13, 10, "parchment"), (28, 12, "teal"), (43, 10, "parchment"), (58, 13, "firework_pink"),
             (17, 23, "gold"), (33, 24, "parchment"), (50, 23, "rain")]
    for nx, ny, c in notes:
        a.box(x + nx, y + ny, 12, 10, c)
        a.rect(x + nx + 3, y + ny + 3, 6, 1, "smoke")
        a.rect(x + nx + 3, y + ny + 5, 4, 1, "smoke")
        a.rect(x + nx + 5, y + ny, 2, 1, "stamp")
    a.paste("content/portraits/chief_of_staff.png", x + 84, y + 9)
    table(a, x + 78, y + 39, 62, 11)
    letter(a, x + 122, y + 30)
    letter(a, x + 127, y + 27)
    a.glow(x + 126, y + 14, 11, "lamp_halo", 0.4)
    a.box(x + 123, y + 9, 8, 8, "lamp_light")
    a.box(x + 125, y + 16, 4, 4, "brass")


def s_queue(a, x, y):
    cols = [("URGENT", "stamp", 3), ("HIGH", "ember", 4), ("MED", "gold", 3), ("LOW", "dome", 4)]
    a.box(x + 6, y + 5, 112, 45, "wood_dark")
    for i, (name, c, n) in enumerate(cols):
        cx = x + 8 + i * 27
        a.rect(cx, y + 7, 26, 9, "wood")
        if name == "URGENT":
            a.rect(cx, y + 7, 26, 9, "stamp")
            a.label(cx + 13, y + 9, "NOW", "parchment", centre=True)
        else:
            a.label(cx + 13, y + 9, name, "parchment", centre=True)
        for row in range(4):
            a.rect(cx, y + 17 + row * 8, 26, 7, "night")
            if row >= 4 - n:
                a.box(cx + 2, y + 18 + row * 8, 20, 6, "folder")
                a.rect(cx + 3, y + 19 + row * 8, 5, 4, c)
    robot(a, x + 126, y + 32, "teal_dark")
    folder(a, x + 120, y + 24, 15, 9, "stamp")


def s_build(a, x, y):
    window(a, x + 52, y + 5, 44, 17)
    a.box(x + 80, y + 8, 6, 6, "lamp_light", "lamp_light")
    for i, (vest, dx) in enumerate([("leather", 8), ("teal_dark", 56), ("ink_echo", 104)]):
        lamp(a, x + dx + 27, y + 26)
        robot(a, x + dx + 2, y + 22, vest)
        table(a, x + dx - 3, y + 38, 44, 12)
        monitor(a, x + dx + 10, y + 23, 17, 13)
    a.label(x + 15, y + 9, "FLEET", "accent")


def s_checks(a, x, y):
    a.rect(x, y + 41, RW, 3, "smoke")
    a.rect(x, y + 44, RW, 2, "outline")
    for i in range(0, RW, 10):
        a.box(x + i + 2, y + 43, 5, 5, "slate_lit")
    for i in range(3):
        gx = x + 24 + i * 40
        a.box(gx, y + 10, 24, 31, "slate")
        a.rect(gx + 4, y + 24, 16, 17, "night")
        a.rect(gx + 2, y + 12, 20, 9, "night")
        tick(a, gx + 9, y + 13)
        a.glow(gx + 12, y + 16, 9, "good", 0.25)
    folder(a, x + 4, y + 31, 15, 10, "teal")
    folder(a, x + 49, y + 31, 13, 10, "teal")
    folder(a, x + 90, y + 31, 13, 10, "teal")
    folder(a, x + 130, y + 31, 15, 10, "good")


def s_next(a, x, y):
    table(a, x + 10, y + 39, 128, 11)
    red_box(a, x + 48, y + 6, 52)
    folder(a, x + 16, y + 29, 19, 10, "teal")
    folder(a, x + 18, y + 20, 19, 9, "stamp")
    a.paste("content/portraits/finance_2.png", x + 105, y + 7)
    table(a, x + 102, y + 39, 36, 11)


def s_paul(a, x, y):
    window(a, x + 8, y + 5, 34, 26)
    dome(a, x + 25, y + 27, 7)
    a.rect(x + 9, y + 28, 32, 2, "stone_shade")
    flag(a, x + 127, y + 6, 36)
    table(a, x + 14, y + 40, 126, 10)
    a.box(x + 44, y + 9, 62, 31, "paper")
    a.label(x + 75, y + 13, "TO MAIN", "ink", centre=True)
    for i in range(3):
        a.rect(x + 50, y + 20 + i * 2, 48 - i * 6, 1, "paper_shade")
    a.rect(x + 54, y + 36, 26, 1, "ink_aside")
    signature(a, x + 56, y + 31)
    pen(a, x + 80, y + 33)
    stamp_tool(a, x + 108, y + 25)
    lamp(a, x + 22, y + 29)


def s_closed(a, x, y):
    for i in range(2):
        cx = x + 8 + i * 28
        a.box(cx, y + 6, 26, 44, "slate")
        for r in range(4):
            a.box(cx + 2, y + 8 + r * 10, 22, 9, "slate_lit")
            a.rect(cx + 10, y + 12 + r * 10, 6, 1, "gold")
    a.box(x + 32, y + 26, 34, 12, "slate_lit")
    for i in range(4):
        a.rect(x + 35 + i * 6, y + 21 + i % 2, 5, 5, "folder")
    a.box(x + 72, y + 12, 68, 30, "folder")
    a.box(x + 72, y + 8, 26, 5, "folder")
    a.rect(x + 73, y + 12, 24, 2, "folder")
    a.rect(x + 73, y + 39, 66, 2, "folder_shade")
    a.label(x + 78, y + 16, "AN IDEA", "ink")
    stamped(a, x + 82, y + 25, 48, "CLOSED")


def s_release(a, x, y):
    a.box(x + 5, y + 6, 40, 30, "paper")
    a.rect(x + 6, y + 7, 38, 9, "stamp")
    a.label(x + 26, y + 9, "WEEKLY", "parchment", centre=True)
    a.label(x + 26, y + 22, "TUE", "ink", centre=True)
    for i, name in enumerate(["WINDOWS", "LINUX"]):
        cx = x + 49 + i * 49
        a.box(cx, y + 20, 48, 30, "sandstone")
        a.rect(cx + 1, y + 26, 46, 1, "manila_dark")
        a.rect(cx + 1, y + 43, 46, 1, "manila_dark")
        a.box(cx + 1, y + 29, 46, 11, "paper")
        a.label(cx + 25, y + 32, name, "ink", centre=True)
    folder(a, x + 86, y + 10, 18, 10, "stamp")


def s_players(a, x, y):
    a.box(x + 46, y + 5, 56, 40, "outline")
    a.paste("content/events/default.png", x + 50, y + 9)
    a.rect(x + 70, y + 45, 8, 4, "outline")
    a.rect(x + 62, y + 48, 24, 2, "outline")
    a.paste("content/portraits/labour_2.png", x + 6, y + 18)
    a.paste("content/portraits/justice_3.png", x + 108, y + 18)
    for bx, t in ((14, "HM..."), (110, "OH NO!")):
        a.box(x + bx, y + 4, 34 if t == "OH NO!" else 28, 11, "parchment")
        a.rect(x + bx + 8, y + 14, 4, 2, "parchment")
        a.label(x + bx + (17 if t == "OH NO!" else 14), y + 7, t, "ink", centre=True)


ROUTE = [
    ("AN IDEA", s_idea, "Written up as a public GitHub issue", "wall"),
    ("THE QUEUE", s_queue, "The highest priority goes first", "wall"),
    ("A BUILD", s_build, "One AI agent builds one idea", "menu_well"),
    ("THE CHECKS", s_checks, "Every check must pass to go on", "wall"),
    ("NEXT", s_next, "Finished work collects in “next”", "wall"),
    ("PAUL DECIDES", s_paul, "Only Paul merges “next” into “main”", "wall"),
    ("ISSUE CLOSED", s_closed, "It closes here, before the release", "wall"),
    ("THE RELEASE", s_release, "New work ships every Tuesday", "wall"),
    ("PLAYERS", s_players, "What they tell us starts new ideas", "menu_well"),
]


def route():
    top, row_h = 76, 94
    a = Art(top + row_h * 3 + 6)
    dusk(a, top + 6)
    skyline(a, top + 6, 11, 10, 30, "menu_edge", lit=False)
    skyline(a, top + 6, 23, 14, 36, "city")
    a.rect(0, top + 6, W, a.h, "plaza")
    a.glow(240, 50, 44, "sun_haze", 0.35)
    dome(a, 240, top - 8, 36)
    for fx in (120, 341):
        flag(a, fx, top - 46, 40)
    # Cornice and outer walls.
    a.rect(70, top - 8, 340, 3, "stone_lit")
    a.rect(40, top - 5, 400, 2, "stone_shade")
    a.rect(4, top - 3, W - 8, 4, "stone_lit")
    a.rect(6, top, W - 12, row_h * 3 + 2, "stone_deep")
    a.rect(6, top + 1, W - 12, 1, "stone_shade")
    for r in range(3):
        y = top + 3 + r * row_h
        for i in range(3):
            n = r * 3 + i
            title, scene, text, wall = ROUTE[n]
            x = 12 + i * 154
            room(a, x, y + 12, RW, RH, wall)
            scene(a, x, y + 12)
            a.d.rectangle((x - 1, y + 11, x + RW, y + 12 + RH), outline=C["outline"])
            plate(a, x, y, RW, n + 1, title)
            a.rect(x, y + 71, RW, 11, "outline")
            a.caption(x + RW // 2, y + 72, text)
            if i:
                arrow(a, x - 3, y + 38)
        if r < 2:  # the tube that carries folders down to the next floor
            ty = y + 84
            a.rect(18, ty, 448, 7, "outline")
            a.rect(18, ty + 1, 448, 5, "brass")
            a.rect(18, ty + 2, 448, 1, "gold")
            for bx in range(40, 460, 42):
                a.rect(bx, ty, 3, 7, "wood_dark")
            for ax in range(68, 450, 84):
                for k in range(4):
                    a.rect(ax + k, ty + 3 - min(k, 2), 1, 1 + 2 * min(k, 2), "outline")
            for tx, y0, y1 in ((462, y + 71, ty + 7), (14, ty, ty + 12)):
                a.rect(tx - 2, y0, 8, y1 - y0, "outline")
                a.rect(tx - 1, y0, 6, y1 - y0 - 1, "brass")
                a.rect(tx, y0, 1, y1 - y0 - 1, "gold")
    a.rect(0, a.h - 9, W, 9, "plaza")
    a.rect(2, a.h - 11, W - 4, 3, "stone_shade")
    a.frame()
    a.save("route")


# ---- the smaller pictures ---------------------------------------------------


def strip(name, panels, scene_h=58, wall="wall", arrows=True, lines=2):
    """A row of framed panels: nameplate, scene, caption."""
    n = len(panels)
    gap = 6
    pw = (W - 16 - gap * (n - 1)) // n
    x0 = (W - pw * n - gap * (n - 1)) // 2
    a = Art(8 + 11 + scene_h + 4 + lines * 10 + 7, "menu_well")
    for i, (title, scene, text) in enumerate(panels):
        x = x0 + i * (pw + gap)
        room(a, x, 19, pw, scene_h, wall)
        scene(a, x, 19, pw)
        a.d.rectangle((x - 1, 18, x + pw, 19 + scene_h), outline=C["outline"])
        plate(a, x, 8, pw, i + 1 if arrows else 0, title)
        for j, line in enumerate(text.split("\n")):
            a.caption(x + pw // 2, 19 + scene_h + 4 + j * 10, line, size=33)
        if i and arrows:
            arrow(a, x - gap // 2, 19 + scene_h // 2)
    a.frame()
    a.save(name)


def life():
    def card(status, c, extra):
        def draw(a, x, y, w):
            if status == "IN TEST":  # out of the folder, into the red box
                table(a, x + 10, y + 42, w - 20, 8)
                extra(a, x, y, w)
                return
            a.box(x + 12, y + 14, w - 24, 34, "folder")
            a.box(x + 12, y + 10, 30, 5, "folder")
            a.rect(x + 13, y + 14, 28, 2, "folder")
            a.rect(x + 13, y + 45, w - 26, 2, "folder_shade")
            extra(a, x, y, w)
        return status, draw, c

    def todo(a, x, y, w):
        paper(a, x + 26, y + 19, w - 52, 22, 5)

    def progress(a, x, y, w):
        paper(a, x + 18, y + 19, 26, 22, 5)
        robot(a, x + w - 37, y + 28)

    def review(a, x, y, w):
        for i in range(3):
            a.box(x + 20, y + 18 + i * 9, 8, 8, "paper")
            if i < 2:
                tick(a, x + 21, y + 18 + i * 9, "ink_good")
            a.rect(x + 32, y + 21 + i * 9, w - 54, 2, "folder_shade")

    def in_test(a, x, y, w):
        red_box(a, x + w // 2 - 23, y + 9)

    def closed(a, x, y, w):
        stamped(a, x + w // 2 - 24, y + 24, 48, "CLOSED")

    strip("issue-life", [
        card("TO DO", "Waiting in\nthe queue", todo),
        card("IN PROGRESS", "An agent has\nclaimed it", progress),
        card("IN REVIEW", "Built, and being\nchecked", review),
        card("IN TEST", "Merged into\n“next”", in_test),
        card("CLOSED", "Reached “main”", closed),
    ])


def checks():
    def tests(a, x, y, w):
        a.box(x + 12, y + 7, w - 24, 38, "paper")
        a.box(x + w // 2 - 10, y + 4, 20, 6, "brass")
        for i in range(4):
            tick(a, x + 18, y + 12 + i * 8, "ink_good")
            a.rect(x + 29, y + 15 + i * 8, w - 50 - (i % 2) * 12, 2, "paper_shade")

    def writing(a, x, y, w):
        paper(a, x + 10, y + 7, 44, 40, 11)
        a.rect(x + 13, y + 22, 30, 3, "firework_pink")
        cx, cy = x + 58, y + 24
        a.d.line((cx + 6, cy + 6, cx + 17, cy + 17), fill=C["wood"], width=4)
        a.d.ellipse((cx - 11, cy - 11, cx + 11, cy + 11), fill=C["glass_shine"], outline=C["outline"])
        a.d.ellipse((cx - 10, cy - 10, cx + 10, cy + 10), outline=C["gold"])
        a.label(cx + 1, cy - 2, "WHY", "ink", centre=True)
        a.paste("content/portraits/interior_2.png", x + w - 34, y + 17)

    def balance(a, x, y, w):
        for i in range(3):
            robot(a, x + 6 + i * 13, y + 31, ["leather", "teal_dark", "ink_echo"][i])
        scales(a, x + w - 45, y + 10)
        table(a, x + w - 56, y + 37, 48, 13)
        for i, (dx, dy, c) in enumerate([(9, 21, "gold"), (22, 21, "stamp"), (35, 21, "gold")]):
            a.box(x + dx, y + dy, 6, 8, "parchment")
            a.rect(x + dx + 2, y + dy + 3, 2, 2, c)

    def screens(a, x, y, w):
        for dx, dy, sw, sh in [(6, 8, 54, 36), (63, 20, 40, 24)]:
            a.box(x + dx, y + dy, sw, sh, "outline")
            a.rect(x + dx + 2, y + dy + 2, sw - 4, sh - 4, "plum")
            a.rect(x + dx + 4, y + dy + 4, sw - 8, 3, "gold")
            a.rect(x + dx + 4, y + dy + 9, sw // 2 - 5, sh - 13, "parchment")
            a.rect(x + dx + sw // 2 + 2, y + dy + 9, sw // 2 - 6, (sh - 13) // 2, "teal")
            a.rect(x + dx + sw // 2 - 4, y + dy + sh, 8, 3, "outline")
            a.rect(x + dx + sw // 2 - 8, y + dy + sh + 3, 16, 2, "outline")
        a.rect(x + 63, y + 12, 40, 4, "gold")
        for i in range(0, 40, 4):
            a.rect(x + 63 + i, y + 12, 1, 2 + (i % 8 == 0), "ink")

    strip("checks", [
        ("CODE", tests, "Tidy code, and every\ntest passes"),
        ("WRITING", writing, "Each choice has reasons\nand someone against it"),
        ("BALANCE", balance, "Robot players try\n3,000 games"),
        ("SCREENS", screens, "Everything fits, even\nin the largest text"),
    ], arrows=False)


def outside():
    def post(a, x, y, w):
        a.box(x + 18, y + 5, w - 36, 45, "tile_dark")
        a.rect(x + 21, y + 8, w - 42, 39, "tile")
        a.box(x + 25, y + 24, w - 50, 8, "brass")
        a.rect(x + 28, y + 27, w - 56, 2, "outline")
        a.box(x + 27, y + 10, w - 54, 11, "paper")
        a.label(x + w // 2 + 1, y + 13, "IDEAS", "ink", centre=True)
        letter(a, x + w // 2 - 6, y + 29)

    def accept(a, x, y, w):
        table(a, x + 6, y + 40, w - 12, 10)
        a.box(x + 10, y + 12, w - 20, 28, "paper")
        for i in range(3):
            a.rect(x + 15, y + 16 + i * 3, w - 34 - i * 8, 1, "paper_shade")
        stamped(a, x + 13, y + 26, w - 26, "ACCEPTED", "ink_good")
        stamp_tool(a, x + w - 28, y + 5)

    def ours(a, x, y, w):
        paper(a, x + 7, y + 14, 20, 22, 5)
        a.rect(x + 30, y + 24, 4, 2, "gold")
        for i in range(3):
            a.rect(x + 34 + i, y + 22 + i, 1, 6 - 2 * i, "gold")
        a.box(x + 40, y + 10, w - 47, 30, "folder")
        a.box(x + 40, y + 6, 18, 5, "folder")
        a.rect(x + 41, y + 10, 16, 2, "folder")
        a.label(x + 40 + (w - 47) // 2 + 1, y + 16, "THANKS", "ink", centre=True)
        a.label(x + 40 + (w - 47) // 2 + 1, y + 26, "TO YOU", "ink", centre=True)

    def same(a, x, y, w):
        a.rect(x, y, w, 50, "plum")
        for i in range(12):
            a.rect(x + h2(i, 5) % w, y + h2(i, 6) % 22, 1, 1, "star")
        dome(a, x + w // 2, y + 32, 17)
        a.rect(x + 14, y + 32, w - 28, 2, "stone_lit")
        a.rect(x + 16, y + 34, w - 32, 16, "stone_deep")
        for i in range(x + 18, x + w - 18, 8):
            a.rect(i, y + 34, 4, 16, "stone")
        a.rect(x, y + 50, w, 8, "plaza")
        a.rect(x + w // 2 - 4, y + 38, 8, 12, "door_glow")

    def credit(a, x, y, w):
        a.box(x + 10, y + 10, w - 20, 36, "paper")
        a.label(x + w // 2 + 1, y + 15, "YOUR ISSUE", "ink", centre=True)
        stamped(a, x + w // 2 - 24, y + 28, 48, "CLOSED")

    strip("outside-ideas", [
        ("YOU WRITE", post, "Anyone can open\nan issue"),
        ("PAUL AGREES", accept, "Nothing is built\nuntil he does"),
        ("OUR VERSION", ours, "We write our own\nand credit you"),
        ("SAME ROUTE", same, "Built and checked\nlike the rest"),
        ("CREDITED", credit, "We tell you, and\nclose yours"),
    ])


def tracks():
    a = Art(190)
    dusk(a, 62)
    skyline(a, 62, 41, 6, 18, "menu_edge", lit=False)
    skyline(a, 62, 57, 6, 22, "city")
    a.rect(0, 62, W, a.h - 62, "plaza")
    for i in range(140):
        a.rect(h2(i, 71) % W, 64 + h2(i, 72) % 120, 2, 1, mix(C["plaza"], C["leaf_summer"], 0.35))

    def rail(x0, x1, y):
        for x in range(x0, x1, 6):
            a.rect(x, y - 1, 3, 8, "wood_dark")
        a.rect(x0, y, x1 - x0, 1, "stone_cool")
        a.rect(x0, y + 5, x1 - x0, 1, "stone_cool")

    def points(x, y0, y1):
        """A diagonal join from one line down to another."""
        for i in range(0, y1 - y0 + 1):
            if i % 5 == 0:
                a.rect(x + i - 1, y0 + i + 1, 9, 2, "wood_dark")
            a.rect(x + i, y0 + i, 2, 1, "stone_cool")
            a.rect(x + i + 6, y0 + i, 2, 1, "stone_cool")

    def wagon(x, y, c):
        a.box(x, y - 6, 20, 8, c)
        a.box(x + 4, y - 13, 12, 8, "folder")
        a.rect(x + 5, y - 12, 4, 2, c)
        for wx in (3, 13):
            a.box(x + wx, y + 1, 5, 5, "stone_cool")
        a.rect(x + 20, y, 3, 1, "stone_cool")

    def engine(x, y, c="teal"):
        a.glow(x + 34, y - 4, 13, "lamp_halo", 0.45)
        a.box(x, y - 15, 13, 17, c)
        a.rect(x + 3, y - 12, 7, 6, "window_lit")
        a.rect(x - 1, y - 17, 15, 2, "gold")
        a.box(x + 12, y - 9, 18, 11, c)
        a.rect(x + 13, y - 6, 16, 1, "gold")
        a.box(x + 22, y - 15, 5, 7, "outline")
        a.rect(x + 30, y - 6, 2, 4, "lamp_light")
        for wx in (2, 11, 21):
            a.box(x + wx, y, 7, 7, "stone_cool")
        for i, (dx, dy, r) in enumerate([(22, 21, 3), (17, 26, 4), (10, 32, 5)]):
            a.d.ellipse((x + dx, y - dy, x + dx + r * 2, y - dy + r), fill=C["stone_shade"])

    def sign(x, y, text, c="gold", w=None):
        w = w or round(a.d.textlength(text, font=PIXEL)) + 9
        a.rect(x + w // 2 - 1, y + 10, 2, 6, "wood")
        a.box(x, y, w, 11, "menu_well", "brass")
        a.label(x + w // 2 + 1, y + 3, text, c, centre=True)

    build, nxt, main = 76, 112, 158
    # Builds join next, next joins main at the signal box.
    rail(3, 60, build)
    points(60, build, nxt)
    rail(3, 372, nxt)
    points(300, nxt, main)
    rail(3, W - 3, main)
    wagon(12, build - 1, "stamp")
    wagon(36, build - 1, "icon_blue")
    sign(7, 45, "BUILDS")
    for i, c in enumerate(["leather", "leaf_summer", "icon_blue", "stamp"]):
        wagon(118 + i * 23, nxt - 1, c)
    engine(210, nxt - 1)
    sign(150, 76, "NEXT")
    # Paul's signal box, at the only join into main.
    bx, by = 305, 66
    a.box(bx, by, 48, 34, "stone")
    a.rect(bx - 3, by - 3, 54, 4, "tile")
    a.rect(bx + 2, by - 6, 44, 3, "tile_lit")
    a.rect(bx + 4, by + 5, 40, 12, "window_lit")
    for i in range(1, 4):
        a.rect(bx + 4 + i * 10, by + 5, 1, 12, "stone_shade")
    a.label(bx + 25, by + 22, "PAUL", "ink", centre=True)
    a.rect(290, 86, 2, 25, "stone_shade")
    a.box(286, 78, 10, 17, "outline")
    a.rect(289, 81, 4, 4, "tile_dark")
    a.glow(291, 90, 9, "good", 0.4)
    a.rect(289, 88, 4, 4, "good")
    # Main and the Tuesday station.
    sign(12, 131, "MAIN")
    for i, c in enumerate(["leaf_summer", "icon_blue"]):
        wagon(340 + i * 23 - 24, main - 1, c)
    engine(363, main - 1, "leather")
    sx = 408
    a.box(sx, 116, 62, 38, "tile")
    a.rect(sx - 4, 113, 70, 4, "stone_lit")
    a.rect(sx + 6, 107, 50, 6, "tile_dark")
    a.box(sx + 4, 120, 54, 11, "paper")
    a.label(sx + 32, 123, "RELEASE", "ink", centre=True)
    for i in range(3):
        a.rect(sx + 7 + i * 19, 137, 10, 12, "window_lit")
    a.rect(sx - 6, 153, 71, 4, "stone_shade")
    a.caption(130, 65, "Each build joins by itself, once checked", size=33)
    a.caption(150, 124, "Work collects here until Paul is happy with it", size=33)
    a.caption(150, 171, "Issues close when the batch gets here", size=33)
    a.caption(410, 171, "Every Tuesday", size=33)
    a.caption(410, 64, "Only Paul can", size=33)
    a.caption(410, 74, "let work across", size=33)
    a.rect(371, nxt - 5, 4, 13, "outline")  # the buffers where next ends
    a.rect(372, nxt - 4, 2, 11, "stamp")
    a.crop_top(26)
    a.frame()
    a.save("two-branches")


PICTURES = {"route": route, "issue-life": life, "checks": checks, "two-branches": tracks, "outside-ideas": outside}

if __name__ == "__main__":
    for name in sys.argv[1:] or PICTURES:
        PICTURES[name]()
