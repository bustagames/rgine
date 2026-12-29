"""Generate the Verdant Reach reference workload with the standard library."""

import json
import math
from pathlib import Path
import struct
import zlib


ROOT = Path(__file__).resolve().parents[1]
MODELS = ROOT / "assets/models"
TEXTURES = ROOT / "assets/textures"


def unit(vector):
    length = math.sqrt(sum(axis * axis for axis in vector))
    return tuple(axis / length for axis in vector)


def delta(a, b):
    return tuple(x - y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0])


def quad(a, b, c, d):
    tangent = unit(delta(b, a))
    normal = unit(cross(tangent, delta(d, a)))
    points = [a, b, c, d]
    uv = [(0, 0), (1, 0), (1, 1), (0, 1)]
    return b"".join(
        struct.pack("<15f", *points[i], 1, 1, 1, *uv[i], *normal, *tangent, 1)
        for i in (0, 1, 2, 0, 2, 3)
    )


def rgm(name, sections):
    header = struct.pack("<4sI", b"RGM3", len(sections))
    table = b"".join(struct.pack("<II", key, len(data) // 180) for key, data in sections)
    (MODELS / f"{name}.rgm").write_bytes(header + table + b"".join(data for _, data in sections))


def ring(radius, height, sides):
    return [(round(radius * math.cos(i * math.tau / sides), 7), height,
             round(radius * math.sin(i * math.tau / sides), 7)) for i in range(sides)]


def marker(name, sides, levels):
    layers = [ring(radius, height, sides) for radius, height in levels]
    base = bytearray()
    band = bytearray()
    for level, (low, high) in enumerate(zip(layers, layers[1:])):
        material = band if level == len(layers) - 2 else base
        for i in range(sides):
            nxt = (i + 1) % sides
            material.extend(quad(low[i], high[i], high[nxt], low[nxt]))
    # Use opposite sides of the widest upper layer to form the cap.
    top = layers[-1]
    for i in range(1, sides - 1):
        tangent = unit(delta(top[i + 1], top[0]))
        for index in (0, i + 1, i):
            x, y, z = top[index]
            radius = levels[-1][0]
            band.extend(struct.pack("<15f", x, y, z, 1, 1, 1,
                                    x / (2 * radius) + .5, z / (2 * radius) + .5,
                                    0, 1, 0, *tangent, -1))
    rgm(name, [(1, base), (2, band)])


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def png(name, width, height, sample):
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        for x in range(width):
            color = sample(x, y)
            rows.extend(color if len(color) == 4 else (*color, 255))
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    (TEXTURES / f"{name}.png").write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
    )


def texture_sources():
    def noise(x, y):
        return (x * 73 + y * 29 + x * y * 17) % 37

    def stone(x, y):
        n = noise(x, y)
        return 103 + n, 123 + n, 128 + n

    def normal(x, y):
        nx = 16 if x % 8 in (1, 2) else -16 if x % 8 in (5, 6) else 0
        ny = 22 if y % 8 in (1, 2) else -22 if y % 8 in (5, 6) else 0
        return 128 + nx, 128 + ny, 249

    def panorama(x, y):
        if y < 11:
            return 58 + 6 * y, 117 + 6 * y, 176 + 5 * y
        if y == 11 or (x - 11) ** 2 + (y - 9) ** 2 < 9:
            return 234, 196, 111
        return 34 + (x // 4 % 5) * 7, 61 + (x // 4 % 5) * 9, 46

    def mote(x, y):
        radius_sq = ((x - 15.5) / 14) ** 2 + ((y - 15.5) / 5) ** 2
        return 255, 244, 198, round(255 * max(0, 1 - radius_sq) ** 2)

    png("pilot-color", 32, 32, stone)
    png("pilot-normal", 32, 32, normal)
    png("pilot-orm", 32, 32, lambda x, y: (208 + noise(x, y), 188 + noise(x, y), 216))
    png("pilot-emissive", 16, 16, lambda x, y: (255, 242, 191) if y in (6, 7, 8) else (0, 0, 0))
    png("pilot-lightmap", 32, 32, lambda x, y: (80 + 3 * x, 69 + 3 * x, 65 + 2 * x))
    png("pilot-panorama", 48, 24, panorama)
    png("pilot-mote", 32, 32, mote)


def scene_source():
    folder = ROOT / "scenes"
    scene = json.loads((folder / "meadow.json").read_text())
    scene["id"] = "meadow-pilot"
    scene["required"] = ["ui-meadow-pilot" if asset == "ui-meadow" else asset
                         for asset in scene["required"]]
    scene["stream_screen_lod"] = True
    scene["atlas"] = "pilot-mote"
    scene["particles"] = {
        "capacity": 384,
        "gpu": True,
        "emitters": {
            "pollen": {"sprite": [0, 0, 32, 32], "size": [14, 5], "lifetime": [90, 220],
                       "velocity": [[-54, -46], [65, -12]], "acceleration": [4, -3],
                       "visual": {"color": [[.93, 1, .66, .84], [.25, .56, .42, 0]], "spin": 75},
                       "continuous": {"position": [636, 436], "count": 4, "interval_ticks": 5}},
        },
    }
    # The valley keeps its own surfaces, texture size and grading.
    pilot = {
        "surfaces": {
            "basalt": {"base_color_texture": "pilot-color", "normal_texture": "pilot-normal",
                       "occlusion_texture": "pilot-orm", "metallic_roughness_texture": "pilot-orm",
                       "roughness": .84, "metallic": .07},
            "beacon": {"base_color": [.72, .5, .21], "metallic_roughness_texture": "pilot-orm",
                       "metallic": .7, "roughness": .38,
                       "emissive_texture": "pilot-emissive", "emissive": [3.2, 1.1, .21]},
            "pavement": {"base_color": [.56, .66, .67], "normal_texture": "pilot-normal",
                         "lightmap": "pilot-lightmap", "roughness": .76},
        },
        "light_probes": [{"position": [-.85, .65, 1.8], "radius": 12, "upper": [.14, .21, .32],
                          "lower": [.17, .13, .078], "bounce": {"normal": [.25, .4, -1],
                                                               "albedo": [.6, .53, .38]}}],
        "reflection_probes": [{"position": [0, 1, -2], "radius": 12,
                               "panorama": "pilot-panorama", "intensity": .84}],
        "dynamic_bounce": True,
    }
    graphics = scene["graphics"]
    graphics["surfaces"].update(pilot.pop("surfaces"))
    graphics.update(pilot)
    scene["lighting"]["local_lights"] = [
        {"kind": "spot", "position": [-2, 4, .5], "direction": [.25, -1, -.65], "range": 14,
         "inner_angle": 20, "outer_angle": 44, "color": [1, .79, .63], "intensity": 6, "shadows": True},
        {"kind": "point", "position": [2, 1.4, -1.1], "range": 9,
         "color": [.34, .64, 1], "intensity": 5, "shadows": True},
        {"kind": "area", "position": [0, 4.2, -5.5], "direction": [0, -1, .3], "up": [0, 0, 1],
         "size": [4, 2], "range": 12, "color": [1, .83, .62], "intensity": 3},
    ]
    scene["entities"].append({"id": "pilot-paving", "position": [0, .16, -1.8],
                              "components": {"asset": "pilot-paving", "mesh_materials": {"0": "pavement"}}})
    scene["entities"].append({"id": "pilot-signal", "movable": True, "position": [0, .42, 1.1],
                              "components": {"asset": "pilot-marker",
                                             "custom_material": {"id": "pilot-signal"},
                                             "lod_radius": 1.25,
                                             "lod": [{"asset": "pilot-marker-coarse", "screen_height": .12}]}})
    for name, x in (("west", -3.2), ("east", 3.2)):
        scene["entities"].append({"id": f"pilot-wall-{name}", "position": [x, 1.43, -2.8],
                                  "components": {"bounds": [3.2, 2.65, .65], "color": [51, 65, 58],
                                                 "occluder": True}})
    for row in range(16):
        for column in range(16):
            x = (column - 7.5) * 1.3
            z = -1.05 - row * 1.44
            scene["entities"].append({
                "id": f"pilot-marker-{row:02}-{column:02}", "movable": True,
                "position": [round(x, 3), .22, round(z, 3)],
                "components": {"asset": "pilot-marker", "mesh_materials": {"1": "basalt", "2": "beacon"},
                               "lod_radius": 1.25,
                               "lod": [{"screen_height": .12, "asset": "pilot-marker-coarse"}]},
            })
    entities = scene.pop("entities")
    header = json.dumps(scene, indent=2)[:-2]
    body = ",\n".join("    " + json.dumps(entity, separators=(", ", ": ")) for entity in entities)
    (folder / "meadow-pilot.json").write_text(header + ',\n  "entities": [\n' + body + "\n  ]\n}\n")


if __name__ == "__main__":
    marker("pilot-marker", 12, [(.49, 0), (.54, .12), (.4, .79), (.34, .92), (.3, 1.1)])
    marker("pilot-marker-coarse", 4, [(.49, 0), (.4, .82), (.3, 1.1)])
    rgm("pilot-paving", [(0, quad((-1.6, 0, 1.9), (1.6, 0, 1.9), (1.6, 0, -1.9), (-1.6, 0, -1.9)))])
    texture_sources()
    scene_source()
