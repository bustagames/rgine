# Assets from other authors

The robots, guns, items, doors and wall panels of this sample come from free
model packs. Their pages release them under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), which allows
copies, changes and commercial use without credit. The pages were read on
2026-12-29, the day of the downloads. We credit the authors anyway.

| Pack | Author | License | Use here |
| --- | --- | --- | --- |
| [Animated Mech Pack](https://opengameart.org/content/animated-mech-pack) | Quaternius | CC0 1.0 | Gunners and brutes |
| [Sci-Fi Essentials Kit](https://opengameart.org/content/sci-fi-essentials-kit) | Quaternius | CC0 1.0 | Hounds, ammunition and key cards |
| [Blaster Kit](https://opengameart.org/content/blaster-kit) | Kenney | CC0 1.0 | The three guns, in the hand and on the floor |
| [LowPoly Modular Sci-Fi Environments](https://opengameart.org/content/lowpoly-modular-sci-fi-environments) | Quaternius | CC0 1.0 | Doors and wall panels |

The engine draws these meshes with one colour per triangle. The importers take
that colour from the texture of the pack, reduce the number of triangles and
save each pose of an animation as its own mesh.

- [import_models.py](source/import_models.py) reads the first three packs. The
  downloads are too large for this repository, so it takes their folders.
- [slim_pieces.py](source/slim_pieces.py) wrote the reduced pieces in
  `source/models/` from the fourth.

## Made for this sample

- [level.py](source/level.py) lays out the level, its floors, ceilings, lamps
  and baked light.
- [placeholders.py](source/placeholders.py) draws the health and armour items,
  the lift gate, the shots and the bursts.
