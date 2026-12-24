"""Write the three shifts of Crosswalk City: the city, its light and its traffic."""
import json
from pathlib import Path
import random

SCENES = Path(__file__).resolve().parents[1] / "scenes"
LENGTH = 6000  # Ticks in one shift.
POOL = {"car-a": 8, "car-b": 8, "car-c": 8, "car-taxi": 6, "bus": 5, "ambulance": 1}

# Seconds between two cars of a lane at the start, in the middle and at the end.
# An ambulance is (tick, lane). Lanes 0 and 1 are Harbor Street, 2 and 3 Garden Avenue.
SHIFTS = [
    {"scene": "city", "title": "Early birds", "start": 7, "rate": (6.5, 5, 4.2), "bus": .08, "people": 1.0, "strollers": 1000,
     "text": "Let the streets take turns and keep everyone moving.", "ambulances": []},
    {"scene": "city-noon", "title": "Lunch break", "start": 12, "rate": (5.6, 4.7, 4.0), "bus": .1, "people": 1.15, "strollers": 2000,
     "text": "More of everything. Clear the way when you hear a siren.", "ambulances": [(1500, 2), (3300, 1), (4900, 3)]},
    {"scene": "city-evening", "title": "After the match", "start": 18, "rate": (5.4, 4.7, 4.2), "bus": .12, "people": 1.25, "strollers": 4000,
     "text": "The stadium is empty and the city is full. Good luck.", "ambulances": [(1500, 0), (2700, 3), (3900, 1), (5100, 2)]},
]
LIGHT = {
    "city": {"ambient": [.7, .82, .95], "sky": [[.2, .46, .85], [.86, .92, .96]], "fog": [90, 190],
             "lighting": {"ambient": [.5, .55, .66], "sunlight": [1, .86, .62], "direction": [.75, .6, .4]}},
    "city-noon": {"ambient": [.8, .88, .95], "sky": [[.12, .42, .9], [.8, .92, 1]], "fog": [100, 210],
                  "lighting": {"ambient": [.56, .6, .66], "sunlight": [1, .97, .88], "direction": [.3, .95, .25]}},
    "city-evening": {"ambient": [.5, .45, .6], "sky": [[.1, .1, .3], [.95, .5, .36]], "fog": [70, 190],
                     "lighting": {"ambient": [.3, .29, .46], "sunlight": [.75, .36, .24], "direction": [-.75, .42, .5]}},
}


def arrivals(shift, seed):
    """The cars of each lane as (tick, kind). They come in groups with small gaps."""
    rng = random.Random(seed)
    lanes = []
    for lane in range(4):
        tick, cars = 60 + lane * 70, []
        while tick < LENGTH - 240:
            part = tick / LENGTH * 2
            a, b, c = shift["rate"]
            gap = a + (b - a) * part if part < 1 else b + (c - b) * (part - 1)
            kind = "bus" if rng.random() < shift["bus"] else rng.choice(["car-a", "car-b", "car-c", "car-taxi"])
            cars.append([tick, kind])
            tick += round(gap * 60 * rng.choice([.35, .5, .9, 1.5, 1.75]))
        cars += [[at, "ambulance"] for at, where in shift["ambulances"] if where == lane]
        lanes.append(sorted(cars))
    return lanes


def crossing_flows():
    """Four rounded crosswalk circuits, with room to fan out at each curb."""
    routes = [
        [(-10.3, -7.0), (-7.1, -7.3), (-1.8, -7.6), (3.8, -7.5), (9.0, -7.2),
         (10.5, -7.8), (10.4, -9.1), (8.6, -9.5), (2.4, -9.1), (-3.6, -9.0),
         (-9.3, -9.4), (-10.6, -8.5)],
        [(10.0, 7.2), (6.8, 7.5), (0.9, 7.7), (-4.7, 7.4), (-9.2, 7.1),
         (-10.4, 7.9), (-10.2, 9.3), (-7.9, 9.6), (-2.0, 9.1), (4.1, 9.0),
         (9.4, 9.3), (10.5, 8.5)],
        [(-7.1, 10.2), (-7.4, 6.6), (-7.6, 1.1), (-7.3, -4.5), (-7.0, -9.1),
         (-7.8, -10.5), (-9.1, -10.3), (-9.5, -8.2), (-9.1, -2.3),
         (-9.0, 3.7), (-9.3, 9.3), (-8.4, 10.5)],
        [(7.2, -10.1), (7.5, -6.8), (7.7, -1.2), (7.4, 4.9), (7.1, 9.2),
         (7.9, 10.4), (9.3, 10.2), (9.6, 7.9), (9.1, 2.2), (9.0, -3.9),
         (9.3, -9.4), (8.5, -10.5)],
    ]
    return [{"points": [[x, 0.03, z] for x, z in route], "width": 1.0}
            for route in routes]


def main():
    base = json.loads((SCENES / "city.json").read_text())
    drop = ("car-", "bus-", "ambulance", "stop-", "go-", "walk", "arrow-", "alert-", "signal-", "banner-")
    entities = [e for e in base["entities"] if not e["id"].startswith(drop) or e["id"] == "bus-stop"]
    for entity in entities:
        entity["position"] = [round(value, 3) for value in entity["position"]]

    def add(name, asset, position=(0, 0, 0)):
        entities.append({"id": name, "position": list(position), "movable": True, "components": {"asset": asset}})

    pool = []
    for kind, count in POOL.items():
        for i in range(count):
            add(f"{kind}-{i}", kind)
            pool.append({"id": f"{kind}-{i}", "kind": kind})
    for lane in range(4):
        add(f"stop-{lane}", "city-line-stop")
        add(f"go-{lane}", "city-line-go")
        add(f"arrow-{lane}", "city-arrow-" + ("street" if lane < 2 else "avenue"))
        add(f"alert-{lane}", "city-alert")
    add("walk-on", "city-walk")
    add("alert-people", "city-alert")
    base["entities"] = entities
    base["free_mouse"] = True
    base["script"] = "game/crosswalk-city/scripts/city.rhai"
    base["music"] = {"asset": "music-city", "gain": 0.17}
    base["required"] = ["horn", "siren", "whistle", "coin-sound", "oops", "awaken", "relay"]
    # Pedestrians follow the authored sidewalks and crosswalks, then steer around
    # nearby walkers without adding per-person state to the game script.
    for crowd in base["crowds"].values():
        crowd["avoidance"] = 0.45
    crossers = base["crowds"]["crossers"]
    crossers.update(count=96, speed=[1.15, 2.05], paths=crossing_flows())
    crossers.pop("groups", None)
    # The old diagonal loop sent synchronized packs through the center of the
    # junction, where there is no crosswalk.
    base["crowds"].pop("diagonal", None)
    for number, shift in enumerate(SHIFTS):
        scene = json.loads(json.dumps(base))
        light = LIGHT[shift["scene"]]
        shadows = base["lighting"]["shadows"]
        scene["required"].insert(0, "ui-" + shift["scene"])
        scene.update(id=shift["scene"], ambient=light["ambient"], sky=light["sky"], fog=light["fog"])
        scene["lighting"] = {**light["lighting"], "shadows": shadows}
        if shift["scene"] == "city-evening":
            for entity in scene["entities"]:
                if entity["components"]["asset"].startswith("city-building-"):
                    entity["components"]["asset"] += "-night"
            lamps = [e["position"] for e in entities if e["id"].startswith("lamp-")] + [[13, 0, 11], [22, 0, 22]]
            scene["lighting"]["local_lights"] = [
                {"kind": "point", "position": [x, 4.4, z], "color": [1, .72, .38], "intensity": 3.2, "range": 13} for x, _, z in lamps]
        scene["data"] = {"shift": number, "scenes": [s["scene"] for s in SHIFTS], "title": shift["title"], "text": shift["text"],
                         "start": shift["start"], "length": LENGTH, "people": shift["people"], "strollers": shift["strollers"],
                         "pool": pool, "arrivals": arrivals(shift, 40 + number)}
        (SCENES / (shift["scene"] + ".json")).write_text(json.dumps(scene) + "\n")


if __name__ == "__main__":
    main()
