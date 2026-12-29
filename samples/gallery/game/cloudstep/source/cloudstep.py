"""Build the tiles and the three levels of Cloudstep from text maps."""
from pathlib import Path as _GalleryPath
import sys as _gallery_sys
_gallery_sys.path.insert(0, str(_GalleryPath(__file__).resolve().parents[2] / "shared/source"))
from PIL import Image

from packs import cut, pack, place, tint, tower
from pixels import Sheet, base, cat, mix, tilemap, write_scene

# Each level is a row of screens. A screen lists its lowest rows; the rest is sky.
# # ground   = thin platform   % crumbling platform   ^ spikes   S spring
# o coin     * star            h heart     C flag    @ start    G tower
# s slime    b bat             m..n and v..w (below it) end points of a moving platform
# t tree or its cave or keep counterpart               f small plant
MEADOW = ["""
..............
..........oo..
.........====.
..............
..@..f......t.
##############
##############
##############
""", """
.............o........
............o.o.......
..oo................f.
.................#####
..f...s......t...#####
##########..##########
##########..##########
##########..##########
""", """
.......*.............
......===............
.....................
..........===........
.....................
.........o.....oo....
......====....====...
.....................
.t.f...............f.
#####............####
#####............####
#####...^^^^.....####
""", """
..................ooo.....
.................====.....
..........................
.......oo.................
..C...====..s......f......
################..########
################..########
################..########
""", """
.............*..........
.........v..###.........
............###.........
.......................
...o.o.o................
.......................
.........w.............
......b.......b.........
..f.................t...
####..===..===..==..####
####................####
####................####
""", """
...........oooo.........
..........######........
..........######........
..........######...f....
..h...S...######.s....s.
########################
########################
########################
""", """
..........o......................
.................................
..............................*..
.............................===.
......m...............n..........
..C..f.....................===...
####....................###......
####....................####..f..
####....................#########
""", """
...............
...............
...............
...............
..oo...........
..oo.......G...
###############
###############
###############
"""]
HOLLOW = ["""
####################
####################
.........#######....
...........####.....
....................
....................
..........oo........
..@..f..............
########.====.######
########......######
########......######
########^^^^^^######
""", """
########################
########################
....#####...............
......##................
........................
...oo...............oo..
........%%%...%%%.......
..s.....................
#######...........######
#######...........######
#######...........######
#######^^^^^^^^^^^######
""", """
################
################
##.....*....####
##....===.....##
##..............
##.........======
##............o.
##.............o
........===.....
................
................
...====.........
................
.f............t.
################
################
################
""", """
##############################
##############################
........####...######.........
.........##.....####..........
..............................
.....b...........b............
..............................
...........................C..
..====..v.............########
........................######
................o.......######
..............=======...######
........w...............######
..............................
^^^^^^^^^^^^^^^^^^^^^^^^######
##############################
""", """
######################
######################
............########..
..........*...####....
......................
.......s..............
.....#####............
.....#####....s....h..
..S..#####..##########
##########..##########
##########..##########
##########^^##########
""", """
##############################
##############################
...........................*..
..........................===.
..............................
.....oo.......................
....%%%%..%%%%..%%%%..m....n..
..............................
..............................
###........................###
###........................###
###........................###
###^^^^^^^^^^^^^^^^^^^^^^^^###
""", """
##################
##################
...###............
....#.............
..................
..................
..oo.oo........G..
##################
##################
##################
"""]
KEEP = ["""
.................
.................
.............==..
.................
.........==......
.................
.....==..........
.................
..@..........f...
#################
#################
#################
""", """
......................
......................
..o...o...............
......................
..........b...........
......................
..===..%%%..%%%..===..
......................
......................
......................
^^^^^^^^^^^^^^^^^^^^^^
######################
""", """
####........*........
####.......===.......
####................C
####...............###
####..........=======#
####...............###
####................##
####.....======.....##
####................##
.........oo.........##
................===.##
....................##
....................##
................====##
....................##
..s.......oo........##
#####################
#####################
#####################
""", """
...........................
...........................
......o......o......o......
...........................
......b......b......b......
...........................
##...====...====...====..##
##.......................##
##.......................##
##.......................##
##.......................##
##^^^^^^^^^^^^^^^^^^^^^^^##
""", """
..........................
..........................
..............*...........
.............###..........
.............###..........
..C......s...###...s......
####################..####
####################..####
####################..####
####################^^####
""", """
..............................
..............................
..............................
..............................
......oo..............oo......
..............................
..m.......n....m..........n...
..............................
..............................
..............................
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
##############################
""", """
............*..........
.......................
...........oo..........
..........####.........
......%%..####..%%.....
..........####.........
..h..S....####......s..
#######################
#######################
#######################
""", """
..............
..............
..............
..............
..............
..oo.oo...G...
##############
##############
##############
"""]
COLUMNS = 32
LAND = "ansimuz/sunny-land-tileset"
PROPS = "ansimuz/sunny-land-props"
CASTLE = "buch/spooky-castle"
COIN = pack("kenney/platformer/coin").crop((5, 5, 16, 16))
SAME = lambda r, g, b: (r, g, b)
CAVE = lambda r, g, b: (b * .45 + g * .1, r * .32 + g * .42, r * .42 + g * .2 + b * .5 + 10)  # brown stone turns blue
STONE = lambda r, g, b: (r * .55 + b * .35, g * .45 + b * .25, r * .35 + b * .6)
BELOW = 192 + 3 * 352  # large pictures stand under the three backdrops
FAR = (384, 508, 384)  # widths after which each far and near backdrop repeats
NEAR = (352, 254, 384)


def edges(piece, mask):
    """One tile out of a block of nine. Each quarter looks only at the sides it touches."""
    out = Image.new("RGBA", (16, 16))
    for x, open_ in ((0, mask & 4), (8, mask & 8)):
        for y in (0, 8):
            row = 0 if mask & 1 and (y == 0 or not mask & 2) else 2 if mask & 2 and (y == 8 or not mask & 1) else 1
            column = (0 if x == 0 else 2) if open_ else 1
            out.paste(piece(column, row).crop((x, y, x + 8, y + 8)), (x, y))
    return out


def bricks(column, row, c, r):
    """The wall of the keep. Its bricks repeat after two columns and two rows."""
    tile = cut(CASTLE, (96, 112 + 16 * c, 304)[column], 28 if row == 0 else 76 + 16 * r, unit=1)
    if row == 2:
        tile.paste((0, 0, 0, 255), (0, 14, 16, 16))
    return tile


def tiles(sheet, t):
    """Sixteen edge shapes (bits: open above, below, left, right), then details."""
    change = (SAME, CAVE, SAME)[t]
    piece = lambda column, row: cut(LAND, 1 + 2 * column, 1 + 2 * row)
    stones = ((LAND, 5, 7), (LAND, 7, 7), (LAND, 3, 3))
    for i in range(64) if t == 2 else ():
        sheet.area(i % COLUMNS * 16, 112 + i // COLUMNS * 16, 16, 16)
        place(sheet, edges(lambda column, row: bricks(column, row, i // 16 % 2, i // 32), i % 16))
    for mask in range(19) if t < 2 else ():
        sheet.area(mask * 16, t * 32, 16, 16)
        place(sheet, tint(edges(piece, mask) if mask < 16 else cut(*stones[mask - 16]), change))
    # Decoration for the row of open cells above the ground, drawn as ordinary tiles.
    at = lambda i: sheet.area(i * 16, t * 32 + 16, 16, 16)
    for i in range(3):  # thin platform: left, middle, right
        at(i)
        place(sheet, tint(cut(PROPS, 256 + (0, 8, 16)[i], 191, unit=1), (SAME, CAVE, STONE)[t]))
    at(3)
    place(sheet, tint(cut(PROPS, 144, 192, unit=1), (SAME, lambda r, g, b: (b, g, r), STONE)[t]))
    small = ((LAND, 1, 7), (LAND, 3, 7), (PROPS, 97 / 16, 7)) if t < 2 else ((PROPS, 11, 12), (LAND, 1, 7), (PROPS, 7, 12))
    for i, spot in enumerate(small):
        at(4 + i)
        place(sheet, tint(cut(*spot), (SAME, CAVE if i < 2 else SAME, STONE if i == 1 else SAME)[t]))


def big(sheet, t):
    """Tall decoration, 112 x 96."""
    sheet.area(t * 112, BELOW, 112, 96)
    if t == 0:
        place(sheet, cut(PROPS, 118, 31, 112, 96, 1))
    elif t == 1:  # a rock with glowing mushrooms, twice the size of the small ones
        place(sheet, tint(cut(PROPS, 230, 94, 58, 34, 1), CAVE), 27, 62)
        place(sheet, cut(PROPS, 14, 110, 30, 18, 1), 12, 78)
        place(sheet, cut(PROPS, 96, 112, 16, 16, 1), 74, 80)
        place(sheet, cut(PROPS, 96, 112, 16, 16, 1), 34, 80)
    else:
        place(sheet, cut(CASTLE, 32, 32, 32, 32, 1), 20, 64)
        place(sheet, cut(CASTLE, 32, 32, 32, 32, 1), 52, 64)
        for x, y in ((6, 78), (82, 78), (96, 78), (89, 60)):
            place(sheet, cut(CASTLE, 41, 107, 14, 19, 1), x, y)


def backdrop(sheet, y, t):
    """A far picture and a near one with a clear sky. They repeat after FAR and NEAR pixels."""
    sheet.area(0, y, 512, 240)
    if t == 0:
        place(sheet, cut("ansimuz/sunny-land-back", 0, 0, 384, 240))
    elif t == 1:
        sheet.rect(0, 0, 512, 240, "131a33")
        rock = tint(cut("buch/cave", 66, 32, 254, 64, 1), CAVE)
        for change, low, hang in ((lambda r, g, b: (r * .22 + 16, g * .22 + 22, b * .3 + 42), 118, 28), (lambda r, g, b: (r * .4 + 14, g * .4 + 20, b * .5 + 38), 150, 0)):
            faint = tint(rock, change)
            for x in (-60, 194, 448) if hang else (0, 254):
                place(sheet, faint, x, low)
                place(sheet, faint.transpose(Image.Transpose.ROTATE_180), x + 90, hang)
                place(sheet, faint.transpose(Image.Transpose.ROTATE_180), x - 164, hang)
            sheet.rect(0, low + 62, 512, 240, faint.getpixel((130, 60))[:3])
            sheet.rect(0, 0, 512, hang + 2, faint.getpixel((130, 60))[:3])
    else:
        sheet.area(0, y, 384, 240)
        sheet.bands(["23254a", "332f63", "4a3f7d", "65508f"], 240)
        for x in (0, 192):
            place(sheet, tint(cut(CASTLE, 32, 192, 192, 128, 1), lambda r, g, b: (r + 8, g + 6, b + 12)), x, 84 if x else 60)
        dark = cut(CASTLE, 100, 230, unit=1).getpixel((0, 0))[:3]
        sheet.rect(0, 186, 384, 54, tuple(v + k for v, k in zip(dark, (8, 6, 12))))
    sheet.area(0, y + 240, 512, 112)
    if t == 0:
        for x in (0, 176):
            place(sheet, cut("ansimuz/sunny-land-middle", 0, 0, 176, 112), x, 0)
        sheet.rect(0, 100, 352, 12, cut("ansimuz/sunny-land-middle", 60, 200, unit=1).getpixel((0, 0))[:3])
    elif t == 1:
        rock = tint(cut("buch/cave", 66, 32, 254, 64, 1), CAVE)
        rock = tint(rock, lambda r, g, b: (r * .7 + 8, g * .7 + 10, b * .75 + 22))
        place(sheet, rock, 0, 44)
        sheet.rect(0, 106, 254, 6, rock.getpixel((130, 60))[:3])
    else:
        dim = lambda r, g, b: (r * .62 + 4, g * .62 + 2, b * .62 + 10)
        for x in (0, 192):
            for part, spot in (((64, 192, 128, 18), (x, 2)), ((64, 192, 64, 18), (x + 128, 2)), ((256, 192, 192, 96), (x, 18))):
                place(sheet, tint(cut(CASTLE, *part, 1), dim), *spot)


def sprites(sheet, y):
    """One row of 16-pixel cells, then the large pictures."""
    for i in range(4):
        cat(sheet.area(i * 16, y, 16, 16), 0, 0, i)
        cat(sheet.area(64 + i * 16, y, 16, 16), 0, 0, i, True)
        wide = (11, 7, 3, 7)[i]  # 8..11 a coin that turns
        place(sheet.area(128 + i * 16, y, 16, 16), COIN.resize((wide, 11), Image.Resampling.NEAREST), 8 - (wide + 1) // 2, 3)
        sheet.outline(0, 0, 16, 16, "7a3f2a")
    for i in range(2):  # 12, 13 star
        sheet.area(192 + i * 16, y, 16, 16)
        star = cut("ansimuz/sunny-land-enemy-deadth", 167, 21, unit=1)
        for x in range(16):
            for y in range(16):
                r, g, b, a = star.getpixel((x, y))
                if a and r > b * 1.4:
                    sheet.dot(x, y, mix((r, g, b), "ffffff", .4 * i))
        sheet.outline(0, 0, 16, 16, "7a3f2a")
    for i in range(2):  # 18, 19 a mushroom that bounces
        sheet.area(288 + i * 16, y, 16, 16)
        cap = cut(PROPS, 96, 116, 11, 12, 1).resize((16, 10 + 6 * i), Image.Resampling.NEAREST)
        place(sheet, cap, 0, 6 - 6 * i)
    place(sheet.area(320, y, 16, 16), pack("kenney/platformer/heart").crop((1, 3, 20, 19)).resize((14, 12), Image.Resampling.BOX), 1, 2)  # 20 heart
    for i in range(3):  # 21..23 sparks
        place(sheet.area(336 + i * 16, y, 16, 16), cut("ansimuz/sunny-land-enemy-deadth", 40 * (1 + 2 * i), 0, 40, 41, 1).resize((16, 16), Image.Resampling.NEAREST))
    # 24, 26-27: crumbling and moving platforms, the second two cells wide
    place(sheet.area(384, y, 16, 16), cut(PROPS, 208, 191, unit=1))
    place(sheet.area(416, y, 32, 16), tint(cut(PROPS, 256, 191, 32, 16, 1), lambda r, g, b: (r * 1.15, g * 1.15, b * .9)))
    for t in range(3):
        big(sheet, t)
    tower(sheet, 336, BELOW)
    for i in range(2):  # flag, gray until it is reached
        sheet.area(384 + i * 32, BELOW, 32, 48)
        flag = pack(f"kenney/platformer/flag_green_{i + 1}")
        place(sheet, flag if i else tint(flag, lambda r, g, b: ((r + g + b) / 3,) * 3), 2, 4)
        pole = flag.crop((0, 18, 3, 19)).resize((3, 23), Image.Resampling.NEAREST)
        place(sheet, pole, 2, 25)
        sheet.outline(0, 0, 32, 48, "2a2338")
    for i in range(6):  # opossum, to the left and to the right
        walk = cut("ansimuz/sunny-land-oposum", i * 36, 0, 36, 28, 1)
        place(sheet.area(i * 36, BELOW + 96, 36, 28), walk)
        place(sheet.area(i * 36, BELOW + 124, 36, 28), walk.transpose(Image.Transpose.FLIP_LEFT_RIGHT))
    for i in range(4):
        place(sheet.area(216 + i * 40, BELOW + 96, 40, 41), cut("ansimuz/sunny-land-eagle-attack", i * 40, 0, 40, 41, 1))


def art():
    sheet = Sheet(512, BELOW + 160, 203)
    for t in range(3):
        tiles(sheet, t)
        backdrop(sheet, 192 + t * 352, t)
    sprites(sheet, 96)
    sheet.save("jump")


def level(screens, theme, name):
    blocks = [[line for line in text.split()] for text in screens]
    tall = max(map(len, blocks))
    grid = [""] * tall
    for block in blocks:
        wide = max(map(len, block))
        # A cave keeps its roof above a short screen, and other levels their sky.
        top = block[0].ljust(wide, ".") if theme == 1 else "." * wide
        block = [top] * (tall - len(block)) + [line.ljust(wide, line[-1] if line[-1] in "#^" else ".") for line in block]
        grid = [a + b for a, b in zip(grid, block)]
    wide = len(grid[0])
    at = lambda c, r: grid[min(r, tall - 1)][c] if 0 <= c < wide and r >= 0 else "#" if theme == 1 or r >= 0 else "."
    find = lambda mark: [(c, r) for c in range(wide) for r in range(tall) if grid[r][c] == mark]
    feet = lambda mark: [[c * 16 + 8, r * 16 + 16] for c, r in find(mark)]
    movers = []
    for c, r in find("m"):
        movers.append([c * 16 + 16, r * 16, (c + grid[r][c:].index("n")) * 16 + 16, r * 16] if "n" in grid[r][c:] else
                      [c * 16 + 16, r * 16, *next(([x * 16 + 16, y * 16] for x, y in find("n") if abs(y - r) < 2))])
    for c, r in find("v"):
        movers.append([c * 16 + 16, r * 16, c * 16 + 16, next(y for x, y in find("w") if x == c) * 16])
    walks = []
    for c, r in find("s"):
        a = b = c
        while at(a - 1, r) not in "#=" and at(a - 1, r + 1) == "#":
            a -= 1
        while at(b + 1, r) not in "#=" and at(b + 1, r + 1) == "#":
            b += 1
        a, b = max(a, c - 5), min(b, c + 5)
        walks.append([a * 16 + 8, b * 16 + 8, r * 16 + 16])
    mask = lambda marks: [sum(1 << r for r in range(tall) if grid[r][c] in marks) for c in range(wide)]
    # The tile rows go on below the map, for tall screens.
    rows, decor = [], []
    for r in range(-24 if theme == 1 else 0, tall + 12):
        row = []
        for c in range(wide):
            mark = at(c, r)
            base_id = 1 + theme * 2 * COLUMNS
            if mark == "#":
                edges = sum(bit for bit, (x, y) in ((1, (c, r - 1)), (2, (c, r + 1)), (4, (c - 1, r)), (8, (c + 1, r))) if at(x, y) != "#")
                row.append(225 + edges + c % 2 * 16 + r % 2 * 32 if theme == 2 else base_id + (edges or [0, 16, 0, 17, 0, 18, 0][(c * 3 + r * 5) % 7]))
            elif mark == "=":
                row.append(base_id + COLUMNS + (0 if at(c - 1, r) != "=" else 2 if at(c + 1, r) != "=" else 1))
            elif mark == "^":
                row.append(base_id + COLUMNS + 3 if r < tall else 225 + c % 2 * 16 + r % 2 * 32 if theme == 2 else base_id)
            elif mark == "f":
                row.append(base_id + COLUMNS + 4 + c % 3)
            else:
                row.append(0)
        rows.append(row)
    return {"name": name, "theme": theme, "wide": wide, "tall": tall, "solid": mask("#"), "thin": mask("="),
            "spikes": mask("^"), "start": feet("@")[0], "goal": feet("G")[0], "coins": feet("o"), "stars": feet("*"),
            "hearts": feet("h"), "springs": feet("S"), "crumbles": [[c * 16 + 8, r * 16] for c, r in find("%")],
            "movers": movers, "slimes": walks, "bats": feet("b"), "flags": feet("C"), "trees": feet("t")}, rows


def build():
    art()
    levels, rows, first = [], [], 0
    for screens, name in ((MEADOW, "Meadow Rise"), (HOLLOW, "Crystal Hollow"), (KEEP, "Storm Keep")):
        data, tiles_ = level(screens, len(levels), name)
        # All maps share one tile layer, far enough apart for the tallest screens.
        above = len(tiles_) - data["tall"] - 12
        first = 64 * len(levels)
        rows += [[]] * (first - above - len(rows)) + tiles_
        levels.append({**data, "row": first})
        assert len(data["stars"]) == 3, name
        for x, y in [data["start"], data["goal"], *data["flags"], *data["springs"], *data["trees"]]:
            assert data["solid"][x // 16] >> y // 16 & 1, (name, "nothing stands under", x, y)
    wide = max(len(r) for r in rows)
    rows = [r + [0] * (wide - len(r)) for r in rows]
    scene = base("jump", "cloudstep", "Cloudstep", "Reach the tower", "Move • Jump, hold for higher",
                 sounds=["hop", "boing", "oops", "coin-sound", "light-sound", "splat"], levels=levels)
    scene["atlas"] = "jump-art"
    scene["tilemap"] = {"tile_size": [16, 16], "cell_size": [16, 16], "chunk_size": 16,
                        "layers": [tilemap(16, 16, wide, rows, phase="foreground")]}
    write_scene("jump", scene)
    print("cloudstep", [(d["wide"], d["tall"], len(d["coins"]), len(d["slimes"]) + len(d["bats"])) for d in levels])


if __name__ == "__main__":
    build()
