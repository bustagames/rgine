# Verdant Reach

**This scene is the engine's graphics benchmark.** It should come to use every
graphics feature of the engine, at the highest quality a device can show.
[M3.1](../../../../docs/checklist.md) sets its targets, and each
new graphics feature is finished only after it is used and measured here.

Choose **Verdant Reach** in the menu. Follow the trail along the west bank and turn right onto the timber deck, which leads to the falls. Click to capture the mouse and use WASD to walk. Escape releases the pointer, and a second Escape returns to the menu. On a touch screen, put a finger anywhere on the left half to move with a stick that starts there, and drag on the right half to look around.

There is nothing to press. The falls, the shore, the hive and the birds sound from where they are and grow louder as you come closer. Birds sit on the ground and the railing, and fly to another perch when you come within 3.4 m. The hive hangs from the branch to the left of the starting point. Its bees spread out when you approach.

The scene uses the full browser drawing buffer. Retro scaling is an explicit project choice through `[pixel]` in `game.toml`, which the gallery leaves out.

## Run locally

From the engine checkout, start the preview and open the URL printed by the CLI.

```sh
tools/cargo build --locked -p rgine
tools/build-web
target/debug/rgine --project samples/gallery preview --port 8733
```

## Rebuild the art

The textures, leaves and sky come from CC0 libraries. [ASSETS.md](ASSETS.md) lists the origin, author and license of each. The generators need numpy, scipy and Pillow. Run them from this directory in this order.

```sh
python3 source/build_materials.py
python3 source/scene.py
python3 source/generate.py
python3 source/scene.py
python3 source/pilot.py
```

`build_materials.py` writes the surface maps, the sky and a 2048 × 1024 atlas for leaves, grass and flowers. `generate.py` builds the meshes and reads the positions of the trees from the scene. `scene.py` places the forest on the ground that `generate.py` defines, so it runs again after a change to the terrain. The sounds come from [sounds.py](../shared/source/sounds.py).

## Rendering scope

The ground, bed, trail, rocks, bark and planks are sections of RGM3 meshes with colour and normal maps. Three tree shapes share their meshes among nine near trees and the forest behind them. Each has a wood mesh and a separate foliage mesh of 2,100 leaf sprays that move in the wind. Trees more than 18 m from the camera keep 700 of those sprays, enlarged in place, so the crown holds its outline when wood and leaves change together. All of them cast shadows on the 2048 × 2048 sun depth map near the pond.

The lake is a [material of this sample](shaders/lake.wgsl). It reads the image behind the surface at a position shifted by the waves, so stones on the bed appear to move. Water absorbs red light first, so the bed turns green and then disappears with depth, which `generate.py` stores in the vertex colours. Moving light patterns fall on the shallow bed. The shader adds the scene's planar reflection by viewing angle. Change `[materials.lake.params]` in the gallery's [game.toml](../../game.toml) to compare clearer or murkier water. The [falls](shaders/falls.wgsl) and their [mist](shaders/mist.wgsl) are also materials of the sample.

The refraction works on the finished image, so it cannot show what the camera does not see. The water has no fluid simulation. The birds follow curves between fixed perches.

## Walking

The path turns right at the west end of the bridge. Walk between the rails
to reach the east bank. The lake, tree trunks, cliff and larger rocks block
movement. You can still walk over small stones.

The scene generator samples the terrain mesh every 25 cm and leaves holes in
`walk_grid` where the player cannot go. The camera follows the ground and
steps up onto the boards. The deck has one continuous surface 8 cm above
zero, with separate solid boxes along both rails. The grid approximates curved
edges. There is no swimming, jumping or route underneath the bridge.

Run `target/debug/rgine --project samples/gallery test --scenario walk` for the 396-tick route.
Use `--scenario shoreline` to try walking into the lake, push against each
rail and step off the far end. Run `python3 tools/test-gallery-meadow.py --desktop --web`
from the engine checkout for both replays, the wildlife tests, a native render
and the two Chrome backends. The [measurement report](report.md) records earlier graphics profiles and the walking checks.

## Production pilot

[Meadow pilot](scenes/meadow-pilot.json) is the 0.4 graphics reference and
scaling workload. It adds 256 instanced two-section RGM3 markers, two opaque
occluders and a static paved receiver to the valley. The detailed markers
have 106 triangles each and the coarse markers have 18. The scene streams
the two families by projected screen size at the main camera. It includes
base color, normal, metallic-roughness, occlusion, emission and a reference
linear lightmap, plus diffuse and reflection probes, a shadowed point light,
a shadowed spot light, an area emitter and HDR post-processing. The
[source generator](source/pilot.py) writes the authored assets with the
Python standard library.

The pilot includes drifting pollen with size, color, fade, and spin. Its
fixed-tick emitter uses GPU expansion where available. A moving signal uses
the local lights through a game-owned shader. The Rust module drives its pose
and pulse parameter, and the shader has separate standard and portable variants.

Use the gallery's native module runner for direct capture and profiling.
The profile reuses the `walk` scenario's input sequence from the pilot scene.

Build that runner with `--release` before a profile. The `build` field of the
profile must say `release`.

```sh
rgine --project samples/gallery modules build --release
rgine --project samples/gallery capture --scene meadow-pilot --tier advanced --output samples/gallery/.rgine/captures/pilot-advanced.png
rgine --project samples/gallery capture --scene meadow-pilot --ticks 120 --tier standard --output samples/gallery/.rgine/captures/pilot-effects-standard.png
rgine --project samples/gallery capture --scene meadow-pilot --ticks 120 --tier portable --output samples/gallery/.rgine/captures/pilot-effects-portable.png
rgine --project samples/gallery profile --scene meadow-pilot --scenario walk --render --tier advanced --warmup 120 --frames 600
rgine --project samples/gallery bake-lightmap --scene meadow-pilot --entity pilot-paving --size 128
```

The initial desktop target is a 1280 × 720 release profile with 120 warmup
ticks and 600 measured frames. Use provisional p95 limits of 4 ms for CPU
update, 6 ms for CPU render submission, and 16.7 ms for GPU passes.
Start with a provisional resident payload limit of 64 MiB CPU and 64 MiB
GPU, and a separate 64 MiB render target limit. Capture the portable and
standard tiers at the same dimensions. On an Apple M3 Max every limit was met
except GPU assets, at 65.9 MiB. That run used the earlier art. The first version with photographed materials took 63.8 MiB.
The revised trail still needs a full performance profile. See
[the measurement report](report.md#production-pilot). Other computers and phones have not been measured.

## Playtest feedback

Reported by the owner; tracked here as each change is verified.

- [x] Extend the bridge across the pool to both banks and move shoreline rocks
  away from its railing. The owner identified this as the disconnected object.
- [x] Soften the water's close-range sheen and remove the bright surface lace.
- [x] Join the waterfall ribbons into a continuous sheet with ripples.
- [x] Add a second, slower cloud layer to the ray-based sky dome and strengthen
  the atmosphere behind the distant geometry.
- [x] Replace the toy-like trees, rocks and ground with photographed CC0 materials.
- [x] Show the lake bed through the water, bent by the waves and coloured by depth.
- [x] Hear the falls without a button, in 3D and louder nearby.
- [x] See and hear birds that fly away from the player.
- [x] Hang a hive in a tree, with bees to hear and see up close.
- [x] Follow the terrain and step up onto the bridge. Stop at the shore,
  collide with both handrails and walk off the far end.
