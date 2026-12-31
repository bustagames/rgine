# Gallery art sources

[shapes.py](shapes.py) builds the vertex-coloured meshes of the newer games. Each
game has its own `source/placeholders.py` that calls it.

[export_models.py](export_models.py) turns each named collection of a saved `.blend`
into an RGM model with the engine's converter, for games that are modelled in Blender.
No gallery game uses it at the moment. It needs Blender 5.0.1.

```sh
blender -b GAME/source/GAME.blend --python-exit-code 1 --python samples/gallery/game/shared/source/export_models.py
```

## The Rgine Coin

Every coin in the samples is the Rgine Coin, a gold coin with the R of the engine's logo.
It is one of Rgine's own marks, so free art does not replace it.
[coin.py](coin.py) builds all of its versions from one profile, so change it there.

| File in `shared/assets/` | Use it for |
| --- | --- |
| `models/coin-high.rgm` | Realistic 3D and close views. The R, the rim and the reeded edge are modelled, with 3,836 triangles |
| `models/coin-low.rgm` with `textures/coin-face.png` | Low-poly 3D and many coins at once. The R is in the texture, with 60 triangles |
| `textures/coin-pixel-16.png`, `-32.png`, `-64.png` | Pixel art. Eight square frames in a row turn the coin by half a turn, which looks the same as a whole one. Six ticks for each frame is a good speed |
| `textures/coin-icon.png` | A HUD or a high-resolution 2D game, 256 pixels wide with a clear background |
| `textures/coin-studio.png` | Lights for `coin-high` to reflect |

The models have radius 1, stand upright around the origin and show an R on both sides.
The engine does not scale entities. For another size, add a line to `SAMPLES` in
`coin.py`, which writes the model into the folder of the game.

Both models use mesh section 1. Bind it with `"mesh_materials": {"1": "coin"}`.
`COIN_GRAPHICS` in [shapes.py](shapes.py) is the surface of the low-poly coin. The
detailed coin has its colours in the mesh and needs polished metal and a reflection
probe around it. Without the probe it looks flat:

```json
"graphics": {
  "surfaces": {"coin": {"metallic": 0.9, "roughness": 0.28, "emissive": [0.03, 0.015, 0]}},
  "reflection_probes": [{"position": [0, 1, 0], "radius": 30, "panorama": "coin-studio", "intensity": 1}]
}
```

After a change, run these from the engine checkout:

```sh
python3 samples/gallery/game/shared/source/coin.py
python3 samples/gallery/game/cloudstep/source/cloudstep.py
```
