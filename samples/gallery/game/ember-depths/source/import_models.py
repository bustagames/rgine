"""Turn free robots, firearms and station props into meshes of Ember Depths.

Run it with the Python of Blender 5.3, or with its `bpy` module, and the folders
that hold the unpacked downloads listed in ../ASSETS.md:

    python import_models.py FOLDER...
"""
import math
from pathlib import Path
import sys

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "shared/source"))
from fbx import TURN, load, pose, shape, textured, texture  # noqa: E402
from placeholders import EYE, SAMPLE, lit  # noqa: E402
from shapes import Mesh, linear  # noqa: E402
from surfaces import PLAIN, save, spot  # noqa: E402

FOLDERS = list(map(Path, sys.argv[1:]))


def find(name):
    return next(p for folder in FOLDERS for p in sorted(folder.rglob(name)) if "Unity" not in str(p))


def baked(points, colors):
    mesh = Mesh()
    for face, color in zip(points, colors):
        mesh.vertices += [(tuple(map(float, p)), tuple(min(1, float(v)) for v in color)) for p in face]
    return lit(mesh)


def horns(tall, x, y, z):
    """The two horns of a free demon, on a head whose crown is at this place."""
    picture = load(find("Normal Fat Demon.fbx"), find("Normal Fat Demon.png"), 1270)
    points, colors = shape(picture)
    middle = points.mean(1)
    crown = middle[:, 1] > middle[:, 1].max() - .55
    horn = points[crown & (colors.max(1) < .02) & (middle[:, 0] > .3)]
    low, high = horn.reshape(-1, 3).min(0), horn.reshape(-1, 3).max(0)
    right = (horn - [(low[0] + high[0]) / 2, low[1], (low[2] + high[2]) / 2]) * tall / (high[1] - low[1]) + [x, y, z]
    return np.concatenate([right, right[:, ::-1] * [-1, 1, 1]])


def head():
    """Where the head of the pose is, for points in the axes of the game."""
    rig = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    turn = np.eye(4)
    turn[:3, :3] = TURN
    return turn @ np.array(rig.matrix_world @ rig.pose.bones["Head"].matrix)


def robot(kind, model, picture, height, triangles, moves, eyes, extra=None):
    """Fifteen meshes: eight steps, two of an attack, one hit and four of a fall. `extra` follows the head."""
    load(model, None, triangles)
    colors = texture(picture)
    walk, last = moves["walk"]
    pose(*moves["stand"])
    points, places, _ = textured()
    size = height / np.ptp(points[..., 1])
    middle = places.mean(1) % 1
    tone = colors[((1 - middle[:, 1]) * (len(colors) - 1)).astype(int), (middle[:, 0] * (len(colors[0]) - 1)).astype(int)].mean(1)
    middle = points.mean(1) * size / height
    glow = eyes(middle, tone)
    for side in (middle[:, 0] < 0, middle[:, 0] > 0):  # the whole lens, with its middle
        lens = middle[glow & side]
        heart = np.median(lens, axis=0)
        glow |= side & (np.linalg.norm(middle - heart, axis=1) < 1.15 * np.median(np.linalg.norm(lens - heart, axis=1)))
    still = np.linalg.inv(head()) if extra is not None else None
    print(kind, len(points), "triangles", int(glow.sum()), "in the eyes")
    frames = [(f"walk-{i}", walk, 1 + i * (last - 1) / 8) for i in range(8)]
    for group, count in (("attack", 2), ("hurt", 1), ("die", 4)):
        name, *times = moves[group]
        frames += [(f"{group}-{i}", name, times[i]) for i in range(count)]
    for name, action, frame in frames:
        pose(action, frame)
        points, places, _ = textured()
        points = points * size
        normal = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])
        normal /= np.linalg.norm(normal, axis=1, keepdims=True) + 1e-9
        light = 2.1 * (.62 + .3 * normal[:, 1] + .16 * abs(normal[:, 2]))  # the scene has no sun
        vertices = []
        for face, uv, k, eye in zip(points, places, light, glow):
            for p, (u, v) in zip(face, uv):
                vertices.append((tuple(map(float, p)), EYE if eye else (float(k),) * 3, PLAIN if eye else spot(kind, float(u), float(v))))
        if extra is not None:
            move = head() @ still
            bone = Mesh()
            bone.vertices = [(tuple(map(float, (move[:3, :3] @ (p / size) + move[:3, 3]) * size)), linear("e8dcc0")) for p in extra.reshape(-1, 3)]
            vertices += [(p, c, PLAIN) for p, c in lit(bone).vertices]
        if name == "attack-1" and kind != "hound":
            tip = points.reshape(-1, 3)
            tip = tip[tip[:, 1] > height * .45]
            tip = tip[tip[:, 2] < tip[:, 2].min() + .12].mean(0)
            vertices += [(p, c, PLAIN) for p, c in Mesh().ball(*tip.tolist(), .15, .15, .19, EYE, 6, 4).vertices]
        save(f"{kind}-{name}", vertices)


def guns():
    cyan = lambda c: c[[0, 2, 2]] * [.35, .8, 1.25] if c[2] > 1.6 * c[1] else c
    for name, model, long, change in (("pistol", "blaster-j", .29, None), ("scatter", "blaster-h", .44, None), ("plasma", "blaster-l", .42, cyan)):
        picture = load(find(model + ".fbx"), find("colormap.png"), 900)
        points, colors = shape(picture)
        colors = np.array([change(c) if change else c for c in colors])
        low, high = points.reshape(-1, 3).min(0), points.reshape(-1, 3).max(0)
        points = (points - [(low[0] + high[0]) / 2, low[1], (low[2] + high[2]) / 2]) * long / (high[2] - low[2])
        points = points * [-1, 1, -1]  # these look the other way
        print(name, len(points), "triangles")
        baked(points - [0, points[..., 1].max() - .05, long / 2 - .1], colors).save(SAMPLE, "gun-" + name)
        if name != "pistol":  # on the floor the same gun is larger and lies higher
            baked(points * 2.4 + [0, .3, 0], colors).save(SAMPLE, "item-" + name)


def accent(code):
    """Paint the yellow and orange parts of a model in another colour."""
    code = np.array(linear(code))
    return lambda c: code * min(1.2, .35 + c.max() * 1.1) if c[0] > 1.7 * c[2] and c[0] > .08 else c * 1.25


def prop(name, model, picture, triangles, change=lambda c: c, wide=None):
    """A prop with one colour per triangle from its texture."""
    picture = load(find(model + ".fbx"), find(picture + ".png"), triangles)
    points, colors = shape(picture)
    low, high = points.reshape(-1, 3).min(0), points.reshape(-1, 3).max(0)
    size = wide / (high[0] - low[0])
    print(name, len(points), "triangles", ((high - low) * size).round(2))
    baked((points - [(low[0] + high[0]) / 2, low[1], (low[2] + high[2]) / 2]) * size + [0, .3, 0],
          np.array([change(c) for c in colors]) * 1.3).save(SAMPLE, name)


def build():
    mech = lambda name: (find(name + ".fbx"), find(name + "_Texture.png"))
    moves = dict(stand=("Idle", 1), walk=("Walk", 26), attack=("Shoot", 3, 6), hurt=("HitRecieve_1", 6), die=("Death", 12, 22, 32, 44))
    lens = lambda middle, tone: (tone < .02) & (middle[:, 1] > .82) & (middle[:, 2] < np.quantile(middle[middle[:, 1] > .82][:, 2], .4))
    crown = horns(.42, .24, 2.26, -.1)
    robot("gunner", *mech("Stan"), 1.9, 1300, moves, lens)
    robot("brute", *mech("Mike"), 2.5, 1600, {**moves, "attack": ("Punch", 4, 8)}, lens, crown)
    robot("hound", find("Enemy_QuadShell.fbx"), find("T_Enemies_BaseColor*.png"), 1.05, 1400,
          dict(stand=("Idle", 1), walk=("Run", 21), attack=("Attack", 4, 7), hurt=("Hit", 4), die=("TurnOff", 4, 8, 11, 15)),
          lambda middle, tone: (middle[:, 2] < np.quantile(middle[:, 2], .3)) & (abs(middle[:, 0]) < .28) & (middle[:, 1] > .5) & (tone < .03))
    guns()
    prop("item-bullets", "Prop_Ammo_Small", "T_Props_Batch2_BaseColor", 500, accent("ffb03a"), .5)
    prop("item-shells", "Prop_Ammo", "T_Props_Batch2_BaseColor", 700, accent("e53a35"), .6)
    prop("item-health", "Prop_HealthPack", "T_Props_Batch2_BaseColor", 600, wide=.6)
    blue = np.array(linear("3f9dff"))
    prop("item-armor", "Prop_HealthPack_Tube", "T_Props_Batch2_BaseColor", 340, lambda c: blue if c[1] > 1.5 * c[2] else c, .3)
    prop("item-cells", "Prop_Barrel1", "T_Props_Batch1_BaseColor", 600, wide=.42)
    for key, code in (("blue", "4a9dff"), ("gold", "ffc83d"), ("red", "ff4b3a")):
        tone = np.array(linear(code))
        prop("item-key-" + key, "Prop_KeyCard", "T_Props_Batch1_BaseColor", 400, lambda c: tone * (.55 + .5 * c.max()), .34)


if __name__ == "__main__":
    build()
