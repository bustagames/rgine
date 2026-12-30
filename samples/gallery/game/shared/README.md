# Shared gallery files

These files are reused by individual gallery samples: the play HUD, the [Rgine coin](source/README.md#the-rgine-coin), common sound cues and meshes, small asset generators, the [free art packs](ASSETS.md) behind five of the pixel-art games, reusable Rust gameplay helpers, and the legacy checkpoint migration route.

The gallery has one menu and one grid of samples. The optional Pocket tag is a filter, not a separate game collection. Each sample owns its scene, authored route, generated art and music under its own folder.

Older saves keep their `arcade` record so progress and best scores survive the Rust migration. See the [gallery save format](../../README.md#saves).
