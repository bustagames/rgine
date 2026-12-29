"""Pack the plant atlas and the surface maps. Needs numpy, scipy and Pillow.

ASSETS.md lists the source of every image.
"""
from math import cos, pi, sin, tau
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage

SOURCE = Path(__file__).resolve().parent / "texture-sources"
TEXTURES = SOURCE.parents[1] / "assets/textures"
EDGE = 512
SURFACES = {"grass": "forrest_ground_01", "path": "rocky_trail", "bed": "ganges_river_pebbles",
            "rock": "marble_cliff_05", "bark": "bark_brown_02", "planks": "old_planks_02"}
rng = np.random.default_rng(73)


def surface(name, source):
    def load(kind):
        with Image.open(SOURCE / f"{source}-{kind}.jpg") as image:
            return image.convert("RGB").resize((EDGE, EDGE), Image.Resampling.LANCZOS)
    load("color").save(TEXTURES / f"{name}-color.png", optimize=True)
    # The sources point green up the image. The engine measures V downwards.
    r, g, b = load("normal").split()
    normal = Image.merge("RGB", (r, g.point(lambda v: 255 - v), b))
    normal.save(TEXTURES / f"{name}-normal.png", optimize=True)


def sky():
    """Turn the panorama until its sun agrees with the light of the scene."""
    with Image.open(SOURCE / "kloofendal_48d_partly_cloudy_puresky.jpg") as image:
        pixels = np.asarray(image.convert("RGB").resize((1536, 768), Image.Resampling.LANCZOS)).copy()
    pixels = np.roll(pixels, -round(77 / 360 * pixels.shape[1]), axis=1)
    # Hills hide everything below the horizon, so one colour per column is enough.
    horizon = pixels.shape[0] // 2
    pixels[horizon + 24:] = pixels[horizon + 24].mean(0).round()
    Image.fromarray(pixels).save(TEXTURES / "sky.png", optimize=True)


def pieces(name):
    """Cut out the separate plants of one scan, each standing upright."""
    with Image.open(SOURCE / f"{name}.png") as image:
        sheet = image.convert("RGBA")
    labels, count = ndimage.label(np.asarray(sheet)[..., 3] > 90, np.ones((3, 3)))
    found = []
    for box, index in zip(ndimage.find_objects(labels), range(1, count + 1)):
        if (labels[box] == index).sum() > 900:
            pixels = np.asarray(sheet)[box].copy()
            pixels[labels[box] != index] = 0
            found.append(Image.fromarray(pixels))
    return found


def bleed(image):
    """Continue the colour of the nearest solid texel, so that edges stay clean."""
    pixels = np.asarray(image).copy()
    solid = pixels[..., 3] > 200
    near = ndimage.distance_transform_edt(~solid, return_distances=False, return_indices=True)
    pixels[..., :3] = pixels[near[0], near[1], :3]
    return Image.fromarray(pixels)


def premultiplied(size):
    return Image.new("RGBA", size, (0, 0, 0, 0))


def spray(leaves, size):
    """A twig with overlapping leaves, rooted at the middle of the lower edge."""
    image = premultiplied((size, size))
    draw = ImageDraw.Draw(image)

    # A stem with side twigs. Each place holds a point, a direction and a size.
    twigs = [(size * .5, size * .985, 0, size * .72)]
    for t, side in ((.16, -1), (.24, 1), (.42, -1), (.5, 1), (.68, -1), (.74, 1)):
        twigs.append((size * .5, size * (.985 - .72 * t), side * (58 - 22 * t), size * (.44 - .2 * t)))
    places = []
    for number, (x, y, turn, length) in enumerate(twigs):
        bend = rng.normal() * 14
        points = []
        for t in np.linspace(0, 1, 16):
            a = (turn + bend * t) * pi / 180
            points.append((x, y))
            x, y = x + sin(a) * length / 15, y - cos(a) * length / 15
        draw.line(points, fill=(74, 58, 40, 255), width=max(3, size // (120 if number == 0 else 200)))
        count = 9 if number == 0 else 7
        for k in range(count):
            t = .3 + .7 * k / (count - 1) if number == 0 else .15 + .85 * k / (count - 1)
            places.append((*points[round(t * 15)], turn + bend * t + (0 if k == count - 1 else 52 * (-1)**k)))
    order = rng.permutation(len(places))
    for index in order:
        x, y, turn = places[index]
        angle = turn + rng.normal() * 14
        leaf = leaves[rng.integers(len(leaves))]
        length = size * .2 * rng.uniform(.78, 1.12)
        scaled = leaf.resize((max(2, int(length * leaf.width / leaf.height)), int(length)), Image.Resampling.LANCZOS)
        shade = rng.uniform(.68, 1.1)
        r, g, b, a = scaled.split()
        scaled = Image.merge("RGBA", [c.point(lambda v, k=k: min(255, int(v * shade * k)))
                                      for c, k in ((r, rng.uniform(.92, 1.1)), (g, 1), (b, .95))] + [a])
        pad = Image.new("RGBA", (int(length * 2.1),) * 2, (0, 0, 0, 0))
        pad.alpha_composite(scaled, ((pad.width - scaled.width) // 2, pad.height // 2 - scaled.height))
        turned = pad.rotate(-angle, Image.Resampling.BICUBIC)
        box = (int(x - turned.width / 2), int(y - turned.height / 2))
        layer = premultiplied((size, size))
        layer.paste(turned, box)
        image.alpha_composite(layer)
    return image


def stand(image, plant, x, length, angle, shade, tint=(1, 1, 1)):
    """Plant an upright cutout at the lower edge and lean it by `angle` degrees."""
    size = image.size
    width = max(3, int(length * plant.width / plant.height))
    scaled = plant.resize((width, int(length)), Image.Resampling.LANCZOS)
    r, g, b, a = scaled.split()
    scaled = Image.merge("RGBA", [c.point(lambda v, k=k: min(255, int(v * shade * k)))
                                  for c, k in zip((r, g, b), tint)] + [a])
    pad = Image.new("RGBA", (int(length * 2.2),) * 2, (0, 0, 0, 0))
    pad.alpha_composite(scaled, ((pad.width - width) // 2, pad.height // 2 - scaled.height))
    turned = pad.rotate(-angle, Image.Resampling.BICUBIC)
    layer = premultiplied(size)
    layer.paste(turned, (int(x - turned.width / 2), int(size[1] - 2 - turned.height / 2)))
    image.alpha_composite(layer)


def lean(x, size, spread):
    return float(np.clip((x / size - .5) * spread + rng.normal() * 7, -34, 34))


def tuft(size):
    image = premultiplied((size, size))
    blades = pieces("Foliage001")[:8] + [p for p in pieces("Foliage006") if p.height > p.width * 6]
    for _ in range(54):
        x = size * float(np.clip(rng.normal(.5, .13), .16, .84))
        plant = blades[rng.integers(len(blades))]
        # Dry blades stand among the green ones.
        tint = (1.45, 1.1, .75) if rng.random() < .16 else (1.12, 1, .8)
        stand(image, plant, x, size * rng.uniform(.38, .9), lean(x, size, 60), rng.uniform(.7, 1.25), tint)
    return image


def weeds(width, height):
    """Seed heads over loose grass, in a wide clump."""
    image = premultiplied((width, height))
    blades = [p for p in pieces("Foliage006") if p.height > p.width * 6]
    heads = pieces("Foliage002") + pieces("Foliage003")
    for index in range(58):
        x = width * float(np.clip(rng.normal(.5, .17), .12, .88))
        seed = index % 3 == 0
        plant = heads[rng.integers(len(heads))] if seed else blades[rng.integers(len(blades))]
        length = height * (rng.uniform(.62, .97) if seed else rng.uniform(.3, .72))
        stand(image, plant, x, length, lean(x, width, 50), rng.uniform(.75, 1.15))
    return image


def bloom(size):
    image = premultiplied((size, size))
    blades = [p for p in pieces("Foliage006") if p.height > p.width * 6]
    for _ in range(12):
        x = size * rng.uniform(.3, .7)
        stand(image, blades[rng.integers(len(blades))], x, size * rng.uniform(.25, .5), lean(x, size, 60), rng.uniform(.6, 1))
    draw = ImageDraw.Draw(image)
    heads = [((238, 236, 226), 11, .062), ((226, 186, 52), 9, .05), ((132, 104, 178), 8, .05)]
    for i in range(7):
        petals, count, radius = heads[i % 3]
        x = size * (.17 + .11 * i + rng.uniform(-.02, .02))
        y = size * rng.uniform(.14, .42)
        draw.line([(size * (.4 + .03 * i), size), (x * .4 + size * .28, y * .45 + size * .5), (x, y)], fill=(88, 116, 52, 255), width=size // 110)
        r = size * radius
        for k in range(count):
            a = k / count * tau
            cx, cy = x + cos(a) * r * .62, y + sin(a) * r * .5
            shade = .84 + .16 * cos(a - 2)
            draw.ellipse((cx - r * .4, cy - r * .33, cx + r * .4, cy + r * .33), fill=(*(int(c * shade) for c in petals), 255))
        draw.ellipse((x - r * .28, y - r * .22, x + r * .28, y + r * .22), fill=(178, 128, 34, 255))
    return image


def atlas():
    image = premultiplied((2048, 1024))
    leaves = pieces("LeafSet001") + pieces("LeafSet024")
    parts = [(spray(leaves, 2048), (1024, 1024), (0, 0)), (tuft(1024), (512, 512), (1024, 0)),
             (bloom(1024), (512, 512), (1536, 0)), (weeds(2048, 1024), (1024, 512), (1024, 512))]
    for part, size, at in parts:
        image.paste(bleed(part.resize(size, Image.Resampling.LANCZOS)), at)
    image.save(TEXTURES / "materials.png", optimize=True)


if __name__ == "__main__":
    for name, source in SURFACES.items():
        surface(name, source)
    sky()
    atlas()
