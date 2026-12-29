# Parallel Parking

Slip the red car into the gaps of a full street without touching anything. The
yellow signs on the road number four gaps, and the ramp is there for those who
would rather jump over the parked cars. Open it from the gallery menu or with
`?game=parallel-parking`.

| Input | Action |
| --- | --- |
| W, S or up, down | Forward and reverse |
| A, D or left, right | Steer |
| Space | Brake |
| C | Next view: top, high, side, follow, driver |
| R | Restart |

On a touch screen, the left thumb steers and the right one has a pedal each for
forward, reverse and brake.

## How it works

[lot.rs](gameplay/src/lot.rs) moves thirteen cars. Each is one rigid body on four
rays that act as springs and tires. It can roll over, climb the ramp and push the
parked cars. Any touch of the player's body counts as a crash, but the car still
drives. A parked car sleeps until something moves it.
[space.rs](gameplay/src/space.rs) finds where convex solids touch.

The cars lean and their wheels spin with `CommandV1::Rotations`, which turns an
entity in any direction.

## Origin

The game is a port of the owner's own earlier version, which is under the MIT
license. It keeps the street, the cars' places and sizes, the handling and the
five views. Models, ground and effects are new and come from the scripts in
`source/`. The music is [Townie Loop](https://incompetech.com) by Kevin MacLeod,
licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). It was cut
to a loop and its level adjusted. The game shows this credit on the screen, and
[credits.toml](credits.toml) records it.

```sh
python3 samples/gallery/game/parallel-parking/source/models.py
python3 samples/gallery/game/parallel-parking/source/audio.py
python3 samples/gallery/game/parallel-parking/source/scene.py
target/debug/rgine --project samples/gallery test --scenario parking
```

The `parking` replay parks in gap 3 without a scratch, looks through every view,
crashes and restarts. `parking_touch` does it with the buttons of the touch screen.
[drive.rs](gameplay/tests/drive.rs) compares the handling with measurements of the
earlier version, point by point:

```sh
python3 tools/test-gallery-parallel-parking.py
```
