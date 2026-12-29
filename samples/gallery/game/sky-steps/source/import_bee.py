"""Turn the bee of a free pack into the flying foe of Sky Steps.

Run it with the Python of Blender 5.3, or with its `bpy` module, and the folder
of the unpacked download, Quaternius's Textured Cute Monster Pack:

    python import_bee.py MONSTER_PACK
"""
from pathlib import Path
import sys

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "shared/source"))
from fbx import load, pose, shape  # noqa: E402
from shapes import Mesh  # noqa: E402


def build(pack):
    pack = next(pack.rglob("FBX")).parent
    picture = load(pack / "FBX/Bee.fbx", pack / "Textures/Bee_Texture.png", 1500)
    moves = {a.name.split("|")[-1]: a.frame_range[1] for a in bpy.data.actions}
    move = next(name for name in ("Flying", "Fast_Flying", "Walk", "Idle") if name in moves)
    print(moves)
    for i in range(4):
        pose(move, 1 + i * (moves[move] - 1) / 4)
        points, colors = shape(picture)
        if not i:
            size, middle = .95 / np.ptp(points[..., 1]), (points[..., 1].min() + points[..., 1].max()) / 2
        points[..., 1] -= middle
        # Clear stripes read better than the soft shades of the texture on so few pixels.
        yellow = (colors[:, 0] > .09) & (colors[:, 0] > 2.2 * colors[:, 2])
        colors = np.where(yellow[:, None], [1, .62, .05], colors)
        mesh = Mesh()
        for face, color in zip(points * size, np.minimum(1, colors * 2)):
            mesh.vertices += [(tuple(map(float, p)), tuple(map(float, color))) for p in face]
        print(i, mesh.save("sky-steps", f"step-bee-{i}"), "triangles")


if __name__ == "__main__":
    build(Path(sys.argv[1]))
