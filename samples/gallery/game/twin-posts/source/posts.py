"""Paint the islands of Twin Posts, their huts and soldiers, and write the scene."""
import math
import random

from pathlib import Path as _GalleryPath
import sys as _gallery_sys
_gallery_sys.path.insert(0, str(_GalleryPath(__file__).resolve().parents[2] / "shared/source"))
from packs import corners, cut, place
from pixels import CREAM, GOLD, NIGHT, Sheet, base, mix, write_scene

WIDE, TALL, PLAY = 400, 300, (256, 180)
SIDES = {"n": 0, "me": 1, "foe": 2}
# A post is x, y, kind, owner and soldiers. Kinds: camp, fort, tower and gold.
# `half` is mirrored through the middle, and its owner changes sides. Roads name posts by
# number, and "m" marks the mirrored one.
MAPS = [
    {"name": "First Landing", "wait": 200, "delay": 800, "seed": 1,
     "half": [(34, 90, "fort", "me", 14), (84, 46, "camp", "n", 5), (84, 134, "camp", "n", 5), (128, 30, "gold", "n", 8)],
     "roads": ["0-1", "0-2", "1-3", "2-3m", "1-2"]},
    {"name": "Old Bridge", "wait": 175, "delay": 600, "seed": 2,
     "half": [(30, 138, "fort", "me", 12), (72, 98, "camp", "n", 5), (92, 150, "camp", "n", 7), (46, 48, "tower", "n", 7), (104, 40, "gold", "n", 10)],
     "roads": ["0-1", "0-2", "1-3", "3-4", "1-4", "4-4m", "2-4m"]},
    {"name": "The Ring", "wait": 150, "delay": 480, "seed": 3,
     "half": [(26, 90, "fort", "me", 12), (62, 38, "camp", "n", 6), (62, 142, "camp", "n", 6), (128, 26, "gold", "n", 10), (80, 90, "camp", "n", 9)],
     "middle": [(128, 90, "tower", "n", 14)],
     "roads": ["0-1", "0-2", "0-4", "1-3", "2-3m", "4-10", "3-10", "1-4", "2-4"]},
    {"name": "Long Coast", "wait": 130, "delay": 420, "seed": 4,
     "half": [(28, 30, "fort", "me", 14), (76, 28, "camp", "n", 6), (28, 88, "camp", "n", 6), (80, 80, "tower", "n", 9), (36, 146, "camp", "n", 8), (90, 142, "gold", "n", 12)],
     "roads": ["0-1", "0-2", "1-3", "2-3", "2-4", "4-5", "3-5", "1-5m", "3-3m"]},
    {"name": "Storm Castle", "wait": 125, "delay": 640, "seed": 5,
     "posts": [(28, 90, "fort", "me", 26), (66, 36, "camp", "n", 6), (66, 146, "camp", "n", 6), (100, 90, "tower", "n", 10), (124, 30, "camp", "n", 9), (124, 152, "camp", "n", 9),
               (178, 42, "gold", "n", 18), (178, 140, "gold", "n", 20), (226, 90, "fort", "foe", 18), (172, 92, "camp", "foe", 6)],
     "roads": ["0-1", "0-2", "0-3", "1-4", "2-5", "3-4", "3-5", "4-6", "5-7", "6-8", "7-8", "8-9", "3-9"]},
]


def layout(spec):
    if "posts" in spec:
        posts = list(spec["posts"])
        return posts, [tuple(map(int, r.split("-"))) for r in spec["roads"]]
    half = spec["half"]
    n = len(half)
    posts = half + [(PLAY[0] - x, PLAY[1] - y, kind, {"me": "foe"}.get(owner, owner), men) for x, y, kind, owner, men in half] + spec.get("middle", [])
    roads = set()
    for road in spec["roads"]:
        a, b = (int(v.rstrip("m")) + (n if v.endswith("m") else 0) for v in road.split("-"))
        turn = lambda k: k if k >= 2 * n else (k + n) % (2 * n)
        roads |= {tuple(sorted((a, b))), tuple(sorted((turn(a), turn(b))))}
    return posts, sorted(roads)


SEA = cut("shade/Shore", 3, 0).getpixel((8, 8))[:3]
SHORES = corners("shade/Cliff-Water", 0, 0, cut("shade/Shore", 3, 0), (3, 0))


def waves(sheet, w, h, sea=None):
    """Short lighter lines on the flat water of the pack. They repeat after 64 x 66 pixels."""
    for y in range(3, h, 11):
        for x in range(w):
            if (x + y // 11 * 22) % 32 < 6 and (sea is None or (x, y) in sea):
                sheet.dot(x, y, mix(SEA, "ffffff", .22))


def paint(sheet, spec, left, top):
    posts, roads = layout(spec)
    rng = random.Random(spec["seed"])
    ox, oy = (WIDE - PLAY[0]) // 2, (TALL - PLAY[1]) // 2
    sheet.area(left, top, WIDE, TALL)
    spots = [(x + ox, y + oy, 25 if kind != "fort" else 30) for x, y, kind, *_ in posts]
    lines = [(spots[a][:2], spots[b][:2]) for a, b in roads]
    extra = [(rng.randrange(40, WIDE - 40), rng.randrange(20, TALL - 20), rng.randrange(8, 20)) for _ in range(9)]
    extra = [e for e in extra if min(math.dist(e[:2], s[:2]) for s in spots) > 48]

    def height(x, y):
        """Above 0 is land. Islands have uneven edges."""
        wave = 2.4 * math.sin(x * .21 + y * .09 + spec["seed"]) + 2 * math.sin(y * .24 - x * .06)
        return max(r - math.hypot((x - a) * .9, (y - b) * 1.08) for a, b, r in spots + extra) + wave

    def road(x, y):
        best = 99
        for (a, b), (c, d) in lines:
            dx, dy = c - a, d - b
            t = min(1, max(0, ((x - a) * dx + (y - b) * dy) / (dx * dx + dy * dy)))
            best = min(best, math.hypot(x - a - t * dx, y - b - t * dy))
        return best
    # Land and sea meet on a grid of 16 pixels. Each tile looks at its four corners.
    wide, tall = WIDE // 16 + 1, TALL // 16 + 2
    land = {(c, r): height(c * 16, r * 16) > -5 for c in range(wide + 1) for r in range(tall + 1)}
    changed = True
    while changed:  # no two pieces of land may touch by a corner only
        changed = False
        for c in range(wide):
            for r in range(tall):
                p, q, u, v = land[c, r], land[c + 1, r], land[c, r + 1], land[c + 1, r + 1]
                if p == v and q == u and p != q:
                    land[c, r] = land[c + 1, r] = land[c, r + 1] = land[c + 1, r + 1] = changed = True
    for c in range(wide):
        for r in range(tall):
            mask = sum(bit for bit, k in ((1, (c, r)), (2, (c + 1, r)), (4, (c, r + 1)), (8, (c + 1, r + 1))) if land[k])
            place(sheet, SHORES[mask], c * 16, r * 16)
            if mask == 15 and rng.random() < .4:
                place(sheet, cut("shade/TexturedGrass", rng.choice((1, 2)), 1), c * 16, r * 16)
    grass = {cut("shade/Cliff-Water", 1, 1).getpixel((8, 8))[:3], *(p[:3] for p in cut("shade/TexturedGrass", 1, 1, 32).getdata())}
    levels = {(x, y): sheet.get(x, y)[:3] in grass for x in range(WIDE) for y in range(TALL)}
    sea = {(x, y) for x in range(WIDE) for y in range(TALL) if sheet.get(x, y)[:3] == SEA}
    waves(sheet, WIDE, TALL, sea)
    for (a, b), (c, d) in lines:
        size = math.hypot(c - a, d - b)
        ux, uy = (c - a) / size, (d - b) / size
        dry = [levels[round(a + ux * k), round(b + uy * k)] for k in range(int(size))]
        for k in range(int(size) * 2):
            x, y = a + ux * k / 2, b + uy * k / 2
            wet = not all(dry[max(0, k // 2 - 4):k // 2 + 5])
            for v in range(-10, 11):
                px, py = round(x - uy * v / 2), round(y + ux * v / 2)
                if wet:  # planks in the colours of the pack's bridge
                    sheet.dot(px, py, "1a1a1a" if abs(v) > 8 else "9a6a34" if abs(v) > 6 else "d9a066" if k // 2 % 4 else "a8743c")
                elif abs(v) < 6:
                    sheet.dot(px, py, "e7d593" if abs(v) < 5 or (px + py) % 3 else "cdbd78")
    things = []
    for _ in range(900):
        x, y = rng.randrange(8, WIDE - 8), rng.randrange(16, TALL - 4)
        if all(levels.get((x + k, y - 1)) for k in (-6, 0, 6)) and road(x, y) > 9 and min(math.hypot(x - a, (y - b - 2) * 1.2) for a, b, _ in spots) > 21 and all(math.dist((x, y), t) > 9 for t in things):
            things.append((x, y))
    for x, y in sorted(things, key=lambda t: t[1]):
        pick = rng.random()
        place(sheet, cut("shade/Trees", rng.choice((1, 2, 3)), 0) if pick < .8 else cut("shade/Rocks", rng.randrange(3), 1), x - 8, y - 15)
    for picture, w, h, count in ((cut("shade/WarShip", 0, 0, 32, 32), 32, 32, 1), (cut("shade/MarineAnimals", 0, 1), 16, 16, 2), (cut("shade/MarineAnimals", 3, 1), 16, 16, 2)):
        for _ in range(300):
            x, y = rng.randrange(WIDE - w), rng.randrange(TALL - h)
            if count and all((i, j) in sea for i in range(x - 4, x + w + 4, 4) for j in range(y - 4, y + h + 4, 4)):
                place(sheet, picture, x, y)
                sea -= {(i, j) for i in range(x - 40, x + w + 40) for j in range(y - 40, y + h + 40)}
                count -= 1
    kinds = ["camp", "fort", "tower", "gold"]
    return {"name": spec["name"], "wait": spec["wait"], "delay": spec["delay"], "at": [left, top],
            "posts": [[x, y, kinds.index(kind), SIDES[owner], men] for x, y, kind, owner, men in posts], "roads": [list(r) for r in roads]}


TEAMS = ("Wood", "Red", "Cyan")
TINTS = ("d9a066", "ac3232", "3fb8b8")


def hut(sheet, kind, side):
    """One building of 36 x 36 pixels. It stands on row 34."""
    team = "shade/" + TEAMS[side]
    if kind == 0:  # camp
        for x, y, k in ((2, 6, 1), (18, 6, 2), (10, 18, 3)):
            place(sheet, cut(team + "Huts", k, 0), x, y)
    elif kind == 1:  # fort
        place(sheet, cut(team + "Keep", 0, 0, 32, 32), 2, 2)
    elif kind == 2:  # tower of two floors on a wall
        place(sheet, cut(team + "Tower", 0, 0), 2, 18)
        place(sheet, cut(team + "Tower", 0, 0), 18, 18)
        place(sheet, cut(team + "Tower", 0, 1), 10, 11)
        place(sheet, cut(team + "Tower", 0, 1), 10, 1)
    else:  # gold mine
        place(sheet, cut(team + "Resources", 0, 4), 1, 5)
        place(sheet, cut(team + "Resources", 1, 4), 19, 5)
        place(sheet, cut(team + "Resources", 0, 4), 10, 13)
        place(sheet, cut("shade/Chests", 1, 0), 2, 20)
        place(sheet, cut("shade/Chests", 1, 0), 18, 20)


def main():
    sheet = Sheet(1648, 720)
    levels = [paint(sheet, spec, i % 4 * WIDE, i // 4 * TALL) for i, spec in enumerate(MAPS)]
    ox, oy = WIDE, TALL
    for kind in range(4):
        for side in range(3):
            sheet.area(ox + (kind * 3 + side) * 36, oy, 36, 36)
            hut(sheet, kind, side)
    for side in (1, 2):  # soldiers of 16 x 16 pixels, two steps
        for step in range(2):
            sheet.area(ox + ((side - 1) * 2 + step) * 16, oy + 110, 16, 16)
            place(sheet, cut("shade/Swordsman" + TEAMS[side], 1 + step * 2, 0))
    font = ("111101101101111", "010110010010111", "111001111100111", "111001111001111", "101101111001001",
            "111100111001111", "111100111101111", "111001001010010", "111101111101111", "111101111001111")
    for side in range(3):
        for n, bits in enumerate(font):
            sheet.area(ox + n * 6 + side * 64, oy + 54, 6, 9)
            sheet.rect(0, 0, 6, 9, NIGHT)
            for k, bit in enumerate(bits):
                if bit == "1":
                    sheet.dot(1 + k % 3, 2 + k // 3, ("ffffff", "ffb0a8", "a8f4f0")[side])
    for i, tint in enumerate((CREAM, GOLD)):  # cursor and selection, 40 x 40
        for step in range(2):
            sheet.area(ox + (i * 2 + step) * 40, oy + 66, 40, 40)
            r = 17 + step
            for a in range(240):
                t = a / 240 * math.tau
                if i == 1 or int(t / math.tau * 16 + step) % 2:
                    for w in range(3):
                        sheet.dot(round(19.5 + (r - w) * math.cos(t)), round(21 + (r - w) * .72 * math.sin(t)), NIGHT if w != 1 else tint)
    for i in range(3):  # puffs
        sheet.area(ox + 200 + i * 16, oy + 40, 16, 16)
        for k in range(5):
            r = 1 + i * 2
            sheet.oval(round(7 + r * math.cos(k * 1.26)), round(7 + r * math.sin(k * 1.26)), 2 - i // 2, 2 - i // 2, ("ffffff", "ffe8b0", "e0c0a0")[i])
    sheet.area(ox + 250, oy + 40, 8, 8)  # an arrow from a tower
    sheet.rect(1, 1, 4, 4, NIGHT)
    sheet.rect(2, 2, 2, 2, "fff2a0")
    sheet.area(ox + 264, oy + 40, 8, 4)  # dot of a chosen road
    sheet.rect(1, 0, 4, 4, NIGHT)
    sheet.rect(2, 1, 2, 2, GOLD)
    sheet.area(ox + 480, oy, 64, 66)  # open sea
    sheet.rect(0, 0, 64, 66, SEA)
    waves(sheet, 64, 66)
    for i, tint in enumerate(TINTS[1:]):  # the bar while a side holds both golds
        sheet.area(ox + 280 + i * 100, oy + 54, 100, 8)
        sheet.rect(0, 0, 100, 8, NIGHT)
        sheet.rect(1, 1, 98, 6, tint)
        sheet.rect(1, 1, 98, 2, mix(tint, "ffffff", .4))
    sheet.area(ox + 280, oy + 66, 100, 8)
    sheet.rect(0, 0, 100, 8, NIGHT)
    sheet.rect(1, 1, 98, 6, "3a3654")
    sheet.save("command")
    scene = base("command", "posts", "Twin Posts", "Hold both gold posts", "Pick a post, then where to go",
                 sounds=["turn", "crossbow", "splat", "light-sound", "oops", "march"], levels=levels)
    scene["atlas"] = "command-art"
    scene["data"]["art"] = [ox, oy]
    scene["free_mouse"] = True
    write_scene("command", scene)
    print("posts", [len(level["posts"]) for level in levels])


if __name__ == "__main__":
    main()
