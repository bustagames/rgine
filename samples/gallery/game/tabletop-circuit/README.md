# Tabletop Circuit

Slot cars on four toy tracks. Each car follows its slot, so the only control is the
throttle. Take a curve too fast and the car slides, leaves the slot and loses two
seconds before it is back.

One to four people share a screen or a keyboard. The computer drives the other cars.

| Input | In the setup screen | In the race |
| --- | --- | --- |
| Space or a letter | Join, and press again to leave | Hold to accelerate |
| A place, by click or tap | Computer, player with a pedal, or empty | |
| The colored pedals | | Hold to accelerate, one finger each |
| Anywhere on the track | | Accelerate, when only one person plays |
| Left, right, 1 to 4 | Choose the track | |
| Up, down | Choose 3, 5, 8, 12 or 15 laps | Up accelerates, when only one person plays |
| Enter | Start | Next track, after the race |
| C, P, R | | Closer view, pause, restart |
| Escape | Gallery | Setup |

W, A, S, D, E, R, C and P have other uses, so they cannot be a player's key.

## Tracks

| Track | Length | What it asks for |
| --- | --- | --- |
| Toy Room | 131 | One hill and two hairpins |
| Garden Bridge | 139 | A figure of eight with a bridge |
| Starlight Loop | 218 | Speed at the foot of the loop, or the car falls |
| Breakfast Bends | 217 | Hairpin after hairpin |

[tracks.py](source/tracks.py) holds each track as the control points of a closed
spline. [build.py](source/build.py) turns them into models, scenes and a table of
points every half unit for the game module. After a change, run:

```sh
python3 samples/gallery/game/tabletop-circuit/source/build.py
```

## How it works

- [car.rs](gameplay/src/car.rs) has the slot car. Sideways force is speed squared
  times the curvature. Above the grip limit the slip meter grows, and a full meter
  throws the car out. In the loop, a car that is too slow falls. The computer looks
  ahead for the next curve and brakes in time. Better drivers brake later.
- [game.rs](gameplay/src/game.rs) has the setup, lights, race, results and camera.
- An entity turns only around the vertical axis. For hills, the loop and crashes
  each car has 54 meshes, one per angle of pitch, shown as animation frames.
- The best lap of each track and the last choices are saved in `tabletop_circuit`.

## Checks

```sh
target/debug/rgine --project samples/gallery test --scenario racers
target/debug/rgine --project samples/gallery test --scenario racers_join
target/debug/rgine --project samples/gallery test --scenario racers_loop
python3 tools/test-gallery-tabletop-circuit.py
```

The last one drives every track for 16 minutes per level of the computer. It checks
that better drivers are faster, that nobody leaves the slot too often and that
holding the button all the time loses.

See [ASSETS.md](ASSETS.md) for the music credits.
