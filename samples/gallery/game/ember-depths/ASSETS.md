# Assets from other authors

The robots, guns, items, doors, columns and metal panels of this sample
come from free packs. Their pages release them under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), which allows
copies, changes and commercial use without credit. The pages were read on
2026-12-29 and 2026-12-30, the days of the downloads. We credit the authors anyway.

| Pack | Author | Use here |
| --- | --- | --- |
| [40 free metal textures from mtc-sets](https://opengameart.org/content/40-free-metal-textures-from-mtc-sets) | rubberduck | Walls, floors, ceilings and pipe ducts of every area |
| [Animated Mech Pack](https://opengameart.org/content/animated-mech-pack) | Quaternius | Gunners and brutes, with their textures |
| [Sci-Fi Essentials Kit](https://opengameart.org/content/sci-fi-essentials-kit) | Quaternius | Hounds with their texture, supplies and key cards |
| [Modular Sci-Fi MegaKit](https://opengameart.org/content/modular-sci-fi-megakit) | Quaternius | Doors |
| [LowPoly Modular Sci-Fi Environments](https://opengameart.org/content/lowpoly-modular-sci-fi-environments) | Quaternius | Columns and screens |
| [Fat Demon](https://opengameart.org/content/fat-demon) | Lucian Pavel | The horns of the brutes |
| [Blaster Kit](https://opengameart.org/content/blaster-kit) | Kenney | The three guns, in the hand and on the floor |

- [surfaces.py](source/surfaces.py) puts the metal panels and the textures of the
  enemies into one atlas. It paints the armour of each enemy in new colours: violet
  for the brute, green for the gunner and red for the hound. The seams, dirt and rust
  of the textures stay.
- [import_models.py](source/import_models.py) reduces the number of triangles of the
  robots, guns and items and saves each pose as its own mesh. The robots keep their
  texture coordinates. The rest gets one colour per triangle.
- [import_doors.py](source/import_doors.py) joins a frame and two leaves into the door
  and takes a picture of its front, where surfaces.py paints the stripes for each key.
- [slim_pieces.py](source/slim_pieces.py) writes the reduced columns and screens in
  `source/models/`.

The downloads are too large for this repository, so the scripts take the
folders that hold them.

## Made for this sample

- [level.py](source/level.py) lays out the level, its lamps and its baked light.
  It also builds the door keypads, vents, pipe runs and cargo racks.
- [placeholders.py](source/placeholders.py) lays that picture over the doors and
  draws the lift gate, the shots and the bursts.
