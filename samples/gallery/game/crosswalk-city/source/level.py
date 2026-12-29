"""Write the scene of Crosswalk City: the city, its cars, its signals and its people."""
import json
from pathlib import Path

SCENE = Path(__file__).resolve().parents[1] / "scenes/city.json"

# The numbers that a player can choose, and where each starts.
PEOPLE = [100, 200, 400, 600, 900, 1200]
CARS = [10, 20, 30, 45, 60, 70]
START = {"people": 3, "cars": 3}

# The looks of twelve cars in a row. The sixth is the bus, as in gameplay/src/cars.rs.
MIX = ["car-a", "car-b", "car-taxi", "car-c", "car-d", "bus", "car-e", "car-b", "car-taxi", "car-f",
       "car-a", "car-police"]
PEOPLE_LOOKS = 13  # As in models.py.

# Furniture that people walk around stands where gameplay/src/city.rs has it.
CURB = 6.45
BENCHES = [[14, .24, 26.95], [30, .24, 26.95], [14, .24, 17.05], [30, .24, 17.05]]


def turn_lamp(entity):
    """Lamps stand at the curb and reach over the road."""
    if entity["id"].startswith("lamp-"):
        x, _, z = entity["position"]
        side = ("east" if x < 0 else "west") if abs(x) < 7 else ("south" if z < 0 else "north")
        entity["components"]["asset"] = "city-lamp-" + side


def main():
    scene = json.loads(SCENE.read_text())
    drop = ("car-", "bus-", "ambulance", "stop-", "go-", "walk", "arrow-", "alert-", "light-", "signal-")
    entities = [e for e in scene["entities"] if not e["id"].startswith(drop) or e["id"] == "bus-stop"]
    for entity in entities:
        turn_lamp(entity)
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
                         "components": {"asset": MIX[index % len(MIX)]}})
    for index in range(36):
        entities.append({"id": f"signal-{index}", "position": [0, .12, 0], "movable": True,
                         "components": {"asset": "city-signal-red",
                                        "frames": ["city-signal-amber", "city-signal-green", "city-signal-walk"]}})
    members = [{"asset": f"walker-{look}-0", "frames": [f"walker-{look}-{frame}" for frame in range(1, 8)],
                "lod": [{"distance": 30, "asset": f"walker-{look}-far-0",
                         "frames": [f"walker-{look}-far-{frame}" for frame in range(1, 4)]}]}
               for look in range(PEOPLE_LOOKS)]
    scene.update(entities=entities, required=["ui-city"],
                 crowds={"people": {"count": PEOPLE[-1], "members": members}},
                 data={"people": PEOPLE, "cars": CARS, "start": START})
    SCENE.write_text(json.dumps(scene) + "\n")


if __name__ == "__main__":
    main()
