#!/usr/bin/env python3
"""Generate the placeholder pixel-art dilemma pictures (#72).

Writes 48x32 RGBA PNGs to content/events/: one per common dilemma tag
(<tag>.png) and default.png for dilemmas whose tags have no art. Standard
library only. These are stand-ins until commissioned art replaces them: a
hand-drawn PNG with the same name simply overwrites the generated one (then
delete its entry in SCENES so a re-run doesn't clobber it).

    python3 scripts/gen-placeholder-events.py
"""

import struct
import zlib
from pathlib import Path

W, H = 48, 32
OUT = Path(__file__).resolve().parent.parent / "content" / "events"

# Key colours follow style.rs (outline, gold, ember, night, plum, parchment).
P = {
    "outline": (28, 22, 34),
    "gold": (247, 196, 106),
    "ember": (242, 154, 85),
    "night": (20, 15, 38),
    "plum": (46, 27, 74),
    "parchment": (242, 230, 208),
    "sky": (120, 160, 206),
    "sky_hi": (168, 198, 228),
    "dusk": (196, 132, 150),
    "cloud": (226, 230, 238),
    "storm": (92, 100, 120),
    "stone": (196, 188, 172),
    "stone_dk": (140, 132, 120),
    "roof": (156, 74, 64),
    "grass": (92, 150, 82),
    "grass_dk": (58, 108, 64),
    "field": (214, 184, 96),
    "soil": (120, 84, 56),
    "water": (64, 112, 176),
    "water_hi": (140, 180, 222),
    "steel": (110, 118, 132),
    "steel_hi": (170, 176, 186),
    "white": (236, 234, 226),
    "ink": (40, 36, 48),
    "red": (196, 70, 64),
    "blue": (70, 110, 190),
    "green": (82, 168, 120),
    "skin": (222, 180, 140),
    "skin_dk": (150, 104, 74),
    "wood": (150, 104, 62),
    "smoke": (150, 148, 150),
    "leaf": (70, 140, 70),
}


class Canvas:
    def __init__(self, fill):
        self.px = [[P[fill]] * W for _ in range(H)]

    def set(self, x, y, c):
        if 0 <= x < W and 0 <= y < H:
            self.px[y][x] = P[c]

    def rect(self, x0, y0, x1, y1, c):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                self.set(x, y, c)

    def box(self, x0, y0, x1, y1, c, edge="outline"):
        self.rect(x0, y0, x1, y1, edge)
        self.rect(x0 + 1, y0 + 1, x1 - 1, y1 - 1, c)

    def ellipse(self, cx, cy, rx, ry, c):
        for y in range(cy - ry, cy + ry + 1):
            for x in range(cx - rx, cx + rx + 1):
                if ((x - cx) / (rx + 0.5)) ** 2 + ((y - cy) / (ry + 0.5)) ** 2 <= 1:
                    self.set(x, y, c)

    def line(self, x0, y0, x1, y1, c):
        n = max(abs(x1 - x0), abs(y1 - y0), 1)
        for i in range(n + 1):
            self.set(round(x0 + (x1 - x0) * i / n), round(y0 + (y1 - y0) * i / n), c)

    def sky(self, top="sky", low="sky_hi", horizon=20):
        for y in range(horizon):
            self.rect(0, y, W - 1, y, top if y < horizon // 2 else low)

    def frame(self):
        self.rect(0, 0, W - 1, 0, "outline")
        self.rect(0, H - 1, W - 1, H - 1, "outline")
        self.rect(0, 0, 0, H - 1, "outline")
        self.rect(W - 1, 0, W - 1, H - 1, "outline")

    def png(self):
        raw = b"".join(
            b"\x00" + b"".join(bytes(c) + b"\xff" for c in row) for row in self.px
        )

        def chunk(tag, data):
            body = tag + data
            return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

        ihdr = struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0)
        return (
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", zlib.compress(raw, 9))
            + chunk(b"IEND", b"")
        )


def ground(cv, y=24, c="grass", dk="grass_dk"):
    cv.rect(0, y, W - 1, H - 1, c)
    cv.rect(0, y, W - 1, y, dk)


def person(cv, x, y, shirt, skin="skin"):
    """A 3-wide, 7-tall figure whose feet stand on row y."""
    cv.rect(x, y - 6, x + 2, y - 5, skin)
    cv.rect(x, y - 4, x + 2, y - 2, shirt)
    cv.set(x, y - 1, "ink")
    cv.set(x + 2, y - 1, "ink")
    cv.set(x, y, "ink")
    cv.set(x + 2, y, "ink")


def default():  # the Assembly: a domed parliament at dusk
    cv = Canvas("plum")
    cv.sky("plum", "dusk", 22)
    ground(cv, 26, "stone_dk", "outline")
    cv.box(8, 14, 39, 26, "stone")
    for x in range(11, 38, 4):
        cv.rect(x, 17, x + 1, 25, "stone_dk")
    cv.rect(7, 12, 40, 13, "outline")
    cv.ellipse(24, 11, 7, 5, "gold")
    cv.rect(17, 12, 31, 13, "outline")
    cv.rect(24, 3, 24, 6, "outline")
    cv.rect(25, 3, 27, 4, "red")
    cv.frame()
    return cv


def economy():  # a market chart, the last bar falling
    cv = Canvas("night")
    cv.rect(4, 27, 43, 27, "steel_hi")
    for i, h in enumerate([8, 12, 10, 16, 19, 6]):
        x = 6 + i * 6
        cv.box(x, 27 - h, x + 4, 27, "gold" if i < 5 else "red")
    cv.line(7, 18, 19, 13, "green")
    cv.line(19, 13, 31, 6, "green")
    cv.line(31, 6, 37, 20, "red")
    cv.ellipse(42, 7, 3, 3, "gold")
    cv.set(42, 7, "ember")
    cv.frame()
    return cv


def labour():  # a strike at the docks: idle crane, pickets
    cv = Canvas("sky")
    cv.sky()
    cv.rect(0, 24, W - 1, H - 1, "water")
    cv.rect(0, 22, 30, 24, "stone_dk")
    cv.rect(34, 4, 35, 21, "steel")
    cv.rect(24, 4, 45, 5, "steel")
    cv.line(26, 6, 26, 14, "ink")
    cv.rect(25, 14, 27, 15, "ember")
    for i, shirt in enumerate(["red", "blue", "red"]):
        x = 4 + i * 7
        person(cv, x, 21, shirt)
        cv.rect(x + 1, 10, x + 1, 15, "wood")
        cv.box(x - 1, 9, x + 3, 12, "white")
    cv.set(41, 27, "water_hi")
    cv.set(9, 28, "water_hi")
    cv.frame()
    return cv


def disaster():  # a flood: rain over drowned houses
    cv = Canvas("storm")
    cv.ellipse(12, 5, 9, 3, "smoke")
    cv.ellipse(34, 6, 11, 3, "smoke")
    for x in range(3, W, 5):
        for y in range(10, 20, 4):
            cv.set(x + (y // 4) % 2, y, "water_hi")
    for x0, w in [(6, 10), (22, 8), (35, 9)]:
        cv.box(x0, 17, x0 + w, 26, "stone")
        cv.line(x0 - 1, 17, x0 + w // 2, 12, "roof")
        cv.line(x0 + w // 2, 12, x0 + w + 1, 17, "roof")
        cv.rect(x0 + 2, 19, x0 + 3, 20, "gold")
    cv.rect(0, 23, W - 1, H - 1, "water")
    for x in range(1, W, 6):
        cv.rect(x, 23, x + 2, 23, "water_hi")
    cv.frame()
    return cv


def foreign():  # diplomacy: two flags across a summit table
    cv = Canvas("parchment")
    cv.rect(0, 0, W - 1, 18, "plum")
    cv.rect(10, 2, 10, 17, "outline")
    cv.rect(11, 3, 20, 5, "red")
    cv.rect(11, 6, 20, 8, "white")
    cv.rect(37, 2, 37, 17, "outline")
    cv.rect(27, 3, 36, 8, "blue")
    cv.rect(30, 5, 33, 6, "gold")
    cv.box(4, 22, 43, 25, "wood")
    person(cv, 8, 21, "ink")
    person(cv, 37, 21, "ink", "skin_dk")
    cv.rect(23, 20, 24, 21, "white")
    cv.frame()
    return cv


def migration():  # a border crossing: barrier and a queue
    cv = Canvas("sky")
    cv.sky()
    ground(cv, 24, "stone_dk", "outline")
    cv.box(30, 10, 41, 24, "stone")
    cv.rect(33, 13, 38, 16, "water_hi")
    cv.rect(4, 17, 28, 18, "red")
    for x in range(4, 28, 6):
        cv.rect(x, 17, x + 2, 18, "white")
    cv.rect(28, 15, 29, 24, "steel")
    for i, (shirt, skin) in enumerate(
        [("green", "skin"), ("ember", "skin_dk"), ("blue", "skin"), ("gold", "skin_dk")]
    ):
        person(cv, 3 + i * 6, 29, shirt, skin)
    cv.frame()
    return cv


def scandal():  # leaked papers under a photographer's flash
    cv = Canvas("night")
    for x0, y0 in [(6, 8), (12, 12), (19, 10)]:
        cv.box(x0, y0, x0 + 12, y0 + 15, "parchment")
        for y in range(y0 + 3, y0 + 13, 3):
            cv.rect(x0 + 2, y, x0 + 9, y, "ink")
    cv.rect(21, 15, 29, 16, "red")
    cv.box(34, 18, 44, 26, "steel")
    cv.ellipse(39, 22, 2, 2, "ink")
    cv.rect(36, 16, 38, 17, "steel")
    for dx, dy in [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1)]:
        cv.line(41 + dx * 2, 9 + dy * 2, 41 + dx * 4, 9 + dy * 4, "gold")
    cv.set(41, 9, "white")
    cv.frame()
    return cv


def press():  # the morning papers and a microphone
    cv = Canvas("plum")
    cv.box(4, 6, 28, 28, "parchment")
    cv.rect(6, 8, 26, 10, "ink")
    cv.box(6, 13, 14, 20, "stone")
    for y in range(13, 27, 2):
        cv.rect(16, y, 26, y, "stone_dk")
    for y in range(22, 27, 2):
        cv.rect(6, y, 14, y, "stone_dk")
    cv.ellipse(37, 10, 4, 5, "steel")
    for y in range(7, 14, 2):
        cv.rect(34, y, 40, y, "steel_hi")
    cv.rect(37, 16, 37, 26, "steel")
    cv.rect(33, 27, 41, 28, "ink")
    cv.frame()
    return cv


def security():  # police lights at night
    cv = Canvas("night")
    cv.rect(0, 22, W - 1, H - 1, "ink")
    for x in range(2, W, 9):
        cv.box(x, 8, x + 6, 22, "plum")
        cv.rect(x + 2, 11, x + 3, 12, "gold")
    cv.box(12, 18, 35, 26, "white")
    cv.rect(17, 15, 30, 18, "white")
    cv.rect(18, 13, 22, 14, "blue")
    cv.rect(25, 13, 29, 14, "red")
    cv.rect(13, 21, 34, 22, "blue")
    cv.ellipse(17, 27, 2, 2, "outline")
    cv.ellipse(30, 27, 2, 2, "outline")
    cv.line(14, 12, 6, 4, "blue")
    cv.line(33, 12, 41, 4, "red")
    cv.frame()
    return cv


def health():  # a hospital ward: bed and heart monitor
    cv = Canvas("water_hi")
    cv.rect(0, 25, W - 1, H - 1, "stone")
    cv.box(4, 4, 22, 16, "ink")
    pts = [(5, 11), (9, 11), (11, 7), (13, 14), (15, 11), (21, 11)]
    for a, b in zip(pts, pts[1:]):
        cv.line(*a, *b, "green")
    cv.box(18, 18, 44, 24, "white")
    cv.box(18, 14, 22, 24, "steel_hi")
    cv.ellipse(25, 17, 2, 2, "skin")
    cv.rect(28, 17, 43, 18, "blue")
    cv.rect(20, 25, 20, 28, "steel")
    cv.rect(42, 25, 42, 28, "steel")
    cv.box(31, 4, 41, 12, "white")
    cv.rect(35, 6, 37, 10, "green")
    cv.rect(33, 7, 39, 9, "green")
    cv.frame()
    return cv


def rights():  # a march with placards
    cv = Canvas("sky")
    cv.sky()
    ground(cv, 25, "stone_dk", "outline")
    marchers = [("red", "skin"), ("green", "skin_dk"), ("gold", "skin"),
                ("blue", "skin_dk"), ("ember", "skin"), ("plum", "skin_dk")]
    for i, (shirt, skin) in enumerate(marchers):
        x = 3 + i * 7
        person(cv, x, 28, shirt, skin)
        if i % 2 == 0:
            cv.rect(x + 1, 12, x + 1, 21, "wood")
            cv.box(x - 2, 7, x + 4, 12, "parchment")
            cv.rect(x, 9, x + 2, 10, shirt)
    cv.frame()
    return cv


def justice():  # the scales and a gavel
    cv = Canvas("plum")
    cv.rect(0, 26, W - 1, H - 1, "wood")
    cv.rect(23, 6, 24, 25, "gold")
    cv.rect(18, 24, 29, 25, "gold")
    cv.rect(10, 7, 37, 8, "gold")
    cv.line(10, 9, 7, 15, "gold")
    cv.line(10, 9, 13, 15, "gold")
    cv.rect(6, 16, 14, 17, "gold")
    cv.line(37, 9, 34, 17, "gold")
    cv.line(37, 9, 40, 17, "gold")
    cv.rect(33, 18, 41, 19, "gold")
    cv.ellipse(24, 4, 2, 2, "gold")
    cv.box(36, 23, 45, 26, "wood")
    cv.rect(40, 27, 41, 30, "soil")
    cv.frame()
    return cv


def environment():  # a forest beside a smoking chimney
    cv = Canvas("sky")
    cv.sky()
    ground(cv, 24)
    cv.box(30, 14, 44, 24, "stone_dk")
    cv.box(34, 4, 37, 14, "steel")
    cv.ellipse(31, 3, 4, 2, "smoke")
    cv.ellipse(25, 2, 3, 2, "smoke")
    for x in (5, 13, 21):
        cv.rect(x, 18, x + 1, 24, "wood")
        cv.ellipse(x, 14, 4, 5, "leaf")
        cv.set(x - 1, 12, "grass")
    cv.rect(31, 17, 33, 18, "gold")
    cv.rect(40, 17, 42, 18, "gold")
    cv.frame()
    return cv


def rural():  # fields, a barn and a tractor
    cv = Canvas("sky")
    cv.sky()
    ground(cv, 19, "field", "soil")
    for y in range(22, H, 3):
        cv.rect(0, y, W - 1, y, "soil")
    cv.box(30, 8, 43, 20, "roof")
    cv.line(29, 9, 36, 3, "outline")
    cv.line(36, 3, 44, 9, "outline")
    cv.rect(34, 13, 38, 20, "wood")
    cv.box(6, 20, 18, 26, "green")
    cv.box(12, 15, 18, 21, "green")
    cv.rect(13, 16, 16, 18, "water_hi")
    cv.ellipse(9, 27, 3, 3, "outline")
    cv.ellipse(17, 28, 2, 2, "outline")
    cv.frame()
    return cv


SCENES = {
    "default": default,
    "economy": economy,
    "labour": labour,
    "disaster": disaster,
    "foreign": foreign,
    "migration": migration,
    "scandal": scandal,
    "press": press,
    "security": security,
    "health": health,
    "rights": rights,
    "justice": justice,
    "environment": environment,
    "rural": rural,
}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, draw in SCENES.items():
        (OUT / f"{name}.png").write_bytes(draw().png())
    print(f"wrote {len(SCENES)} pictures to {OUT}")


if __name__ == "__main__":
    main()
