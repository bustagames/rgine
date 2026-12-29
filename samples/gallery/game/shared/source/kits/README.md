# Model kits

Most of these models come from kits by [Kenney](https://kenney.nl), published under
[Creative Commons Zero 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
That licence allows commercial use and changes, and asks for no credit. Each
folder keeps the kit's own `License.txt` and only the models that a sample uses,
unchanged. The archives were downloaded from Kenney's pages on OpenGameArt, which
name the same licence.

| Kit | Page | Downloaded | SHA-256 of the archive |
| --- | --- | --- | --- |
| Castle Kit 2.0 | [castle-kit](https://opengameart.org/content/castle-kit) | 2026-12-30 | `921f3f73927bb23106cae34bc21d5ab4b033a9fc120475e96f714a406e3169df` |
| Nature Kit 2.1 | [nature-kit](https://opengameart.org/content/nature-kit) | 2026-12-30 | `fa7974a0d342bfe63c38664ba9f8ec1a4aab8ea25f099bdc56870e33588c4d9d` |
| Platformer Kit 4.1 | [platformer-kit](https://opengameart.org/content/platformer-kit-0) | 2026-12-30 | `899605d237367688c6b42e41fff2206c0fb8d626163158294556353f7baa7c1b` |
| Survival Kit 2.0 | [survival-kit](https://opengameart.org/content/survival-kit) | 2026-12-30 | `c3586341b5932c87eb43d75d915434f47daed168b17ed36a03e8ca9977c7443e` |

Two folders come from other authors, whose pages on OpenGameArt also say CC0 1.0:

- `nature-pack-3` has two trees of the
  [LowPoly Nature Pack](https://opengameart.org/content/lowpoly-nature-pack) by Quaternius.
  The shapes are unchanged. The original materials are plain gray, so ours name a green and a brown.
  Archive: `7bf32888a521e93c94d82fc2cebda482de52c014cde9d406dc62da1575f9070d`.
- `tree-pack` has two pines of the
  [Low Poly Tree Pack](https://opengameart.org/content/low-poly-tree-pack) by ITsky, exported from
  its Blender file. Download: `93089343873dd7f1732a5552be87df2fd39f7fe87dcb5258f0a6ca5a75e0b158`.

[ground.py](../ground.py) lays the path and river tiles of the Nature Kit. [kit.py](../kit.py) recolours and scales the models and joins them into the
meshes of the samples, with the colours of the texture stored in the corners.
