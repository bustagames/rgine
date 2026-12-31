# Art from other authors

Foxglove, Cargo Cove, Twin Posts, Pine Circuit and Cloudstep are drawn with free
art packs. Their pages release every pack below under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), which allows
copies, changes and commercial use without credit. The pages were read on
2026-12-29, the day of the downloads. We credit the authors anyway.

`source/packs/` keeps only the files that a sample uses, unchanged except where
the table says so. [packs.py](source/packs.py) cuts pieces out of them, and the
generator in each sample's `source/` folder recolours, resizes and combines the
pieces into one atlas.

| Files in `source/packs/` | Pack | Author | License | Used by |
| --- | --- | --- | --- | --- |
| `kenney/tiny-town.png` | [Tiny Town](https://opengameart.org/content/tiny-town) | Kenney | CC0 1.0 | Foxglove, tower in Cloudstep |
| `kenney/tiny-dungeon.png` | [Tiny Dungeon](https://opengameart.org/content/tiny-dungeon) | Kenney | CC0 1.0 | Foxglove, tower in Cloudstep |
| `kenney/roguelike.png` | [Roguelike/RPG pack](https://opengameart.org/content/roguelikerpg-pack-1700-tiles) | Kenney | CC0 1.0 | Cargo Cove |
| `kenney/platformer/` | [Platformer Art: Pixel Redux](https://opengameart.org/content/platformer-art-pixel-redux), three pieces cut from its sheet with a clear background | Kenney | CC0 1.0 | Heart and flag |
| `kenney/foliagePack_*` | [Foliage Pack](https://opengameart.org/content/foliage-pack-100x) | Kenney | CC0 1.0 | Pine Circuit |
| Other files in `kenney/` | [Racing Pack](https://opengameart.org/content/racing-pack) | Kenney | CC0 1.0 | Pine Circuit |
| `shade/` | [MiniWorld Sprites](https://opengameart.org/content/miniworld-sprites) | Shade | CC0 1.0 | Twin Posts, ships and island in Cargo Cove |
| `ansimuz/` | [Sunny Land](https://opengameart.org/content/sunny-land-2d-pixel-art-pack) | ansimuz | CC0 1.0 | Cloudstep, frog, gem and puff in Foxglove |
| `buch/spooky-castle.png` | [Spooky Castle Tileset](https://opengameart.org/content/spooky-castle-tileset) | Buch | CC0 1.0 | Storm Keep in Cloudstep |
| `buch/cave.png` | [DB32 Cave Tileset](https://opengameart.org/content/db32-cave-tileset) | Buch | CC0 1.0 | Crystal Hollow in Cloudstep |
| `aroachifoundonmypillow/key1.png` | [16x16 RPG Items](https://opengameart.org/content/16x16-rpg-items-db32) | ARoachIFoundOnMyPillow | CC0 1.0 | Keys in Foxglove |

## Made for these samples

The [Rgine Coin](source/README.md#the-rgine-coin) comes from [coin.py](source/coin.py).
The first level of Cloudstep is a design of the owner of Rgine, from an earlier
platform game of theirs. Only its layout came from there, and the pictures come from the
pack above. The generators still draw [Mimi](../../../../docs/mascot.md) the cat, the gulls, the bridges, falling water, water glints and foam,
the race track and its lights, the sword stroke, the night sky and small effects.
The poses of the cat are redrawn from those of the fox in the same pack.

## Adding a pack

Use only CC0 or another licence that clearly allows commercial use, changes and
sharing of the source files. Leave out packs whose name, page or pictures refer to
a real game, product or brand. Record the source here, in `credits.toml` and in `docs/origins.toml`.
