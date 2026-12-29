"""Build the three towers of Sky Steps, their pads and the scenes."""
import math
import random
import sys

from pathlib import Path as _GalleryPath
import sys as _gallery_sys
_gallery_sys.path.insert(0, str(_GalleryPath(__file__).resolve().parents[2] / "shared/source"))
from pixels import GAME, base, write_scene

import cats  # noqa: E402
from kit import light, paint, part, leafy, spun  # noqa: E402
from shapes import Mesh, linear, shade  # noqa: E402

# Pads circle the tower at this distance. Lengths along the circle are in the same units.
RADIUS, CORE = 5, 3.2
JUMP, FALL, SPEED = .245, .0125, .085
STONE, MOVE, CRUMBLE, SPRING, FLAG, GOAL, BLINK = range(7)
# How often each kind comes up, from the first pad to the last.
TOWERS = [
    {"name": "Garden Spire", "seed": 11, "pads": 34, "kinds": {STONE: 10, CRUMBLE: 2, SPRING: 1, MOVE: 1}, "gems": [14, 26, 24, 27, 19, 17, 23, 22, 8, 9, 30, 3],
     "bees": [[23, 0.013], [31, 0.013]], "rise": (.7, 1.5),
     "sky": [[.12, .4, .82], [.72, .88, .95]], "tower": ("e8dcc8", "d8c8b0", "c8b49c"), "roof": "e8604a", "top": ("6cc05a", "82d068"), "rock": ("a87a5a", "8a6048"), "sun": (.62, .58, .48), "shade": (.5, .54, .66)},
    {"name": "Copper Clock", "seed": 23, "pads": 40, "kinds": {STONE: 6, MOVE: 5, CRUMBLE: 3, SPRING: 1}, "gems": [4, 35, 31, 14, 28, 9, 26, 22, 7, 15, 34, 37],
     "bees": [[7, 0.015], [16, 0.014], [26, 0.018], [37, 0.018]], "rise": (.8, 1.7),
     "sky": [[.3, .16, .42], [1, .56, .34]], "tower": ("c87a5a", "b0644c", "9a5446"), "roof": "3a8a8a", "top": ("e8b04a", "f4c868"), "rock": ("7a4a52", "643a48"), "sun": (.7, .5, .36), "shade": (.52, .42, .56)},
    {"name": "Star Needle", "seed": 41, "pads": 46, "kinds": {STONE: 4, MOVE: 4, CRUMBLE: 3, BLINK: 4, SPRING: 1}, "gems": [38, 41, 13, 27, 12, 22, 9, 3, 32, 21, 7, 18],
     "bees": [[6, 0.019], [12, 0.013], [29, 0.016], [31, 0.018], [35, 0.012], [39, 0.013]], "rise": (.9, 1.8),
     "sky": [[.015, .02, .09], [.16, .12, .36]], "tower": ("5a5a92", "4c4a80", "686aa4"), "roof": "e86aa8", "top": ("7ae0e0", "a0f0ea"), "rock": ("4a4a7a", "3c3a66"), "sun": (.5, .52, .7), "shade": (.42, .4, .6)},
]


def reach(rise):
    """How far a jump goes before it is back down at this height."""
    return SPEED * (JUMP + math.sqrt(JUMP * JUMP - 2 * FALL * rise)) / FALL


def plan(spec):
    """Each pad is [place along the circle, height, half length, kind, swing]."""
    rng = random.Random(spec["seed"])
    pads, count = [[0, 0, 2.2, STONE, 0]], spec["pads"]
    bag = [k for k, n in spec["kinds"].items() for _ in range(n)]
    for i in range(1, count):
        p, y, half, last, swing = pads[-1]
        part = i / count
        kind = STONE if i < 3 else FLAG if i % 11 == 0 else rng.choice(bag)
        if kind == SPRING and last == SPRING or kind in (MOVE, BLINK, CRUMBLE) and last == kind and rng.random() < .5:
            kind = STONE
        if i == count - 1:
            kind = GOAL
        size = 1.7 if kind in (FLAG, GOAL) else 1.3 - .4 * part * rng.random() if kind in (STONE, SPRING) else 1.15
        move = rng.uniform(1, 1.7) if kind == MOVE else 0
        rise = rng.uniform(*spec["rise"])
        gap = reach(rise) * (rng.uniform(.3, .46) + .12 * part)
        if last == SPRING:
            rise, gap = rng.uniform(3.4, 4.2), 1.6
        pads.append([p + half + swing * .5 + gap + size + move * .5, y + rise, size, kind, move])
    return [[round(v, 2) for v in p[:3]] + [p[3], round(p[4], 2)] for p in pads]


def bent(piece, place, height, half, thick, inner=3.95, outer=6.05):
    """Bend a square block of a kit around the tower. Its top comes to `height`."""
    low, high = ([edge(p[i] for p, _ in piece.vertices) for i in range(3)] for edge in (min, max))
    for at in (-.5, 0, .5):
        piece.cut(lambda x, y, z: x - at * high[0])

    def place_(p):
        a = (place + p[0] / high[0] * half) / RADIUS
        r = inner + (p[2] - low[2]) / (high[2] - low[2]) * (outer - inner)
        return math.sin(a) * r, height + (p[1] - high[1]) * thick / (high[1] - low[1]), math.cos(a) * r

    piece.vertices = [(place_(p), color) for p, color in piece.vertices]
    return piece


def block(spec, grass, gold=False):
    """Repaint a block of grass and earth."""
    turf, earth = linear("ffd890") if gold else grass, linear(spec["rock"][0])
    return lambda color: shade(turf, .45 + 1.1 * color[1]) if color[1] > color[0] else shade(earth, .45 + 1.9 * light(color))


def tower(number, spec):
    rng, mesh, pads = random.Random(number + 70), Mesh(), plan(spec)
    top = pads[-1][1]
    stone, trim, glow = linear(spec["tower"][0]), linear(spec["tower"][2]), linear("ffe08a")
    walls = lambda color: glow if light(color) < .05 else shade(stone, .5 + .65 * light(color)) if light(color) > .5 else shade(trim, .45 + 1.35 * light(color))
    storey = lambda name, tint=walls: part("castle-kit", "tower-hexagon-" + name, CORE / .43, tint)
    y, j = -16, 0
    while y < top + 1:
        piece = storey("mid" if j % 3 == 1 else "base")
        # Overlap the storeys a little, so that no gap shows between them.
        high = max(p[1] for p, _ in piece.vertices) - .05
        mesh.add(piece.turned((0, 0, 0), y=30 * (j % 2)).moved(0, y, 0))
        y, j = y + high, j + 1
    mesh.add(storey("top").moved(0, y, 0))
    mesh.add(storey("roof", lambda color: shade(linear(spec["roof"]), .5 + 2 * light(color)) if color[2] > color[0] else walls(color)).moved(0, y + .4, 0))
    grass = [linear(c) for c in spec["top"]]
    plants = [("flowers", .6), ("flowers-tall", .6), ("plant", .8), ("mushrooms", .7)] if number == 0 else [("rocks", .7), ("plant", .8), ("mushrooms", .7)] if number == 1 else [("rocks", .7), ("flowers", .6), ("plant", .8)]
    for i, (p, y, half, kind, _) in enumerate(pads):
        if kind in (STONE, SPRING, FLAG, GOAL):
            look = block(spec, grass[i % 2], kind in (FLAG, GOAL))
            mesh.add(bent(part("platformer-kit", "block-grass-overhang-low-large", 1, look), p, y, half, .85))
            spot = lambda place, r: (math.sin(place / RADIUS) * r, math.cos(place / RADIUS) * r)
            if kind == STONE:
                for _ in range(2):
                    x, z = spot(p + rng.uniform(-half * .75, half * .75), rng.choice((4.3, 5.7)))
                    name, size = rng.choice(plants)
                    mesh.add(spun(part("platformer-kit", name, size, None if name in ("flowers", "mushrooms") else leafy(shade(grass[0], .8))), rng).moved(x, y, z))
            if kind == SPRING:
                x, z = spot(p, RADIUS)
                mesh.add(part("platformer-kit", "spring", (1.5, .9, 1.5)).moved(x, y, z))
            if kind == GOAL:
                x, z = spot(p, 4.15)
                mesh.add(part("platformer-kit", "door-rotate", (2.8, 2.6, 2.8)).turned((0, 0, 0), y=math.degrees(p / RADIUS)).moved(x, y, z))
    for k in range(26):
        # Clouds, and small islands far away
        a, r, y = rng.uniform(0, math.tau), rng.uniform(26, 46), rng.uniform(-16, top + 8)
        x, z = math.sin(a) * r, math.cos(a) * r
        if k % 4:
            tint = ("ffffff", "ffd8b8", "5a5490")[number]
            for q in range(3):
                mesh.ball(x + q * 1.8 - 1.8, y + (.3 if q == 1 else 0), z, 1.9 - abs(q - 1) * .5, .8 - abs(q - 1) * .2, 1.4, tint, 7, 4)
        else:
            mesh.add(spun(part("platformer-kit", "block-grass-overhang-low-hexagon", (4, 5, 4), block(spec, grass[0])), rng).moved(x, y - 2.5, z))
            mesh.add(part("platformer-kit", "tree-pine-small", 2, leafy(shade(grass[0], .7))).moved(x + .5, y, z))
    if number == 2:
        for _ in range(150):
            a, b = rng.uniform(0, math.tau), rng.uniform(-.5, 1.1)
            r = 90
            x, y, z = math.sin(a) * math.cos(b) * r, top / 2 + math.sin(b) * r, math.cos(a) * math.cos(b) * r
            mesh.box(x, y, z, .5, .5, .5, (1, 1, .92))
    triangles = mesh.save("sky-steps", f"spire-{number}")

    # Gems hang over the way, and bees fly beside it.
    # They keep their pads, given with the speed of each bee, because the replay depends on them.
    gems = [[pads[i][0] + (0 if n % 2 else (pads[i + 1][0] - pads[i][0]) / 2), pads[i][1] + (1 if n % 2 else 2.1)] for n, i in enumerate(spec["gems"])]
    birds = [[pads[i][0], pads[i][1] + .75, 2.4, speed] for i, speed in spec["bees"]]
    entities = [{"id": "spire", "position": [0, 0, 0], "components": {"asset": f"spire-{number}"}}]
    entity = lambda id, asset, frames=(): entities.append({"id": id, "movable": True, "position": [0, -99, 0], "components": {"asset": asset, **({"frames": list(frames)} if frames else {})}})
    entity("hero", "kit-stand", ["kit-run-0", "kit-run-1", "kit-run-2", "kit-run-3", "kit-jump", "kit-fall"])
    entity("shade", "shade")
    for i, pad in enumerate(pads):
        if pad[3] in (MOVE, CRUMBLE, BLINK):
            entity(f"pad-{i}", "step-" + {MOVE: "move", CRUMBLE: "crumble", BLINK: "blink"}[pad[3]])
        if pad[3] == FLAG:
            entity(f"flag-{i}", "step-flag-0", ["step-flag-1"])
    for i in range(len(gems)):
        entity(f"gem-{i}", "jewel")
    for i in range(len(birds)):
        entity(f"bird-{i}", "step-bee-0", ["step-bee-1", "step-bee-2", "step-bee-3"])
    for i in range(4):
        entity(f"dust-{i}", "dust-0", ["dust-1", "dust-2"])
    numbers = lambda rows: [[round(float(v), 3) for v in row] for row in rows]
    id = f"leap-{number + 1}" if number else "leap"
    scene = base("leap", "steps", "Sky Steps", "Climb to the door", "Move • Jump, hold for higher", sounds=["hop", "boing", "oops", "coin-sound", "light-sound", "crumble", "wood"],
                 scene={"min_horizontal_fov": 64, "ambient": spec["sky"][1], "sky": spec["sky"], "fog": [30, 110],
                        "lighting": {"ambient": spec["shade"], "sunlight": spec["sun"], "direction": [.5, .8, .6]}},
                 levels=[{"name": t["name"]} for t in TOWERS], scenes=["leap", "leap-2", "leap-3"], index=number,
                 tower={"name": spec["name"], "pads": [[float(p[0]), float(p[1]), float(p[2]), p[3], float(p[4])] for p in pads], "gems": numbers(gems), "birds": numbers(birds)})
    scene["id"] = id
    scene["required"][0] = "ui-" + id
    scene["entities"] = entities
    write_scene(id, scene)
    print(spec["name"], len(pads), "pads", round(top), "high", triangles, "triangles", len(birds), "bees")


def models():
    cats.save()
    for name, block_, thick in (("move", "block-moving-large", .55), ("crumble", "platform-fortified", .4), ("blink", "block-moving-blue", .55)):
        piece = part("platformer-kit", block_)
        if name != "crumble":  # the kit leaves the bottom open
            piece.face([(-.48, .02, -.48), (.48, .02, -.48), (.48, .02, .48), (-.48, .02, .48)], linear("a86a3a" if name == "move" else "3a4a9a"), (0, .3, 0))
        bent(piece, 0, 0, 1.15, thick).save("sky-steps", "step-" + name)
    for i, tint in enumerate(("b0a8c0", "ff7a2c")):
        cloth = lambda color: linear(tint) if color[0] > color[2] * 1.5 else shade(color, 2.4)
        part("platformer-kit", "flag", 2.1, cloth).turned((0, 0, 0), y=180).save("sky-steps", f"step-flag-{i}")


if __name__ == "__main__":
    models()
    for i, spec in enumerate(TOWERS):
        tower(i, spec)
