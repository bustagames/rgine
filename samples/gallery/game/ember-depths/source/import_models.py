"""Turn the robots, guns and items of three free model packs into meshes of Ember Depths.

Run it with the Python of Blender 5.3, or with its `bpy` module, and the folders
of the three unpacked downloads that ../ASSETS.md lists:

    python import_models.py MECH_PACK ESSENTIALS_KIT BLASTER_KIT
"""
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "shared/source"))
from fbx import load, pose, shape  # noqa: E402
from placeholders import EYE, SAMPLE, lit  # noqa: E402
from shapes import Mesh, linear  # noqa: E402

MECHS, KIT, BLASTERS = map(Path, sys.argv[1:4])


def find(folder, name):
    return next(p for p in sorted(folder.rglob(name)) if "Unity" not in str(p))


def baked(points, colors, glow=None):
    mesh = Mesh()
    for i, (face, color) in enumerate(zip(points, colors)):
        color = EYE if glow is not None and glow[i] else tuple(min(1, float(v)) for v in color)
        mesh.vertices += [(tuple(map(float, p)), color) for p in face]
    return lit(mesh, (EYE,))


def robot(kind, model, picture, height, triangles, moves, bright, eyes):
    """Fifteen meshes: eight steps, two of an attack, one hit and four of a fall."""
    colors = load(model, picture, triangles)
    walk, last = moves["walk"]
    pose(*moves["stand"])
    points, tints = shape(colors)
    size = height / (points[..., 1].max() - points[..., 1].min())
    middle = points.mean(1) * size
    glow = eyes(middle / height, tints.mean(1))
    print(kind, len(points), "triangles", int(glow.sum()), "in the eyes")
    frames = [(f"walk-{i}", walk, 1 + i * (last - 1) / 8) for i in range(8)]
    for group, count in (("attack", 2), ("hurt", 1), ("die", 4)):
        name, *times = moves[group]
        frames += [(f"{group}-{i}", name, times[i]) for i in range(count)]
    for name, action, frame in frames:
        pose(action, frame)
        points, tints = shape(colors)
        points = points * size
        mesh = baked(points, tints * bright, glow)
        if name == "attack-1" and kind != "hound":
            tip = points.reshape(-1, 3)
            tip = tip[tip[:, 1] > height * .45]
            tip = tip[tip[:, 2] < tip[:, 2].min() + .12].mean(0)
            mesh.ball(*tip.tolist(), .15, .15, .19, EYE, 6, 4)
        mesh.save(SAMPLE, f"{kind}-{name}")


def item(name, model, picture, triangles, change=lambda c: c, wide=None, long=None, pack=None):
    """A static model, scaled to a width or a length and standing on the origin."""
    picture = load(find(pack or KIT, model + ".fbx"), find(pack or KIT, picture + ".png"), triangles)
    points, colors = shape(picture)
    low, high = points.reshape(-1, 3).min(0), points.reshape(-1, 3).max(0)
    size = wide / (high[0] - low[0]) if wide else long / (high[2] - low[2])
    points = (points - [(low[0] + high[0]) / 2, low[1], (low[2] + high[2]) / 2]) * size
    print(name, len(points), "triangles", ((high - low) * size).round(2))
    return points, np.array([change(c) for c in colors])


def accent(code):
    """Paint the yellow and orange parts of a model in another colour."""
    code = np.array(linear(code))
    return lambda c: code * min(1.2, .35 + c.max() * 1.1) if c[0] > 1.7 * c[2] and c[0] > .08 else c * 1.25


def build():
    mech = lambda name: (find(MECHS, name + ".fbx"), find(MECHS, name + "_Texture.png"))
    moves = dict(stand=("Idle", 1), walk=("Walk", 26), attack=("Shoot", 3, 6), hurt=("HitRecieve_1", 6), die=("Death", 12, 22, 32, 44))
    lens = lambda middle, tone: (tone < .02) & (middle[:, 1] > .82) & (middle[:, 2] < np.quantile(middle[middle[:, 1] > .82][:, 2], .4))
    robot("gunner", *mech("Stan"), 1.9, 1100, moves, 1.5, lens)
    robot("brute", *mech("Mike"), 2.5, 1300, {**moves, "attack": ("Punch", 4, 8)}, 1.5, lens)
    robot("hound", find(KIT, "Enemy_QuadShell.fbx"), find(KIT, "T_Enemies_BaseColor*.png"), 1.05, 1200,
          dict(stand=("Idle", 1), walk=("Run", 21), attack=("Attack", 4, 7), hurt=("Hit", 4), die=("TurnOff", 4, 8, 11, 15)), 1.6,
          lambda middle, tone: (middle[:, 2] < -.1) & (tone > 2))
    cyan = lambda c: c[[0, 2, 2]] * [.35, .8, 1.25] if c[2] > 1.6 * c[1] else c
    for name, model, long, change in (("bolt", "blaster-j", .29, None), ("scatter", "blaster-h", .44, None), ("plasma", "blaster-l", .42, cyan)):
        points, colors = item("gun-" + name, model, "colormap", 900, change or (lambda c: c), long=long, pack=BLASTERS)
        points = points * [-1, 1, -1]  # these look the other way
        held = points - [0, points[..., 1].max() - .05, long / 2 - .1]
        baked(held, colors).save(SAMPLE, "gun-" + name)
        if name != "bolt":  # on the floor the same gun is larger and lies higher
            baked(points * 2.4 + [0, .3, 0], colors).save(SAMPLE, "item-" + name)
    for name, model, code, wide, count in (("bolts", "Prop_Ammo_Small", "ffb03a", .5, 500), ("shells", "Prop_Ammo", "e53a35", .6, 700)):
        points, colors = item("item-" + name, model, "T_Props_Batch2_BaseColor", count, change=accent(code), wide=wide)
        baked(points + [0, .3, 0], colors * 1.3).save(SAMPLE, "item-" + name)
    blue = np.array(linear("4ac8ff"))
    points, colors = item("item-cells", "Prop_HealthPack_Tube", "T_Props_Batch2_BaseColor", 120, change=lambda c: blue if c[1] > 1.5 * c[2] else c, wide=.2)
    row = np.concatenate([points + [x, .3, 0] for x in (-.22, 0, .22)])
    baked(row, np.concatenate([colors] * 3)).save(SAMPLE, "item-cells")
    for key, code in (("blue", "4a9dff"), ("gold", "ffc83d"), ("red", "ff4b3a")):
        tone = np.array(linear(code))
        points, colors = item("item-key-" + key, "Prop_KeyCard", "T_Props_Batch1_BaseColor", 400, change=lambda c: tone * (.55 + .5 * c.max()), wide=.34)
        baked(points + [0, .35, 0], colors).save(SAMPLE, "item-key-" + key)


if __name__ == "__main__":
    build()
