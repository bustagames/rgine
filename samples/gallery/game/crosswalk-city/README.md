# Crosswalk City

A crowd simulator. Open it with **4** in the gallery menu, choose how many people
and cars share the city, and watch. There is no score and nothing to win.

| Input | Action |
| --- | --- |
| 1, 2 or the buttons | Fewer or more people: 100, 200, 400, 600, 900 or 1,200 |
| 3, 4 or the buttons | Fewer or more cars: 10, 20, 30, 45, 60 or 70 |
| A, D or drag | Turn the view |
| W, S or drag | Zoom |
| P | Pause |

## How it works

Nobody directs the crowd. Each person, driver and traffic light follows its own
rules and knows only what is around it. Lanes of people, queues at the curb and
waves of cars appear on their own.

| Part | What it does by itself |
| --- | --- |
| [signals.rs](gameplay/src/signals.rs) | Each of nine junctions runs its own lights: one street, the other street, then people on all sides. The next side starts only when the junction is empty. |
| [people.rs](gameplay/src/people.rs) | Each person chooses a way at every corner, waits for the light, avoids long queues and turns around before a full corner. |
| [avoidance.rs](gameplay/src/avoidance.rs) | Looks for the free direction closest to the goal, ten times per second for each person. It knows nothing about the city, so another method can replace it. |
| [cars.rs](gameplay/src/cars.rs) | Each driver watches the car ahead, the light, the people on the crosswalk and the room behind the junction, and prefers the emptier road. |
| [city.rs](gameplay/src/city.rs) | The map: sidewalks, crosswalks, trees, benches and posts. |

Steering makes people walk around each other. A second rule guarantees it: every
step is checked against everybody nearby, and a step that would touch somebody is
not taken. People step on the road only while their light is green, and cars wait
until the last one has left it.

The scene draws the people as one [crowd](../../../../docs/architecture.md#crowds)
whose figures the module places. The whole city is saved in the module's state, so
a replay repeats it exactly.

The pavements have room for 1,200 people. With 1,500, corners sometimes blocked
for more than a minute.

## Tests

```sh
target/debug/rgine --project samples/gallery test --scenario traffic
python3 tools/test-gallery-crosswalk-city.py --minutes 10 --seeds 1 2 3
target/debug/rgine --project samples/gallery profile --scenario traffic --warmup 1300 --frames 300 --render
python3 samples/gallery/game/crosswalk-city/source/models.py
python3 samples/gallery/game/crosswalk-city/source/level.py
```

`traffic` changes both numbers, pauses and leaves.
[long_run.rs](gameplay/tests/long_run.rs) runs the fewest and the most people and
cars, and measures them from outside. It fails if two people overlap, a car
touches a person or a car, somebody stands for a minute, or a wait at a light
takes two minutes.

[models.py](source/models.py) builds the meshes from low poly kits by Kenney, which
are in the public domain (CC0). [Sources and changes](source/kenney/README.md) lists
every kit.
[level.py](source/level.py) writes the scene and holds the numbers to choose from.
