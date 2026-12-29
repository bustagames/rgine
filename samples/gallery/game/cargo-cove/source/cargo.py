"""Build the art and the ten puzzles of Cargo Cove."""
from cargo_rooms import puzzles
from pathlib import Path as _GalleryPath
import sys as _gallery_sys
_gallery_sys.path.insert(0, str(_GalleryPath(__file__).resolve().parents[2] / "shared/source"))
from packs import cut, place, tint
from pixels import NIGHT, Sheet, base, cat, tilemap, write_scene

T = 16
COLUMNS = 24
ROGUE = "kenney/roguelike"
# Day at the harbour, the ice dock and the night market. Each one shifts the colours of the pack.
LOOKS = [
    dict(sea=lambda r, g, b: (r * .5 - 6, g * .85 - 22, b * .98), wood=lambda r, g, b: (r, g, b), stone=lambda r, g, b: (r * .84, g * .87, b * .95), mark=lambda r, g, b: (r * 1.45, g * .5, b * .4)),
    dict(sea=lambda r, g, b: (r * .9 + 50, g * .75 + 58, b * .6 + 88), wood=lambda r, g, b: (r * .75 + 8, g * .85 + 36, b * .9 + 88), stone=lambda r, g, b: (r * 1.12, g * 1.17, b * 1.23), mark=lambda r, g, b: (r * 1.3, g * .45, b * .75)),
    dict(sea=lambda r, g, b: (r * .3, g * .25 + 2, b * .4 + 14), wood=lambda r, g, b: (r * .75, g * .66, b * .9), stone=lambda r, g, b: (r * .48, g * .45, b * .66), mark=lambda r, g, b: (r * 1.55, g * 1.05, b * .3)),
]


def rogue(c, r, w=16, h=16):
    return cut(ROGUE, c, r, w, h, 17)


def tiles(sheet, t, look):
    at = lambda i: sheet.area(i % COLUMNS * T, (t * 2 + i // COLUMNS) * T, T, T)
    piece = lambda change, *spot: tint(rogue(*spot), look[change])
    sea = lambda: place(sheet, piece("sea", 3, 1))
    foam = tuple(round(v * .35 + 165) for v in look["sea"](200, 235, 240))
    for i in range(4):  # 0..3 sea: calm water, glints and a wave
        at(i)
        place(sheet, piece("sea", *((3, 1), (0, 0), (1, 0), (3, 1))[i]))
        if i == 3:
            for x, y in ((4, 9), (5, 8), (6, 7), (7, 7), (8, 7), (9, 8), (10, 9), (11, 9)):
                sheet.dot(x, y, foam)
    for i in range(4):  # 4..7 floor planks
        at(4 + i)
        place(sheet, piece("wood", 9, 2 + i % 2))
    for i in range(2):  # 8, 9 pad: a plate to press
        at(8 + i)
        place(sheet, piece("wood", 9, 2))
        place(sheet, piece("mark", 48, 17), 0, -1)
    quay = tint(rogue(6, 2), look["stone"])
    for i in range(4):  # 10..13 obstacles: barrel, sack, logs, bare stone
        at(10 + i)
        place(sheet, quay)
        if i < 3:
            thing = rogue(*((24, 0), (26, 2), (53, 22))[i])
            thing = tint(thing, lambda r, g, b: (r * .84, g * .8, b * .82))
            for x in range(16):  # a shadow at its foot
                for y in range(12, 16):
                    if (x - 7.5) ** 2 / 50 + (y - 14) ** 2 / 4 < 1:
                        sheet.dot(x, y, tuple(round(v * .6) for v in sheet.get(x, y)[:3]))
            place(sheet, thing, 0, -1)
    for mask in range(16):  # 20.. shore around the quay: land above, below, left, right
        at(20 + mask)
        sea()
        if mask & 1:  # the side of the quay above
            place(sheet, tint(rogue(6, 3, 16, 7), lambda *c: tuple(v * .62 for v in look["stone"](*c))))
            for x in range(16):
                sheet.rect(x, 7, 1, 1 + (x * 5 % 7 < 3), foam)
        for x in range(16):
            deep = 1 + (x * 5 % 7 < 3)
            if mask & 2:
                sheet.rect(x, 16 - deep, 1, deep, foam)
            if mask & 4:
                sheet.rect(0, x, deep, 1, foam)
            if mask & 8:
                sheet.rect(16 - deep, x, deep, 1, foam)
    at(14)  # a gap that a crate can fill
    sea()
    place(sheet, tint(rogue(9, 3, 16, 4), lambda *c: tuple(v * .55 for v in look["wood"](*c))))
    sheet.rect(0, 4, T, 1, NIGHT)
    at(15)  # the filled gap
    sea()
    place(sheet, tint(rogue(27, 1), lambda r, g, b: (r * .72, g * .78, b * 1.05)))


def crate(sheet, i, lit):
    """The lid of a crate and a lower front, 16 x 21."""
    sheet.area(i * T, 96, T, 21)
    bright = (lambda r, g, b: (r * 1.25, g * 1.2, b * .72)) if lit else (lambda r, g, b: (r * 1.02, g * .92, b * .82))
    place(sheet, tint(rogue(27, 1), bright))
    place(sheet, tint(rogue(27, 1), lambda *c: tuple(v * .72 for v in bright(*c))).crop((0, 11, 16, 16)), 0, 16)
    sheet.rect(0, 20, 16, 1, NIGHT)
    sheet.rect(0, 0, 16, 1, NIGHT)
    sheet.rect(0, 0, 1, 21, NIGHT)
    sheet.rect(15, 0, 1, 21, NIGHT)


def art():
    sheet = Sheet(COLUMNS * T, 144, 71)
    for t, look in enumerate(LOOKS):
        tiles(sheet, t, look)
    crate(sheet, 0, False)
    crate(sheet, 1, True)
    for i in range(4):  # cat: stand and step, right and left
        cat(sheet.area(48 + i * 16, 96, 16, 16), 0, 0, i % 2, i > 1)
    for i in range(2):  # gull
        sheet.area(112 + i * 16, 96, 16, 16)
        sheet.poly([(1, 5 + i * 5), (8, 9), (15, 5 + i * 5), (15, 7 + i * 5), (8, 12), (1, 7 + i * 5)], "ffffff")
        sheet.rect(6, 8, 4, 4, "e8eef8")
        sheet.dot(8, 12, "ff9a3a")
    # Shade's sea is green, and this one is blue.
    blue = lambda r, g, b: (r * .75, g * .72, b * 1.05) if b > r * 1.5 and g > r * 1.5 else (r, g, b)
    ship = lambda name, x, y: tint(cut("shade/" + name, x, y, 32, 32), blue)
    for i, picture in enumerate((ship("WarShip", 0, 0), ship("PirateShip", 0, 0), ship("WarShip", 0, 2))):
        sheet.area(144 + i * 48, 96, 48, 48)
        place(sheet, picture, 8, 8)
    sheet.area(288, 96, 48, 48)  # island with a lighthouse
    clear = cut("shade/Cliff-Water", 0, 0).getpixel((0, 0))
    island = cut("shade/Cliff-Water", 0, 0, 48, 48)
    for x in range(48):
        for y in range(48):
            if island.getpixel((x, y)) == clear:
                island.putpixel((x, y), (0, 0, 0, 0))
    place(sheet, tint(island, blue))
    place(sheet, cut("shade/RedTower", 0, 0), 16, 18)
    place(sheet, cut("shade/RedTower", 0, 0), 16, 9)
    place(sheet, cut("shade/RedTower", 0, 1), 16, 0)
    place(sheet, cut("shade/CoconutTrees", 2, 0), 5, 14)
    place(sheet, cut("shade/CoconutTrees", 4, 0), 29, 18)
    sheet.save("push")


def build():
    art()
    levels, rows = [], []
    for n, p in enumerate(puzzles()):
        theme = 0 if n < 4 else 1 if n < 7 else 2
        first = 1 + theme * 2 * COLUMNS
        wide, tall = max(map(len, p["rows"])), len(p["rows"])
        mark = lambda c, r: p["rows"][r][c] if 0 <= r < tall and 0 <= c < len(p["rows"][r]) else " "
        land = lambda c, r: mark(c, r) not in " ~"
        # Open sea surrounds the quay on screens of any shape.
        side, above = (48 - wide) // 2, (48 - tall) // 2
        for y in range(48):
            row = []
            for x in range(48):
                c, r = x - side, y - above
                seed = (x * 7 + y * 13 + x * y) % 11
                if (c, r) in p["pads"]:
                    row.append(first + 8)
                elif (c, r) in p["gaps"]:
                    row.append(first + 14)
                elif (c, r) in p["cells"]:
                    row.append(first + 4 + seed % 4)
                elif land(c, r):
                    row.append(first + 10 + (seed if seed < 3 else 3))
                else:
                    shore = land(c, r - 1) + 2 * land(c, r + 1) + 4 * land(c - 1, r) + 8 * land(c + 1, r)
                    row.append(first + (20 + shore if shore else [0, 1, 2, 3][seed % 4]))
            rows.append(row)
        order = lambda cells: [list(c) for c in sorted(cells)]
        levels.append({"name": p["name"], "wide": wide, "tall": tall, "at": [side, n * 48 + above], "fill": first + 15,
                       "floor": [sum(1 << c for c, r in p["cells"] if r == y) for y in range(tall)],
                       "pads": order(p["pads"]), "gaps": order(p["gaps"]), "boxes": order(p["boxes"]),
                       "start": list(p["start"]), "par": len(p["moves"])})
    scene = base("push", "cargo", "Cargo Cove", "Push every crate onto a mark", "Move • Undo",
                 sounds=["light-sound", "crate-slide", "splash"], levels=levels)
    scene["view_style"].update(width=176, height=152)
    scene["atlas"] = "push-art"
    scene["tilemap"] = {"tile_size": [T, T], "cell_size": [T, T], "chunk_size": 16, "layers": [tilemap(T, T, 48, rows)]}
    write_scene("push", scene)
    print("cargo", [d["par"] for d in levels])


if __name__ == "__main__":
    build()
