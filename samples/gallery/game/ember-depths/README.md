# Ember Depths

A fast first-person shooter. Open it with **7** in the gallery menu. Find the
blue, gold and red keys. Each opens the door of its colour, and the lift waits
behind the red one. The best time is saved.

Keypads match their door's color. Their displays turn from red to green when
the passage opens.

| Input | Action |
| --- | --- |
| WASD or arrow keys | Run |
| Mouse | Aim. Click the scene once so that it captures the mouse |
| Left button, held | Fire |
| 1, 2, 3 | Pistol, scatter gun, plasma gun |
| P | Pause and free the mouse |
| R | Start over |

On a touch screen, put a finger anywhere on the left half to move with a stick that starts there, and drag on the right half to look around.
Hold **Fire** to shoot and tap **1**, **2** or **3** to change guns.

The pistol is quick and exact. The scatter gun fires eight pellets and is best
at close range. The bolt of the plasma gun bursts and also hurts whoever stands too near,
the player included. Armour takes two thirds of the damage while it lasts.
The enemies are armoured machines. Green gunners fire and circle, red four-legged hounds run in
to bite, and horned violet brutes fire three shots at once.

| Part | How it works |
| --- | --- |
| Level | [level.py](source/level.py) turns one text map into the mesh, the solid walls, the items, the enemies and the wall cells that the script reads |
| Wall fittings and scenery | The level builder adds player collision boxes using the bounds of the baked props |
| Held weapons | The gun and muzzle flash draw over the level using [foreground meshes](../../../../docs/architecture.md#first-person-foreground-meshes). The HUD draws over both |
| Surfaces | [surfaces.py](source/surfaces.py) joins the metal panels and the enemy textures into one atlas. Each area has its own wall, floor and ceiling |
| Light | The ceiling lamps are baked into the vertex colours, with shadows from the map. The scene draws no shadow maps |
| Shots | [lib.rs](gameplay/src/lib.rs) walks a ray through the wall cells and then checks each enemy as a box |
| Enemies | They wake when they see the player, hear a close shot or are hit. A search from the player's cell runs a few cells per tick, and enemies out of sight follow it around corners |
| Bodies | Fifteen [mesh frames](../../../../docs/architecture.md#mesh-frames) for walking, attacking, being hit and falling |

```sh
target/debug/rgine --project samples/gallery test --scenario escape
python3 samples/gallery/game/ember-depths/source/level.py
python3 samples/gallery/game/ember-depths/source/placeholders.py
```

The `escape` replay plays the whole level with all three guns, and `fallen`
loses a fight and starts over. The other commands rebuild the level, the
doors and the effects. The robots, guns, items and doors are free
models, and the metal panels are free pictures.
[ASSETS.md](ASSETS.md) lists their authors and how they were imported.

## Playtest feedback

Reported by the owner; tracked here as each change is verified.

- [x] Turn the gunners' and brutes' arms toward the front of their models.
- [x] Show a short green droplet burst when an enemy dies.
- [x] Make Space jump. The optional grounded camera jump rises once per press,
  lands on the current level's floor, and leaves ammunition unchanged. Touch
  players have a Jump button beside Fire.
- [ ] Explore a second level with platforms and jumping challenges that give
  the jump mechanic a purpose during traversal.
- [ ] End the second level with a memorable boss fight. Proposed boss concept:
  a demonic alien fetus. Encounter mechanics and visual design remain open.
  The owner chose to plan the level and boss separately after the clear fixes.
