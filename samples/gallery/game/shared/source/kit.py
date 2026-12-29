"""Place models of the free kits in `kits/` into the meshes of the samples.

The kits, their authors and licences are listed in the credits of each game.
"""
from functools import lru_cache
import random

from gltf import Model
from pathlib import Path

from shapes import Mesh, linear, shade

KITS = Path(__file__).resolve().parent / "kits"


class Shape:
    """An OBJ model with the colours of its materials."""

    def __init__(self, path):
        paints, points, self.faces, color = {}, [], [], (1, 1, 1)
        for line in path.with_suffix(".mtl").read_text(encoding="utf8").splitlines():
            word, *rest = line.split() or [""]
            if word == "newmtl":
                name = rest[0]
            elif word == "Kd":
                paints[name] = tuple(map(float, rest))
        for line in path.read_text(encoding="utf8").splitlines():
            word, *rest = line.split() or [""]
            if word == "v":
                points.append(tuple(map(float, rest[:3])))
            elif word == "usemtl":
                color = paints[rest[0]]
            elif word == "f":
                corners = [points[int(v.split("/")[0]) - 1] for v in rest]
                for b, c in zip(corners[1:], corners[2:]):
                    self.faces += [(p, color) for p in (corners[0], b, c)]

    def mesh(self, tint=None):
        out = Mesh()
        out.vertices = [(p, tint(color) if tint else color) for p, color in self.faces]
        return out


@lru_cache(None)
def model(kit, name):
    path = KITS / kit / (name + ".glb")
    return Model(path) if path.exists() else Shape(path.with_suffix(".obj"))


def part(kit, name, scale=1, tint=None, **pose):
    """A fresh copy of a model that stands on Y = 0. `scale` is a number or three.
    `tint(color)` repaints it and `pose` goes to `Model.mesh`."""
    mesh = model(kit, name).mesh(tint=tint, **pose)
    size = scale if isinstance(scale, tuple) else (scale,) * 3
    return mesh.moved(0, -min(p[1] for p, _ in mesh.vertices), 0).moved(scale=size)


def light(color):
    return color[0] * .3 + color[1] * .59 + color[2] * .11


def paint(code, around=.45):
    """A repaint that keeps only how light each colour was."""
    code = linear(code) if isinstance(code, str) else code
    return lambda color: shade(code, light(color) / around)


def leafy(leaf, bark="7a4a38"):
    """Repaint the leaves and the bark of a plant and leave its flowers alone."""
    leaf, bark = (linear(v) if isinstance(v, str) else v for v in (leaf, bark))

    def tint(color):
        r, g, b = color
        if g > r * 1.3 and g > b * .9:
            return shade(leaf, .55 + g)
        if r > g * 1.3 and g > b * 1.05:
            return shade(bark, .3 + r)
        return color
    return tint


def spun(mesh, rng=random):
    return mesh.turned((0, 0, 0), y=rng.uniform(0, 360))
