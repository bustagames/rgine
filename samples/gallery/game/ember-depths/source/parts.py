"""Read the building pieces in `models/`. ../ASSETS.md lists where they come from."""
from functools import lru_cache
from pathlib import Path


@lru_cache(None)
def part(name):
    """Triangles of a piece as (three points, material name), with Y up and the front along +Z."""
    points, faces, material = [], [], ""
    for line in (Path(__file__).parent / "models" / (name + ".obj")).read_text().splitlines():
        kind, *rest = line.split() or [""]
        if kind == "v":
            points.append(tuple(map(float, rest[:3])))
        elif kind == "usemtl":
            material = rest[0]
        elif kind == "f":
            corners = [points[int(c.split("/")[0]) - 1] for c in rest]
            faces += [((corners[0], corners[i], corners[i + 1]), material) for i in range(1, len(corners) - 1)]
    return faces


def normal(face):
    a, b, c = face
    u, v = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
    n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
    size = sum(k * k for k in n) ** .5 or 1
    return tuple(k / size for k in n)
