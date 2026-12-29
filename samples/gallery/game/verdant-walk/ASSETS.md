# Assets from other authors

The textures, leaves and sky of this sample come from two public libraries.
Both release their files under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), which allows
copies, changes and commercial use without credit. The license pages are
[Poly Haven](https://polyhaven.com/license) and
[ambientCG](https://ambientcg.com). They were read on 2026-12-29, the day of
the downloads. We credit the authors anyway.

The files in `source/texture-sources/` are the 1K downloads. `-color` is the
library's diffuse or colour map and `-normal` its OpenGL normal map. A leaf
sheet is one PNG with the library's opacity map as its alpha.
[build_materials.py](source/build_materials.py) makes the images in
`assets/textures/` from them.

| Source | Author | License | Use here |
| --- | --- | --- | --- |
| [bark_brown_02](https://polyhaven.com/a/bark_brown_02) | Rob Tuytel, Poly Haven | CC0 1.0 | Trunks and branches |
| [forrest_ground_01](https://polyhaven.com/a/forrest_ground_01) | Rob Tuytel, Poly Haven | CC0 1.0 | Ground under the grass |
| [old_planks_02](https://polyhaven.com/a/old_planks_02) | Rob Tuytel, Poly Haven | CC0 1.0 | Deck and railing |
| [ganges_river_pebbles](https://polyhaven.com/a/ganges_river_pebbles) | Amal Kumar, Poly Haven | CC0 1.0 | Lake bed and shore |
| [rocky_trail](https://polyhaven.com/a/rocky_trail) | Amal Kumar, Poly Haven | CC0 1.0 | Trail |
| [marble_cliff_05](https://polyhaven.com/a/marble_cliff_05) | Amal Kumar, Poly Haven | CC0 1.0 | Cliffs and boulders |
| [kloofendal_48d_partly_cloudy_puresky](https://polyhaven.com/a/kloofendal_48d_partly_cloudy_puresky) | Greg Zaal, sky edits by Jarod Guest, Poly Haven | CC0 1.0 | Sky, from the tone-mapped panorama |
| [LeafSet001](https://ambientcg.com/a/LeafSet001), [LeafSet024](https://ambientcg.com/a/LeafSet024) | Lennart Demes, ambientCG | CC0 1.0 | Leaves of the trees and shrubs |
| [Foliage001](https://ambientcg.com/a/Foliage001), [Foliage002](https://ambientcg.com/a/Foliage002), [Foliage003](https://ambientcg.com/a/Foliage003), [Foliage006](https://ambientcg.com/a/Foliage006) | Lennart Demes, ambientCG | CC0 1.0 | Grass and taller weeds |

## Made for this sample

- [generate.py](source/generate.py) builds every mesh, including the trees,
  birds, bees and hive.
- [build_materials.py](source/build_materials.py) draws the flowers.
- [audio.py](source/audio.py) synthesizes the bees, birds, wings and shore. It
  makes the waterfall loop from `source/falls.wav`.

The waterfall and the footsteps are CC0 recordings, listed in the
[sound catalog](../../sounds.md#recordings). The music is Clear Waters by Kevin MacLeod,
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
