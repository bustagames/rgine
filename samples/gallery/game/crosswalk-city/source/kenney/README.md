# Third-party models

These files come from kits by [Kenney](https://kenney.nl), published under
[Creative Commons Zero 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
That licence allows commercial use and changes, and asks for no credit. Each
folder keeps the kit's own `License.txt`. The archives were downloaded on
2026-12-29 from Kenney's pages on OpenGameArt, which name the same licence.

| Kit | Page | SHA-256 of the archive |
| --- | --- | --- |
| Car Kit 3.1 | [car-kit](https://opengameart.org/content/car-kit) | `fac7dacac5c7874348cf19729af3ef205f3d366493edaf0a827d93f4fdf3d0c4` |
| City Kit Commercial 2.1 | [city-kit-commercial](https://opengameart.org/content/city-kit-commercial) | `f8b09b081c2bb88bcc126e2dec1cb40fd0dad7e7e591b6c26aaefe96fb35276b` |
| City Kit Roads 2.2 | [city-kit-roads](https://opengameart.org/content/city-kit-roads) | `374a4552115cbd11b4ec5c930ee31a533562dc78a09af249a655d03f7ea3b959` |
| City Kit Suburban 2.0 | [city-kit-suburban](https://opengameart.org/content/city-kit-suburban) | `5869c35cf30b1c87bdb2d197b6d325eebadd2ef08ea27f04797e8e08d77a9a39` |
| Mini Characters 2.0 | [mini-characters](https://opengameart.org/content/mini-characters) | `add348e98ab9e23d9973c4740ef2c5cceb229c742106aca2d56b30a8f1241bb7` |

The models and textures here are unchanged. [models.py](../models.py) makes the game's meshes
from them:

- All: fewer corners, and the colours of the texture stored in the corners.
- Cars: longer and narrower bodies, as large as the simulation's cars.
- People: longer legs, smaller heads, narrower bodies and new arm and leg swings.
- Houses: joined into six blocks.
- Lamps and trees: scaled.

The streets, traffic lights, plaza, kiosk walls, bench, bus stop and bus body are
made for this game in the same script. No model shows a real brand, name or logo.
The kit's off-road car is left out, because its shape is close to a real one.
