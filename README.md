# Rgine

<img src="assets/mascot/cat-walk.png" align="right" width="150" alt="The Rgine mascot, a white and gray cat with a blue collar, walking">

[![Engine checks](https://github.com/ricardobusta/rgine/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/ricardobusta/rgine/actions/workflows/check.yml)

Rgine is an AI-first game engine. Codex or another MCP client should be able to inspect a project, make reviewed changes, preview them, run standalone scenarios, profile performance, and export a build. The runtime is written in Rust and is designed to grow from small 2D projects to high-end 3D workloads through optional modules and platform profiles.

The engine owns its schemas, fixtures, samples, documentation, and tests. The design documents record proposed defaults and open decisions. Read the [contributor and agent rules](AGENTS.md) before changing the engine.

| Document | What it covers |
| --- | --- |
| [Product design](docs/design.md) | Requirements, standalone samples, and staged feature scope |
| [Architecture](docs/architecture.md) | Runtime, module boundaries, scripting, graphics, scenes, UI, assets, saves, and builds |
| [Agent workflow and MCP contract](docs/mcp.md) | Project discovery, edits, preview, tests, profiling, and export through MCP |
| [Asset import and migration](docs/migration.md) | Format conversion, versioned adapters, and behavior mapping |
| [Testing and profiling](docs/verification.md) | Test layers, replay guarantees, profiling commands, and proposed performance budgets |
| [Test suite and implementation handoff](docs/test-plan.md) | Required checks, pending acceptance cases, and a coverage map for every milestone |
| [Implementation checklist](docs/checklist.md) | Ordered work and acceptance gates |
| [Mascot](docs/mascot.md) | The engine's cat: her colors, files and use |
| [Design interview](docs/interview.md) | Open engine decisions and proposed defaults |

Each game project keeps generated local engine data under its ignored `.rgine/` directory, like Unity's `Library`. This includes import/cook caches, temporary staging, build packages, captures, profiles, logs, and MCP edit journals. Original assets and import/build settings stay in the game repository. See the [generated-workspace and asset-cooking contract](docs/architecture.md#per-project-generated-workspace).

Start with the [product design](docs/design.md) and the [design interview](docs/interview.md).

The current engine revision builds Rust gameplay into replay runners and exported players. Every gallery game and gameplay fixture uses Rust, and all original gallery replay routes pass. The [verification report](docs/verification.md#rust-migration-verification-on-macos) tracks the remaining release checks.

Open the [Rgine Gallery](samples/gallery/README.md) for nineteen sample games, including nine with configurable 256 × 224 pixel grids. For a standard-resolution 3D showcase, try [Verdant Reach](samples/gallery/game/verdant-walk/README.md), a first-person walk through a sunlit meadow with a clear lake, birds, a beehive and a waterfall overlook. It is the engine's graphics benchmark and will grow with the renderer. Each scene and camera chooses its own [view style](docs/architecture.md#view-styles), and [Lantern Isles](samples/gallery/game/lantern-isles/README.md), a 3D platformer, draws a pixel-perfect map beside its realistic view.

Play [Sunwake](samples/gallery/game/sunwake/README.md) to try a complete first-person puzzle game with light beams, checkpoints, sound and a deterministic replay. The [sample report](samples/gallery/game/sunwake/report.md) includes export sizes, image checks and CPU timings.

Try [Pocket Orchard](samples/gallery/game/pocket-orchard/README.md) to grow fruit and fill orders on a small island. It also covers capped offline growth, versioned save migration, and deterministic fake service outcomes. Its browser probe checks persistence and reward handling on WebGPU and WebGL2.

Try [Target Run](samples/gallery/game/target-run/README.md) for a shooting stall with moving monsters, wooden obstacles, a combo and a saved best score.

Play [Crosswalk City](samples/gallery/game/crosswalk-city/README.md), and watch up to 1,200 people and 70 cars share a city. Everyone finds their own way, and the engine draws them in shared draw calls.

Run [Instance Grid](fixtures/instance-grid/README.md) to measure 256 compatible moving meshes, instanced draw calls, and per-frame transform uploads in native and browser profiles.

Use `rgine --project PATH cook --target web` to prepare [target-specific PNG and WAV variants](docs/architecture.md#project-profiles) in the project's ignored cache. The MCP equivalent is `asset_cook`. Browser exports use these settings automatically. Preview and web builds [fetch scene media on demand](docs/architecture.md#loading-a-bundle-on-demand). Run `rgine --project PATH test --scenario NAME --target web` to replay against cooked files in the native simulator.

The [scene physics](docs/architecture.md#physics-module-contract) fixture
moves a 2D character through a sensor and observes a 3D ball landing on an
indexed triangle mesh in the next scene.

```sh
target/debug/rgine --project fixtures/physics modules build
target/debug/rgine --project fixtures/physics test --scenario crossing
target/debug/rgine --project fixtures/physics modules build --target web
target/debug/rgine --project fixtures/physics preview
```

## Develop against the tests

Run `python3 tools/test-rust-gameplay.py` for the Rust gameplay workflow and
`python3 tools/test-suite.py quick` for the engine and authored replays. Use
`python3 tools/test-next.py --list` to find a pending feature and run
`python3 tools/test-next.py CASE_NAME` to reproduce it. Pending cases
describe proposed behavior and intentionally fail until implemented.
See the [test plan](docs/test-plan.md) for setup and remaining device checks.

## Start a project

Build the CLI, then create a project next to the engine checkout.

```sh
target/debug/rgine new ../my-game --name "My Game"
target/debug/rgine --project ../my-game modules build
target/debug/rgine --project ../my-game test --scenario start
target/debug/rgine --project ../my-game modules build --target web
target/debug/rgine --project ../my-game preview
target/debug/rgine --project ../my-game build --profile playtest
```

The new project keeps its Rust gameplay crate and authored files in `game/`, with generated files in the ignored `.rgine/`. Each scene names its gameplay module. `rgine create` adds scenes, prefabs and HUDs. The starter's `playtest` profile produces a web directory and an itch.io ZIP. A project-scoped MCP server can create the same starter and run the edit, import, preview and build workflow. [MCP startup and tools](docs/mcp.md#start-a-project-through-mcp).

## Try a scene change while playing

From the engine checkout, build the CLI and the project's web player, then open the local URL printed by the preview command.

```sh
tools/cargo build --locked -p rgine
target/debug/rgine --project ../my-game modules build --target web
target/debug/rgine --project ../my-game preview
```

The preview checks registered scene and HUD files every 100 ms. Add `--scene ID` to open a scene directly with browser save storage disabled. After a Rust source edit, run `rgine modules build --target web` and restart the preview.

For [coordinated edits](docs/mcp.md#editing-several-files-together), use `project_plan_batch` and `project_apply_batch` in MCP or `rgine plan` and `rgine apply` on the CLI. One revision can cover entity placement, parenting, [3D lighting](docs/architecture.md#scene-transforms-and-lighting), prefabs, scripts and HUDs.

Both the web preview and exported player load scene assets on demand. They decode textures and meshes in a worker when supported. Press **Escape** to cancel a pending scene transfer and stay in the previous scene.

Press **F3** in a live preview or add `?stats=1` to see frame timing, GPU pass timing on supported WebGPU devices, triangle count and active CPU/GPU asset sizes. Use `--port 8000` for a stable local URL. Ctrl+C stops the host. The [reload contract](docs/architecture.md#live-browser-preview) explains how to refresh script parameters while preserving player progress. [Local measurements](docs/verification.md#scene-edit-latency) cover the browser and MCP workflows.

## Using an engine checkout with a game project

Keep the game and engine in separate repositories. For local development, sibling checkouts work: configure Codex's MCP server to run the CLI from the engine checkout and pass the game directory as `--project`. The project lockfile pins the canonical engine repository and an official version, or a full Git commit ID for engine development; local filesystem paths are ignored. The engine tools operate on that game project without moving its files into the engine repo. See [the MCP connection setup](docs/mcp.md#connection-and-discovery) and [version resolution design](docs/architecture.md#engine-and-project-repositories).

`rgine engines install VERSION` downloads and builds an official version. `rgine --project ../game link` with the program that it reports pins that version and creates the local Codex MCP configuration. To change or test the engine itself, run `rgine --project ../game link --commit --engine-path .` from its checkout, which pins the commit. Use `--update-pin` only when intentionally changing the engine of the game. A dirty checkout needs the explicit `--allow-engine-override` flag for development work. Mark local browser playtests with `export --development`; release exports require the exact clean version or commit in `rgine.lock`.

`rgine engines list` shows every engine version on this computer, its size and the projects that use it. `rgine engines clean --apply` frees the space of old builds without breaking those games, and `rgine engines prune --apply` removes the versions that no project uses. See [installed engines](docs/architecture.md#installed-engines).

`tools/check` still includes legacy fixture contracts and will fail until they are ported. Use `python3 tools/test-rust-gameplay.py` for the current gameplay smoke route, and `tools/build-web` to build the portable browser runtime. By default, `rgine export --development` writes a versioned package under the game's `builds/web/` directory. Add `--itch` for a ZIP with `index.html` at its root. Each successful build advances the game patch version and build number. See the [build defaults and overrides](docs/architecture.md#game-builds) and [license policy](docs/architecture.md#dependency-licenses).

Run `python3 tools/build-manager.py ../game` to browse and launch built games
or start a build with a named profile or custom options. See the
[desktop build manager](docs/architecture.md#desktop-build-manager).
