"""Write the meshes, the scenes and the track tables of Tabletop Circuit."""
import json
import math
from pathlib import Path
import random
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1] / "shared/source")]
from shapes import Mesh, linear, shade  # noqa: E402
import tracks  # noqa: E402

SAMPLE = "tabletop-circuit"
LANES = [-1.65, -.55, .55, 1.65]
WALL = 2.6
# Body and second colour of each player's car.
PAINT = {"red": ("d23a3a", "fff4e6"), "blue": ("0f8fc4", "ffb31a"), "green": ("6cc531", "8a43c4"), "yellow": ("ffcb21", "2b2b33")}
# The meshes of a car: level roads in small steps, and the rest of a full turn in larger ones.
ANGLES = [k * 2.5 for k in range(-12, 13)] + [k * 10 for k in range(4, 33)]
rng = random.Random(5)


def place(p, offset, height):
    """The point `offset` to the right of a track point and `height` above its road."""
    yaw, pitch = math.radians(p[3]), math.radians(p[4])
    up = (-math.sin(yaw) * math.sin(pitch), math.cos(pitch), math.cos(yaw) * math.sin(pitch))
    return (p[0] + math.cos(yaw) * offset + up[0] * height, p[1] + up[1] * height,
            p[2] + math.sin(yaw) * offset + up[2] * height)


def road(track, points, wall, tarmac):
    mesh, count = Mesh(), len(points)
    keep = [i for i, p in enumerate(points) if i % 2 == 0 or abs(p[5]) > .03 or abs(p[4]) > 3]
    metal, slot = linear("c9ced6"), linear("15161a")
    lanes = [linear(PAINT[name][0]) for name in PAINT]
    edges = [(-2.4, None)]
    for offset, color in zip(LANES, lanes):
        edges += [(offset - .23, color), (offset - .15, metal), (offset - .06, slot), (offset + .06, metal),
                  (offset + .15, color), (offset + .23, None)]
    edges.append((2.4, None))
    for number, (i, j) in enumerate(zip(keep, keep[1:] + keep[:1])):
        a, b = points[i], points[j]
        bend = max(abs(a[5]), abs(b[5]))
        curb = linear(("d8322f", "f7f2e8")[i // 3 % 2]) if bend > .075 else linear(wall)
        ground = linear(tarmac)
        if bend > .13:  # The tight curves have a red road, so that nobody meets one by surprise.
            ground = tuple(g * .55 + r * .45 for g, r in zip(ground, linear("a3302e")))
        elif number % 8 < 4:
            ground = shade(ground, 1.07)

        def strip(o0, h0, o1, h1, color):
            mesh.face([place(a, o0, h0), place(b, o0, h0), place(b, o1, h1), place(a, o1, h1)], color)

        for (o0, color), (o1, _) in zip(edges, edges[1:]):
            strip(o0, 0, o1, 0, color or ground)
        for side in (-1, 1):
            strip(side * 2.4, 0, side * 2.4, .28, curb)
            strip(side * 2.4, .28, side * WALL, .28, shade(curb, 1.1))
            strip(side * WALL, .28, side * WALL, -.2, shade(curb, .8))
        strip(-WALL, -.2, WALL, -.2, shade(ground, .6))
    # Start line and the four places behind it.
    for row in range(3):
        for column in range(16):
            p, q = points[row], points[row + 1]
            o = -2.4 + column * .3
            color = linear(("f7f7f2", "1b1c20")[(row + column) % 2])
            mesh.face([place(p, o, .012), place(q, o, .012), place(q, o + .3, .012), place(p, o + .3, .012)], color)
    # Pillars under the raised parts, away from any road below.
    last = -99
    for i, p in enumerate(points):
        raised = p[1] - tracks.ROAD
        if raised < .5 or i - last < 9 or abs((p[4] + 180) % 360 - 180) > 35:
            continue
        spots = [place(p, side * 2.2, -.2) for side in (-1, 1)]
        if any(math.hypot(x - q[0], z - q[2]) < 3.1 and q[1] < p[1] - 1.5 for x, _, z in spots for q in points):
            continue
        if any(math.hypot(x - q[0], z - q[2]) < 2.7 and min(abs(i - k), count - abs(i - k)) > 14
               for x, _, z in spots for k, q in enumerate(points)):
            continue
        last = i
        for x, y, z in spots:
            mesh.box(x, 0, z, .8, .12, .8, "3b4150")
            mesh.box(x, 0, z, .34, y, .34, "5d6577")
    # Struts that hold the loop from both sides.
    if track.get("loop") is not None:
        top = max(range(count), key=lambda i: points[i][1])
        for side in (-1, 1):
            for part in (-9, 0, 9):
                x, y, z = place(points[top + part], side * 2.75, 0)
                mesh.box(x, 0, z, .3, y + .3, .3, "5d6577")
    return mesh


def ring(z, half, low, high, top=None):
    """A rounded section of the body, across the car."""
    top = half if top is None else top
    r = min(.07, (high - low) / 3)
    return [(-half, low + r, z), (-half + r, low, z), (half - r, low, z), (half, low + r, z),
            (half, high - r * 1.6, z), (top - r, high, z), (-top + r, high, z), (-half, high - r * 1.6, z)]


def car(main, second):
    """A small original racer. It faces negative Z and stands on Y = 0."""
    main, second = linear(main), linear(second)
    body = Mesh().loft([ring(-.86, .2, .1, .19), ring(-.74, .33, .08, .25), ring(-.42, .36, .08, .33), ring(-.1, .33, .08, .38),
                        ring(.3, .37, .08, .41), ring(.62, .36, .1, .41), ring(.76, .28, .16, .36)], main)
    for (z0, y0), (z1, y1) in (((-.74, .25), (-.42, .33)), ((-.42, .33), (-.3, .355)), ((.3, .41), (.62, .41))):
        body.face([(-.1, y0 + .008, z0), (.1, y0 + .008, z0), (.1, y1 + .008, z1), (-.1, y1 + .008, z1)], second)
    # Fenders over the wheels.
    for x in (-1, 1):
        for z, size in ((-.47, .2), (.46, .23)):
            arch = [(z - size, .2), (z - size * .5, .34 + size * .3), (z + size * .4, .34 + size * .3), (z + size, .24)]
            for (z0, y0), (z1, y1) in zip(arch, arch[1:]):
                a, b = x * .26, x * .43
                body.face([(a, y0, z0), (b, y0 - .03, z0), (b, y1 - .03, z1), (a, y1, z1)], main)
                body.face([(b, y0 - .03, z0), (b, y1 - .03, z1), (b, y1 - .1, z1), (b, y0 - .1, z0)], shade(main, .8))
    canopy = Mesh().loft([[(-.17, .33, -.32), (.17, .33, -.32), (.2, .38, .3), (-.2, .38, .3)],
                          [(-.12, .52, -.06), (.12, .52, -.06), (.13, .52, .18), (-.13, .52, .18)]], linear("7fe3f0"))
    body.add(canopy)
    body.box(0, .52, .06, .2, .025, .2, second)
    for x in (-1, 1):
        body.box(x * .24, .38, .66, .04, .17, .1, "23252b")
        body.box(x * .2, .22, -.79, .13, .06, .06, "fff6cf")
        body.box(x * .2, .27, .73, .14, .06, .06, "ff5140")
        body.box(x * .4, .54, .68, .03, .1, .24, main)
        for z, size in ((-.47, .15), (.46, .18)):
            wheel = Mesh().round(0, -.08, 0, [(0, size), (.16, size)], "1c1d21", 9).turned((0, 0, 0), z=90)
            hub = [(x * .455, size + math.sin(k * math.tau / 6) * size * .5, z + math.cos(k * math.tau / 6) * size * .5) for k in range(6)]
            body.add(wheel.moved(x * .37, size, z)).face(hub, linear("c9ced6"))
    body.box(0, .55, .68, .84, .035, .22, second)
    body.box(0, 0, -.5, .05, .1, .16, "23252b")  # The guide pin in the slot.
    return body


class Scenery(Mesh):
    """Things around the track. They keep off the road and off each other."""

    def __init__(self, points, reach):
        super().__init__()
        self.points, self.reach, self.taken = points, reach, []

    def free(self, x, z, size):
        return (all(math.hypot(x - p[0], z - p[2]) > size + 3.1 for p in self.points)
                and all(math.hypot(x - a, z - b) > size + c for a, b, c in self.taken))

    def put(self, thing, size, x=None, z=None, turn=None, tries=400):
        for _ in range(tries if x is None else 1):
            a = rng.uniform(-self.reach[0], self.reach[0]) if x is None else x
            b = rng.uniform(-self.reach[1], self.reach[1]) if z is None else z
            if self.free(a, b, size):
                self.taken.append((a, b, size))
                self.add(thing.turned((0, 0, 0), y=rng.uniform(0, 360) if turn is None else turn).moved(a, 0, b))
                return True
        return False


def ball_toy(r, a, b):
    ball = Mesh().ball(0, r, 0, r, r, r, a, 16, 10)
    return ball.painted(lambda x, y, z: abs(y - r) < r * .25, b)


def bear():
    fur, light, dark = "a8703f", "e2b984", "2c1c12"
    mesh = Mesh().ball(0, 1.5, 0, 1.25, 1.45, 1.1, fur, 14, 9).ball(0, 1.45, -.45, .85, 1, .8, light, 12, 8)
    mesh.ball(0, 3.55, -.1, 1.1, 1, 1, fur, 14, 9).ball(0, 3.3, -.95, .48, .38, .35, light, 10, 6)
    mesh.ball(0, 3.45, -1.3, .16, .12, .1, dark, 8, 5)
    for x in (-1, 1):
        mesh.ball(x * .85, 4.4, 0, .42, .42, .22, fur, 10, 6).ball(x * .85, 4.4, -.15, .25, .25, .15, light, 8, 5)
        mesh.ball(x * .4, 3.8, -.95, .1, .13, .08, dark, 6, 4)
        mesh.ball(x * 1.25, 1.9, -.35, .42, .85, .45, fur, 10, 6)
        mesh.ball(x * .8, .5, -1.15, .5, .5, .9, fur, 10, 6).ball(x * .8, .5, -1.95, .33, .33, .15, light, 8, 5)
    return mesh.box(0, 2.55, -.85, .8, .3, .3, "d23a3a")


def blocks():
    colors = ["e2574c", "3f8fd2", "f2c14e", "6ab58a", "8c6bb8", "ee8a3c"]
    mesh = Mesh()
    for x, y, z in ((-.95, 0, 0), (.95, 0, .1), (0, 1.8, 0)):
        color = rng.choice(colors)
        cube = Mesh().box(0, 0, 0, 1.8, 1.8, 1.8, color)
        for side in range(4):
            cube.add(Mesh().box(0, .4, -.92, 1, 1, .04, "fbf3df").turned((0, 0, 0), y=side * 90))
        mesh.add(cube.turned((0, 0, 0), y=rng.uniform(-14, 14)).moved(x, y, z))
    return mesh


def pencil(color, long=7):
    mesh = Mesh().round(0, 0, 0, [(0, .3), (.5, .3), (.7, .32), (long, .32), (long + .8, .1), (long + 1.05, .01)],
                        ["ef8bb0", "c9ced6", color, "e8c894", "2b2b33"], 6)
    return mesh.turned((0, 0, 0), z=90).moved(long / 2, .32)


def books():
    mesh, y = Mesh(), 0
    for color, w, d, h in (("35507a", 6, 4.4, .8), ("b8483f", 5.4, 4, .65), ("4f8f6b", 4.8, 3.6, .9)):
        book = Mesh().box(0, 0, 0, w, h, d, color).box(.08, .1, -.06, w - .1, h - .2, d, "f6efdc")
        mesh.add(book.turned((0, 0, 0), y=rng.uniform(-12, 12)).moved(0, y))
        y += h
    return mesh


def flower(color, tall=1.4):
    mesh = Mesh().round(0, 0, 0, [(0, .05), (tall, .04)], "4f8a3a", 5)
    for k in range(6):
        a = k * math.tau / 6
        side, far = (-math.sin(a) * .15, math.cos(a) * .15), (math.cos(a), math.sin(a))
        mesh.face([(far[0] * .05, tall, far[1] * .05), (far[0] * .28 + side[0], tall + .06, far[1] * .28 + side[1]), (far[0] * .46, tall, far[1] * .46),
                   (far[0] * .28 - side[0], tall + .06, far[1] * .28 - side[1])], linear(color))
    mesh.ball(0, tall + .04, 0, .15, .11, .15, "f7c93e", 5, 3)
    return mesh.box(.18, tall * .4, 0, .4, .04, .16, "5fa345")


def tuft(colors):
    mesh = Mesh()
    for _ in range(5):
        mesh.add(flower(rng.choice(colors), rng.uniform(.9, 1.8)).moved(rng.uniform(-.9, .9), 0, rng.uniform(-.9, .9)))
    return mesh


def pot(color):
    mesh = Mesh().round(0, 0, 0, [(0, .9), (1.7, 1.25), (1.7, 1.45), (2.2, 1.5), (2.2, 1.25), (2, 1.2)], color, 14)
    mesh.ball(0, 2.7, 0, 1.4, 1.1, 1.4, "4f9145", 10, 6)
    for k in range(12):
        a, r = k * 2.4, .5 + .8 * (k % 3) / 2
        mesh.ball(math.cos(a) * r, 3.6 - r * .45, math.sin(a) * r, .22, .22, .22, rng.choice(["f27d8d", "ffd23e", "fff4e6"]), 6, 4)
    return mesh


def mushroom():
    mesh = Mesh().round(0, 0, 0, [(0, .35), (1, .25)], "f3e9d6", 8)
    mesh.round(0, .9, 0, [(0, .95), (.35, .85), (.65, .5), (.78, .02)], "d8473c", 12)
    for k in range(5):
        a = k * 1.26
        mesh.ball(math.cos(a) * .6, 1.4, math.sin(a) * .6, .14, .08, .14, "fff4e6", 6, 4)
    return mesh


def can():
    mesh = Mesh().round(0, 0, 0, [(0, 1.4), (2.6, 1.2), (2.6, 1.05), (2.2, 1.05)], "3f9d8b", 14)
    spout = Mesh().round(0, 0, 0, [(0, .3), (3, .18), (3.1, .5), (3.25, .5)], "3f9d8b", 8)
    mesh.add(spout.turned((0, 0, 0), z=-48).moved(1.1, .7))
    for k in range(9):
        a = math.radians(-70 + k * 22)
        mesh.box(-1.2 - math.cos(a) * .95, 1.55 + math.sin(a) * 1.1, 0, .28, .42, .3, "2f7c6e")
    return mesh


def fence(length):
    mesh = Mesh().box(0, .8, 0, length, .25, .15, "e9e2d2").box(0, 2.1, 0, length, .25, .15, "e9e2d2")
    for k in range(int(length / 1.1)):
        x = -length / 2 + .55 + k * 1.1
        mesh.loft([[(x - .32, 0, -.2), (x + .32, 0, -.2), (x + .32, 0, .0), (x - .32, 0, .0)],
                   [(x - .32, 2.8, -.2), (x + .32, 2.8, -.2), (x + .32, 2.8, .0), (x - .32, 2.8, .0)],
                   [(x - .02, 3.2, -.2), (x + .02, 3.2, -.2), (x + .02, 3.2, .0), (x - .02, 3.2, .0)]], linear("fbf6ea"))
    return mesh


def planet(r, color, band, ring_color=None):
    mesh = Mesh().ball(0, r + .5, 0, r, r, r, color, 18, 12)
    mesh.painted(lambda x, y, z: abs(y - r - .5) % (r * .5) < r * .17, band)
    mesh.round(0, 0, 0, [(0, r * .55), (.35, r * .5), (.7, r * .2)], "4a5178", 12)
    if ring_color:
        mesh.round(0, r + .5, 0, [(0, r * 1.75), (.06, r * 1.75)], ring_color, 28)
    return mesh


def rocket():
    mesh = Mesh().round(0, 1, 0, [(0, .8), (1.2, 1.15), (3.4, 1.1), (4.6, .75), (5.8, .02)], ["d23a3a", "f3efe6", "f3efe6", "d23a3a"], 14)
    for k in range(3):
        fin = Mesh().loft([[(.8, 0, -.12), (2.1, 0, -.12), (2.1, 0, .12), (.8, 0, .12)],
                           [(.9, 2.4, -.12), (1.1, 2.4, -.12), (1.1, 2.4, .12), (.9, 2.4, .12)]], linear("0f8fc4"))
        mesh.add(fin.turned((0, 0, 0), y=k * 120 + 30))
    mesh.ball(0, 3.6, -1, .45, .45, .25, "7fe3f0", 10, 6)
    return mesh


def star(r, color):
    mesh = Mesh()
    rim = [(math.cos(k * math.pi / 5) * (r if k % 2 == 0 else r * .45), math.sin(k * math.pi / 5) * (r if k % 2 == 0 else r * .45))
           for k in range(10)]
    for (a, b), (c, d) in zip(rim, rim[1:] + rim[:1]):
        mesh.face([(a, .06, b), (c, .06, d), (0, .3, 0)], linear(color))
    return mesh


def moon_lamp():
    mesh = Mesh().round(0, 0, 0, [(0, 1.5), (.4, 1.4), (.7, .3), (4.4, .25)], "4a5178", 14)
    return mesh.ball(0, 6, 0, 1.8, 1.8, 1.8, "fff1b8", 18, 12)


def pancakes():
    mesh = Mesh().round(0, 0, 0, [(0, 2.2), (.15, 2.3), (.35, 3.9), (.45, 3.9), (.3, 2.6)], "f4f6fa", 28)
    for k in range(4):
        x, z = rng.uniform(-.15, .15), rng.uniform(-.15, .15)
        mesh.round(x, .3 + k * .45, z, [(0, 2.15), (.12, 2.3), (.32, 2.3), (.44, 2.1)], ["d99a4e", "f0c987", "c47c34"], 20)
    mesh.round(0, 2.1, 0, [(0, 1.5), (.08, 1.4)], "a8541c", 16)
    for x, z, drop in ((1.6, .8, 1.1), (-1.9, -.4, .9), (.4, -2, 1.2)):
        mesh.ball(x * .9, 2.12, z * .9, .5, .07, .5, "a8541c", 8, 4).ball(x * 1.16, 2.1 - drop / 2, z * 1.16, .16, drop / 2, .16, "a8541c", 6, 5)
    return mesh.box(0, 2.15, 0, .9, .4, .9, "ffe98a")


def mug(color):
    mesh = Mesh().round(0, 0, 0, [(0, 1.2), (.15, 1.35), (2.9, 1.4), (2.9, 1.2), (2.5, 1.2)], color, 18)
    mesh.round(0, 2.45, 0, [(0, 1.2), (.02, 1.2)], "5b3219", 18)
    for k in range(9):
        a = math.radians(-75 + k * 19)
        mesh.box(1.35 + math.cos(a) * .75, 1.35 + math.sin(a) * .85, 0, .28, .38, .34, color)
    return mesh


def fruit(color, r):
    return Mesh().ball(0, r, 0, r, r * .95, r, color, 14, 9).round(0, r * 1.85, 0, [(0, .06), (.35, .05)], "5a3d20", 5).box(.22, r * 1.95, 0, .45, .05, .25, "5fa345")


def toast():
    return Mesh().box(0, 0, 0, 2.8, .5, 2.6, "b9793c", "f0cf95").box(0, .5, 0, 1.2, .16, 1.1, "ffe98a")


def fork():
    mesh = Mesh().box(0, .05, 1.2, .3, .1, 4.4, "c9ced6").box(0, .05, -1.3, 1, .1, .8, "c9ced6")
    for x in (-.4, -.13, .13, .4):
        mesh.box(x, .05, -2.4, .12, .1, 1.6, "c9ced6")
    return mesh


def rug(mesh, x, z, rings, height=.14, sides=48):
    """Rings side by side, not stacked: stacked ones would flicker from far away."""
    mesh.round(x, 0, z, [(0, rings[0][0]), (height - .02, rings[0][0])], rings[0][1], sides)
    turn = [(math.cos(k * math.tau / sides), math.sin(k * math.tau / sides)) for k in range(sides + 1)]
    for index, (r, color) in enumerate(rings):
        inner = rings[index + 1][0] if index + 1 < len(rings) else 0
        for a, b in zip(turn, turn[1:]):
            corners = [(x + c[0] * size, height, z + c[1] * size) for c, size in ((a, inner), (b, inner), (b, r), (a, r))]
            mesh.face(corners if inner else corners[1:], linear(color))


def scenery(number, points):
    middle = [sum(f(p[k] for p in points) for f in (min, max)) / 2 for k in (0, 2)]
    out = Scenery(points, (47, 31))
    if number == 0:
        for row in range(-26, 27):
            shift = rng.uniform(-9, 9)
            for part in range(-7, 8):
                tint = shade(linear("c08a55"), rng.uniform(.86, 1.08))
                out.box(part * 18 + shift, -.4, row * 3.4, 17.93, .4, 3.34, tint, tint)
        rug(out, -5, 2.6, [(7.05, "35507a"), (6.07, "f3e6c8"), (5.4, "d9594c"), (3.28, "f3e6c8"), (2.62, "4f9d94")])
        out.put(bear(), 2.5, -5, 2.8, 200)
        out.put(bear(), 2.6, -22, -16, 200)
        for thing, size in ((books(), 3.7), (blocks(), 2.3), (blocks(), 2.3), (blocks(), 2.3), (books(), 3.7), (blocks(), 2.3),
                            (ball_toy(1.7, "3f8fd2", "fff4e6"), 1.8), (ball_toy(1.3, "e2574c", "f2c14e"), 1.4), (ball_toy(1.5, "6ab58a", "fff4e6"), 1.6),
                            (blocks(), 2.3), (blocks(), 2.3), (books(), 3.7)):
            out.put(thing, size)
        for color in ("e2574c", "3f8fd2", "f2c14e", "6ab58a", "8c6bb8", "ee8a3c", "3f8fd2"):
            out.put(pencil(color), 3)
    elif number == 1:
        for row in range(-24, 25):
            tint = linear("6fae45") if row % 2 else linear("62a03c")
            out.box(row * 5, -.4, 0, 5, .4, 200, tint, tint)
        for k in range(-8, 9):
            out.put(fence(10.5), 1, k * 10.6, -19.5, 0)
        out.put(can(), 2.8, 0, 11.5, 25)
        for x in (-15.5, 15.5):
            out.put(pot("c96f43"), 1.6, x, 0, 0)
        for _ in range(5):
            out.put(pot("c96f43"), 1.8)
        for _ in range(12):
            out.put(mushroom(), 1.1)
        for _ in range(46):
            out.put(tuft(["f27d8d", "fff4e6", "c58be8", "ffb347", "f7d35e"]), 1.2)
        for _ in range(30):
            r = rng.uniform(.3, .8)
            out.put(Mesh().ball(0, r * .3, 0, r, r * .6, r * .8, rng.choice(["9a9da6", "b3b0a6"]), 7, 5), r)
    elif number == 2:
        out.box(0, -.4, 0, 260, .4, 200, "2b2f63", "343a78")
        rug(out, 10, -2.5, [(8.5, "4b3f94"), (6.5, "5a4fb0"), (4.2, "7a6bd0")])
        out.put(rocket(), 2.5, 10, -2.5, 20)
        out.put(moon_lamp(), 2, 1.5, 4.5, 0)
        out.put(moon_lamp(), 2, 42, -20, 0)
        for r, a, b, c in ((2.6, "e58a4c", "f3c48a", "f3dfae"), (2, "5fb0d8", "d9f0f7", None), (1.6, "d86a8c", "f3b4c6", None),
                           (3, "8a78d8", "c5b8f4", "e5dcff"), (1.8, "6ab58a", "c4ecd4", None), (2.2, "e2574c", "f2c14e", None)):
            out.put(planet(r, a, b, c), r * (1.8 if c else 1.1))
        for _ in range(60):
            r = rng.uniform(.4, 1)
            out.put(star(r, rng.choice(["ffe27a", "fff4c8", "a9d8ff"])), r)
    else:
        for x in range(-34, 35):
            for z in range(-27, 28):
                tint = linear(("fdf8ee", "f2b9b4", "f2b9b4", "dd6a66")[x % 2 + 2 * (z % 2)])
                out.box(x * 3.4, -.4, z * 3.4, 3.4, .4, 3.4, tint, tint)
        out.put(pancakes(), 3.9, 12, 13, 0) or out.put(pancakes(), 3.9)
        out.put(mug("3f8fd2"), 1.9, 13, 11, 30) or out.put(mug("3f8fd2"), 2)
        for thing, size in ((pancakes(), 4), (mug("f2c14e"), 2.2), (toast(), 1.9), (toast(), 1.9), (fruit("ee8a3c", 1.3), 1.4),
                            (fruit("d8322f", 1.2), 1.3), (fruit("ee8a3c", 1.3), 1.4), (fruit("8cc04a", 1.2), 1.3), (fork(), 2.6), (fork(), 2.6),
                            (mug("6ab58a"), 2.2), (fruit("d8322f", 1.2), 1.3), (toast(), 1.9), (pancakes(), 4)):
            out.put(thing, size)
        for _ in range(26):
            r = rng.choice([.32, .4])
            berry = Mesh().ball(0, r, 0, r, r, r, rng.choice(["3e4c9e", "4a58ae", "c22f45"]), 8, 5)
            out.put(berry if rng.random() < .7 else Mesh().box(0, 0, 0, .8, .8, .8, "fffdf6"), .7)
    return out


STYLE = [  # Wall, road, and the scene's light.
    ("f2c14e", "4b4f5c", {"ambient": [.56, .55, .58], "sunlight": [1, .86, .64], "direction": [-.5, .85, .4]}, [[.95, .8, .6], [.98, .9, .76]]),
    ("e8e4d8", "565a63", {"ambient": [.5, .56, .62], "sunlight": [1, .9, .66], "direction": [.55, .8, .45]}, [[.3, .62, .92], [.7, .88, .96]]),
    ("57e0e6", "3a3d63", {"ambient": [.42, .42, .68], "sunlight": [.42, .46, .7], "direction": [.3, .9, .3], "local_lights": [
        {"kind": "point", "position": [1.5, 6.4, 7], "color": [1, .82, .5], "range": 26, "intensity": 2.4},
        {"kind": "point", "position": [10, 5, -2.5], "color": [.6, .45, 1], "range": 20, "intensity": 2},
        {"kind": "point", "position": [3, 7, -10.5], "color": [.3, .9, 1], "range": 18, "intensity": 2}]}, [[.03, .03, .12], [.1, .1, .3]]),
    ("4f9d94", "5a5560", {"ambient": [.58, .57, .58], "sunlight": [.95, .84, .66], "direction": [-.6, .75, -.3]}, [[.96, .86, .72], [1, .93, .82]]),
]
SOUNDS = ["count-in", "race-start", "lap", "skid", "boom", "clear", "turn", "rev", "pop"]


def box(points):
    low, high = ([f(p[k] for p in points) for k in range(3)] for f in (min, max))
    center = [round((a + b) / 2, 2) for a, b in zip(low, high)]
    size = [round(b - a + extra, 2) for a, b, extra in zip(low, high, (6, .8, 6))]
    return {"center": center, "size": size}


def cars():
    return [{"id": f"car-{index}", "position": [0, 0, 0], "movable": True, "components": {
        "asset": f"racer-{name}-0", "frames": [f"racer-{name}-{k}" for k in range(1, len(ANGLES))],
        "pbr": {"roughness": .35, "metallic": .15}}} for index, name in enumerate(PAINT)]


def scene(name, number, entities, music, gain, area):
    wall, _, light, sky = STYLE[number]
    points = LINES[number][2]
    return {"version": 1, "id": name, "gameplay": "gallery-tabletop-circuit", "orientation": "dynamic", "fixed_camera": True, "free_mouse": True,
            "vertical_fov": 34, "cameras": [{"id": "main", "main": True, "fit": {"area": "track", "box": box(points)}}],
            "music": {"asset": music, "gain": gain}, "required": [f"ui-{name}", *SOUNDS],
            "ambient": sky[1], "sky": sky, "fog": [150, 320],
            "lighting": {**light, "shadows": {"center": [box(points)["center"][0], 0, 0], "radius": area, "resolution": 4096, "strength": .62}},
            "entities": entities}


def tables():
    rows = ["//! Made by source/build.py from the splines in source/tracks.py. Do not edit.", "",
            "/// Pitch in degrees of each mesh of a car.", f"pub const ANGLES: [f32; {len(ANGLES)}] = {[float(a) for a in ANGLES]};", "",
            "pub struct Track {", "    pub name: &'static str,", "    pub length: f64,", "    /// Degrees that the line turns in a lap.",
            "    pub turn: f64,", "    /// Center and size of the box around the track.", "    pub area: [[f32; 3]; 2],",
            "    /// x, y, z, yaw, pitch and sideways curvature, evenly spaced.", "    pub points: &'static [[f32; 6]],", "}", "",
            f"pub const TRACKS: [Track; {len(LINES)}] = ["]
    for track, (length, turn, points) in zip(tracks.TRACKS, LINES):
        around = box(points)
        rows += ["    Track {", f"        name: \"{track['name']}\",", f"        length: {length:.4f},", f"        turn: {float(turn)},",
                 f"        area: [{[float(v) for v in around['center']]}, {[float(v) for v in around['size']]}],", "        points: &["]
        rows += ["            [" + ", ".join(f"{round(v, 4) + 0.:.4f}".rstrip("0").rstrip(".") + ("." if f"{round(v, 4) + 0.:.4f}".endswith("0000") else "")
                                             for v in p) + "]," for p in points]
        rows += ["        ],", "    },"]
    rows.append("];")
    (HERE.parent / "gameplay/src/tracks.rs").write_text("\n".join(rows) + "\n")


LINES = [tracks.line(track) for track in tracks.TRACKS]


def main():
    total = 0
    for name, colors in PAINT.items():
        body = car(*colors)
        print(f"racer-{name}: {len(body.vertices) // 3} triangles")
        for k, angle in enumerate(ANGLES):
            turned = Mesh().add(body).turned((0, 0, 0), x=angle)
            turned.save(SAMPLE, f"racer-{name}-{k}")
    for number, (track, (_, _, points)) in enumerate(zip(tracks.TRACKS, LINES)):
        wall, tarmac = STYLE[number][:2]
        one = road(track, points, wall, tarmac).save(SAMPLE, f"racers-track-{number + 1}")
        two = scenery(number, points).save(SAMPLE, f"racers-set-{number + 1}")
        total += one + two
        print(f"{track['name']}: {one} triangles of track and {two} of scenery")
    scenes = HERE.parent / "scenes"
    everything = []
    for number in range(1, 5):
        for kind in ("track", "set"):
            everything.append({"id": f"{kind}-{number}", "position": [0, 0, 0], "movable": True, "components": {"asset": f"racers-{kind}-{number}"}})
        own = [{"id": kind, "position": [0, 0, 0], "components": {"asset": f"racers-{kind}-{number}"}} for kind in ("track", "set")]
        name = f"racers-{number}"
        (scenes / f"{name}.json").write_text(json.dumps(scene(name, number - 1, own + cars(), "music-loopster", .16, 38)) + "\n")
    (scenes / "racers.json").write_text(json.dumps(scene("racers", 0, everything + cars(), "music-loopster", .16, 38)) + "\n")
    tables()


if __name__ == "__main__":
    main()
