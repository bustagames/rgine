"""Rebuild the meshes of the city from Kenney's public-domain kits in `kenney/`."""
import math
from pathlib import Path
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "shared/source"))
from gltf import Model, simplified  # noqa: E402
from shapes import Mesh, linear, shade  # noqa: E402

KITS = Path(__file__).resolve().parent / "kenney"
SAMPLE = "crosswalk-city"
rng = random.Random(11)

# Colours of the kits, for the parts that are built here.
ROAD, CURB, WALK, LINE = "676b81", "8d93b5", "b9c0e0", "eef0fb"
STEEL, DARK, GRASS, STONE = "7d83a6", "3e4156", "57c48a", "dfe2f3"

# In the order of the crowd's members. Everybody fits their radius in people.rs.
PEOPLE = ["male-a", "female-b", "male-b", "female-c", "male-c", "female-d", "male-d",
          "female-e", "male-e", "female-f", "male-f", "worker", "male-g"]
WIDE, TALL = 1.42, 2.05

# Two rows of houses for each block, and the colour scheme of each house.
BLOCKS = {
    "a": (("a", 0), ("h", 1), ("c", 2)), "b": (("skyscraper-a", 0), ("m", 2)),
    "c": (("f", 1), ("b", 0), ("d", 2)), "d": (("skyscraper-e", 1), ("skyscraper-c", 0)),
    "e": (("e", 0), ("h", 2)), "f": (("skyscraper-b", 0), ("skyscraper-a", 2))}
BACKS = {
    "a": (("i", 1), ("g", 0)), "b": (("l", 1), ("i", 0)), "c": (("k", 0),),
    "d": (("i", 2), ("l", 0)), "e": (("j", 1),), "f": (("h", 1), ("a", 0), ("g", 2))}

# Length of every car is twice the half in cars.rs, and none is wider than there.
CARS = {"car-a": "sedan", "car-b": "van", "car-c": "suv-luxury", "car-d": "sedan-sports",
        "car-e": "truck", "car-f": "hatchback-sports", "car-taxi": "taxi", "car-police": "police"}
LENGTH, WIDTH = 4.15, 2.05


def kit(folder, name, texture=None):
    path = KITS / folder
    return Model(path / f"{name}.glb", path / f"Textures/{texture}.png" if texture else None)


def bounds(mesh):
    return [(min(p[i] for p, _ in mesh.vertices), max(p[i] for p, _ in mesh.vertices)) for i in range(3)]


def turn(x, z=0.):
    a, b = math.radians(x) / 2, math.radians(z) / 2
    return (math.sin(a) * math.cos(b), -math.sin(a) * math.sin(b), math.cos(a) * math.sin(b), math.cos(a) * math.cos(b))


def person(model, phase, cell):
    """The kit's figure with longer legs, a smaller head and arms beside the body,
    so that it is as narrow as the space that it keeps in the crowd."""
    swing = math.sin(phase * math.tau) * 32

    def change(name, part):
        side = 1 if "left" in name else -1
        if name == "root":
            part["translation"] = (0, .17625 * .75 - .012 * abs(math.sin(phase * math.tau)), 0)
        elif name.startswith("leg"):
            part["scale"], part["rotation"] = (1, 1.75, 1.05), turn(-swing * side)
        elif name == "torso":
            part["scale"] = (1, 1.25, 1)
        elif name == "head":
            part["scale"] = (.8, .64, .8)
        elif name.startswith("arm"):
            x, *rest = part["translation"]
            part["translation"] = (x * .8, *rest)
            part["scale"], part["rotation"] = (1.05, .75, .85), turn(swing * side, -side * 86)

    mesh = simplified(model.mesh("walk", phase, change), cell)
    return mesh.moved(scale=(WIDE, TALL, WIDE)).turned((0, 0, 0), y=180)


def car(name, source):
    model = kit("car-kit", source)
    body = model.mesh(only=lambda part: not part.startswith("wheel"))
    x, _, z = bounds(body)
    wide, long = WIDTH / (x[1] - x[0]), LENGTH / (z[1] - z[0])
    middle = (z[0] + z[1]) / 2
    mesh = simplified(body, .03).moved(z=-middle).moved(scale=(wide, wide, long))
    for part in [node["name"] for node in model.json["nodes"] if node.get("name", "").startswith("wheel")]:
        wheel = simplified(model.mesh(only=lambda name: name == part), .15)
        spot = sum(bounds(wheel)[2]) / 2
        # Wheels stay round, although the body gets longer.
        mesh.add(wheel.moved(z=-spot).moved(scale=(wide,) * 3).moved(z=(spot - middle) * long))
    return mesh.turned((0, 0, 0), y=180).save(SAMPLE, name)


def hull(w, h, d, cut):
    """Outline of a box with cut corners at one height."""
    x, z = w / 2, d / 2
    return [(a, h, b) for a, b in ((-x + cut, -z), (x - cut, -z), (x, -z + cut), (x, z - cut),
                                   (x - cut, z), (-x + cut, z), (-x, z - cut), (-x, -z + cut))]


def bus():
    paint, glass = linear("f2a93b"), linear("a9d4ff")
    mesh = Mesh().loft([hull(2.2, .45, 9.8, .15), hull(2.35, .6, 9.95, .2), hull(2.35, 1.35, 9.95, .2)],
                       [linear(DARK), paint])
    mesh.loft([hull(2.3, 1.35, 9.9, .2), hull(2.2, 2.35, 9.75, .2)], glass)
    mesh.loft([hull(2.3, 2.35, 9.9, .2), hull(2.3, 2.6, 9.9, .2), hull(1.9, 2.75, 9.4, .2)], [linear("ffffff")] * 2)
    for z in (-4.2, -2.1, 0, 2.1, 4.2):
        mesh.box(0, 1.35, z, 2.33, 1.05, .16, paint)
    mesh.box(0, 2.72, 2, 1.3, .22, 1.8, STONE).box(0, 2.72, -2, 1.3, .22, 1.8, STONE)
    for x in (-1, 1):
        mesh.box(x * .75, .75, -4.95, .4, .2, .1, "fff0b8").box(x * .75, .75, 4.95, .4, .2, .1, "ff5a4a")
        for z in (-3.1, 3.1):
            wheel = simplified(kit("car-kit", "wheel-truck").mesh(), .09)
            box = bounds(wheel)
            size = 1 / (box[1][1] - box[1][0])
            wheel = wheel.moved(*(-sum(side) / 2 for side in box)).moved(scale=(size,) * 3)
            mesh.add((wheel if x > 0 else wheel.turned((0, 0, 0), y=180)).moved(x * 1., .5, z))
    return mesh.save(SAMPLE, "bus")


def row(houses):
    """Houses side by side that face negative Z, with their fronts on one line."""
    found = [simplified(kit("city-kit-commercial", "building-" + name, (None, "variation-a", "variation-b")[scheme]).mesh(), .012)
             for name, scheme in houses]
    boxes = [bounds(house) for house in found]
    wide = [box[0][1] - box[0][0] for box in boxes]
    scale = min(9.5, 22.8 / sum(wide), *(11.2 / (box[2][1] - box[2][0]) for box in boxes))
    gap = (22.8 - sum(wide) * scale) / max(1, len(houses) - 1)
    at, mesh = -11.4 if len(houses) > 1 else -sum(wide) * scale / 2, Mesh()
    for house, box, width in zip(found, boxes, wide):
        house = house.moved(-box[0][0], 0, -box[2][0]).moved(scale=(scale,) * 3)
        mesh.add(house.moved(at, .05, -11.4))
        at += width * scale + gap
    return mesh


def block(name):
    mesh = Mesh().box(0, 0, 0, 23, .05, 23, WALK, WALK)
    mesh.add(row(BLOCKS[name]), row(BACKS[name]).turned((0, 0, 0), y=180))
    return mesh.save(SAMPLE, "city-building-" + name)


def street(length):
    mesh = Mesh().box(0, -.3, 0, 12, .3, length, ROAD, ROAD)
    for side in (-1, 1):
        mesh.box(side * 8, -.3, 0, 4, .42, length, WALK, WALK)
        mesh.box(side * 6.12, -.3, 0, .24, .44, length, CURB, STONE)
        mesh.box(side * 5.55, 0, 0, .12, .012, length, CURB, CURB)
    return mesh


def crossing():
    mesh = Mesh().box(0, -.3, 0, 20, .3, 20, ROAD, ROAD)
    for x in (-1, 1):
        for z in (-1, 1):
            mesh.box(x * 8, -.29, z * 8, 4, .41, 4, WALK, WALK)
    for side in range(4):
        part = Mesh()
        for stripe in range(10):
            part.box(stripe * 1.2 - 5.4, 0, -8, .66, .014, 3.2, LINE, LINE)
        mesh.add(part.turned((0, 0, 0), y=side * 90))
    return mesh.save(SAMPLE, "city-crossing")


def tree(name, size):
    return kit("city-kit-suburban", name).mesh().moved(scale=(size * 1.35, size, size * 1.35))


def plaza():
    mesh = Mesh().box(0, 0, 0, 24, .12, 24, STONE, "cfd4ec")
    mesh.round(0, .12, 0, [(0, 4), (.6, 4), (.6, 3.6), (.35, 3.6)], ["ffffff", "ffffff", CURB], 20)
    mesh.round(0, .46, 0, [(0, 3.6), (.02, 3.6)], "7fc4ff", 20)
    mesh.round(0, .4, 0, [(0, .5), (1.4, .3), (1.5, 1.3), (1.7, 1.4)], "ffffff", 12)
    for x in (-1, 1):
        for z in (-1, 1):
            mesh.box(x * 8, .12, z * 8, 5, .5, 5, CURB, GRASS)
            spots = [(-1.4, 1.3), (1.5, -1.2), (1.2, 1.5)]
            for (u, w), name in zip(spots, ("tree-large", "tree-small", "tree-small")):
                # The kiosk stands in the first bed.
                if (x, z) != (-1, -1) or name == "tree-large":
                    mesh.add(tree(name, rng.uniform(5, 6.5)).moved(x * 8 + u, .6, z * 8 + w))
            for _ in range(9):
                mesh.ball(x * 8 + rng.uniform(-2.1, 2.1), .75, z * 8 + rng.uniform(-2.1, 2.1), .26, .24, .26,
                          rng.choice(["ff7a6b", "ffc45c", "ffffff", "a08cff"]), 6, 3)
    return mesh.save(SAMPLE, "city-plaza")


def signals():
    """A signal post at the right of a lane. It faces the cars that drive toward
    negative Z, and its small lamp faces the people who cross in front of them.
    Each mesh lights other lamps."""
    dark = {"red": "5a2a2e", "amber": "57451f", "green": "1f4d38"}
    lit = {"red": "ff3b30", "amber": "ffb02e", "green": "3ee07a"}
    for name, cars, people in (("red", "red", "red"), ("amber", "amber", "red"),
                               ("green", "green", "red"), ("walk", "red", "green")):
        def lamp(kind, on):
            return shade(linear(lit[kind]), 1.7) if on else linear(dark[kind])

        mesh = Mesh().round(0, 0, 0, [(0, .15), (.6, .13), (.7, .07), (4.7, .06)], STEEL, 6)
        mesh.box(-1.3, 4.6, 0, 2.7, .1, .1, STEEL)
        mesh.box(-2.5, 3.5, 0, .5, 1.5, .26, "ffb23e")
        for y, kind in ((4.72, "red"), (4.25, "amber"), (3.78, "green")):
            # The lamps stick out on both sides, so that every view shows them.
            mesh.ball(-2.5, y, 0, .19, .19, .24, lamp(kind, kind == cars), 8, 5)
        mesh.box(-.14, 2.2, 0, .24, .85, .36, DARK)
        for y, kind in ((2.83, "red"), (2.43, "green")):
            mesh.ball(-.14, y, 0, .2, .15, .15, lamp(kind, kind == people), 8, 5)
        mesh.save(SAMPLE, "city-signal-" + name)


def furniture():
    tree("tree-large", 6.2).save(SAMPLE, "city-tree")
    lamp = kit("city-kit-roads", "light-curved").mesh().moved(scale=(7, 7, 7))
    for side, yaw in (("east", 90), ("west", -90), ("south", 180), ("north", 0)):
        lamp.turned((0, 0, 0), y=yaw).save(SAMPLE, "city-lamp-" + side)
    kiosk = Mesh().box(0, 0, 0, 2.6, 2.3, 2, STONE).box(0, 2.3, 0, 3, .2, 2.4, STEEL)
    kiosk.box(0, 1, -1.02, 2, .9, .1, "a9d4ff").box(0, .85, -1.15, 2.2, .12, .4, STEEL)
    awning = kit("city-kit-commercial", "detail-awning-wide").mesh()
    x, y, z = bounds(awning)
    awning = awning.moved(-sum(x) / 2, -y[1], -z[0]).moved(scale=(3.4,) * 3).turned((0, 0, 0), y=180)
    kiosk.add(awning.moved(0, 2.5, -1)).save(SAMPLE, "city-kiosk")
    bench = Mesh().box(0, .4, 0, 1.8, .1, .5, "e08a55").box(0, .5, .24, 1.8, .45, .08, "e08a55")
    bench.box(-.7, 0, 0, .1, .4, .45, STEEL).box(.7, 0, 0, .1, .4, .45, STEEL).save(SAMPLE, "city-bench")
    stop = Mesh().box(0, 2.4, 0, 4, .12, .85, "ffb23e").box(0, 0, .38, 4, 2.4, .06, "a9d4ff")
    stop.box(-1.9, 0, 0, .1, 2.4, .1, STEEL).box(1.9, 0, 0, .1, 2.4, .1, STEEL).box(0, .45, .2, 3, .1, .35, "e08a55")
    stop.turned((0, 0, 0), y=-90).save(SAMPLE, "city-bus-stop")


def build():
    for index, name in enumerate(PEOPLE):
        model = kit("mini-characters", "character-" + name)
        for frame in range(8):
            person(model, frame / 8, .035).save(SAMPLE, f"walker-{index}-{frame}")
        for frame in range(4):
            person(model, frame / 4, .17).save(SAMPLE, f"walker-{index}-far-{frame}")
    road = street(12)
    for z in range(-5, 6, 4):
        road.box(0, 0, z, .16, .014, 1.9, LINE, LINE)
    road.save(SAMPLE, "city-street")
    road.turned((0, 0, 0), y=90).save(SAMPLE, "city-street-x")
    crossing()
    plaza()
    for name in BLOCKS:
        block(name)
    signals()
    furniture()
    for name, source in CARS.items():
        car(name, source)
    bus()


if __name__ == "__main__":
    build()
