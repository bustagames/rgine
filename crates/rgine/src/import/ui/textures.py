"""Cook HUD textures from the original sprites and the included font atlas."""

import json
import re
from functools import lru_cache
from pathlib import Path

from PIL import Image, ImageChops, ImageColor


def cuts(source, dest, first, last):
    if min(first, last) < 0 or max(first, last) > source:
        raise ValueError("Invalid sprite borders")
    # Several authored borders meet exactly. Sample the seam for the middle strip.
    scale = min(1, dest / max(1, first + last))
    low, high = round(first * scale), round(last * scale)
    return [
        (0, first, 0, low),
        (min(first, source - 1), min(source, max(first + 1, source - last)), low, dest - high),
        (source - last, source, dest - high, dest),
    ]


def nine_slice(image, size, border, center=True):
    left, bottom, right, top = [round(v) for v in border]
    out = Image.new("RGBA", size)
    for i, (x, u, a, c) in enumerate(cuts(image.width, size[0], left, right)):
        for j, (y, v, b, d) in enumerate(cuts(image.height, size[1], top, bottom)):
            if c <= a or d <= b or u <= x or v <= y or (not center and i == j == 1):
                continue
            tile = image.crop((x, y, u, v))
            out.paste(tile.resize((c - a, d - b), Image.Resampling.BILINEAR), (a, b))
    return out


class Textures:
    def __init__(self, library, images):
        self.root = Path(library)
        self.images = images
        self.font = None
        if not (self.root / "font.json").is_file():
            return
        self.font = json.loads((self.root / "font.json").read_text())
        page = self.read(self.font["atlas"])
        self.mask = ImageChops.multiply(page.getchannel("R"), page.getchannel("A"))

    @lru_cache(maxsize=32)
    def read(self, key):
        folder = self.root / "images"
        file = folder / self.images[key]["path"]
        if not file.resolve().is_relative_to(folder):
            raise ValueError("Unexpected image location")
        with Image.open(file, formats=["PNG"]) as image:
            return image.convert("RGBA")

    def sprite(self, params, size):
        key = params["guid"]
        tint = tuple(params["tint"])
        if not key:
            return Image.new("RGBA", (1, 1), tint)
        image = self.read(key)
        border = self.images[key]["border"]
        if params["sliced"] and any(border):
            image = nine_slice(image, size, border, params.get("center", True))
        if tint != (255, 255, 255, 255):
            image = ImageChops.multiply(image, Image.new("RGBA", image.size, tint))
        return image

    def label(self, text, size, rgba, outline):
        # Static captions use the supplied glyph metrics. Dynamic strings use data-bind.
        chars = self.font["chars"]
        text = re.sub("<[^>]*>", "", str(text)).strip()
        if not text:
            return None
        lines = text.splitlines()
        fallback = chars.get("?") or chars.get(" ")
        rows = [[chars.get(c, fallback) for c in line] for line in lines]
        if any(g is None for row in rows for g in row):
            raise ValueError("Missing glyph and no fallback in font")
        line = round(self.font["size"])
        if not 1 <= line <= 1024:
            raise ValueError("Unsupported font point size")
        widths = [sum(g[-1] for g in row) for row in rows]
        if max(widths) > 16384 or len(rows) > 32:
            raise ValueError("Caption exceeds the static label limits")
        mask = Image.new("L", (round(max(widths)) + 24, line * len(rows) + 24))
        for idx, row in enumerate(rows):
            dx = (mask.width - widths[idx]) / 2
            for x, y, w, h, bx, by, advance in row:
                top = self.mask.height - y - h
                pos = (round(dx + bx), round(idx * line + line - by))
                if min(x, y, w, h, top) < 0 or x + w > self.mask.width or y + h > self.mask.height:
                    raise ValueError("Glyph exceeds atlas bounds")
                if w and h:
                    mask.paste(self.mask.crop((x, top, x + w, top + h)), pos)
                dx += advance
        bbox = mask.getbbox()
        if not bbox:
            return None
        mask = mask.crop(bbox)
        width, height = size
        ratio = min(width / (mask.width + 14), height / (mask.height + 20))
        dst = (max(1, round(mask.width * ratio)), max(1, round(mask.height * ratio)))
        mask = mask.resize(dst, Image.Resampling.LANCZOS)
        pad = max(1, round(ratio * 5)) if outline else 0
        result = Image.new("RGBA", (dst[0] + pad * 2, dst[1] + pad * 3))
        if outline:
            edge = ImageColor.getcolor(outline, "RGBA")
            for dx, dy in [(0, 1), (0, 2), (1, 0), (1, 3), (2, 1), (2, 2)]:
                result.paste(edge, (dx * pad, dy * pad, dx * pad + dst[0], dy * pad + dst[1]), mask)
        result.paste(tuple(rgba), (pad, pad, pad + dst[0], pad + dst[1]), mask)
        return result
