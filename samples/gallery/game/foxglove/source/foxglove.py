"""Paint the world of Foxglove: a village, a forest, a lake, a ruin and a tower."""
from collections import deque
from functools import lru_cache
import math
import random

from pathlib import Path as _GalleryPath
import sys as _gallery_sys
_gallery_sys.path.insert(0, str(_GalleryPath(__file__).resolve().parents[2] / "shared/source"))
from PIL import Image

from packs import cut, pack, place, tint, tower
from pixels import Sheet, base, cat, tilemap, write_scene

T, COLUMNS = 16, 32
WIDE, DEEP = 80, 56
# s slime  r red slime  m bat  a seed thrower  k guard  K the king  b bush  H chest with a heart
# x y z the green, blue and red keys  X Y Z their gates  S shrine  o gem  G tower door  @ start
RUIN = """
###########ZZ###########
#______#________#______#
#_z__m_#__k__k__#_m__H_#
#______#________#______#
###__###________###__###
#__k___#___##___#___k__#
#______#_o_##_o_#______#
#_a__________________a_#
#______#_o_##_o_#______#
#______#___##___#______#
####__###______###__####
#______________________#
#__m__##___k____##__m__#
#__o__##________##__o__#
#____________S_________#
###########__###########
""".split()
rng = random.Random(5)
grid = [["T"] * WIDE for _ in range(DEEP)]


def put(c, r, mark):
    grid[r][c] = mark


def glade(cx, cy, rx, ry, mark=".", over="T"):
    """A clearing with an uneven edge."""
    phase = rng.random() * 6
    for r in range(DEEP):
        for c in range(WIDE):
            a = math.atan2(r - cy, c - cx)
            size = 1 + .13 * math.sin(3 * a + phase) + .08 * math.sin(5 * a + 2 * phase)
            if math.hypot((c - cx) / rx, (r - cy) / ry) < size and 1 < c < WIDE - 2 and 1 < r < DEEP - 2 and grid[r][c] in over:
                put(c, r, mark)


def road(*points, mark=",", over="T.", width=2):
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        steps = max(abs(x1 - x0), abs(y1 - y0)) * 2 or 1
        for i in range(steps + 1):
            x, y = round(x0 + (x1 - x0) * i / steps), round(y0 + (y1 - y0) * i / steps)
            for dx in range(width):
                for dy in range(width):
                    if grid[y + dy][x + dx] in over:
                        put(x + dx, y + dy, mark)


def world():
    glade(40, 46, 11, 6)                                  # village
    for spot in ((21, 45, 7, 5), (10, 36, 6, 5), (19, 25, 8, 5), (8, 21, 4, 3), (6, 48, 4, 3)):
        glade(*spot)                                      # forest
    glade(66, 37, 13, 13)                                 # shores of the lake
    glade(66, 36, 9.4, 8.4, "~", ".")
    glade(66, 36, 4, 3, ".", "~")
    glade(73, 40, 2, 2, ".", "~")
    glade(41, 8, 12, 5)                                   # court of the king
    road((40, 46), (30, 46), (21, 45), (14, 42), (10, 37), (12, 30), (19, 25))
    road((19, 25), (12, 22), (8, 21), over="T")
    road((14, 47), (8, 48), over="T")
    road((40, 46), (54, 45), (59, 47), (66, 47))
    road((66, 47), (75, 43), (76, 34), (72, 26), (62, 25), (56, 32), (56, 40), (59, 47), over="T.~")
    road((66, 47), (66, 38), mark="=", over="~")
    road((68, 36), (72, 40), mark="=", over="~", width=1)
    road((69, 36), (72, 36), (72, 40), mark="=", over="~", width=1)
    road((40, 45), (40, 31))
    for r, row in enumerate(RUIN):
        for c, mark in enumerate(row):
            put(29 + c, 15 + r, mark)
    road((40, 14), (40, 8))
    for c in (40, 41):
        put(c, 36, "Y")
    for r in (45, 46):
        put(52, r, "X")
        for c in (51, 53):
            put(c, r, ",")
    for r in range(38, 54):
        if grid[r][52] in ".,":
            put(52, r, "T")
    for c in range(30, 52):
        if grid[36][c] in ".,":
            put(c, 36, "T")
    for c, r in ((12, 47), (12, 48), (11, 47), (11, 48), (13, 22), (13, 23), (14, 22), (14, 23)):
        if grid[r][c] in ".,":
            put(c, r, "b")
    for c, r in ((34, 47), (45, 43)):                     # houses, three cells wide and two deep
        for x in range(3):
            for y in range(2):
                put(c + x, r + y, "W")
    things = {
        "@": [(40, 47)], "S": [(36, 44), (14, 34), (60, 44), (38, 13)], "x": [(19, 24)], "y": [(66, 35)], "G": [(41, 4)], "K": [(41, 8)],
        "s": [(26, 45), (22, 43), (19, 47), (17, 44), (9, 35), (12, 38), (7, 37), (16, 25), (22, 24), (20, 27), (24, 26), (57, 36), (75, 38)],
        "r": [(9, 33), (15, 22), (23, 22), (62, 26), (70, 26), (66, 48), (75, 31)],
        "m": [(11, 31), (8, 20), (5, 47), (57, 30), (73, 28)],
        "a": [(64, 34), (69, 38), (56, 34), (68, 24), (74, 45)],
        "H": [(5, 49), (6, 20), (74, 41)],
        "o": [(33, 48), (46, 43), (47, 49), (7, 47), (5, 46), (8, 50), (21, 41), (24, 48), (6, 34), (12, 35), (15, 27), (26, 23), (9, 22), (59, 42), (63, 24), (76, 37), (67, 34), (72, 41), (64, 49)],
        "b": [(32, 43), (33, 43), (45, 49), (46, 50), (18, 42), (25, 47), (17, 48), (6, 39), (13, 34), (8, 39), (13, 26), (25, 28), (21, 21), (61, 48), (57, 42), (71, 25), (74, 33), (33, 9), (49, 8), (47, 11)],
    }
    placed = {}
    for mark, spots in things.items():
        for c, r in spots:
            # Move to the nearest open cell of dry ground, so a changed edge never hides a thing.
            near = sorted(((x, y) for x in range(WIDE) for y in range(DEEP) if grid[y][x] in ".,_" and (x, y) not in placed),
                          key=lambda p: math.dist(p, (c, r)))[0]
            assert math.dist(near, (c, r)) < 4, (mark, c, r)
            placed[near] = mark
    for r in range(DEEP):
        for c in range(WIDE):
            if grid[r][c] not in ".,_#T~=bXYZW":
                placed[c, r] = grid[r][c]
                put(c, r, "_")
    for (c, r), mark in list(placed.items()):
        if mark == "b":
            put(c, r, "b")
            del placed[c, r]
    return placed


def check(placed):
    """Walk the world with the keys in order and count what each gate protects."""
    start = next(k for k, v in placed.items() if v == "@")
    opened, seen = set("b"), set()
    for key, gate in (("x", "X"), ("y", "Y"), ("z", "Z"), ("G", "")):
        seen, queue = {start}, deque([start])
        while queue:
            c, r = queue.popleft()
            for x, y in ((c + 1, r), (c - 1, r), (c, r + 1), (c, r - 1)):
                if (x, y) not in seen and (grid[y][x] in ".,_=" or grid[y][x] in opened):
                    seen.add((x, y))
                    queue.append((x, y))
        found = {v for k, v in placed.items() if k in seen}
        assert key in found, f"key {key} is out of reach"
        assert not gate or chr(ord(key) + 1) not in found and "G" not in found, f"gate {gate} can be bypassed"
        opened.add(gate)
    assert all(k in seen for k in placed), [k for k in placed if k not in seen]


TOWN, TINY = "kenney/tiny-town", "kenney/tiny-dungeon"
FIRST = 18 * COLUMNS  # tiles 0..31 can change during play, and the painted world starts here
LINE, WOOD, PALE = (63, 38, 49), (191, 107, 69), (234, 165, 108)


@lru_cache(None)
def quarters(near, wet, seed=0):
    """A tile of dirt or water built from its four quarters. `near` tells which of the 3 x 3 cells around it match."""
    around = lambda dx, dy: near[4 + dx + 3 * dy]
    out = Image.new("RGBA", (T, T))
    for i, (dx, dy) in enumerate(((-1, -1), (1, -1), (-1, 1), (1, 1))):
        side, end, corner = around(dx, 0), around(0, dy), around(dx, dy)
        x, y = i % 2 * 8, i // 2 * 8
        if side and end and not corner:
            tile = cut(TOWN, (3, 4, 6, 5)[i], 3)
        else:
            tile = cut(TOWN, 1 if side else 1 + dx, 2 if end else 2 + dy)
            if side and end and seed % 3:
                tile = Image.new("RGBA", (T, T), cut(TOWN, 1, 2).getpixel((8, 8)))
        out.paste(tile.crop((x, y, x + 8, y + 8)), (x, y))
    return water(out) if wet else out


def water(image):
    """The same shore with water instead of dirt."""
    def change(r, g, b):
        if g > r:
            return r, g, b
        return (143, 211, 240) if r > 245 else (62, 137, 200) if r < 225 else (79, 164, 222)
    return tint(image, change)


@lru_cache(None)
def grass_tile(seed):
    return cut(TOWN, {3: 1, 8: 1, 12: 1, 6: 2}.get(seed, 0), 0)


@lru_cache(None)
def floor_tile(seed=0):
    out = cut(TINY, *{4: (1, 4), 7: (6, 3), 11: (1, 4)}.get(seed, (0, 4)))
    return tint(out, lambda r, g, b: (r * .45 + 80, g * .5 + 92, b * .5 + 100))


@lru_cache(None)
def planks(near, upright):
    """Boards across the way, with a rail on every side that has water."""
    out = Image.new("RGBA", (T, T), PALE)
    around = lambda dx, dy: near[4 + dx + 3 * dy] if upright else near[4 + dy + 3 * dx]
    for y in range(T):
        for x in range(T):
            if y % 4 == 3:
                out.putpixel((x, y), WOOD)
            if x < 2 and not around(-1, 0) or x > 13 and not around(1, 0) or y < 1 and not around(0, -1) or y > 14 and not around(0, 1):
                out.putpixel((x, y), LINE)
    return out if upright else out.transpose(Image.Transpose.TRANSPOSE)


@lru_cache(None)
def wall(near, seed):
    """Bricks where the wall ends below, and its top everywhere else, with an outline."""
    around = lambda dx, dy: near[4 + dx + 3 * dy]
    if not around(0, 1):
        out = cut(TINY, 5 if seed == 9 else 4, 2 if seed == 9 else 3)
        out.paste((192, 203, 220), (0, 0, T, 3))
        out.paste((38, 43, 68), (0, 15, T, 16))
    else:
        out = Image.new("RGBA", (T, T), (139, 155, 180))
        for x, y in ((3, 4), (4, 4), (10, 9), (11, 9), (6, 13)) if seed % 3 == 0 else ():
            out.putpixel((x, y), (90, 105, 136))
    for a, b, box, light in ((-1, 0, (0, 0, 1, T), (1, 0, 3, T)), (1, 0, (15, 0, 16, T), (13, 0, 15, T)), (0, -1, (0, 0, T, 1), (0, 1, T, 3))):
        if not around(a, b):
            if around(0, 1):
                out.paste((192, 203, 220), light)
            out.paste((38, 43, 68), box)
    return out


def painted(side, above, placed):
    """The whole world as one picture, and the tree tops that hang over open ground as another."""
    at = lambda c, r: grid[r][c] if 0 <= c < WIDE and 0 <= r < DEEP else "T"
    size = ((WIDE + 2 * side) * T, (DEEP + 2 * above) * T)
    ground, crowns = Image.new("RGBA", size), Image.new("RGBA", size)
    ruin = lambda c, r: 29 <= c < 53 and 15 <= r < 31

    def kind(c, r):
        mark = at(c, r)
        if mark == "_" and not ruin(c, r):  # the cell below a thing looks like the ground around it
            near = [at(x, y) for x, y in ((c + 1, r), (c - 1, r), (c, r + 1), (c, r - 1))]
            return "," if near.count(",") > 1 else "."
        return mark
    shade = tint(cut(TOWN, 0, 0), lambda r, g, b: (r * .5, g * .62, b * .62))
    dark = lambda r, g, b: (r * .72, g * .86, b * .92) if g > r else (r, g, b)
    green, small = cut(TOWN, 4, 0, 16, 32), cut(TOWN, 4, 2)
    woods = [green, tint(green, dark), tint(green, dark), cut(TOWN, 3, 0, 16, 32)]
    trees = []
    for r in range(-above, DEEP + above):
        for c in range(-side, WIDE + side):
            mark, seed = kind(c, r), (c * 7 + r * 13 + c * r) % 17
            x, y = (c + side) * T, (r + above) * T
            around = lambda same: tuple(kind(c + dx, r + dy) in same for dy in (-1, 0, 1) for dx in (-1, 0, 1))
            if mark == ",":
                tile = quarters(around(",XYZ_="), False, seed % 3)
            elif mark == "~":
                tile = quarters(around("~="), True, seed % 3)
            elif mark == "=":
                tile = planks(around("=,."), "=" in (at(c, r - 1), at(c, r + 1)))
            elif mark in "_XYZ":
                tile = floor_tile(seed)
            elif mark == "#":
                tile = wall(around("#"), seed)
            elif mark == "T":
                tile = shade
                shift = 8 if r % 2 and at(c + 1, r) == "T" else 0
                hides = (c, r - 1) in placed or at(c, r - 1) in "XYZ" or shift and (c + 1, r - 1) in placed
                trees.append((c, r, shift, small if hides or r % 2 and not shift else woods[seed % 3 if seed != 5 else 3]))
            else:
                tile = grass_tile(seed)
            ground.paste(tile, (x, y))
    for c, r, shift, tree in trees:
        x, y = (c + side) * T + shift, (r + above + 1) * T - tree.height
        for i in range(0, T, 8):
            for j in range(0, tree.height, T):
                if x + i < size[0] and y + j >= 0:
                    open_ = at((x + i) // T - side, (y + j) // T - above) != "T"
                    (crowns if open_ else ground).alpha_composite(tree.crop((i, j, i + 8, j + T)), (x + i, y + j))
    return ground, crowns


def art(side, above, placed):
    ground, crowns = painted(side, above, placed)
    numbers, rows = {}, []
    for picture in (ground, crowns):
        lines = []
        for y in range(0, picture.height, T):
            line = []
            for x in range(0, picture.width, T):
                tile = picture.crop((x, y, x + T, y + T))
                key = tile.tobytes()
                line.append(numbers.setdefault(key, (len(numbers), tile))[0] + FIRST + 1 if tile.getbbox() else 0)
            lines.append(line)
        rows.append(lines)
    sheet = Sheet(COLUMNS * T, 288 + (len(numbers) + COLUMNS - 1) // COLUMNS * T, 11)
    at = lambda i: sheet.area(i % COLUMNS * T, i // COLUMNS * T, T, T)
    for n, tile in numbers.values():
        place(at(FIRST + n), tile)
    # Tiles that change during play: a bush and what is left of it, the floor below a gate, and the gates.
    place(at(12), grass_tile(0))
    place(sheet, cut(TOWN, 5, 0))
    place(at(13), grass_tile(0))
    place(sheet, cut(TOWN, 5, 1).resize((12, 10), Image.Resampling.NEAREST), 2, 6)
    place(at(14), floor_tile())
    for i, colour in enumerate(((.45, 1.3, .5), (.5, .9, 1.9), (1.6, .5, .45))):
        place(at(19 + i), floor_tile())
        metal = lambda r, g, b: tuple(max(r, g, b) * k * .75 for k in colour) if max(r, g, b) > 100 else (r, g, b)
        place(sheet, tint(cut(TINY, 5, 3), metal))
    sprites(sheet)
    sheet.save("quest")
    return rows


def sprites(sheet):
    cell = lambda i, y=96: sheet.area(i * 16, y, 16, 16)
    for i in range(2):  # 0..7 cat: down, up, right, left
        cat(cell(i), 0, 0, i)
        cat(cell(2 + i), 0, 0, 4 + i)
        cat(cell(4 + i), 0, 0, 0 if i == 0 else 2)
        cat(cell(6 + i), 0, 0, 0 if i == 0 else 2, True)
    tiny = lambda c, r: cut(TINY, c, r)
    red = lambda r, g, b: (g, r * .9 + 20, b * .5) if g > r + 30 else (r, g, b)
    for i in range(2):
        jelly = tiny(0, 9)
        if i:
            jelly = jelly.crop((0, 2, 16, 14)).resize((16, 10), Image.Resampling.NEAREST)
        place(cell(8 + i), jelly, 0, 5 * i)
        place(cell(10 + i), tint(jelly, red), 0, 5 * i)
        wings = tiny(0, 10)
        place(cell(12 + i), wings.resize((16, 11), Image.Resampling.NEAREST) if i else wings, 0, 4 * i)
        guard = tiny(0, 8)
        place(cell(16 + i), guard.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if i else guard, 0, 0)
        # The seed thrower is a small tree with eyes.
        face = cell(14 + i)
        place(face, cut(TOWN, 3, 2))
        for x in (5, 9):
            face.rect(x, 7, 2, 2 if i else 3, (255, 255, 255))
            face.rect(x + (0 if i else 1), 8, 1, 1, LINE)
        if i:
            face.rect(6, 11, 4, 2, LINE)
    colours = ((.45, 1.15, .5), (.4, .8, 1.3), (1.3, .45, .4))
    for i, colour in enumerate(colours):  # 18..20 keys
        bright = lambda r, g, b: tuple(max(r, g, b) * k for k in colour) if max(r, g, b) > 50 else (r, g, b)
        place(cell(18 + i), tint(pack("aroachifoundonmypillow/key1"), bright))
    for i in range(2):  # 21, 22 gem
        place(cell(21 + i), tint(cut("ansimuz/sunny-land-gem", i * 30, 0, 15, 13, 1), lambda r, g, b: (g * .7, r * .5 + b * .5, b)), 0, 1)
    place(cell(23), pack("kenney/platformer/heart").crop((1, 2, 20, 19)).resize((14, 13), Image.Resampling.BOX), 1, 1)
    seed = cell(24)
    for x in range(16):
        for y in range(16):
            if math.hypot(x - 7.5, y - 7.5) < 4.6:
                seed.dot(x, y, PALE if math.hypot(x - 7.5, y - 7.5) < 3.4 else LINE)
    seed.rect(6, 6, 2, 2, (255, 230, 180))
    for i in range(2):
        place(cell(25 + i), tiny(5 + 2 * i, 7))  # 25, 26 chest
        stone = tiny(2, 6)
        place(cell(27 + i), tint(stone, lambda r, g, b: (r * .55, g * 1.1 + 20, b * 1.15 + 20)) if i else stone)  # 27, 28 shrine
    for i in range(3):  # 29..31 puff
        place(cell(29 + i), cut("ansimuz/sunny-land-enemy-deadth", 40 * (1 + 2 * i), 0, 40, 41, 1).resize((16, 16), Image.Resampling.NEAREST))
    for way in range(4):  # sword strokes, 24 x 24: down, up, right, left
        stroke = sheet.area(way * 24, 112, 24, 24)
        for x in range(24):
            for y in range(24):
                a, b = x - 11.5, y - 11.5
                ahead, across = ((b, a), (-b, a), (a, b), (-a, b))[way]
                far, lean = math.hypot(ahead + 9, across), math.atan2(across, ahead + 9)
                if abs(lean) < .95 and 18 - 5 * math.cos(lean * 1.6) < far < 18:
                    stroke.dot(x, y, (255, 255, 255) if far > 16.5 else (192, 203, 220) if far > 15 else (139, 155, 180))
    for i in range(2):  # the king of the frogs, 48 x 40
        sheet.area(96 + i * 48, 112, 48, 40)
        place(sheet, cut("ansimuz/sunny-land-frog-idle", 0, 0, 35, 32, 1), 6, 8 + i)
    for i in range(2):  # houses of wood and of stone, 48 x 48
        house = sheet.area(192 + i * 48, 112, 48, 48)
        for c in range(3):
            for r in range(2):
                place(house, cut(TOWN, (4 - 4 * i) + c, 4 + r), c * 16, r * 16)
            place(house, cut(TOWN, 4 * i + (0, 2, 3)[c], (6, 7, 6)[c]), c * 16, 32)
        for r in range(32):
            house.dot(47, r, LINE)
        place(house, cut(TOWN, 3 + 4 * (1 - i), 4), 28, 4)
    tower(sheet, 0, 192)


def build():
    placed = world()
    check(placed)
    side, above = 16, 22
    ground, crowns = art(side, above, placed)
    # Bushes and gates keep their own tiles, because the game replaces them.
    for r in range(DEEP):
        for c in range(WIDE):
            if grid[r][c] in "bXYZ":
                ground[r + above][c + side] = {"b": 13, "X": 20, "Y": 21, "Z": 22}[grid[r][c]]
    mask = lambda marks: [sum(1 << r for r in range(DEEP) if grid[r][c] in marks) for c in range(WIDE)]
    spots = lambda mark: [[c * T + 8, r * T + 8] for (c, r), v in sorted(placed.items()) if v == mark]
    kinds = {"s": "slime", "r": "ember", "m": "bat", "a": "seeder", "k": "guard", "K": "king"}
    foes = [{"kind": kinds[v], "x": c * T + 8, "y": r * T + 8} for (c, r), v in sorted(placed.items()) if v in kinds]
    level = {
        "name": "Find the green key in the forest", "wide": WIDE, "tall": DEEP, "margin": [side, above],
        "solid": mask("T~#WXYZb"), "high": mask("T#WXYZ"), "bushes": mask("b"),
        "gates": [[[c, r] for r in range(DEEP) for c in range(WIDE) if grid[r][c] == g] for g in "XYZ"],
        "start": spots("@")[0], "goal": spots("G")[0], "keys": [spots(k)[0] for k in "xyz"], "chests": spots("H"),
        "shrines": spots("S"), "gems": spots("o"), "houses": [[34 * T, 46 * T], [45 * T, 42 * T]], "foes": foes,
    }
    scene = base("quest", "foxglove", "Foxglove", "Three keys, three gates, one king", "Move • Strike",
                 sounds=["splat", "oops", "coin-sound", "light-sound", "door", "throw", "boom", "wood", "swing", "key-ring"], levels=[level])
    scene["atlas"] = "quest-art"
    scene["tilemap"] = {"tile_size": [T, T], "cell_size": [T, T], "chunk_size": 16,
                        "layers": [tilemap(T, T, WIDE + 2 * side, ground), tilemap(T, T, WIDE + 2 * side, crowns, phase="foreground", id="crowns")]}
    write_scene("quest", scene)
    print("foxglove", len(foes), "enemies")
    return grid


if __name__ == "__main__":
    for row in build():
        print("".join(row))
