# Lantern Isles

A 3D platformer on floating islands. Open it with **3** in the gallery menu.
Move with WASD or the arrow keys and jump with Space. On a touch
screen, a stick starts wherever a finger lands on the left half, and **Jump** is on
the right. Light the three lanterns
to open the lighthouse, then walk to its door. Coins, a time and a best time
give a reason to play again. A lantern is also the place where the fox returns
after a fall. Jump on a beetle to flip it away.

| Part | How it works |
| --- | --- |
| Ground | [isles.rhai](scripts/isles.rhai) checks the flat tops listed in the scene's `data.ground`. The same numbers place the island meshes |
| Jump | A press counts shortly before landing and shortly after leaving an edge. A shadow marks the landing spot |
| Fox | Twenty [mesh frames](../../../../docs/architecture.md#mesh-frames) for standing, running, jumping, falling, landing and cheering |
| Map | A second camera looks down on the same scene. Its [view style](../../../../docs/architecture.md#view-styles) is pixel-perfect at 64 by 64, beside the realistic main view |

```sh
target/debug/rgine --project samples/gallery test --scenario finish
python3 samples/gallery/game/lantern-isles/source/placeholders.py
```

The replay plays the whole level: three lanterns, the moving platform, the
spring and the lighthouse. The second command rebuilds the meshes.

## Playtest feedback

Reported by the owner; tracked here as each change is verified.

- [x] Show a short gold fragment burst when collecting a coin.
- [x] Show a short green fragment burst when stomping a beetle.
- [ ] Review the fox protagonist as part of the
  [gallery-wide character feedback](../../README.md#playtest-feedback), which
  covers seven games. The owner chose to keep the fox for this pass.
