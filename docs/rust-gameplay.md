# M2.40 · Migrate gameplay to Rust

**Status — Rust ports are in place. Release verification is in progress.** [Owner decision](interview.md#rust-only-gameplay-decision) ·
[Checklist](checklist.md) · [Current module API](native-game-modules.md) ·
[Test workflow](test-plan.md)

The runtime no longer compiles or dispatches Rhai. New projects declare a
Rust scene owner, and `rgine modules build` compiles the game for the test
runner and players. The interpreter, vendored package, Cargo dependency and
script compaction path are removed. Gallery scenes and gameplay fixtures now
have Rust owners. Asset and scene generators emit Rust bindings, and the
acceptance harness builds Rust modules for its gameplay probes. The full
test and target gates below remain open. A developer rebuilds and
restarts after a Rust edit; compatible data and HUD edits remain live.

## Start here

Give one task, checkbox or individual port to an implementer. Start with **R01**.
The task IDs below are planning IDs. Only names in `tools/acceptance/cases.txt`
are runnable acceptance cases. R01 is complete. Check off each task here
when its checks pass and link the evidence in [verification.md](verification.md).
Record partial platform coverage explicitly.

> Implement R01 from docs/rust-gameplay.md only. Read AGENTS.md and the
> linked test workflow. Reproduce the missing behavior with one test first.
> Keep existing assertions and commit the verified milestone. Report the failing
> case, files changed, commands and outcomes, remaining gaps and the next
> unblocked task. Do not start the next task.

For later handoffs replace R01 with the selected ID and, for a port, exactly
one fixture or gallery folder from the tables. If an API is missing, reduce
it to an engine-owned regression, implement that capability first and return
to the port. Keep every game rule and asset ID in its project. Never add
engine branches for fixtures or samples.

## Boundaries for the implementation

These are proposed implementation details. Record changes to them in the
[interview](interview.md) with the reason and evidence.

- **One build path.** Extend `rgine modules build` and its generated runner and
  player workspaces. Statically link the same game sources on every target.
  Preserve engine and dependency pins, source hashes, capabilities and build
  receipts. A target that cannot run the game fails with a diagnostic.
  Optimization, profiling and diagnostics may vary. Gameplay rules cannot
  depend on build profile, host or inspector availability.
- **One scene owner.** Give a scene a stable reference to its declared Rust
  gameplay module. Resolve it when validating the project and check the
  linked implementation before play. Keep ordered auxiliary modules where
  needed. One owner runs once per phase. Reject unknown, duplicate, missing
  or conflicting bindings. Never use an empty script or a silent no-op.
- **One transaction.** Keep typed game state in the game crate. Read the
  previous committed state, stage the next state and typed commands, validate
  all results and commit together. A failed tick leaves state, RNG progression,
  poses, residency, pending events and saves unchanged. Preserve scene-local
  versus persistent state and the separation of shared match and local view.
  Use explicit projections for HUD and inspection and versioned serialization
  for saves and replays. Avoid a JSON round trip to call gameplay each tick.
- **One trusted code boundary.** Rust game crates are trusted executable code.
  Reading a project must not implicitly compile or execute arbitrary source.
  Build through the explicit project workflow. Bound commands, state and
  allocations and measure execution time. These limits cannot interrupt an
  infinite Rust loop. Keep panic and Wasm trap handling and the last durable
  checkpoint. Never promise that a failed process can resume.
- **One migration direction.** Keep old projects working at their pinned
  revision. During the port, use the existing code only to run unconverted
  content and capture expected results. A converted project must run without
  an interpreter in every profile. Never select an implementation by profile
  or fall back after failure. Remove the transitional code in R13. No permanent
  compatibility runtime, script translator or dynamic library loader.

## First working Rust scene

### R01 · Preserve the behavioral baseline

- [x] Start in [tools/test-modules.py](../tools/test-modules.py) and
  [fixtures/modules](../fixtures/modules/game.toml). Add a regression that
  detects a changed intermediate tick even when the final counter is equal.
  Use the existing 120-tick route, including entry, travel, save and return.
  Record the seed, input order, source revision and expected observations.
  Test the comparator by changing one observation in a copy.
- Preserve the original replay assertions. In particular, after the second
  increment the module count is 2 and the HUD state count is 1. This detects
  accidental same-tick reads. Include scene, tick, module state, HUD state,
  poses and checkpoint contents. Report the first divergent tick and field.
  Compare build IDs and source hashes separately from behavioral values.
- Keep small expected values or deterministic assertions in source and raw
  captures in ignored output. Run `tools/cargo build --locked -p rgine` and
  `python3 tools/test-modules.py`. This task changes only tests and evidence.
  Repeat the baseline step for each port before changing its behavior.

Evidence for R01 is recorded in [verification](verification.md#rust-gameplay-tick-baseline).

### R02 · Validate a Rust scene binding after R01

- [ ] Add a pending case named `m2_40_rust_scene_binding` to the acceptance
  harness. Use a disposable project with a declared game crate and a scene
  without a script path. First show the current required-field failure.
  Test the positive binding and each invalid combination in the boundaries
  above. Include packaged manifest loading where source paths are stripped.
- Start in [project.rs](../crates/runtime/src/project.rs) at `Scene`, scene
  loading and startup dependencies, and [modules.rs](../crates/runtime/src/modules.rs)
  at `scene_modules`. Update schemas and inspect output. Check that no empty
  path enters file reads, hashes, watched files, startup or cook lists.
  A tool may inspect an unbuilt game. A simulation must reject an unlinked
  owner with the correct build command.

### R03 · Execute a typed scene after R02

- [ ] Extend [module-api](../crates/module-api/src/lib.rs) with a versioned
  scene contract. Keep the first surface to enter, step, data reload,
  action input, HUD projection, transition, checkpoint and errors. Version
  incompatible changes explicitly. Document how v1 auxiliary modules coexist
  during migration and how their saves are read.
- [ ] Wire the contract into [session dispatch](../crates/runtime/src/session.rs)
  and [module execution](../crates/runtime/src/modules.rs). Reuse existing
  validation and commit logic. Separate engine command types from Rhai
  decoding in [scene_state.rs](../crates/runtime/src/scene_state.rs). Prove a rejected
  command rolls back the whole tick, including changes by another participant.
  Check repeated input, suspend, enter on transition and scene re-entry.
- Extend [runtime module tests](../crates/runtime/tests/modules.rs). Run
  `tools/cargo test --locked -p rgine-runtime --features game-modules --test modules`.
  Keep the original conflict, save, capability and panic checks.

### R04 · Build and play the first complete project after R03

- [x] Port both scenes in `fixtures/modules` to Rust. Preserve the counter
  versions, migration behavior, probe failures and R01 observations. Replace
  the two script files and their registrations together. Verify the HUD,
  saves and travel without a script callback.
- [ ] In [the build generator](../crates/rgine/src/modules.rs), ensure the
  generated runner and player omit Rhai and script assets. Inspect the resolved
  dependency graph for both. If legacy builds temporarily need an isolated
  dependency, track its deletion in R13. Keep the same source checks for both
  profiles. Skip script processing on script-free projects, including
  symbol and cook paths, until R10 and R13 remove it completely. Reject stale runner, player, lock and source combinations.
- Run `python3 tools/test-modules.py`, then its `--web --desktop` variant on
  supported hosts. Extend [the browser probe](../tools/test-modules.mjs)
  to compare the R01 observations. Replaying a cooked target in the host CLI
  alone does not verify the target player.

## Build out the API and port the content

### R05 · Port one fixture at a time after R04

Each row is a separate task. For multi-project rows take one directory per
handoff. Read the fixture's scene files, gameplay, tests and the corresponding
fields in `session::dispatch` and `scene_state::Changes`. Add only the typed inputs
and commands that the next case needs. Test a valid tick and invalid output
before porting the fixture. Preserve IDs, input order, seeds, timing, HUD keys
and save payloads. Remove converted source files when the project switches.

| Done | Under `fixtures/` | Behavior to prove |
| --- | --- | --- |
| [ ] | `contracts` | Scene data, responsive HUD, controlled time, offline progress and spatial audio |
| [ ] | `players` | Ordered input per player, local view, shared state, locale and multiple pointers |
| [ ] | `physics` | 2D and 3D commands, event order, suspension, checkpoint restore and rejection |
| [ ] | `memory` | Stream, retain, release, cancellation, failure recovery and resource retirement |
| [ ] | `signal-vault` | Transitions, interaction, activation, collision and targeting on the correct tick |
| [x] | `animation`, `outline` | Typed clip selection and highlights with unchanged replays |
| [x] | `lod`, `materials` | Camera distance selection, pose and scene transitions with custom materials |
| [ ] | `instance-grid` | Instance changes and rendering costs |
| [x] | `views` | Cameras, view layout and the unchanged `two_views` replay |
| [ ] | `failures` | Returned errors, panic or trap, last good state, logs and source location |

The module fixture port passes its frozen baseline and browser checks. Every
gallery scene now binds to a Rust crate in its sample folder. Shared gameplay
helpers and assets live under `game/shared/`. Run
`python3 tools/test-gallery-samples.py` to build the modules and replay every
registered route. The isolated menu and meadow probes remain useful for their
packaged WebGPU/WebGL2 checks.

Isolated menu and meadow Rust packages also installed and ran on an
[Android handset](verification.md#android-rust-sample-device-smoke) and an
[iPhone](verification.md#iphone-rust-sample-device-smoke).
The complete gallery port still needs its device acceptance routes.

Update the fixture's callers in `tools/check`, `tools/test-suite.py` and browser
probes when it switches. Build game-specific runners and players in isolated
copies. Reuse build caches only with valid receipts. Run every declared route
and the applicable browser, native or GPU assertions. Keep synthetic fixtures
small. Check generated content against its generator.

### R06 · Port the gallery after R04 and the relevant R05 capabilities

The gallery is one project. Each sample owns its Rust gameplay crate, scene,
assets and authored routes. The manifest binds all 29 scenes to Rust and the
old scripts are removed. Keep navigation and save compatibility across games.
Do not publish or edit `play/`.

| Done | Under `samples/gallery/game/` | Start with these scenarios |
| --- | --- | --- |
| [x] | `menu` | `tour`, `filters` |
| [x] | `verdant-walk`, `lantern-isles` | `walk`, `finish` |
| [x] | `sunwake` | `crossing`, `resume`, `first_save` |
| [x] | `target-run` | `round`, `blocked`, `pause_retry`, `save_restore` |
| [x] | `crosswalk-city` | `traffic`, `evening`, `gridlock` |
| [x] | `ember-depths` | `escape`, `fallen` |
| [x] | `pocket-orchard` | `growth`, `fair`, `offline`, `provider`, `clock_rollback`, `save_migration` |
| [x] | Cloudstep | `jump` passes in the full gallery |
| [x] | Cargo Cove | `push` passes in the full gallery |
| [x] | Sky Steps | `leap` passes in the full gallery |
| [x] | Prism Rush | `aim` passes in the full gallery |
| [x] | Twin Posts | `command` |
| [x] | Pine Circuit | `drive` passes in the full gallery |
| [x] | Foxglove | `quest` |
| [x] | Mesa Karts | `kart` |
| [x] | Grove Quest | `grove` |
| [x] | Gallery save compatibility | `arcade_migration` |

The former grouped source directory has been replaced by nine individual
sample directories. The visible menu has one grid and an optional Pocket tag.

Enumerate all tests from [game.toml](../samples/gallery/game.toml) at handoff.
The [replay baseline](../tools/replay-baseline.json) covers a subset. Run full
routes even where [browser parity](../tools/test-parity.py) caps comparisons.
Retain browser checks for visuals, audio activation, touch, durable progress
and failure recovery. Add typed API coverage for any remaining commands,
including sprites, tiles, particles, mesh frames, crowds and services.

## Authoring, delivery and removal

R07 through R10 can start after R04. Land the replacement checks with each
changed interface so that the existing lanes remain usable throughout.

### R07 · Create and import projects

- [ ] Update [scaffolding](../crates/rgine/src/scaffold.rs),
  [batch edits](../crates/rgine/src/workspace/batch.rs), importers and example
  templates. A new game has a minimal working Rust crate, one bound scene,
  HUD and replay. Document the first build. Test create, add scene, move,
  import, build, validate and play in a fresh temporary project.
- [ ] Add a migration diagnostic for legacy script paths. Name the scene,
  source path and manual port steps. Preserve originals and report unsupported
  imported behavior. Never discard gameplay or silently change an engine pin.

### R08 · Keep CLI and MCP in agreement

- [ ] Update `crates/rgine/src/{workspace.rs,mcp.rs,jobs.rs}`, project guides,
  schemas and [MCP documentation](mcp.md). Expose declared crate paths,
  binding IDs, build status, diagnostics and restart requirements. Limit
  source edits to registered project files. Preserve plan/apply revisions,
  stale edit rejection, atomic recovery and idempotent retries. Distinguish
  a saved edit from a successful build and an active preview.
- Test the same workflow through CLI and stdio with `tools/test-mcp.py`,
  `tools/test-batch.py` and `tools/test-jobs.py`. Include a bad Rust edit,
  correction and rebuild, an out-of-date job and an unregistered path.
  Keep compiler output off the MCP protocol stream.

### R09 · Rebuild and restart reliably

- [ ] Update [preview](../crates/rgine/src/preview.rs), session reload and
  `tools/test-preview.mjs`. Show the active and requested revisions. For a
  code or dependency change, name the runner or target rebuild command and
  which process to restart. A failed build must leave the last working
  artifact and durable save intact. Reject stale artifacts for new sessions.
  After correction, restart and demonstrate the new behavior.
- [ ] Verify a compatible scene parameter and HTML/CSS edit with no Rust
  rebuild and no tick reset. Reject invalid edits without changing the live
  revision. A structural edit may require a scene or process restart. Test a
  large refactor that resumes only from a compatible durable save or starts
  fresh. Never overwrite an incompatible save.

### R10 · Preserve diagnostics and distribution

- [ ] Update `crates/rgine/src/{cook.rs,export.rs,symbols.rs}`, platform
  exporters and build reports. Replace script line maps with matching Rust
  source locations and native or Wasm symbol lookup outside the package.
  Retain actionable errors for returned failures and panics. Check missing
  or mismatched symbols and keep logs local.
- [ ] Replace script compaction and hardening checks with equivalent package
  privacy and debugging checks. Inspect development and release exports for
  source, symbols, private paths, undeclared crates and stale payloads.
  Preserve media protection, licenses, target capabilities, signing and
  reproducible packaging. Run the affected `tools/acceptance/test_distribution.py`,
  failure and platform cases through `tools/test-next.py`.

### R11 · Convert generated tests and CI after the relevant replacement exists

Synthetic tests that exercise only rendering, layout or packaging can
declare `"static_scene": true` in scene JSON. That option is exclusive with a gameplay owner. Tests that
exercise gameplay link a Rust module. The old script field is recognized
only to report the migration error.

- [ ] Search beyond tracked script files. Port one test family per handoff.
  Include inline Rust test strings, Python fixture builders, browser probes,
  shell scripts, benchmarks, CI, generated examples and importer output.
  Share small engine-owned Rust fixture crates where appropriate. Preserve
  test isolation and fresh-checkout operation.
- Map each old case to the behavior it protects. For example, replace a
  script syntax failure with a Rust build failure and test the same recovery.
  Replace script-only cycle checks with resource lifetime and soak coverage.
  Record any obsolete interpreter-specific assertion and its replacement in
  the test plan. Never skip a failing route or lower an assertion count to
  pass a port.

### R12 · Compare profiles and targets after R05 through R11

- [ ] Run identical seeded inputs and old save fixtures through the development
  runner, optimized runner, packaged desktop player and browser on WebGPU and
  WebGL2. Compare committed gameplay state and events at the same ticks.
  Compare view output with matching screen settings. Check old, current,
  newer and malformed saves, rollback and a fresh process restore. Distinguish
  development exports of optimized players from actual release exports.
- [ ] Measure one small route and one state-heavy route such as `growth`.
  Record revision, hardware, target, profile, resolution, seed, warmup, sample
  count and median/p95 tick times. Compare allocations, peak memory, package
  and compressed web bytes, cold build, warm edit-to-play and restart time.
  Use matching pre-port measurements. Report unavailable metrics and explain
  regressions. The isolated counter experiment is insufficient evidence for
  a game performance claim.

### R13 · Delete the remaining Rhai integration after R12

- [ ] Remove interpreter setup, script dispatch, compiler and tokenizer,
  script-only caches, fallback paths, obsolete flags, line maps, generated
  bindings, package metadata and script-specific tools. Keep shared engine
  validation. Remove the dependency from `crates/runtime/Cargo.toml`, the
  workspace patch and `vendor/rhai`. Regenerate locks and review the diff.
  Retire Rhai-specific exceptions in `tools/licenses.py`. Preserve notices
  for every dependency still shipped.
- [ ] Update README, project guidance, architecture examples, CLI help, MCP
  schema, migration instructions and test inventory. Keep historical
  measurements clearly dated. Add a regression check for reintroduction
  through dependencies, generated workspaces, new projects or packages.
  Review search results manually. Historical records, diagnostics and the
  separately published gallery may still mention the retired language.

## Completion gates

Use the [test workflow](test-plan.md) for each implementation task. Start
with the focused regression named in the task. For new acceptance behavior,
add one pending case, show its failure, preserve its assertions, promote it
after it passes and run the affected lane and quick checks. For example,
after R02 adds the case, run `python3 tools/test-next.py m2_40_rust_scene_binding`.
Record commands, revision, result and gaps for each task. Before closing M2.40
verify all of the following.

- [ ] A fresh checkout builds a new game, every fixture and the entire gallery.
  All authored routes pass. The same Rust sources drive preview, replay and
  released gameplay. A failed build, stale receipt and incompatible refactor
  each have a tested recovery path.
- [ ] Inspect `tools/cargo tree --locked --workspace --all-features --target all`
  and each generated runner and player dependency graph. Check lockfiles,
  packages and notices. No Rhai dependency, vendored implementation, gameplay
  script, hidden interpreter or profile-specific gameplay path remains.
- [ ] Run `tools/check`, rebuild web players and the CLI when embedded files
  change, then run `python3 tools/test-suite.py all`. Inspect packaged files
  over HTTP and run both browser backends. Test host and device lanes on
  Windows, macOS, Linux, Android and iOS. Record each untested target as open.
  Keep clean-pin release verification distinct from dirty development runs.
- [ ] Update [verification](verification.md), [test coverage](test-plan.md)
  and [checklist](checklist.md) together. Commit each verified milestone unless
  the owner asks otherwise.

## Optional follow-up

Only if iteration measurements justify it, prototype a background incremental
rebuild followed by a normal process restart. At a safe tick boundary capture
a versioned, disposable session snapshot. Restore it only when the new build
accepts it. Otherwise explain why a restart is needed and offer the ordinary
startup path. Keep temporary snapshots separate from durable saves. Test
compile failure, schema changes, removed entities and interrupted restores.
No engine change has to preserve live state across a refactor.
