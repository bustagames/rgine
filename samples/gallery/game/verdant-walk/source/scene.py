"""Write scenes/meadow.json: the valley's settings, trees, birds and bees."""
from math import cos, hypot, sin, tau
from pathlib import Path
from random import Random
import json

SCENES = Path(__file__).resolve().parents[1] / "scenes"
rng = Random(73)
KINDS = ("oak", "ash", "maple")
# Metres from the camera at which trees use their simpler meshes.
FAR = 18
SMOOTH = {"0": "plain", "1": "grass", "2": "path", "3": "bed", "4": "rock", "5": "bark", "6": "planks", "7": "plain"}

# Trees close to the trail. The first one carries the hive.
NEAR = [(-3.6, .6, "oak"), (-5.2, -7.0, "maple"), (-4.4, -12.6, "ash"), (11.2, -9.4, "oak"),
        (6.4, 2.6, "maple"), (-8, -2, "ash"), (2.7, 6.9, "ash"), (-3.9, 7.4, "maple"), (12.4, -.8, "ash")]


def surface(name, roughness, normal, tint=(1, 1, 1)):
    return {"base_color_texture": f"{name}-color", "normal_texture": f"{name}-normal",
            "base_color": list(tint), "roughness": roughness, "normal_strength": normal}


def part(name, asset, used="", **extra):
    components = {"asset": asset, **extra}
    if used:
        components["mesh_materials"] = {key: SMOOTH[key] for key in used}
    return {"id": name, "position": [0, 0, 0], "components": components}


def tree(name, x, y, z, kind):
    """Trees are movable only so that equal ones share one mesh and its LOD.

    Wood and leaves change level together at one distance. Their height on screen
    differs and depends on where the camera looks, so it made them blink.
    """
    place = {"movable": True, "position": [round(x, 2), round(y, 2), round(z, 2)]}
    return [
        {"id": name, **place, "components": {
            "asset": kind, "mesh_materials": {"5": "bark"},
            "lod": [{"distance": FAR, "asset": f"{kind}-far"}]}},
        {"id": f"{name}-leaves", **place, "components": {
            "asset": f"{kind}-leaves", "material": "foliage",
            "lod": [{"distance": FAR, "asset": f"{kind}-leaves-far"}]}},
    ]


def forest():
    from generate import height
    placed = [(x, z) for x, z, _ in NEAR]
    entities, tries = [], 0
    while len(placed) < len(NEAR) + 120 and tries < 6000:
        tries += 1
        turn, reach = rng.uniform(0, tau), 13 + 27 * rng.random()**.8
        x, z = 1 + reach * cos(turn), -4 + reach * sin(turn)
        if -3.4 < x < 13.6 and -17.5 < z < -9 or any(hypot(x - a, z - b) < 2.7 for a, b in placed):
            continue
        placed.append((x, z))
        entities += tree(f"wood-{len(placed) - len(NEAR)}", x, float(height(x, z)), z, rng.choice(KINDS))
    return entities


def walk_grid(entities, spawn):
    """Sample the ground, excluding the pond, rock faces and tree trunks."""
    import numpy as np
    from generate import CELL, SAMPLE, WATER, terrain

    # Leave a belt of forest beyond the playable hills.
    x, z = np.meshgrid(np.arange(-18, 20 + CELL, CELL), np.arange(-23, 15 + CELL, CELL))
    # Resample the bent trail columns and the wider cells in the outer hills.
    vx, vy, vz, _, _ = terrain()
    rows = np.array([np.interp(x[0], xs, ys) for xs, ys in zip(vx, vy)])
    floor = np.array([np.interp(z[:, 0], vz[:, 0], col) for col in rows.T]).T
    blocked = floor <= WATER + .015
    for entity in entities:
        if entity["components"].get("asset") in KINDS:
            tx, _, tz = entity["position"]
            blocked |= (x - tx)**2 + (z - tz)**2 < .42**2

    # The cliff and shore each have a single RGM3 section. Mark the footprint
    # of rock above a low step, leaving gravel and small stones traversable.
    for name in ("cliffs", "shore"):
        path = SAMPLE / "assets/models" / f"{name}.rgm"
        if not path.exists():  # First pass, before generate.py builds the meshes.
            continue
        points = np.fromfile(path, dtype="<f4", offset=16).reshape(-1, 15)
        col = np.rint((points[:, 0] - x[0, 0]) / CELL).astype(int)
        row = np.rint((points[:, 2] - z[0, 0]) / CELL).astype(int)
        tall = points[:, 1] > floor[row, col] + .21
        blocked[row[tall], col[tall]] = True

    # Treat the planks as a single surface, with one cell to step up at each end.
    deck = (x >= .25) & (x <= 9) & (abs(z + 8) <= .75)
    floor[deck] = .08
    blocked[deck] = False
    heights = np.round(floor, 3).astype(object)
    heights[blocked] = None
    # Keep the opening view at the authored spawn height.
    col = round((spawn[0] - x[0, 0]) / CELL)
    row = round((spawn[2] - z[0, 0]) / CELL)
    offset = round(spawn[1] - float(floor[row, col]), 3)
    return {"origin": [x[0, 0], z[0, 0]], "spacing": CELL, "height_offset": offset,
            "heights": heights.tolist()}


def write_scene(path, scene):
    """One line per height row and per entity in both versions of the valley."""
    header = json.dumps({k: v for k, v in scene.items() if k not in ("entities", "walk_grid")}, indent=2)[:-2]
    grid = scene["walk_grid"]
    settings = json.dumps({k: v for k, v in grid.items() if k != "heights"})[:-1]
    rows = ",\n".join("    " + json.dumps(row, separators=(",", ":")) for row in grid["heights"])
    body = ",\n".join("    " + json.dumps(entity) for entity in scene["entities"])
    path.write_text(header + ',\n  "walk_grid": ' + settings + ', "heights": [\n' + rows
                    + '\n  ]},\n  "entities": [\n' + body + "\n  ]\n}\n")


def main():
    path = SCENES / "meadow.json"
    scene = {
        "version": 1, "id": "meadow", "gameplay": "gallery-meadow",
        "material_atlas": "materials", "material_mips": 5, "water_reflection_y": -.135,
        "foliage_wind": .022, "spawn": [0, 1.1, 5], "min_horizontal_fov": 72, "move_speed": 2.4,
        "ambient": [.55, .66, .74],
        "lighting": {
            "ambient": [.30, .37, .46], "sunlight": [1.0, .87, .66], "direction": [-.45, .94, -.55],
            "shadows": {"center": [1, 1, -4], "radius": 17, "resolution": 2048, "strength": .96}},
        "sky": [[.09, .16, .38], [.50, .55, .62]], "sky_image": "sky",
        "fog": [12, 85],
        "music": {"asset": "music-meadow", "gain": .16},
        "required": ["ground", "cliffs", "meadow-plants", "ui-meadow", "grass-a", "grass-b", "grass-c",
                     "falls-loop", "bees-loop", "shore-lap", "bird-wings", "bird-alarm",
                     "bird-warbler", "bird-tit", "bird-thrush"],
        "graphics": {
            "texture_edge": 512,
            "post": {"hdr": True, "tone_mapping": "aces", "exposure": .6, "saturation": 1.0,
                     "vignette": .12, "bloom": .12},
            "surfaces": {
                "plain": {"roughness": .75},
                "grass": surface("grass", .95, .8, (.52, .74, .34)), "path": surface("path", .95, 1, (.82, .72, .6)),
                "bed": surface("bed", .8, 1), "rock": surface("rock", .82, 1.1, (.6, .6, .57)),
                "bark": surface("bark", .92, 1.2), "planks": surface("planks", .78, .8)}},
    }
    first = NEAR[0]
    hive = part("hive", "hive", "57")
    hive["position"] = [first[0], 0, first[1]]
    entities = [
        part("land", "ground", "123"), part("granite", "cliffs", "4"), part("stones", "shore", "4"),
        part("meadow", "meadow-plants", material="foliage"),
        {"id": "lookout-deck", "position": [4, 0, -8], "components": {"asset": "lookout", "mesh_materials": {"6": "planks"}}},
        hive,
        part("falls", "falls-sheet", custom_material={"id": "falls"}),
        part("pond", "lake", custom_material={"id": "lake"}),
        part("spray", "mist", custom_material={"id": "mist"}),
    ]
    for side, z in (("north", -8.8), ("south", -7.2)):
        entities.append({"id": f"rail-{side}", "position": [4.6, .43, z],
                         "components": {"solid": True, "bounds": [8.7, .76, .09]}})
    for index, (x, z, kind) in enumerate(NEAR):
        entities += tree(f"tree-{index}", x, 0, z, kind)
    scene["entities"] = entities
    path.write_text(json.dumps(scene))  # generate.height reads the tree places
    entities += forest()
    for i in range(9):
        entities.append({"id": f"bird-{i}", "movable": True, "position": [0, -20, 0], "components": {
            "asset": "robin", "frames": [f"robin-fly-{k}" for k in range(6)], "mesh_materials": {"7": "plain"}}})
    for i in range(5):
        entities.append({"id": f"soaring-{i}", "movable": True, "position": [0, -20, 0], "components": {
            "asset": "swift", "frames": [f"swift-fly-{k}" for k in range(6)], "mesh_materials": {"7": "plain"}}})
    for i in range(26):
        entities.append({"id": f"bee-{i}", "movable": True, "position": [0, -20, 0], "components": {
            "asset": "bee", "mesh_materials": {"7": "plain"}}})
    entities.append({"id": "overlook", "position": [4, 1.1, -8], "components": {
        "bounds": [2.0, 2.2, 1.7], "properties": {"kind": "overlook"}}})
    scene["walk_grid"] = walk_grid(entities, scene["spawn"])
    write_scene(path, scene)


if __name__ == "__main__":
    main()
