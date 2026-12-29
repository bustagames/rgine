"""Read low poly glTF models into vertex-colour meshes with the standard library.

Colours come from the material, the vertices or one texture sample per corner.
A model with a skeleton can be posed at any moment of an animation.
"""
import json
import math
from pathlib import Path
import struct
import zlib

from shapes import Mesh

KINDS = {5120: "b", 5121: "B", 5122: "h", 5123: "H", 5125: "I", 5126: "f"}
SIZES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
UNIT = tuple(float(i % 5 == 0) for i in range(16))


def multiply(a, b):
    """Column-major 4x4 matrices, as in glTF."""
    return tuple(sum(a[k * 4 + r] * b[c * 4 + k] for k in range(4)) for c in range(4) for r in range(4))


def placed(m, p):
    return tuple(m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r] for r in range(3))


def matrix(move, turn, scale):
    x, y, z, w = turn
    rows = ((1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w)),
            (2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w)),
            (2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y)))
    return tuple(v * s for row, s in zip(rows, scale) for v in (*row, 0.)) + (*move, 1.)


def blend(a, b, t, turn):
    if turn and sum(x * y for x, y in zip(a, b)) < 0:
        b = [-v for v in b]
    mixed = [x + (y - x) * t for x, y in zip(a, b)]
    size = math.hypot(*mixed) if turn else 1
    return [v / size for v in mixed]


def straight(value):
    return value / 12.92 if value <= .04045 else ((value + .055) / 1.055) ** 2.4


class Picture:
    """A PNG with 8 bits or less per channel, without interlacing."""

    def __init__(self, data):
        assert data[:8] == b"\x89PNG\r\n\x1a\n", "only PNG textures are supported"
        at, packed, palette = 8, b"", b""
        while at < len(data):
            size, kind = struct.unpack_from(">I4s", data, at)
            body = data[at + 8:at + 8 + size]
            at += size + 12
            if kind == b"IHDR":
                self.width, self.height, depth, color, _, _, laced = struct.unpack(">IIBBBBB", body)
            elif kind == b"PLTE":
                palette = body
            elif kind == b"IDAT":
                packed += body
        assert not laced and depth <= 8, "unsupported PNG"
        channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color]
        step = max(1, channels * depth // 8)
        stride = (self.width * channels * depth + 7) // 8
        raw, last, self.rows = zlib.decompress(packed), bytearray(stride), []
        for y in range(self.height):
            start = y * (stride + 1)
            mode, row = raw[start], bytearray(raw[start + 1:start + 1 + stride])
            for i in range(stride):
                a = row[i - step] if i >= step else 0
                b, c = last[i], last[i - step] if i >= step else 0
                if mode == 4:
                    p = a + b - c
                    guess = min((abs(p - a), 0, a), (abs(p - b), 1, b), (abs(p - c), 2, c))[2]
                else:
                    guess = (0, a, b, (a + b) // 2)[mode]
                row[i] = (row[i] + guess) & 255
            last = row
            if depth < 8:
                row = [row[i * depth // 8] >> 8 - depth - i * depth % 8 & (1 << depth) - 1 for i in range(self.width)]
                if color == 0:
                    row = [v * 255 // ((1 << depth) - 1) for v in row]
            if color == 3:
                row = [v for i in row for v in palette[i * 3:i * 3 + 3]]
            self.rows.append(row)
        self.channels = 3 if color == 3 else channels

    def at(self, u, v):
        x, y = int(u % 1 * self.width), int(v % 1 * self.height)
        x, y = min(x, self.width - 1), min(y, self.height - 1)
        pixel = self.rows[y][x * self.channels:][:self.channels]
        return tuple(straight(c / 255) for c in (pixel[:3] if self.channels > 2 else pixel[:1] * 3))


class Model:
    def __init__(self, path, texture=None):
        """`texture` replaces the picture of every material, for another colour scheme."""
        path = Path(path)
        data, self.folder = path.read_bytes(), path.parent
        if data[:4] == b"glTF":
            size = struct.unpack_from("<I", data, 12)[0]
            self.json, binary = json.loads(data[20:20 + size]), data[28 + size:]
        else:
            self.json, binary = json.loads(data), b""
        self.buffers = [self.file(b["uri"]) if "uri" in b else binary for b in self.json.get("buffers", [])]
        self.pictures = {}
        self.repaint = Picture(Path(texture).read_bytes()) if texture else None
        self.parents = {c: i for i, n in enumerate(self.json["nodes"]) for c in n.get("children", [])}

    def file(self, uri):
        if uri.startswith("data:"):
            import base64
            return base64.b64decode(uri.split(",", 1)[1])
        from urllib.parse import unquote
        return (self.folder / unquote(uri)).read_bytes()

    def read(self, index):
        a = self.json["accessors"][index]
        view = self.json["bufferViews"][a["bufferView"]]
        code, count = KINDS[a["componentType"]], SIZES[a["type"]]
        step = view.get("byteStride") or struct.calcsize(code) * count
        start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        layout, data = struct.Struct(f"<{count}{code}"), self.buffers[view["buffer"]]
        values = [layout.unpack_from(data, start + i * step) for i in range(a["count"])]
        if a.get("normalized"):
            most = {"b": 127, "B": 255, "h": 32767, "H": 65535}[code]
            values = [tuple(v / most for v in value) for value in values]
        return values

    def picture(self, texture):
        if self.repaint:
            return self.repaint
        source = self.json["textures"][texture]["source"]
        if source not in self.pictures:
            image = self.json["images"][source]
            if "uri" in image:
                data = self.file(image["uri"])
            else:
                view = self.json["bufferViews"][image["bufferView"]]
                start = view.get("byteOffset", 0)
                data = self.buffers[view["buffer"]][start:start + view["byteLength"]]
            self.pictures[source] = Picture(data)
        return self.pictures[source]

    def clips(self):
        return {c.get("name", str(i)): c for i, c in enumerate(self.json.get("animations", []))}

    def pose(self, clip=None, phase=0., change=None):
        """World matrix of every node, `phase` from 0 to 1 of the clip. `change(name, part)`
        can edit the translation, rotation and scale of each node."""
        parts = [{"translation": n.get("translation", (0, 0, 0)), "rotation": n.get("rotation", (0, 0, 0, 1)),
                  "scale": n.get("scale", (1, 1, 1))} for n in self.json["nodes"]]
        if clip is not None:
            clip = self.clips()[clip]
            tracks = [(c["target"], self.read(clip["samplers"][c["sampler"]]["input"]),
                       self.read(clip["samplers"][c["sampler"]]["output"]),
                       clip["samplers"][c["sampler"]].get("interpolation", "LINEAR")) for c in clip["channels"]]
            time = phase * max(times[-1][0] for _, times, _, _ in tracks)
            for target, times, values, way in tracks:
                if target["path"] not in ("translation", "rotation", "scale"):
                    continue
                if way == "CUBICSPLINE":
                    values = values[1::3]
                after = next((i for i, t in enumerate(times) if t[0] >= time), len(times) - 1)
                before = max(after - 1, 0)
                gap = times[after][0] - times[before][0]
                share = min(1, max(0, (time - times[before][0]) / gap)) if gap and way != "STEP" else 1 if times[after][0] <= time else 0
                parts[target["node"]][target["path"]] = blend(
                    values[before], values[after], share, target["path"] == "rotation")
        for node, part in zip(self.json["nodes"], parts):
            if change:
                change(node.get("name", ""), part)
        world = {}

        def find(node):
            if node not in world:
                n, p = self.json["nodes"][node], parts[node]
                own = tuple(n["matrix"]) if "matrix" in n else matrix(p["translation"], p["rotation"], p["scale"])
                world[node] = multiply(find(self.parents[node]), own) if node in self.parents else own
            return world[node]

        for node in range(len(parts)):
            find(node)
        return world

    def mesh(self, clip=None, phase=0., change=None, only=None, tint=None):
        """All triangles in one pose. `only(name)` picks nodes and `tint(color)` repaints."""
        world, out = self.pose(clip, phase, change), Mesh()
        for index, node in enumerate(self.json["nodes"]):
            if "mesh" not in node or only and not only(node.get("name", "")):
                continue
            joints = None
            if "skin" in node:
                skin = self.json["skins"][node["skin"]]
                binds = self.read(skin["inverseBindMatrices"]) if "inverseBindMatrices" in skin else [UNIT] * len(skin["joints"])
                joints = [multiply(world[j], b) for j, b in zip(skin["joints"], binds)]
            for part in self.json["meshes"][node["mesh"]]["primitives"]:
                assert part.get("mode", 4) == 4, "only triangle lists are supported"
                have = part["attributes"]
                points = self.read(have["POSITION"])
                if joints and "JOINTS_0" in have:
                    ways = zip(points, self.read(have["JOINTS_0"]), self.read(have["WEIGHTS_0"]))
                    points = [tuple(sum(w * v for w, v in zip(weights, axis)) / (sum(weights) or 1)
                                    for axis in zip(*(placed(joints[j], p) for j in ids)))
                              for p, ids, weights in ways]
                    flip = False
                else:
                    m = world[index]
                    points = [placed(m, p) for p in points]
                    flip = (m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9])
                            + m[8] * (m[1] * m[6] - m[2] * m[5])) < 0
                material = self.json["materials"][part["material"]] if "material" in part else {}
                surface = material.get("pbrMetallicRoughness", {})
                factor = surface.get("baseColorFactor", (1, 1, 1, 1))[:3]
                colors = [tuple(factor)] * len(points)
                if "COLOR_0" in have:
                    colors = [tuple(a * b for a, b in zip(c, factor)) for c in self.read(have["COLOR_0"])]
                order = [i[0] for i in self.read(part["indices"])] if "indices" in part else range(len(points))
                texture = surface.get("baseColorTexture")
                spots = self.read(have[f'TEXCOORD_{texture.get("texCoord", 0)}']) if texture else None
                picture = self.picture(texture["index"]) if texture else None
                for a, b, c in zip(*[iter(order)] * 3):
                    corners = (a, c, b) if flip else (a, b, c)
                    # Sample just inside the triangle, not on the edge of a palette field.
                    middle = [sum(spots[i][k] for i in corners) / 3 for k in (0, 1)] if texture else None
                    for i in corners:
                        color = colors[i]
                        if texture:
                            u, v = (spots[i][k] * .9 + middle[k] * .1 for k in (0, 1))
                            color = tuple(x * y for x, y in zip(color, picture.at(u, v)))
                        if tint:
                            color = tint(color)
                        out.vertices.append((points[i], color))
        return out


def simplified(mesh, cell):
    """Join corners within a grid cell and drop the triangles that vanish."""
    groups, out = {}, Mesh()
    for point, _ in mesh.vertices:
        groups.setdefault(tuple(round(v / cell) for v in point), set()).add(point)
    middle = {key: tuple(sum(axis) / len(points) for axis in zip(*points)) for key, points in groups.items()}
    seen = set()
    for i in range(0, len(mesh.vertices), 3):
        corners = mesh.vertices[i:i + 3]
        keys = [tuple(round(v / cell) for v in point) for point, _ in corners]
        if len(set(keys)) == 3 and frozenset(keys) not in seen:
            seen.add(frozenset(keys))
            out.vertices += [(middle[key], color) for key, (_, color) in zip(keys, corners)]
    return out
