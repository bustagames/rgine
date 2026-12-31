# Rgine Gallery

One project with nineteen games behind a menu. Use it to
try the engine and check features together, including scene changes, saves and
asset release from one game to the next. Work by other
authors is listed in the [credits](#credits).

Browse the [20 music loops](audio.md) and [88 sound effects](sounds.md)
to listen, replace a WAV or reuse a cue. In the browser, press an arrow
key to hear the menu theme or select a game to start its music.

From the engine checkout, build once and open the URL printed by preview.

```sh
tools/cargo build --locked -p rgine
target/debug/rgine --project samples/gallery modules build --target web
target/debug/rgine --project samples/gallery preview --port 8731
```

The menu shows every cover in one grid. Choose a tag such as **2D**, **3D**,
**Puzzle**, **Racing** or **Pocket** to narrow it; choose the same tag or **All** to show
every game again. Click a cover to play it, or choose with the arrow keys and
press **Enter**. The keys 1 to 7 are shortcuts for the first seven games.
**Escape** or the **Menu** button returns to the menu. If the browser captured
the mouse, the first Escape releases it.

The **Settings** button opens a screen with the list of languages: English,
Brazilian Portuguese, Spanish, German, French, Italian, Russian, Arabic, Japanese
and Simplified Chinese. The first start uses the language of the
browser or system if it is one of these, and English otherwise. A choice stays
after a restart. It changes the texts of the menu, the settings and the credits
screen. The descriptions and the games are in English. The **Credits** button
lists the work by other authors that the games use. The menu and both screens carry
the Rgine logo, the mascot walks on the menu and the credits, and the credits show
the Busta Games logo.

Open **Controls** from the gallery menu or press **F1** in the native desktop
player. The shared layout uses both sticks, the D-pad, and eleven buttons for
movement, look, gameplay, and navigation. **B** returns to the gallery or to the
sample's setup screen. The bumpers and triggers match number keys **1–4**. The
remaining gallery shortcuts and Tabletop Circuit's letter-key pedals keep their
fixed keyboard assignments.

| Key | Game | Scenes | Replays |
| --- | --- | --- | --- |
| 1 | [Sunwake](game/sunwake/README.md), light puzzles, exploration and a saved crossing | `sunwake-title`, `hall`, `court`, `sunrise` | `crossing`, `resume`, `first_save`, `sunwake_join` |
| 2 | [Target Run](game/target-run/README.md), a shooting stall with moving monsters | `range` | `round`, `blocked`, `pause_retry`, `save_restore` |
| 3 | [Lantern Isles](game/lantern-isles/README.md), a 3D platformer with a pixel-perfect map | `isles` | `finish` |
| 4 | [Crosswalk City](game/crosswalk-city/README.md), a crowd simulator with up to 1,200 people and 70 cars | `city` | `traffic` |
| 5 | [Verdant Reach](game/verdant-walk/README.md), the graphics benchmark | `meadow` | `walk` |
| 6 | [Pocket Orchard](game/pocket-orchard/README.md), a small island with trees to tend, offline growth and fake services | `orchard` | `growth`, `fair`, `offline`, `provider`, `clock_rollback`, `save_migration` |
| 7 | [Ember Depths](game/ember-depths/README.md), a fast shooter with three keys, three guns and enemies that fight back | `depths` | `escape`, `fallen` |
| — | [Cloudstep](game/cloudstep/README.md), a 2D platformer | `jump` | `jump` |
| — | [Cargo Cove](game/cargo-cove/README.md), a crate puzzle | `push` | `push` |
| — | [Prism Rush](game/prism-rush/README.md), a first-person shooter | `aim`, `aim-2`, `aim-3` | `aim` |
| — | [Twin Posts](game/twin-posts/README.md), an island strategy game | `command` | `command` |
| — | [Pine Circuit](game/pine-circuit/README.md), an overhead racer | `drive` | `drive` |
| — | [Foxglove](game/foxglove/README.md), a 2D action RPG | `quest` | `quest` |
| — | [Sky Steps](game/sky-steps/README.md), a 3D platformer | `leap`, `leap-2`, `leap-3` | `leap` |
| — | [Mesa Karts](game/mesa-karts/README.md), a 3D racer | `kart` | `kart` |
| — | [Grove Quest](game/grove-quest/README.md), a 3D action RPG | `grove`, `grove-2`, `grove-3` | `grove` |
| — | [Monster Match](game/monster-match/README.md), a portrait match-3 with ten levels and a tutorial | `monsters` | `monsters`, `monsters_loop` |
| — | [Tabletop Circuit](game/tabletop-circuit/README.md), slot cars for one to four players on four tracks | `racers`, `racers-1` to `racers-4` | `racers`, `racers_join`, `racers_loop` |
| — | [Parallel Parking](game/parallel-parking/README.md), a driving puzzle with real suspension and five cameras | `parking` | `parking`, `parking_touch` |

## Links to a game

Add `?game=NAME` or `#game=NAME` to the address to skip the menu, for example
`http://localhost:8731/?game=crosswalk-city`. **Escape** still returns to the menu. The
name is the game's title in lower case with hyphens:

`sunwake`, `target-run`, `lantern-isles`, `crosswalk-city`, `verdant-reach`,
`pocket-orchard`, `ember-depths`, `cloudstep`, `cargo-cove`, `prism-rush`,
`twin-posts`, `pine-circuit`, `foxglove`, `sky-steps`, `mesa-karts`, `grove-quest`,
`monster-match`, `tabletop-circuit`, `parallel-parking`

An unknown name shows the menu. The menu module reads the name as an
[address parameter](../../docs/architecture.md#address-parameters), and the `link`
replay checks it.

## Replays

The `filters` replay checks tag selection, visible covers and navigation. The
`tour` replay moves through the menu and opens several games in turn. It
checks that the menu returns to the same live assets after each visit and that
saved progress survives the other games.

```sh
target/debug/rgine --project samples/gallery test --scenario tour
python3 tools/test-native-stream.py --quick --project samples/gallery
```

## Playtest feedback

Reported by the owner.

- [x] Replace the protagonist of Lantern Isles, Cloudstep, Cargo Cove, Foxglove,
  Sky Steps, Mesa Karts and Grove Quest, whose motif is overused in generated
  games. A white and gray cat with a blue collar takes the role. She keeps the
  body, poses and size of the earlier character, so replays and saves still work.

## Credits

The credits screen is built from the `credits.toml` of each game, so do not edit
`game/menu/ui/credits.html` by hand. A game without third-party files has no
`credits.toml`. Add one `[[credit]]` for each author, source and licence:

```toml
[[credit]]
kind = "Music"
author = "Kevin MacLeod"
source = "incompetech.com"
url = "https://incompetech.com"
license = "CC-BY-4.0"
works = ["First Title", "Second Title"]
changes = "Cut to a loop"
```

| Key | Value |
| --- | --- |
| `kind` | What it is, such as `Music`, `Sounds`, `Textures`, `Models`, `Sky` or `Font` |
| `author` | The name that the author asks for |
| `source`, `url` | The site and its home page. Write both the same way in every game, because credits with the same source and licence share one entry. |
| `license` | `CC0-1.0`, `CC-BY-3.0` or `CC-BY-4.0`. Review any other licence before adding it to [credits.py](credits.py). |
| `works` | The original titles. Use `{title = "Title", url = "https://..."}` for a work with its own page, as on OpenGameArt. |
| `changes` | What we changed, or `None`. Attribution licences need it. |

Then build the screen and commit both files:

```sh
python3 samples/gallery/credits.py
```

If a merge conflicts in `credits.html`, run the command again instead of merging
by hand. `credits.py --check` fails when the screen is out of date, and the quick
acceptance lane runs it. Sources that require credit come first, with every title.
CC0 sources list only their authors. Files used by several games are credited in
`game/shared/credits.toml`.

## Add a language or a text

Texts are in `game.toml`, in one `[localization.locales.TAG.messages]` table per
language. A text missing from a language appears in English, so a new text only
needs an entry in `en`. For a new language, add its tables and a
`data-locale="TAG"` button to `game/menu/ui/settings.html`.

## Folders

Each game has its own folder in `game/` with its code, assets, replays and
notes. Inside it, files are grouped by type.

```text
game.toml          IDs and paths of every game
game/
  menu/            the menu, its covers, the settings, the credits and the tour replay
  shared/          code and assets used by more than one game
  sunwake/
    README.md      controls, notes and commands
    scenes/  gameplay/  ui/  prefabs/  tests/
    assets/        models/, audio/, textures/
    source/        generators and original images
  target-run/  lantern-isles/  crosswalk-city/  verdant-walk/  pocket-orchard/
  ember-depths/  cloudstep/  cargo-cove/  prism-rush/  twin-posts/
  pine-circuit/  foxglove/  sky-steps/  mesa-karts/  grove-quest/
  monster-match/  tabletop-circuit/
.rgine/            builds, exports, captures and caches, ignored
```

This is the [layout for several small games](../../docs/architecture.md#recommended-project-layout).

The meshes in Lantern Isles, Pocket Orchard, Target Run and the new parts
of Sunwake come from each game's `source/placeholders.py` and the shared
[mesh builder](game/shared/source/shapes.py). The city simulator converts
[public-domain kits](game/crosswalk-city/source/kenney/README.md). Most covers are captures of the games.

## Saves

The engine stores one checkpoint per project and delivers it to the entry scene.
The menu receives it as `{"version":1,"games":{...}}` and passes the records on
in `state.saves`. A game changes only its own record: `sunwake`, `target_run`,
`lantern_isles`, `crosswalk_city`, `ember_depths`, `orchard`, `tabletop_circuit` or `arcade`. The menu rejects the whole checkpoint if
any record is newer than its game supports, so an unsupported save is never
overwritten.

## Add a game

1. Put its files in `game/NAME/`, and files it shares with another game in
   `game/shared/`.
2. Register its scenes, assets and replays in `game.toml`. IDs are shared by the
   whole project, so add the game's name if one is taken.
3. Add its first scene, tags and link name to `game/menu/gameplay/src/lib.rs`, a cover and
   its texts to `game/menu/ui/menu.html` and its action to `actions`. Each
   tag button needs a declared action and a visible match in the grid.
4. Handle `Escape` in each Rust game module, return to `menu` and keep `state.saves`.
5. List work by other authors in `game/NAME/credits.toml` and build the
   [credits screen](#credits).
6. Start each replay with the menu action. A replay cannot choose its scene.
   Add a visit to `tour`.
