"""Build the car, its wheels and the street with the standard library.

Run from any folder: python3 samples/gallery/game/parallel-parking/source/models.py

Every shape starts from the numbers below. The body follows the outline that
gameplay/src/lot.rs uses for collisions.
"""
import math
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "shared/source"))
from shapes import Mesh, linear  # noqa: E402

SAMPLE = "parallel-parking"
MODELS = Path(__file__).resolve().parents[1] / "assets/models"

# Sections of the car. The scene chooses a surface for each.
PAINT, GLASS, TRIM, FRONT, REAR = range(5)
RUBBER, METAL = range(2)

OUTLINE = [(.468, -2.362), (.835, -2.244), (.965, -2.043),
           (.953, 1.48), (.8265, 1.595), (.47, 1.675)]


def save_sections(name, mesh):
    """RGM3: triangles sorted by section, with one flat normal each. `mesh` uses
    section numbers as colours."""
    sections = {}
    for i in range(0, len(mesh.vertices), 3):
        corners = [p for p, _ in mesh.vertices[i:i + 3]]
        u, v = ([q[k] - corners[0][k] for k in range(3)] for q in corners[1:])
        normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        size, long = math.hypot(*normal), math.hypot(*u)
        if size < 1e-9:
            continue
        normal, tangent = [n / size for n in normal], [n / long for n in u]
        sections.setdefault(mesh.vertices[i][1], []).append(b"".join(
            struct.pack("<15f", *p, 1, 1, 1, 0, 0, *normal, *tangent, 1) for p in corners))
    table = b"".join(struct.pack("<2I", key, len(faces)) for key, faces in sorted(sections.items()))
    (MODELS / f"{name}.rgm").write_bytes(
        b"RGM3" + struct.pack("<I", len(sections)) + table
        + b"".join(b"".join(faces) for _, faces in sorted(sections.items())))


def ring(y, inset=0.):
    side = [(x - inset, y, z + (inset if z < 0 else -inset)) for x, z in OUTLINE]
    return side + [(-x, y, z) for x, y, z in reversed(side)]


def mirrored(*points):
    return [(-x, y, z) for x, y, z in points]


def slope(p):
    """The hood falls toward the nose and the trunk a little toward the tail."""
    x, y, z = p
    fall = .17 * max(0, (-1.15 - z) / 1.21) ** 1.4 + .05 * max(0, (z - 1.1) / .575)
    return x, y - fall * max(0, y - .12) / .52, z


def framed(mesh, corners, center, width, glazed):
    """A window between four corners with a painted frame around it."""
    middle = [sum(p[k] for p in corners) / 4 for k in range(3)]
    inner = []
    for p in corners:
        way = [m - q for m, q in zip(middle, p)]
        share = width * 1.5 / math.hypot(*way)
        inner.append(tuple(q + w * share for q, w in zip(p, way)))
    for i in range(4):
        j = (i + 1) % 4
        mesh.face([corners[i], corners[j], inner[j], inner[i]], PAINT, center)
    if glazed:
        mesh.face(inner, GLASS, center)


def car(glazed):
    body = Mesh()

    def both(points, color, center):
        body.face(points, color, center)
        body.face(mirrored(*points), color, center)
    body.loft([ring(0, .07), ring(.1, .015), ring(.17)], TRIM, (True, False))
    body.loft([ring(.17), ring(.47), ring(.585, .035), ring(.635, .11)], PAINT, (False, True))
    for at in (-2.1, -1.75, -1.4, 1.1, 1.4):
        body.cut(lambda x, y, z, at=at: z - at)
    # Dark arches around the wheels, just outside the body.
    for z in (-1.4456, .8783):
        arch = [(.969, 0, z + .42)] + [
            (.969, .42 * math.sin(a * math.pi / 12), z + .42 * math.cos(a * math.pi / 12)) for a in range(1, 12)
        ] + [(.969, 0, z - .42)]
        both(arch, TRIM, (0, .2, z))
    # Lamps, a dark grille and a bumper line.
    for part, color in [
        ([(.5, .27, -2.358), (.835, .27, -2.25), (.82, .4, -2.25), (.5, .4, -2.358)], FRONT),
        ([(.5, .34, 1.672), (.83, .34, 1.6), (.82, .47, 1.6), (.5, .47, 1.672)], REAR),
    ]:
        out = -.014 if part[0][2] < 0 else .014
        lamp = [(x, y, z + out) for x, y, z in part]
        both(lamp, color, (0, .3, 0))
    body.face([(-.42, .24, -2.375), (.42, .24, -2.375), (.42, .37, -2.375), (-.42, .37, -2.375)], TRIM, (0, .3, 0))
    # The cabin.
    low = [(-.83, .62, -1.13), (.83, .62, -1.13), (.83, .62, 1.13), (-.83, .62, 1.13)]
    high = [(-.63, .985, -.5), (.63, .985, -.5), (.63, .985, .68), (-.63, .985, .68)]
    center = (0, .75, 0)
    framed(body, [low[0], low[1], high[1], high[0]], center, .075, glazed)
    framed(body, [low[2], low[3], high[3], high[2]], center, .085, glazed)
    for side in (1, -1):
        def at(low_z, high_z, side=side):
            return [(.83 * side, .62, low_z), (.63 * side, .985, high_z)]
        (a, d), (b, c) = at(-1.13, -.5), at(.08, .08)
        framed(body, [a, b, c, d], center, .055, glazed)
        (a, d), (b, c) = at(.08, .08), at(1.13, .68)
        framed(body, [a, b, c, d], center, .055, glazed)
    body.loft([[(x, y - .004, z) for x, y, z in high], [(x * .9, 1, z * .9 + .01) for x, _, z in high]],
              PAINT, (False, True))
    # Mirrors, inside the widest part of the body.
    for side in (1, -1):
        x0, x1 = .81 * side, .96 * side
        body.loft([[(x0, y, -.865), (x1, y, -.85), (x1, y, -.795), (x0, y, -.795)] for y in (.625, .725)], PAINT)
    body.vertices = [(slope(p) if p[1] < .636 else p, c) for p, c in body.vertices]
    return body


def wheel():
    mesh, sides, r = Mesh(), 20, .35

    def circle(x, radius):
        return [(x, radius * math.cos(i * math.tau / sides), radius * math.sin(i * math.tau / sides))
                for i in range(sides)]
    mesh.loft([circle(-.105, .24), circle(-.12, .31), circle(-.095, r), circle(.095, r),
               circle(.12, .31), circle(.105, .24)], RUBBER)
    # Five spokes on both sides show how fast the wheel turns.
    for x in (.112, -.112):
        for i in range(5):
            a = i * math.tau / 5

            def at(radius, off, a=a, x=x):
                return (x, radius * math.cos(a) - off * math.sin(a), radius * math.sin(a) + off * math.cos(a))
            mesh.face([at(.03, -.045), at(.25, -.028), at(.25, .028), at(.03, .045)], METAL, (0, 0, 0))
        x += math.copysign(.004, x)
        mesh.face(circle(x, .07), METAL, (0, 0, 0))
        for inner, outer in zip(circle(x, .225), circle(x, .255)):
            k = circle(x, .225).index(inner)
            mesh.face([inner, outer, circle(x, .255)[(k + 1) % sides], circle(x, .225)[(k + 1) % sides]],
                      METAL, (0, 0, 0))
    return mesh


def flat(mesh, x0, x1, z0, z1, color, y=0.):
    mesh.face([(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)], color, (0, y - 1, 0))


# Letters as strokes on a field four wide and six high, from the bottom left.
STROKES = {
    "L": [(0, 0, 0, 6), (0, 0, 4, 0)],
    "E": [(0, 0, 0, 6), (0, 0, 4, 0), (0, 3, 3.3, 3), (0, 6, 4, 6)],
    "V": [(2, 0, 0, 6), (2, 0, 4, 6)],
    "1": [(2, 0, 2, 6), (2, 6, .8, 4.8)],
    "2": [(4, 0, 0, 0), (0, 0, 4, 3.8), (4, 3.8, 4, 6), (4, 6, 0, 6)],
    "3": [(0, 0, 4, 0), (4, 0, 4, 6), (0, 6, 4, 6), (1, 3, 4, 3)],
    "4": [(3, 0, 3, 6), (3, 6, 0, 2), (0, 2, 4, 2)],
}
# Center and length of each gap, and the side from which the sign reads.
LEVELS = [(1, -4.88, 12.06, 8.1, 1), (2, 4.77, -11.73, 6.7, -1), (3, 4.77, 13.07, 5.7, -1),
          (4, -4.88, -7.7, 4.9, 1)]


def sign(mesh, number, x, z, gap, side, color):
    bold = .42
    cursor = 0
    lines = []
    for letter in f"LEVEL {number}":
        lines += [(a + cursor, b, c + cursor, d) for a, b, c, d in STROKES.get(letter, [])]
        cursor += 5.4 if letter != " " else 2.6
    middle = (cursor - 1.4) / 2
    unit = min(.155, (gap - .8) / 2 / middle)
    for a, b, c, d in lines:
        long = math.hypot(c - a, d - b)
        ux, uy = (c - a) / long * bold, (d - b) / long * bold
        corners = [(a - ux - uy, b - uy + ux), (c + ux - uy, d + uy + ux),
                   (c + ux + uy, d + uy - ux), (a - ux + uy, b - uy - ux)]
        # Text runs along the street, and its top points to the curb.
        mesh.face([(x - side * (v - 3) * unit, .03, z - side * (u - middle) * unit) for u, v in corners],
                  color, (x, -1, z))


def street():
    mesh = Mesh()
    grass, road, line, curb = map(linear, ("5f9e4f", "4c535e", "eef0ea", "a9aca6"))
    # Lines end where the asphalt starts, so nothing overlaps.
    ways = [(-6.75, -6.55, curb), (-6.55, -6.35, road), (-6.35, -6.2, line), (-6.2, -.15, road),
            (.15, 6.2, road), (6.2, 6.35, line), (6.35, 6.55, road), (6.55, 6.75, curb)]
    far = 60
    for x0, x1, color in ways:
        flat(mesh, x0, x1, -far, far, color)
    z = -far
    while z < far:
        flat(mesh, -.15, .15, z, z + 2.4, line)
        flat(mesh, -.15, .15, z + 2.4, z + 6, road)
        z += 6
    # A mown lawn in two greens.
    light = tuple(c * 1.13 for c in grass)
    for side in (-1, 1):
        for i in range(14):
            a, b = 6.75 + i * 4, 6.75 + (i + 1) * 4
            flat(mesh, *sorted((side * a, side * b)), -far, far, light if i % 2 else grass)
    for level in LEVELS:
        sign(mesh, *level, linear("ffd34d"))
    mesh.save(SAMPLE, "parking-street")


def walls():
    mesh = Mesh()
    for x, z, w, d in ((0, -20, 76, 1), (0, 21, 76, 1), (37.5, .5, 1, 40), (-37.5, .5, 1, 40)):
        mesh.box(x, 0, z, w, 1.504, d, "b9b2a4", "d8d2c4")
    mesh.save(SAMPLE, "parking-walls")
    # Boards with a dark edge. The collision box is the same.
    ramp = Mesh()
    for i in range(5):
        ramp.box(0, -.25, -2 + i, 3, .5, 1, "b0793f" if i % 2 else "c48c4e", "c48c4e" if i % 2 else "d79f60")
    ramp.turned((0, 0, 0), x=-24.125).turned((0, 0, 0), y=88.62).moved(-10.2772, .7034, -13.4009)
    ramp.save(SAMPLE, "parking-ramp")


if __name__ == "__main__":
    MODELS.mkdir(parents=True, exist_ok=True)
    save_sections("parking-car", car(True))
    save_sections("parking-car-open", car(False))
    save_sections("parking-wheel", wheel())
    street()
    walls()
