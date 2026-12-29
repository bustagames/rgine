"""Rebuild the doors, effects and drawn items of Ember Depths.

level.py writes the level, and import_models.py the robots, guns and other items."""
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "shared/source"))
from parts import part  # noqa: E402
from shapes import Mesh, linear, shade  # noqa: E402

SAMPLE = "ember-depths"
METAL, DARK, BONE = "6c7078", "2b2a30", "e8dcc0"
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


EYE = linear("fff04a")


def boom(step):
    mesh = Mesh()
    size = (.35, .8, 1.15, 1.35)[step]
    mesh.ball(0, 0, 0, size * .6, size * .6, size * .6, ("fffbd0", "bff6ff", "5cc8ff", "2a5a9a")[step], 9, 6)
    for i in range(14):
        a, b = i * 2.4, math.sin(i * 1.9)
        r = (.13, .16, .13, .07)[step]
        mesh.ball(math.cos(a) * size, b * size, math.sin(a) * size, r, r, r, ("ffffff", "9beaff", "4aa8ff")[i % 3], 5, 3)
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
        # Two free double doors side by side fill the opening. Their trim shows the key's colour.
        door, paint = Mesh(), {"Main": linear("8a8c96"), "DarkGrey": linear("5c5d66"), "Black": linear(DARK), "Accent": linear(code), "DarkAccent": shade(linear(code), .55)}
        for x in (-1.5, 1.5):
            for face, material in part("Door_Double"):
                door.vertices += [((x + p[0] * 1.5 / 1.33, p[1] * 4 / 2.79, p[2] + .415), paint[material]) for p in face]
        save(door, "depths-door-" + color)
    gate = Mesh()
    for i in range(13):
        gate.box(i * .48 - 2.88, 0, 0, .1, 4, .1, METAL)
    save(gate.box(0, 1, 0, 6, .14, .14, "ffb03a").box(0, 2.6, 0, 6, .14, .14, "ffb03a"), "depths-lift-gate")
    # A heart. A red cross on white is the protected emblem of the Red Cross.
    health = Mesh().box(0, .3, 0, .56, .5, .4, "e9e9ea")
    for x, y, w in ((-.085, .61, .11), (.085, .61, .11), (0, .55, .34), (0, .49, .28), (0, .43, .18), (0, .38, .08)):
        health.box(x, y, -.21, w, .06 if y > .4 else .05, .03, "e53a35")
    save(health.box(0, .8, 0, .3, .02, .1, "e53a35", "e53a35"), "item-health")
    save(Mesh().box(0, .3, 0, .62, .66, .3, "4fae5c").box(0, .42, -.17, .4, .4, .06, "7fe08a").box(-.4, .74, 0, .24, .18, .34, "3d8a49").box(.4, .74, 0, .24, .18, .34, "3d8a49"), "item-armor")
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
