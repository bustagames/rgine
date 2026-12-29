"""Turn the slime and the mushroom of two free packs into the foes of Grove Quest.

Run it with the Python of Blender 5.3, or with its `bpy` module, and the folders of
the unpacked downloads, Quaternius's LowPoly Animated Monsters and Textured Cute
Monster Pack:

    python import_monsters.py ANIMATED_MONSTERS CUTE_MONSTERS
"""
from pathlib import Path
import sys

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "shared/source"))
from fbx import load, pose, shape  # noqa: E402
from shapes import Mesh, linear  # noqa: E402

# Colour of the body, colour of the top, width in metres and triangles.
SLIMES = {"slime": ("4ab86a", "8af08a", 1.2, 420), "red": ("d8443a", "ff9a5a", 1.3, 420),
          "guard": ("3a6ad8", "7ab8ff", 2.1, 700), "king": ("7a3ac8", "c08aff", 3.8, 1100)}


def save(points, colors, name):
    mesh = Mesh()
    for face, color in zip(points, np.minimum(1, colors)):
        mesh.vertices += [(tuple(map(float, p)), tuple(map(float, color))) for p in face]
    print(name, mesh.moved(0, -min(p[1] for p, _ in mesh.vertices), 0).save("grove-quest", "grove-" + name), "triangles")


def slime():
    """The slime looks along -X, so turn it to -Z."""
    points, kinds = shape(None, {"Body": (0, 0, 0), "Eyes": (1, 1, 1)})
    return np.stack([-points[..., 2], points[..., 1], points[..., 0]], -1), kinds[:, 0] > .5


def slimes(pack):
    for foe, (body, top, wide, triangles) in SLIMES.items():
        load(next(pack.rglob("Slime.fbx")), None, triangles)
        pose("Slime_Walk", 1)
        points, eyes = slime()
        size = wide / np.ptp(points[..., 0])
        for i, flat in enumerate((0, .5, 1, .5)):
            pose("Slime_Walk", 1 + 5 * i)
            points = slime()[0] * size
            middle = points.mean(1)
            high = middle[:, 1] / points[..., 1].max()
            colors = np.where(high[:, None] > .34, linear(top), linear(body))
            for side in (-1, 1):  # white eyes that look ahead
                eye = eyes & (middle[:, 0] * side > 0)
                look = middle[eye] - (points[eye].reshape(-1, 3).min(0) + points[eye].reshape(-1, 3).max(0)) / 2
                look /= np.linalg.norm(look, axis=1, keepdims=True)
                colors[eye] = np.where((look @ [side * .25, .15, -.95])[:, None] > .72, linear("2a1c3c"), (1, 1, 1))
            save(points * [1 + .14 * flat, 1 - .26 * flat, 1 + .14 * flat], colors, f"{foe}-{i}")


def mushroom(pack):
    pack = next(pack.rglob("FBX")).parent
    picture = load(pack / "FBX/Mushroom.fbx", pack / "Textures/Mushroom_Texture.png", 868)
    for body in (o for o in bpy.data.objects if o.type == "MESH"):  # smaller faces show the spots of the cap
        fine = body.modifiers.new("fine", "SUBSURF")
        fine.subdivision_type, fine.levels, fine.render_levels = "SIMPLE", 1, 1
    pose("Idle", 1)
    points, colors = shape(picture)
    points *= 1.25 / np.ptp(points[..., 1])
    cap = (colors[:, 0] > 2.2 * colors[:, 2]) & (points.mean(1)[:, 1] > .6)
    colors = np.where(cap[:, None], linear("e25ab0"), colors * 2.4)
    for i in range(2):  # it crouches before it throws
        save(points * ([1.1, .78, 1.1] if i else 1), colors, f"thrower-{i}")


if __name__ == "__main__":
    slimes(Path(sys.argv[1]))
    mushroom(Path(sys.argv[2]))
