"""Build the level mesh with its baked light, and the scene, from one text map.

The metal panels are free pictures, which surfaces.py puts into one atlas, and the
columns are free models. ../ASSETS.md lists them."""
import json
import math
from pathlib import Path
import random
import sys

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE.parent / "shared/source"))
from parts import normal as facing, part  # noqa: E402
from shapes import Mesh  # noqa: E402
from surfaces import PLAIN, save, spot as atlas, trim  # noqa: E402

# A cell is three metres wide. Walls are #. X, Y and Z are the blue, gold and
# red doors, and x, y and z their keys. E is the lift and @ the start.
# Enemies: g gunner, h hound, b brute. Weapons: S scatter gun, P plasma gun.
# Supplies: H health, A armour, 1 bullets, 2 shot, 3 cells.
MAP = """
############################
#z.....b.####EE####.2...P..#
#..##....###....###..##..3.#
#..##..g.###.bb.###..##....#
#....A...####..####....g...#
#.2.....g...#..####....h..H#
#..h....h...#..####.3......#
##########YY#ZZ#######..####
#..1....##........##.......#
#..g....##.g....g.##..g....#
#..##...##..#..#..##...##..#
#..##.......#..#..X....##..#
#....h............X..h.....#
#...S...##........##.......#
#.......##.h....h.##..##.g.#
#..##...##..1.....##..##...#
#..##.g.#####..#####.......#
#...h...#####..#####.h...h.#
#.......####....####..b..y.#
#x..H...####....####.A..2..#
#..2..h.####.@..####...H...#
############################
""".split()
SIZE, HEIGHT = 3, 4
WIDE, DEEP = len(MAP[0]), len(MAP)
rng = random.Random(12)


def wall(c, r):
    return not (0 <= c < WIDE and 0 <= r < DEEP) or MAP[r][c] == "#"


def zone(c, r):
    """Each wing has its own metal, lamps and accent colour."""
    if c in (13, 14) and r < 8 or 11 < c < 16 and r < 4:
        return "red", (1, .5, .4), "e04a3a"
    if r < 7 and c < 12:
        return "gold", (1, .8, .42), "e0a030"
    if c > 17:
        return "blue", (.55, .76, 1), "4a9dff"
    if c < 9:
        return "green", (.86, 1, .74), "6fd04a"
    return "start", (1, .84, .7), "ff8a3a"


LAMPS = [(c, r) for r in range(DEEP) for c in range(WIDE)
         if not wall(c, r) and (c % 4 == 2 and r % 4 == 1 or (c, r) in ((13, 17), (14, 9), (13, 5), (13, 2), (13, 13), (22, 7), (10, 6)))]


def clear(ax, az, bx, bz):
    """Whether light passes between two points of the map."""
    steps = int(math.dist((ax, az), (bx, bz)) / .4) + 1
    return not any(wall(int((ax + (bx - ax) * i / steps) // SIZE), int((az + (bz - az) * i / steps) // SIZE)) for i in range(1, steps))



memory = {}


def light(point, normal, c, r):
    """The light of all lamps near a point. (c, r) is the open cell in front of it."""
    key = (*[round(v, 2) for v in point], normal, c, r)
    if key in memory:
        return memory[key]
    x, y, z = point
    # Step off the surface, so that a wall does not hide the lamp from itself.
    inside = lambda v, k: min(max(v, k * SIZE + .06), k * SIZE + SIZE - .06)
    ex, ez = inside(x, c), inside(z, r)
    total = [.13, .125, .15]
    for lc, lr in LAMPS:
        lx, ly, lz = (lc + .5) * SIZE, HEIGHT - .35, (lr + .5) * SIZE
        away = math.dist(point, (lx, ly, lz))
        if away > 11:
            continue
        facing = sum(n * (q - p) for n, p, q in zip(normal, point, (lx, ly, lz))) / max(away, .01)
        if normal[1] < 0:
            facing = .35
        if facing <= 0 or not clear(ex, ez, lx, lz):
            continue
        power = 2.4 * (1 - away / 11) ** 2 * (.25 + .75 * facing)
        for i, tint in enumerate(zone(lc, lr)[1]):
            total[i] += power * tint
    memory[key] = total
    return total


def door_readers(color, x, z, turned, block_prop):
    """Mount a reader on the jamb on each approach to the door."""
    housing = {"blue": "4a9dff", "gold": "e0a030", "red": "e04a3a"}[color]
    assets = []
    for state, display in (("locked", "ff3636"), ("unlocked", "45ff78")):
        vertices = []
        for approach in (-1, 1):
            reader = Mesh()
            # Local +Z points out from the wall. The display sits above the keys.
            reader.box(0, 1.05, .08, .42, .64, .16, housing)
            reader.box(0, 1.41, .166, .32, .20, .02, "181d24")
            reader.box(0, 1.455, .181, .24, .11, .014, display)
            for row in range(3):
                for column in (-1, 0, 1):
                    reader.box(column * .09, 1.13 + row * .082, .169, .055, .048, .024, "323b47")
            if turned:
                reader.moved(x=x + approach * 1.10, z=z - SIZE)
            else:
                reader.turned((0, 0, 0), y=90).moved(x=x - SIZE, z=z + approach * 1.10)
            if state == "locked":
                block_prop(p for p, _ in reader.vertices)
            vertices.extend((p, tint, PLAIN) for p, tint in reader.vertices)
        asset = f"depths-reader-{color}-{state}"
        save(asset, vertices)
        assets.append(asset)
    return assets


def wall_prop(style, accent):
    prop = Mesh()
    if style == 0:  # Vent with recessed louvers.
        prop.box(0, 2.15, .055, 1.2, .72, .11, "484b53")
        prop.box(0, 2.22, .116, 1.06, .58, .025, "171a21")
        for row in range(5):
            prop.box(0, 2.26 + row * .10, .145, .98, .045, .07, "6a707a")
    elif style == 1:  # Utility pipes with collars and mounting rails.
        for y in (.54, 2.2):
            prop.box(0, y, .065, .78, .14, .13, "3d414b")
        for x in (-.23, .23):
            prop.round(x, .38, .19, [(0, .08), (2.02, .08)], "777d86")
            for y in (.54, 2.2):
                prop.round(x, y, .19, [(0, .115), (.14, .115)], "494e57")
    else:  # Low cargo rack with stacked, banded cases.
        prop.box(0, .02, .30, 1.24, .12, .58, "3d4149")
        for x, y, w, h in ((0, .14, 1.12, .46), (-.24, .60, .59, .38)):
            prop.box(x, y, .29, w, h, .53, "4b535d")
            for strap in (-.24, .24):
                prop.box(x + strap * w, y, .29, .062, h + .015, .545, accent)
    return prop


def build():
    vertices = []
    entities = [{"id": "level", "position": [0, 0, 0], "components": {"asset": "depths-level"}}]
    GAIN = 2.5  # the panels are dark pictures

    def solid(id, at, bounds):
        entities.append({"id": id, "position": at, "components": {"bounds": bounds, "solid": True}})

    def block_prop(points):
        """Use the baked prop's world-space bounds for player movement."""
        low, high = zip(*((min(axis), max(axis)) for axis in map(tuple, zip(*points))))
        center = [(a + b) / 2 for a, b in zip(low, high)]
        bounds = [b - a for a, b in zip(low, high)]
        solid(f"fitting-{len(entities)}", center, bounds)

    def quads(place, columns, rows, normal, picture, c, r, gain=GAIN):
        """A flat piece in small squares, so that the light changes softly over its picture."""
        spots = [[place(i / columns, j / rows) for j in range(rows + 1)] for i in range(columns + 1)]
        shine = [[tuple(k * gain / (1 + .3 * k) for k in light(p, normal, c, r)) for p in line] for line in spots]
        uv = [[picture(i / columns, j / rows) for j in range(rows + 1)] for i in range(columns + 1)]
        for i in range(columns):
            for j in range(rows):
                corners = [(spots[a][b], shine[a][b], uv[a][b]) for a, b in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))]
                vertices.extend(corners[k] for k in (0, 1, 2, 0, 2, 3))

    def column(x, z, yaw):
        """Set a wall column down in the light of its cell."""
        a = math.radians(yaw)
        c, r = int(x // SIZE), int(z // SIZE)
        glare = [v * .8 + .04 for v in light((x, 1.6, z), (0, 1, 0), c, r)]
        start = len(vertices)
        for face, _ in part("Column_2"):
            nx, ny, nz = facing(face)
            shine = .62 + .3 * ny + .16 * abs(nz) + .08 * nx
            lit = tuple(shine * g * GAIN * 1.15 for g in glare)
            for px, py, pz in face:
                uv = atlas("start-wall", .5 + px * .27 if abs(nz) > .8 else .28 + pz * .18, 1 - py / 4.46)
                vertices.append(((x + (px * math.cos(a) + pz * math.sin(a)) * .8, py * (HEIGHT / 4.46), z + (pz * math.cos(a) - px * math.sin(a)) * .8), lit, uv))
        block_prop(p for p, _, _ in vertices[start:])

    for r in range(DEEP):
        for c in range(WIDE):
            if wall(c, r):
                continue
            name, _, accent = zone(c, r)
            x0, z0 = c * SIZE, r * SIZE
            floor = "gold-floor" if MAP[r][c] == "E" else name + "-floor"
            quads(lambda u, v: (x0 + u * SIZE, 0, z0 + SIZE - v * SIZE), 4, 4, (0, 1, 0), lambda u, v: atlas(floor, u, v), c, r, GAIN * .72)
            quads(lambda u, v: (x0 + u * SIZE, HEIGHT, z0 + v * SIZE), 3, 3, (0, -1, 0), lambda u, v: atlas(name + "-roof", u, v), c, r)
            for dc, dr in ((0, -1), (0, 1), (-1, 0), (1, 0)):
                if not wall(c + dc, r + dr):
                    continue
                normal = (-dc, 0, -dr)
                # Walk along the wall so that its front faces the room.
                sx, sz = {(0, -1): (x0, z0), (0, 1): (x0 + SIZE, z0 + SIZE), (-1, 0): (x0, z0 + SIZE), (1, 0): (x0 + SIZE, z0)}[dc, dr]
                ux, uz = -dr, dc
                spot = lambda along, high, out=0.: (sx + ux * along - dc * out, high, sz + uz * along - dr * out)
                quads(lambda u, v: spot(u * SIZE, v * HEIGHT), 5, 6, normal, lambda u, v: atlas(name + "-wall", u, 1 - v), c, r)
                # A pipe duct under the ceiling and a kerb along the floor.
                strip = {"gold": 0, "red": 0, "green": 2}.get(name, 1)
                for low, high, out in ((HEIGHT - .42, HEIGHT, .16), (0, .24, .08)):
                    quads(lambda u, v: spot(u * SIZE, low + v * (high - low), out), 4, 1, normal, lambda u, v: trim(strip, u, 1 - v), c, r, GAIN * 1.2)
                    edge = low if low else high
                    near, far = (0, out) if low else (out, 0)
                    quads(lambda u, v: spot(u * SIZE, edge, near + v * (far - near)), 4, 1, (0, -1, 0) if low else (0, 1, 0), lambda u, v: trim(strip, u, .1 * v), c, r, GAIN * .8)
                yaw = math.degrees(math.atan2(-dc, -dr))
                # Columns stand where two walls meet, and between every other panel.
                for along, side in ((0, -1), (SIZE, 1)):
                    corner = wall(c + ux * side, r + uz * side)
                    if corner and side < 0 or not corner and not wall(c + ux * side + dc, r + uz * side + dr):
                        x, _, z = spot(along - side * .04, 0, .04)
                        column(x, z, yaw)
                if MAP[r][c] == "." and rng.random() < .16:
                    x, _, z = spot(SIZE / 2, 0, .01)
                    prop = wall_prop((c + r + dc - dr) % 3, accent)
                    prop.turned((0, 0, 0), y=yaw).moved(x=x, z=z)
                    block_prop(p for p, _ in prop.vertices)
                    glare = light((x, 1.6, z), normal, c, r)
                    vertices.extend((p, tuple(t * min(1.4, .55 + 1.4 * g)
                                              for t, g in zip(tint, glare)), PLAIN)
                                    for p, tint in prop.vertices)
    lamps = Mesh()
    for c, r in LAMPS:
        glow = tuple(min(1, .45 + v * .75) for v in zone(c, r)[1])
        x, z = (c + .5) * SIZE, (r + .5) * SIZE
        lamps.box(x, HEIGHT - .14, z, 1.1, .14, 1.1, "33343a").box(x, HEIGHT - .2, z, .8, .07, .8, glow, glow)
        for w, d, dx, dz in ((.08, .8, 0, 0), (.8, .08, 0, 0)):  # a grille
            lamps.box(x + dx, HEIGHT - .23, z + dz, w, .05, d, "33343a")
    vertices += [(p, color, PLAIN) for p, color in lamps.vertices]
    save("depths-level", vertices)

    entity = lambda id, at, asset, movable=False, **more: entities.append(
        {"id": id, "position": at, **({"movable": True} if movable else {}), "components": {"asset": asset, **more}})
    # Join walls into long boxes. Only cells beside a room need one.
    edge = lambda c, r: wall(c, r) and any(not wall(c + a, r + b) for a in (-1, 0, 1) for b in (-1, 0, 1))
    done, count = set(), 0
    for r in range(DEEP):
        for c in range(WIDE):
            if (c, r) in done or not edge(c, r):
                continue
            w = h = 1
            while edge(c + w, r) and c + w < WIDE and (c + w, r) not in done:
                w += 1
            if w == 1:
                while r + h < DEEP and edge(c, r + h) and (c, r + h) not in done:
                    h += 1
            done |= {(c + i, r + j) for i in range(w) for j in range(h)}
            solid(f"wall-{count}", [(c + w / 2) * SIZE, 2, (r + h / 2) * SIZE], [w * SIZE, HEIGHT, h * SIZE])
            count += 1
    names = {"g": "gunner", "h": "hound", "b": "brute"}
    items = {"S": "scatter", "P": "plasma", "H": "health", "A": "armor", "1": "bullets", "2": "shells", "3": "cells", "x": "key-blue", "y": "key-gold", "z": "key-red"}
    doors = {"X": "blue", "Y": "gold", "Z": "red"}
    foes, supplies, gates, start = [], [], {}, None
    for r in range(DEEP):
        for c in range(WIDE):
            mark = MAP[r][c]
            at = [(c + .5) * SIZE, 0, (r + .5) * SIZE]
            if mark in names:
                kind = names[mark]
                frames = [f"{kind}-walk-{i}" for i in range(1, 8)] + [f"{kind}-attack-0", f"{kind}-attack-1", f"{kind}-hurt-0"] + [f"{kind}-die-{i}" for i in range(4)]
                entity(f"foe-{len(foes)}", at, f"{kind}-walk-0", True, frames=frames)
                foes.append({"kind": kind, "at": [at[0], at[2]]})
            elif mark in items:
                entity(f"item-{len(supplies)}", at, "item-" + items[mark], True)
                supplies.append({"kind": items[mark], "at": [at[0], at[2]]})
            elif mark in doors:
                gates.setdefault(doors[mark], []).append((c, r))
            elif mark == "@":
                start = [at[0], .9, at[2]]
    data_doors = []
    for color, cells in gates.items():
        x = sum(c + .5 for c, _ in cells) / 2 * SIZE
        z = sum(r + .5 for _, r in cells) / 2 * SIZE
        turned = cells[0][0] == cells[1][0]
        entity(f"door-{color}", [x, 0, z], f"depths-door-{color}", True)
        locked, unlocked = door_readers(color, x, z, turned, block_prop)
        entity(f"reader-{color}", [0, 0, 0], locked, True, frames=[unlocked])
        solid(f"lock-{color}", [x, 2, z], [SIZE, HEIGHT, 2 * SIZE] if turned else [2 * SIZE, HEIGHT, SIZE])
        data_doors.append({"color": color, "at": [x, z], "yaw": 90. if turned else 0., "cells": [list(cell) for cell in cells]})
    entity("lift-gate", [42, -5, 6.2], "depths-lift-gate", True)
    solid("lift-lock", [42, 2, 6.2], [6, 4, .3])
    for name in ("pistol", "scatter", "plasma"):
        entity("gun-" + name, [0, -9, 0], "gun-" + name, True, foreground=True)
    entity("flash", [0, -9, 0], "gun-flash", True, foreground=True)
    for i in range(20):
        entity(f"shot-{i}", [0, -9, 0], "shot-fire", True)
    for i in range(6):
        entity(f"plasma-{i}", [0, -9, 0], "shot-plasma", True)
    for i in range(5):
        entity(f"boom-{i}", [0, -9, 0], "boom-0", True, frames=["boom-1", "boom-2", "boom-3"])
    for i in range(6):
        entity(f"blood-{i}", [0, -9, 0], "blood-0", True, frames=["blood-1", "blood-2"])
    decimals = lambda v: [decimals(x) for x in v] if isinstance(v, (list, tuple)) else float(v)
    for group in (foes, supplies, data_doors):
        for thing in group:
            thing["at"] = decimals(thing["at"])
    scene = {
        "version": 1, "id": "depths", "gameplay": "gallery-ember-depths",
        "music": {"asset": "music-depths", "gain": 0.18},
        "required": ["ui-depths", "revolver-a", "revolver-b", "bullet-hit", "blast", "hand-cannon", "boom", "splat", "oops", "coin-sound", "key-ring", "door", "lift", "awaken"],
        "spawn": start, "fixed_camera": False, "move_speed": 7.5, "jump": {"speed": 5.3, "gravity": 16.0}, "min_horizontal_fov": 92,
        "material_atlas": "depths-surfaces", "material_mips": 4,
        "ambient": [.05, .03, .04], "sky": [[.02, .012, .02], [.05, .025, .03]], "fog": [14, 60],
        "data": {
            # Bit c of row r is set for a wall. Doors start as walls.
            "rows": [sum(1 << c for c in range(WIDE) if MAP[r][c] in "#XYZ") for r in range(DEEP)],
            "wide": WIDE, "foes": foes, "items": supplies, "doors": data_doors,
        },
        "entities": entities,
    }
    (HERE / "scenes/depths.json").write_text(json.dumps(scene, indent=1) + "\n")
    print(len(vertices) // 3, "triangles", len(entities), "entities", len(foes), "enemies")


if __name__ == "__main__":
    build()
