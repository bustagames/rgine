#!/usr/bin/env python3
"""Build the Rgine coin, the one coin for every sample.

The coin exists once, as the profile and the R below. Everything else comes from it:

    coin-high.rgm    the R, rim and reeded edge are modelled (RGM3)
    coin-low.rgm     a 16-sided coin whose R is in coin-face.png (RGM3)
    coin-face.png    the texture of the low-poly coin
    coin-studio.png  soft lights for the modelled coin to reflect
    coin-icon.png    a picture for a HUD or a high-resolution 2D game
    coin-pixel-*.png eight frames of half a turn, 16, 32 and 64 pixels high

Both models have radius 1, face -Z and +Z, and are centred on the origin. SAMPLES
lists the sizes that the games use. README.md next to this file shows how to draw
them in a scene. Run cloudstep.py afterwards, which copies the 16-pixel coin into
its sheet. Needs numpy and Pillow.
"""
from functools import lru_cache
import math
from pathlib import Path
import struct

import numpy as np
from PIL import Image

from shapes import GAME, linear

SHARED = GAME / "shared/assets"
# The coins of the samples: game, asset, radius and height of the middle.
SAMPLES = (("lantern-isles", "coin", .3, 0), ("mesa-karts", "race-coin", .55, .9), ("pocket-orchard", "orchard-fly-coin", .27, 0))
FRAMES = 8

# The front, from the edge to the middle: radius, height and colour.
BRIGHT, BODY, DEEP = "ffd65c", "f7b534", "c9761f"
EDGE = .07
PROFILE = [(1, EDGE, BODY), (.992, .088, BRIGHT), (.972, .1, BRIGHT), (.868, .1, BRIGHT), (.85, .092, BRIGHT),
           (.828, .05, DEEP), (.79, .04, BODY)]
FIELD, TOP = PROFILE[-1][1], .092
SIDES = 96


def hexagon(size):
    return [(size * math.sin(i * math.tau / 6), .1413 + size * math.cos(i * math.tau / 6)) for i in range(6)]


# The R of the engine's logo. Its tip stands on the middle line of the coin. Counterclockwise with Y up, and the hole in it.
_a, _b, _c, _d, _e, _f = hexagon(.4)
LETTER = [_a, _f, (_f[0], -.443), (-.165, -.546), (-.165, -.155), (.337, -.445), (.514, -.343), (.184, -.152), _c, _b]
HOLE = hexagon(.206)
LETTER, HOLE = ([(x * 1.08, y * 1.08) for x, y in shape] for shape in (LETTER, HOLE))


def offset(points, distance):
    """Move every side outwards, to the right of its direction."""
    out = []
    for i, p in enumerate(points):
        a, b = np.subtract(p, points[i - 1]), np.subtract(points[(i + 1) % len(points)], p)
        n, m = (np.array([v[1], -v[0]]) / np.hypot(*v) for v in (a, b))
        out.append(tuple(p + (n + m) * distance / (1 + n @ m)))
    return out


def triangulate(outer, hole=None):
    """Cut a counterclockwise polygon with an optional clockwise hole into triangles."""
    cross = lambda a, b, c: (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    ring = list(outer)
    if hole:  # Join the hole with the shortest bridge.
        _, i, k = min((math.dist(p, q), i, k) for i, p in enumerate(outer) for k, q in enumerate(hole))
        ring = ring[:i + 1] + hole[k:] + hole[:k + 1] + ring[i:]
    out = []
    while len(ring) > 3:
        best = None
        for i in range(len(ring)):
            a, b, c = ring[i - 1], ring[i], ring[(i + 1) % len(ring)]
            if cross(a, b, c) <= 1e-9:
                continue
            if any(p not in (a, b, c) and min(cross(a, b, p), cross(b, c, p), cross(c, a, p)) >= -1e-9 for p in ring):
                continue
            size = math.dist(a, c)
            if best is None or size < best[0]:
                best = size, i, (a, b, c)
        out.append(best[2])
        ring.pop(best[1])
    return out + [tuple(ring)]


class Surface:
    """Triangles of (position, colour, uv, normal), written as an RGM3 with section 1."""

    def __init__(self):
        self.vertices = []

    def tri(self, *corners):
        # Follow the normals, so that every face is counterclockwise from outside.
        p = [np.array(c[0]) for c in corners]
        n = np.cross(p[1] - p[0], p[2] - p[0])
        if np.hypot.reduce(n) < 1e-12:
            return
        if n @ np.sum([c[3] for c in corners], axis=0) < 0:
            corners = corners[::-1]
        self.vertices += corners

    def quad(self, a, b, c, d):
        self.tri(a, b, c)
        self.tri(a, c, d)

    def mirrored(self):
        """Add the back: the same face after half a turn."""
        flip = lambda v: (-v[0], v[1], -v[2])
        self.vertices += [(flip(p), c, uv, flip(n)) for p, c, uv, n in self.vertices]
        return self

    def sized(self, radius, y=0):
        self.vertices = [((p[0] * radius, p[1] * radius + y, p[2] * radius), *rest) for p, *rest in self.vertices]
        return self

    def save(self, folder, name):
        data = b"".join(struct.pack("<15f", *p, *c, *uv, *n, *tangent(n)) for p, c, uv, n in self.vertices)
        path = folder / "models" / (name + ".rgm")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"RGM3" + struct.pack("<3I", 1, 1, len(self.vertices) // 3) + data)
        return len(self.vertices) // 3


def tangent(n):
    side = np.array([-n[2], 0, n[0]]) if abs(n[1]) < .99 else np.array([1., 0, 0])
    return (*(side / np.hypot.reduce(side)), 1)


def unit(*v):
    return tuple(np.array(v) / math.sqrt(sum(c * c for c in v)))


def high():
    """The detailed coin. The front is built towards +Z."""
    out = Surface()
    at = lambda i, r, z, count=SIDES: (r * math.sin(i * math.tau / count), r * math.cos(i * math.tau / count), z)
    v = lambda p, color, n: (p, linear(color) if isinstance(color, str) else color, (p[0] / 2 + .5, .5 - p[1] / 2), n)
    # Smooth the normals of the profile where it bends gently.
    slopes = [unit(z1 - z0, r0 - r1) for (r0, z0, _), (r1, z1, _) in zip(PROFILE, PROFILE[1:])]
    joined = lambda a, b: unit(a[0] + b[0], a[1] + b[1]) if a[0] * b[0] + a[1] * b[1] > .5 else None
    for k, ((r0, z0, c0), (r1, z1, c1)) in enumerate(zip(PROFILE, PROFILE[1:])):
        before = joined(slopes[k - 1], slopes[k]) if k else None
        after = joined(slopes[k], slopes[k + 1]) if k + 1 < len(slopes) else (0, 1)
        n0, n1 = before or slopes[k], after or slopes[k]
        for i in range(SIDES):
            turn = lambda n, j: (n[0] * math.sin(j * math.tau / SIDES), n[0] * math.cos(j * math.tau / SIDES), n[1])
            outer = [v(at(j, r0, z0), c0, turn(n0, j)) for j in (i, i + 1)]
            inner = [v(at(j, r1, z1), c1, turn(n1, j)) for j in (i, i + 1)]
            out.quad(outer[0], outer[1], inner[1], inner[0])
    # The field around the letter, and the letter's rounded sides.
    flat = (0, 0, 1)
    face = lambda points, z, color: [v((*p, z), color, flat) for p in points]
    circle = [at(-i, PROFILE[-1][0], 0)[:2] for i in range(SIDES)]
    foot, near, round_ = .014, .045, .03
    for t in triangulate(circle, offset(LETTER, near)[::-1]) + triangulate(offset(HOLE, near)[::-1]):
        out.tri(*face(t, FIELD, BODY))
    steps = [math.radians(a) for a in (0, 25, 50, 70, 90)]
    for shape in (LETTER, HOLE):
        rings = [(offset(shape, foot - round_ * (1 - math.cos(a))), FIELD + (TOP - FIELD) * math.sin(a), a) for a in steps]
        wide = offset(shape, near)
        for i, p in enumerate(shape):
            j = (i + 1) % len(shape)
            along = np.subtract(shape[j], p)
            side = np.array([along[1], -along[0]]) / np.hypot(*along)
            foot_ring = rings[0][0]
            out.quad(*face((wide[i], wide[j]), FIELD, BODY), *face((foot_ring[j], foot_ring[i]), FIELD, DEEP))
            for (low, z0, a0), (top, z1, a1) in zip(rings, rings[1:]):
                normal = lambda a: unit(*(side * math.cos(a) * (TOP - FIELD)), math.sin(a) * round_)
                color = lambda a: DEEP if a == 0 else BRIGHT
                out.quad(v((*low[i], z0), color(a0), normal(a0)), v((*low[j], z0), color(a0), normal(a0)),
                         v((*top[j], z1), color(a1), normal(a1)), v((*top[i], z1), color(a1), normal(a1)))
    for t in triangulate(offset(LETTER, foot - round_), offset(HOLE, foot - round_)):
        out.tri(*face(t, TOP, BRIGHT))
    out.mirrored()
    # The reeded edge: one groove for each side of the coin.
    count = SIDES * 4
    for i in range(count):
        radius = lambda j: 1 if j % 4 < 2 else .982
        a, b = at(i, radius(i), 0, count), at(i + 1, radius(i + 1), 0, count)
        n = unit(b[1] - a[1], a[0] - b[0], 0)
        n = n if n[0] * a[0] + n[1] * a[1] > 0 else (-n[0], -n[1], 0)
        color = lambda j: BODY if j % 4 < 2 else DEEP
        out.quad(*(v((p[0], p[1], z), color(j), n) for p, z, j in ((a, -EDGE, i), (b, -EDGE, i + 1), (b, EDGE, i + 1), (a, EDGE, i))))
    for i in range(SIDES):  # Close the grooves above and below.
        for z in (-EDGE, EDGE):
            n = (0, 0, math.copysign(1, z))
            ring = [at(i * 4 + k, 1 if k % 4 < 2 else .982, z, count) for k in range(5)]
            for a, b in ((1, 2), (2, 3), (3, 4)):
                corner = at(i * 4 + (1 if a == 1 else 4), 1, z, count)
                out.tri(v(ring[a], DEEP, n), v(ring[b], DEEP, n), v(corner, BODY, n))
            # The profile's side ends in the straight line between both corners.
    return out


# coin-face.png: the front is a disc on the left and top, and the edge a strip below it.
FACE, DISC, STRIP = 128, 114, 118


def low(radius=1, y=0, sides=16):
    """The low-poly coin. Its corners are on the radius, and coin-face.png holds the R."""
    out, white, half = Surface(), (1, 1, 1), .1
    points = [(math.sin((i + .5) * math.tau / sides), math.cos((i + .5) * math.tau / sides)) for i in range(sides)]
    uv = lambda p: ((p[0] * .985 + 1) / 2 * DISC / FACE, (1 - p[1] * .985) / 2 * DISC / FACE)
    ring = [((*p, half), white, uv(p), (0, 0, 1)) for p in points]
    for a, b in zip(ring[1:], ring[2:]):
        out.tri(ring[0], a, b)
    out.mirrored()
    for i, a in enumerate(points):
        b = points[(i + 1) % sides]
        # Every side shows the same eighth of the strip, which holds two reeds.
        corner = lambda p, z, u: ((*p, z), white, (u, (STRIP + 1.5 if z > 0 else FACE - 1.5) / FACE), (*p, 0))
        out.quad(corner(a, -half, 0), corner(b, -half, .125), corner(b, half, .125), corner(a, half, 0))
    return out.sized(radius, y)


# A small renderer for the pictures, so that they show the modelled coin.

def studio(n, curve):
    """Light a polished coin with a bright window above on the left and a warm floor."""
    n = n + curve
    n = n / np.linalg.norm(n, axis=-1, keepdims=True)
    # Mirror the view, which comes from +Z.
    r = np.stack([2 * n[..., 2] * n[..., 0], 2 * n[..., 2] * n[..., 1], 2 * n[..., 2] ** 2 - 1], -1)
    key = np.array(unit(-.45, .75, .55))
    toward = np.clip(r @ key, 0, 1)
    up = r[..., 1] * .5 + .5
    band = np.exp(-(((r[..., 0] * .5 - r[..., 1] * .8 + .62) / .16) ** 2))
    return .42 + .62 * up + .5 * toward ** 3 + 1.1 * toward ** 24 + .16 * band - .3 * np.clip(-n[..., 1], 0, 1)


@lru_cache(None)
def corners():
    v = high().vertices
    return [np.array([c[k] for c in v], float).reshape(-1, 3, 3) for k in (0, 1, 3)]


def render(size, angle=0, radius=.96, over=4, glint=1):
    """A transparent picture of the modelled coin after a turn around Y. Linear RGBA.
    `glint` is the strength of the window's streaks on the flat parts."""
    n = size * over
    points, colors, normals = corners()
    s, c = math.sin(angle), math.cos(angle)
    turn = np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
    points, normals = points @ turn.T, normals @ turn.T
    xy = np.stack([(points[..., 0] * radius + 1) * n / 2 - .5, (1 - points[..., 1] * radius) * n / 2 - .5], -1)
    depth, color, normal = np.full((n, n), -9.), np.zeros((n, n, 3)), np.zeros((n, n, 3))
    for p, z, tint, up in zip(xy, points[..., 2], colors, normals):
        if up[:, 2].max() <= 0:
            continue
        (ax, ay), (bx, by), (cx, cy) = p
        area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
        x0, y0 = np.maximum(np.ceil(p.min(0)), 0).astype(int)
        x1, y1 = np.minimum(np.floor(p.max(0)), n - 1).astype(int)
        if x1 < x0 or y1 < y0 or abs(area) < 1e-9:
            continue
        y, x = np.mgrid[y0:y1 + 1, x0:x1 + 1]
        v = ((x - ax) * (cy - ay) - (y - ay) * (cx - ax)) / area
        w = ((bx - ax) * (y - ay) - (by - ay) * (x - ax)) / area
        weight = np.stack([1 - v - w, v, w], -1)
        height = weight @ z
        box = slice(y0, y1 + 1), slice(x0, x1 + 1)
        hit = (weight.min(-1) >= -1e-6) & (height > depth[box])
        depth[box][hit] = height[hit]
        color[box][hit] = weight[hit] @ tint
        normal[box][hit] = weight[hit] @ up
    solid = depth > -9
    y, x = np.mgrid[0:n, 0:n] / (n / 2) - 1
    # A real field is never perfectly flat. A slight dome lets the light sweep over it.
    dome = np.stack([x * .2, -y * .2, np.zeros_like(x)], -1)
    light = studio(np.where(solid[..., None], normal, (0, 0, 1)), dome)
    # Higher parts between a point and the window throw a soft shadow.
    shadow = np.zeros((n, n))
    for step in range(1, 9):
        d = step * n / 2 * .009
        moved = np.roll(depth, (round(d * .8), round(d * .5)), (0, 1))
        shadow = np.maximum(shadow, np.clip((moved - depth - step * .0045) / .03, 0, 1) * (1 - step / 12))
    light = light * (1 - .42 * shadow * solid)
    # The streaks shift with the height of the surface, as a real reflection does.
    across = x * .82 + y * .57 + np.where(solid, depth, 0) * 2.2
    flat = np.clip(normal[..., 2] * 12 - 11, 0, 1)
    for centre, wide, power in ((-.12, .17, .34), (.2, .05, .22), (.75, .12, .16)):
        light += glint * power * flat * np.clip(1.4 - np.abs(across - centre) / wide, 0, 1)
    # Gold reflects itself in its dark parts, which keeps them warm instead of gray.
    dim = np.clip(light, .05, 1)[..., None] ** np.array([.8, 1.3, 2.1])
    lit = color * np.where(light[..., None] < 1, dim, light[..., None])
    lit += np.clip(light - 1.15, 0, 1)[..., None] * np.array([.55, .5, .32]) * solid[..., None]
    out = np.concatenate([np.clip(lit, 0, 1), solid[..., None]], -1) * solid[..., None]
    out = out.reshape(size, over, size, over, 4).mean((1, 3))
    out[..., :3] /= np.maximum(out[..., 3:], 1e-6)
    return out


def srgb(v):
    v = np.clip(v, 0, 1)
    return np.where(v <= .0031308, v * 12.92, 1.055 * v ** (1 / 2.4) - .055)


def picture(pixels):
    out = np.concatenate([srgb(pixels[..., :3]), pixels[..., 3:]], -1)
    return Image.fromarray(np.round(out * 255).astype(np.uint8), "RGBA")


def face():
    """The texture of the low-poly coin."""
    disc = render(DISC, radius=1, glint=.5)
    out = np.empty((FACE, FACE, 3))
    out[:] = linear(BODY)
    a = disc[..., 3:]
    out[:DISC, :DISC] = disc[..., :3] * a + out[:DISC, :DISC] * (1 - a)
    for x in range(FACE):
        out[STRIP - 2:, x] = linear(BRIGHT if x % 8 in (1, 2, 3) else DEEP if x % 8 in (5, 6) else BODY)
    return Image.fromarray(np.round(srgb(out) * 255).astype(np.uint8), "RGB")


def lights():
    """Tall soft windows all around, for the reflection probe of a scene with the modelled coin."""
    y, x = np.mgrid[0:64, 0:128]
    turn, up = (x + .5) / 128 * 8 % 1, 90 - (y + .5) / 64 * 180
    soft = lambda v, wide, edge: np.clip((wide - np.abs(v)) / edge + .5, 0, 1)
    lean = turn - .5 - up * .004
    window = soft(lean, .17, .08) * soft(up - 28, 42, 14)
    floor = np.clip(-up / 90, 0, 1)
    light = (.05 + .25 * np.clip(up / 90, 0, 1) + .95 * window)[..., None] * np.array([1, .97, .9])
    light += floor[..., None] * np.array([.12, .07, .03])
    return Image.fromarray(np.round(srgb(light) * 255).astype(np.uint8), "RGB")


# From the outline to the glint.
RAMP = ["5a2a1c", "a3541d", "d9822b", "f5ae3d", "ffd257", "ffee9c", "fffbe6"]


# The smallest coin is set pixel by pixel. Each frame has a width, the part of it that
# shows the edge, and an R whose tip is in the middle of the face. The o is its hole.
CIRCLE = (6, 10, 12, 14, 14, 16, 16, 16)
SMALL = (
    (16, 0, 3, ("..##....", "######..", "##oo##..", "##oo##..", "######..", "#####...", "##.####.", "##...###")),
    (14, 1, 2.5, ("..#....", "#####..", "##o##..", "##o##..", "#####..", "####...", "##.###.", "##...##")),
    (12, 2, 2, (".##..", "####.", "#oo#.", "#oo#.", "####.", "###..", "#.##.", "#..##")),
    (8, 3, 1.5, (".#.", "###", "#o#", "#o#", "###", "##.", "#.#", "#.#")),
    (4, 4, 0, ()))


def inside(shape, x, y):
    odd = np.zeros(np.shape(x), bool)
    for (x0, y0), (x1, y1) in zip(shape, shape[1:] + shape[:1]):
        if y0 != y1:
            odd ^= ((y0 <= y) != (y1 <= y)) & (x < x0 + (y - y0) * (x1 - x0) / (y1 - y0))
    return odd


def smallest(frame):
    """The levels of one frame of the 16-pixel coin."""
    back = frame > 4
    width, edge, middle, art = SMALL[8 - frame if back else frame]
    face = width - edge
    level, front = np.full((16, 16), -1), np.zeros((16, 16), bool)
    left = 8 - width // 2 + (edge if back else 0)
    for y in range(16):
        # Both ends shrink together, so that every row stays centred.
        gap = round(face * (16 - CIRCLE[min(y, 15 - y)]) / 32) if face else 0
        a, b = left + gap, left + face - gap
        front[y, a:b] = True
        start = a - edge if back else a
        level[y, start:b if back else b + edge] = 2 if y < 11 else 1
        if not face:
            cut = 1 if y in (0, 15) else 0
            level[y] = -1
            level[y, 6 + cut:10 - cut] = 3 if y < 6 else 2 if y < 11 else 1
    shape = np.pad(front, 1)
    core = front & shape[:-2, 1:-1] & shape[2:, 1:-1] & shape[1:-1, :-2] & shape[1:-1, 2:]
    ring = np.pad(core, 1)
    rim = core & ~(ring[:-2, 1:-1] & ring[2:, 1:-1] & ring[1:-1, :-2] & ring[1:-1, 2:])
    y, x = np.mgrid[0:16, 0:16]
    lean = (7.5 - y) + (left + face / 2 - .5 - x) * .6
    level[front] = 3
    level[rim] = np.where(lean > 5, 6, np.where(lean > 0, 5, np.where(lean > -5, 4, 2)))[rim]
    if art:
        letter, hole = np.zeros((2, 16, 16), bool)
        at = round(left + face / 2 - middle)
        for j, row in enumerate(art):
            for i, mark in enumerate(row):
                letter[4 + j, at + i], hole[4 + j, at + i] = mark == "#", mark == "o"
        drop = np.roll(letter, 1, 0) & core & ~letter & ~rim
        level[drop | hole] = 1
        level[letter & front] = 5
        level[letter & front & ~np.roll(letter | hole, 1, 0)] = 6
    return level


def drawn(size, angle):
    """The levels of one small frame. Flat areas and clean lines read better than a small photo."""
    middle, radius = size / 2 - .5, size / 2 - 1
    y, x = np.mgrid[0:size, 0:size] - middle
    turn = abs(math.cos(angle))
    # The face is an ellipse. The thick edge shows on the side that turns towards us.
    half = max(radius * turn, 0)
    thick = (size / 8 + 2) * math.sin(angle)
    shift = -thick / 2 * (1 if math.cos(angle) >= 0 else -1)
    # The straight stretch at the sides hides steps of a single pixel.
    height = np.sqrt(np.clip(1 - (np.maximum(np.abs(y), size / 9) / (radius + .25)) ** 2, 0, 1))
    front = np.abs(x - shift) <= half * height + .02 if turn > .1 else np.zeros_like(x, bool)
    whole = front | (np.abs(x + shift) <= half * height) | ((np.abs(x) <= abs(shift) + half * height) & (height > 0))
    whole &= whole.sum(1, keepdims=True) > 2  # no lone pixels above and below
    front &= whole
    level = np.full((size, size), -1)
    level[whole] = 2
    level[whole & (y < -radius * .45)] = 3
    level[whole & (y > radius * .55)] = 1
    level[whole & (y.astype(int) % 3 == 0)] -= 1
    level[whole] = np.maximum(level[whole], 1)
    if turn > .1:
        u, v = (x - shift) / max(half, 1e-6), -y / radius
        away = np.hypot(u, v)
        # Light comes from above on the left. A turned face catches more or less of it.
        lean = (v - u * turn) * .7
        rim = 1 - 2.7 * size / 32 / radius
        if turn < .5:
            rim = max(rim, 1 - 1.2 / half)
        level[front] = np.where(lean > .42, 4, np.where(lean < -.45, 2, 3))[front]
        level[front & (away > rim)] = np.where(lean > .5, 6, np.where(lean > -.1, 5, np.where(lean > -.55, 4, 3)))[front & (away > rim)]
        level[front & (away <= rim) & (away > rim - 1.1 * size / 32 / radius)] = 2
        letter = inside(LETTER, u, v) & ~inside(HOLE, u, v) & (turn > .3)
        drop = letter
        for step in range(1, size // 32 + 1):
            drop = drop | np.roll(letter, (step, step), (0, 1)) | np.roll(letter, step, 0) | np.roll(letter, step, 1)
        level[drop & front & ~letter] = 1
        level[letter & front] = 5
        level[letter & front & ~np.roll(letter, 1, 0)] = 6
    return level


def pixels(size):
    """Half a turn in a row of square cells, in seven flat colours."""
    sheet = Image.new("RGBA", (size * FRAMES, size))
    ramp = np.array([list(bytes.fromhex(c)) for c in RAMP])
    for frame in range(FRAMES):
        level = smallest(frame) if size == 16 else drawn(size, frame * math.pi / FRAMES)
        solid = level > 0
        # The outline is the last pixel of the coin itself.
        wide = np.pad(solid, 1)
        level[solid & ~np.all([np.roll(wide, s, a)[1:-1, 1:-1] for a in (0, 1) for s in (1, -1)], 0)] = 0
        cell = np.zeros((size, size, 4), np.uint8)
        cell[level >= 0] = np.c_[ramp[level[level >= 0]], np.full((level >= 0).sum(), 255)]
        sheet.paste(Image.fromarray(cell, "RGBA"), (frame * size, 0))
    return sheet


def main():
    textures = SHARED / "textures"
    textures.mkdir(parents=True, exist_ok=True)
    print("coin-high", high().save(SHARED, "coin-high"), "triangles")
    print("coin-low", low().save(SHARED, "coin-low"), "triangles")
    for game, name, radius, y in SAMPLES:
        low(radius, y).save(GAME / game / "assets", name)
    picture(render(96)).save(GAME / "pocket-orchard/assets/textures/fruit-coin.png", optimize=True)
    face().save(textures / "coin-face.png", optimize=True)
    lights().save(textures / "coin-studio.png", optimize=True)
    picture(render(256)).save(textures / "coin-icon.png", optimize=True)
    for size in (16, 32, 64):
        pixels(size).save(textures / f"coin-pixel-{size}.png", optimize=True)


if __name__ == "__main__":
    main()
