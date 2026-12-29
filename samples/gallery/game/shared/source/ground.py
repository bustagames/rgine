"""Lay the ground, path and river tiles of the Nature Kit from a plan of cells."""
from functools import lru_cache

from kit import part
from shapes import Mesh

SIDES = ((0, -1), (1, 0), (0, 1), (-1, 0))
CORNERS = ((-1, -1), (1, -1), (1, 1), (-1, 1))
N, E, S, W = SIDES
NW, NE, SE, SW = CORNERS
# The sides where each tile goes on, and the corners where it has no bank.
TILES = {"Tile": ((), ()), "EndClosed": ((S,), ()), "Straight": ((N, S), ()), "Bend": ((E, S), ()), "Corner": ((E, S), (SE,)),
         "Split": ((E, S, W), ()), "Side": ((E, S, W), (SE, SW)), "Cross": (SIDES, ()), "SideOpen": (SIDES, (NW, NE)),
         "CornerSmall": (SIDES, (NW, NE, SE)), "Open": (SIDES, CORNERS)}


def turn(spot, times):
    for _ in range(times):
        spot = (-spot[1], spot[0])
    return spot


@lru_cache(None)
def piece(kind, sides, corners):
    """The vertices of the tile that fits, or None when the kit has no such tile."""
    for name, (goes, bare) in TILES.items():
        for times in range(4):
            if {turn(v, times) for v in goes} == sides and {turn(v, times) for v in bare} == corners:
                out = []
                for (x, y, z), color in part("nature-kit", f"ground_{kind}{name}").vertices:
                    x, z = turn((x, z), times)
                    out.append(((x, y - .05, z), color))
                return out
    return None


@lru_cache(None)
def quarter(kind, sides, corners, corner):
    """One quarter of a tile. Quarters of three tiles make the shapes that the kit leaves out."""
    x, z = corner
    a, b = (x, 0) in sides, (0, z) in sides
    if a and b:
        whole = piece(kind, frozenset(SIDES), frozenset(CORNERS if corner in corners else ()))
    else:
        whole = piece(kind, frozenset(((x, 0), (-x, 0)) if a else ((0, z), (0, -z))), frozenset())
    mesh = Mesh()
    mesh.vertices = list(whole)
    mesh.cut(lambda px, py, pz: px).cut(lambda px, py, pz: pz)
    inside = lambda points: sum(p[0] for p in points) * x > 0 and sum(p[2] for p in points) * z > 0
    return mesh.without(lambda points: not inside(points)).vertices


def tile(kind, has, c, r, size, deep, tint):
    """The mesh of cell `c`, `r` around the origin. `has(c, r)` tells where the path or river
    is, `deep` is how far it lies below the grass and `tint(color)` repaints it."""
    sides = frozenset(d for d in SIDES if has(c + d[0], r + d[1]))
    corners = frozenset(d for d in CORNERS if (d[0], 0) in sides and (0, d[1]) in sides and has(c + d[0], r + d[1]))
    found = piece(kind, sides, corners)
    if found is None:
        found = [v for corner in CORNERS for v in quarter(kind, sides, corners, corner)]
    mesh = Mesh()
    mesh.vertices = [((x * size, y * deep / .05, z * size), tint(color)) for (x, y, z), color in found]
    return mesh
