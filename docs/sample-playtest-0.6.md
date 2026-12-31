# 0.6 sample playtest backlog

Gallery playtest follow-up for the [0.6 milestone](checklist.md#06--cameras-in-world-interfaces-and-characters). Close items after checking the change in the playable sample. For replacement assets, follow the [asset origins policy](architecture.md#asset-origins) and record sources and required credits.

## Sunwake

- [ ] Fix the laser reflections. The incoming beam should meet the visible mirror face and the reflected beam should leave from the same point on its surface. Check the contact from an oblique angle and with the mirror rotated.
- [ ] Replace the remaining generated assets with non-generated art.

## Target Run

- [ ] Replace the remaining generated assets with non-generated art.
- [ ] Make the shooting stall stationary. Keep aiming and firing, and remove camera translation from W and S and other movement inputs.

## Lantern Isles

- [ ] Keep the approved coin and cat and replace the rest of the art.

## Crosswalk City

- [ ] Investigate the double silhouette on moving pedestrians. The models are reported to be non-generated. Identify why two shapes appear and verify that each pedestrian has one coherent silhouette while walking and turning.

## Pocket Orchard

- [ ] Replace the generated models.
- [ ] Make harvesting depend on movement. Clicking a plant sends the character to it, and the vegetable is collected only when the character reaches it.
- [ ] Make **Collect All** queue the harvestable plants. The character visits and harvests them one at a time. Clicking any plant or slot cancels the remaining queue and takes over with the clicked action.

## Ember Depths

- [ ] Move keypad readers onto the wall beside their associated doors. Match each reader's housing to its door color and use the display to show the real lock state, red for locked and green for unlocked.
- [ ] Replace decorative keypad readers with a more varied set of props that read as scenery.
- [ ] Lower the third weapon's explosion sound and check its level against the other weapon effects during play.
- [x] Keep the player out of wall fittings and draw the held weapon over the world, beneath the HUD. The packaged pipe collision and escape checks passed on WebGPU and WebGL2. A Metal pixel test verified that a nearer wall does not mask the foreground mesh.

Implemented door keypads, vents, utility pipes, cargo racks, and a dedicated
plasma explosion cue at 32% gain. On macOS, the escape and defeat replays
passed. The packaged escape replay checked door reader frames and 12 plasma
bursts on each of Chrome's WebGPU and WebGL2 backends. The burst peaks at
−11.7 dBFS before mixing. Visual and listening checks remain open.

## Cloudstep

- [ ] Choose a new name that fits the current game and check it for existing games and trademarks before adopting it.
- [ ] Use the first level as the reference for revising the second level. Make traversable platforms visible and rework the awkward jumps and layout.
- [ ] Make the frogs alternate between a crouch and a jump with a readable pause and consistent timing.
- [ ] Smooth the camera follow through running, jumping, and landing.
- [ ] Add a drop-through move. Pressing Down + Jump while standing on a one-way platform should drop the character through it.
- [ ] Decide whether double jump and wall jump fit the revised levels. Both came up during the playtest, and their inclusion is open.

## Cargo Cove

- [ ] Refresh the environment art to make the scenario more visually interesting.

## Foxglove

- [ ] Try a different art pack and review how its assets look together in play.
- [ ] Fix the cat's facing so it looks forward in the direction it moves.
- [ ] Choose a new name that fits the cat protagonist and check it for existing games and trademarks before adopting it.

## Mesa Karts

- [ ] Replace the remaining generated assets with non-generated art.
- [ ] Improve the car sounds and check them while accelerating, driving at speed, and slowing down.
- [ ] Fix the AI karts' sideways drift at the start. Check that they pull away in the direction they face.

## Grove Quest

- [ ] Replace the loud explosion on enemy defeat with a quieter, non-explosive defeat cue. Listen to multiple defeats in quick succession.

## Monster Match

- [ ] Look for a cohesive non-generated asset set that fits the monster-matching theme. Record any gaps if a suitable set covers only part of the game.

## Tabletop Circuit

- [ ] Improve the car sounds and check them while accelerating, driving at speed, and slowing down.
- [ ] Fix the z-fighting on the carpet beneath the bear. Verify that the surface stays stable as the camera moves.
- [ ] Replace the generated assets. For the track, consider adapting a suitably licensed model that fits the layout and gameplay.

## Parallel Parking

- [ ] Audit the assets flagged as possibly generated and replace any confirmed generated assets.
- [ ] Replace the music and reduce the engine noise. Listen to the mix with a car idling and accelerating.
- [ ] Add a counter for filled parking slots. Win by filling every slot in the challenge.
- [ ] After a successful park, keep the parked car in its slot and bring in another car for the player to drive until the final slot is filled.
- [ ] Make the street fill the view with more interesting roadside scenery, a bend in the road, or both.
- [ ] Keep the ramp for comedy. Verify that the cars are driven by the physics simulation and that the ramp launch and landing use that simulation.
