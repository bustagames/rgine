# Cloudstep

Three levels with moving and crumbling platforms, springs, checkpoints and hidden stars.
The hero is the gray and white cat of the gallery, drawn to match the Sunny Land pack.

Meadow Rise, the first level, comes from an earlier platform game by the owner of
Rgine, with its layout, slopes, enemies, scenery and secrets. The cherries are
coins here, the crystals are stars, and a tower ends the level. Two of its five
stars hide behind false walls.

## Controls

The movement also comes from that game. The cat reaches her full speed at once and
stops at once, on the ground and in the air.

| Control | Effect |
| --- | --- |
| Left, right | Run at 128 pixels a second |
| Space, up or W | Jump 86 pixels high. A held button jumps again on landing. |
| Jump after a step off an edge | Still works in the air, until it is used |
| Land on an enemy | Defeat it and bounce as high as a jump |

The numbers are at the top of [cloudstep.rs](gameplay/src/cloudstep.rs).

## Files

| File | Content |
| --- | --- |
| [cloudstep.py](source/cloudstep.py) | Builds the atlas and the scene. It holds the maps of the second and third level. |
| [meadow.json](source/meadow.json) | The first level, as runs of tiles from the Sunny Land tileset: column, tile, count |
| [hero.py](source/hero.py) | The pixels of the cat, in the poses of the fox of the pack |

This is an individual [gallery](../../README.md) sample. Its authored scene, replay and assets live in this folder. Shared HUD and Rust module code live in [shared](../shared/README.md). Its pictures come from free art packs, listed in [ASSETS.md](../shared/ASSETS.md).

Run the original route after building the gallery:

```sh
target/debug/rgine --project samples/gallery test --scenario jump
```
