# Grove Quest

Clear three maps with timed attacks, level gains and guardian keys.

This is an individual [gallery](../../README.md) sample. Its authored scene, replay and assets live in this folder. Shared HUD and Rust module code live in [shared](../shared/README.md).

Run the original route after building the gallery:

```sh
target/debug/rgine --project samples/gallery test --scenario grove
```

The ground, paths, river, walls, chests and gates come from kits by Kenney, the round
trees from Quaternius and the pines from ITsky. [kits](../shared/source/kits/README.md)
lists them all, and [grove.py](source/grove.py) builds the maps with them. The slimes
and the mushroom come from two monster packs by Quaternius, through
[import_monsters.py](source/import_monsters.py). All are CC0. The cat and the light
effects are made for this game.
