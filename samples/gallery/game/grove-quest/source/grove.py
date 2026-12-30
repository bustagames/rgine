"""Build the three chapters of Grove Quest from text maps: the land, its foes and the scenes."""
import math
import random
import sys

from pathlib import Path as _GalleryPath
import sys as _gallery_sys
_gallery_sys.path.insert(0, str(_GalleryPath(__file__).resolve().parents[2] / "shared/source"))
from pixels import GAME, base, write_scene

from ground import tile  # noqa: E402
from kit import light, paint, part, leafy, spun  # noqa: E402
from shapes import Mesh, linear, shade  # noqa: E402

# A cell is two metres wide. # is a tree, W a wall, ~ water, = a bridge and , a path.
# Foes: s slime, r red slime, t spore thrower, K the Great Slime. Guardians b, B and D keep
# the keys 1, 2 and 3. @ start, S shrine, E the arch, c chest, o gem, h heart, X and Y gates.
SIZE = 2
CHAPTERS = [
    {"name": "Mushroom Grove", "seed": 3, "gates": {"X": [1]}, "sky": [[.3, .56, .72], [.62, .8, .66]],
     "grass": ("5aa84a", "66b452", "509a46"), "path": ("d8b070", "caa064"), "wall": ("9a94a4", "8a8496"), "trees": ("2a7a52", "348a58", "4a9a50"), "sun": (.62, .56, .42), "shade": (.5, .56, .62), "map": """
############################
######....#####.....########
####..s....###..s.t..####..#
###....o....#........###.c.#
###..s....s..s..o.s..s##.s.#
####....#####........###..##
#####..#######..s...####.###
#####..########....####..###
###......#####..#######.####
##..@..s..####.s#######.####
##....S...,,,,,,,,,X,,,.####
###.........##,.....##,,.###
####..h...###.,o.s..s##,E.##
######..#####...s..b.##...##
#############....t..####..##
############################"""},
    {"name": "Sunken Ruins", "seed": 5, "gates": {"X": [1], "Y": [2]}, "sky": [[.24, .42, .6], [.7, .74, .7]],
     "grass": ("7a9a5a", "86a662", "6c8c52"), "path": ("c8b898", "b8a888"), "wall": ("b0a890", "9c947e"), "trees": ("4a7a4a", "6a8a4a", "3a6a4a"), "sun": (.62, .56, .46), "shade": (.5, .54, .62), "map": """
##############################
####WWWWWWWWWWWW###~~~~~######
####W....W.....W##~~...~~~####
####W.s..W..t..W##~..c..~~~###
####W..s...r...W##~~.o..==s###
####W..B.W..r..W###~~~~~~..s##
####W....W..o..W####~~~~~...##
####WWWWWWWXXWWW#..s.~~~=..###
#####......,,.####....~~=~####
###....o..s,,..,r,....~~=~~###
##..@......,,,,,,,..o..~=~~~##
##...S....,,,,,,...t...,,,..##
###...s..,,###.....r.s..,..b##
####..s..,,##########,,,,..s##
#####....,,Y,...h.####......##
#######..#####..,....####h.###
########o#####..E...##########
##############################"""},
    {"name": "Slime Keep", "seed": 7, "gates": {"X": [1], "Y": [2, 3]}, "sky": [[.12, .1, .26], [.42, .3, .46]],
     "grass": ("4a6a62", "54766a", "425e58"), "path": ("a89ab0", "988aa4"), "wall": ("7a7090", "6a6082"), "trees": ("2a4a5a", "345a62", "3a4a6a"), "sun": (.56, .5, .52), "shade": (.5, .48, .62), "map": """
##############################
#WWWWWWWWWWWWWWWWWWWWWWWWWWWW#
#W....r.W..........W.s......W#
#W..t...W....E.....W...t....W#
#W......W..........W........W#
#W.s..B.W....K.....W..r..s..W#
#W......W..........W........W#
#W..r...W..........W...D....W#
#W......W....,.....W........W#
#WWW..WWWWWWYYWWWWWWWW..WWWWW#
#W.....s....,,......r.......W#
#W..o.......,,........o.....W#
#W..s.WW....,,....WW....t...W#
#W.h..WW.s..,,..s.WW..c..h..W#
#W..........,S..............W#
#WWWWWWWWWWWXXWWWWWWWWWWWWWWW#
####....s...,,.r..s..#########
###..o..b...,,..t.....o.######
####........@,..........######
#########..........###########
##############################"""},
]
FOES = {"s": "slime", "r": "red", "t": "thrower", "b": "guard", "B": "guard", "D": "guard", "K": "king"}


def check(rows, gates, name):
    """Every guardian must be in reach before the gates that its key opens."""
    at = {(c, r): v for r, row in enumerate(rows) for c, v in enumerate(row)}
    keys, seen = set(), set()
    while True:
        front = [next(p for p, v in at.items() if v == "@")]
        seen = set(front)
        while front:
            c, r = front.pop()
            for p in ((c + 1, r), (c - 1, r), (c, r + 1), (c, r - 1)):
                v = at.get(p, "#")
                if p not in seen and v not in "#W~" and (v not in gates or set(gates[v]) <= keys):
                    seen.add(p)
                    front.append(p)
        more = keys | {n for mark, n in (("b", 1), ("B", 2), ("D", 3)) if any(at[p] == mark for p in seen)}
        if not keys and more:
            assert not any(at[p] == "E" for p in seen), name
        if more == keys:
            break
        keys = more
    assert all(p in seen for p, v in at.items() if v not in "#W~"), (name, "out of reach", [p for p, v in at.items() if v not in "#W~" and p not in seen])


def chapter(number, spec):
    rows = spec["map"].split()
    wide, deep, rng = len(rows[0]), len(rows), random.Random(spec["seed"])
    assert all(len(r) == wide for r in rows), [len(r) for r in rows]
    check(rows, spec["gates"], spec["name"])
    at = lambda c, r: rows[r][c] if 0 <= c < wide and 0 <= r < deep else "#"
    mesh, middle = Mesh(), lambda c, r: ((c + .5) * SIZE, (r + .5) * SIZE)
    grass, path, wall = ([linear(v) for v in spec[k]] for k in ("grass", "path", "wall"))
    margin = 5
    paved = lambda c, r: at(c, r) in ",XYE@" or number == 2 and 0 < r < 15 and 0 < c < wide - 1
    # Bridges join the paths on both shores and stand in the river.
    trod, wet = lambda c, r: paved(c, r) or at(c, r) == "=", lambda c, r: at(c, r) in "~="

    def soil(color):
        """The grass, the water and the earth of the tiles in the colours of the chapter."""
        r, g, b = color
        return linear("3f92c8") if b > .9 else grass[0] if g > r else shade(path[0], r / .89)
    for r in range(-margin, deep + margin):
        for c in range(-margin, wide + margin):
            mark, x, z = at(c, r), c * SIZE, r * SIZE
            near = any(at(c + a, r + b) != "#" for a in (-1, 0, 1) for b in (-1, 0, 1))
            flat = lambda a, b, w, h, y, color: mesh.face([(a, y, b), (a + w, y, b), (a + w, y, b + h), (a, y, b + h)], color, (a, y - 9, b))
            if mark in "~=":
                mesh.add(tile("river", wet, c, r, SIZE, .45, soil).moved(x + 1, 0, z + 1))
                if rng.random() < .3:
                    flat(x + rng.uniform(.6, .8), z + 1, .6, .1, -.44, linear("9ad8f0"))
                if mark == "=":
                    along = at(c, r - 1) in "=,." and at(c, r + 1) in "=,."
                    plank = part("nature-kit", "bridge_center_wood", SIZE, lambda color: linear("c8925a") if light(color) > .7 else shade(linear("8a5a3a"), light(color) * 1.7))
                    mesh.add(plank.turned((0, 0, 0), y=0 if along else 90).moved(x + 1, -.34, z + 1))
            elif paved(c, r):
                mesh.add(tile("path", trod, c, r, SIZE, .05, soil).moved(x + 1, 0, z + 1))
                if mark in ".,sr" and rng.random() < .25:
                    stones = part("platformer-kit", "stones", rng.uniform(1.1, 1.6), paint(shade(path[1], .8), .2))
                    mesh.add(spun(stones, rng).moved(x + rng.uniform(.7, 1.3), -.05, z + rng.uniform(.7, 1.3)))
            else:
                mesh.add(part("nature-kit", "ground_grass", SIZE, soil).moved(x + 1, 0, z + 1))
            if mark == "W":
                # A square stone lies on every corner of a wall and on some of the others.
                stone = paint(wall[0], .5)
                block = part("castle-kit", "tower-square-base", (2.14, 2.1, 2.14), stone)
                hidden = lambda p: any(at(c + a, r + b) == "W" and all(q[0] * a + q[2] * b > .9 for q in p) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))
                mesh.add(block.without(hidden).moved(x + 1, 0, z + 1))
                corner = any(at(c + a, r) == "W" for a in (-1, 1)) and any(at(c, r + b) == "W" for b in (-1, 1))
                if corner or (c * 7 + r * 3) % 5 == 0:
                    mesh.add(part("castle-kit", "tower-square-base", (1.3, .5, 1.3), paint(shade(wall[0], 1.1), .5)).moved(x + 1, 2.1, z + 1))
            elif mark == "#" and (near or (c + r) % 2):  # half of the deep wood is enough
                px, pz = x + 1 + rng.uniform(-.3, .3), z + 1 + rng.uniform(-.3, .3)
                h, tint = rng.uniform(.85, 1.2), linear(rng.choice(spec["trees"]))
                # Trees below a clearing stay low, so that they never hide the cat.
                low = any(at(c, r - k) not in "#W" for k in (1, 2))
                leaves = leafy(shade(tint, .8))
                if low:  # a round crown on the ground is a bush
                    crown = part("nature-pack-3", rng.choice(("Bush1", "Bush3")), 1.9 * h, leaves)
                    tree = crown.without(lambda p: all(q[1] < .75 * h for q in p) and max(q[0] for q in p) - min(q[0] for q in p) < .5).moved(0, -.75 * h, 0)
                elif not near:
                    tree = part("tree-pack", rng.choice(("tree001", "tree002")), (1.35, h, 1.35), leaves).moved(0, -.5, 0)
                elif rng.random() < .4:
                    tree = part("tree-pack", rng.choice(("tree001", "tree002")), (.8 * h, .78 * h, .8 * h), leaves)
                else:
                    tree = part("nature-pack-3", rng.choice(("Bush1", "Bush3")), 2.5 * h, leaves)
                mesh.add(spun(tree, rng).moved(px, 0, pz))
            elif mark == "." and rng.random() < .5:
                px, pz = x + rng.uniform(.3, 1.7), z + rng.uniform(.3, 1.7)
                pick = rng.random()
                if pick < .25 and number < 2:
                    name, size, look = rng.choice(("mushroom_red", "mushroom_tan", "mushroom_redGroup")), 2.2, None
                elif pick < .65:
                    name, size, look = "grass_leafs", 1.9, leafy(shade(grass[1], 1.15))
                elif pick < .8:
                    name, size, look = "stone_smallB", rng.uniform(.9, 1.5), paint(wall[0], .85)
                else:
                    name, size, look = rng.choice(("flower_purpleA", "flower_redC")), 2, leafy(shade(grass[1], 1.2))
                mesh.add(spun(part("nature-kit", name, size, look), rng).moved(px, 0, pz))
    find = lambda mark: [(c, r) for r in range(deep) for c in range(wide) if rows[r][c] == mark]
    spots = lambda marks: [[float(v) for v in middle(*p)] for mark in marks for p in find(mark)]
    ex, ez = middle(*find("E")[0])
    for s in (-1, 1):
        mesh.add(part("nature-kit", "statue_column", (2.6, 2.7, 2.6), paint("f4e4c0", .85)).moved(ex + s * 1.15, 0, ez))
    mesh.add(part("platformer-kit", "block-moving", (3.4, 1.8, 1.1), paint("ffc23a", .55)).moved(ex, 2.65, ez))
    triangles = mesh.save("grove-quest", f"grove-{number}")

    foes = [{"kind": FOES[mark], "at": [float(v) for v in middle(*p)], "key": {"b": 1, "B": 2, "D": 3}.get(mark, 0)} for mark in FOES for p in find(mark)]
    gates = []
    for mark, needs in spec["gates"].items():
        cells = find(mark)
        x, z = (sum(v) / len(cells) for v in zip(*(middle(*p) for p in cells)))
        turned = at(cells[0][0], cells[0][1] - 1) in "W#" and at(cells[0][0], cells[-1][1] + 1) in "W#"
        gates.append({"cells": [list(p) for p in cells], "needs": needs, "at": [float(x), float(z)], "yaw": 90. if turned else 0.})
    entities = [{"id": "land", "position": [0, 0, 0], "components": {"asset": f"grove-{number}"}}]
    entity = lambda id, asset, frames=(): entities.append({"id": id, "movable": True, "position": [0, -99, 0], "components": {"asset": asset, **({"frames": list(frames)} if frames else {})}})
    entity("hero", "kit-blade", ["kit-blade-0", "kit-blade-1", "kit-slash-0", "kit-slash-1"])
    entity("arc", "grove-arc-0", ["grove-arc-1", "grove-arc-2"])
    for i in range(5):
        entity(f"shade-{i}", "shade")
    for i, foe in enumerate(foes):
        kind = foe["kind"]
        entity(f"foe-{i}", f"grove-{kind}-0", [f"grove-{kind}-{k}" for k in range(1, 2 if kind == "thrower" else 4)])
    for i in range(2 if number == 2 else 0):
        entity(f"foe-{len(foes) + i}", "grove-red-0", ["grove-red-1", "grove-red-2", "grove-red-3"])
        entity(f"foe-{len(foes) + 2 + i}", "grove-slime-0", ["grove-slime-1", "grove-slime-2", "grove-slime-3"])
    for i, gate in enumerate(gates):
        for k in range(len(gate["cells"])):
            entity(f"gate-{i}-{k}", "grove-gate")
    for name, marks, asset, frames in (("chest", "c", "grove-chest-0", ["grove-chest-1"]), ("shrine", "S", "grove-shrine-0", ["grove-shrine-1"]), ("gem", "o", "jewel", ()), ("heart", "h", "heart", ())):
        for i in range(len(spots(marks))):
            entity(f"{name}-{i}", asset, frames)
    entity("key", "key")
    for i in range(10):
        entity(f"seed-{i}", "temple-orb")
    for i in range(6):
        entity(f"dust-{i}", "dust-0", ["dust-1", "dust-2"])
    for i in range(8):
        entity(f"drop-{i}", "grove-star" if i < 6 else "heart")
    entity("glow", "grove-glow")
    id = f"grove-{number + 1}" if number else "grove"
    land = {"name": spec["name"], "wide": wide, "deep": deep, "rows": [sum(1 << c for c in range(wide) if rows[r][c] in "#W~XY") for r in range(deep)],
            "high": [sum(1 << c for c in range(wide) if rows[r][c] in "#WXY") for r in range(deep)], "start": spots("@")[0], "exit": [float(ex), float(ez)],
            "foes": foes, "gates": gates, "chests": spots("c"), "shrines": spots("S"), "gems": spots("o"), "hearts": spots("h")}
    scene = base("grove", "grove", "Grove Quest", "Find the key", "Move • Strike", sounds=["splat", "oops", "coin-sound", "light-sound", "door", "throw", "boom", "awaken", "spin", "swing", "key-ring"],
                 scene={"min_horizontal_fov": 58, "ambient": spec["sky"][1], "sky": spec["sky"], "fog": [22, 60],
                        "lighting": {"ambient": spec["shade"], "sunlight": spec["sun"], "direction": [-.45, .8, .5]}},
                 levels=[{"name": c["name"]} for c in CHAPTERS], scenes=["grove", "grove-2", "grove-3"], index=number, land=land)
    scene["id"] = id
    scene["required"][0] = "ui-" + id
    scene["entities"] = entities
    write_scene(id, scene)
    print(spec["name"], triangles, "triangles", len(foes), "foes", len(entities), "entities")


def models():
    """The furniture and the light effects. import_monsters.py makes the foes."""
    save = lambda mesh, name: mesh.save("grove-quest", "grove-" + name)
    pickup = lambda name, size: part("platformer-kit", name, size)
    for i in range(2):
        chest = part("platformer-kit", "chest", 2, clip="open", phase=float(i))
        save(chest.turned((0, 0, 0), y=180), f"chest-{i}")
        crystal = part("platformer-kit", "jewel", 1.6, paint("7affd8" if i else "5a5a7a", .16 if i else .2))
        save(part("nature-kit", "statue_block", (2.7, 2.1, 2.7), paint("dcd4e2", .85)).add(crystal.moved(0, .84, 0)), f"shrine-{i}")
    # Golden rails hold the planks of the gate.
    gate = part("survival-kit", "fence-fortified", (4.1, 4.2, 4), paint("8a5e3c", .28)).moved(0, 0, .9)
    save(gate.painted(lambda x, y, z: .3 < y < .45 or 1.6 < y < 1.75, "ffc23a"), "gate")
    save(pickup("star", 1).moved(0, -.2, 0), "star")
    part("platformer-kit", "jewel", 1.4, paint("3adcc0", .16)).moved(0, -.3, 0).save("shared", "jewel")
    pickup("heart", 1.4).moved(0, -.28, 0).save("shared", "heart")
    pickup("key", 1.7).save("shared", "key")
    glow = Mesh()
    for k in range(10):
        a = k * math.tau / 10
        glow.box(math.cos(a) * .85, 0, math.sin(a) * .85, .1, .5 + .5 * (k % 2), .1, "fff0a0")
    save(glow, "glow")
    for i in range(3):
        # A stroke sweeps from right to left in front of the cat.
        arc, start = Mesh(), -70 + i * 38
        for k in range(8):
            a, b = (math.radians(start + (k + d) * 9) for d in (0, 1))
            r, w = 1.55, .1 + .42 * math.sin((k + .5) / 8 * math.pi)
            ring = [(math.sin(t) * q, .62, -math.cos(t) * q) for t, q in ((a, r), (b, r), (b, r - w), (a, r - w))]
            arc.face(ring, linear(("ffffff", "d8f8ff", "a8e8ff")[i]), (0, -9, 0))
        save(arc, f"arc-{i}")


if __name__ == "__main__":
    models()
    for i, spec in enumerate(CHAPTERS):
        chapter(i, spec)
