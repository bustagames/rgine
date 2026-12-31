"""Compose a HUD from selected UI prefabs and register only its dependencies."""

import json
import re
from html import escape

from layout import flatten, intersect
from PIL import Image, ImageColor
from textures import Textures


def load(p):
    return json.loads(p.read_text())


def geometry(box):
    return "position:absolute;" + ";".join(
        f"{k}:{v:.2f}px" for k, v in zip(("left", "top", "width", "height"), box)
    )


def attr(key, value):
    if value is None:
        return ""
    return f' {key}="{escape(str(value), quote=True)}"'


def direct_text(value):
    # The positioned HUD parser cannot decode HTML entities in literal text.
    text = str(value)
    if len(text) > 1024 or any(c in text for c in "&<>"):
        raise ValueError(
            "This literal needs a font atlas or a text binding. Use a short plain action label."
        )
    return text


def fit(box, image):
    x, y, w, h = box
    s = min(w / image.width, h / image.height)
    return (
        x + (w - image.width * s) / 2,
        y + (h - image.height * s) / 2,
        image.width * s,
        image.height * s,
    )


class Hud:
    def __init__(self, library, output):
        self.library = library
        self.output = output
        self.output.mkdir(exist_ok=True, parents=True)
        catalog = load(library / "catalog.json")
        if catalog["version"] != 1:
            raise ValueError("Unsupported UI library version")
        self.images = catalog["images"]
        self.sprites = {v["path"]: k for k, v in self.images.items()}
        self.prefabs = catalog["prefabs"]
        self.textures = Textures(library, self.images)
        self.used = {}
        self.actions = set()
        self.emitters = {}

    def save(self, name, image):
        if not re.fullmatch("[a-z][a-z0-9-]*", name) or name in self.used:
            raise ValueError(f"Invalid or duplicate sprite id {name}")
        file = self.output / (name + ".png")
        image.save(file)
        self.used[name] = file

    def paint(self, node, box, options):
        x, y, w, h = box
        size = tuple(max(1, min(4096, round(d))) for d in (w, h))
        if "label" in node:
            label = node["label"]
            text = options.get("text", label["text"])
            color = ImageColor.getcolor(options["color"], "RGBA") if "color" in options else label["tint"]
            font_size = float(options.get("fontSize", label["size"]))
            img = self.textures.label(
                text,
                (size[0], max(1, min(size[1], round(font_size * 0.9)))),
                color,
                options.get("outline"),
            )
            if img is None:
                return None, box
            left = {1: 0, 4: w - img.width}.get(label["align"], (w - img.width) / 2)
            top = {256: 0, 1024: h - img.height}.get(label["vertical"], (h - img.height) / 2)
            return img, (x + left, y + top, *img.size)
        if not node.get("image") or not node.get("showMask", True):
            return None, box
        image = node["image"].copy()
        if "sprite" in options:
            image["guid"] = self.sprites[options["sprite"]]
        if "color" in options:
            image["tint"] = ImageColor.getcolor(options["color"], "RGBA")
        img = self.textures.sprite(image, size)
        if image.get("aspect"):
            box = fit(box, img)
        if node["scale"][0] < 0:
            img = img.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        if node["scale"][1] < 0:
            img = img.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
        angle = node.get("angle", 0)
        if angle % 360:
            img = img.resize(size).rotate(angle, Image.Resampling.BICUBIC, expand=True)
            box = (x + (w - img.width) / 2, y + (h - img.height) / 2, *img.size)
        return img, box

    def piece(self, item):
        x, y, width, height = item["box"]
        changes = item.get("overrides", {}).copy()
        changes["root"] = {**item, **changes.get("root", {})}
        if "prefab" in item:
            path = self.library / self.prefabs[item["prefab"]]
            if not path.resolve().is_relative_to(self.library / "prefabs"):
                raise ValueError("Unexpected prefab location")
            root = load(path)["root"]
        else:
            root = dict(id="0", name=item["id"], scale=[1, 1], children=[])
            if "sprite" in item:
                root["image"] = dict(
                    guid=None, tint=[255] * 4, sliced=False, aspect=item.get("aspect", True)
                )
            elif "text" in item or "bind" in item:
                root["label"] = dict(text="", tint=[255] * 4, size=height, align=2, vertical=512)
            else:
                raise ValueError(f"Expected sprite, prefab or label in {item['id']}")
        scale = item.get("scale", 1)
        if (
            not all(isinstance(v, (int, float)) and abs(v) <= 65536 for v in item["box"])
            or not 0 < scale <= 1024
            or min(width, height) <= 0
        ):
            raise ValueError("Invalid item box or scale")
        html = []
        for i, (node, rect, clip, opts, fill) in enumerate(
            flatten(root, (width / scale, height / scale), self.images, changes)
        ):
            if "emitter" in node:
                emitter = node["emitter"]
                if "continuous" in emitter:
                    emitter["continuous"]["position"] = [
                        x + scale * (rect[0] + rect[2] / 2),
                        y + scale * (rect[1] + rect[3] / 2),
                    ]
                self.emitters[f"fx-{item['id']}-{i}"] = emitter
            if min(rect[2:]) <= 0:
                continue
            action = opts.get("action")
            if action:
                self.actions.add(action)
            props = attr("data-action", action)
            props += attr("data-visible", opts.get("visible", item.get("visible")))
            props += attr("data-opacity", opts.get("opacity"))
            style = ""
            caption = ""
            if "bind" in opts or ("label" in node and not self.textures.font):
                if "bind" not in opts:
                    caption = direct_text(opts.get("text", node["label"]["text"]))
                props += attr("data-bind", opts.get("bind"))
                font = opts.get("fontSize", node.get("label", {}).get("size", 36))
                tint = bytes(node.get("label", {}).get("tint", [255] * 4)).hex()
                color = opts.get("color", "#" + tint)
                ImageColor.getcolor(color, "RGBA")
                style = f";font-size:{min(128, font * scale):.2f}px;text-align:center;color:{color}"
            else:
                img, rect = self.paint(node, rect, opts)
                if img is None and not action:
                    continue
                if clip and img:
                    cut = intersect(clip, rect)
                    if min(cut[2:]) < 1:
                        continue
                    a, b = (cut[0] - rect[0]) / rect[2], (cut[1] - rect[1]) / rect[3]
                    img = img.crop(
                        (
                            round(a * img.width),
                            round(b * img.height),
                            round((a + cut[2] / rect[2]) * img.width),
                            round((b + cut[3] / rect[3]) * img.height),
                        )
                    )
                    if not min(img.size):
                        continue
                    rect = cut
                if img:
                    name = "hud-" + item["id"] + (f"-{i}" if i else "")
                    self.save(name, img)
                    props += attr("data-image", name)
                    source = node.get("image", {}).get("fill")
                    if source:
                        mode = source["FillMethod"]
                        origin = source["FillOrigin"]
                        direction = (
                            ("left", "right")[origin]
                            if mode == 0
                            else ("bottom", "top")[origin]
                            if mode == 1
                            else "radial"
                        )
                        fill = (direction, opts.get("fill", source["FillAmount"]))
                        if direction == "radial":
                            props += attr("data-fill-angle", [180, 270, 0, 90][origin])
                            if not source["FillClockwise"]:
                                props += attr("data-fill-sweep", "counterclockwise")
                    if fill:
                        props += attr("data-image-fill", fill[0]) + attr("data-fill-amount", fill[1])
            tag = "button" if action else "div"
            a, b, w, h = [v * scale for v in rect]
            style = geometry((a + x, b + y, w, h)) + style
            # Canvas buttons derive their accessible name from their direct text.
            if action and opts.get("aria") and not caption:
                caption = direct_text(opts["aria"])
                style += ";font-size:16px;color:#ffffff00"
            html.append(f'<{tag}{props} style="{escape(style, quote=True)}">{caption}</{tag}>')
        return html

    def compose(self, screen):
        w, h = screen["reference"]
        if len(screen["items"]) > 1024 or not all(isinstance(v, int) and 16 <= v <= 8192 for v in (w, h)):
            raise ValueError("Unsupported layout size")
        if len({i["id"] for i in screen["items"]}) != len(screen["items"]):
            raise ValueError("Duplicate layout item id")
        for item in screen["items"]:
            if not re.fullmatch("[a-z][a-z0-9-]{0,45}", item["id"]):
                raise ValueError("Expected a short lowercase item id")
        layers = [self.piece(item) for item in screen["items"]]
        lines = []
        if "background" in screen:
            self.save("hud-background", self.textures.read(self.sprites[screen["background"]]))
            lines.append('<div data-image="hud-background" style="position:absolute;inset:0"></div>')
        lines += [
            f'<div data-safe-area data-reference="{w}x{h}">',
            '<div style="position:absolute;left:50%;top:50%;width:0px;height:0px">',
            f'<div style="{geometry((-w / 2, -h / 2, w, h))}">',
        ]
        # Inter-element whitespace counts toward the parent's direct-text limit.
        # Keep generated HUDs readable without making large screens switch layout engines.
        elements = [element for layer in layers for element in layer]
        if len(elements) + len(lines) > 4096:
            raise ValueError("Screen exceeds the 4096-element HUD limit")
        for start in range(0, len(elements), 8):
            lines.append("".join(elements[start : start + 8]))
        return "\n".join(lines + ["</div>", "</div>", "</div>", ""])


def compose(library, output, screen):
    hud = Hud(library, output)
    markup = hud.compose(screen)
    if len(markup.encode()) > 1_048_576 or len(hud.emitters) > 32:
        raise ValueError("Screen exceeds the engine's HUD or particle limits")
    (output / "hud.html").write_text(markup, encoding="utf8")
    assets = {name: path.name for name, path in hud.used.items()}
    scene = {"required": sorted(assets)}
    if hud.emitters:
        from shutil import copyfile

        copyfile(library / "particles.png", output / "particles.png")
        assets["hud-particles"] = "particles.png"
        scene.update(atlas="hud-particles", particles=dict(capacity=1024, emitters=hud.emitters))
    manifest = dict(version=1, assets=assets, scene=scene, actions=sorted(hud.actions))
    (output / "bindings.json").write_text(
        json.dumps(manifest, sort_keys=True, indent=2, allow_nan=False) + "\n"
    )
    return dict(images=len(hud.used), emitters=len(hud.emitters), actions=manifest["actions"])
