# Sky Steps

Climb three towers over moving, crumbling and bouncing steps.

This is an individual [gallery](../../README.md) sample. Its authored scene, replay and assets live in this folder. Shared HUD and Rust module code live in [shared](../shared/README.md).

Run the original route after building the gallery:

```sh
target/debug/rgine --project samples/gallery test --scenario leap
```

The towers, steps, plants, springs, flags and doors come from kits by Kenney, listed
in [kits](../shared/source/kits/README.md), and [steps.py](source/steps.py) bends and
stacks them. The bee comes from Quaternius's
[Textured Cute Monster Pack](https://opengameart.org/content/textured-cute-monster-pack),
through [import_bee.py](source/import_bee.py). All are CC0. The cat, the clouds and
the stars are made for this game.
