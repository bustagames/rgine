"""Put the pictures of Ember Depths into one atlas, and tell the other scripts where each one is.

The metal panels and the textures of the enemies are free. ../ASSETS.md lists them.
Run it with Pillow, NumPy and the folders that hold the unpacked downloads:

    python surfaces.py FOLDER...
"""
from pathlib import Path
import struct
import sys

HERE = Path(__file__).resolve().parents[1]
SIDE, EDGE, COLUMNS = 512, 16, 4  # a slot, its wrapped edge that keeps neighbours apart, and slots per row
# Each area has its own wall, floor and ceiling.
PANELS = {
    "start-wall": "m-036", "start-floor": "m-018", "start-roof": "m-013",
    "green-wall": "m-029", "green-floor": "m-024", "green-roof": "m-015",
    "blue-wall": "m-030", "blue-floor": "m-040", "blue-roof": "m-016",
    "gold-wall": "m-010", "gold-floor": "m-028", "gold-roof": "m-017",
    "red-wall": "m-011", "red-floor": "m-002", "red-roof": "m-005",
}
KEYS = {"blue": 212, "gold": 42, "red": 3}  # the hue of each key, for the stripes of its door
SLOTS = [*PANELS, "trims", "brute", "gunner", "hound", "plain", *("door-" + key for key in KEYS)]
ROWS = -(-len(SLOTS) // COLUMNS)
TRIMS = ("m-019", "m-020", "m-021")


def spot(name, u, v):
    """Atlas coordinates of a place in a picture, with V down."""
    i = SLOTS.index(name)
    inside = lambda k: EDGE + min(max(k, 0), 1) * (SIDE - 2 * EDGE)
    return (i % COLUMNS * SIDE + inside(u)) / (COLUMNS * SIDE), (i // COLUMNS * SIDE + inside(v)) / (ROWS * SIDE)


PLAIN = spot("plain", .5, .5)


def trim(index, u, v):
    """A place in one of the three strips of pipes."""
    return spot("trims", u, (index + .06 + .88 * v) / 3)


def save(name, vertices):
    """Write triangles of (point, colour, atlas coordinates)."""
    (HERE / "assets/models" / (name + ".rgm")).write_bytes(
        b"RGM2" + b"".join(struct.pack("<8f", *p, *c, *uv) for p, c, uv in vertices))


def main(folders):
    import numpy as np
    from PIL import Image

    def find(name):
        return Image.open(next(p for folder in folders for p in sorted(Path(folder).rglob(name)))).convert("RGB")

    def recolored(name, *changes):
        """Paint the areas of a texture in new colours. The dirt, rust, seams and shadows stay."""
        picture = find(name).resize((1024, 1024), Image.LANCZOS)
        pixels = np.asarray(picture.convert("HSV")).astype(float) / 255
        for (low, high, least, most, dark), (hue, saturation, bright) in changes:
            h, s, v = pixels[..., 0], pixels[..., 1], pixels[..., 2]
            here = (h >= low / 360) & (h <= high / 360) & (s >= least) & (s <= most) & (v >= dark)
            pixels[here] = np.stack([np.full(here.sum(), hue / 360), np.clip(saturation + (s[here] - (least + most) / 2) * .3, 0, 1), np.clip(v[here] * bright, 0, 1)], 1)
        return Image.fromarray((pixels * 255).astype("uint8"), "HSV").convert("RGB")

    def door(hue):
        """The front of the door with the stripes of a key and the dirt of the walls."""
        picture = Image.open(HERE / "source/models/door.png").convert("RGB")
        dirt = np.asarray(find("m-016.jpg").convert("L").resize(picture.size)).astype(float)
        pixels = np.asarray(picture.convert("HSV")).astype(float)
        stripe = (pixels[..., 1] > 120) & (pixels[..., 2] > 60)
        pixels[..., 2] = np.clip(pixels[..., 2] * (dirt / dirt.mean()) ** .45 * 1.25, 0, 255)
        pixels[stripe] = np.stack([np.full(stripe.sum(), hue / 360 * 255), np.full(stripe.sum(), 215), np.clip(pixels[stripe][:, 2] * 1.5, 0, 255)], 1)
        return Image.fromarray(pixels.astype("uint8"), "HSV").convert("RGB")

    any_gray = (0, 360, 0, .16)
    pictures = {"door-" + key: door(hue) for key, hue in KEYS.items()} | {name: find(file + ".jpg") for name, file in PANELS.items()}
    strips = Image.new("RGB", (1024, 768))
    for i, file in enumerate(TRIMS):
        strips.paste(find(file + ".jpg").resize((1024, 256)), (0, i * 256))
    pictures |= {
        "trims": strips,
        # Violet armour with brass, on dark steel.
        "brute": recolored("Mike_Texture.png", ((150, 240, .16, 1, .25), (276, .66, 1.05)), ((*any_gray, .5), (276, .22, .62)), ((15, 50, .5, 1, .3), (42, .8, 1.15))),
        # Poison green armour on gunmetal.
        "gunner": recolored("Stan_Texture.png", ((110, 200, .16, 1, .2), (104, .78, 1.05)), ((*any_gray, .5), (90, .16, .55))),
        # Blood red shell on black joints, with bone-coloured marks.
        "hound": recolored("T_Enemies_BaseColor*.png", ((*any_gray, .55), (356, .86, .92)), ((*any_gray, .2), (350, .2, .5)), ((30, 60, .6, 1, .5), (44, .3, .95))),
        "plain": Image.new("RGB", (8, 8), "white"),
    }
    atlas = Image.new("RGB", (COLUMNS * SIDE, ROWS * SIDE))
    inner = SIDE - 2 * EDGE
    for i, name in enumerate(SLOTS):
        small = pictures[name].resize((inner, inner), Image.LANCZOS)
        cell = Image.new("RGB", (SIDE, SIDE))
        for x in (EDGE - inner, EDGE, EDGE + inner):
            for y in (EDGE - inner, EDGE, EDGE + inner):
                cell.paste(small, (x, y))
        atlas.paste(cell, (i % COLUMNS * SIDE, i // COLUMNS * SIDE))
    path = HERE / "assets/textures/depths-surfaces.png"
    path.parent.mkdir(exist_ok=True)
    atlas.save(path, optimize=True)
    print(atlas.size, path.stat().st_size)


if __name__ == "__main__":
    main(sys.argv[1:])
