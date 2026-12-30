# Monster Match

A match-3 puzzle in portrait. Swap two neighbours to line up three or more monsters
of one color, and collect the ones on the sign before the moves run out.

This is an individual [gallery](../../README.md) sample. The scene sets
`orientation` and a [play area](../../../../docs/architecture.md#play-area): phones turn to
portrait, and a page or window wider than 9:16 keeps the game in the middle with a
pattern on both sides.

- Swipe a monster toward its neighbour, or tap one and then the other.
- A swap without a match returns and costs no move.
- The next level starts by itself. After level 10 the game goes back to level 1.
- The arrows beside the level number open the levels that you have reached.

[The scene](scenes/monsters.json) holds the levels. Each has the letters of its monsters
(`r`ed dragon, `g`reen slime, `o`range fur ball, `b`lue water monster, `p`urple
octopus, `y`ellow spiky one), moves, goals and a board. In a board `*` is a random
monster, `.` is a hole and a letter is a fixed monster. The first level also has the steps of
the lesson, and `refill` fixes what falls after each one.

[board.rs](gameplay/src/board.rs) has the rules, [game.rs](gameplay/src/game.rs) the phases and
controls and [draw.rs](gameplay/src/draw.rs) the picture. The unit tests play every level 400 times
with two simulated players. The careful one wins levels 1 to 3 almost always, about 86 of 100
rounds of level 5 and 47 of 100 of level 10. See the numbers after you change a level:

```sh
cd samples/gallery/game/monster-match/gameplay
cargo test --release --target-dir /tmp/monster-match \
  --config "patch.crates-io.rgine-module-api.path='$(git rev-parse --show-toplevel)/crates/module-api'" \
  -- --nocapture
```

Run the replays after building the gallery. The first plays the lesson and level 1. The second
loses and wins level 10 and returns to level 1.

```sh
target/debug/rgine --project samples/gallery test --scenario monsters
target/debug/rgine --project samples/gallery test --scenario monsters_loop
```

[art.mjs](source/art.mjs) draws the textures and the cover. The
music is Glitter Blast by Kevin MacLeod, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/),
and the effects are cuts of [free recordings](../../sounds.md#recordings).
