# Native game modules, interface version 1

**Current implementation.** Rust modules own executable gameplay. The
[migration plan](rust-gameplay.md) tracks the remaining fixture ports and gates.

The engine compiles a game's crates into its test runner, browser player and
native players. A scene names one of these modules as its `gameplay` owner.
Modules live in the game repository; Rust edits need a rebuild and restart.

The project owner [accepted the decisions](interview.md#native-game-module-decisions)
behind this contract on 2026-12-24.
[What has run](verification.md#native-game-modules) lists the evidence and the
targets that nobody has tested yet.

## Add a module

1. Create a crate in the game, for example `game/modules/counter`, that depends
   only on the version of the interface:

   ```toml
   [package]
   name = "counter"
   version = "0.1.0"
   edition = "2024"
   publish = false

   [dependencies]
   rgine-module-api = "1"
   ```

2. Implement the rules in `src/lib.rs`:

   ```rust
   use rgine_module_api::{
       CommandV1, GameModuleV1, ModuleErrorV1, StateV1, TickInputV1,
       TickOutputV1, export_module, json,
   };

   #[derive(Default)]
   struct Counter;

   impl GameModuleV1 for Counter {
       fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
           let count = state.whole("count").unwrap_or(0) + u64::from(input.action("increment"));
           let next = json!({"count": count});
           let mut output = TickOutputV1::state(next.clone());
           output.request(CommandV1::SceneState(next))?;
           if input.action("save") {
               output.request_checkpoint()?;
           }
           Ok(output)
       }
   }

   export_module!("counter", state_version = 1, Counter);
   ```

3. Declare it in `game.toml`:

   ```toml
   [[modules]]
   id = "counter"
   crate = "game/modules/counter"
   interface = "v1"
   state_version = 1
   scenes = ["room"]
   capabilities = ["checkpoint"]
   ```

4. Set `"gameplay": "counter"` in the scene JSON. Its module must list that
   scene in `scenes`. Run `rgine modules build`, then `rgine test --scenario NAME`.
5. Before an export or `rgine preview`, run
   `rgine modules build --target web`, or name another target.

`SceneState` projects the owner's value to HUD bindings and inspection on the
same committed tick. `Transition` enters another declared scene. `input.data`
contains scene data on `Enter` and `Reload`; a game can retain values it needs
on later steps in its module state.
`Animation` selects a skeleton clip with `ClipPlayV1`, and `Highlight` names
entities for the scene outline. Both require the `presentation` capability.
Invalid clip or entity IDs reject the whole tick under the scene's validation.

## Declaration and build

By default each game keeps its runner's Cargo cache under
`.rgine/modules/target`. Set `RGINE_MODULE_TARGET_DIR` to an ignored local
directory to reuse compiled dependencies across game runners. The engine
copies the finished runner into the game's own workspace and verifies its
receipt against the project before use. Target players use their own build
directories.

- `id` is the stable name in saves and replays. `scenes` lists where the
  module runs. Modules run in the order of `game.toml`. A scene can set another
  order with `"module_order": ["b", "a"]`, which names each of its modules once.
  Nothing scans the file system for modules, and an undeclared crate never enters
  a player.
- `rgine modules build` writes a small Cargo workspace to `.rgine/modules/` and
  compiles the declared crates with the engine checkout that the project uses.
  Without `--target`, it makes the program that `validate`, `test`, `capture`,
  `profile`, `soak` and `mcp` hand over to. With `--target`, it makes the player
  of that target with the engine's own build script. The engine checkout stays
  unchanged. The folder can take several gigabytes and is safe to remove.
- Modules are linked statically. Version 1 has no dynamic libraries, downloaded
  code or plugin discovery.
- Each program carries the hash of its modules, of the game crates that they use
  and of the lock file, and the test runner also carries the engine revision. A
  command stops when any of them changed after the build and names the build
  command. A module is never skipped.
- `rgine.modules.lock` pins every crate in the game's programs. Commit it.
  Crates that the engine uses always have the engine's versions, so the file
  also changes after an engine update.
- A crate can depend on other crates in the game by `path`, and on published
  crates. Paths outside the game and symbolic links are rejected. Every
  published crate passes the [license check](architecture.md#dependency-licenses)
  and appears in the notices of the package.
- A release export needs the exact engine pin, and `game.toml`,
  `rgine.modules.lock` and all module sources in a clean Git commit of the game.
  The export report and the symbol archive keep the source hashes and that
  commit. The package lists only ID, interface and state version.
- A [console port](architecture.md#closed-platforms) can link the same crates
  through its private toolchain. No console toolchain has built the engine yet.

Cargo builds outside `.rgine/modules` do not know the pinned interface crate. For
`cargo test` or an editor, add this to `.cargo/config.toml`, and keep the file
out of Git because the path differs between computers:

```toml
[patch.crates-io]
rgine-module-api = { path = "/path/to/rgine/crates/module-api" }
```

## Interface and tick

```rust
trait GameModuleV1 {
    fn update(&self, input: TickInputV1, state: StateV1)
        -> Result<TickOutputV1, ModuleErrorV1>;
    fn migrate(&self, from_version: u32, saved: StateV1)
        -> Result<StateV1, ModuleErrorV1>;
}
```

`TickInputV1` has the tick, phase (`Enter`, `Reload` or `Step`), scene and logical
viewport size, scene data on enter or reload, controls, entity IDs, the main
camera origin, direction, target and target properties. It also receives the
controlled calendar, pointer events with their ray into the world, lifecycle events and service results. A
module with `module-states` reads the previous committed states of other modules.
On a step that receives a save, `saved_checkpoint` holds its scene-owned data
and `saved` is true. In a browser, `parameters` holds the declared
[address parameters](architecture.md#address-parameters) on one step. Its random stream depends only on the session seed,
module, phase and tick. It has no wall clock, path, GPU handle or engine reference.

| Capability | Adds |
| --- | --- |
| `scene-state` | Reads the previous committed HUD state |
| `module-states` | Reads the previous committed states of other modules |
| `poses` | Reads the poses of movable entities |
| `checkpoint` | Can request a save or provide scene-owned checkpoint data as the scene owner |
| `presentation` | Can set entity poses, [rotations](#rotations), frames, activation and material parameters, plus cameras and what they [fit](architecture.md#camera-areas), sprites, tiles, crowds and their single figures, particle bursts and one sound |
| `physics` | Can command physics bodies, and save or restore the physics world |
| `services` | Can request an optional service attempt and observe its result |
| `timers` | Schedules and cancels scene-local one-shot timers and receives due IDs |
| `asset-waits` | Waits for batches of scene assets and receives their IDs when resident |

A capability is denied unless the module declares it. A build fails with the
module, the capability and the target when the target does not provide it. In
version 1 all targets provide the same capabilities.

One tick is one transaction:

1. Every module reads the values that the last tick
   committed. No participant sees the results of another one in the same tick.
2. The engine checks the outputs. Two participants cannot set the same pose, the
   camera or a sound in one tick, so their order never decides a result.
3. Everything commits together, or nothing does. After a rejected tick the
   states, the save and the presentation are those of the tick before.

When a tick leaves the scene, requests for poses, camera and sound are dropped.
A module's state outlives the scene, and the module continues with it in the next
scene that lists it. Modules receive the suspend event, then pause until resume.

### Rotations

A pose turns a movable mesh around the vertical axis only. Send
`CommandV1::Rotations` as well when it should lean, roll or tumble, such as a car
on its springs and the wheels below it:

```rust
output.request(CommandV1::Rotations(Map::from([(
    "wheel".into(),
    [half.sin(), 0., 0., half.cos()],
)])))?;
```

A rotation is a quaternion with length 1, as `[x, y, z, w]`. It turns the mesh
around its own origin before the yaw of its pose does. Like poses, rotations last
for one tick, and two participants cannot set the same one. Between ticks the
engine blends them the short way. They only change what is drawn. An entity
without one stands upright. Rhai scripts cannot set them.
[Parallel Parking](../samples/gallery/game/parallel-parking/README.md) is an example.

### Material parameters

Use `CommandV1::MaterialParams` along with the entity's pose or frame when
animating a [game shader](architecture.md#game-material-shaders).

```rust
output.request(CommandV1::MaterialParams {
    entity: "beacon".into(),
    params: Map::from([("pulse".into(), MaterialParamV1::Number(0.5))]),
})?;
```

The game registers the parameter and its default in `game.toml`. Use
`MaterialParamV1::Vector` for a vector with the same number of components as
that default. Parameters apply to the frame and appear under `materialParams`
in snapshots. Send them each tick while an effect is active. Omitted values
fall back to the authored entity settings and material defaults.

### Scene timers

Declare `timers` in the module's `capabilities`. Schedule a one-shot timer
with a positive delay in simulation ticks. For example, these commands can
start and continue a sequence in the module's normal `update` method.

```rust
if input.action("start") {
    output.request(CommandV1::ScheduleTimer { id: "open-gate".into(), ticks: 60 })?;
}
if input.fired_timers.iter().any(|id| id == "open-gate") {
    output.request(CommandV1::Active { entity: "gate".into(), active: false })?;
}
```

This example also needs `presentation` for the entity command. The first
eligible tick is `input.tick + ticks`. Timers with the same deadline arrive
in scheduling order. Scheduling the same ID replaces its deadline and puts
it after other timers with that deadline. `CancelTimer(id)` cancels a pending
timer owned by the calling module. Cancelling an absent ID has no effect.

Suspension stops the simulation clock. A rejected tick leaves due timers
available for retry. Compatible reloads preserve timers for modules that
remain bound to the scene. Scene exit, checkpoint restore, and restart clear
pending timers. Keep durable sequence progress in versioned module state and
schedule its next step when restoring a save.

### Large resource amounts

Use `rgine_module_api::BigNumber` for signed quantities that can grow beyond the
range of a floating-point number. It stores a finite mantissa and an exponent
in powers of 1,000. Arithmetic preserves the available mantissa precision.
With very different magnitudes, a small change can round away.

Save the compact pair with `to_json()` and restore it with `from_json()`.
Use the checked operations when an input could exceed the exponent range or
divide by zero. Format the amount with `Display` for compact resource labels.
Enforce game rules such as nonnegative stock and storage limits separately.

### Scene asset waits

Declare `asset-waits` in the module's `capabilities`. A batch can name up to
16 distinct assets from the scene's `required` or `streamed` list. Include
independent assets in the same batch so the host can read and decode them
together. For example, to continue a sequence once two assets are resident:

```rust
if input.action("start") {
    output.request(CommandV1::WaitForAssets {
        id: "gate-media".into(),
        ticks: 2,
        assets: vec!["gate-mesh".into(), "gate-atlas".into()],
    })?;
}
if input.ready_asset_batches.iter().any(|id| id == "gate-media") {
    // Continue the sequence here.
}
```

The engine joins the assets and their dependencies at `input.tick + ticks`,
where `ticks` is positive. If loading takes longer, the player keeps rendering
the last committed frame while that simulation tick waits. Equal deadlines
produce notifications in request order. Failed ticks leave the batch available
for retry, with the usual runtime load error for unavailable assets.

Each module can own eight pending or resident batches in the active scene.
Batch IDs belong to the module and stay in use until cancelled. Use
`CancelAssetBatch(id)` to cancel a pending batch or release a resident one.
Shared assets stay resident while another owner needs them. Scene exit,
checkpoint restore, compatible reload, and restart clear pending batches
and their leases. Games can reissue a batch when resuming their own sequence.

Fixed limits reject a tick the same way on every device:

| Limit | Value |
| --- | --- |
| Modules in a game | 32 |
| State of one module | 64 KiB of JSON, 32 nested levels |
| Commands of one module in a tick | 256 |
| Pending timers per module in the active scene | 64 |
| Asset batches per module in the active scene | 8 batches with up to 16 asset IDs each |
| Whole numbers | up to 2^53 − 1, as a browser save keeps them |

The engine stores a decimal without a fraction, such as `2.0`, as the whole
number `2`, because a save returns it like that. Read it with `state.number`.

A module must be a function of its input and state. Do not read clocks, files,
threads or the network, and keep nothing in statics or cells. Use `Map` and `Set`
from the crate in place of `HashMap`, whose order varies, and `math` in place of
`f32::sin` and similar functions, whose last digits differ between systems.

`rgine profile` reports `modules` with the time, largest state and command count
of each module, and `moduleUpdateUs` for all of them. Limit the latter with
[`max_module_update_p95_us`](architecture.md#performance-budgets). Time varies
between devices, so it never decides a tick. The engine cannot interrupt a module
that does not return.

## Failures

| Failure | Result |
| --- | --- |
| Returned `ModuleErrorV1`, invalid output, exceeded limit, failed migration | `RG-MODULE` with module, phase and reason. The tick is dropped and play can continue. |
| Panic on a native target | `RG-PANIC` with module, phase and source line. The engine catches it at the module boundary and drops the tick. The session cannot continue. |
| Panic in the browser | `RG-PANIC` with the source line. WebAssembly cannot unwind here, so the whole player stops. |

After a panic the error window offers restart and quit, and the last save is
still there. A panic is a defect, so return a `ModuleErrorV1` for expected cases.
Paths in messages start with `/game` in place of the folder on your computer.

## Saves and replays

- A checkpoint holds `modules.ID` with `interface`, `version` and `state`.
- Raise `state_version` in `game.toml` and in the crate when the shape of the
  state changes, and convert older states in `migrate`. The engine calls it once
  before the tick that reads the save.
- A save from a newer version, with another interface or for a module that the
  game no longer has is rejected and stays on disk. A module that the save does
  not mention starts empty, so an update can add a module.
- Snapshots contain `modules` and `moduleDigest`. The digest covers the state and
  commands of every module call so far, so equal digests mean that every tick
  was equal. Test reports list the module set with source hashes.
- Scenes and HUDs still reload live. A changed module needs a new build
  and a restarted session.

## Security

A module is compiled into the player and runs with all of its rights.
Capabilities keep the interface small, but they do not sandbox Rust code or its
dependencies. Use only code that you trust, and keep secrets out of it. Mods from
other people need a separate design with real isolation.

## Test fixture

[fixtures/modules](../fixtures/modules/game.toml) now has Rust-owned scenes. Its
`counter` counts and saves, its `probe` computes with the engine's math and
random numbers and fails on request, and its `idle` crate is not declared, so no
package may contain it. Run it with:

```sh
python3 tools/test-modules.py                   # test runner
python3 tools/test-modules.py --web --desktop   # and the players
```
