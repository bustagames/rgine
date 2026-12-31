"""Import a UI prefab library from its text serialization. No editor required."""

import json
import math
import re
import shutil
from collections import Counter
from copy import deepcopy
from functools import lru_cache
from pathlib import Path

import yaml
from PIL import Image

HEADER = re.compile(r"^--- !u!\d+ &(-?\d+)( stripped)?\s*$", re.M)
# Standard serialized UI component types with otherwise indistinguishable fields.
VERTICAL_LAYOUT = "59f8146938fff824cb5fd77236b75775"
RECT_MASK = "3312d7739989d2b4e91e6319e9a96d76"
LOADER = getattr(yaml, "CSafeLoader", yaml.SafeLoader)


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, allow_nan=False, indent=2) + "\n")


def guid(path):
    match = re.search(r"^guid: ([a-fA-F0-9]{32})$", Path(str(path) + ".meta").read_text(), re.M)
    if not match:
        raise ValueError(f"Invalid asset GUID for {path.name}")
    return match[1]


def documents(text):
    if len(text) > 8 * 1024 * 1024 or re.search(r"(?:^|[ \t,{\[])\*[a-zA-Z0-9_-]+(?:\s|,|$)", text, re.M):
        raise ValueError("UI source too large or contains YAML aliases")
    headers = list(HEADER.finditer(text))
    if not headers:
        raise ValueError("Expected text-serialized asset")
    records = {}
    for i, match in enumerate(headers):
        stop = headers[i + 1].start() if i + 1 < len(headers) else len(text)
        doc = yaml.load(text[match.end() : stop], Loader=LOADER)
        ((kind, data),) = doc.items()
        key = int(match[1])
        if key in records:
            raise ValueError(f"Duplicate file id {key}")
        records[key] = dict(data, kind=kind, stripped=bool(match[2]))
    return records


def vector(data, axes="xy"):
    return [data[a] for a in axes]


def color(value):
    return [round(255 * min(max(c, 0), 1)) for c in vector(value, "rgba")]


def copy_images(source, out):
    sprites = {}
    paths = sorted(p for p in source.rglob("*") if p.suffix.lower() == ".png")
    for p in paths:
        relative = p.relative_to(source)
        dest = out / "images" / relative
        key = guid(p)
        if dest.exists() or key in sprites:
            raise ValueError(f"Duplicate sprite path or id for {relative}")
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(p, dest)
        with Image.open(dest, formats=["PNG"]) as image:
            size = image.size
            if max(size) > 8192 or image.width * image.height > 32 << 20:
                raise ValueError(f"Image too large: {relative}")
            image.verify()
        meta = Path(str(p) + ".meta").read_text()
        border = re.search(r"spriteBorder: (\{.*\})", meta)
        # Source edge order is left, bottom, right, top.
        edges = vector(yaml.safe_load(border[1]), "xyzw") if border else [0] * 4
        sprites[key] = dict(path=relative.as_posix(), size=size, border=edges)
    return sprites


def copy_font(font, atlas, out):
    # Retain the supplied glyph metrics for static labels, without duplicating texture data.
    metrics = font.read_text().split("  m_FaceInfo:\n", 1)[1].split("  m_AtlasTextures:", 1)[0]
    fields = yaml.load("  m_FaceInfo:\n" + metrics, Loader=LOADER)
    glyphs = {g["m_Index"]: g for g in fields["m_GlyphTable"]}
    chars = {}
    for c in fields["m_CharacterTable"]:
        g = glyphs[c["m_GlyphIndex"]]
        m = g["m_Metrics"]
        chars[chr(c["m_Unicode"])] = [
            g["m_GlyphRect"]["m_" + k] for k in ("X", "Y", "Width", "Height")
        ] + [m["m_HorizontalBearingX"], m["m_HorizontalBearingY"], m["m_HorizontalAdvance"]]
    write(
        out / "font.json", dict(atlas=guid(atlas), size=fields["m_FaceInfo"]["m_PointSize"], chars=chars)
    )


def particle_atlas(source, sprites, out):
    textures = {}
    for path in sorted(source.rglob("*.mat")):
        ref = re.search(r"_MainTex:\s+m_Texture: .*?guid: (\w+)", path.read_text())
        if ref and ref[1] in sprites and Path(str(path) + ".meta").is_file():
            textures[guid(path)] = ref[1]
    used = sorted(set(textures.values()))
    if not used:
        return {}
    # Keep the original PNGs and provide a single sheet for the scene emitter API.
    if len(used) > 256:
        raise ValueError("Particle atlas exceeds 256 sprites")
    step = 256
    cols = math.ceil(math.sqrt(len(used)))
    sheet = Image.new("RGBA", (step * cols, step * cols))
    rects = {}
    for i, key in enumerate(used):
        with Image.open(out / "images" / sprites[key]["path"]) as image:
            img = image.convert("RGBA")
            img.thumbnail((step - 2, step - 2), Image.Resampling.LANCZOS)
        x, y = i % cols * step + 1, i // cols * step + 1
        sheet.paste(img, (x, y))
        rects[key] = [x, y, *img.size]
    sheet.save(out / "particles.png")
    return {key: rects[tex] for key, tex in textures.items()}


def emitter(o, rect, scale):
    # Approximate curves by their endpoints in the engine's 2D particle domain.
    initial = o["InitialModule"]
    lifetime = initial["startLifetime"]
    high = lifetime["scalar"]
    low = lifetime["minScalar"] if lifetime["minMaxState"] == 3 else high
    ticks = sorted(min(600, max(1, round(v * 60))) for v in (low, high))
    size = max(1, min(2048, round(initial["startSize"]["scalar"] * scale)))
    speed = abs(initial["startSpeed"]["scalar"] * scale)
    rgba = vector(initial["startColor"]["maxColor"], "rgba")
    rotation = o["RotationModule"]
    spin = -math.degrees(rotation["curve"]["scalar"]) if rotation.get("enabled") else 0
    rate = o["EmissionModule"]["rateOverTime"]["scalar"]
    result = dict(
        sprite=rect,
        lifetime=ticks,
        size=[size, size],
        velocity=[[-speed, -speed], [speed, speed]],
        visual=dict(color=[rgba, rgba[:3] + [0]], spin=max(-3600, min(3600, spin))),
    )
    if o["looping"] and rate > 0:
        result["continuous"] = dict(position=[0, 0], count=1, interval_ticks=max(1, round(60 / rate)))
    return result


def override(records, changes, issues):
    for change in changes:
        target = change["target"]["fileID"]
        if target not in records:
            issues[f"orphan override {target}"] += 1
            continue
        obj = records[target]
        *parents, key = change["propertyPath"].split(".")
        for part in parents:
            obj = obj.setdefault(part, {})
        value = change.get("value")
        if isinstance(obj.get(key), dict) and "fileID" in obj[key]:
            value = change["objectReference"]
        obj[key] = value


def fields(obj, *names):
    return {k: obj["m_" + k] for k in names if "m_" + k in obj}


@lru_cache(maxsize=16)
def read_prefab(path):
    return documents(path.read_text(encoding="utf-8-sig"))


def convert(path, sources, images, atlas):
    issues = Counter()
    visited = [0]

    def tree(asset, changes=(), chain=()):
        if asset in chain:
            raise ValueError(f"Cyclic prefab instance in {asset.name}")
        records = read_prefab(asset)
        if changes:
            records = deepcopy(records)
        override(records, changes, issues)
        roots = [
            key
            for key, r in records.items()
            if r["kind"] in ("RectTransform", "Transform")
            and not r["stripped"]
            and r["m_Father"]["fileID"] == 0
        ]
        (root,) = roots
        ids = set()

        def node(key):
            r = records[key]
            if (asset, key) in ids:
                raise ValueError(f"Duplicate or cyclic child {key} in {asset.name}")
            ids.add((asset, key))
            visited[0] += 1
            if visited[0] > 16384:
                raise ValueError("UI tree exceeds 16384 nodes")
            if r["stripped"]:
                inst = records[r["m_PrefabInstance"]["fileID"]]
                sub = sources[inst["m_SourcePrefab"]["guid"]]
                instance = tree(sub, inst["m_Modification"]["m_Modifications"], chain + (asset,))
                return dict(instance, instance=str(key), source=sub.stem)
            go = records[r["m_GameObject"]["fileID"]]
            parts = [records[c["component"]["fileID"]] for c in go["m_Component"]]
            rot = r["m_LocalRotation"]
            n = dict(
                id=str(key),
                name=str(go["m_Name"]),
                active=bool(go["m_IsActive"]),
                scale=vector(r["m_LocalScale"]),
                angle=round(2 * math.degrees(math.atan2(rot["z"], rot["w"])), 4),
            )
            if r["kind"] == "RectTransform":
                for name, field in [
                    ("min", "AnchorMin"),
                    ("max", "AnchorMax"),
                    ("offset", "AnchoredPosition"),
                    ("size", "SizeDelta"),
                    ("pivot", "Pivot"),
                ]:
                    n[name] = vector(r["m_" + field])
            else:
                n.update(
                    min=[0.5, 0.5],
                    max=[0.5, 0.5],
                    offset=vector(r["m_LocalPosition"]),
                    size=[0, 0],
                    pivot=[0.5, 0.5],
                )
            for c in parts:
                kind = c["kind"]
                script = c.get("m_Script", {}).get("guid", "unknown")
                if not c.get("m_Enabled", 1) and kind != "ParticleSystemRenderer":
                    continue
                if kind == "ParticleSystem":
                    if not c.get("EmissionModule", {}).get("enabled"):
                        continue
                    material = next(
                        (
                            v["m_Material"]["guid"]
                            for v in parts
                            if v.get("m_Material", {}).get("guid") in atlas
                        ),
                        None,
                    )
                    if material in atlas:
                        n["emitter"] = emitter(c, atlas[material], abs(n["scale"][0]))
                    else:
                        issues["missing particle material"] += 1
                    issues["approximate particle curves and blending"] += 1
                elif kind not in ("MonoBehaviour", "SpriteRenderer"):
                    if kind not in (
                        "Transform",
                        "RectTransform",
                        "CanvasRenderer",
                        "ParticleSystemRenderer",
                    ):
                        issues[kind] += 1
                elif "m_Sprite" in c:
                    sprite = c["m_Sprite"].get("guid")
                    tint = color(c["m_Color"])
                    if sprite and sprite not in images:
                        issues[
                            "solid fallback"
                            if sprite.startswith("00000000")
                            else "missing sprite " + sprite
                        ] += 1
                        if not sprite.startswith("00000000"):
                            tint[3] = 0
                        sprite = None
                    n["image"] = dict(
                        guid=sprite,
                        tint=tint,
                        sliced=c.get("m_Type") == 1,
                        center=bool(c.get("m_FillCenter", 1)),
                        aspect=bool(c.get("m_PreserveAspect")),
                    )
                    if c.get("m_Type") == 3:
                        n["image"]["fill"] = fields(
                            c, "FillMethod", "FillOrigin", "FillClockwise", "FillAmount"
                        )
                    if c.get("m_Material", {}).get("fileID"):
                        issues["custom image material"] += 1
                elif "m_text" in c:
                    n["label"] = dict(
                        text=str(c["m_text"] if c["m_text"] is not None else ""),
                        size=c["m_fontSize"],
                        tint=color(c["m_fontColor"]),
                        align=c.get("m_HorizontalAlignment", 2),
                        vertical=c.get("m_VerticalAlignment", 512),
                        font=c.get("m_fontAsset", {}).get("guid"),
                    )
                elif "m_FillRect" in c:
                    n["slider"] = dict(
                        target=str(c["m_FillRect"]["fileID"]),
                        direction=c["m_Direction"],
                        value=c["m_Value"],
                        min=c["m_MinValue"],
                        max=c["m_MaxValue"],
                    )
                elif "m_Interactable" in c:
                    typ = "toggle" if "m_IsOn" in c else "input" if "m_TextComponent" in c else "button"
                    n["control"] = dict(type=typ, enabled=bool(c["m_Interactable"]))
                    if typ == "toggle":
                        n["control"]["checked"] = bool(c["m_IsOn"])
                    if typ == "input":
                        issues["text input needs game handler"] += 1
                elif "m_ChildAlignment" in c:
                    n["layout"] = fields(
                        c,
                        "Padding",
                        "Spacing",
                        "ChildAlignment",
                        "CellSize",
                        "Constraint",
                        "ConstraintCount",
                        "ChildControlWidth",
                        "ChildControlHeight",
                        "ChildForceExpandWidth",
                        "ChildForceExpandHeight",
                        "ReverseArrangement",
                    )
                    n["layout"]["axis"] = 1 if script == VERTICAL_LAYOUT else 0
                elif "m_HorizontalFit" in c:
                    n["fit"] = [c["m_HorizontalFit"], c["m_VerticalFit"]]
                elif "m_LayoutPriority" in c:
                    n["layoutItem"] = fields(
                        c, "IgnoreLayout", "PreferredWidth", "PreferredHeight", "MinWidth", "MinHeight"
                    )
                elif "m_ShowMaskGraphic" in c or "m_Softness" in c or script == RECT_MASK:
                    n["clip"] = True
                    n["showMask"] = bool(c.get("m_ShowMaskGraphic", 1))
                    issues["rectangular clipping"] += 1
                elif "m_Content" in c:
                    n["scroll"] = fields(c, "Horizontal", "Vertical", "Sensitivity")
                    issues["scroll input needs game handler"] += 1
                elif "m_EffectColor" in c:
                    n["shadow"] = dict(
                        tint=color(c["m_EffectColor"]), offset=vector(c["m_EffectDistance"])
                    )
                elif "m_TextComponent" not in c and c.get("m_Material", {}).get("guid") not in atlas:
                    issues["unmapped component " + script] += 1
            n["children"] = [node(kid["fileID"]) for kid in r["m_Children"]]
            return n

        result = node(root)
        for key, obj in records.items():
            if (
                obj["kind"] in ("RectTransform", "Transform")
                and not obj["stripped"]
                and (asset, key) not in ids
            ):
                raise ValueError(f"Unreachable node {key} in {asset.name}")
        return result

    return dict(version=1, guid=guid(path), root=tree(path), review=dict(issues))


def import_pack(source, out, font=None, font_atlas=None):
    sprites = copy_images(source, out)
    if font:
        copy_font(font, font_atlas, out)
    atlas = particle_atlas(source, sprites, out)
    paths = sorted(source.rglob("*.prefab"))
    sources = {guid(p): p for p in paths}
    if not paths or len(sources) != len(paths):
        raise ValueError("Expected prefabs with unique GUIDs")
    index, report = {}, {}
    counts = Counter(p.stem for p in paths)
    for path in paths:
        name = path.stem if counts[path.stem] == 1 else guid(path)
        if name in index:
            raise ValueError(f"Duplicate prefab key {name}")
        dest = Path("prefabs") / (guid(path) + ".json")
        data = convert(path, sources, sprites, atlas)
        write(out / dest, data)
        index[name] = dest.as_posix()
        if data["review"]:
            report[name] = data["review"]
    write(out / "catalog.json", dict(version=1, images=sprites, prefabs=index))
    write(out / "report.json", report)
    findings = Counter()
    for notes in report.values():
        findings.update(notes)
    return dict(
        images=len(sprites),
        prefabs=len(index),
        reviewCount=len(report),
        findings=dict(findings.most_common(64)),
    )
