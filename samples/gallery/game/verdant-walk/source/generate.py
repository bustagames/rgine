"""Generate the valley meshes. Needs numpy. See build_materials.py for textures."""
from math import cos, exp, hypot, pi, sin, tau
from pathlib import Path
import json
import struct

import numpy as np

SAMPLE = Path(__file__).resolve().parents[1]
SCENE = json.loads((SAMPLE / "scenes/meadow.json").read_text())
WATER = SCENE["water_reflection_y"]
TREES = {e["id"]: e["position"] for e in SCENE["entities"] if e["id"].startswith("tree-")}
rng = np.random.default_rng(73)

# Mesh sections. The scene names a surface for each. Section 0 uses the atlas.
ATLAS, GRASS, PATH, BED, ROCK, BARK, PLANKS, PLAIN = range(8)
# Atlas cells as u, v, width, height. build_materials.py fills them.
LEAVES, TUFT, BLOOM, WEEDS = (0, 0, .5, 1), (.5, 0, .25, .5), (.75, 0, .25, .5), (.5, .5, .5, .5)
CELL = .25
TILE = 6  # ground cells in one texture repeat


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


# Value noise, for shapes that need no texture.
LATTICE = rng.random((64, 64, 64))


def noise(p):
    p = np.asarray(p, float)
    i = np.floor(p).astype(int)
    f = p - i
    f = f * f * (3 - 2 * f)
    total = 0
    for corner in np.ndindex(2, 2, 2):
        c = np.array(corner)
        weight = np.prod(np.where(c, f, 1 - f), axis=-1)
        x, y, z = np.moveaxis((i + c) % 64, -1, 0)
        total = total + weight * LATTICE[x, y, z]
    return total * 2 - 1


def fractal(p, octaves=4):
    p = np.asarray(p, float)
    return sum(noise(p * 2**k + 11.3 * k) / 2**k for k in range(octaves)) / 1.8


class Mesh:
    """Triangles by section, written as RGM3."""

    def __init__(self):
        self.parts = {}

    def triangles(self, section, points, normals, uv, color):
        """Add arrays shaped (triangles, 3, components)."""
        points, uv = np.asarray(points, float), np.asarray(uv, float)
        shape = points.shape
        normals = unit(np.broadcast_to(normals, shape))
        color = np.broadcast_to(color, shape)
        a, b = points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]
        # The tip of a closed shape has no smooth normal of its own.
        lost = np.linalg.norm(normals, axis=-1, keepdims=True) < .5
        normals = np.where(lost, unit(np.cross(a, b))[:, None], normals)
        s, t = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
        area = s[:, 0] * t[:, 1] - s[:, 1] * t[:, 0]
        safe = np.where(abs(area) < 1e-12, 1, area)[:, None]
        along_u = (a * t[:, 1:] - b * s[:, 1:]) / safe
        along_v = (b * s[:, :1] - a * t[:, :1]) / safe
        along_u, along_v = along_u[:, None], along_v[:, None]
        tangent = along_u - normals * np.sum(normals * along_u, -1, keepdims=True)
        bad = np.linalg.norm(tangent, axis=-1) < 1e-6
        spare = np.cross(normals, np.where(abs(normals[..., 1:2]) < .9, [[[0, 1, 0]]], [[[1, 0, 0]]]))
        tangent = unit(np.where(bad[..., None], spare, tangent))
        hand = np.sign(np.sum(np.cross(normals, tangent) * along_v, -1, keepdims=True))
        hand = np.where(hand == 0, 1, hand)
        keep = np.linalg.norm(np.cross(a, b), axis=-1) > 1e-9
        rows = np.concatenate([points, color, uv, normals, tangent, hand], -1)[keep]
        self.parts.setdefault(section, []).append(rows.astype("<f4"))

    def grid(self, section, points, uv, color, normals=None, flip=False):
        """A smooth sheet over arrays shaped (rows, columns, components)."""
        points = np.asarray(points, float)
        color = np.broadcast_to(color, points.shape)
        if normals is None:
            normals = sheet_normals(points)
        if flip:
            normals = -normals

        def cells(v):
            a, b, c, d = v[:-1, :-1], v[:-1, 1:], v[1:, 1:], v[1:, :-1]
            return np.stack([a, b, c, a, c, d], 2).reshape(-1, 3, v.shape[-1])

        uv = np.asarray(uv, float)
        uv = uv if uv.ndim == 3 and uv.shape[-1] == 2 and uv.shape[1] == 3 else cells(uv)
        self.triangles(section, cells(points), cells(normals), uv, cells(color))

    def cards(self, points, normals, cell, color):
        """Two-sided cutout quads shaped (cards, 4, 3), ordered from the root."""
        u, v, w, h = cell
        m = .006
        corners = np.array([(u + m, v + h - m), (u + w - m, v + h - m),
                            (u + w - m, v + m), (u + m, v + m)])
        order = [0, 1, 2, 0, 2, 3]
        n = len(points)
        color = np.broadcast_to(color, (n, 4, 3))
        normals = np.broadcast_to(normals, (n, 4, 3))
        uv = np.broadcast_to(corners[order], (n, 6, 2))
        self.triangles(ATLAS, points[:, order].reshape(-1, 3, 3), normals[:, order].reshape(-1, 3, 3),
                       uv.reshape(-1, 3, 2), color[:, order].reshape(-1, 3, 3))

    def save(self, name):
        parts = {k: np.concatenate(v) for k, v in sorted(self.parts.items())}
        data = b"RGM3" + struct.pack("<I", len(parts))
        data += b"".join(struct.pack("<II", k, len(v)) for k, v in parts.items())
        data += b"".join(v.tobytes() for v in parts.values())
        (SAMPLE / "assets/models" / f"{name}.rgm").write_bytes(data)
        print(f"{name:>14}: {sum(map(len, parts.values())):6} triangles")


def sheet_normals(points):
    def slope(v, axis):
        return np.gradient(v, axis=axis)
    normal = np.cross(slope(points, 0), slope(points, 1))
    # Closed sheets repeat their first column.
    if np.allclose(points[:, 0], points[:, -1]):
        normal[:, 0] = normal[:, -1] = normal[:, 0] + normal[:, -1]
    return unit(normal)


# ---------------------------------------------------------------- ground

def distance(x, z):
    """About 1 at the shore and 0 in the middle of the pond."""
    pond = np.hypot((x - 4.55) / 4.45, (z + 4.6) / 4.6) + .035 * np.sin(2 * x + z) + .028 * np.cos(3 * z - x)
    # The pool that the falls have cut behind the deck.
    return np.minimum(pond, np.hypot((x - 5.9) / 2.2, (z + 9.5) / 1.9))


def trail(z):
    # Approach the west end outside the railing, then turn onto the boards.
    return -.35 - .53 * np.cos(.49 * z) - .44 * np.clip((-z - 4) / 2, 0, 1)


def height(x, z):
    x, z = np.asarray(x, float), np.asarray(z, float)
    d = distance(x, z)
    bank = np.minimum(0, (d - 1.03) * 1.9)
    bed = np.maximum(bank, -1.05 - .15 * np.sin(x * 1.3) * np.cos(z * 1.1))
    away = np.clip(abs(x - trail(z)) / 1.6 - .5, 0, 1) * np.clip((d - 1.05) * 3, 0, 1)
    p = np.stack([x * .45, np.zeros_like(x), z * .45], -1)
    roll = .16 * fractal(p, 3) * away + .012 * noise(p * 9)
    track = -.035 * np.exp(-((x - trail(z)) / .5)**2) * (d > 1.05)
    reach = np.hypot(x - 1, z + 4)
    hills = np.maximum(0, reach - 16)**1.35 * .085 * (1 + .45 * noise(p * .22 + 5))
    # Level off, so that no corner of the terrain shows above the forest.
    hills = 7 * np.tanh(hills / 7)
    return bed + roll + track + hills


def contact(x, z):
    """Soft shade at the roots. Directional shadows come from the renderer."""
    shade = np.ones_like(np.asarray(x, float))
    for tx, _, tz in TREES.values():
        r = (x - tx)**2 + (z - tz)**2
        shade = shade * (1 - .5 * np.exp(-1.5 * r))
    return shade


def spread(low, high, reach):
    """Even cells in the middle, growing ones out to `reach`."""
    core = np.arange(round(low / CELL), round(high / CELL) + 1) * CELL
    out, step = [], CELL
    while sum(out) < reach:
        step = min(step * 1.28, 5)
        out.append(step)
    steps = np.cumsum(out)
    return np.concatenate([low - steps[::-1], core, high + steps]), len(steps)


def terrain():
    """Shared terrain vertices for the render mesh and the walking surface."""
    xs, border = spread(-9, 12, 62)
    zs, _ = spread(-13.5, 7.5, 62)
    x, z = np.meshgrid(xs, zs)
    # Bend the columns so that the edges of the trail follow whole ones.
    column = x + .35
    course = trail(np.clip(z, -10, 9)) + .35
    uneven = noise(np.stack([z * 1.1, np.sign(column) * 3, z * 0], -1)) * .17
    uneven += noise(np.stack([z * 3.1, np.sign(column) * 9, z * 0], -1)) * .07
    side = np.exp(-((abs(column) - .6) / .3)**2) * np.sign(column)
    x = x + course * np.exp(-(column / 3.4)**2) + uneven * side
    return x, height(x, z), z, column, border


def ground():
    mesh = Mesh()
    x, y, z, column, border = terrain()
    points = np.stack([x, y, z], -1)
    normals = -sheet_normals(points)
    normals *= np.sign(normals[..., 1:2])

    def cells(v):
        a, b, c, d = v[:-1, :-1], v[:-1, 1:], v[1:, 1:], v[1:, :-1]
        return np.stack([a, d, b, b, d, c], 2).reshape(-1, 3, v.shape[-1])

    # Texture coordinates start over in each tile, since maps do not wrap.
    ix, iz = np.meshgrid(np.arange(x.shape[1] - 1), np.arange(x.shape[0] - 1))
    fine = ((ix >= border) & (ix < x.shape[1] - 1 - border) & (iz >= border) & (iz < x.shape[0] - 1 - border))
    size = np.where(fine, TILE, 1)
    u0, v0 = (ix - border) % size, (iz - border) % size
    corner = np.array([(0, 0), (0, 1), (1, 0), (1, 0), (0, 1), (1, 1)])
    uv = (np.stack([u0, v0], -1)[:, :, None] + corner) / size[:, :, None, None]
    uv = uv.reshape(-1, 3, 2)

    p = cells(points)
    mid = p.mean(1)
    ragged = noise(mid * [2.3, 0, 2.3]) * .17 + noise(mid * [6, 0, 6] + 9) * .1
    d = distance(mid[:, 0], mid[:, 2])
    lane = abs(cells(np.stack([column] * 3, -1)).mean(1)[:, 0])
    approach = ((lane < .62) & (mid[:, 2] > -8.6) & (mid[:, 2] < 14))
    approach |= (abs(mid[:, 2] + 8) < .6) & (mid[:, 0] > -.45) & (mid[:, 0] < .6)
    section = np.where(d + ragged * .16 < 1.035, BED,
                       np.where(approach, PATH, GRASS))
    # Large soft patches hide the repeat of the texture.
    patch = .86 + .2 * fractal(points * [.35, 0, .35] + 3, 3) + .1 * noise(points * [1.7, 0, 1.7])
    warm = noise(points * [.23, 0, .23] + 20)[..., None]
    color = patch[..., None] * contact(x, z)[..., None] * (1 + warm * [.13, .03, -.08])
    color = cells(np.where((distance(x, z) < 1.12)[..., None] & (y < .02)[..., None],
                           color * .74, color))
    n = cells(normals)
    for s in (GRASS, PATH, BED):
        pick = section == s
        mesh.triangles(s, p[pick], n[pick], uv[pick], color[pick])
    mesh.save("ground")


def lake():
    """The surface. Red holds the depth of the bed and green the foam."""
    mesh = Mesh()
    xs, zs = np.arange(-.6, 9.8, .16), np.arange(-11.8, .8, .16)
    x, z = np.meshgrid(xs, zs)
    depth = np.maximum(WATER - height(x, z), 0)
    splash = np.hypot((x - 5.9) / 1.15, (z + 9.75) / .65)
    foam = np.clip(1.25 - splash, 0, 1) + .25 * np.exp(-((splash - 1.9) / .5)**2)
    points = np.stack([x, np.full_like(x, WATER), z], -1)
    color = np.stack([depth, foam, np.zeros_like(x)], -1)

    def cells(v):
        a, b, c, d = v[:-1, :-1], v[:-1, 1:], v[1:, 1:], v[1:, :-1]
        return np.stack([a, d, b, b, d, c], 2).reshape(-1, 3, v.shape[-1])

    wet = cells(color)[..., 0].max(1) > 0
    p = cells(points)[wet]
    mesh.triangles(ATLAS, p, [0, 1, 0], np.zeros((len(p), 3, 2)), cells(color)[wet])
    mesh.save("lake")


# ---------------------------------------------------------------- rocks

def stone(mesh, center, size, seed, detail=5, tint=(1, 1, 1), sink=.25):
    """A rounded cube, cut by planes and roughened. Each side holds one texture."""
    center, size = np.asarray(center, float), np.asarray(size, float)
    local = np.random.default_rng(seed)
    cuts = unit(local.normal(size=(9, 3)))
    limits = local.uniform(.62, .95, 9)
    turn = local.uniform(0, tau)
    spin = np.array([[cos(turn), 0, -sin(turn)], [0, 1, 0], [sin(turn), 0, cos(turn)]])
    ticks = np.linspace(-1, 1, detail + 1)

    def shape(q):
        q = unit(q)
        for cut, limit in zip(cuts, limits):
            over = np.maximum(q @ cut - limit, 0)[..., None]
            q = q - cut * over * .85
        q = q * (1 + .13 * fractal(q * 1.7 + seed % 97, 3))[..., None]
        return (q * size) @ spin.T

    for axis in range(3):
        for sign in (-1, 1):
            u, v = np.meshgrid(ticks, ticks)
            q = np.zeros((*u.shape, 3))
            q[..., axis], q[..., (axis + 1) % 3], q[..., (axis + 2) % 3] = sign, np.tan(u * pi / 4), np.tan(v * pi / 4)
            points = shape(q)
            e = .02
            du, dv = q.copy(), q.copy()
            du[..., (axis + 1) % 3] += e
            dv[..., (axis + 2) % 3] += e
            normal = unit(np.cross(shape(du) - points, shape(dv) - points)) * sign
            low = np.clip((points[..., 1] / size[1] + 1) * .5, 0, 1)[..., None]
            shade = np.array(tint) * (.5 + .55 * low)
            wide = max(size) * 2
            span = min(1, wide / 1.5)
            at = local.uniform(0, 1 - span, 2) if span < 1 else np.zeros(2)
            uv = np.stack([at[0] + (u + 1) / 2 * span, at[1] + (v + 1) / 2 * span], -1)
            mesh.grid(ROCK, points + center + [0, size[1] * (1 - 2 * sink), 0], uv, shade, normal)


def cliff_point(u, v):
    """The granite wall behind the falls. v climbs it and then runs back."""
    x = -2.6 + 15.4 * u
    top = 2.55 + .75 * np.sin(u * 7.4 + .4) + .5 * np.sin(u * 17 + 2) + .9 * np.exp(-((u - .2) / .13)**2)
    ends = np.clip(np.minimum(u / .1, (1 - u) / .12), 0, 1)
    top = top * (ends * ends * (3 - 2 * ends))
    notch = np.exp(-((x - 5.9) / .98)**4)
    top = top * (1 - notch) + 2.05 * notch
    face = np.clip(v / .62, 0, 1)
    back = np.clip((v - .62) / .38, 0, 1)
    y = -1.1 + (top + 1.1) * face**.9 - back**1.6 * (top + .4)
    z = -11.0 - .85 * face**2 - back * 4.6 - .55 * np.sin(u * 9.5) * (1 - notch)
    return np.stack([x, y, z], -1), notch, back


def cliffs():
    mesh = Mesh()
    rows, columns = 37, 97
    u, v = np.meshgrid(np.linspace(0, 1, columns), np.linspace(0, 1, rows))
    points, notch, back = cliff_point(u, v)
    normal = sheet_normals(points)
    normal *= np.sign(np.sum(normal * [0, .4, 1], -1, keepdims=True))
    q = points * [.8, 1.25, .8]
    ledges = abs(noise(q * [.7, 1.9, .7] + 4)) * .55 + fractal(q, 4) * .42
    points = points + normal * (ledges * (1 - .75 * notch) * np.clip(v * 6, 0, 1))[..., None]
    step = 6
    u0, v0 = np.meshgrid(np.arange(columns - 1) % step, np.arange(rows - 1) % step)
    corner = np.array([(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)])
    uv = ((np.stack([u0, v0], -1)[:, :, None] + corner) / step).reshape(-1, 3, 2)
    hollow = np.clip(.95 + ledges * .7, .45, 1.15)
    wet = 1 - .45 * notch
    moss = np.clip(back * 1.4 + noise(q * 1.4 + 8) - .25, 0, 1)[..., None]
    color = (hollow * wet)[..., None] * (1 - moss * [.42, .22, .55])
    normals = sheet_normals(points)
    normals *= np.sign(np.sum(normals * normal, -1, keepdims=True))
    mesh.grid(ROCK, points, uv, color, normals)

    # Fallen blocks at the foot of the wall and around the shore.
    for i in range(16):
        x = rng.uniform(-.5, 12)
        if 4.6 < x < 7.3 or abs(x - 1.9) < 1.1:
            continue
        r = rng.uniform(.3, .75)
        stone(mesh, (x, height(x, -10.8) - .1, -10.75 + rng.uniform(-.2, .3)), (r, r * .75, r * .9), 500 + i,
              tint=(.86, .88, .86))
    for side, x in enumerate((4.75, 7.05)):
        for k in range(3):
            stone(mesh, (x + (side - .5) * k * .5, WATER - .3 + k * .18, -10.2 - k * .3),
                  (.42, .34, .4), 540 + side * 5 + k, tint=(.6, .64, .64))
    mesh.save("cliffs")


def shore():
    mesh = Mesh()
    for i in range(96):
        a = rng.uniform(0, tau)
        reach = rng.uniform(.93, 1.1)
        x, z = 4.55 + 4.45 * reach * cos(a), -4.6 + 4.6 * reach * sin(a)
        small = rng.random() < .62
        r = rng.uniform(.07, .16) if small else rng.uniform(.2, .52)
        if abs(x - trail(z)) < .75 + r or (-10.9 < z < -6.8) or noise([x * .7, 1, z * .7]) < -.3:
            continue
        tint = np.array([1, .98, .94]) * rng.uniform(.75, 1.05)
        stone(mesh, (x, float(height(x, z)), z), (r * rng.uniform(.85, 1.3), r * .72, r), 100 + i,
              3 if small else 6, tint)
    # Stones on the bed, for something to see through the water.
    for i in range(46):
        a, reach = rng.uniform(0, tau), rng.uniform(.1, .92)
        x, z = 4.55 + 4.45 * reach * cos(a), -4.6 + 4.6 * reach * sin(a)
        r = rng.uniform(.08, .32)
        stone(mesh, (x, float(height(x, z)), z), (r * 1.2, r * .6, r), 300 + i, 3,
              np.array([.95, .93, .85]) * rng.uniform(.7, 1.1))
    for i in range(14):
        x, z = rng.uniform(-8, 11), rng.uniform(-9, 6)
        if distance(x, z) < 1.25 or abs(x - trail(z)) < 1.3:
            continue
        r = rng.uniform(.14, .4)
        stone(mesh, (x, float(height(x, z)), z), (r * 1.3, r * .7, r), 400 + i, 4, (.9, .92, .86))
    mesh.save("shore")


# ---------------------------------------------------------------- plants

def tube(mesh, path, radii, sides, section=BARK, around=1, along=.8, tint=(1, 1, 1)):
    """Bark along a bent path. Texture repeats end on whole rings and sides."""
    assert sides % around == 0, "a side that crosses a repeat leaves the 0 to 1 range"
    path, radii = np.asarray(path, float), np.asarray(radii, float)
    axis = unit(np.gradient(path, axis=0))
    side = unit(np.cross(axis, [.31, .12, .94]))
    up = np.cross(axis, side)
    turn = np.linspace(0, tau, sides + 1)
    ring = np.cos(turn)[None, :, None] * side[:, None] + np.sin(turn)[None, :, None] * up[:, None]
    points = path[:, None] + ring * radii[:, None, None]
    lengths = np.linalg.norm(np.diff(path, axis=0), axis=1)
    u = np.linspace(0, around, sides + 1)
    uv = np.zeros((len(path) - 1, sides, 6, 2))
    corner = [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)]
    start = 0.
    for i, length in enumerate(lengths):
        step = min(length / along, 1)
        if start + step > 1.0001:
            start = 0.
        for j in range(sides):
            low = np.floor(u[j] + 1e-9)
            for k, (s, t) in enumerate(corner):
                uv[i, j, k] = (u[j + s] - low, start + t * step)
        start += step
    mesh.grid(section, points, uv.reshape(-1, 3, 2), tint, ring)


def bent(a, direction, length, steps, wander, rise, local):
    path, heading = [np.asarray(a, float)], unit(direction)
    for _ in range(steps):
        heading = unit(heading + local.normal(size=3) * wander + [0, rise, 0])
        path.append(path[-1] + heading * length / steps)
    return np.array(path), heading


def cluster_cards(roots, headings, sizes, local, droop=.25):
    """Leaf sprays that start at a twig. Their spread is random around it."""
    n = len(roots)
    along = unit(headings + local.normal(size=(n, 3)) * .55 - [0, droop, 0])
    across = unit(np.cross(along, local.normal(size=(n, 3)))) * sizes[:, None] * .5
    tip = along * sizes[:, None]
    return np.stack([roots - across, roots + across, roots + across + tip, roots - across + tip], 1)


def tree(name, seed, tall, wide):
    local = np.random.default_rng(seed)
    near, far, near_leaves, far_leaves = Mesh(), Mesh(), Mesh(), Mesh()
    trunk, _ = bent((0, -.35, 0), (local.normal() * .06, 1, local.normal() * .06), tall * .72, 9, .07, .12, local)
    base = tall * .034
    radii = base * (1 - np.linspace(0, .86, 10)) + np.array([base * .75, base * .22] + [0] * 8)
    tube(near, trunk, radii, 12, around=2, along=1.1)
    tube(far, trunk[::3], radii[::3], 8, around=2, along=2)
    twigs = []
    for i in range(11):
        t = .44 + .54 * i / 10
        at = trunk[0] + 0
        k = t * 9
        at = trunk[int(k)] + (trunk[min(int(k) + 1, 9)] - trunk[int(k)]) * (k % 1)
        a = i * 2.4 + local.uniform(-.3, .3)
        lean = .35 + .75 * t
        length = wide * (1.12 - .62 * abs(t - .5)) * local.uniform(.8, 1.1)
        limb, heading = bent(at, (cos(a), lean, sin(a)), length, 5, .16, .03, local)
        r = base * (.5 - .3 * t)
        tube(near, limb, np.linspace(r, r * .28, 6), 6, along=.7)
        tube(far, limb[[0, 3, 5]], [r, r * .57, r * .28], 3, along=4)
        for j in range(6):
            s = .32 + .68 * j / 5
            k = s * 5
            root = limb[int(k)] if k >= 5 else limb[int(k)] + (limb[int(k) + 1] - limb[int(k)]) * (k % 1)
            b = a + (1 if j % 2 else -1) * local.uniform(.5, 1.25)
            twig, tip = bent(root, (cos(b), local.uniform(.05, .8), sin(b)), wide * local.uniform(.24, .42), 3, .22, 0, local)
            tube(near, twig, np.linspace(r * .3, r * .08, 4), 3, along=.5)
            twigs += [(p, tip) for p in twig[1:]]
        twigs.append((limb[-1], heading))
    crown = np.array([t[0] for t in twigs])
    center = crown.mean(0) - [0, tall * .06, 0]
    extent = np.percentile(np.linalg.norm(crown - center, axis=1), 92)

    def leaves(count, size):
        pick = local.integers(0, len(twigs), count)
        roots = crown[pick] + local.normal(size=(count, 3)) * size * .2
        heading = np.array([twigs[i][1] for i in pick])
        out = unit(roots - center)
        # Sprays on the outline are smaller, so none sticks out as a spike.
        edge = np.clip(1.5 - .75 * np.linalg.norm(roots - center, axis=1) / extent, .5, 1)
        cards = cluster_cards(roots - heading * size * .3, unit(heading + out * .8), size * edge * local.uniform(.75, 1.25, count), local)
        middle = cards.mean(1)
        reach = np.linalg.norm(middle - center, axis=1) / extent
        # Normals of a rounded crown give soft light instead of glittering cards.
        normal = unit(unit(cards - center) * .85 + [0, .45, 0] + unit(heading)[:, None] * .2)
        light = np.clip(.34 + .62 * reach**1.6 + .16 * unit(middle - center)[:, 1], .3, 1.12)
        hue = local.normal(size=(count, 1)) * [.07, .035, .03]
        color = (light[:, None] * [.72, .74, .66] * (1 + hue) * local.uniform(.86, 1.12, (count, 1)))[:, None]
        near_leaves.cards(cards, normal, LEAVES, np.repeat(color, 4, 1))
        # Far crowns keep every third spray in its place with its light, enlarged
        # to cover the same area, so the outline holds when the level changes.
        kept, middle = cards[::3], cards[::3].mean(1, keepdims=True)
        far_leaves.cards(middle + (kept - middle) * 3**.5, normal[::3], LEAVES, np.repeat(color[::3], 4, 1))

    leaves(2100, wide * .235)
    near.save(name)
    far.save(name + "-far")
    near_leaves.save(name + "-leaves")
    far_leaves.save(name + "-leaves-far")


def tufts(mesh, x, z, size, cell, tint, local, upright=.18, planes=2):
    n = len(x)
    roots = np.stack([x, height(x, z) - .02, z], -1)
    turn = local.uniform(0, tau, n)
    shade = contact(x, z)
    for k in range(planes):
        a = turn + k * pi / planes
        across = np.stack([np.cos(a), np.zeros(n), np.sin(a)], -1) * size[:, None] * .55
        lean = local.normal(size=(n, 3)) * upright
        lean[:, 1] = 1
        top = unit(lean) * size[:, None]
        cards = np.stack([roots - across, roots + across, roots + across + top, roots - across + top], 1)
        color = np.array(tint) * (shade * local.uniform(.78, 1.16, n))[:, None]
        rows = np.stack([color * .62, color * .62, color * 1.12, color * 1.12], 1)
        mesh.cards(cards, np.broadcast_to(unit([.1, 1, .05]), cards.shape), cell, rows)


def meadow():
    mesh = Mesh()
    local = np.random.default_rng(91)

    def places(count, low=(-12, -13), high=(13.5, 8)):
        x, z = local.uniform(low[0], high[0], count), local.uniform(low[1], high[1], count)
        d, off = distance(x, z), abs(x - trail(z))
        cliff = (z < -10.6) & (x > -2.6) & (x < 12.8)
        deck = (x > -.5) & (x < 9.2) & (abs(z + 8) < .84)
        dry = (d > 1.04) & ((off > local.uniform(.5, .95, count)) | (z < -8.6)) & ~cliff & ~deck
        return x[dry], z[dry], d[dry], off[dry]

    x, z, d, off = places(9800)
    # Grass grows taller by the water and in patches, and short beside the trail.
    lush = noise(np.stack([x * .5, x * 0 + 2, z * .5], -1))
    size = local.uniform(.15, .27, len(x)) * (1 + .45 * lush)
    size *= np.where(d < 1.15, 1.7, 1) * np.where(off < 1.1, .7, 1)
    dry = (np.clip(noise(np.stack([x * .3, x * 0 + 7, z * .3], -1)) + .1, 0, 1))[:, None]
    tint = np.array([.47, .62, .5]) * (1 + dry * [.35, .05, -.12])
    keep = lush > -.55
    tufts(mesh, x[keep], z[keep], size[keep], TUFT, tint[keep], local)
    x, z, d, off = places(620)
    keep = noise(np.stack([x * .6, x * 0 + 12, z * .6], -1)) > .02
    tufts(mesh, x[keep], z[keep], local.uniform(.2, .34, keep.sum()), BLOOM, (.8, .8, .8), local, .1)
    x, z, d, off = places(300)
    keep = (off > 1.4) & (contact(x, z) < .99) | (noise(np.stack([x * .8, x * 0 + 30, z * .8], -1)) > .3)
    tufts(mesh, x[keep], z[keep], local.uniform(.35, .7, keep.sum()), WEEDS, (.55, .64, .52), local, .5, 3)
    # Low shrubs built from the same sprays as the trees.
    for _ in range(46):
        x, z = local.uniform(-11, 13), local.uniform(-12, 7)
        if distance(x, z) < 1.16 or abs(x - trail(z)) < 1.9 or (z < -10 and x > -3):
            continue
        r = local.uniform(.35, .85)
        n = int(46 + r * 50)
        out = unit(local.normal(size=(n, 3)) * [1, .7, 1] + [0, .35, 0])
        out[:, 1] = abs(out[:, 1])
        center = np.array([x, float(height(x, z)), z])
        roots = center + out * r * local.uniform(.25, .8, (n, 1)) * [1, .8, 1]
        cards = cluster_cards(roots, out, np.full(n, r * .72), local, 0)
        high = np.clip((cards[..., 1:] .mean(1)[:, :1] - center[1]) / r, 0, 1)
        color = np.repeat(((.42 + .62 * high) * local.uniform(.8, 1.05) * np.array([.6, .7, .55]))[:, None], 4, 1)
        mesh.cards(cards, unit(cards - center + [0, r * .4, 0]), LEAVES, color)
    mesh.save("meadow")


# ---------------------------------------------------------------- built things

def box(mesh, section, center, half, turn=0., tint=(1, 1, 1), strip=(0., 1.)):
    """A board. Its grain follows the longest side and `strip` picks a plank."""
    center, half = np.asarray(center, float), np.asarray(half, float)
    spin = np.array([[cos(turn), 0, -sin(turn)], [0, 1, 0], [sin(turn), 0, cos(turn)]])
    long = int(np.argmax(half))
    for axis in range(3):
        for sign in (-1, 1):
            b, c = (axis + 1) % 3, (axis + 2) % 3
            if c == long:
                b, c = c, b
            corners = np.zeros((4, 3))
            corners[:, axis] = sign
            corners[:, b], corners[:, c] = (-1, 1, 1, -1), (-1, -1, 1, 1)
            uv = np.stack([strip[0] + (corners[:, b] + 1) / 2 * (strip[1] - strip[0]),
                           (corners[:, c] + 1) / 2 * min(1, half[c] / .9)], -1)
            normal = spin @ (np.eye(3)[axis] * sign)
            points = (corners * half) @ spin.T + center
            order = [[0, 1, 2], [0, 2, 3]]
            mesh.triangles(section, points[order], normal, uv[order], np.array(tint))


# Where one board ends and the next begins in the plank texture.
SEAMS = [(.01, .155), (.165, .305), (.32, .455), (.465, .605), (.615, .735), (.745, .88)]


def deck():
    """Boards from the west bank to the east one, relative to x=4, z=-8."""
    mesh = Mesh()
    local = np.random.default_rng(17)
    for i in range(47):
        x = -3.7 + i * .185
        k = local.integers(0, 6)
        box(mesh, PLANKS, (x, .055 + local.normal() * .004, local.normal() * .015), (.083, .024, .87), local.normal() * .008,
            np.array([1, .97, .92]) * local.uniform(.72, 1.02), SEAMS[k])
    for side in (-1, 1):
        box(mesh, PLANKS, (.55, -.03, side * .6), (4.3, .07, .05), 0, (.6, .58, .55), SEAMS[0])
        for x in (-3.6, -1.9, -.2, 1.5, 3.2, 4.8):
            box(mesh, PLANKS, (x, -.1, side * .8), (.045, .9, .045), 0, (.8, .77, .72), SEAMS[2])
        for y, h in ((.755, .028), (.44, .02)):
            box(mesh, PLANKS, (.6, y, side * .8), (4.35, h, .045 if y > .7 else .02), 0, (.9, .87, .82), SEAMS[3])
    mesh.save("lookout")


def falls():
    """A bent sheet. U runs across it and V along the fall."""
    mesh = Mesh()
    u, v = np.meshgrid(np.linspace(0, 1, 25), np.linspace(0, 1, 25))
    run = np.clip(v / .22, 0, 1)
    drop = np.clip((v - .22) / .78, 0, 1)
    x = 5.9 + (u - .5) * (1.45 + .35 * drop)
    y = 2.2 - .05 * run - (2.15 + .32) * drop**1.75
    z = -11.95 + 1.15 * run + .95 * drop**.85 + .05 * np.sin(u * 19) * drop
    points = np.stack([x, y, z], -1)
    color = np.stack([v, np.zeros_like(v), np.zeros_like(v)], -1)
    mesh.grid(ATLAS, points, np.stack([u, v], -1), color)
    mesh.save("falls-sheet")
    # Spray at the foot, as three soft sheets.
    mist = Mesh()
    for k, (z, w, h) in enumerate(((-9.95, 1.3, 1.0), (-9.6, 1.6, .8), (-9.25, 1.8, .45))):
        points = np.array([(5.9 - w, WATER, z), (5.9 + w, WATER, z), (5.9 + w, WATER + h, z), (5.9 - w, WATER + h, z)])
        uv = np.array([(0, 1), (1, 1), (1, 0), (0, 0)], float)
        order = [[0, 1, 2], [0, 2, 3]]
        mist.triangles(ATLAS, points[order], [0, 0, 1], uv[order], [k / 3, 0, 0])
    mist.save("mist")


# ---------------------------------------------------------------- wildlife

def lathe(mesh, rings, color, sides=9):
    """Closed body along -z from (z, y, radius, flatness) rings."""
    turn = np.linspace(0, tau, sides + 1)
    points = np.array([[(r * cos(a), y + r * f * sin(a), z) for a in turn] for z, y, r, f in rings])
    tints = np.array([[color(z, sin(a)) for a in turn] for z, *_ in rings])
    normals = sheet_normals(points)
    middle = np.array([[(0, y, z)] * len(turn) for z, y, *_ in rings])
    normals *= np.sign(np.sum(normals * (points - middle), -1, keepdims=True) + 1e-9)
    mesh.grid(PLAIN, points, np.zeros((*points.shape[:2], 2)), tints, normals)


def bird(name, back, breast, wing, scale=1.):
    back, breast, wing = map(np.array, (back, breast, wing))
    dark = np.array([.03, .028, .025])

    def coat(z, up):
        color = breast if up < -.05 else back
        return color * (.9 + .1 * up)

    def body(mesh, tilt, height):
        def place(z, y):
            return -z * cos(tilt) - y * sin(tilt), height + z * sin(tilt) + y * cos(tilt)
        rings = []
        for z, y, r in ((-.062, .002, .004), (-.045, .001, .016), (-.02, 0, .028), (.008, 0, .031),
                        (.03, .006, .024), (.043, .014, .019), (.056, .02, .0195), (.069, .021, .014), (.076, .019, .004)):
            zz, yy = place(z, y)
            rings.append((zz * scale, yy * scale, r * scale, .95))
        lathe(mesh, rings, coat)

        def flat(points, color, normal=(0, 1, 0)):
            p = np.array([(x, *place(z, y)[::-1]) for x, y, z in points]) * scale
            mesh.triangles(PLAIN, p[None], normal, np.zeros((1, 3, 2)), color)
        for s in (-1, 1):
            flat([(s * .004, .021, .074), (0, .024, .074), (0, .017, .093)], dark * 1.5)
            flat([(s * .004, .021, .074), (0, .015, .073), (0, .017, .093)], dark * 1.2)
            flat([(s * .0165, .03, .06), (s * .0185, .024, .064), (s * .0185, .024, .057)], dark, (s, .3, 0))
            flat([(0, .008, -.045), (s * .006, .006, -.05), (s * .017, .004, -.125)], wing * .8)
            flat([(0, .008, -.045), (s * .017, .004, -.125), (0, .006, -.118)], wing * .7)
        return flat

    perched = Mesh()
    flat = body(perched, .5, .052)
    for s in (-1, 1):
        flat([(s * .026, .02, .026), (s * .034, -.004, .01), (s * .016, .012, -.075)], wing, (s, .5, 0))
        flat([(s * .026, .02, .026), (s * .016, .026, -.02), (s * .016, .012, -.075)], wing * 1.25, (s, .8, 0))
        for k in (-1, 0, 1):
            leg = np.array([(s * .009, .03, 0), (s * .012, .03, 0), (s * .011 + k * .006, 0, -.012)]) * scale
            perched.triangles(PLAIN, leg[None], (0, 0, 1), np.zeros((1, 3, 2)), np.array([.2, .12, .08]))
    perched.save(name)
    for frame in range(6):
        mesh = Mesh()
        flat = body(mesh, .08, 0)
        phase = frame / 6 * tau
        lift, fold = sin(phase) * .95, .5 * sin(phase - 1.1)
        for s in (-1, 1):
            wrist = np.array([s * .068 * cos(lift), .012 + .068 * sin(lift), .03])
            tip = wrist + [s * .085 * cos(lift + fold), .085 * sin(lift + fold), -.03]
            root, tail = (s * .012, .014, .034), (s * .014, .012, -.028)
            inner = wrist + [0, -.002, -.062]
            outer = tip + [-s * .02, -.002, -.04]
            for points, color in (((root, wrist, inner), wing * 1.2), ((root, inner, tail), wing),
                                  ((wrist, tip, outer), wing * .7), ((wrist, outer, inner), wing * .85)):
                flat(points, color)
        mesh.save(f"{name}-fly-{frame}")


def bee():
    mesh = Mesh()
    amber, black = np.array([.62, .3, .03]), np.array([.03, .022, .015])

    def coat(z, up):
        return amber if (z > .004 and int(z * 500) % 2 == 0) or -.006 < z < .002 else black
    lathe(mesh, [(z, 0, r, .9) for z, r in ((-.016, .001), (-.013, .004), (-.008, .0035), (-.004, .0055), (.001, .005),
                                            (.004, .0055), (.008, .0065), (.012, .0055), (.016, .003), (.019, .0004))], coat, 6)
    for s in (-1, 1):
        for z, w in ((-.003, .018), (.003, .013)):
            points = np.array([(s * .002, .005, z), (s * w, .011, z - .002), (s * w * .9, .01, z + .007)])
            mesh.triangles(PLAIN, points[None], (0, 1, 0), np.zeros((1, 3, 2)), (.55, .56, .55))
    mesh.save("bee")


def hive():
    """A comb nest under a branch of the first tree, relative to that tree."""
    mesh = Mesh()
    tube(mesh, [(0, 2.35, 0), (.45, 2.72, .16), (.95, 2.84, .33), (1.5, 2.8, .52), (2.0, 2.92, .66)],
         [.095, .075, .058, .04, .015], 8, along=.7)
    middle = np.array([1.18, 0, .4])
    turn = np.linspace(0, tau, 21)
    levels = np.linspace(0, 1, 23)
    points, tints = [], []
    for t in levels:
        y = 2.83 - .62 * t
        r = .205 * np.sin(pi * np.clip(t * .93 + .06, 0, 1))**.72 * (1 - .12 * t)
        bulge = 1 + .035 * abs(sin(t * 9 * pi)) + .2 * fractal(np.stack([np.cos(turn) * 2, np.sin(turn) * 2, turn * 0 + t * 4], -1), 2)
        points.append(np.stack([middle[0] + r * bulge * np.cos(turn), np.full(21, y), middle[2] + r * bulge * np.sin(turn)], -1))
        wobble = .5 * noise(np.stack([np.cos(turn) * 1.6, np.sin(turn) * 1.6, turn * 0 + t * 3], -1))
        band = .55 + .5 * abs(np.sin((t * 9 + wobble) * pi))**.6
        grain = 1 + .4 * noise(np.stack([np.cos(turn) * 7, turn * 0 + t * 22, np.sin(turn) * 7], -1))
        tints.append(np.array([.2, .135, .075])[None] * (band * grain)[:, None])
    points[0][:], points[-1][:] = points[0].mean(0), points[-1].mean(0)
    points = np.array(points)
    points[:, -1] = points[:, 0]
    normal = sheet_normals(points)
    normal *= np.sign(np.sum(normal * (points - points.mean(1, keepdims=True)), -1, keepdims=True) + 1e-9)
    mesh.grid(PLAIN, points, np.zeros((*points.shape[:2], 2)), np.array(tints), normal)
    # The dark way in faces the trail.
    face = np.array([.93, -.05, .36])
    center = middle + [0, 2.42, 0] + unit(face) * .197
    side, up = unit(np.cross(face, [0, 1, 0])), np.array([0, 1, 0])
    ring = [center + side * .042 * cos(a) + up * .034 * sin(a) for a in np.linspace(0, tau, 11)]
    fan = np.array([(center, ring[i], ring[i + 1]) for i in range(10)])
    mesh.triangles(PLAIN, fan, face, np.zeros((10, 3, 2)), (.012, .007, .004))
    mesh.save("hive")


if __name__ == "__main__":
    ground()
    lake()
    cliffs()
    shore()
    meadow()
    tree("oak", 5, 8.6, 3.0)
    tree("ash", 12, 9.4, 2.7)
    tree("maple", 31, 7.6, 3.1)
    deck()
    falls()
    bird("robin", (.12, .085, .05), (.5, .17, .045), (.085, .06, .04))
    bird("swift", (.035, .035, .042), (.09, .085, .08), (.025, .025, .03), 2.4)
    bee()
    hive()
