# Gallery sound catalog

Of the 86 effects below, 60 are cuts of free recordings, listed under
[Recordings](#recordings). Our own scripts make the other 26:
[Monster Match](game/monster-match/source/audio.py), [Parallel
Parking](game/parallel-parking/source/audio.py) and the birds, bees and shore of [Verdant
Reach](game/verdant-walk/source/audio.py). Each link opens the mono 32 kHz PCM16 WAV
used by the player. The level and mesh generators do not rewrite audio. See the
[20 music loops](audio.md) for scores, gain settings and a description of the action
in each game.

## Find a sound

Use the **script ID** in Rhai. If it differs from the file ID, it names a
group of takes in [game.toml](game.toml). Scene IDs below show which
scenes load each file. A base name includes its numbered levels and
`city` includes all three shifts. Lengths are rounded to milliseconds.

| WAV asset | Script ID | ms | What to hear | Scenes |
| --- | --- | ---: | --- | --- |
| [orchard-pick-a](game/pocket-orchard/assets/audio/orchard-pick-a.wav) | `orchard-pick` | 956 | Dry leaves rustling | orchard |
| [orchard-pick-b](game/pocket-orchard/assets/audio/orchard-pick-b.wav) | `orchard-pick` | 848 | Dry leaves rustling | orchard |
| [orchard-pick-c](game/pocket-orchard/assets/audio/orchard-pick-c.wav) | `orchard-pick` | 912 | Dry leaves rustling | orchard |
| [plant-seed](game/pocket-orchard/assets/audio/plant-seed.wav) | `plant-seed` | 818 | Two presses into soil | orchard |
| [sale](game/pocket-orchard/assets/audio/sale.wav) | `sale` | 705 | Coins in a hand | orchard |
| [water-sound](game/shared/assets/audio/water.wav) | `water-plot` | 1200 | Running water, a sustained pour | orchard |
| [water-short](game/pocket-orchard/assets/audio/water-short.wav) | `water-plot` | 848 | Second, lighter pour | orchard |
| [caw](game/shared/assets/audio/caw.wav) | `caw` | 546 | One call of a crow | orchard |
| [falls-loop](game/verdant-walk/assets/audio/falls-loop.wav) | `falls-loop` | 4000 | Waterfall, repeated at the falls | meadow |
| [bees-loop](game/verdant-walk/assets/audio/bees-loop.wav) | `bees-loop` | 2000 | Hive hum, repeated at the hive | meadow |
| [shore-lap](game/verdant-walk/assets/audio/shore-lap.wav) | `shore-lap` | 2400 | Small waves on pebbles at the nearest shore | meadow |
| [bird-wings](game/verdant-walk/assets/audio/bird-wings.wav) | `bird-wings` | 1000 | Wing beats of a bird that takes off | meadow |
| [bird-alarm](game/verdant-walk/assets/audio/bird-alarm.wav) | `bird-alarm` | 650 | Sharp call before a bird leaves | meadow |
| [bird-warbler](game/verdant-walk/assets/audio/bird-warbler.wav) | `bird-warbler` | 1070 | Warbler song | meadow |
| [bird-tit](game/verdant-walk/assets/audio/bird-tit.wav) | `bird-tit` | 1135 | Two-note tit song | meadow |
| [bird-thrush](game/verdant-walk/assets/audio/bird-thrush.wav) | `bird-thrush` | 1005 | Thrush phrase | meadow |
| [menu-back](game/menu/assets/audio/menu-back.wav) | `menu-back` | 443 | Wooden tap | menu |
| [menu-tick](game/menu/assets/audio/menu-tick.wav) | `menu-tick` | 117 | Single dry click | menu |
| [turn](game/shared/assets/audio/turn.wav) | `turn` | 436 | Lock turning over | settings, hall, court, orchard, command |
| [chime](game/sunwake/assets/audio/chime.wav) | `chime` | 1036 | Rising steel drum notes for the artifact | hall, court |
| [awaken](game/sunwake/assets/audio/awaken.wav) | `awaken` | 1387 | Longer steel drum flourish | sunrise, range, orchard, city, aim, grove, isles, depths |
| [coin-sound](game/shared/assets/audio/coin.wav) | `coin-sound` | 274 | Small metal pickup ping | city, jump, quest, leap, kart, grove, isles, depths |
| [light-sound](game/shared/assets/audio/light.wav) | `light-sound` | 1320 | Clear, ringing glass note | all arcade |
| [pop](game/shared/assets/audio/pop.wav) | `pop` | 386 | Light wooden tick | all arcade |
| [clear](game/shared/assets/audio/clear.wav) | `clear` | 945 | Quick steel drum finish | all arcade |
| [oops](game/shared/assets/audio/oops.wav) | `oops` | 627 | Two low wooden knocks | orchard, city, jump, aim, command, drive, quest, leap, kart, grove, isles, depths |
| [hop](game/shared/assets/audio/hop.wav) | `hop` | 588 | Soft cloth push-off | jump, leap, isles |
| [boing](game/shared/assets/audio/boing.wav) | `boing` | 513 | Metal spring | jump, leap, isles |
| [grass-a](game/shared/assets/audio/grass-a.wav) | `grass-step` | 434 | Footfall in loose earth | meadow, isles |
| [grass-b](game/shared/assets/audio/grass-b.wav) | `grass-step` | 398 | Footfall in loose earth | meadow, isles |
| [grass-c](game/shared/assets/audio/grass-c.wav) | `grass-step` | 313 | Footfall in loose earth | meadow, isles |
| [wick-one](game/lantern-isles/assets/audio/wick-one.wav) | `wick-one` | 908 | Flame catching with a lantern bell | isles |
| [wick-two](game/lantern-isles/assets/audio/wick-two.wav) | `wick-two` | 908 | Flame catching with a higher bell | isles |
| [wick-three](game/lantern-isles/assets/audio/wick-three.wav) | `wick-three` | 908 | Flame catching with the highest bell | isles |
| [wood](game/shared/assets/audio/wood.wav) | `wood` | 362 | Hard wooden tap | quest, leap, isles |
| [splat](game/shared/assets/audio/splat.wav) | `splat` | 344 | Wet slap | jump, aim, command, quest, grove, depths |
| [door](game/shared/assets/audio/door.wav) | `door` | 888 | Heavy sliding metal door | aim, quest, grove, depths |
| [boom](game/shared/assets/audio/boom.wav) | `boom` | 1238 | Explosion with a rumbling tail | aim, quest, grove, depths |
| [shot](game/shared/assets/audio/shot.wav) | `shot` | 370 | Quick, dry shot | aim, command, quest, grove |
| [blast](game/shared/assets/audio/blast.wav) | `blast` | 758 | Cannon shot | depths |
| [zap](game/shared/assets/audio/zap.wav) | `zap` | 500 | Heavy energy launch | aim, depths |
| [key-ring](game/shared/assets/audio/key-ring.wav) | `key-ring` | 808 | Keys rattling | quest, grove, depths |
| [bolt-a](game/ember-depths/assets/audio/bolt-a.wav) | `bolt-fire` | 344 | Short laser bolt | depths |
| [bolt-b](game/ember-depths/assets/audio/bolt-b.wav) | `bolt-fire` | 297 | Second, lower bolt | depths |
| [bolt-hit](game/ember-depths/assets/audio/bolt-hit.wav) | `bolt-hit` | 306 | Hit on metal | depths |
| [lift](game/ember-depths/assets/audio/lift.wav) | `lift` | 2052 | Powered door closing | depths |
| [range-miss-a](game/target-run/assets/audio/range-miss-a.wav) | `range-miss` | 160 | Cork only | range |
| [range-hit-a](game/target-run/assets/audio/range-hit-a.wav) | `range-hit` | 267 | Cork and a padded thud | range |
| [range-board-a](game/target-run/assets/audio/range-board-a.wav) | `range-board` | 422 | Cork and a knock on wood | range |
| [range-miss-b](game/target-run/assets/audio/range-miss-b.wav) | `range-miss` | 165 | Second cork | range |
| [range-hit-b](game/target-run/assets/audio/range-hit-b.wav) | `range-hit` | 319 | Cork and a padded thud | range |
| [range-board-b](game/target-run/assets/audio/range-board-b.wav) | `range-board` | 433 | Cork and a knock on wood | range |
| [range-bell](game/target-run/assets/audio/range-bell.wav) | `range-bell` | 465 | Cork and a small bell | range |
| [range-owl](game/target-run/assets/audio/range-owl.wav) | `range-owl` | 960 | Cork, then startled wings | range |
| [splash](game/shared/assets/audio/splash.wav) | `splash` | 583 | Splash and drops | push, drive |
| [crate-slide](game/shared/assets/audio/crate-slide.wav) | `crate-slide` | 511 | Wood sliding to a stop | push |
| [shatter](game/shared/assets/audio/shatter.wav) | `shatter` | 468 | Breaking glass | aim |
| [crumble](game/shared/assets/audio/crumble.wav) | `crumble` | 681 | Stones falling | leap |
| [march](game/shared/assets/audio/march.wav) | `march` | 616 | Two quick steps on stone | command |
| [swing](game/shared/assets/audio/swing.wav) | `swing` | 412 | Single swish | quest, grove |
| [spin](game/shared/assets/audio/spin.wav) | `spin` | 669 | Longer swish | grove |
| [count-in](game/shared/assets/audio/count-in.wav) | `count-in` | 120 | Single switch click | drive, kart |
| [race-start](game/shared/assets/audio/race-start.wav) | `race-start` | 1240 | An engine starts | drive, kart |
| [rev](game/shared/assets/audio/rev.wav) | `rev` | 1796 | Motor rising in pitch | drive, kart |
| [skid](game/shared/assets/audio/skid.wav) | `skid` | 920 | Two short tyre squeals | drive, kart |
| [suspension](game/shared/assets/audio/suspension.wav) | `suspension` | 828 | Heavy landing, then falling stones | kart |
| [lap](game/shared/assets/audio/lap.wav) | `lap` | 1170 | Small bell marks a lap | drive, kart |
| [monster-match-1](game/monster-match/assets/audio/monster-match-1.wav) | `monster-match-1` | 340 | Bubble pop with a mallet note for a match | monsters |
| [monster-match-2](game/monster-match/assets/audio/monster-match-2.wav) | `monster-match-2` | 340 | The same pop higher, for the first cascade | monsters |
| [monster-match-3](game/monster-match/assets/audio/monster-match-3.wav) | `monster-match-3` | 340 | Second cascade | monsters |
| [monster-match-4](game/monster-match/assets/audio/monster-match-4.wav) | `monster-match-4` | 340 | Third cascade | monsters |
| [monster-match-5](game/monster-match/assets/audio/monster-match-5.wav) | `monster-match-5` | 340 | Every later cascade | monsters |
| [monster-swap](game/monster-match/assets/audio/monster-swap.wav) | `monster-swap` | 130 | Quick rising whoosh for a selection or swap | monsters |
| [monster-nope](game/monster-match/assets/audio/monster-nope.wav) | `monster-nope` | 300 | Low wobble when a swap makes no match | monsters |
| [monster-win](game/monster-match/assets/audio/monster-win.wav) | `monster-win` | 1700 | Climbing mallets and a bright chord | monsters |
| [monster-lose](game/monster-match/assets/audio/monster-lose.wav) | `monster-lose` | 1400 | Four falling whistle notes | monsters |
| [parking-crash](game/parallel-parking/assets/audio/parking-crash.wav) | `parking-crash` | 1300 | Metal crunch and falling glass on the first touch | parking |
| [parking-engine-0](game/parallel-parking/assets/audio/parking-engine-0.wav) | `parking-engine-0` | 800 | Engine in full reverse. Two cues always overlap into a steady hum | parking |
| [parking-engine-1](game/parallel-parking/assets/audio/parking-engine-1.wav) | `parking-engine-1` | 800 | The same engine, one step higher | parking |
| [parking-engine-2](game/parallel-parking/assets/audio/parking-engine-2.wav) | `parking-engine-2` | 800 | The same engine, one step higher | parking |
| [parking-engine-3](game/parallel-parking/assets/audio/parking-engine-3.wav) | `parking-engine-3` | 800 | The same engine, one step higher | parking |
| [parking-engine-4](game/parallel-parking/assets/audio/parking-engine-4.wav) | `parking-engine-4` | 800 | The same engine when idle | parking |
| [parking-engine-5](game/parallel-parking/assets/audio/parking-engine-5.wav) | `parking-engine-5` | 800 | The same engine, one step higher | parking |
| [parking-engine-6](game/parallel-parking/assets/audio/parking-engine-6.wav) | `parking-engine-6` | 800 | The same engine, one step higher | parking |
| [parking-engine-7](game/parallel-parking/assets/audio/parking-engine-7.wav) | `parking-engine-7` | 800 | The same engine, one step higher | parking |
| [parking-engine-8](game/parallel-parking/assets/audio/parking-engine-8.wav) | `parking-engine-8` | 800 | The same engine at full throttle | parking |

## Recordings

Every pack is released under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
The pages were read on 2026-12-30. [sounds.py](game/shared/source/sounds.py) holds the
piece of each recording, its fades and its level, and builds the files again from the
downloads. It removes everything below the lowest tone of a sound, starts and ends every
piece in silence and keeps the loudness of the sound that it replaced.

| Pack | Author | Sounds |
| --- | --- | --- |
| [RPG Sound Pack](https://opengameart.org/content/rpg-sound-pack) | artisticdude | `coin` |
| [50 RPG sound effects](https://opengameart.org/content/50-rpg-sound-effects) | Kenney | `hop`, `sale`, `range-hit-a`, `range-hit-b` |
| [51 UI sound effects (buttons, switches and clicks)](https://opengameart.org/content/51-ui-sound-effects-buttons-switches-and-clicks) | Kenney | `menu-tick`, `count-in` |
| [85 Short music jingles](https://opengameart.org/content/85-short-music-jingles) | Kenney | `clear`, `awaken`, `chime` |
| [Sci-Fi Sounds](https://opengameart.org/content/sci-fi-sounds) | Kenney | `boom`, `zap`, `bolt-a`, `bolt-b` |
| [Car engine Start Up 02](https://opengameart.org/content/car-engine-start-up-02) | looneybits | `race-start` |
| [Air whoosh](https://opengameart.org/content/air-whoosh) | pyranostudios | `swing`, `spin` |
| [20 Rustles of dry leaves](https://opengameart.org/content/20-rustles-dry-leaves) | qubodup | `orchard-pick-a`, `orchard-pick-b`, `orchard-pick-c` |
| [Fantozzi's Footsteps (Grass/Sand & Stone)](https://opengameart.org/content/fantozzis-footsteps-grasssand-stone) | qubodup | `grass-a`, `grass-b`, `grass-c`, `march` |
| [NHFEA: Sound](https://opengameart.org/content/nhfea-sound) | Roars Games | `falls-loop` |
| [100 CC0 metal and wood SFX](https://opengameart.org/content/100-cc0-metal-and-wood-sfx) | rubberduck | `oops`, `wood`, `suspension`, `range-board-a`, `range-board-b` |
| [100 CC0 SFX](https://opengameart.org/content/100-cc0-sfx) | rubberduck | `lap`, `boing`, `range-bell` |
| [25 CC0 bang / firework SFX](https://opengameart.org/content/25-cc0-bang-firework-sfx) | rubberduck | `blast`, `shot` |
| [30 CC0 SFX loops](https://opengameart.org/content/30-cc0-sfx-loops) | rubberduck | `water`, `water-short` |
| [40 CC0 water / splash / slime SFX](https://opengameart.org/content/40-cc0-water-splash-slime-sfx) | rubberduck | `splat`, `splash` |
| [75 CC0 breaking / falling / hit sfx](https://opengameart.org/content/75-cc0-breaking-falling-hit-sfx) | rubberduck | `shatter`, `crumble`, `suspension`, `bolt-hit` |
| [80 CC0 RPG SFX](https://opengameart.org/content/80-cc0-rpg-sfx) | rubberduck | `wick-one`, `wick-two`, `wick-three` |
| [SuperTuxKart sound effects](https://opengameart.org/content/supertuxkart-sound-effects) | Scribe | `skid` |
| [old elevator door](https://opengameart.org/content/old-elevator-door) | sinny | `door` |
| [Various Sound Effects](https://opengameart.org/content/various-sound-effects-0) | Spring Spring | `lift`, `range-owl` |
| [4 Metal Dings/Rings](https://opengameart.org/content/4-metal-dingsrings) | StarNinjas | `light`, `wick-one`, `wick-two`, `wick-three` |
| [Fantasy Accessory SFX Library](https://opengameart.org/content/fantasy-accessory-sfx-library) | Vehicle | `menu-back`, `turn`, `pop`, `key-ring`, `range-miss-a`, `range-miss-b`, `range-hit-a`, `range-hit-b`, `range-board-a`, `range-board-b`, `range-bell`, `range-owl` |
| [Fantasy Sound Effects (Tinysized SFX)](https://opengameart.org/content/fantasy-sound-effects-tinysized-sfx) | Vehicle | `crate-slide`, `plant-seed` |
| [Crow caw](https://opengameart.org/content/crow-caw) | zeroisnotnull | `caw` |
| [Some sounds](https://opengameart.org/content/some-sounds-0) | Ziph | `rev` |

## Replace or reuse an effect

1. Check the scene column for other users of the clip. To replace it for
   every consumer, swap the WAV in place or update its path in the existing
   `[assets]` table. Keep the asset ID. For example, `coin-sound` points to
   `coin.wav`. Changing it affects every game that uses the pickup.
2. To use it elsewhere, add the clip IDs to the destination scene's
   `required` list and use the script ID in its `sound` field. Edit the
   level generator too when it owns the scene. When sharing files across
   games, put them under `game/shared/assets/audio/` and update the path once.
3. For a different project, copy the WAVs, manifest entries, cue table if
   present, dependencies and any applicable credits. Update this catalog
   when you change a sound. Keep test paths aligned if moving clips.

## Give one action its own sound

The orchard uses `orchard-pick` for individual and bulk harvests. The
[script](game/pocket-orchard/scripts/orchard.rhai) requests one cue per
action. The [scene generator](game/pocket-orchard/source/level.py)
declares three WAV assets for that cue. Here is the existing entry in
[game.toml](game.toml).

```toml
[audio_cues.orchard-pick]
clips = ["orchard-pick-a", "orchard-pick-b", "orchard-pick-c"]
volume = [0.78, 0.86]
pitch = [0.98, 1.02]
```

To change only the bulk harvest, create a new cue with its own ID and
change the assignment inside the `claim` branch. It can share recordings
with the current cue. Declare any new files in the manifest and the scene.
Replay snapshots report the selected clip as `sound` and its gain and pitch
as `soundPlayback`. See [cue variation](../../docs/architecture.md#audio-cue-variation).

## Change a score

Each [scene score](audio.md#score-and-cue-sheet) is a single WAV. Edit
the existing path under `[assets]` to replace a whole game's music. To
adjust the level in one scene, edit its top-level `music` object, for
example `"music": {"asset": "music-orchard", "gain": 0.2}`. Match the
generator when applicable. The [music player](../../docs/architecture.md#scene-music)
requires the asset automatically and loops the entire file. Trim silence
and blend the tail into the opening before export.

Run these checks from the engine root after an orchard edit. The
[gallery guide](README.md) lists the other replay names.

```sh
target/debug/rgine --project samples/gallery test --scenario growth
target/debug/rgine --project samples/gallery test --scenario fair --target web
target/debug/rgine --project samples/gallery test --scenario tour
target/debug/rgine --project samples/gallery preview --port 8731
```
