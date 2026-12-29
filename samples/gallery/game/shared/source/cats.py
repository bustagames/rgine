"""The white and gray cat of the gallery, and her small boxy body for Sky Steps and Grove Quest."""
from shapes import Mesh

WHITE, GRAY, DEEP, PINK = "f6f3ef", "6d6a77", "55525f", "f0a3a6"
GOLD, PUPIL, COLLAR, BELL = "e8b52e", "1f1b26", "2f7fd6", "ffc93c"


def markings(mesh, center, size):
    """Paint the gray cap on a white head that looks to -Z.

    The gray covers the ears and the eyes and hangs lower on her right cheek,
    at +X. A white blaze runs from the forehead to the muzzle."""
    def at(field):
        return lambda *p: field(*((a - b) / c for a, b, c in zip(p, center, size)))
    right, left = lambda x, y, z: y + .25 - .15 * z, lambda x, y, z: y + .1
    blaze = [lambda x, y, z, side=side: .3 * (.95 - y) - side * x for side in (-1, 1)]
    for field in (lambda x, y, z: x, lambda x, y, z: z, right, left, *blaze):
        mesh.cut(at(field))
    mesh.painted(at(lambda *p: (right if p[0] > 0 else left)(*p) > 0), GRAY)
    return mesh.painted(at(lambda *p: p[2] < 0 and all(edge(*p) > 0 for edge in blaze)), WHITE)


def cat(legs=(0, 0), arms=(0, 0), hop=0., tail=0., sword=None):
    """Legs and arms swing forward by degrees. The cat looks to -Z and is 1.2 units tall."""
    body = Mesh()
    for i, side in enumerate((-1, 1)):
        leg = Mesh().box(0, 0, 0, .17, .24, .2, WHITE).box(0, -.02, -.03, .19, .12, .27, WHITE)
        body.add(leg.turned((0, .24, 0), x=legs[i]).moved(.13 * side, 0, 0))
        arm = Mesh().box(0, -.27, 0, .12, .28, .14, WHITE).box(0, -.33, 0, .13, .1, .15, WHITE)
        if i == 1 and sword is not None:
            arm.box(0, -.32, -.1, .16, .06, .1, "8a5a3a").box(0, -.31, -.55, .05, .05, .85, "e8f4ff", "ffffff").box(0, -.36, -.14, .2, .14, .05, "ffc84a")
        body.add(arm.turned((0, 0, 0), x=arms[i], z=8 * side).moved(.27 * side, .56, 0))
    body.box(0, .2, 0, .4, .4, .3, WHITE)
    body.box(0, .54, 0, .44, .08, .36, COLLAR).box(0, .47, -.2, .1, .1, .06, BELL)
    head = markings(Mesh().box(0, .62, 0, .56, .4, .44, WHITE), (0, .82, 0), (.28, .2, .22))
    head.box(0, .66, -.23, .2, .11, .07, "ffffff").box(0, .75, -.25, .08, .05, .06, PINK).box(-.065, .7, -.255, .05, .04, .03, GRAY)
    for side in (-1, 1):
        head.box(.15 * side, .8, -.215, .11, .12, .03, GOLD).box(.145 * side, .8, -.225, .05, .12, .03, PUPIL)
        ear = Mesh().round(0, 0, 0, [(0, .15), (.21, 0)], GRAY, 4, .6).round(0, .015, -.045, [(0, .09), (.13, 0)], PINK, 4, .6)
        head.add(ear.moved(.17 * side, 1, .02))
    body.add(head)
    brush = Mesh().round(0, 0, 0, [(0, .05), (.2, .15), (.42, .14)], GRAY, 6).round(0, .42, 0, [(0, .14), (.2, 0)], DEEP, 6)
    body.add(brush.turned((0, 0, 0), x=62 + tail).moved(0, .3, .13))
    return body.moved(0, hop, 0)


def save():
    frames = {
        "stand": cat(), "run-0": cat((38, -38), (-34, 34), .03, 8), "run-1": cat((6, -6), (-6, 6), .07), "run-2": cat((-38, 38), (34, -34), .03, 8), "run-3": cat((-6, 6), (6, -6), .07),
        "jump": cat((-30, 24), (150, 150), 0, 26), "fall": cat((18, -12), (110, 110), 0, -30),
        "blade": cat(sword=1), "blade-0": cat((38, -38), (-34, 20), .03, 8, 1), "blade-1": cat((-38, 38), (34, -20), .03, 8, 1),
        "slash-0": cat((-14, 18), (-20, 130), 0, 0, 1), "slash-1": cat((-24, 24), (-30, 50), 0, 0, 1),
    }
    for name, mesh in frames.items():
        mesh.save("shared", "kit-" + name)
    return list(frames)


if __name__ == "__main__":
    print(save())
