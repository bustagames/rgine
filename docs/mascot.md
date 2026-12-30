# Mascot

<img src="../assets/mascot/cat-walk.png" width="240" alt="A white and gray low-poly cat with a blue collar, walking">

Rgine's mascot is a white and gray cat. She represents the engine in its
documentation, on its site and in its [sample games](../samples/gallery/README.md).
The [logo](../assets/logo.svg) stays the mark of the engine, and the cat does not replace it.
She has no name yet.

## What makes her recognizable

| Part | Color | Description |
| --- | --- | --- |
| Body, chest and paws | `#f6f3ef` | White, with no other markings |
| Head and ears | `#6d6a77` | A gray cap over the ears and eyes, lower on her right cheek |
| Blaze | `#f6f3ef` | A white stripe that widens from the forehead to the muzzle |
| Tail | `#6d6a77` | One gray and very fluffy plume |
| Eyes | `#e8b52e` | Golden, with dark upright pupils |
| Nose and inner ears | `#f0a3a6` | Pink |
| Collar and bell | `#2f7fd6`, `#ffc93c` | Always a blue collar. The bell is optional in small sprites |

Pixel art can shift these colors for contrast, as the 16-pixel sprite in the samples does.
Keep the cap, the blaze, the gray tail and the blue collar in every version.

## Files

- [cat-walk.png](../assets/mascot/cat-walk.png) is the main picture. The README, this page and the home page all use this file. Its background is clear, and it works on light and dark pages.
- [cat.png](../assets/mascot/cat.png) shows her waving, as a second pose.
- [cat-wave.rgm](../assets/mascot/cat-wave.rgm) and [cat-walk.rgm](../assets/mascot/cat-walk.rgm) are the same poses as engine models.

All of them come from the cat of the samples. Rebuild them after her shape changes:

```sh
python3 tools/mascot.py
```

Games made with Rgine do not include her unless they add these files. She has the engine's [MIT license](../LICENSE).
