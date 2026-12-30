"""Rebuild the doors and effects of Ember Depths.

level.py writes the level, and import_models.py the robots, guns and other items."""
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "shared/source"))
from parts import normal, part  # noqa: E402
from shapes import Mesh, linear, shade  # noqa: E402
from surfaces import PLAIN, save as save_textured, spot  # noqa: E402

SAMPLE = "ember-depths"
KEYS = {"blue": "4a9dff", "gold": "ffc83d", "red": "ff4b3a"}


def lit(mesh, glow=()):
    """The scene has no sun, so shade each triangle by its direction."""
    for i in range(0, len(mesh.vertices), 3):
        a, b, c = (p for p, _ in mesh.vertices[i:i + 3])
        u, v = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        size = math.hypot(*n) or 1
        k = .62 + .3 * n[1] / size + .16 * abs(n[2]) / size
        for j in range(i, i + 3):
            point, color = mesh.vertices[j]
            if color not in glow:
                mesh.vertices[j] = (point, shade(color, k))
    return mesh


METAL = "6c7078"
EYE = linear("fff04a")


def boom(step):
    mesh = Mesh()
    size = (.35, .8, 1.15, 1.35)[step]
    mesh.ball(0, 0, 0, size * .6, size * .6, size * .6, ("fffbd0", "ffd24a", "ff7a2a", "5a2a24")[step], 9, 6)
    for i in range(14):
        a, b = i * 2.4, math.sin(i * 1.9)
        r = (.13, .16, .13, .07)[step]
        mesh.ball(math.cos(a) * size, b * size, math.sin(a) * size, r, r, r, ("fff2a0", "ffb03a", "e5401f")[i % 3], 5, 3)
    return mesh


def blood(step):
    """Short green droplets that mark an enemy defeat."""
    mesh = Mesh()
    spread = (.16, .55, .82)[step]
    for i in range(12):
        angle = i * math.tau / 12 + .25
        height = (1.22, 1.45, .72)[step] + .22 * math.sin(i * 2.3)
        radius = (.09, .075, .055)[step]
        mesh.ball(math.cos(angle) * spread, height,
                  math.sin(angle) * spread, radius, radius * 1.5, radius,
                  ("63ed65", "37ba55", "a5f280")[i % 3], 5, 4)
    return mesh


def build():
    def save(mesh, name, plain=False):
        (mesh if plain else lit(mesh, (EYE, shade(EYE, 1.15)))).save(SAMPLE, name)
    for i in range(4):
        save(boom(i), f"boom-{i}", True)
    for i in range(3):
        save(blood(i), f"blood-{i}", True)
    for color, code in KEYS.items():
        # The picture covers half of the front, and the back is the front turned around.
        # The bevel around the leaves glows in the key's colour.
        door, glow = [], linear(code)
        for face, material in part("door"):
            nx, ny, nz = normal(face)
            rim = material == "Frame" and .15 < abs(nz) < .97 and all(abs(p[0]) < 2.2 for p in face)
            for turn in (1, -1) if material != "Frame" else (1,):
                for x, y, z in face:
                    light = 1.5 * (.62 + .3 * ny + .3 * abs(nz))
                    door.append(((x * turn, y, z * turn), glow if rim else (light,) * 3, PLAIN if rim else spot("door-" + color, abs(x) / 3, 1 - y / 4)))
        save_textured("depths-door-" + color, door)
    gate = Mesh()
    for i in range(13):
        gate.box(i * .48 - 2.88, 0, 0, .1, 4, .1, METAL)
    save(gate.box(0, 1, 0, 6, .14, .14, "ffb03a").box(0, 2.6, 0, 6, .14, .14, "ffb03a"), "depths-lift-gate")
    flash = Mesh()
    for i in range(5):
        flash.add(Mesh().round(0, 0, 0, [(0, .035), (.2, 0)], "fff2a0" if i % 2 else "ffb03a", 4).turned((0, 0, 0), z=i * 72))
    save(flash.ball(0, 0, 0, .06, .06, .06, "ffffff", 6, 4).moved(scale=(.6, .6, .6)), "gun-flash", True)
    fire = Mesh().ball(0, 0, 0, .17, .17, .17, "ffd24a", 7, 5)
    for i in range(6):
        fire.add(Mesh().round(0, .1, 0, [(0, .08), (.2, 0)], "ff6a2a", 4).turned((0, 0, 0), x=i * 60, z=i * 40))
    save(fire, "shot-fire", True)
    save(Mesh().ball(0, 0, 0, .16, .16, .26, "e8fdff", 7, 5).ball(0, 0, .2, .1, .1, .3, "4ac8ff", 6, 4), "shot-plasma", True)


if __name__ == "__main__":
    build()
