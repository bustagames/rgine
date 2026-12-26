# Two Views

One place drawn in both [view styles](../../docs/architecture.md#view-styles)
at the same time. Move with WASD or the arrow keys and switch with **Space**.

| Scene | Cameras, back to front |
| --- | --- |
| [`two-views`](scenes/garden.json) | A realistic main camera at full resolution, then a 64 × 64 pixel-perfect map in the corner |
| [`two-views-pixel`](scenes/board.json) | A realistic backdrop at full resolution, then pixel sprites on a 256 × 224 grid |

Both scenes share a [Rust gameplay module](gameplay/src/lib.rs). It moves the
main camera and backdrop camera while the map keeps the pose from its scene
file. The meshes are engine-owned fixture assets.

```sh
target/debug/rgine --project fixtures/views test --scenario two_views
```
