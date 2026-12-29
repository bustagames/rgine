# Gallery music and effects

The menu and each of the 17 games have their own instrumental loop. In a
browser, press an arrow key to start the menu audio or select a game to
hear its track. Press Escape to return. The [sound catalog](sounds.md)
lists individual effects, takes and instructions for replacing them.

## Score and cue sheet

Follow a music ID to its stereo WAV. Durations are exact edit lengths and
gain is the scene's linear multiplier. Levels of the same game share one
asset so a scene change keeps the playhead moving.

| Game and scenes | Track · duration · gain | Music | Effects at the controls |
| --- | --- | --- | --- |
| [Menu and settings](game/menu/README.md) · `menu`, `settings` | [music-menu](game/menu/assets/audio/music-menu.wav) · 16 s · 0.17 | Sparse piano and soft mallets | Move the selection for a wooden click. Open settings for a ratchet and return for a lower double tap. |
| [Sunwake](game/sunwake/README.md) · `sunwake-title`, `hall`, `court`, `sunrise` | [music-sunwake](game/sunwake/assets/audio/music-sunwake.wav) · 48 s · 0.21 | Slow harp figures and warm sustained chords | Ratchet as a mirror turns, glass when a beam connects, chime on pickup and a plucked flourish at sunrise. |
| [Target Run](game/target-run/README.md) · `range` | [music-range](game/target-run/assets/audio/music-range.wav) · 32 s · 0.14 | Clarinet-led fairground swing | Cork on a miss. A plank, pad, brass bell or wing flutter identifies cover, a hit, a bullseye or an owl. |
| [Lantern Isles](game/lantern-isles/README.md) · `isles` | [music-isles](game/lantern-isles/assets/audio/music-isles.wav) · 40 s · 0.14 | Lilting flute over picked strings | Paw push-off, varied landings, spring twang and shell tap. Each lantern has a higher bell. |
| [Crosswalk City](game/crosswalk-city/README.md) · `city` | [music-city](game/crosswalk-city/assets/audio/music-city.wav) · 40 s · 0.17 | Syncopated bass, rim taps and a horn reply | None. The simulation has no effects. |
| [Verdant Reach](game/verdant-walk/README.md) · `meadow` | [music-meadow](game/verdant-walk/assets/audio/music-meadow.wav) · 64 s · 0.16 | Quiet, widely spaced piano with long decays | Falls, shore, hive and birds play from their places and grow as you approach. Birds call and beat their wings when they fly off. |
| [Pocket Orchard](game/pocket-orchard/README.md) · `orchard` | [music-orchard](game/pocket-orchard/assets/audio/music-orchard.wav) · 48 s · 0.2 | Gentle fingerpicked acoustic folk | Soil scrape, two watering takes, three harvests, crow call, till coins and a fair flourish. |
| [Ember Depths](game/ember-depths/README.md) · `depths` | [music-depths](game/ember-depths/assets/audio/music-depths.wav) · 40 s · 0.18 | Low strings and driving percussion | Bolt variations, scatter blast, air launch and delayed explosion. Keys, gate and lift each have a different sound. |
| [Cloudstep](game/cloudstep/README.md) · `jump` | [music-jump](game/cloudstep/assets/audio/music-jump.wav) · 24 s · 0.17 | Skipping bass and handclaps | Soft jump, metallic bounce, padded stomp and distinct coin, star and checkpoint sounds. |
| [Cargo Cove](game/cargo-cove/README.md) · `push` | [music-push](game/cargo-cove/assets/audio/music-push.wav) · 32 s · 0.17 | Muted plucks with a low reed melody | Crate drag, gap splash, pad chime and double tick to undo. |
| [Prism Rush](game/prism-rush/README.md) · `aim`, `aim-2`, `aim-3` | [music-aim](game/prism-rush/assets/audio/music-aim.wav) · 32 s · 0.17 | Rapid, cascading mallets | Air burst, enemy snap, brittle prism break, stone gate and boss impact. |
| [Twin Posts](game/twin-posts/README.md) · `command` | [music-command](game/twin-posts/assets/audio/music-command.wav) · 32 s · 0.17 | Snare march with short bassoon calls | Marker taps, marching boots, tower shots, post capture and loss. |
| [Pine Circuit](game/pine-circuit/README.md) · `drive` | [music-drive](game/pine-circuit/assets/audio/music-drive.wav) · 32 s · 0.17 | Rolling bass and muted surf guitar | Starter click, engine launch, boost, puddle splash, tire skid and lap bell. |
| [Foxglove](game/foxglove/README.md) · `quest` | [music-quest](game/foxglove/assets/audio/music-quest.wav) · 40 s · 0.17 | Woodland flute and lute | Blade swing, wood knock, slime hit, key ring, gate and boss landing. |
| [Sky Steps](game/sky-steps/README.md) · `leap`, `leap-2`, `leap-3` | [music-leap](game/sky-steps/assets/audio/music-leap.wav) · 24 s · 0.17 | Bright kalimba and airy flute | Paw lift, hard landing, crumbling stone, springboard and checkpoint. |
| [Mesa Karts](game/mesa-karts/README.md) · `kart` | [music-kart](game/mesa-karts/assets/audio/music-kart.wav) · 32 s · 0.17 | Wide guitar chords over floor toms | Shared start and lap cues, rev, suspension impact, coins and skids. |
| [Grove Quest](game/grove-quest/README.md) · `grove`, `grove-2`, `grove-3` | [music-grove](game/grove-quest/assets/audio/music-grove.wav) · 32 s · 0.17 | Quick mandolin strokes and fiddle | Two short swings, a wide third strike, slime hits, guardian impact, keys, gate and shrine chime. |
| [Monster Match](game/monster-match/README.md) · `monsters` | [music-monsters](game/monster-match/assets/audio/music-monsters.wav) · 32 s · 0.12 | Bouncy marimba over plucked bass, then a whistled tune | Swap whoosh, wobble for a swap without a match, and bubble pops that rise with each cascade. |

## Mix and playback

Monster Match uses a [synthesized score](game/monster-match/source/audio.py). The other
recordings are the ones in the [sound credits](SOUND-CREDITS.md). They replaced
the first set, which this page describes, so lengths can differ. We edited
the scores to length, blended the tails into the openings and matched levels.
All music is stereo PCM16 at 32 kHz. The 18 loops total 640 seconds and
78.1 MiB. The longest, Verdant Reach, counts as 15.6 MiB of decoded samples
on native at that rate. Browser decoding can resample to the output device.
See [audio memory](../../docs/architecture.md#memory-rules).

The game plays one music loop and can request one foreground sound per tick.
Target Run combines launcher and impact in a single file, so a hit never
hides the shot. Racing games play short revs on boosts. The engine does not
track RPM in these samples. For recording choices and mix settings see
[cue variation](../../docs/architecture.md#audio-cue-variation).

## Listen after an edit

- Use the [preview](README.md). Change the selection, open settings, play a
  game and return. Listen for a single score with no previous game bleeding
  through. Play across two loop boundaries. Check suspension and resume.
- In Pocket Orchard, pick several times, then water and sell. In Target Run,
  compare a miss, a plank and a bullseye at full speed. In Verdant Reach,
  walk to the falls and then to the hive. Each should grow evenly, without a
  gap or a bump where a loop repeats.
- Check the packaged build too. The [streaming test](../../tools/test-stream.mjs)
  checks that only menu audio loads at startup. The
  [score check](../../tools/acceptance/test_gallery_audio.py) verifies scene
  coverage, distinct tracks, stereo format and the boundary samples.
- The development export loaded 4,595,145 of 145,650,263 distinct content
  bytes at startup. A Chrome playback probe observed one active Web Audio
  loop in each game and after returning to the menu on WebGPU and WebGL2.
  Installed native playback and physical speaker checks are still open.
