"""Write the scene of Parallel Parking.

Run from any folder: python3 samples/gallery/game/parallel-parking/source/scene.py
"""
import json
from pathlib import Path

SCENE = Path(__file__).resolve().parents[1] / "scenes/parking.json"

PAINTS = {
    "red": [.62, .02, .012], "blue": [.05, .12, .5], "gray": [.2, .21, .23], "green": [.02, .15, .06],
    "black": [.014, .014, .018], "white": [.72, .72, .7], "tan": [.42, .3, .13],
}
# The player, then the cars in the order of gameplay/src/lot.rs.
CARS = ["red", "gray", "tan", "white", "black", "tan", "green",
        "gray", "blue", "white", "green", "black", "blue"]


def entities():
    yield from ({"id": name, "position": [0, 0, 0], "components": {"asset": f"parking-{name}"}}
                for name in ("street", "walls", "ramp"))
    for index, paint in enumerate(CARS):
        body = {"asset": "parking-car", "mesh_materials": {
            "0": f"paint-{paint}", "1": "glass", "2": "trim", "3": "headlight", "4": "taillight"}}
        if index == 0:
            body["frames"] = ["parking-car-open"]
        yield {"id": f"car-{index}", "position": [0, 0, 0], "movable": True, "components": body}
        for wheel in range(4):
            yield {"id": f"wheel-{index}-{wheel}", "position": [0, 0, 0], "movable": True,
                   "components": {"asset": "parking-wheel", "mesh_materials": {"0": "rubber", "1": "metal"}}}


def main():
    surfaces = {f"paint-{name}": {"base_color": color, "roughness": .28, "metallic": .25}
                for name, color in PAINTS.items()}
    surfaces |= {
        "glass": {"base_color": [.03, .06, .08], "roughness": .08, "metallic": .6},
        "trim": {"base_color": [.025, .027, .03], "roughness": .6},
        "headlight": {"base_color": [.9, .88, .7], "roughness": .3, "emissive": [.7, .66, .45]},
        "taillight": {"base_color": [.6, .02, .02], "roughness": .3, "emissive": [.45, .01, .01]},
        "rubber": {"base_color": [.018, .019, .022], "roughness": .85},
        "metal": {"base_color": [.62, .64, .66], "roughness": .35, "metallic": .7},
    }
    scene = {
        "version": 1, "id": "parking", "gameplay": "gallery-parallel-parking", "fixed_camera": True,
        "free_mouse": True, "vertical_fov": 30, "min_horizontal_fov": 48,
        "music": {"asset": "music-parking", "gain": .15},
        "required": ["ui-parking", "parking-crash", *(f"parking-engine-{step}" for step in range(9))],
        "ambient": [.6, .78, .92], "sky": [[.2, .45, .82], [.74, .86, .94]],
        "lighting": {"ambient": [.5, .54, .62], "sunlight": [1, .92, .78],
                     "direction": [-.49, .766, -.416],
                     "shadows": {"center": [0, 0, 0], "radius": 44, "resolution": 4096, "strength": .7}},
        "graphics": {"surfaces": surfaces},
        "entities": list(entities()),
    }
    SCENE.write_text(json.dumps(scene) + "\n")


if __name__ == "__main__":
    main()
