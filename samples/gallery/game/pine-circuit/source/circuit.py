"""Paint the three circuits of Pine Circuit, their cars and the scene."""
import math
import random

from pathlib import Path as _GalleryPath
import sys as _gallery_sys
_gallery_sys.path.insert(0, str(_GalleryPath(__file__).resolve().parents[2] / "shared/source"))
from PIL import Image

from packs import pack, place, tint
from pixels import CREAM, NIGHT, Sheet, base, mix, rgb, write_scene
from tracks import curve, gap, overlay, turning

WIDE, TALL, STEP, HALF = 1024, 896, 16, 30
# Each circuit: its corners, then boost pads and puddles as (sample, offset from the middle).
CIRCUITS = [
    {"name": "Pine Woods", "laps": 3, "pace": .92,
     "points": [(170, 560), (165, 330), (260, 160), (460, 130), (600, 220), (610, 380), (740, 440), (870, 540), (850, 720), (690, 780),
                (520, 690), (400, 740), (260, 780)],
     "boosts": [(30, -12), (92, 10), (118, 0)], "puddles": [(56, 14), (112, -12)], "lakes": [(420, 440, 120, 90), (840, 230, 80, 56)],
     "trees": (5, 5, 5, 4, 9, 8), "rocks": (54, 55), "shade": lambda r, g, b: (r * .5 + g * .4, g * .98, b * .6), "map": "2fae62", "water": ("3f9fd8", "6cc0ec")},
    {"name": "Lakeside", "laps": 3, "pace": .98,
     "points": [(140, 480), (150, 230), (300, 120), (440, 230), (560, 330), (690, 220), (830, 130), (910, 290), (860, 450), (690, 500),
                (650, 630), (780, 670), (800, 780), (640, 810), (460, 770), (430, 590), (330, 560), (270, 700), (170, 660)],
     "boosts": [(24, 10), (72, -10), (118, 8), (150, -8)], "puddles": [(46, -12), (84, 12), (136, 12)], "lakes": [(340, 390, 120, 74), (890, 610, 70, 80), (620, 110, 90, 50)],
     "trees": (17, 12, 16, 15, 15, 9), "rocks": (54, 55), "shade": lambda r, g, b: (g * 1.12, g * .98 + 4, b * .75), "map": "c8ac50", "water": ("2f9aa8", "4cc0c4")},
    {"name": "Snow Pass", "laps": 3, "pace": 1.02,
     "points": [(130, 640), (130, 420), (240, 300), (150, 170), (280, 100), (420, 190), (420, 370), (330, 500), (430, 610), (580, 540),
                (570, 340), (600, 150), (750, 110), (760, 280), (900, 340), (830, 470), (900, 610), (850, 750), (700, 790),
                (560, 730), (380, 790), (200, 780)],
     "boosts": [(20, 0), (66, 10), (104, -10), (160, 0)], "puddles": [(40, 12), (82, -10), (126, 10), (182, -12), (204, 12)], "lakes": [(690, 420, 48, 40), (250, 640, 56, 50)],
     "trees": (29, 29, 28, 32, 32, 30), "rocks": (61, 59), "shade": lambda r, g, b: (g * .3 + 172, g * .22 + 198, g * .1 + 228), "map": "e4f0fa", "water": ("6aa8d8", "a4d4f0")},
]


def small(name, scale=0, high=0, turn=0, mirror=False):
    """A picture of Kenney's packs in the size of the game. It turns before it shrinks."""
    image = pack("kenney/" + name)
    scale = scale or high / image.height
    if mirror:
        image = image.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    if turn:
        image = image.rotate(turn, Image.Resampling.BICUBIC, expand=True)
    return image.convert("RGBa").resize((max(1, round(image.width * scale)), max(1, round(image.height * scale))), Image.Resampling.LANCZOS).convert("RGBA")


def leaf(k):
    return f"foliagePack_{k:03}"


ROAD = pack("kenney/road_asphalt01").getpixel((64, 64))[:3]
DIRT = "b98a5a"


def paint(sheet, circuit, number):
    line = curve(circuit["points"], STEP)
    near = gap(line, 14)
    assert near > 2 * HALF + 40, (circuit["name"], near)
    bends = turning(line)
    rng = random.Random(number + 3)
    n = len(line)
    ways = [(line[(i + 1) % n][0] - line[i][0], line[(i + 1) % n][1] - line[i][1]) for i in range(n)]
    buckets = {}
    for i, (x, y) in enumerate(line):
        for a in range(int(x - 72) >> 5, (int(x + 72) >> 5) + 1):
            for b in range(int(y - 72) >> 5, (int(y + 72) >> 5) + 1):
                buckets.setdefault((a, b), []).append(i)

    def nearest(x, y):
        """Distance to the middle, signed offset, and position along the line."""
        best = (99, 0, 0)
        for i in buckets.get((x >> 5, y >> 5), ()):
            (px, py), (wx, wy) = line[i], ways[i]
            dx, dy = x - px, y - py
            size = wx * wx + wy * wy
            t = min(1, max(0, (dx * wx + dy * wy) / size))
            d = math.hypot(dx - t * wx, dy - t * wy)
            if d < best[0]:
                best = (d, d if wx * dy - wy * dx > 0 else -d, i + t)
        return best

    sheet.area(number % 2 * WIDE, number // 2 * TALL, WIDE, TALL)
    turf = [tint(small(name, high=48), circuit["shade"]).load() for name in ("land_grass04", "land_grass11")]
    road, dirt = mix(ROAD, "5a6480", .42), DIRT if number < 2 else "a8bcd8"
    shades = [mix(road, "ffffff", .03 * k) for k in range(3)] + [mix(road, NIGHT, .18)]
    waves = [rgb(c) for c in circuit["water"]]
    shore = mix(dirt, CREAM, .4)
    lakes = circuit["lakes"]

    def lake(x, y):
        return min(math.hypot((x - a) / w, (y - b) / h) + .07 * math.sin(math.atan2(y - b, x - a) * 5 + a) for a, b, w, h in lakes)
    for y in range(TALL):
        for x in range(WIDE):
            d, side, along = nearest(x, y)
            noise = (x * 7919 ^ y * 104729 ^ (x * y) * 31) >> 3 & 31
            if d < HALF - 5:
                color = shades[3 if noise == 0 else noise % 3 if noise < 9 else 1]
                if d < 1 and along % 4 < 1.6:
                    color = mix(road, "ffffff", .6)
            elif d < HALF:
                sharp = abs(bends[int(along) % n]) > .006
                color = rgb(("e86a1c", "ffffff")[int(along * 2) % 2]) if sharp else rgb("f4f6f6") if d < HALF - 3 else shades[3]
            elif d < HALF + 7 + noise % 4:
                color = mix(dirt, NIGHT, .12) if noise == 5 else rgb(dirt)
            else:
                wet = lake(x, y)
                if wet < 1 and d > HALF + 14:
                    color = waves[1] if (y % 9 == 0 and (x + y * 5) % 23 < 7) or wet > .95 else waves[0]
                elif wet < 1.07 and d > HALF + 12:
                    color = shore
                else:
                    color = turf[(x // 48 * 7 + y // 48 * 5) % 3 % 2][x % 48, y % 48][:3]
            sheet.dot(x, y, color)

    def spot(i, side):
        i = round(i) % n
        (x, y), (wx, wy) = line[i], ways[i]
        size = math.hypot(wx, wy)
        return x - wy / size * side, y + wx / size * side, wx / size, wy / size

    # The start line, boost pads and puddles.
    for j in range(-HALF + 5, HALF - 4):
        for k in range(-5, 5):
            x, y, wx, wy = spot(0, j)
            sheet.dot(round(x + wx * k), round(y + wy * k), CREAM if (j // 5 + k // 5) % 2 else NIGHT)
    marks = {"boosts": [], "puddles": []}
    for i, side in circuit["boosts"]:
        # Move each pad to the start of the straightest part nearby.
        i = min(range(i - 9, i + 10), key=lambda k: sum(abs(bends[(k + j) % n]) for j in range(-1, 7)))
        x, y, wx, wy = spot(i, side)
        marks["boosts"].append([round(x), round(y)])
        ahead = -math.degrees(math.atan2(wx, -wy))
        for step in (-7, 0, 7):
            arrow = small("arrow_yellow", .13, turn=ahead)
            place(sheet, arrow, round(x + wx * step - arrow.width / 2), round(y + wy * step - arrow.height / 2))
    for i, side in circuit["puddles"]:
        x, y, *_ = spot(i, side)
        marks["puddles"].append([round(x), round(y)])
        wet = (lambda r, g, b: (r + 70, g + 120, b + 150)) if number == 2 else (lambda r, g, b: (r * .5, g + 40, b + 100))
        spill = tint(small("oil", .27), wet)
        place(sheet, spill, round(x) - spill.width // 2, round(y) - spill.height // 2)
    # Stacks of tyres outside the sharp corners.
    for i in range(0, n, 2):
        if abs(bends[i]) > .013:
            x, y, *_ = spot(i, (HALF + 9) * (-1 if bends[i] > 0 else 1))
            if nearest(round(x), round(y))[0] > HALF + 6:
                tyre = small(("tires_red", "tires_white")[i // 2 % 2], high=10)
                place(sheet, tyre, round(x) - 5, round(y) - 5)

    # Trees and stones stand where no car can reach them.
    things = []
    for y in range(6, TALL + 20, 17):
        for x in range(4, WIDE, 19):
            px, py = x + rng.randrange(-6, 7), y + rng.randrange(-5, 6)
            d = min(nearest(min(WIDE - 1, max(0, px)), min(TALL - 1, max(0, py - k)))[0] for k in (0, 8, 16))
            if d > HALF + 26 and lake(px, py - 4) > 1.16 and rng.random() < (.72 if d > 80 else .45):
                things.append((py, px))
    for y, x in sorted(things):
        for a in range(-9, 10):  # shadow
            for b in range(-3, 4):
                if (a / 9) ** 2 + (b / 3.4) ** 2 < 1 and 0 <= x + a + 2 < WIDE and 0 <= y + b < TALL:
                    sheet.dot(x + a + 2, y + b, mix(sheet.get(x + a + 2, y + b)[:3], NIGHT, .3))
        stone = rng.random() < .07
        picture = small(leaf(rng.choice(circuit["rocks" if stone else "trees"])), .2 if stone else .175, mirror=rng.random() < .5)
        if number == 0 and not stone:  # darker woods than the grass
            picture = tint(picture, lambda r, g, b: (r * .4 + 14, g * .74, b * .9 + 30) if g > r else (r * .8, g * .75, b * .8))
        place(sheet, picture, x - picture.width // 2, y - picture.height + 2)
    # A stand full of fans beside the start line, and two tents.
    x, y, *_ = spot(4, 0)
    cx, cy = round(x) - HALF - 62, round(y) - 30
    place(sheet, small("tribune_full", 74 / 448, turn=-90), cx, cy)
    place(sheet, small("tent_red", high=26), cx + 5, cy - 30)
    place(sheet, small("tent_blue", high=26), cx + 5, cy + 78)
    # Rivals brake where the road bends, a little before the corner.
    ease = []
    for i in range(n):
        bend = max(abs(bends[(i + k) % n]) for k in range(-1, 5))
        ease.append(round(1 - min(.24, max(0, bend - .007) * 18), 3))
    return {"name": circuit["name"], "laps": circuit["laps"], "pace": circuit["pace"], "at": [number % 2 * WIDE, number // 2 * TALL],
            "line": [[round(x, 1), round(y, 1)] for x, y in line], "ease": ease, "boosts": marks["boosts"], "puddles": marks["puddles"]}


def cars(sheet, x0, y0):
    """Four cars in 32 directions, in cells of 24 pixels."""
    for row, name in enumerate(("red", "blue", "yellow", "green")):
        for k in range(32):
            sheet.area(x0 + k * 24, y0 + row * 24, 24, 24)
            picture = small(f"car_{name}_1", 21.5 / 131, turn=-k * 360 / 32)
            place(sheet, picture, 12 - picture.width // 2 - picture.width % 2, 12 - picture.height // 2 - picture.height % 2)


def main():
    sheet = Sheet(2 * WIDE, 2 * TALL)
    levels = [paint(sheet, circuit, i) for i, circuit in enumerate(CIRCUITS)]
    x0, y0 = WIDE, TALL
    cars(sheet, x0, y0)
    for i, tint in enumerate(("ffffff", "e8d8c0", "c0a890")):  # dust
        sheet.area(x0 + i * 16, y0 + 96, 16, 16)
        for k in range(5):
            r = 1 + i * 2
            sheet.oval(round(7 + r * math.cos(k * 1.26)), round(7 + r * math.sin(k * 1.26)), 2 - i // 2, 2 - i // 2, tint)
    overlay(sheet, x0, y0 + 96, [[(x / 16, y / 16) for x, y in curve(c["points"], 8)] for c in CIRCUITS], [c["map"] for c in CIRCUITS])
    sheet.save("drive")
    scene = base("drive", "circuit", "Pine Circuit", "Finish first", "Steer • Gas", sounds=["oops", "count-in", "race-start", "rev", "splash", "skid", "lap"], levels=levels)
    scene["atlas"] = "drive-art"
    scene["data"]["car"] = [x0, y0]
    write_scene("drive", scene)
    print("circuit", [len(level["line"]) for level in levels])


if __name__ == "__main__":
    main()
