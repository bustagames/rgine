"""Write the scene of Crosswalk City: the city, its cars, its signals and its people."""
import json
from pathlib import Path

SCENE = Path(__file__).resolve().parents[1] / "scenes/city.json"

# The numbers that a player can choose, and where each starts.
PEOPLE = [100, 200, 400, 600, 900, 1200]
CARS = [10, 20, 30, 45, 60, 70]
START = {"people": 3, "cars": 3}

# The kinds of twelve cars in a row, as in gameplay/src/cars.rs.
KINDS = ["car-a", "car-b", "car-c", "car-taxi", "bus"]
MIX = [0, 1, 3, 2, 0, 4, 1, 2, 3, 0, 1, 2]

# Furniture that people walk around stands where gameplay/src/city.rs has it.
CURB = 6.45
BENCHES = [[14, .24, 26.95], [30, .24, 26.95], [14, .24, 17.05], [30, .24, 17.05]]


def main():
    scene = json.loads(SCENE.read_text())
    drop = ("car-", "bus-", "ambulance", "stop-", "go-", "walk", "arrow-", "alert-", "light-", "signal-")
    entities = [e for e in scene["entities"] if not e["id"].startswith(drop) or e["id"] == "bus-stop"]
    for entity in entities:
        name, position = entity["id"], entity["position"]
        if name.startswith(("tree-", "lamp-")):
            axis = 0 if abs(position[0]) < 7 else 2
            position[axis] = CURB if position[axis] > 0 else -CURB
        elif name.startswith("bench-"):
            entity["position"] = BENCHES[int(name[-1])]
        elif name == "bus-stop":
            entity["position"] = [9.7, .12, -19]
    for index in range(CARS[-1]):
        entities.append({"id": f"car-{index}", "position": [0, 0, 0], "movable": True,
                         "components": {"asset": KINDS[MIX[index % len(MIX)]]}})
    for index in range(36):
        entities.append({"id": f"signal-{index}", "position": [0, .12, 0], "movable": True,
                         "components": {"asset": "city-signal-red",
                                        "frames": ["city-signal-amber", "city-signal-green", "city-signal-walk"]}})
    members = [{"asset": f"walker-{look}-0", "frames": [f"walker-{look}-{frame}" for frame in range(1, 8)],
                "lod": [{"distance": 38, "asset": f"walker-{look}-far-0",
                         "frames": [f"walker-{look}-far-{frame}" for frame in range(1, 4)]}]}
               for look in "abcdefgh"]
    scene.update(entities=entities, required=["ui-city"],
                 crowds={"people": {"count": PEOPLE[-1], "members": members}},
                 data={"people": PEOPLE, "cars": CARS, "start": START})
    SCENE.write_text(json.dumps(scene) + "\n")


if __name__ == "__main__":
    main()
