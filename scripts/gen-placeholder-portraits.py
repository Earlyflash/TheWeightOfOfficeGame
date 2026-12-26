#!/usr/bin/env python3
"""Generate the placeholder pixel-art minister portraits.

Writes 32x32 RGBA PNGs to content/portraits/<advisor id>.png, and
<advisor id>_<k>.png for each successor in line for that seat. Standard
library only. These are stand-ins until commissioned art replaces them:
a hand-drawn PNG with the same name simply overwrites the generated one
(and then delete its entry below so a re-run doesn't clobber it).

    python3 scripts/gen-placeholder-portraits.py
"""

import struct
import zlib
from pathlib import Path

SIZE = 32
OUT = Path(__file__).resolve().parent.parent / "content" / "portraits"

# One shared palette so the cast looks like a set.
P = {
    "outline": (28, 22, 34),
    "white": (236, 234, 226),
    "shirt_blue": (156, 186, 222),
    "eye": (30, 26, 40),
    "mouth": (150, 70, 70),
    "gold": (226, 186, 80),
    "silver": (170, 176, 186),
    "pearl": (240, 232, 214),
    "glass": (40, 40, 52),
    # skin tones (base, shadow)
    "skin1": ((240, 200, 170), (212, 164, 136)),
    "skin2": ((226, 178, 138), (194, 142, 106)),
    "skin3": ((186, 132, 96), (152, 102, 72)),
    "skin4": ((128, 84, 60), (100, 62, 44)),
    "skin5": ((246, 212, 186), (220, 176, 150)),
    # hair
    "black": (36, 32, 40),
    "brown": (98, 62, 40),
    "auburn": (170, 72, 40),
    "grey": (160, 160, 166),
    "dark_grey": (92, 92, 100),
    "sandy": (190, 150, 90),
    # clothes
    "navy": (44, 58, 96),
    "charcoal": (64, 66, 76),
    "olive": (92, 104, 60),
    "teal": (40, 124, 130),
    "red": (178, 56, 56),
    "maroon": (120, 40, 52),
    "tweed": (120, 100, 66),
    "tweed_dark": (92, 74, 48),
    "robe": (30, 30, 36),
    "denim": (70, 98, 140),
}


def shade(c, f):
    return tuple(max(0, min(255, int(v * f))) for v in c)


class Canvas:
    def __init__(self):
        self.px = [[None] * SIZE for _ in range(SIZE)]

    def set(self, x, y, c):
        if 0 <= x < SIZE and 0 <= y < SIZE:
            self.px[y][x] = c

    def get(self, x, y):
        if 0 <= x < SIZE and 0 <= y < SIZE:
            return self.px[y][x]
        return None

    def rect(self, x0, y0, x1, y1, c):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                self.set(x, y, c)

    def ellipse(self, cx, cy, rx, ry, c, y_max=None):
        for y in range(SIZE):
            for x in range(SIZE):
                if y_max is not None and y > y_max:
                    continue
                dx, dy = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
                if dx * dx + dy * dy <= 1.0:
                    self.set(x, y, c)

    def outline(self, c):
        edge = []
        for y in range(SIZE):
            for x in range(SIZE):
                if self.px[y][x] is None and any(
                    self.get(x + dx, y + dy) not in (None, c)
                    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))
                ):
                    edge.append((x, y))
        for x, y in edge:
            self.px[y][x] = c

    def png(self):
        raw = b""
        for row in self.px:
            raw += b"\x00" + b"".join(
                bytes((*c, 255)) if c else b"\x00\x00\x00\x00" for c in row
            )

        def chunk(tag, data):
            body = tag + data
            return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

        ihdr = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
        return (
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", zlib.compress(raw, 9))
            + chunk(b"IEND", b"")
        )


CX = 16.0  # horizontal centre of the face


def torso(cv, color):
    for y in range(23, SIZE):
        half = min(13, 6 + (y - 23) * 1.6)
        for x in range(int(CX - half), int(CX + half)):
            cv.set(x, y, color)
    # light from the left: a lighter edge, darker right side
    for y in range(24, SIZE):
        half = min(13, 6 + (y - 23) * 1.6)
        cv.set(int(CX - half), y, shade(color, 1.25))
        cv.set(int(CX + half) - 1, y, shade(color, 0.75))


def v_neck(cv, color, depth=6):
    for i in range(depth):
        for x in range(15 - i // 2, 17 + i // 2):
            cv.set(x, 23 + i, color)


def head(cv, skin, shadow):
    cv.rect(14, 19, 17, 23, shadow)  # neck
    cv.ellipse(CX, 13.5, 6.5, 7.5, skin)
    cv.set(9, 13, skin)
    cv.set(9, 14, shadow)  # ears
    cv.set(22, 13, skin)
    cv.set(22, 14, shadow)
    for y in range(8, 21):  # light from the left: shade the right edge of the face
        xs = [x for x in range(16, SIZE) if cv.get(x, y) == skin]
        if xs:
            cv.set(max(xs), y, shadow)
    cv.set(16, 15, shadow)  # nose
    cv.set(16, 16, shadow)


def face(cv, brow, mouth="neutral", eyes=(12, 19)):
    for ex in eyes:
        cv.set(ex, 13, P["eye"])
        cv.set(ex, 14, P["eye"])
        cv.set(ex - 1, 11, brow)
        cv.set(ex, 11, brow)
        cv.set(ex + 1, 11, brow)
    if mouth == "smile":
        cv.rect(14, 18, 17, 18, P["mouth"])
        cv.set(13, 17, P["mouth"])
        cv.set(18, 17, P["mouth"])
    elif mouth == "smirk":
        cv.rect(14, 18, 17, 18, P["mouth"])
        cv.set(18, 17, P["mouth"])
    elif mouth == "stern":
        cv.rect(13, 18, 18, 18, P["mouth"])
    else:
        cv.rect(14, 18, 17, 18, P["mouth"])


def glasses(cv, eyes=(12, 19)):
    g = P["glass"]
    for ex in eyes:
        for x in range(ex - 2, ex + 3):
            cv.set(x, 12, g)
            cv.set(x, 15, g)
        for y in range(12, 16):
            cv.set(ex - 2, y, g)
            cv.set(ex + 2, y, g)
    cv.rect(15, 13, 16, 13, g)


# --- the cabinet -----------------------------------------------------------


def finance():  # Ines Moravec: sharp dark bob, navy suit, pearls, glasses
    cv = Canvas()
    hair = P["black"]
    cv.ellipse(CX, 12, 8.5, 8, hair, y_max=20)
    torso(cv, P["navy"])
    v_neck(cv, P["white"], 5)
    skin, sh = P["skin1"]
    head(cv, skin, sh)
    cv.ellipse(CX, 8.5, 7.5, 4.2, hair, y_max=10)
    cv.rect(9, 9, 12, 10, hair)  # side-swept fringe
    face(cv, hair, "neutral")
    glasses(cv)
    for x in (13, 15, 17, 19):
        cv.set(x, 23, P["pearl"])
    cv.outline(P["outline"])
    return cv


def interior():  # Tomas Brand: grey crew cut, moustache, uniform with epaulettes
    cv = Canvas()
    torso(cv, P["olive"])
    cv.rect(13, 23, 18, 24, shade(P["olive"], 0.8))  # high collar
    cv.rect(4, 26, 8, 27, P["gold"])  # epaulettes
    cv.rect(23, 26, 27, 27, P["gold"])
    cv.set(11, 29, P["red"])
    cv.set(12, 29, P["gold"])  # ribbon bar
    skin, sh = P["skin2"]
    head(cv, skin, sh)
    cv.ellipse(CX, 8.5, 6.8, 3.6, P["grey"], y_max=9)
    cv.rect(10, 9, 21, 9, P["grey"])
    face(cv, P["dark_grey"], "stern")
    cv.rect(13, 17, 18, 17, P["dark_grey"])  # moustache
    cv.outline(P["outline"])
    return cv


def labour():  # Petra Halloran: curly auburn hair, red cardigan, union badge
    cv = Canvas()
    hair = P["auburn"]
    cv.ellipse(CX, 13, 10, 9.5, hair, y_max=22)
    for x, y in ((7, 10), (24, 12), (8, 18), (23, 19), (10, 5), (21, 5)):
        cv.set(x, y, shade(hair, 1.25))
    torso(cv, P["red"])
    v_neck(cv, P["denim"], 4)
    cv.set(21, 28, P["gold"])  # union badge
    cv.set(22, 28, P["gold"])
    skin, sh = P["skin5"]
    head(cv, skin, sh)
    cv.ellipse(CX, 8, 7, 3.5, hair, y_max=9)
    cv.set(12, 10, hair)
    cv.set(19, 10, hair)
    face(cv, shade(hair, 0.7), "smile")
    cv.set(11, 16, shade(sh, 1.05))  # freckles
    cv.set(20, 16, shade(sh, 1.05))
    cv.outline(P["outline"])
    return cv


def foreign():  # Mira Castell: black hair in a bun, teal blazer, silk scarf
    cv = Canvas()
    hair = P["black"]
    cv.ellipse(CX, 3.5, 3, 2.6, hair)  # bun
    torso(cv, P["teal"])
    cv.rect(13, 23, 19, 25, P["gold"])  # scarf
    cv.set(14, 26, P["gold"])
    cv.set(18, 26, P["maroon"])
    cv.set(16, 24, P["maroon"])
    skin, sh = P["skin3"]
    head(cv, skin, sh)
    cv.ellipse(CX, 9, 7, 3.8, hair, y_max=10)
    cv.rect(9, 10, 9, 13, hair)
    cv.rect(22, 10, 22, 13, hair)
    face(cv, hair, "smirk")
    cv.set(9, 15, P["gold"])  # earrings
    cv.set(22, 15, P["gold"])
    cv.outline(P["outline"])
    return cv


def health():  # Dr Oskar Lind: balding, round glasses, white coat, stethoscope
    cv = Canvas()
    torso(cv, P["white"])
    v_neck(cv, P["shirt_blue"], 7)
    cv.rect(16, 25, 16, 30, P["navy"])  # tie
    for x, y in ((12, 24), (11, 25), (11, 26), (11, 27), (12, 28), (20, 24), (21, 25), (21, 26)):
        cv.set(x, y, P["silver"])  # stethoscope
    cv.set(12, 29, P["dark_grey"])
    skin, sh = P["skin1"]
    head(cv, skin, sh)
    cv.rect(9, 9, 10, 15, P["grey"])  # fringe of hair round the sides
    cv.rect(21, 9, 22, 15, P["grey"])
    cv.set(14, 7, shade(skin, 1.08))  # shine on the scalp
    cv.set(15, 7, shade(skin, 1.08))
    face(cv, P["grey"], "neutral")
    glasses(cv)
    cv.outline(P["outline"])
    return cv


def agriculture():  # Jonas Wilk: flat cap, beard, tweed jacket
    cv = Canvas()
    torso(cv, P["tweed"])
    for y in range(25, SIZE, 2):
        for x in range(4, 28, 3):
            if cv.get(x, y) == P["tweed"]:
                cv.set(x, y, P["tweed_dark"])
    v_neck(cv, P["white"], 3)
    cv.rect(14, 23, 17, 24, P["olive"])  # jumper under the jacket
    skin, sh = P["skin2"]
    head(cv, shade(skin, 1.02), sh)
    cv.set(11, 15, (214, 130, 110))  # ruddy cheeks
    cv.set(20, 15, (214, 130, 110))
    beard = P["brown"]
    cv.ellipse(CX, 17.5, 6, 3.6, beard)
    face(cv, beard, "neutral")
    cv.rect(14, 18, 17, 18, P["mouth"])
    cap = P["tweed_dark"]
    cv.ellipse(CX, 8, 7.6, 3.6, cap, y_max=9)
    cv.rect(8, 9, 23, 10, cap)
    cv.rect(10, 10, 21, 10, shade(cap, 0.75))  # brim
    cv.outline(P["outline"])
    return cv


def justice():  # Amara Vos: close natural hair, black robe, white bands
    cv = Canvas()
    hair = P["black"]
    cv.ellipse(CX, 10.5, 8.5, 8, hair, y_max=14)
    torso(cv, P["robe"])
    cv.rect(14, 23, 15, 27, P["white"])  # court bands
    cv.rect(17, 23, 18, 27, P["white"])
    skin, sh = P["skin4"]
    head(cv, skin, sh)
    cv.ellipse(CX, 7.5, 7.2, 3, hair, y_max=9)
    face(cv, shade(hair, 1.3), "neutral")
    cv.set(9, 15, P["silver"])
    cv.set(22, 15, P["silver"])
    cv.outline(P["outline"])
    return cv


def chief_of_staff():  # Aldo Fenn: slicked hair, tired eyes, stubble, loose tie
    cv = Canvas()
    torso(cv, P["shirt_blue"])
    v_neck(cv, P["shirt_blue"], 3)
    for i, x in enumerate((17, 17, 18, 18, 18, 19, 19)):
        cv.set(x, 24 + i, P["maroon"])  # loosened tie, pulled askew
    cv.rect(13, 23, 14, 23, shade(P["shirt_blue"], 1.15))  # open collar
    cv.rect(18, 23, 19, 23, shade(P["shirt_blue"], 1.15))
    skin, sh = P["skin5"]
    head(cv, skin, sh)
    hair = P["sandy"]
    cv.ellipse(CX + 1, 8, 7.4, 3.6, hair, y_max=9)
    cv.rect(9, 9, 10, 11, hair)
    cv.set(13, 7, shade(hair, 1.25))  # gel shine
    cv.set(14, 7, shade(hair, 1.25))
    face(cv, shade(hair, 0.7), "smirk")
    cv.set(12, 15, sh)  # bags under the eyes
    cv.set(19, 15, sh)
    cv.outline(P["outline"])
    return cv


# --- successors ------------------------------------------------------------
# Everyone who can be appointed to a seat gets a face too, keyed
# `<seat>_<k>` for the (k - 1)th successor listed under that seat in
# content/world.toml (sim::Game::candidate_portrait_id). They are built from
# the same parts as the cabinet above so the whole cast reads as one set.


def hair_back(cv, style, c):
    """Hair that falls behind the face: draw before the torso and head."""
    if style == "bob":
        cv.ellipse(CX, 12, 8.5, 8, c, y_max=20)
    elif style == "long":
        cv.ellipse(CX, 13, 8.8, 9, c, y_max=26)
    elif style == "curly":
        cv.ellipse(CX, 12.5, 9, 8.5, c, y_max=18)
        for x, y in ((8, 9), (23, 10), (9, 16), (22, 16)):
            cv.set(x, y, shade(c, 1.25))
    elif style == "bun":
        cv.ellipse(CX, 3.5, 3, 2.6, c)


def hair_top(cv, style, c, skin):
    """Hair over the head: draw after the head, before the face."""
    if style in ("bob", "long", "curly"):
        cv.ellipse(CX, 8.5, 7.5, 4.2, c, y_max=10)
        cv.rect(9, 9, 11, 10, c)
    elif style == "bun":
        cv.ellipse(CX, 9, 7, 3.8, c, y_max=10)
        cv.rect(9, 10, 9, 12, c)
        cv.rect(22, 10, 22, 12, c)
    elif style == "crew":
        cv.ellipse(CX, 8.5, 6.8, 3.6, c, y_max=9)
        cv.rect(10, 9, 21, 9, c)
    elif style == "slick":
        cv.ellipse(CX + 1, 8, 7.4, 3.6, c, y_max=9)
        cv.rect(9, 9, 10, 11, c)
        cv.set(13, 7, shade(c, 1.25))
        cv.set(14, 7, shade(c, 1.25))
    elif style == "bald":
        cv.rect(9, 9, 10, 15, c)
        cv.rect(21, 9, 22, 15, c)
        cv.set(14, 7, shade(skin, 1.08))
        cv.set(15, 7, shade(skin, 1.08))
    elif style == "close":
        cv.ellipse(CX, 7.5, 7.2, 3, c, y_max=9)
    elif style == "cap":
        cv.ellipse(CX, 8, 7.6, 3.6, c, y_max=9)
        cv.rect(8, 9, 23, 10, c)
        cv.rect(10, 10, 21, 10, shade(c, 0.75))


def suit(cv, jacket, shirt=P["white"], tie=None):
    torso(cv, jacket)
    v_neck(cv, shirt, 6)
    if tie:
        cv.rect(16, 24, 16, 29, tie)


def person(skin, hair, style, dress, brow=None, mouth="neutral", extras=()):
    cv = Canvas()
    hair_back(cv, style, P[hair])
    dress(cv)
    base, sh = P[skin]
    head(cv, base, sh)
    hair_top(cv, style, P[hair], base)
    face(cv, brow or shade(P[hair], 0.75), mouth)
    for extra in extras:
        extra(cv, base, sh)
    cv.outline(P["outline"])
    return cv


def specs(cv, _skin, _sh):
    glasses(cv)


def beard(colour):
    def draw(cv, _skin, _sh):
        cv.ellipse(CX, 17.5, 6, 3.6, P[colour])
        cv.rect(14, 18, 17, 18, P["mouth"])

    return draw


def moustache(colour):
    def draw(cv, _skin, _sh):
        cv.rect(13, 17, 18, 17, P[colour])

    return draw


def earrings(colour):
    def draw(cv, _skin, _sh):
        cv.set(9, 15, P[colour])
        cv.set(22, 15, P[colour])

    return draw


def pearls(cv, _skin, _sh):
    for x in (13, 15, 17, 19):
        cv.set(x, 23, P["pearl"])


def badge(colour, x=21, y=28):
    def draw(cv, _skin, _sh):
        cv.set(x, y, P[colour])
        cv.set(x + 1, y, P[colour])

    return draw


def uniform(colour, trim):
    def draw(cv):
        torso(cv, P[colour])
        cv.rect(13, 23, 18, 24, shade(P[colour], 0.8))
        cv.rect(4, 26, 8, 27, P[trim])
        cv.rect(23, 26, 27, 27, P[trim])

    return draw


def jacket(colour, shirt="white", tie=None):
    return lambda cv: suit(cv, P[colour], P[shirt], P[tie] if tie else None)


def coat(cv):  # a doctor's white coat
    torso(cv, P["white"])
    v_neck(cv, P["shirt_blue"], 7)


def robe(cv):
    torso(cv, P["robe"])
    cv.rect(14, 23, 15, 27, P["white"])
    cv.rect(17, 23, 18, 27, P["white"])


def tweed(cv):
    torso(cv, P["tweed"])
    for y in range(25, SIZE, 2):
        for x in range(4, 28, 3):
            if cv.get(x, y) == P["tweed"]:
                cv.set(x, y, P["tweed_dark"])
    v_neck(cv, P["white"], 3)


SUCCESSORS = {
    # Hal Rennick, ex-central banker
    "finance_2": lambda: person("skin1", "grey", "slick", jacket("charcoal", tie="navy"), extras=(specs,)),
    # Odile Varga, provincial treasurer
    "finance_3": lambda: person("skin3", "brown", "bob", jacket("maroon"), mouth="stern", extras=(pearls,)),
    # Sabine Kroll, police commissioner
    "interior_2": lambda: person("skin5", "sandy", "bun", uniform("navy", "silver"), mouth="stern"),
    # Kasimir Dahl, retired logistics colonel
    "interior_3": lambda: person("skin4", "dark_grey", "crew", uniform("olive", "gold"), extras=(moustache("grey"),)),
    # Nadia Orlen, reforming prison governor
    "interior_4": lambda: person("skin3", "dark_grey", "curly", jacket("teal", "white"), mouth="smile", extras=(earrings("silver"),)),
    # Dario Mendes, shipyard union negotiator
    "labour_2": lambda: person("skin2", "black", "curly", jacket("denim", "shirt_blue"), mouth="smile", extras=(moustache("black"), badge("red"))),
    # Yana Brecht, employers' negotiator
    "labour_3": lambda: person("skin1", "sandy", "long", jacket("teal"), mouth="smirk", extras=(specs,)),
    # Lucan Ferrer, recalled ambassador
    "foreign_2": lambda: person("skin2", "black", "slick", jacket("navy", tie="gold"), mouth="smile"),
    # Celia Marr, trade envoy
    "foreign_3": lambda: person("skin5", "auburn", "bob", jacket("charcoal"), mouth="smirk", extras=(badge("gold", 10, 27), earrings("gold"))),
    # Gerrit Stohl, expelled defence attache
    "foreign_4": lambda: person("skin1", "grey", "crew", jacket("maroon", tie="gold"), mouth="stern", extras=(moustache("grey"),)),
    # Greta Sorell, hospital trust manager
    "health_2": lambda: person("skin1", "grey", "bun", jacket("navy", "shirt_blue"), mouth="stern", extras=(earrings("silver"),)),
    # Dr. Faris Holm, public-health professor
    "health_3": lambda: person("skin3", "black", "close", coat, extras=(beard("black"), specs)),
    # Bram Oduya, dairy farmer
    "agriculture_2": lambda: person("skin4", "olive", "cap", jacket("olive", "denim"), brow=P["black"], mouth="smile"),
    # Ilse Moor, co-operative bank
    "agriculture_3": lambda: person("skin5", "grey", "bob", tweed, extras=(pearls, specs)),
    # Linnea Sarre, New Dawn's leader (their coalition seat)
    "agriculture_4": lambda: person("skin3", "black", "long", jacket("teal", "white"), mouth="smile", extras=(badge("gold", 10, 27),)),
    # Teodor Lisk, defence barrister
    "justice_2": lambda: person("skin1", "brown", "slick", jacket("charcoal", tie="maroon"), mouth="smirk"),
    # Rosalind Achter, former chief prosecutor
    "justice_3": lambda: person("skin2", "grey", "bun", robe, mouth="stern", extras=(earrings("pearl"),)),
    # Nell Arvane, your old campaign manager
    "chief_of_staff_2": lambda: person("skin5", "auburn", "crew", jacket("red", "white"), mouth="smile", extras=(badge("gold", 10, 27),)),
    # Piet Sandor, career civil servant
    "chief_of_staff_3": lambda: person("skin2", "grey", "bald", jacket("charcoal", tie="navy"), extras=(specs,)),
}


# The heads offered for the player's own leader (content/leader.toml). Plain
# suits, so they never read as one of the ministers.
LEADERS = {
    "leader_1": lambda: person("skin1", "brown", "bob", jacket("navy"), mouth="smile"),
    "leader_2": lambda: person("skin4", "black", "crew", jacket("navy", tie="gold"), mouth="smile"),
    "leader_3": lambda: person("skin5", "grey", "slick", jacket("maroon", tie="navy")),
    "leader_4": lambda: person("skin3", "black", "bun", jacket("maroon"), mouth="smile", extras=(earrings("gold"),)),
    "leader_5": lambda: person("skin2", "black", "slick", jacket("charcoal", tie="maroon"), extras=(beard("black"),)),
    "leader_6": lambda: person("skin5", "sandy", "long", jacket("charcoal"), mouth="smirk", extras=(earrings("silver"),)),
    "leader_7": lambda: person("skin1", "auburn", "crew", jacket("teal", tie="navy"), mouth="smirk", extras=(specs,)),
    "leader_8": lambda: person("skin4", "grey", "curly", jacket("teal"), mouth="smile", extras=(pearls, specs)),
}


CAST = {
    "finance": finance,
    "interior": interior,
    "labour": labour,
    "foreign": foreign,
    "health": health,
    "agriculture": agriculture,
    "justice": justice,
    "chief_of_staff": chief_of_staff,
    **SUCCESSORS,
    **LEADERS,
}

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name, draw in CAST.items():
        (OUT / f"{name}.png").write_bytes(draw().png())
        print(f"wrote {OUT / name}.png")
