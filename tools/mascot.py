#!/usr/bin/env python3
"""Build the models of Mimi, the mascot, and her transparent pictures with the standard library.

She is the cat of the sample games, waving and walking. See docs/mascot.md."""
import math
from pathlib import Path
import struct
import sys
import zlib

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "samples/gallery/game/lantern-isles/source"))
from placeholders import hero  # noqa: E402

OUTPUT = ROOT / "assets/mascot"
WIDTH, HEIGHT, SMOOTH = 640, 800, 3
PITCH = 8
LIGHT = (.42, .66, .62)

# The model's name, the picture's name, the mesh, and the yaw, scale, centre and bottom of the view.
POSES = (("cat-wave", "cat", hero(arms=(128, 2)), (34, 590, 0, -.06)),
         ("cat-walk", "cat-walk", hero(legs=(-22, 26), arms=(30, 20), reach=(12, -30), lean=2), (-28, 590, .04, -.083)))


def project(point, view):
    """Turn her to the side and look slightly down. Z grows towards the viewer."""
    yaw, scale, centre, bottom = view
    x, y, z = point
    s, c = math.sin(math.radians(180 + yaw)), math.cos(math.radians(180 + yaw))
    x, z = x * c + z * s, z * c - x * s
    s, c = math.sin(math.radians(PITCH)), math.cos(math.radians(PITCH))
    y, z = y * c - z * s, y * s + z * c
    size = scale * SMOOTH
    return WIDTH * SMOOTH / 2 + (x - centre) * size, HEIGHT * SMOOTH - (y - bottom) * size, z * size


def draw(vertices, view):
    """Flat shading with a depth buffer. Returns rows of linear colours, or None where it is clear."""
    width, height = WIDTH * SMOOTH, HEIGHT * SMOOTH
    depth, image = [-math.inf] * (width * height), [None] * (width * height)
    for i in range(0, len(vertices), 3):
        a, b, c = (project(p, view) for p, _ in vertices[i:i + 3])
        u, v = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
        normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        size = math.hypot(*normal)
        if abs(normal[2]) < 1e-6:
            continue
        # Screen Y points down, so flip it for the light.
        sign = math.copysign(1 / size, normal[2])
        facing = max(0, sum(n * sign * w for n, w in zip(normal, (LIGHT[0], -LIGHT[1], LIGHT[2]))))
        color = tuple(min(1, channel * (.52 + .55 * facing)) for channel in vertices[i][1])
        for y in range(max(0, math.ceil(min(a[1], b[1], c[1]) - .5)), min(height, math.floor(max(a[1], b[1], c[1]) + .5))):
            cuts = []
            for p, q in ((a, b), (b, c), (c, a)):
                if (p[1] <= y + .5) != (q[1] <= y + .5):
                    cuts.append(p[0] + (y + .5 - p[1]) * (q[0] - p[0]) / (q[1] - p[1]))
            if len(cuts) < 2:
                continue
            for x in range(max(0, math.ceil(min(cuts) - .5)), min(width, math.floor(max(cuts) + .5))):
                z = a[2] - (normal[0] * (x + .5 - a[0]) + normal[1] * (y + .5 - a[1])) / normal[2]
                if z > depth[y * width + x]:
                    depth[y * width + x], image[y * width + x] = z, color
    return image


def shrink(image):
    """Average blocks of samples into RGBA rows."""
    rows, width = bytearray(), WIDTH * SMOOTH
    for y in range(HEIGHT):
        rows.append(0)
        for x in range(WIDTH):
            hits = [color for j in range(SMOOTH) for color in
                    image[(y * SMOOTH + j) * width + x * SMOOTH:(y * SMOOTH + j) * width + (x + 1) * SMOOTH] if color]
            for channel in zip(*hits) if hits else ((0,),) * 3:
                value = sum(channel) / len(channel)
                rows.append(round(255 * (value * 12.92 if value < .0031308 else 1.055 * value ** (1 / 2.4) - .055)))
            rows.append(round(255 * len(hits) / SMOOTH ** 2))
    return bytes(rows)


def main():
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    header = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 6, 0, 0, 0)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for model, picture, cat, view in POSES:
        (OUTPUT / f"{model}.rgm").write_bytes(b"RGM1" + b"".join(struct.pack("<6f", *p, *c) for p, c in cat.vertices))
        rows = zlib.compress(shrink(draw(cat.vertices, view)), 9)
        (OUTPUT / f"{picture}.png").write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", rows) + chunk(b"IEND", b""))


if __name__ == "__main__":
    main()
