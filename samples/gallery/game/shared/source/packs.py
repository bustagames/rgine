"""Cut pictures out of the free packs in `packs/` and place them on a sheet.

The packs, their authors and licences are listed in `../ASSETS.md`.
"""
from functools import lru_cache
from pathlib import Path

from PIL import Image

PACKS = Path(__file__).resolve().parent / "packs"


@lru_cache(None)
def pack(name):
    return Image.open(PACKS / (name + ".png")).convert("RGBA")


def cut(name, x, y, w=16, h=16, unit=16):
    """A piece of a pack. `x` and `y` count in units, `w` and `h` in pixels."""
    x, y = round(x * unit), round(y * unit)
    return pack(name).crop((x, y, x + w, y + h))


def place(sheet, image, x=0, y=0):
    """Draw an image at a position of the current area. Clear pixels keep what is below."""
    if image.size == (sheet.w, sheet.h) and (x, y) == (0, 0) and image.getextrema()[3][0] == 255:
        data, wide = image.tobytes(), 4 * image.width
        for j in range(image.height):
            at = 4 * ((sheet.y + j) * sheet.width + sheet.x)
            sheet.pixels[at:at + wide] = data[j * wide:j * wide + wide]
        return
    pixels = image.load()
    for j in range(image.height):
        for i in range(image.width):
            r, g, b, a = pixels[i, j]
            if a > 127:
                sheet.dot(x + i, y + j, (r, g, b))
            elif a > 20 and 0 <= x + i < sheet.w and 0 <= y + j < sheet.h:
                below = sheet.get(x + i, y + j)
                if below[3]:
                    sheet.dot(x + i, y + j, tuple(round(p + (q - p) * a / 255) for p, q in zip(below, (r, g, b))))


def tint(image, change):
    """The same picture with every visible colour passed through `change`."""
    image = image.copy()
    pixels = image.load()
    for y in range(image.height):
        for x in range(image.width):
            r, g, b, a = pixels[x, y]
            if a:
                pixels[x, y] = (*(max(0, min(255, round(v))) for v in change(r, g, b)), a)
    return image


def corners(name, x, y, high, holes):
    """Tiles for land drawn from its corners. A mask adds 1, 2, 4 and 8 for land at the
    top left, top right, bottom left and bottom right corner of a tile. `x` and `y` name a block
    of 3 x 3 tiles with land in the middle, and `holes` one of 2 x 2 with water in its corners."""
    def at(a, b):
        return cut(name, x + a, y + b)
    a, b = holes
    return {0: high, 8: at(0, 0), 12: at(1, 0), 4: at(2, 0), 10: at(0, 1), 15: at(1, 1), 5: at(2, 1), 2: at(0, 2), 3: at(1, 2), 1: at(2, 2),
            14: cut(name, a, b), 13: cut(name, a + 1, b), 11: cut(name, a, b + 1), 7: cut(name, a + 1, b + 1)}


def tower(sheet, x, y):
    """The tower at the end of a road, 48 x 96: a castle top, bricks, windows and a door."""
    town, tiny, line = "kenney/tiny-town", "kenney/tiny-dungeon", (63, 38, 49)
    sheet.area(x, y, 48, 96)
    for c in range(3):
        for at, row, high in ((0, 8, 16), (16, 9, 4), (20, 10, 16)):
            place(sheet, cut(town, c, row, 16, high), c * 16, at)
        for r in range(4):
            brick = cut(town, 5 if r == 1 and c != 1 else 6, 10)
            place(sheet, tint(brick, lambda r, g, b: (r * .85, g * .85, b * .9)) if c == 2 else brick, c * 16, 36 + r * 16)
    place(sheet, cut(tiny, 9, 3), 16, 80)
    place(sheet, cut(tiny, 5, 2, 16, 14), 16, 60)
    for side in (0, 47):
        sheet.rect(side, 36, 1, 60, line)
