# Architecture specification

Status **Proposed** · Names, interfaces, and examples describe intended contracts.

## Runtime and tooling boundaries

```mermaid
flowchart TD
    MCP[Codex or another MCP client] --> Server[Local MCP server]
    CLI[CLI and future editor] --> Commands[Project and session commands]
    Server --> Commands
    Commands --> Source[Versioned project files and schemas]
    Commands --> Cook[Import, cook, and export tools]
    Commands --> Runner[Preview or test runner]
    Cook --> Pack[Target manifest and cooked asset packs]
    Runner --> Runtime[Rust game runtime]
    Export[Exported game] --> Runtime
    Pack --> Runtime
    Runtime --> Modules[Script, assets, UI, render, audio, saves and other modules]
    Modules --> Platform[Native or browser host adapters]
```

Use a Cargo workspace. Start with a compact Rust runtime, project tooling, a CLI with an MCP subcommand, and a native/browser host. Split crates where independent platforms, compile-time features, or stable boundaries justify it. Use safe Rust by default and isolate native or C/C++ bindings behind narrow interfaces. Benchmark representative code paths and track allocations and retained resources explicitly.

| Boundary | Owns | Contract |
| --- | --- | --- |
| Runtime core | World, entity/component storage, simulation schedule, time, input actions, module registration | Fixed-tick simulation with an explicit step order. Runtime entity handles remain separate from stable authored IDs. Use a mature ECS through engine-facing APIs after a footprint and throughput check. |
| Runtime modules | Script VM, asset management, scene activation, UI, renderer, audio, physics, animation, saves, platform services | A module declares dependencies, target capabilities, hooks, configuration schema, and its test doubles. The build selects modules. Startup validates the dependency graph and device capabilities. |
| Platform hosts | OS or browser lifecycle, surface/device creation, input, storage paths, backgrounding, SDK callbacks | Keep main-thread and platform-specific work here. Headless hosts implement the same service interfaces with fixtures or fakes. |
| Project toolchain | Source schemas, migrations, validation, import adapters, cooker, build profiles, export packaging | Run separately from shipped games. Produce structured diagnostics and target manifests. CLI, MCP, and a future editor share typed commands. |

Module configuration and platform capability requirements are explicit in the project and target profiles. Use compile-time Rust modules and Cargo features first. Publish versioned interfaces for scripts and config. Revisit external plugins and runtime loading when a consumer needs them. Build each profile independently. Check its dependency and package manifests against the declared modules, SDKs, and asset lists.

### Subsystem entry points

Use `rgine schemas` or `rgine://project/schemas` for authored fields. Inspect a
specific project's capabilities before allocating a test or export. This map
identifies where an implementation slice starts and which boundary still needs
coverage. The [test plan](test-plan.md#milestone-coverage) lists the acceptance
cases and platform gates.

| System | Entry point | Remaining boundary |
| --- | --- | --- |
| Authoring and editor | Scene JSON, prefabs, registered Rhai and HTML, CLI `plan`/`apply`, and MCP revisioned edit tools | A visual editor should use the same schemas and transaction commands. Pilot workflows will set its scope. |
| Simulation and physics | `Session::step`, Rhai `update`, `scene.physics`, and CLI `test` or MCP `test_run` | Long-running checkpoint cost, device replay equivalence, and broader collider assets |
| Input and UI | `input` and `localization` in `game.toml`, replay `Input`, HTML HUD bindings, `crates/runtime/src/input_map.rs` for devices and mappings, and a controls menu in browser and native players | Packaged fonts, and physical touch/controller coverage |
| 2D and effects | Scene sprite atlas, tilemap, lighting and particles, Rhai tile edits and `emit_particles`, and staged CLI/MCP scene edits | GPU effect timing and memory budgets, then authored GPU emitters with a portable fallback |
| 3D and animation | Scene cameras and lights, mesh and LOD components, skeleton/clip/skin assets with [clip blending](#clip-selection-and-blending), and `foot_ik` | GPU skinning, scalable visibility and residency, and pilot-driven lighting and post-processing passes |
| Audio | Manifest `audio_cues`, Rhai `sound` and spatial cue payloads, native PCM mixer and live spatial voice updates | Physical playback and compressed streaming |
| Content and migration | Explicit manifest assets and leases, CLI `import`/`cook`, and MCP `assets` and `asset_cook` | Broader skeletal and material conversion, additional source adapter coverage, and high-volume cooking |
| Saves and platform services | Versioned SQLite and IndexedDB checkpoint slots and `services` capabilities, with an isolated fake reward provider | Installed native data upgrades and game-selected SDK providers |
| Players and packaging | CLI `build`/`export`, MCP build jobs and capabilities, Android development APK and iOS Simulator app, and the desktop build manager | Mobile installation, target lifecycle and release qualification |
| Preview and diagnostics | CLI `preview`/`profile`/`android-device`, revisioned MCP previews, and explicit inspector builds | Wider browser/device checks and app-scoped Android engine frame timing |

Deferred networking, navigation, VR and similar capabilities start with the
game requirements in the [design](design.md#deferred-until-a-game-needs-them).
Their configuration and capability fields should describe a concrete supported
contract before clients rely on them.

## Engine and project repositories

Keep the engine and each game in separate repositories. One engine checkout can serve multiple game projects with the same pin; each game stores its own lock and local path, and each MCP session targets one game root. Installed versions sit side by side. For different commits at the same time, use separate Git worktrees. For local development, a developer may check them out as sibling directories and configure Codex to launch the CLI/MCP server from the engine checkout with the game directory as `--project`. The server reads and writes only the selected project root; it does not copy game content into the engine repository. `rgine link` generates the project pin, local checkout path, and project-scoped Codex MCP configuration.

Every game commits an `rgine.lock`, which names the canonical engine repository and the engine in one of two ways:

| Pin | `rgine.lock` | Use it for |
| --- | --- | --- |
| Version, the default | `format = 2` and `version = "1.2.3"` | Making a game with an official, installed engine |
| Commit | `format = 1` and `commit` with the full object ID | Changing the engine for a game, or testing the engine itself, with several working trees |

A version means the clean source of the commit with the release tag `v1.2.3`. Later commits keep the same number in `Cargo.toml` until the next bump, and do not match that pin. A published tag never moves to another commit. Locks from before version pins have a commit and keep working unchanged. Export manifests include the engine version of an official build, the engine commit, selected modules, target profile, and content revision for build provenance.

To use a version, install it once per computer and link the game with the program that the command reports:

```sh
rgine engines install 1.2.3
~/.local/share/rgine/engines/1.2.3/target/release/rgine --project ../game link
```

`install` downloads the source of the tag, because games compile their Rust modules against it, and builds the command line tools. It needs Git and Rust, and no release binaries. The program of any engine version can install another one. The first version that games can pin by number is 0.5.9. An older engine reads only commits, so games on one keep a commit pin.

To work on the engine, run `rgine --project ../game link --commit` with the program of that working tree. Commit pins and version pins never replace each other on their own: `--update-pin` changes the pin, to the version unless `--commit` is also there, and moves the project's Codex MCP entry to that engine.

The sibling checkout path is machine-local configuration, stored in ignored `.rgine/local.toml` and `.codex/config.toml` files. These do not affect the committed pin. Before using a checkout, tooling checks that its repository and its version or `HEAD` match `rgine.lock`. Pinned project commands reject a different commit or dirty engine checkout by default. A deliberate development override must pass `--allow-engine-override`; reports include the actual commit and a hash of uncommitted changes. Release exports require a lock and a clean matching checkout, even when development overrides are enabled elsewhere. Mark local playtests with `export --development`; a dirty engine can be used for them only with the explicit override. Exported games bundle the runtime and selected modules, so players do not need the developer CLI or engine checkout.

### Engine versions

The engine version is `version` under `[workspace.package]` in `Cargo.toml`.
An official version is only the number, `MAJOR.MINOR.PATCH`, for example `1.2.3`.
That is a build of the clean commit with the release tag `v1.2.3`. Every other
build is for development and adds its commit, as in `1.2.3+e8dff03`, so that
several working trees stay distinguishable. A build from modified files ends in
`.dirty`. `rgine --version` prints the version of the build.

| Part | When it goes up |
| --- | --- |
| Major | From 0 to 1 when the [checklist](checklist.md) is complete. It stays 0 while the engine is incomplete |
| Minor | When development starts on the next feature package. The patch returns to 0 |
| Patch | On each iteration within the same package that enters `main` |

Run `tools/bump-version.py patch`, `minor` or `major` once, right before the
change enters `main`, and include `Cargo.toml` and `Cargo.lock` in that commit.
Bumping in a long-lived branch only causes conflicts. Several commits of `main` can
share a number. Only the one that is released gets the tag. The release workflow runs
`tools/release-version.py` before each build, which fails when the number already
belongs to another commit.

`--version-label` on `rgine export`, or `version_label = true` in the web options
of a build profile, shows the version in the bottom-left corner of the page. The
label ignores the pointer and appears in every scene. Other exports omit it.

### Installed engines

One file per user lists every known engine checkout and the projects that use each
one. It is `tools/engines.json` in the Rgine data folder: `~/Library/Application
Support/Rgine` on macOS, `~/.local/share/rgine` on Linux and `%LOCALAPPDATA%\Rgine`
on Windows. Each command that opens a project updates it, and so does `rgine engines
list`, which also searches for engines and games that never ran this version.

Every build notes its checkout, in any folder, so forgotten copies show up. `build.rs`
of the CLI does this, and so does `tools/cargo` for any other compilation. The note is a
small file in `tools/builds`, and the next command that updates the list moves it into
`tools/engines.json` as `lastBuilt`. Older versions of the engine do not leave notes.

A project is **active** when its folder exists and Rgine ran in it in the last 90
days. A project found for the first time counts from that day. It uses the engine
that it links, or else the last one that ran in it. It also uses an engine with its
pinned version or commit, or inside its folder. The `use` of each engine in the file is:

| `use` | Meaning |
| --- | --- |
| `active` | At least one active project uses it |
| `inactive` | Only inactive projects use it, including those whose folder is gone |
| `none` | No known project uses it |

When a project changes its engine version, or first runs on a newly recorded checkout,
the command names engines left without an active project. Once a day, the first
command in a project also measures the old build files of the running engine for
up to three seconds, and warns above 20 GB.
Rgine never removes engines or builds on its own.

The repository's `tools/cargo` disables incremental compilation and uses line-table
debug information for development and test builds by default. These settings
reduce repeated compiler output while keeping useful backtraces; set
`CARGO_INCREMENTAL`, `CARGO_PROFILE_DEV_DEBUG` or `CARGO_PROFILE_TEST_DEBUG`
explicitly to override them. Once a day, the wrapper measures the ignored `target`
tree and recommends `rgine engines clean` above 30 GiB. This is a reminder, not a
cleanup action. `clean` includes nested Cargo output from copied test projects and
game module builds under the engine's `target` tree. Run `rgine engines clean`
to review the exact reclaimable amount, then `rgine engines clean --apply` to free it.

| Command | Result |
| --- | --- |
| `rgine engines install VERSION` | Downloads and builds an official version in `engines/VERSION` of the Rgine data folder. Repeat it to continue after a failed build |
| `rgine engines list` | Version, size and projects of each engine, and whether it can be removed or why not |
| `rgine engines prune` | Deletes the engines without projects. `--include-inactive` adds the inactive ones |
| `rgine engines remove ENGINE` | Deletes one engine under the same rules |
| `rgine engines clean [ENGINE...]` | Deletes intermediate Cargo files, which Cargo never does. Built programs, web players and other files in `target` stay, so linked games keep working. The next build takes longer |
| `rgine engines forget GAME` | Takes a deleted or moved game out of the file |

`prune`, `remove` and `clean` only show the plan until you add `--apply`. `clean`
skips a folder while Cargo builds in it. `prune` and `remove` keep the running engine
and any engine with uncommitted, ignored or stashed files or with commits that exist
nowhere else. They also stop when a folder or game setting could not be read.
`prune` also keeps an engine that was built in the last 7 days, because someone may be
working in it. `remove` deletes such an engine when you name it.
Removing a worktree keeps its branch, and `git worktree add` restores the version.

The search covers the folder that holds the running engine, up to four levels deep,
and Git worktrees. Pass `--search FOLDER` once per folder for a game elsewhere that
never ran this version. Pins in older commits of a game do not count. Link games with
the same pin to one checkout, and use a Git worktree for another version. These
commands are only in the CLI, because an MCP session is limited to one project.

### Release candidate evidence

The [release candidate workflow](release-candidate.md) collects hosted
check results and a pinned gallery ZIP for distribution review. Use the
[compatibility report](release-candidate.md#compatibility) to compare save and
module declarations across an upgrade. Package manifests declare their
bundle format independently of the engine version. The original unversioned
package header reads as format 1. Cook indexes are local artifacts and can
be regenerated under the pinned engine when their format changes.

### Gallery on GitHub Pages

`tools/publish-gallery.py` makes a release export of the [Rgine Gallery](../samples/gallery/README.md)
from a clean checkout, with the version label. It pins a copy of the gallery
to the engine version, or to the commit in a development build, and builds the Rust modules into its web player. The
result goes to the ignored `target/pages/site`. Test it under the published
subpath with `node tools/test-pages.mjs`.

The root `index.html` is the engine's home page. Keep it short: details belong in
the pages in `site/`, which also holds the shared style and images. These are
ordinary source files from `main` that the website workflow copies into the Pages artifact.
The home page reads the latest published engine release from GitHub and the
samples build label from the site's `play/project.json`. These versions can differ. Add
each version to `site/changelog.html`, with a download link once its GitHub
Release exists, and keep the home page's fallback version in sync with the latest
download. Move a finished version from `site/roadmap.html` to the changelog.
List a feature on
`site/features.html` once it works, and planned work on `site/roadmap.html`, in
line with the checklist. The empty `.nojekyll` makes
Pages serve files as they are.

The home page starts in the visitor's language, or in English. A choice from its
language button is kept in the browser. The English texts are in `index.html`, with
a key in `data-l10n` or a similar attribute. The other languages have the same keys
in `site/languages/TAG.json`. When you change a text, change it in every file.
`node tools/test-pages.mjs` finds missing and unused keys. The subpages are in English.

The home page and its subpages use the Small page of `assets/logo.svg` as
their favicon. Fresh gallery exports package the Small PNG as `favicon.png`.
`assets/logo-cyan.svg` and `assets/logo-cyan.png` are alternatives.

The [Publish website workflow](../.github/workflows/website.yml) runs when website
files change on `main` and after a successful engine release. It combines the
current website from `main` with `play/` from the latest published stable
release's `rgine-gallery.zip`. For releases without that archive, it builds the
gallery from the published tag. It tests the combined site on WebGPU and WebGL2
before deploying. Website updates can also be retried through **Actions →
Publish website → Run workflow**, using `main`.

On GitHub, set **Settings → Pages → Build and deployment → Source** to
**GitHub Actions**. Under **Settings → Environments → github-pages**, if
deployment branches are restricted to selected branches, allow both `main`
and `release`. The workflows use the built-in token and Pages permissions.

A push to `release` runs the quick lane, builds the gallery and the CLI and
native player hosts on Linux, macOS and Windows, and creates a GitHub Release
tagged `vMAJOR.MINOR.PATCH`. The gallery ZIP contains the playable web export.
Each engine ZIP has
the CLI, one native host, its build receipt, license notices and the full source
commit. The matching source checkout is still needed for authoring and module
builds; follow the archive README to install its host. The workflow does not
commit the generated `play/` folder. Pages may keep serving the previous files for
about ten minutes after deployment.

`main` is the development branch. To release the engine and gallery, the owner
moves `release` to a checked commit of `main`.

`tools/publish-gallery.py` builds the site in the ignored `target/pages/site`
for a local check. Pass `--gallery PATH/TO/PLAY` to assemble the website around
an existing gallery export. The tool stops
at the Pages limits of 100 MB for a file and 1 GB for the site. The player
needs no special HTTP headers and uses relative URLs, so it works in a
subpath. Symbols stay in the ignored `target/pages-symbols` for
`rgine explain-error`.

### Browser runtime provenance

Run the project's `tools/build-web` command from the pinned engine checkout. It invalidates the selected player's previous receipt before compilation. A clean checkout with the same commit at the beginning and end of the build produces `rgine-host.lock` in that player's directory under `target/web-host`. The first line holds the full engine commit. The second records the selected features and is empty for the default player. The next three lines hold Git blob IDs for the JS bindings, Wasm and notices, in that order. The builder and exporter use the engine repository's object format and hash bytes without Git filters. Dirty and unversioned builds remain available for development.

The release exporter verifies the staged copies before writing a ZIP or publishing a directory. A missing or mismatched receipt requires rebuilding the browser runtime. The receipt stays local. This catches stale or mismatched outputs within a trusted build environment. It provides no cryptographic proof of who built the runtime.

### Named build profiles

Define delivery targets and export settings in the source-controlled
`game.toml`. This example makes a static web build and a compact itch.io ZIP
in development mode.

```toml
[build_profiles.playtest]
mode = "development"
targets = ["web-static", "itch-html5-zip"]

[build_profiles.playtest.options.itch-html5-zip]
harden = true
```

Run `rgine build-profiles` to list profiles. Run `rgine build --profile
playtest` to export every target together, or add `--target itch-html5-zip`
to export one. The CLI stages the set under the project's ignored
`.rgine/builds` and publishes it as a new directory after every target passes.
The report contains the project revision and an artifact report for each target.

Build profiles can select `web-static`, `itch-html5-zip`, `macos`, `linux`,
`windows`, and `android`. The `ios` target supports Simulator development on
macOS. `harden` compacts scripts on all targets. Native release builds compact
them by default. `encrypt_assets` applies only to web targets.
Texture and audio settings come from the project's platform cook table.
Using `mode = "release"` requires the project's exact clean engine pin and
matching runtime receipts. Packaged indexes record `buildProfileName` and
`buildProfile` for named exports. The profile catalog stays in the game source.

Agents use the same profiles through `project_inspect` with
`view: "build-profiles"`. The `build_export_profile` MCP tool queues one named
target and checks the project revision before building.

### Desktop build manager

Run `python3 tools/build-manager.py [PROJECT]` with a local Python
installation that includes Tk. The manager uses the engine checkout's
compiled CLI, or the executable passed with `--cli`. Project pin checks
and consent for a dirty or mismatched engine use the same rules as CLI builds.

Open a project to see its profiles and artifacts in its [game builds directory](#game-builds).
Older exports under `.rgine/builds` also appear in the list.
The list includes platform, profile, mode and whether the source revision
matches the open project. Select a named profile to build all configured
targets or one target. Custom builds expose target, development or release
mode, and the supported web protection flags. The manager delegates builds to
the CLI and refreshes the list when publication succeeds.

Native launch checks the host operating system and architecture. Web builds
and itch.io ZIPs open over an ephemeral loopback port in the default browser.
The manager serves a ZIP directly and closes the servers with its window.
Browser saves are scoped to that local origin. Use `--list` for the same
catalog as JSON or `--serve BUILD` for a headless web playtest of a cataloged ID.

### Development scene inspector

Build a separate inspector-enabled WebAssembly player with
`tools/build-web --inspector`. If the project needs physics modules, append
its normal feature list. Export with `rgine export --development --inspector`
and serve the result over HTTP. The build manager exposes the same option
for a custom web development build. To enable it in a named profile, set
`inspector = true` in that development profile's web target options.
MCP jobs accept the option through the named profile or the `inspector`
field of a one-off `build_export` request.

The sidebar displays the active scene hierarchy and selected entity's
resolved data. Edit world-space coordinates or toggle **Enabled** to
change the running scene. Moving a parent carries its descendants unless
a descendant has its own world-position edit. **Reset edits** resets the
selected object's position and activation overrides. Rendering, targeting
and the built-in scene bounds use the adjusted state.

In a scene with Rapier physics, **Physics bodies** lists every body by its ID.
The selected body shows its authored description beside live solver data:
position, rotation, velocities, mass, sleep state and the bodies touching it.
**Move** teleports the body, and a dynamic body starts from rest there.
Clear **Enabled** to take the body out of the simulation. **Reset edits**
enables it again at its authored pose. Each edit wakes the dynamic bodies.
Coordinates are limited to one million units.

Scene objects and bodies are edited separately, as in game scripts. Body
edits change the live world, so they also survive a script reload and last
until a reset or a scene change. A physics checkpoint replays script commands
and does not contain them.

Object edits are held in the live scene and clear on scene replacement or reload.
The inspector build skips browser save storage. Ordinary packages omit the
sidebar and its WebAssembly bindings, and export rejects an inspector host
when packaging an ordinary build. Release profiles cannot request the inspector.

## Game builds

CLI exports, named profiles, MCP and the build manager publish to
`builds/<platform>/<game-id>-<version>-build<number>` in the game project by
default. The platform folders are `web`, `windows`, `macos`, `linux`, `android`
and `ios`. Use the project's save ID when present, or a filename derived from
its title. An Android APK, for example, lands directly at
`builds/android/puzzle-game-1.2.4-build18.apk`. App bundles, iOS device packages
and itch archives use `.aab`, `.ipa` and `.zip` respectively. macOS and iOS
Simulator use `.app` bundles. Static web, Linux and Windows use directories.
Separate asset downloads sit alongside the build that uses them.

Each successful build increments the patch version and build number in
`game.toml`. One named build profile increments them once, and all its
targets share the resulting version. Module compilation, cooking and tests
leave the version alone. When no version is set, the starting values are
`1.0.0` and build `1` before the first increment. Failed and cancelled exports
leave both values intact. Published builds are never overwritten.

Projects can set `distribution.build_directory` to a relative directory and
`distribution.auto_increment = false` to manage versions themselves. CLI
`export --output` overrides the path for one export. `export --keep-version`
and `build --keep-version` preserve the current version for a reproducible
export. MCP build requests accept `keepVersion` for the same purpose. Rgine
adds an ignore rule for its default `builds/` directory. Add your own ignore
rule when choosing a custom directory.

## Per-project generated workspace

Treat `<game>/.rgine/` as the game's disposable engine workspace. The engine creates and adds `/.rgine/` to the game's `.gitignore` when it first writes generated state. Keep authored scenes, scripts, UI, original assets, import settings, target profiles, and `rgine.lock` in their normal version-controlled project locations. Published packages use the [game builds directory](#game-builds). Hidden export staging directories sit beside their destination for same-filesystem publication. Rgine cleans them when the export exits normally or with an error. Other generated state lives under `.rgine/`:

| Directory | Contents | Safe to remove? |
| --- | --- | --- |
| `cache/` | Derived import metadata and cooked-asset cache, keyed by source hashes, importer versions, settings, and target profile | Yes; regenerated from tracked sources and settings |
| `builds/` | Legacy exports and internal playtest builds | Yes; rebuild when needed |
| `captures/` | Preview and CLI screenshots | Yes; evidence can be regenerated |
| `logs/`, `profiles/` | Local diagnostics and performance results | Yes; retain separately when they are regression evidence |
| `temp/` | In-progress importer/exporter staging | Yes, when no engine job is running |
| `transactions/` | Revisioned edit journals used for retry-safe MCP writes | Yes after no operation is in flight; lost journals only discard retry history |
| `modules/` | Programs with the [native modules](native-game-modules.md) of the game, and their Cargo build | Yes; run `rgine modules build` again |
| `local.toml` | Machine-specific engine checkout path | Regenerate with `rgine link` |

Only remove generated workspace data while the project is not building or editing. Deleting cache/build data must never delete or rewrite a game's original sources. Explicitly retained runtime assets are a separate in-memory residency policy and do not make the local disk cache permanent.

`rgine new` preserves existing `.gitignore` entries and adds root-only rules for
`.rgine/`, local agent settings and transcripts, release symbols, common export folders, APKs,
IPAs, temporary files and logs. These rules do not hide authored files under
`game/`. `rgine validate` reports generated files that Git would add or already
tracks, with a suggested ignore rule or index removal command. Export reports
warn when an output inside the project is visible to Git. A release that writes
its default symbol archive adds `/symbols/` only when that folder is not used
by authored project files.

`project_create` uses the same starter in the MCP server's project directory.
Creation publishes `game.toml` after all starter files have been written.
An interrupted create can reuse starter files whose bytes match the template.
Conflicting authored files stop creation. The starter's `playtest` profile
exports a web directory and an itch.io ZIP to the ignored build workspace.

## Simulation, scripting, and reload

The engine loads scenes with a declared Rust `gameplay` owner. A scene that
only presents authored data can explicitly set `"static_scene": true`.
Use the [Rust module contract](native-game-modules.md) for gameplay code.
The Rhai examples in this document describe the earlier runtime and serve
as migration references. Rust edits require a rebuild and restart.
Compatible scene and HUD edits stay live.

- Platform input becomes timestamped actions. Each fixed tick consumes its input, dispatches scripted behavior in stable order, applies system and physics updates, and commits queued changes. Rendering reads the committed frame and [blends 3D motion between ticks](#motion-between-ticks). Scene activation and script reload happen at a safe tick boundary. Asynchronous I/O and GPU work hand results back explicitly.
- Expose fixed simulation time, monotonic elapsed time, and calendar time separately. Test sessions can advance the simulation at arbitrary speed and supply a controlled calendar for suspend/resume and offline progression. Use monotonic time for timing and calendar time for saved timestamps. Games own elapsed-time limits and economy policy.
- Pausing gameplay stops its ticks and timers while the UI can continue to handle input. Real-time scenarios can check ordered trigger and overlap events, scheduled waves, and cooldowns through game commands. When a pooled gameplay object is reused, reset its state and issue a fresh handle generation so stale callbacks cannot affect the new object.
- [Scene timers](native-game-modules.md#scene-timers) and [asset waits](native-game-modules.md#scene-asset-waits) let Rust modules resume gameplay at fixed-tick boundaries. Both belong to the active scene and commit with the tick. Games keep durable sequence progress in versioned module state.
- Before activating a scene or joining an asset batch, enqueue the independent requests together. The platform runtime chooses execution concurrency without a worker count in game content. The OS schedules native threads, and browser workers use the reported hardware concurrency. The runtime admits staging against memory budgets and commits after all required results arrive. Asset wait notifications keep their declared order when load times vary.
- Game scripts compose interaction conditions and ordered actions using stable
  entity IDs, inventory state, and fixed ticks. The [Signal Vault fixture](../fixtures/signal-vault/README.md)
  uses an animated panel and a separately controlled blocker for its gate.
  Return `active: #{panel: false}` to deactivate an entity in the current
  scene, or return `true` for that ID to reactivate it. The patch commits
  with the script state and residency changes. Drawing and targeting reflect
  the committed patch immediately. Movement on that step uses the previous
  collider state. The next movement step uses the updated state. Unknown IDs
  reject the entire update. Snapshots list nonempty `inactiveEntities`.
  Compatible reloads preserve inactive IDs that still exist. Entering a scene
  resets its activation state. The legacy `state.hidden` map can also hide an
  entity. Deactivating an entity does not change its declared asset residency
  or an independent optional physics body.
- Support relative pointer motion for camera controls and absolute pointer positions with stable IDs for UI and board controls. The host reports coordinate transforms, focus changes, and cancellation. UI capture routes a drag to its owner through release or cancellation. Replays record the input actions and viewport or lifecycle changes needed to reproduce the route.
- For the first 3D sample, the physics module exposes static collision, kinematic capsule movement and ray queries. Scripts own movement rules, inventory, interaction outcomes and progression. Record normalized movement, look, jump, inspect and interact actions for replay. Hosts translate pointer capture, focus and platform input into those actions.
  A movable scene camera may set `jump: {"speed": 5.3, "gravity": 16}`.
  The `jump` action lifts it only while grounded, applies gravity at fixed ticks,
  and lands on the scene's spawn-height plane. A scene transition resets the
  vertical speed.
- For a continuous first-person walking surface, set the optional scene field
  `walk_grid`. The example below rises towards positive X. Its far right
  corner is impassable.

  ```json
  {"walk_grid":{"origin":[-1,-1],"spacing":1,"height_offset":1.1,
    "heights":[[0,0.1,0.2],[0,0.1,0.2],[0,0.1,null]]}}
  ```

  Rows run along positive Z and columns along positive X from the first
  sample at `origin`. Each axis takes 2–1024 samples. Spacing is 0.05–100 m.
  Each movement substep interpolates the four ground heights bilinearly.
  A missing sample blocks any move requiring it. The outer edge is closed.
  The capsule stands on the surface. Player Y is the ground height plus
  `height_offset` (0.1–10 m), with the eye 0.55 m higher. The grid determines
  spawn Y and must cover spawn X and Z. Reload preserves X and Z and rejects
  a grid that would strand the player. Use solid boxes for obstacles and
  mark steep or inaccessible areas in the grid. This single-height surface
  excludes jumping, fixed cameras and stacked paths.
- Scenes can opt into a [2D or 3D physics world](#physics-module-contract). The CLI supports both. Web players include the dimensions used across the project's registered scenes.
- The first working runtime uses interpreted **Rhai** because the candidate Luau/mlua build did not compile with the installed WebAssembly toolchain. The host limits operations, recursion, string, array, map and serialized-state size. JSON state crosses the runtime boundary. The same scripts compile in native and browser hosts. The [Rust-only decision](interview.md#rust-only-gameplay-decision) retires this prototype once the ports pass.
- Hot reload compiles and validates the candidate script, UI, or data revision before activation. Transfer versioned, serializable script instance state at a safe boundary. A failed validation or state migration keeps the previous live revision and reports the failing location. Structural changes can request a scene restart with a clear diagnostic. Keep per-session applied revisions and distinguish the last valid preview from current source files.
- The runner can pause, advance a fixed number of ticks, inject input, and export a bounded view of state. Preview and headless test runners execute the same gameplay schedule. Include test controls in development runners and bundle gameplay scripts with the normal runtime bindings for release builds.

### Players and online readiness

Online play is [deferred](design.md#deferred-until-a-game-needs-them). Two contracts keep today's games and replays ready for it:

- **Input by player.** Each tick's input is keyed by a stable player number, with one player as the default. Local devices and replays supply [virtual controller](#virtual-controller-and-remapping) values through this path, and peers and servers can use it later. A global view combines all players.
- **Shared state.** A scene can [separate the match from what each screen shows](#match-state-and-view). Shared outcomes then cannot depend on one device's viewport, camera, locale or clock.

These choices can wait for the first online game:

- Transport. Browser games need WebRTC for peer connections and WebSocket or WebTransport for servers. Peer connections also need a signaling service, and some need a relay. itch.io's HTML5 hosting serves the game files, so these services run elsewhere.
- Authority model, matchmaking and server hosting. The headless runtime is the starting point for a dedicated server build.
- State capture for prediction and rollback. Physics restore currently replays commands from scene entry, which suits saves and is too slow to repeat every frame in long scenes.

### Failure handling

[Development builds fail loudly and release builds fail gracefully](design.md#requirements). Browser games, live previews and the native players follow this section. macOS, Windows, iOS and Android share the Linux player's error handling. Its window has been run on Linux and, for script errors, panics and the crash notice, on macOS.

Classify each failure, then apply the build mode:

| Failure | Development | Release |
| --- | --- | --- |
| Defect, such as a script error, missing asset or invalid state | Stop the simulation and open the error window | Stop the simulation and open the error window with a plain message and copyable details |
| Rust panic or lost graphics device | Same as a defect, but resuming may be unavailable | Same as a defect, but resuming may be unavailable |
| Dropped work, such as a full pool or queue | Same as a defect, unless the project marks that pool as allowed to overflow | Count it, log it with a rate limit and continue |
| Environment condition, such as no audio device or denied storage | Log it and show a visible warning | Use the documented fallback and tell the player when it affects them, such as unsaved progress |
| Rejected live edit | Open the error window over the preview while the last working revision stays loaded | Not applicable |

#### After the error window is dismissed

Dismissing the window resumes the game in development and release builds. This is a [requirement](design.md#requirements).

- **Resume point.** Play resumes from the last committed tick, because a failed tick does not commit. The failed update is tried again and is never skipped silently.
- **Repeated failure.** If the failure persists, the window returns. A repeat of the same error reuses one window and shows a count, so a failure on every frame does not stack windows.
- **Way out.** Restart and quit are available every time the window is open, and closing the application always works. Input goes to the window while it is open.
- **No safe state.** After a Rust panic or a graphics device that cannot be recreated, resuming is unavailable and the window explains why. Restart and quit remain.
- **Rejected live edit.** Play continues on the last working revision, with a visible marker until the edit is fixed.
- **Development record.** Every dismissed error stays in the log and in a visible error count. Quitting after a defect returns a nonzero exit code.
- **Headless runs.** Tests, CLI and MCP runs open no window. They write the log and fail immediately with a nonzero exit code or a structured error.

The window does not depend on game scripts, assets or the HUD. Native players fall back to a system dialog if the renderer failed. A crash that kills the process cannot show a window, so the next launch offers the saved log. An error never overwrites the last valid save.

A game can set `report_email = "reports@example.test"` at the top level of `game.toml`. When set, the error window offers **Email report** on web and **Email** on native players. Choosing it opens a draft in the player's mail application with the copyable report as its body. The player can review, edit or discard the draft; the engine never sends it directly. Without the setting, the email choice is absent. Copy stays available when no mail application can open a draft. Reports may include script errors, recent log lines and build details, so games should make this clear to players before asking them to send one. A process that ends before showing its window offers its saved log on the next native launch.

The first line of the copied text is the error code and message:

| Code | Failure |
| --- | --- |
| `RG-MODULE` | A Rust module returned an error or requested an invalid command |
| `RG-HUD` | HUD key that the committed state lacks |
| `RG-ASSET` | Missing or invalid content |
| `RG-POOL` | Full pool in a development build. List the pool in `allow_overflow` in `game.toml` when dropping entries is intended, for example `allow_overflow = ["particles"]` |
| `RG-PANIC` | Rust panic, with its engine source location |
| `RG-GRAPHICS` | Lost graphics device or a command that it rejected |
| `RG-SHADER` | Game shader that the graphics driver rejected, with its file and line |
| `RG-EDIT` | Rejected live edit |
| `RG-MODULE` | [Native game module](native-game-modules.md#failures) that returned an error, gave invalid output or does not match the program |
| `RG-ENGINE`, `RG-PAGE` | Any other engine or page error |

Native players write a log for each game to `logs/` in their data folder, for example `~/Library/Application Support/Rgine/logs/` on macOS, `~/.local/share/rgine/logs/` on Linux and `%LOCALAPPDATA%\Rgine\logs\` on Windows. The file holds up to 1 MiB and the previous 1 MiB is kept beside it. The error window shows its path. In the native window Enter continues, R restarts, C copies, Q quits and the arrow keys scroll. Set `RGINE_PANIC_TICK=30` to make a desktop player panic at tick 30 and check the window on a new system. `--window-frames` and `--probe-ticks` runs open no window and fail immediately.

A script that fails while it restores a save is a defect. The rejected save stays on disk, and play continues with a notice that new progress is not saved.

Replays fail on a full pool that is not listed, like development play. A live preview copies script output and errors to its terminal and to `.rgine/logs/preview.log`, up to 1 MiB for each run.

#### Finding the cause in release builds

- Every error has a stable code, build ID, engine and project revision, platform, graphics backend, scene, tick and seed. This is enough to group reports without code metadata.
- Each release export writes its debug symbols, authored scripts and script line maps to `symbols/<build ID>/` in the project, and names that folder as `symbols` in its report. The package contains none of them. Keep the folder for as long as players can have that release, and do not publish it. `--symbols DIR` on `rgine export` chooses another folder, and also keeps an archive for a development export.
- `rgine explain-error error.txt`, or the MCP tool `error_explain`, takes the copied text and returns the script file, line, column and function, the calling lines, and the engine functions of a panic. It finds the archive by the build ID and refuses an archive from another build.
- The build ID covers the player binary as well as the content, so an archive always matches the addresses in the text. `tools/build-web` and the native build scripts put the player's symbols in `symbols/` beside it. A release export fails if they are missing.
- Ordinary native development packages contain authored scripts, so their errors already name the authored line. Hardened native and web packages need the line map kept in the separate symbol archive.
- Windows panic stacks need a debugger with the archived `.pdb` file. The panic's source location is in the text.
- Optionally keep the most recent inputs in a fixed-size buffer, so a report can help reproduce the failure as a replay.
- Logs exclude save contents and personal data. They stay on the device by default. Sending reports to a service is an optional provider that needs the player's consent.

#### Logging cost

- Release builds skip `print` and `debug` without building or storing the text. The script still evaluates the argument, so keep expensive text out of scripts that run on every tick.
- Records go to a ring buffer that is allocated with the first record. The simulation, render and audio threads do no file access. Native players write from a background thread, and browser builds keep records in memory until an error or an idle moment.
- Repeated records are merged with a count. Files have a fixed size limit and rotate.
- Stack traces are collected only when a failure occurs.
- Compare each release sample with logging on and off. Logging may cost at most 1% of p95 frame time and makes no per-frame allocations. `rgine profile --scenario NAME --logs` plays the scenario both ways, tick by tick, and fails above the limit. It compares update time alone, which is stricter than a whole frame. Run it with a release build of the CLI.

Engine code does not discard an error without a logged reason. Enforce this with a lint or review check.

### Script errors and output

A script error names the file, line and column, for example `board.rhai:12:9: Property not found: scroe`. Errors inside a helper function also name the calling line and column.

- **Missing properties.** Reading a property that a map lacks is an error. Use `state.get("key")` for an optional value, which returns `()` when the key is absent, or `"key" in state` to test for it. Assignment creates a new key. Every documented `event.input` field is always present, and `event.physics` is `()` in a scene without physics.
- **HUD keys.** Each `data-bind` and `data-visible` key must exist in the committed state or [view map](#match-state-and-view) of its scene. A key that holds `()` displays empty text. Validation, replays and MCP previews report a missing key.
- **Output.** `print` writes an information record and `debug` a debug record, both with the script and line. One update keeps up to 64 lines of 1,024 bytes and counts the rest. Repeated lines merge into one record with a count. A session keeps its newest 256 records.

`rgine test` prints the records to standard error, returns them as `log` and keeps a readable copy in `.rgine/logs/test.log`. A failure quotes the last records before it.

### Match state and view

A scene script can define `view(state, view, event)` beside `update(state, event)`. Games without a second screen can leave it out, and nothing changes for them. The [arena fixture](../fixtures/players/gameplay/src/lib.rs) uses both functions.

| | `update` | `view` |
| --- | --- | --- |
| Holds | The match, equal for every player | What one screen shows and plays |
| Reads | `state`, controls, scene data, seed, tick, saves, physics and services | The new `state`, and its own `view` map from the last tick. The event adds `viewport`, `calendar`, `target`, `aim`, `locale`, `local_player`, `input.pointers` and `input.touch` |
| Returns | `state`, `poses`, `frames`, `crowds`, `animations`, `active`, `tiles`, `physics`, `scene`, `checkpoint`, asset leases and services | `view`, `camera`, `highlight`, `sprites`, `sprite_camera`, `tilemap_offset`, `emit_particles`, `present`, `sound` and `spatial_sound` |

- `update` runs first. An attempt to read a screen value there, or to return a camera or sound from it, is a script error.
- `view` receives a copy of the state. Changing the copy has no effect, and returning `state` is an error. To play a sound when the score changes, keep the last shown score in the `view` map and compare.
- Both run in the same tick. If either fails, neither is saved. `view` also runs on `enter` and `reload`, and is skipped on the tick that leaves a scene. Like `state`, the `view` map passes to the next scene, so initialize it on `enter`. It is dropped if that scene has no `view` function.
- HUD keys come from the `view` map first, then from `state`. Snapshots and replay expectations read it at `/viewState`.
- `event.local_player` is the player this screen belongs to, or 0 for a screen that all players share. `event.locale` is the selected language, or an empty string without localization. Replays set both with `local_player` and `locale` in a step's input, and they stay in place until changed. Both players supply the locale that a `data-locale` button selected, or the default one.
- `Session::shared_state()` returns everything that must be equal between the screens of one match. Tests compare it.
- Each function has its own [script limits](#script-limits).

Saves from `update` contain the match, and suspending stays an input to it. A pointer position belongs to one screen, so a scene with `view` cannot change the match from a raw tap. Use HUD buttons and the virtual controller for those actions. Scenes that pick world positions by pointer, such as a board game, need a player command from `view` to `update` before they can go online. That command is part of the deferred online work.

### Script limits

The current script host allows 60,000 operations, 32 call levels, strings of 65,536 bytes, arrays of 4,096 items, maps of 2,048 entries and 256 KiB of serialized state per call. Copying an array or map, passing it to a function and returning it cost the same at any size. The first change of a copy copies one level of it.

A closure can capture variables while the call runs, for example `list.filter(|item| item.level >= level)`. A closure stored in a variable that it captures would keep that memory forever. The engine frees it after the call, rejects the update and names the variable and line. Pass such a value to the closure as an argument.

### Portable math

Script functions such as `sin`, `atan`, `exp` and the power operator, and the
aim and movement of the engine, use the `libm` crate on every target. System math
libraries round the last bits differently, and a replay would slowly drift
apart. Physics uses the deterministic mode of Rapier. Skeletal animation still
uses the system library, and scripts cannot read its joints.

### Native game modules

Status **Implemented v1** · Game modules live in the game repository and run inside the fixed tick. A playable scene declares its Rust gameplay owner. `rgine modules build` compiles the game's modules into its test runner and exported players. [Native game modules](native-game-modules.md) explains the interface, and [M2.40](rust-gameplay.md) tracks the remaining platform verification.

### Physics module contract

Compound colliders, authorable joints and constraints, general shape casts
and overlap queries, cloth and soft bodies, and material combine modes are
deferred. The current trigger mechanism reports sensor entry and exit.

A version 1 scene can declare one optional `physics` object. Its `dimension`
is `2d` or `3d`. Gravity and positions use two or three world coordinates.
The `bodies` map uses stable IDs local to that scene. A body has a `desc`
and an optional `sensor` flag. In the [2D fixture](../fixtures/physics/gate.json),
a position-controlled actor walks through a sensor. The [next scene](../fixtures/physics/drop.json)
uses a dynamic sphere and a fixed triangle-mesh floor.

- Each description specifies `body_type`, `shape` and `position`. Primitive shape kinds
  are `ball` with `radius`, `box` with `half_extents`, and `capsule_y` with
  `half_height` and `radius`. Optional density, friction and restitution
  default to 1, 0.7 and 0. Rotation defaults to identity and uses radians
  in 2D or an [x, y, z, w] quaternion in 3D.
- A fixed solid 3D body can declare a `trimesh` shape. Its `vertices` are
  body-local coordinate triples and each entry in `triangles` contains three
  zero-based vertex indices. Use consistent winding across shared edges.
  The collider contacts from both sides and participates in ray and
  character queries. Scene validation rejects out-of-range indices, degenerate
  faces, non-finite vertices, and local coordinates outside ±1,000,000 units.
  Each scene can declare up to 65,536 mesh vertices and 65,536 mesh triangles
  in total. This format embeds the collision geometry in the scene.
- Read `event.physics.bodies[id]` for position, rotation and velocity. Use
  these values to drive sprites, mesh poses or the camera in Rhai. Visual
  entities and the built-in first-person controller stay independent of
  the physics bodies. Scene activation creates a fresh world at tick zero.
- On an active step, Rhai may return a `physics` map keyed by body ID. Each
  command has an `op` and a `vector` of floating point coordinates.
  `velocity` sets world units per second for dynamic and `kinematic_velocity`
  bodies. `impulse` acts on dynamic bodies. `move` requests a displacement
  for a solid `kinematic_position` body. Fixed bodies reject commands.
  See the [movement code](../fixtures/physics/gameplay/src/lib.rs).
- The script reads the last completed physics tick. The runtime validates
  the entire command map before applying it in ID order, then steps at 60 Hz.
  Commands need an active step, and cannot accompany a transition. Asset retries and command errors leave the
  world unchanged. Reload preserves the simulation and pending events when
  the physics declaration matches. Changing the active declaration requires
  restarting the scene.
- `event.physics.movements[id]` reports the last move's allowed translation,
  `grounded` and `sliding_down_slope`. The controller uses a maximum step
  height of 0.25 and minimum width of 0.5 world units. It excludes itself
  and sensors. The Rust `move_character` API queues the resolved pose for
  the next step. A Rust caller should step the world before the first query.
- `event.physics.events` lists `contact_started`, `contact_ended`,
  `sensor_entered` and `sensor_exited` with the physics tick and a pair of
  body IDs. Rapier checks pairs before integration. Movement on tick 2 can
  produce an entry on tick 3, visible to the script on tick 4. An overlap
  lasting multiple ticks generates one entry. Events wait through a reload or
  a suspension, so a module receives each one once. Fast motion that crosses an
  entire sensor between checks can miss it. Sensors allow passage and solid
  ray queries ignore them. Snapshots expose the latest tick under `physics`.
- Optional Rust features `physics-2d` and `physics-3d` use Rapier 0.36.1 with
  enhanced determinism. Handles belong to one world and expire on removal.
  `events()` is replaced each step and sorted by collider slot and generation.
  Removal emits an end event with the original handles and `removed` set.
  Asset-backed colliders, debug drawing and cross-platform replay equivalence for
  production workloads remain open.

#### Physics checkpoints

With `save_id` set, return `save_physics: true` alongside a normal
`checkpoint` object from a step in a physics scene. The engine fills the
reserved `checkpoint.physics` field for the committed physics tick, including
that step's commands. A suspend notification can save the current tick
without advancing it. Keep the game's other saved state in its own fields.

On the first active step in a fresh physics world, return
`restore_physics: event.input.saved.physics` while restoring the game's saved
state. On this step the engine rebuilds the physics world and skips the usual
advance. The next active step receives the rebuilt body's state, pending
contact and sensor events, and movement results. Use the restored physics tick
for physics logic. Save gameplay counters and player state explicitly.
Restore cannot accompany new physics commands, suspension, or a scene
transition.

The version 1 payload records sparse command batches from scene entry and
checks a fingerprint of the scene ID and physics declaration. It replays
commands into a fresh simulation, preserving solver state without storing
backend handles. Use the same pinned engine and physics configuration to
resume. The journal is limited to 64 KiB and the entire game checkpoint to
256 KiB. Rebuilding is capped at 21,600 ticks or one million units of
estimated replay work, whichever is lower. Per-tick work is weighted by
the square of the body count and one additional unit per 32 mesh triangles,
rounded up. A save over budget fails
before the tick commits. Play can continue without capturing a checkpoint.
Long-running scenes that exceed these bounds need a future checkpoint format.
Invalid input keeps the last committed session intact.

Build a web host with `tools/build-web` for projects without physics. Append
`physics-2d`, `physics-3d`, or `physics-2d,physics-3d` for the dimensions
used across all scenes. Each variant has its own directory and notices under
`target/web-host`. Browser preview and export select that variant automatically.
Restart browser preview after changing the set of dimensions.


### First-person foreground meshes

Set `components.foreground` on a movable solid mesh such as a held item or
its muzzle flash. Keep positioning it through the usual pose API. The main
world view draws the foreground after the world with cleared depth, so
foreground meshes still depth-test against one another. The HUD comes last.
Foreground meshes are excluded from reflections, shadow casters and secondary
cameras. A foreground mesh's placement and animation remain game-owned.

### Motion between ticks

The simulation runs 60 times a second. Displays refresh at 60, 90, 120 Hz or
more. Repeating a tick's image on a faster display makes edges look doubled while
the eye follows them, and it is most visible in first person. The player
therefore shows cameras, movable entities and crowds at a moment between the last
two ticks. A host sets that moment with `Session::show_between`. Captures, replays
and profiles never set it, so they show the committed tick.

- The browser blends each image. This shows the world up to one tick later.
- Windows, macOS, Linux and iOS blend and draw extra images only on a display that
  refreshes faster than 60 Hz, and only while something moves. Android draws one
  image per tick.
- A camera or entity that moves more than 2 units in one tick jumps, and so does an
  entity that just appeared. Scene changes, reloads and restored saves also jump.
- 2D sprites, tiles, particles, the HUD, mesh frames and skeletal poses change
  once per tick.

## Live browser preview

`rgine --project PATH preview` runs a loopback HTTP server and prints its URL. It serves a prebuilt Wasm player and the current registered project inputs directly. The browser checks the revision every 100 ms while active. The host checks resolved paths, modification times and sizes, validates changed inputs and returns a manifest with content hashes. A save that preserves both size and modification time can escape detection. Restart the preview host in that case.

Only changed files cross into the running player. Both hosts validate the candidate graph and reuse unchanged compiled scripts. The simulation keeps its tick, player transform and compatible state. The renderer can still rebuild scene geometry after a revision. Asset count, scene complexity and script work can increase latency. A rejected candidate leaves the previous state active. Errors that occur later during gameplay can still interrupt the session.

Rhai receives scene parameters in `event.data` on `enter` and `reload`. Initialize progress on entry and refresh tunable values on both events. For example, a script can change the rate of future rewards while retaining the current balance.

```rhai
fn update(state, event) {
    if event.phase == "enter" { state.credits = 0; }
    if event.phase == "enter" || event.phase == "reload" {
        state.rate = event.data.creditsPerSecond;
    }
    #{state: state}
}
```

Refresh the tab to start again from the entry scene, for example after changing a spawn point or removing the active scene. Rebuild the affected binaries for Rust engine changes. Static exports and itch.io ZIPs capture a fixed revision and omit the preview watcher. Export again to distribute changes. Serve extracted web builds over HTTP or HTTPS. Opening `index.html` directly displays serving instructions before any game code is needed.

### Address parameters

A web game can read values from the address of its page, for example to open a level directly from a link. List the names in `game.toml`, before its first table:

```toml
parameters = ["level"]
```

`?level=2` and `#level=2` then both deliver `"2"` to the game. The hash wins if the address has both. The player ignores names that the game does not list. The names `backend`, `locale` and `stats` belong to the player, so a game cannot list them. A game can have up to 32 parameters, each with a value of up to 1,024 bytes of UTF-8. The player leaves out a longer value with a console warning.

A Rust module reads them in `input.parameters`:

```rust
if let Some(level) = input.parameters.get("level").and_then(|text| text.parse::<u64>().ok()) {
    // Check the range, then keep it in the state or request a transition.
}
```

- The values arrive once, on a step of the entry scene. A saved game arrives on an earlier step, so its progress is already in the state. Copy what later ticks need into the state.
- That step runs before the first frame. If it changes the scene, the player never sees the entry scene, and the loading indicator continues until the new scene is ready. The assets of the entry scene still load first.
- Anyone can write a link. Treat each value as untrusted text, and ignore those the game does not know. If a module returns an error, the game starts without the parameters.
- Changing the hash of an open page reloads the game when a listed value changes. Other hash changes do nothing.
- In a replay, set `"parameters":{"level":"2"}` in the input of a step.
- A page that embeds the game in an iframe must add the values to the iframe's address. itch.io [does not forward them](https://itch.io/t/4128461/pass-the-query-parameters-down-to-iframe) from its game pages, according to its users.
- Native players have no address, so `input.parameters` stays empty there.

The [gallery](../samples/gallery/README.md#links-to-a-game) opens its games this way, and `tools/test-parameters.mjs` checks it in the browser.

## Graphics and export targets

Use **wgpu and WGSL** first. Give Vulkan priority on Windows, Linux, and supported Android hardware. Use Metal on Apple platforms, and allow a Windows D3D12 fallback through the same abstraction. Use WebAssembly with WebGPU first on the web, and a deliberately constrained WebGL2 path for the portable profile. Detect features and limits before selecting a profile. Profile real workloads before deciding if any backend needs lower-level integration. [wgpu backend features](https://wgpu.rs/doc/wgpu/documentation/features/index.html), [MDN WebGPU](https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API), [MDN WebGL2](https://developer.mozilla.org/en-US/docs/Web/API/WebGL2RenderingContext).

| Target | Initial graphics policy | Build output |
| --- | --- | --- |
| Windows | Vulkan preferred, D3D12 fallback when allowed | Executable and cooked content in a redistributable folder or archive |
| macOS | Metal | `.app` bundle with cook output, with signing and distribution paths validated separately |
| Linux | Vulkan | Native executable and cooked content with tested runtime requirements |
| Android | Vulkan on reference devices | Installable APK for testing and signed AAB for store delivery |
| iOS | Metal | Xcode package/archive and provisioned device build |
| Web | WebGPU, with WebGL2 fallback for portable games | Static HTML, JS, Wasm, and asset packs with browser capability detection |

The web export must also run from a self-contained directory and as an HTML5
game ZIP on itch.io. `rgine export --itch` packages a root `index.html` and
its relative assets. It checks file count, path length, expanded size, and
the 200 MB limit per file before writing the archive. Select the HTML game
setting when uploading and use the same audited archive for browser automation
and a hosted draft. [itch.io HTML5 upload requirements](https://itch.io/docs/creators/html5).

The Android and iOS export adapters follow the platform packaging tools. Test installation and signing on reference devices with the project's credentials. [Android App Bundles](https://developer.android.com/guide/app-bundle), [Apple app distribution](https://developer.apple.com/documentation/xcode/distributing-your-app-for-beta-testing-and-releases/).

Named build profiles accept `android` (APK), `android-bundle` (AAB),
`ios` (Simulator app) and `ios-device` (IPA). The Android formats share the
Android cook profile, and both Apple targets use the iOS cook profile.
Android development exports package an
arm64 NativeActivity player, cooked content and license notices into a signed
APK. Set `ANDROID_HOME` and `ANDROID_NDK_HOME`, run `tools/build-android`, then
use `rgine export --target android --development`. The build creates a local
development signing key under the ignored `target/android-host` directory.
The APK uses a stable application ID derived from the project's save ID or
name unless `distribution.android_application_id` is set. The native player reads hashed assets
from the APK, advances fixed ticks, forwards wall-clock time and touch input,
handles surface lifecycle events, plays WAV cues through the native mixer, and
uses wgpu for rendering. Vulkan on device remains to be verified. The APK
requires Android API 26 because the pinned
native audio backend uses AAudio. A clean pinned Android host built with
`tools/build-android` can also export an aligned release APK. Set
`RGINE_ANDROID_KEYSTORE` to an absolute path outside the engine and game
checkouts and set `RGINE_ANDROID_KEY_ALIAS` and
`RGINE_ANDROID_STORE_PASSWORD` in the build environment. Set
`RGINE_ANDROID_KEY_PASSWORD` if the key has a separate password.
The exporter passes password environment variable names to platform tools.
It reports an unsigned APK when release signing is unconfigured. To keep
installing development updates with the same certificate across rebuilds,
point `RGINE_ANDROID_DEBUG_KEYSTORE` at a stable Android debug key.

`rgine export --target android-bundle` requires the release key and
`RGINE_ANDROID_BUNDLETOOL` pointing to a local `bundletool.jar`. It uses AAPT2
and signs the AAB with JDK tools. The APK stores its player
compressed and Android extracts it on installation, so any Build Tools version works. Set `distribution.android_target_sdk` to the required store or device
target. The defaults are 34 for the APK and 35 for the bundle. The AAB is a
store or bundletool input. Use `adb install -r path/to/build.apk` to update an installed
APK while retaining its local data.
An APK can only replace an installed app signed with the same certificate.
For Play-delivered upgrades, keep the app signing key used by Play consistent
with the installed build.

On macOS with Xcode, run `tools/build-ios`, then use `rgine export --target ios
--development`. The exporter checks that the Mach-O player was linked for iOS
Simulator and stages an app bundle with an executable, `Info.plist`, cooked
resources and notices at the bundle root. The package reports `ios-simulator`,
and the build manager lists it as a Simulator app. A local iOS Simulator run
installed, launched and presented a scene frame. An installed synthetic app
also restored and migrated a SQLite checkpoint across launches.

For an iPhone or iPad, run `rgine modules build --target ios --ios-device`
and `rgine export --target ios-device`. An engine-only player can be built
with `tools/build-ios --device`. Set `distribution.ios_bundle_id` and use an
Apple provisioning profile that permits it. Supply the absolute profile
path through `RGINE_IOS_PROVISIONING_PROFILE` and select the matching Keychain
identity through `RGINE_IOS_SIGNING_IDENTITY`. The exporter embeds the
provisioning profile, signs the staged app and writes `Game.ipa`. Use an
Apple tool to install the provisioned build on a device included by the
profile. Device installation and save upgrades remain verification gates.

```toml
[distribution]
android_application_id = "org.example.mygame"
ios_bundle_id = "org.example.mygame"
version = "1.0.0"
build_number = 1
android_target_sdk = 35
orientation = "landscape"
```

`distribution.orientation` is `dynamic`, `landscape` or `portrait` on Android and
iOS. Dynamic is the default and follows the device. Landscape allows both wide
sides. Set `orientation` in a scene file to override the project while that
scene is active. Browsers and desktop players ignore it, so keep the layout
usable in other shapes if the game also ships there, or limit the shape with a
[play area](#play-area).

Set `rotation_hint = true` to show the player how to turn the device when a scene
opens that needs the other orientation. The picture is a phone that turns between
two yellow arrows, so it needs no translation. It goes away when the device is
turned, after four seconds, or with a tap, which does not reach the game. The
setting is off by default, and a dynamic scene never shows the picture. Android
and iOS request the scene orientation and read how the device is held. Android
uses the accelerometer and iOS uses the device orientation. When a reading is
unavailable, the display shape at scene entry is the fallback. Browsers use the
page shape on devices whose main pointer is touch. The logic is in
[turn_hint.rs](../crates/host/src/turn_hint.rs) and
[turn-hint.js](../web/turn-hint.js), and `tools/test-touch-pages.mjs` checks the
browser.

#### Play area

A scene can keep a tall or square shape on a wider display, on every platform:

```json
"orientation": "portrait",
"play_area": {"max_aspect": [9, 16], "pattern": "wall-pattern", "pattern_size": 0.25}
```

`max_aspect` is the widest shape as width and height. A display that is not wider
gives the scene all its space. On a wider one the scene takes the full height in the
middle, and `pattern` fills both sides. The pattern is a PNG asset that repeats, so
draw it without seams. `pattern_size` is the height of one repetition as a part of
the display height. Without a pattern the sides stay black.

Cameras, `input.viewport`, `input.viewport_insets` and pointers all use the play
area as if it were the whole display. So does the HUD: `vw`, `vh`, `vmin`, `vmax`,
`env(safe-area-inset-*)` and media queries about width, height, aspect ratio and
orientation measure the play area. Replays give pointers in display pixels.

To keep part of the world clear of the HUD instead, use a
[camera area](#camera-areas).

Android players cover the whole display, including the area around a camera
cutout, and hide the system bars until the player swipes from an edge. The world
fills the window. Place controls inside `data-safe-area` to keep them clear of the
cutout, as in [the HUD rules](#ui-authoring).

Keep the application IDs, signing identity and `save_id` stable across
updates and increase the build number. The application version and build
number appear in native package metadata and error reports. Android records
early player startup failures in logcat under `Rgine`. Signing identities,
passwords and provisioning inputs stay in the local build environment.

Use one renderer boundary with two build-time profiles. **Portable** starts with static 3D mesh rendering, depth, UV-mapped PNG material atlases (RGM2), legacy vertex-colour meshes (RGM1), basic forward lighting, and 2D UI compositing for the standalone sample. It uses a conservative shader feature set and small memory budgets. **Advanced** can add higher-quality lighting, shadows, compute passes, and larger streaming budgets as benchmarks justify them. A portable build can omit advanced passes, shaders, and related assets. The exporter validates required features, cooks textures and assets for the target, and reports declared substitutes or incompatibilities. The preview displays the actual backend and feature profile. Start web delivery with an HTTPS static host, single-threaded baseline and feature detection. Set concrete browser and device floors after running standalone workloads.

The portable renderer batches movable entities that share a mesh and material into one instanced draw. It compacts visible instance transforms and uploads only changed contiguous ranges. Native and preview statistics report main-view mesh draw calls, visible instances, changed transform bytes, submitted triangles, and GPU payload sizes. [The generated instance-grid sample](../fixtures/instance-grid/README.md) exercises this path and records a [release Metal profile](../fixtures/instance-grid/report.md). The runtime also exposes a fixed-capacity `PresentationPool<T>` for short-lived, non-authoritative effects and feedback. Construction reserves slot and free-list storage; inserts reject on overflow, generation-checked handles prevent stale access, and stats report occupancy, high-water use, and rejected inserts. Pool operations do not grow their buffers. Gameplay outcomes stay in the simulation. Build portable 2D projects with the sprite/atlas and UI modules they use. [Standalone samples](design.md#standalone-test-portfolio).

Use the first-person interaction fixture to validate an optional portable object highlight. Evaluate a small mask pass and screen-space composite, resize its render target with the viewport, and measure it independently. Interaction state supplies the selected entity, and the renderer owns the highlight implementation. [Testing and profiling](verification.md).

### Native desktop players

Set `icon = "game/assets/icon.png"` beside the game's name in `game.toml` to
replace the engine icon in exports. The path is project-relative and must name
a static square PNG from 256 to 2048 pixels per side. When the project has no
icon, Rgine uses Small for favicons and native sizes below 64 pixels, and Big
for native sizes from 64 pixels and the Android adaptive foreground. Both
variants come from `assets/logo.svg`. To update `assets/logo-big.png`, render
the Big artwork at about 960 pixels tall and center it on a transparent
1024-pixel square. Static and ZIP web builds package the chosen PNG as
`favicon.png` with a content-specific link; live preview serves the same file.
macOS bundles include an
`AppIcon.icns`, iOS Simulator bundles include icon PNGs, and Android packages
declare an adaptive icon. Native desktop players set their window icon from
the package. Windows exports also include `Game.ico` for shortcuts; embedding
that icon in the exported executable is still open.

Android builds its icon from two layers and cuts it to the shape of the device.
Set both to control them:

```toml
icon_foreground = "game/assets/icon-foreground.png"
icon_background = "game/assets/icon-background.png"
```

Each layer is a square PNG from 432 to 2048 pixels, and both have the same size.
Follow [Android's grid](https://developer.android.com/develop/ui/views/launch/icon_design_adaptive):
devices show about the middle two thirds of a layer, 72 of its 108 dp, and use the
rest for motion. Keep the subject in the middle 66 dp, which no shape cuts.

| Settings | Android | Other targets |
| --- | --- | --- |
| `icon` | The icon fills the visible part of the foreground. The background is empty. | `icon` |
| `icon` and `icon_background` | The same foreground over the background | `icon` |
| `icon_foreground`, with or without `icon_background` | The layers | The visible part of the layers as one generated image |
| All three | The layers | `icon` |
| None | The engine icon on white | The engine icon |

Android paints black behind empty and transparent parts, so an `icon` with
transparency usually needs an `icon_background`.

`rgine preview-icons`, or the `icon_preview` tool, writes PNGs of 256 pixels to
`.rgine/captures`: the Android icon as a `circle`, a `square` and a `squircle`,
and `native`, the icon of the PC app. A sheet shows the four side by side. The
images are drawn from the packaged layers with whole-number math, so the same
project gives the same files on every computer. Device makers choose the final
shape and may add their own effects.

Run `tools/build-macos` on macOS, then `rgine export --target macos
--development` from a game project. For projects with optional physics worlds,
pass the feature list from `project_inspect` capabilities to the host builder.
The exporter stages a Mach-O player in `Contents/MacOS` and a digest index,
cooked resources and notices in `Contents/Resources`. The player resolves
content relative to the executable and uses the native streamed bundle reader.
Use `--probe-ticks N` on the bundled executable for a headless startup check
or `--window-frames N` for a bounded presentation smoke test.
The headless probe accepts `--data-dir PATH` to isolate save tests.
[Apple application bundle layout](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFBundles/BundleTypes/BundleTypes.html).

Run `tools/build-linux` on Linux, then `rgine export --target linux
--development`. The export folder contains `bin/rgine-player` and
`share/rgine` with cooked resources, the digest index and notices. On another
OS, point `--host` at a prebuilt Linux host directory. The exporter checks that
the binary header names a supported ELF architecture and reports that
architecture. Linux presentation uses Vulkan. The first player uses X11,
including XWayland where installed. Building needs the ALSA and udev
development packages, and the player loads `libudev.so.1` to find
controllers. [Winit Linux backend features](https://docs.rs/winit/latest/winit/#cargo-features).

Run `tools/build-windows` on Windows, then `rgine export --target windows
--development`. The package holds `bin/rgine-player.exe` and `share/rgine`.
Other hosts can use `--host` with a prebuilt Windows player. The exporter
checks the PE architecture. The Windows player tries Vulkan first and uses
Direct3D 12 as a fallback.

The player opens a resizable window, runs fixed ticks, and accepts keyboard
movement and actions through the player's [input mapping](#rebindable-controls),
pointer input and connected controllers. As in the browser, a `data-capture`
button captures the mouse, and so does a click on the scene when the project
has an `interact` action. That click waits for the button while one is visible,
and does nothing in a scene with [`free_mouse`](#pointers-in-the-scene),
and the mouse is released when an element with `data-capture` or `data-release` appears. A right click also captures it
unless a control uses that button. Escape releases capture. It attempts native WAV output. The current player presents world
geometry, sprites and localized HUDs. Tab and Shift+Tab move focus across
visible HUD buttons, Enter and Space activate them, and Escape clears the
selection. Web canvas HUDs expose matching HTML buttons for keyboard and
assistive input. When a project declares `save_id`, the player restores
and writes a versioned SQLite checkpoint in the platform app data directory.
The save file name is a stable digest of the game-owned ID. Writes replace the
complete payload transactionally; an unsupported or invalid record prevents
startup without overwriting it. Installed save upgrade and hardware input,
audio and accessibility coverage remain verification gates.

Desktop, iOS and Android players share one simulation loop in
`crates/host/src/native_host.rs`. It keeps 60 simulation ticks per second
when the display is slower by running up to four ticks before a frame, and
drops any time beyond that. Losing focus, moving to the background or closing
the game steps a `suspend` event immediately and stores the checkpoint the
script returns. If content is still loading, the event waits for the next tick.
`resume` is sent only after a `suspend`. Installed-device
checks of this behavior on iOS and Android remain open.

Native players read controllers with the project's `[input]` bindings, or the
engine defaults without that table. `crates/render/src/native_gamepads.rs` reports every
controller with the browser's button and axis numbers.

| Platform | Source | Controllers |
| --- | --- | --- |
| Linux, macOS, Windows | [gilrs](https://docs.rs/gilrs) with the SDL mapping database | Known controllers use the standard layout. Others are raw joysticks |
| iOS | GameController framework | Extended gamepads |
| Android | The activity's key and motion events | Devices that the system lists as a gamepad or joystick |

As in the browser, a controller that appears with a button held must release
it before the button acts. Losing focus and the error window release every
control. Raw joystick button numbers come from the system driver, so they
differ from the browser's numbers for the same device. No physical controller
has been tested on any of these systems.

Set `max_uncompressed_bytes` under the desktop target budget to cap the
staged package size. Release export requires a clean pinned checkout and a matching player
receipt. The macOS exporter signs the complete staged `.app` locally with an
ad hoc signature after writing its resources, then verifies the seal before
publishing. For a release export, set `RGINE_MACOS_SIGNING_IDENTITY` to use a
Developer ID identity in Keychain with hardened runtime signing. Notarization
is an Apple distribution step. The export report
states `signature` as `adhoc`, or null when the export ran on a host without
`codesign` and the bundle is unsigned. Developer ID signing,
notarization, and an OS and architecture
support matrix are separate release gates.

### Closed platforms

Status **Host interfaces implemented, GPU interface and ports open** · Port to a console only after an agreement with its vendor.

A console port lives in a private repository pinned to an engine commit, because platform SDKs are available only under agreement with each vendor. It depends on the `rgine-host` crate and implements the interfaces in `crates/host/src/platform.rs`. The crate holds the simulation loop, HUD layout, controls menu, save rules and error window, and contains no window, GPU, audio device, controller or database library.

| Interface | The platform provides | The engine provides |
| --- | --- | --- |
| `Graphics` | Drawing a committed session and a placed HUD, and a new renderer after a failure | When to draw, HUD layout, and the error window |
| `Platform` for the window | Surface size, safe insets, display scale, a clock and the wait for the next frame | Fixed ticks and catch-up after a slow frame |
| `Platform` for input | Keys, pointers, touches and controllers with the browser's numbers | Mapping, players and the controls menu |
| `AudioSink` | A sound output. `AudioMixer` mixes into plain samples for a system that only takes a stream | Which cues, spatial voices and music play on each tick |
| `Storage` and `SaveSlots` | Named records that are durable when `replace` or `finish` returns. `replace_later` may leave the write to another thread, and by default does not | Save versions, checkpoint timing and preserving a save that the game rejects |
| `Event` for the lifecycle | `Suspend`, `Resume` and `Quit` | Saving before the next event is read |

`rgine_host::player::run` drives a system that the engine polls. Desktop windows and phones call the application instead, so their players use the same interfaces for graphics, audio and storage around their own event loop. The `sqlite` feature adds the file storage of those players. Turn it off with `default-features = false`.

The [mock console](../crates/host/tests/console.rs) implements every interface in memory, and an acceptance case checks the dependency list. Neither shows that a real console toolchain can build the engine.

- **Toolchain.** The port needs a Rust standard library with threads and clocks. The asset hash includes optional C and assembly code, which its `pure` feature replaces.
- **GPU.** `Graphics` works on whole frames, so a port today has to supply its own renderer. wgpu does not document a console backend. The engine's renderer should reach the GPU through an engine-owned interface, so a console backend can replace wgpu without repeating the render passes. Design it after the renderer is split into passes for [view styles](#view-styles).
- **Shaders.** All shaders must be compilable at build time. No tool does this yet.
- **Scripts.** They stay interpreted, with no native code generation at runtime.

### Rendering tiers

Status **Implemented with verification pending** for the production lighting paths. Consoles remain planned.

```toml
tier = "standard"   # the lowest tier the game runs on, "portable" if absent
```

| Tier | Device requirements | Export targets | Lighting and composition |
| --- | --- | --- | --- |
| `portable` | The limits of WebGL2 | All | Baked lightmaps, diffuse and reflection probes, unshadowed local lights, and SDR post-processing |
| `standard` | Compute shaders and wgpu's downlevel limits. In a browser, WebGPU | All. A web build needs WebGPU | Portable lighting, one shadowed local light, and HDR composition where the adapter supports it |
| `advanced` | Compute shaders and wgpu's default limits | macOS, Linux and Windows | Up to three shadowed local lights and optional first-bounce irradiance from authored surfaces, with the same HDR capability check |

- **Selection.** A player draws on the best tier that its device and platform have. The renderer requests the limits of that tier and no more, so a game cannot come to depend on the computer it was made on. OpenGL devices always use `portable`.
- **Weaker devices.** Below the game's tier the player shows `RG-GRAPHICS` with the tier it needs, and does not start.
- **Exports.** `cook`, `export`, named builds and MCP jobs refuse a target that cannot reach the game's tier, before they write anything. The browser preview of an `advanced` game still runs, on `standard`, and logs a warning.
- **Reports.** `rgine validate` shows the game's tier, and captures, profiles, error reports and the browser's `render_stats` show the one in use as `renderingTier`. MCP capabilities list the highest tier of each export target.
- **Comparing.** Use `rgine capture --tier portable` or `rgine profile --render --tier portable` to select the portable renderer. Both accept `--scene ID`. Changing the project tier during a live preview needs a restart.

The engine keeps ownership of render passes. A tier describes the device, and a [view style](#view-styles) the look.

### View styles

Status **Partly implemented** · One game must be able to mix pixel-perfect and realistic scenes, which is a developer [requirement](design.md#requirements). Setting the style on each camera is our design decision and can change. Styles, several cameras, composition, pipelines on demand and packaging work. Runs on Metal, Windows, mobile and a WebGPU device with a GPU are open in [M2.34](checklist.md).

| Style | Rendering |
| --- | --- |
| Pixel-perfect | Draws to its own low-resolution target and scales by whole numbers with nearest sampling. Uses no filter or anti-aliasing after that |
| Realistic | Draws at the display resolution with the lighting configured by its scene |

A scene sets a default for its cameras with `view_style`. Without one it uses the project's optional [`[pixel]` grid](#pixel-grid-touch-controls-and-scripted-3d), and otherwise the realistic style.

```json
"view_style": {"kind":"pixel", "width":256, "height":224, "lock":"expand"},
"cameras": [
  {"id":"backdrop", "view_style":{"kind":"realistic"}, "pose":[0,4,8,0,-26]},
  {"id":"board", "main":true, "world":false}
]
```

A scene without `cameras` has one main camera that fills the display. A scene can list up to eight:

| Field | Meaning |
| --- | --- |
| `id` | Unique in the scene. The script moves the camera by this name |
| `main` | The camera that follows the player or the script's `camera`. It draws sprites, tiles and particles, and sets `event.viewport` and pointer coordinates. The first camera is the main one if none is marked |
| `view_style` | `{"kind":"pixel","width":W,"height":H,"lock":L}` or `{"kind":"realistic"}`. Replaces the scene's style. `lock` works as in the [pixel grid](#pixel-grid-touch-controls-and-scripted-3d) |
| `area` | Left, top, width and height as fractions of the display. Defaults to all of it |
| `pose` | World x, y, z, yaw and pitch in degrees. A camera without one looks where the main camera does |
| `vertical_fov` | Defaults to the scene's. `min_horizontal_fov` applies to the main camera only |
| `orthographic_height` | Makes the camera orthographic. The value is the height of its view in world units. Excludes `vertical_fov` |
| `fit` | Keeps a box or a rectangle inside an element of the HUD. See [camera areas](#camera-areas) |
| `world` | `false` on the main camera skips the 3D world, so the cameras behind show wherever it has no sprite |

A script moves the other cameras with `cameras: #{backdrop: [x, y, z, yaw, pitch]}` in its result. In a scene with a `view` function, that function returns it. The main camera still uses `camera`.

- **Why the camera.** It owns what the style changes: projection, target resolution, scaling and passes. A scene-only setting could not show a pixel-art minimap or a 3D backdrop behind pixel art. A per-material setting is too fine, because the grid applies to a whole view.
- **Composition.** Cameras draw in list order, each over the ones before, and the HUD draws last. Adding a camera does not change the pixels rendered by another one.
- **Resources.** Each camera has its own colour, depth and reflection targets. They are created with the scene and released when it ends. `gpuTargetBytes` in the browser's resource counters is their total. Shadow maps belong to the scene and are drawn once for all cameras. Every extra camera that draws the world submits its geometry again. The pipelines for solid geometry, water and the sky are created when a scene first draws with them. They then stay, so a later visit does not compile them again. Sprites and composition always have theirs.
- **Packaging.** The prebuilt player contains only the shaders for sprites, composition and the HUD. The cook step adds those for solid geometry, outlines, water, the sky and view effects as data files, when a camera of a shipped scene draws with them. The choice follows the content, because both styles share the geometry shader: a pixel-perfect game made of sprites ships none of them. One with 3D models ships `solid` and `outline`, because any script can highlight an entity. The command line tools contain them all, to draw projects that are not cooked.
- **Tiers.** A [rendering tier](#rendering-tiers) describes what a device or build can do. The view style describes what the author wants. On a weaker target a realistic view uses fallbacks within its own style and never becomes pixel art. A pixel-perfect view looks the same on every tier.

[Two Views](../fixtures/views/README.md) shows a pixel-perfect map over a realistic scene, and pixel sprites over a realistic backdrop.

### Camera areas

A HUD can say where the important things of a game appear, and a camera can keep a
part of the world there. Mark any element with `data-camera-area` and a name. Lay it
out with the rest of the HUD, for example as the part of a flex column that takes the
remaining space:

```html
<div class="orders">...</div>
<div style="flex:1;align-self:stretch" data-camera-area="board"></div>
<div class="tools">...</div>
```

A camera of the scene names the area and what to fit in it:

```json
"cameras": [
  {"id":"main", "main":true, "vertical_fov":34,
   "fit": {"area":"board", "box":{"center":[0,1.4,0], "size":[12,2.8,15]}}}
]
```

The whole box stays inside the element and is as large as possible, on every screen
shape, HUD scale and safe area. It is centered in the direction with room to spare.
What surrounds the box still shows behind the HUD.

| Camera | What the fit changes |
| --- | --- |
| Perspective | Only its position. Yaw, pitch and field of view stay |
| Orthographic | Its position and the height of its view. It keeps its distance, unless the box would start behind it |
| Sprites, with `"rect":[left, top, width, height]` in place of `box` | Moves and scales the sprites, tiles, particles and 2D lights of the main camera together. On a pixel grid the scale is a whole number whenever the rectangle fits at its own size |

- **Direction.** The scene, the script's `camera` or the camera's `pose` still sets yaw and pitch. The fit replaces the position.
- **Hidden areas.** An element that is hidden or has no size does not count. The camera then keeps the last place of the area, so it does not move when a panel covers the game. Until the HUD first shows the area, the camera uses its whole view inside the safe area. If two visible elements share a name, the first one counts. A new scene starts without areas.
- **Smooth layouts.** The camera follows the element at once. Give parts of the HUD that come and go a fixed size, such as the order cards of a shop, or the game moves with them.
- **Changing the box.** A module sends `CommandV1::FitCamera` in every tick in which a camera should fit something else than the scene says. The camera needs a `fit` in the scene.
- **Pointers.** `PointerV1::ray` is the line into the world below a pointer, and `RayV1::at_height` finds where it meets the ground. `PointerV1::sprite` is the same place in sprite coordinates. Use them to find what the player touched, because the position of a fitted camera depends on the screen.
- **Replays.** `camera_areas` in an input gives the areas by name as left, top, width and height, in fractions of the display. Without it a replay fits the whole view. Rules should not depend on the camera in any other way than through pointers.
- **Checks.** Replays and the live preview report a camera whose area is not in the HUD of its scene. `rgine validate` does so for the entry scene.

The calculation is in [camera_fit.rs](../crates/runtime/src/camera_fit.rs), apart from
the session, so that other camera features can use it. `tools/test-camera-area.mjs`
checks the browser.

### Sprite contract

A scene names its default PNG sheet in `atlas` and can add up to 15 more
in `sprite_atlases`, for example `"atlas":"tiles","sprite_atlases":["actors"]`.
Each ID refers to a distinct asset entry in `game.toml`. The scene requires
all of them while active and counts each against its GPU budget. Static
sheets may be up to 2048 × 2048. The cooker keeps the original coordinate
grid of each sheet when resizing. The optional browser BC3 upload applies
to the default atlas. Additional sheets use the portable PNG path.

Set `sprite_filter = "linear"` on an asset to interpolate neighbouring
texels when scaling up or down. The default is `"nearest"`. Pad regions
on a linearly filtered sheet to keep colours from crossing tile edges.

Return up to 4096 sprites from `update`, or from `view` in a scene with a
separate view function. A rectangle gives integer source x, y, width and
height, then destination x and y. The source must fit its sheet. A map
wraps the same rectangle in `rect` and adds optional fields.

```rhai
#{state:s, sprite_camera:[32,0], sprites:[
    [0,0,16,16,32,0],
    #{rect:[0,0,16,16,40,8], atlas:"actors", pivot:[8,16],
      scale:[2,1], rotation:15, flip:[true,false],
      tint:[1,0.75,0.5], opacity:0.8}
]}
```

- `atlas` defaults to the scene's main sheet, which also supplies tiles and particles.
- `flip` reverses the source horizontally and vertically. Both start false.
- `scale` starts at `[1,1]`. Each factor must be positive and at most 4096.
  Apply scale first and then clockwise `rotation` in degrees, initially zero.
  Both keep the same `pivot` fixed. Its coordinates are unscaled pixels from
  the top left, defaulting to the centre, each within ±65536.
- `tint` multiplies linear RGB and `opacity` multiplies alpha. Each channel
  ranges from zero to one and defaults to one. The GPU receives eight bits
  per channel. The lit shader applies the tint before lighting.
- `sprite_camera` is the top left of the sprite view in whole logical
  pixels. It defaults to `[0,0]` each frame. Moving right by one moves the
  sprites left by one. The tilemap has its own `tilemap_offset`. Particles,
  HUDs and 3D camera poses keep their existing coordinates.

The main camera draws sprites in list order between background tiles and
particles. Consecutive quads that use the same sheet and lighting mode
share a draw call. The browser reports `spriteDrawCalls` for this whole
batch, including tiles and particles. Pixel-perfect cameras transform and
blend on their logical grid before nearest enlargement.

### Realistic materials

Status **Implemented with verification pending** for surface maps, HDR, local shadows, and baked lighting. The atlas remains available for scenes and sections that use it.

RGM3 starts with `RGM3`, a little-endian `u32` section count (1–4096), and one `(material ID: u32, triangle count: u32)` pair per section. Sections are consecutive and nonempty. Their triangle vertices follow as 15 little-endian `f32` values for position XYZ, linear RGB, UV, normal XYZ, and tangent XYZW with handedness ±1. The loader rejects truncated tables, mismatched payload lengths, non-finite values and invalid normals or tangents. CPU residency charges the decoded vertex arrays and 12 bytes per section for its material ID and two 32-bit vertex offsets. Blender and FBX import emit this layout. Choose each section's surface in the scene or a prefab.

Set up to 32 named surfaces under `scene.graphics.surfaces`, then assign them with an entity's `components.mesh_materials`, for example `{"1":"stone","2":"trim"}`. RGM1 and RGM2 use section ID zero. Surface fields include `base_color`, `roughness`, `metallic`, `normal_strength` and `emissive`. The `base_color_texture` and `emissive_texture` PNGs are sRGB. `normal_texture` is tangent-space RGB, `metallic_roughness_texture` uses green for roughness and blue for metallic, and `occlusion_texture` uses red. The same registered PNG can supply both metallic-roughness and occlusion. RGM3 provides the tangent basis. The renderer can derive it from screen-space UV gradients for RGM2. Texture layers are deduplicated within each color space and resized to shared dimensions up to `graphics.texture_edge` (256 by default, 16–512 allowed). Mipmapped layer bytes count toward the scene's GPU asset budget.

### Baked lighting and post-processing

`graphics.light_probes` takes up to eight positions with a radius and linear `upper` and `lower` hemisphere colors. An optional `bounce` gives a surface normal and albedo. With `dynamic_bounce` on the advanced tier, current sun and local lights add a diffuse first-bounce approximation through these authored surfaces. Up to four `reflection_probes` add localized, roughness-filtered specular light from registered equirectangular sRGB PNGs.

Set `lightmap` on a mesh surface to use a linear irradiance PNG sampled at the mesh UVs. `lightmap_strength` blends away the runtime sun and ambient terms and scales the baked contribution. Probes and local lights still contribute. Bake a static unskinned receiver that has non-overlapping UVs with `rgine bake-lightmap --scene SCENE --entity ENTITY --size 128` or `lightmap_bake` through MCP. The baker rasterizes ambient and direct sun, tests occluder boxes, and dilates chart edges. A receiver without vertex normals needs
counter-clockwise triangles, seen from its lit side. It writes a content-addressed PNG under `.rgine/cache`. Copy the selected result into the project, register it in `game.toml` and bind it to the desired surface.

`graphics.post` controls `hdr`, `tone_mapping` (`aces`, `reinhard` or `none`), exposure in stops, saturation, vignette and bloom. The compositor grades world color before drawing the HUD. Standard and advanced tiers use a linear `Rgba16Float` target when the adapter can render, blend and filter it. Other configurations grade the available SDR color. Bloom uses highlights above linear white, which requires the float target. Render reports expose `hdrActive`, `dynamicBounce` and local shadow face counts.

### Rendering authoring and planned capabilities

The engine owns render pass scheduling, GPU resource lifetimes, and backend
fallbacks. Games describe scene lighting, materials, effects and quality in
versioned data. The CLI and MCP validate and edit the same data, and preview
reports applied configuration and actual backend capabilities. Games can
trigger effects through runtime commands. Pipeline scripts and visual graph
editors are outside this contract.

- [Tilemaps](#tilemaps) use the scene atlas, ordered layers and bounded chunk
  updates. [2D lighting](#2d-lighting) applies through scene and layer settings.
- Author directional lights, [local lights](#point-and-spot-lights), and
  [baked lighting and post-processing](#baked-lighting-and-post-processing)
  in typed scene data. Choose further effects and upscaling against pilot
  measurements and platform budgets.
- [Cull geometry behind authored opaque boxes](#mesh-level-of-detail) and
  batch compatible static geometry and shared mesh instances. Measure their
  costs and compare captures across tiers.
- [Particle emitters](#particle-emitters) have typed configuration, Rust
  triggers, bounded fixed-tick simulation, and authored color, opacity, size
  and spin. Standard and advanced tiers can expand the sprites on the GPU.

### Export size budget

Set a positive `max_uncompressed_bytes` under `[budgets.web]` in
`game.toml` to cap the total size of a web export. Both the static directory
and itch.io ZIP check the sum of staged file lengths, including host files,
notices, the manifest and deduplicated content. The exporter measures the
package before starting ZIP compression or publishing the directory. The total
may equal the limit. An over-budget export reports the actual and allowed bytes
and removes temporary staging.

CLI and MCP export results report `uncompressedBytes` and, when configured,
`maxUncompressedBytes`. The cooked manifest omits the authoring budget.
Itch.io package limits also apply.

Native exports enforce the same field under `[budgets.linux]`, `macos`,
`windows`, `ios` and `android`. They count every staged file, including the
player. Android counts the files before they are packed into the APK.

### Performance budgets

Limit one replay scenario on one desktop system in `game.toml`:

```toml
[budgets.linux.performance.combat]
max_update_p95_us = 2000
max_render_submit_p95_us = 1500
max_gpu_p95_ms = 8
max_triangles = 200000
max_mesh_draw_calls = 300
max_live_particles = 1024
max_particle_update_p95_us = 100
max_module_update_p95_us = 500
```

Every field is optional, and each applies to the frames measured after the
warmup. `rgine profile --scenario combat --check` uses the limits of the
system it runs on. It writes the report and then fails if a limit was missed
or not measured. Limits on render submission, GPU time, triangles and draw calls
need `--render` and a graphics adapter, and the GPU limit also needs timestamps.

Without `--check`, and in MCP profiles, the report's `performance` field lists
each limit with its measurement. `passed` is null when a limit was not measured.
Times depend on the computer, so set them for one reference computer and use a
release build of the CLI. Counts of triangles, draw calls and particles are
the same on every run.

Web, iOS and Android reject performance limits, because `rgine profile` does
not run there.

## Project, scenes, and UI

Use `game.toml` for entry scene, modules, and target profiles. Commit `rgine.lock` beside it to pin the engine repository and its version, or a full commit object ID for engine development. Use formatted JSON for scenes and prefabs so edits are reviewable and the schema can be validated. Keep original assets and editable scripts/UI in the project. Give entities, scenes, assets, and prefab instances stable IDs. Engine-generated metadata records version and source provenance. Field additions and changes use explicit schema versions and migrations.

Asset import settings and platform profiles are source-controlled. The [cooker](#project-profiles) prepares PNG, optional KTX2 textures, and PCM WAV audio. ASTC/ETC2, additional BC formats and Basis transcoding remain planned.

Support game-defined, versioned data sets such as puzzle levels and balance tables alongside scenes. Load and validate them per revision, index by stable ID, and report references and field errors through the shared project commands. Keep gameplay rules and schema declarations in the game module. The test runner can iterate a catalog or run one configured scenario with the same data snapshot as a preview or release build.

Each scene declares a tree of named entities, reusable prefab instances, component values, required asset references, optional streamed references, and camera, lighting, and environment settings. A scene can be prepared off the simulation thread where the platform supports it. The runtime activates it after required dependencies are ready. Explicit load, replace, and unload operations support future additive scene composition under the same identity model. Failed preparation leaves the current scene active.

### Recommended project layout

New games and ports should keep authored files in one folder, `game/`, and group them by type inside it. That level separates them from builds, exports and caches. This is a recommendation, and the engine does not enforce it. It accepts any project-relative path with `/` separators outside `.rgine/`. Only `game.toml` and `rgine.lock` have fixed places at the project root.

```text
game.toml
rgine.lock
game/              authored files, in version control
  scenes/          scene JSON
  prefabs/         prefab JSON
  scripts/         Rhai scripts
  ui/              HUD HTML
  data/            game data sets
  tests/           replay scenarios
  assets/
    textures/      material images
    sprites/       sprite atlases and tilesets
    models/        RGM meshes, including virtual paths from model import
    audio/         WAV clips
    fonts/         game fonts
  source/          editable originals such as .blend files
.rgine/            caches, previews and other generated files
builds/            versioned packages, organized by platform
```

The [Rgine Gallery](../samples/gallery/README.md) uses this layout with one folder per sample.

- Published packages use the [game build defaults](#game-builds). Check any custom export path with `rgine validate` and the export report's `warnings` field.
- Create a folder only when it has files. Large games can group by feature inside these folders, such as `game/scenes/town/` and `game/scripts/town/`.
- A project with several small games can give each one a folder that repeats these types, such as `game/puzzle/scenes/`. Put files that more than one game uses in `game/shared/`.
- Paths appear in `game.toml` and in the `script` field of each scene. They are relative to the project root, not to the file that contains them.
- Scene, prefab, asset and scenario IDs come from `game.toml` and do not depend on the path. When a file moves, its path changes and its ID stays.
- `game/data/` reserves a place for a planned feature. The engine has no loader for separate data files yet. Keep scene data in the scene's `data` field.

#### Creating and moving files

`rgine new FOLDER` writes a small working project in this layout, with one scene, script, HUD and replay. It never replaces a file. Run `rgine link` afterwards to pin the engine.

```sh
rgine new ../my-game --name "My Game"
rgine --project ../my-game create scene town
rgine --project ../my-game create hud town
rgine --project ../my-game create prefab crate
rgine --project ../my-game create script game/scripts/town/logic.rhai --scene town
rgine --project ../my-game move game/scenes/town.json game/scenes/coast/
```

| Command | Batch change | Default path |
| --- | --- | --- |
| `create scene ID` | `create_scene` | `game/scenes/ID.json` and `game/scripts/ID.rhai` |
| `create script PATH --scene ID` | `create_script` | None. The scene switches to the new script and the old file stays on disk |
| `create prefab ID` | `create_prefab` | `game/prefabs/ID.json` |
| `create hud SCENE` | `create_hud` | `game/ui/SCENE.html`, registered as `ui-SCENE` |
| `move FROM TO` | `move_file` | None. End `TO` with `/` to keep the file name |

- In a project with no registered file under `game/`, the default is the project root. Pass `--path` to choose another place, and `--script` to choose or share a scene's script.
- `move` accepts any file registered in `game.toml` or used as a scene's script, including images, meshes and sounds. It updates `game.toml` and the `script` field of the scenes that use the file, and keeps comments and formatting. It keeps the extension and refuses an occupied path.
- Add `--plan` to see the result without writing. Both commands create missing folders and use the same [recoverable transaction](mcp.md#editing-several-files-together) as other edits. Moves in a batch run after its other changes.
- To add an image, mesh or sound, copy the file into the project and register it under `[assets]`.
- Moving a Blender or FBX source runs its conversion again, so it needs Blender.

### Scene transforms and lighting

In version 1 a child stores a local translation. Loading resolves the parent chain into world positions once, including forward references. The renderer, collision checks, camera targeting and script target data use those world positions. The authored JSON remains local. Static anchors can nest, and a movable visual can be a leaf. Poses supplied by scripts are absolute. Movable parents, cycles and missing parents fail validation. Inherited rotation, scale and animation are future work.

The scene's top-level `ambient` sets the linear RGB background. Optional `lighting` controls the 3D geometry pass. By default the renderer multiplies vertex colour by ambient plus directional diffuse light, using two-sided flat face normals. RGB components are in [0,1]. The nonzero direction points toward the light in world space. The default ambient multiplier is white and sunlight is black. Optional `sky` sets the top and horizon linear RGB colours for a view-dependent gradient with a directional sun highlight. Without it the renderer skips the sky pass, clears the main view to the background colour and uses that colour for the water's environment. Set `sky_image` to a PNG asset with an equirectangular panorama to draw it in place of the gradient and sun highlight. Its centre faces -z and its right half turns toward +x. The scene still needs `sky`, which colours fog and reflections. An image larger than the device's texture limit falls back to the gradient, so keep it within 2048 pixels per side for WebGL2. Optional `fog` gives start and end distances in world units. Geometry blends toward the horizon colour as it reaches the fog end distance. Sprites and HTML are unaffected.

The [meadow scene](../samples/gallery/game/verdant-walk/scenes/meadow.json) enables three independent lighting features.

- `lighting.shadows` specifies a fixed orthographic sun camera. Set `center` in world coordinates, `radius` to half the map width (0.01 to 1,000,000), `resolution` to a power of two from 128 to 4096 and `strength` to a value in [0,1]. The device texture limit caps resolution. One depth pass uses current actor poses, foliage wind and leaf cutouts. Water and falling sheets do not cast. Main, reflected and water views share the depth texture and four filtered comparisons. Shadows fade at the volume edges. Omitting the settings, setting zero strength or disabling sunlight skips the pass and leaves a one-texel placeholder.
- `components.pbr` on solid meshes or coloured boxes switches to GGX metal/roughness lighting. Specify `roughness` and optionally `metallic` and `relief` (both default to zero). All three range from zero to one and use eight bits each. Relief estimates a normal perturbation from albedo gradients. Ambient specular uses the sky gradient. This first version supports neither normal maps nor filtered environment probes.
- Scene-level `atmosphere` requires `sky`. Set `scattering` and `clouds` independently in [0,1]. The sky and water evaluate the same approximation for single scattering and the same drifting plane of procedural clouds using simulation time. Setting both to zero preserves the gradient and sun without atmospheric effects.

A scene can name one PNG `material_atlas`. RGM2 coordinates select texels and vertex RGB applies a linear tint. RGM1 geometry and generated boxes keep vertex colour alone. `material_mips` requests 0–8 extra levels, default 0. The renderer stops when either dimension cannot be halved evenly. Downsampling averages alpha and weights linear RGB by alpha. `material_filter` is `linear` by default. `nearest` keeps hard texel edges under magnification and leaves minification filtered. Atlas authors must inset UVs by at least half a texel at the coarsest sampled level to prevent tile bleed.

The `foliage` material uses alpha cutouts. Scene `foliage_wind` controls lateral motion in world units and defaults to zero. Static `cascade` meshes use U across the sheet and V increasing in travel time. Static `water` meshes use linear vertex tint for pool colour. Setting `water_reflection_y` enables a single horizontal reflection plane shared by the scene. A mirrored camera renders geometry above that plane at half width and height, excluding the water and UI. Surface waves perturb projected coordinates and the shader uses the sky where reflected geometry is absent. The extra colour and depth targets exist only when the plane is enabled and water geometry or a [game material](#game-material-shaders) that calls `scene_reflection` is in the scene.

Give a `water` mesh a `water` component to replace that reflective surface with an unlit, translucent pattern. Two layers of noise drift by `flow` and select from three linear `colors`. `noise` is `cellular` by default, which looks like ripples. `value` uses three octaves of smoothed random values, at `cells`, half and a quarter of that density with weights 0.125, 0.25 and 0.5, and suits a slow boil. `opacity` blends the result over the solid scene. `cells` sets noise density per surface unit, `contrast` narrows the highlights, `steps` divides the gradient into bands and `pixels` snaps the pattern to square blocks. Mesh coordinates times `size` give the surface units, so a vertical sheet can flow down. RGM1 meshes use world X and Z. Surfaces draw from the farthest centre to the nearest and receive fog. They take no lights, shadows or reflections and stay out of the reflection pass. A scene can use eight distinct patterns.

```json
{"id":"river","position":[0,0,0],"components":{"asset":"river","material":"water",
 "water":{"colors":[[0.01,0.06,0.16],[0.0,0.27,0.53],[0.0,0.78,1.0]],"opacity":0.7,
          "size":[60,46],"cells":1.3,"flow":[[-0.25,0.1],[-0.75,-0.1]],"contrast":2,"steps":3,"pixels":10}}}
```

Scene `view_volumes` lists boxes that change the finished world image while the camera is inside one, such as deep water. Each has a `center`, `size` and `yaw` in degrees, with an optional linear `tint`, a `hue_shift` in degrees and a `blur` that grows between two distances. Blur `radius` is in pixels on a view 1080 pixels high. The first matching volume applies and the HUD stays unaffected. The extra colour and depth targets exist only while a volume is active.

```json
"view_volumes":[{"center":[0,-2,0],"size":[20,4,20],"tint":[0.01,0.3,0.6],
                 "blur":{"start":1,"end":3,"radius":8}}]
```

#### Object outlines

A script outlines entities by returning their IDs in `highlight`. The line lasts for that tick, so return the list on every tick while they should stand out, and leave it out to end the effect.

```rhai
#{state: s, highlight: ["chest", "chest_lid"]}
```

Without other settings the line is white and two pixels wide. The optional scene `outline` changes it:

```json
"outline":{"color":[1,0.85,0],"width":2,"fill":[1,0.54,0],"fill_opacity":0.2}
```

- `color` and `fill` are linear RGB. `fill_opacity` in [0,1] blends `fill` over the entities and defaults to 0. A `width` of 0 leaves only the fill.
- `width` is in pixels on a view 1080 pixels high, up to 32. It scales with the view and is never thinner than one pixel. In a pixel-perfect camera it is a whole number of logical pixels.
- Static and movable meshes, skinned meshes and coloured boxes work, with their level of detail, pose and foliage cutouts. Water, an entity without a mesh or box, and an unknown ID are script errors. One tick can name 64 entities.
- The outline follows the visible part of an entity, so it does not show through walls. Highlighted entities that touch on screen share one line around both.
- It draws in each camera that shows the world, after `view_volumes` and before the HUD. `highlight` belongs to one screen, so a scene with a `view` function returns it from `view`.

The highlighted entities draw again into a one-byte mask against the finished depth. Two passes measure the exact distance to the mask, along rows and then columns, and process only the part of the screen that the entities cover. A frame without a visible highlight runs none of these passes. The two mask images take two bytes per pixel, are created by the first highlight and stay until the scene changes. A scene with `outline` compiles the shaders as it loads. Without it, the first highlight compiles them.

#### Game material shaders

A game's custom WGSL files, parameter defaults and per-entity overrides live
in its project. The engine's `material.rs`, `materials.rs` and `material.wgsl`
implement the schema, renderer and shared shader inputs. Built-in solid, water,
sky and outline shaders remain engine
defaults and are packaged only when a shipped scene uses them.

A game can draw a static or rigid movable mesh with its own WGSL shader.
The engine supplies the inputs and keeps ownership of passes, depth, draw
order and color encoding. Register the material under `[materials]` in
`game.toml`.

```toml
[materials.pool]
shader = "shaders/pool.wgsl"
reads_scene = true        # copy the image behind the surface, default false
blend = "opaque"          # or "alpha", default "opaque"

[materials.pool.params]   # every parameter with its default
tint = [0.2, 0.7, 0.9]
hue = 0.0
```

An entity binds the material and can override parameter defaults.

```json
{"id":"pool","position":[0,0,0],"components":{"asset":"pool",
 "custom_material":{"id":"pool","params":{"tint":[0.1,0.5,0.6]}}}}
```

The shader defines one function returning linear RGB and opacity. Opacity
applies to materials using `alpha`.

```wgsl
fn material(surface: Surface) -> vec4<f32> {
    return vec4<f32>(scene_color(surface.pixel) * params.tint, 1.);
}
```

| Name | Contents |
| --- | --- |
| `surface.position`, `surface.normal` | World position, and the flat unit normal that faces the camera |
| `surface.color`, `surface.uv` | Vertex colour in linear RGB and mesh coordinates. RGM1 meshes have zero coordinates |
| `surface.pixel` | Position in the camera's image in pixels, from the top left |
| `params.NAME` | A declared parameter as `f32`, `vec2<f32>`, `vec3<f32>` or `vec4<f32>`, by the length of its default |
| `frame.time`, `frame.camera`, `frame.height` | Simulation time in seconds, world position of the camera, and height of its image in pixels |
| `frame.ambient`, `frame.sunlight`, `frame.sun_direction` | The scene's `lighting`. The direction points toward the light |
| `frame.sky_top`, `frame.sky_horizon` | The scene's `sky`, or its background colour |
| `atlas_color(uv)` | The scene's `material_atlas`, filtered, in linear RGB with alpha. White without an atlas. The mip level is reliable only outside branches that differ between pixels |
| `with_fog(color, position)` | The colour after the scene's fog |
| `scene_color(pixel)` | The image behind the surface in linear RGB, at any pixel. Needs `reads_scene`. Positions outside the image use its edge |
| `scene_reflection(pixel)` | The scene mirrored at `water_reflection_y`, in linear RGB, for a pixel of the camera's image. Offset the pixel to distort it. Alpha is zero where the mirror shows only sky, and everywhere without a plane. Needs `reads_scene` |
| `local_light_count()` | Number of active point, spot, and area lights affecting the scene |
| `local_light_samples(index)`, `sample_local_light(index, tap, position)` | Per-light sample count and each sample's direction and attenuated radiance for custom shading |
| `local_light(index, position, normal)` | Unshadowed diffuse irradiance from one active light |
| `local_lighting(surface)` | Sum of the active local lights' unshadowed diffuse irradiance |

- **Behind the surface.** `scene_color` contains the sky, solid geometry, engine water and the custom surfaces farther away than the first one that reads the scene. All reading surfaces share this one copy. Where two of them overlap on screen, the nearer one does not show the farther one. Put faces that belong together in one mesh.
- **Order.** Custom surfaces draw after engine water, from the farthest centre to the nearest. They test and write depth. `discard` leaves a hole in both.
- **View volumes.** `view_volumes` still change the whole image while the camera is inside one. A shader that repeats the same tint should compare `frame.camera` with the box, passed as parameters, to avoid applying it twice.
- **Cost of the copy.** One extra colour image per camera, at the size of that camera, and one full-screen draw per frame. The depth image must also be stored between two passes, which matters on tile-based phone GPUs. Nothing is copied in a scene without a reading material, or while its reading surfaces are outside the camera's view. The image is created by the first visible reading surface, stays until the scene changes and counts in `gpuTargetBytes`.
- **Cost of the reflection.** A material that calls `scene_reflection` turns on the scene's reflection plane, which draws the geometry above it once more at half width and height. Custom surfaces do not appear in that image.
- **Movable meshes.** Rigid meshes use the same committed pose, frame and LOD
  selection as the solid renderer. World position, normals, fog, camera
  culling and sorting follow the transformed geometry.
- **Runtime parameters.** A Rust module with `presentation` can send
  `CommandV1::MaterialParams` for an entity. The runtime checks names and
  component counts against the material's defaults. One tick accepts one
  update per entity, up to 256 entities. Values apply to the committed frame.
  Omitted values use the entity override or material default. Updates use the
  same transactional boundary as poses and frame selection.
- **Limits.** Custom materials use unskinned RGM meshes with exclusive shader
  ownership. The custom pass is separate from shadow, reflection, and outline
  draws. Shaders can combine the supplied lights or apply their own lighting.
  The engine owns names that start with `rg_`, entry points, bindings, and
  pipeline overrides.
- **Portability.** `shader` is checked against the project's lowest [tier](#rendering-tiers). With the default tier, one source runs on Metal, Vulkan, Direct3D, WebGPU and WebGL2 and needs no fallback.
- **Better devices.** A material can add a shader for a higher tier. A device uses the best one that it reaches, and `shader` is the fallback for the rest. All of them share the parameters. `reads_scene` and `blend` can be set again and otherwise stay the same. A tier that every device of the project already has cannot have its own shader, because `shader` would never draw.

  ```toml
  [materials.pool.tiers.standard]
  shader = "shaders/pool-standard.wgsl"
  reads_scene = false
  ```
- **Errors.** `rgine` checks shaders whenever it loads a project, so checks, edits, captures, the live preview and exports fail with `shaders/pool.wgsl:12:5` and the reason. The preview keeps the last working revision. A browser or driver can still reject a shader that passed. The player then reports `RG-SHADER` with the file in its error window, and the line where the driver names one. After the player resumes, that surface is not drawn.
- **Packaging.** Exports include the source files of the materials that shipped scenes use, without the ones for tiers that the target cannot reach. Players compile them when a scene first needs them. The web player compiles them all while it loads.

Scene `vertical_fov` sets the camera's vertical field of view in degrees and defaults to 65. `min_horizontal_fov` can still widen it on narrow screens.

An illustrative scene uses stable IDs defined in the project catalog. `required` assets load before activation and `streamed` assets can be requested after activation. `preload` assets load ahead for [likely next scenes](#memory-rules).

```json
{
  "version": 1,
  "id": "scene:sample-room",
  "script": "room.rhai",
  "required": ["asset:room-meshes", "asset:interaction-hud"],
  "streamed": ["asset:ambient-effect"],
  "ambient": [0.02, 0.03, 0.05],
  "lighting": { "ambient": [0.35, 0.35, 0.4], "sunlight": [0.65, 0.6, 0.5], "direction": [1, 2, 1] },
  "entities": [
    { "id": "stand", "position": [2, 0, -3] },
    { "id": "lamp", "parent": "stand", "position": [0, 1, 0], "prefab": "prefab:lamp" }
  ]
}
```

### UI authoring

When a game first needs a reusable control or layout primitive, implement the
behavior in the engine and cover it with an engine-owned fixture. The game
supplies its layout and presentation data. CLI, MCP and any future editor use
the shared UI schema.

Author UI with real `.html` and `.css` files within a documented subset, compiled to the same engine UI tree on native and web. The target web export presents the engine canvas; authored HTML supplies UI data rather than a separately displayed DOM layer. The canvas path automatically selects HUDs that use only positioned solid boxes, direct text, supported inline declarations or simple tag/class stylesheet rules, safe areas and declared button actions. It rejects unsupported CSS rules rather than silently dropping them. It uses the same Rust layout, glyph-mask pass and pointer router as native players. Richer HUDs still render through the browser DOM. Native players and offscreen captures draw them with [document layout](#native-document-layout). Start with semantic containers, text, buttons, images, selectors, flex layout, lengths, colors, and typography. Bind state and actions through declared attributes and script hooks. Keep HUD, overlays, and menus as scene components or prefab references. Native document layout uses Taffy. The UI module owns text shaping, hit testing, focus, clipping, and draw order. Prototype keyboard/touch focus and define platform accessibility coverage before production. [Taffy](https://github.com/DioxusLabs/taffy).

Positioned canvas HUD nodes can bind a leaf's text with `data-bind="key"` and hide a node and all descendants with `data-visible="key"`. Both read top-level scene state keys in the shared Rust layout before drawing and hit testing. Bound text is capped at 1024 characters per node; richer text composition and accessibility behavior remain open.

<a id="hud-images-fonts-and-scale"></a>
Canvas HUDs can use project media and scale with the viewport:

| Markup or CSS | Effect |
| --- | --- |
| `data-image="ID"` | Stretches a PNG asset over the node. `image-rendering:pixelated` keeps its texels sharp. |
| `font-family:"ID"` | Draws text with a TTF asset. |
| `text-shadow:Xpx Ypx 0 #color` | Adds one hard shadow. |
| `--text-end-color:#color` | Fades `color` to this one at the bottom of the text. |
| `white-space:normal` | Wraps text at the node's width. Without it, canvas text stays on one line and can extend past its box, so check the longest translation. |
| `data-reference="WxH"` | Measures the node's `px` lengths against a W by H screen that fits the viewport. `xH` follows the height alone. It replaces the display scale. |
| `data-opacity="key"` | Multiplies the opacity of the node and its descendants by a state number from 0 to 1. |
| `data-camera-area="name"` | Marks where a camera keeps the game. See [camera areas](#camera-areas). |
| `data-shift="key"` | Moves the node by a state list `[x, y]` in authored pixels. |

A `data-bind` value can also be a list of `#{text, color}` parts for coloured text. List fonts and images in the scene's `required`. A frame paints all boxes, then images, then text. `data-image` also works in a HUD that the browser draws because its CSS is outside the canvas subset. The browser reports an error if such a HUD uses `data-reference`, `data-opacity` or `data-shift`.

A HUD is one file. Validation, planned edits, live preview and exports reject `<link>`, `<img>`, `@import` and any `url()` other than a `data:` address, in the HUD of every scene. They also reject a `data-image` that does not name a PNG asset listed by its scene. A `data-capture` button captures the mouse on the canvas path too.

#### HUD image fills

Add `data-image-fill` to a HUD image to reveal part of the sprite without
stretching or moving it. The values `left`, `right`, `top`, and `bottom` fix
the edge where a horizontal or vertical fill starts. The opposite edge is
where it ends. `radial` starts at the image center and sweeps clockwise by
default. Set `data-fill-angle` in degrees with 0 at the top and 90 at the right.
Use `data-fill-sweep="counterclockwise"` to reverse the sweep.

```html
<div data-image="timer-overlay" data-image-fill="radial"
     data-fill-angle="0" data-fill-sweep="clockwise"
     data-fill-amount="cooldownFraction"></div>
```

`data-fill-amount` accepts a number or a HUD state key. Values clamp between
0 (empty) and 1 (full). Omitting the amount shows the whole image. An amount
bound to a nonnumeric value shows an empty image. Use the fraction of ticks
remaining for a fill that drains, or subtract it from 1 for one that grows.
The angle is measured in normalized image coordinates, so a rectangular
sprite stretches the sweep with the image. The mask affects only the sprite.
The box, text, and button hit area keep their full size.

#### Button feedback

HUD buttons play a short built-in click when activated. A mouse hover grows
the button slightly. Holding it shrinks it over about 230 ms. Releasing a hold
or moving the pointer outside restores the size at the same rate. A quick
click or tap gives a shorter down-and-up animation. These effects leave the
authored layout in place. A `data-button="press"` or `data-button="hold"`
control plays the sound once on contact.

```html
<button data-action="accept">Accept</button>
<button data-action="retry" data-button-feedback="tint"
        data-button-sound="soft-tap">Retry</button>
<button data-action="back" data-button-feedback="none"
        data-button-sound="none">Back</button>
```

`data-button-feedback` accepts `scale` (the default), `tint`, or `none`.
Tint brightens on hover and darkens on contact. `data-button-sound` accepts
`default`, `none`, or a WAV asset ID. List a replacement clip in the scene's
`required` assets. These options apply independently.

#### UI scale

HUD lengths are logical pixels, so a denser screen of the same size shows the HUD at the same size and sharper. A screen with more logical pixels, such as a tablet or a phone with a small display zoom, leaves the HUD smaller in proportion. To enlarge it with the screen, name the screen that the HUDs were designed for in `game.toml`:

```toml
[ui_scale]
width = 390
height = 844
lock = "short"
min = 1
max = 2
```

| Lock | The scale follows |
| --- | --- |
| `width` | The width |
| `height` | The height |
| `fit` | The smaller of both ratios, so the whole design fits |
| `short` | The shorter side of the screen against the shorter side of the design. Turning a phone keeps the scale. |

`width` and `height` are logical pixels, not the pixels of the panel. `min` and `max` limit the scale within 0.25 and 4, which are their defaults. With `min = 1` a HUD never gets smaller than its authored size. Without `[ui_scale]` the scale is 1.

The scale applies to every HUD of the project on the web, on native players and in captures, for both canvas and document layout. The HUD is laid out as if the screen had fewer logical pixels: `px`, `em` and `rem` lengths, virtual controls and the reach of a floating stick grow, and media queries for width and height compare the smaller screen. Percentages, `vw`, `vh` and safe areas still measure the real screen. A node with `data-reference` keeps its own scale. The engine's controls menu and error window, the world, pixel grids and `event.viewport` do not change. The web player enlarges the page's HUD in [ui-scale.js](../web/ui-scale.js). Edits to the setting apply in live preview.

#### Loading indicator

Every game shows a turning ring while it starts, and over the old scene when a scene change waits longer than 180 ms. `game.toml` changes its style:

```toml
[loading]
indicator = "bar"
color = "#ffd27a"
background = "#141830"
```

`indicator` is `spinner`, `bar` or `none`. Without the table it is a white `spinner` on `#101216`. `background` fills the screen before the first scene. Colors have the form `#rrggbb`.

The bar follows real work. On the web it counts the bytes of the player and the first scene as they arrive, against the sizes that the export writes to `project.json`, and then the decoded files. Native players count files that were read and decoded. A load that turns out to need more files gives them a part of what is left, so the bar never moves back. Compiling shaders and drawing the first frame report no progress. The indicator stays up during both.

On the web the indicator is part of [index.html](../web/index.html), so it shows before the player arrives, and its animation goes on while the page is busy. [loading.js](../web/loading.js) reports the progress. Native players draw [boxes](../crates/host/src/loading.rs) through the platform's `draw_hud` and `draw`, so an engine port needs no code for it. They have no window yet while the package opens. `tools/test-loading.mjs` checks the web indicator over a slow connection.

#### Native document layout

A HUD outside the canvas subset is laid out as a document on native players and in captures, so menus built with flex, grid and normal flow look as they do in a browser. [ui_css.rs](../crates/host/src/ui_css.rs) reads the styles, [ui_flow.rs](../crates/host/src/ui_flow.rs) places the boxes with Taffy and breaks lines, and the [render pass](../crates/render/src/ui_flow.rs) draws them. The web player does not contain this code. All sample HUDs use only supported CSS, and a unit test keeps it so.

| Area | Supported |
| --- | --- |
| Selectors | Tag, class, attribute, descendant, child, lists, `:empty`, `:first-child`, `:last-child`, `:not()`, `::before` and `::after`. `:hover`, `:active` and `:focus` rules parse but never apply. |
| Cascade | Specificity, order, `!important`, inheritance, custom properties and `var()` |
| Media queries | Width, height, aspect ratio, `orientation`, `pointer` and `hover`. Mobile players have a coarse pointer. |
| Units | `px`, `%`, `em`, `rem`, `ch`, `vw`, `vh`, `vmin`, `vmax`, `calc()`, `min()`, `max()`, `clamp()` and `env(safe-area-inset-*)`. `min()` and `max()` cannot compare a percentage with a length. |
| Layout | Block, inline, inline-block, flex, grid, `position`, margins, padding, sizes, `aspect-ratio`, gaps and alignment |
| Overflow | `overflow: hidden` cuts what leaves the box. `overflow-y: auto` and `scroll` also let it scroll. |
| Boxes | Solid colours, linear and radial gradients in layers, borders, one corner radius, shadows, opacity and `data-image` |
| Transforms | `translate`, `rotate` and one `scale` |
| Text | Mixed styles in a line, wrapping, `letter-spacing`, `line-height`, `text-align`, `text-transform` and shadows with blur. Letters join and carry marks, and right-to-left text mixes with left-to-right text. Japanese and Chinese break between characters, but not before closing punctuation. |
| Direction | The locale's `direction` sets the direction of the whole HUD. `start`, `end`, `inset-inline-*`, `margin-inline-*` and similar properties, flex and grid follow it. |

`rgine validate` lists every other selector and value in its `warnings`, because native players ignore them. It also lists characters that no font has.

**Controls.** `data-stick`, `data-button`, `data-move`, `data-look` and `data-locale` follow the web player's rules for touch, mouse and keys. A held control keeps its finger when the finger leaves it, and releases when the control hides, the scene changes or the window loses its focus. The stick's knob follows the finger, and `[data-active]` matches a held control. A `data-locale` button changes the language in the next tick. With a `save_id` the choice goes to the versioned `locale` slot, and the next run restores it before its first frame.

**Pointer and text selection.** Only controls take clicks and touches: buttons, sticks and elements with `data-action`, `data-move` or `data-look`. Text, images and panels let them through to the game. In the browser, players cannot select text either. Add `data-selectable` to an element whose text they should be able to select and copy, such as a room code. That element then takes the pointer, and the browser draws its HUD. Native players accept the attribute, but have no text selection yet. A web panel that must stop clicks sets `pointer-events:auto` in its CSS, which native players ignore.

```html
<output data-bind="roomCode" data-selectable></output>
```

**Scrolling.** An element with `overflow-y:auto` scrolls when its content is taller than the element. Limit its height, for example with `min-height:0` inside a flex column, and add `pointer-events:auto`, because browsers only scroll elements that take the pointer. Native players scroll it with a finger, which glides on when it lets go, or with the mouse wheel. A press that moves 8 CSS pixels becomes a scroll and no longer presses the button under it. Moving the focus to a control outside the visible part scrolls it into view. A thin bar shows the position. Content does not scroll sideways, and areas inside other scrolling areas are not supported.

**Fonts.** Every native player contains Noto Sans for Latin, Greek and Cyrillic, and a small font of symbols. The engine's tools also have [Noto Sans Arabic, Noto Sans JP and Noto Sans SC](../assets/fonts/README.md). Cooking for a native target finds the characters in the project's documents, scripts, HUDs and message catalogs and writes font packs under `rgine/fonts/`:

| Pack | Content | In memory |
|---|---|---|
| `shared` | Texts outside the catalogs, digits and ASCII, and letters that several languages use | With any HUD |
| `locale-TAG` | The catalog of one language | While that language is selected |
| `names` | The text of the `data-locale` buttons, such as 日本語 | While a HUD has such buttons |
| `icons` | The images inside texts, described below | With any HUD |

A pack has two parts. The first is a font for each script that the player lacks, reduced to the characters found. An Arabic font keeps every form of its letters and the rules that join them. Fonts of other scripts whose letters join, such as Devanagari, stay whole. The second part is a ready signed distance field for each glyph. One field of 48 pixels per em draws its glyph at any size, in bold and in italic, so the glyph texture has one entry per glyph instead of one per size. The font of the language is searched before the shared one, and Chinese texts search the Chinese font before the Japanese one. The cook report lists the sizes in `fonts`. Web packages contain none, because browsers bring their own fonts.

Text that a player types or a service returns can have characters that no file of the project has. List them as text or as ranges. Those of the catalog load in every language, and those of a locale only with it. A character that a loaded font has but that was not found while cooking still shows, and gets its field when it first appears.

```toml
[localization]
default = "en"
fallback = "en"
characters = ["U+00C0-024F", "€£"]

[localization.locales.ja]
direction = "ltr"
characters = ["U+3041-30FF"]
```

For another script, name TTF or OTF files of the project. They come before the engine's fonts and are reduced in the same way. Check that their licence allows that.

```toml
[localization]
default = "th"
fallback = "th"
fonts = ["fonts/NotoSansThai-Regular.ttf"]
```

**Icons in texts.** Declare an image once, and any HUD text can show it between its letters, such as a coin after a price. Write its name between colons: `Buy for 250:coin:`. This works in the markup, in message catalogs and in text that `data-bind` shows, on the web and in native players. A name that is not declared stays as it is written, so times such as 10:30:00 are safe.

```toml
[icons.coin]
path = "icons/coin.png"
height = 1.0
raise = -0.14
before = 0.05
after = 0.1
character = "🪙"
label = "Coins"
```

Lengths are in em, so an icon follows the size of its text. `height` sets the size, and the width follows from the shape of the image. `raise` moves the bottom edge above the line that the letters stand on, or below it when negative. `before` and `after` add space in reading direction and can be negative. The values above for `height` and `raise` are the defaults, which centre the icon on capital letters. `character` also replaces an emoji or another symbol wherever a text has it. `label` is what a screen reader says instead of the name. `pixelated = true` keeps pixel art sharp.

Images are PNG files of up to 256 pixels per side. They keep their own colours, apart from the text and its shadow. In native players all icons are in one colour texture, separate from the glyph fields. A browser gets them with the page. An icon stays on the line of the word that it touches, and a tall one makes its line taller. A HUD that uses `data-opacity`, `data-reference` or `data-shift` cannot show icons. In a project with icons, other HUDs use the document layout, and in browsers the page draws them instead of the engine canvas.

These differences from a browser remain:

- All text uses one regular face per script, and bold and italic are derived from it. Characters that appear in no file of the project and in no `characters` list show empty boxes unless the player's own fonts have them. Letters do not join across two elements, and Thai needs authored spaces to wrap.
- Opacity applies to each part of an element instead of to the whole group.
- `data-opacity`, `data-reference` and `data-shift` need a canvas HUD, as on the web.

Expose the full viewport and safe content insets independently so world views and scrims can fill the display while interactive UI fits the safe area. In browser HUDs, wrap controls in a non-nested `<div data-safe-area>` or `<section data-safe-area>`. The engine positions that node inside the platform safe insets; siblings can still fill the whole viewport. Its children use the node's content rectangle for positioning, so controls inside it should use ordinary offsets instead of adding `env(safe-area-inset-*)` again. The built-in virtual controls use ordinary offsets when placed there. The browser reads the same CSS inset values into `event.viewport.insets` in top, right, bottom, left order; pixel-grid projects receive the corresponding logical insets after presentation scaling. Android converts the window content rectangle to viewport insets. Preserve gameplay coordinates across UI reflow. The native HUD layout core resolves a fixed safe-area node independently of its full-viewport siblings, positions descendants relative to their containing rectangle and exposes the same rectangles for hit testing. A bounded native parser retains the authored HTML tree, checks safe-area nesting and declared actions, and maps pixel or percentage offsets from inline styles and simple tag/class stylesheet rules into that geometry. Supported rules cascade by selector specificity and source order, then inline styles override them. Authored `px` lengths and font sizes use logical display units; native players multiply them by the window scale factor, and the canvas path uses its physical-pixel to CSS-pixel ratio. Safe insets arrive in physical pixels, while percentages use the containing physical rectangle. For canvas HUDs, desktop/iOS and Android players composite hexadecimal solid backgrounds and direct text for explicitly positioned nodes and safe-area containers; offscreen CLI and MCP captures use that same compositor for resident scene HUD assets at scale 1. Direct text uses a bundled Noto Sans face, hexadecimal color, 1–128 authored pixel font sizes, and retained GPU glyph masks that are rebuilt when the HUD layout changes. A pointer pressed over an action node is withheld from world input; releasing it inside that same node sends its declared action, while cancellation or release outside sends none. Scene changes and focus loss clear captures. Richer controls remain open. Clipping and scrolling need the [document layout](#native-document-layout). Text that this compositor draws natively uses the same [fonts, joining and direction](#native-document-layout) as document layout. Use a modal stack with focus ownership and route Back/Escape to the topmost modal first. Allow previews to set viewport, scale, insets, locale, and pointer type for inspection and tests.

The web player renders a pixel-grid camera into a low-resolution texture and presents it with nearest sampling inside the physical canvas. A supported canvas HUD then draws at display resolution on that same canvas. Its letterbox remains part of the engine viewport, and full-bleed HUD siblings can cover it. Browser HUD hit testing uses physical canvas coordinates; world pointer input keeps the pixel-grid presentation transform. Pixel-grid HUDs using richer HTML still use the DOM path.
Offscreen CLI and MCP captures and render profiles use the session's physical surface viewport. For pixel-grid projects they use the same nearest-sampled world presentation before compositing the HUD at display resolution, so the PNG includes the full viewport and any letterbox.
Installed native windows use that same world presentation pass. The world stays at the pixel-grid simulation size while the window surface and supported HUD use physical display pixels, including safe insets and full-viewport siblings.

The UI supports game-owned inline message catalogs in `game.toml`. Set `localization.default`, `localization.fallback`, and locale entries with `direction` and a `messages` table. Mark leaf text elements with `data-l10n="key"`; a missing key in the selected catalog uses the fallback catalog. The shared canvas/native compositor now resolves catalog text for positioned leaf nodes. Native players and the browser pass their selected locale into the same layout, and offscreen captures use the default one. Canvas selection requires a left-to-right locale whose messages need no shaping and fit the bundled font and one line of the portable glyph texture at 2× display scale. Other catalogs keep the HUD on the browser DOM. Live catalog edits update either path, and removing the selected locale returns to the default. A `?locale=TAG` query parameter selects a configured locale for previews and browser exports. HUD buttons with `data-locale="TAG"` switch languages at runtime on the DOM path and on [native players](#native-document-layout). When `save_id` is configured, the browser stores the selected locale in the versioned `locale` slot, migrates older string values to the current record, and restores it before the first HUD frame. The host sets the HUD's `lang` and `dir` attributes so browser shaping and bidirectional layout can apply. Keep fallback entries complete for every key used by the HUD. Locale buttons, font fallback, shaping and bidirectional text on the web canvas remain open, so the browser draws such HUDs itself. Without a saved choice or a `?locale=TAG`, a game starts in the first language it has among those that the player prefers in the browser or system, and in `default` if it has none. Another region of a language counts, so `pt-PT` gets `pt-BR`. A language found this way is not saved. Headless replays, smoke runs and offscreen captures use `default`, so their results do not depend on the computer.

Use a live scene/component tree, screenshot, and property schema to make world composition as easy for agents to inspect and change as HTML. A structured importer can map selected layout elements of an existing HTML prototype to UI or 2D scene entities using declared mappings. The first UI spike tests a representative existing prototype and reports CSS, JavaScript, and browser behaviors that need mapping or a different embedding strategy.

## Asset ownership and cooking

### Blender and FBX source models

Register an original source separately from the virtual runtime mesh in
`game.toml`. Keep the source files and settings under version control.

```toml
[assets.crate]
path = "derived/crate.rgm"

[model_import]
blender_version = "5.0.1"

[model_import.sources.crate]
path = "models/crate.blend"
dependencies = ["models/shared-material.blend"]
```

The project pins an exact Blender version. Set `RGINE_BLENDER` to the local
executable or put Blender on the command path. The loader can also use the
standard Blender application location on macOS. The virtual `.rgm` path must
be unused by authored files. Use `.fbx` or `.blend` for the original and list
any relative external inputs explicitly. Blender runs in background and
offline mode with script auto-execution disabled. [Blender command-line reference](https://docs.blender.org/manual/en/5.0/advanced/command_line/arguments.html)

Project loading and live preview regenerate the cached GLB and static RGM
whenever the source, a declared dependency, or the converter changes.
`rgine cook` reports the intermediate GLB path and conversion findings.
Exports include the required RGM assets and run independently of Blender.
A conversion failure keeps existing cache entries and the last good
preview or published build available.

The static RGM3 preserves mesh transforms, triangle winding, base color,
vertex color, supported atlas UVs, transformed smooth normals, handed
tangents and each primitive's material ID. Missing normals and tangents are
generated and reported. The cached GLB can carry material textures. The
renderer still uses the engine's color and single atlas path. Skeletal
animation, shape keys, tiled UVs and material texture conversion need
separate support. Conversion reports identify simplifications in the asset.

### Project profiles

Keep original files and the profile in the game repository. Run `rgine --project PATH cook --target web` to populate the ignored cache without packaging. Both browser export modes use the web profile automatically. The live preview uses the authored files. Cook profiles exist for `web`, `windows`, `macos`, `linux`, `android` and `ios`. Executable exports are available for web, macOS, Linux, Windows, Android development and unsigned release, and iOS Simulator development.

```toml
# Optional top-level cap on active, staged and retiring CPU asset payloads.
asset_budget_bytes = 67108864

[cook.web]
png_compression = "high"
wav_max_hz = 22050
wav_mono = true
wav_bits = 16

[cook.android]
png_max_edge = 1024
png_compression = "balanced"
wav_max_hz = 32000
```

Settings apply to every matching file on the selected target. Each target is independent. With no matching settings the original bytes pass through. The converter recognizes lowercase `.png` and `.wav` paths. It rejects invalid profiles, fails on unsupported requested conversions and prunes unused assets before conversion.

Use `[assets.ID.cook.TARGET]` to replace the default target profile for an
individual source file. For example, this keeps an atlas at its original
resolution while applying the Android size limit to other images.

```toml
[cook.android]
png_max_edge = 1024

[assets.hud-atlas]
path = "game/assets/hud.png"

[assets.hud-atlas.cook.android]
png_compression = "high"
```

An empty override copies the original source. Asset IDs that share a file
share its override. Conflicting overrides for that file and target are
rejected. The cooker strips the overrides from the runtime manifest.

| Setting | Effect |
| --- | --- |
| `png_compression` | Choose `fast`, `balanced` or `high` for lossless RGBA encoding. Keep the original file if the new file is no smaller and no resize was requested. |
| `png_max_edge` | Limit the longest edge to 1–8192 pixels, without upscaling. A box filter weights color by alpha. Cooked sprite sheets keep their source rectangle coordinates via `sprite_grid`. Reducing resolution can lose pixel detail and blend adjacent tiles. Leave this unset for pixel art. |
| `wav_max_hz` | Set a ceiling from 8000 to 192000 Hz. Resampling uses a deterministic area average. |
| `wav_mono` | Average stereo channels into mono when true. |
| `wav_bits` | Encode unsigned 8-bit or signed little-endian 16-bit PCM. The input must be mono or stereo 8/16-bit PCM WAV. Converting rewrites the PCM stream without ancillary chunks such as loop metadata. |

The asset index lists source and output digests, byte counts, effective conversion settings and keys. Keys include the target, converter fingerprint, input digest and dependency graph with effective settings. The current fingerprint covers the media converter, runtime asset decoder and pinned dependency lockfile. Under `.rgine/cache/`, lookup records point to BLAKE3-addressed blobs. Cache reads verify the record and the blob, and recover by rebuilding damaged entries. An index named by its own digest resolves the complete cooked project. Profiles and replays are removed from the runtime manifest. Machine paths, cache hits and misses stay in tool reports. A ZIP contains only the runtime and selected cooked files.

### Optional GPU texture variants

Set `texture_format = "ktx2"` and `texture_fallback = "png"` together in a
cook profile to generate base-level BC3-sRGB KTX2 for its PNG assets. The
encoder uses the same resized dimensions as the PNG. The cook index lists
compressed digests in `files` and fallback digests in `portableFiles`.
Native cooked replay selects PNG and verifies the fallback content hash.
The cook report counts compressed output bytes and cache reuse separately.

A web export ships compressed variants for sprite atlases alongside the
portable files. The browser draws the portable atlas while the compressed
variant loads. A WebGPU device with BC support can upload the verified blocks
directly when both dimensions are multiples of four. WebGL2 and WebGPU devices
without BC support keep the PNG path. A failed optional transfer leaves the
portable atlas active. The runtime still keeps its decoded portable image for
the active scene. Inspect `spriteTextureFormat` and GPU asset bytes to tell
which texture is in use. Package budgets include both copies.

BC3 is lossy. Leave it disabled where color fidelity matters more than GPU
memory. Material atlases and native GPU presentation currently use PNG.

### Runtime leases

Each required asset brings in its transitive dependencies. A scene switch acquires its new set and releases the outgoing set. The script can return any of these optional fields alongside `state`.

| Rhai output | Lifetime |
| --- | --- |
| `stream: ["voice"]` | Replace the current scene's dynamic set with these IDs from `scene.streamed`. Omit the field to keep the set. An empty array clears it. Leaving the scene clears it automatically. |
| `retain: #{music: "theme"}` | Hold an asset declared in the scene's required or streamed set beyond a scene change. The tag names the owner. Reusing the tag replaces the lease. A map such as `#{asset: "theme", scenes: 2}` also [ends the lease by itself](#memory-rules). |
| `release: ["music"]` | Drop that tag. A tag cannot be retained and released in the same update. Other owners still keep the resource alive. |

For example, return `#{state: s, retain: #{music: "theme"}, scene: "lobby"}` on the outgoing step. Return `#{state: s, release: ["music"]}` when the lobby no longer needs the theme. Script changes, ownership and scene activation commit together. Failed decoding, invalid declarations and budget overruns preserve the previous state.

`asset_budget_bytes` limits decoded PNG and mesh payloads plus other resident file bytes, counted by asset ID. Without it the [default of the target](#memory-rules) applies. Admission includes both sides of a transition and pending retirements. The snapshot reports owners, current bytes, high-water bytes, retained bytes and pending retirement bytes. A resource shared by multiple tags contributes once to the retained total. The budget excludes temporary decoder allocations and source bundles. GPU buffers and decoded sounds have their own limits. Encoded transfer buffers and browser caches are outside this lease budget.

GPU payload accounting covers active mesh vertices, pose buffers, sprite capacity and RGBA atlases. The renderer drops handles as scenes change. See [profiling and memory checks](verification.md#asset-cooking-and-memory-checks).

### Loading a bundle on demand

Games can group cooked files into named asset packs on web, desktop, Android
and iOS. A project can opt in by adding this to `game.toml`:

```toml
[asset_bundles]
shared = "common"

[asset_bundles.groups]
arena = ["game/arena/assets/", "game/arena/ui.html"]
workshop = ["game/workshop/assets/"]
```

A selector ending in `/` includes a folder. Other selectors name individual
project-relative files. The most specific match wins. The optional shared pack
holds unassigned files and identical payloads used by multiple groups. Without
it, unassigned or cross-group payloads ship as loose files. Empty groups after
pruning do not emit files. The gallery uses one pack per sample and a shared
pack for startup documents, covers, and common assets.

Cooking still runs per target. The package index preserves each logical path
and digest, and maps packed digests to a pack file, offset, and length. A pack
keeps its files in path order, so the assets of one folder sit together.
The browser requests adjacent slices together and can
stream a response from a host that ignores HTTP range requests. It copies only
the requested slices and discards the rest. Existing digest checks and asset
leases still govern decoding and release. Preview and the cook cache continue
to use individual files.

Packs that ship with the game are compressed without loss on every target.
Each payload is compressed on its own, so a scene still reads only what it
needs, from several threads:

| Target | Method |
| --- | --- |
| Desktop, Android and iOS | Zstandard, level 19 in release builds and 3 in development builds. Both load equally fast. |
| Web | zlib, which the browser decodes itself with `DecompressionStream`. This needs Chrome 80, Firefox 113, Safari 16.4 or newer. |

The samples of a 16-bit WAV are first replaced with their
distance from a line through the two samples before, which roughly doubles
what compression saves on sounds. A payload that would shrink by less than a sixteenth,
like most PNG files, is stored as it is and costs no time to decode. Android
stores the packs uncompressed in the APK so that a player can seek in them.
Loose files are not compressed, so add a `shared` pack to a game that should be small.

### Packs that download separately

List a group under `download` to keep it out of the native package:

```toml
[asset_bundles]
shared = "common"
download = ["winter"]

[asset_bundles.groups]
winter = ["game/winter/assets/"]
```

An export to `builds/Game` then also writes
`builds/Game-downloads/winter-<digest>.rgdl`, and the report and `project.json`
list its name and size. The whole pack is one LZMA2 stream with similar files
next to each other. It is smaller than a pack that ships with the game, but
one asset cannot be read from it. A payload that the rest of the game uses too
stays in the game. The export fails if the game needs a file of the pack to start.

A native player looks for `*.rgdl` files at startup in
`downloads/<id>/` under its data folder, where `<id>` is the first 16
hexadecimal digits of the BLAKE3 digest of the save ID, or of the name of a
game without one. It checks every payload against its digest, writes an
ordinary pack that loads like the others, and deletes the download. A file that
is damaged or belongs to another game is renamed to `.rejected` and leaves an installed
pack as it was. A new version of a pack replaces the old one. Without the pack
the game starts, and entering a scene that needs it reports which one is missing.
`install_download` in `rgine-runtime` does the same for a file at another place.
The `asset-packs` feature of that crate holds all of this, and the desktop and Android
players turn it on.

The web export ignores `download`, because a browser already fetches each pack
when a scene first needs it.

This is the base for downloadable content. These parts do not exist yet: fetching the
file, installing while the game runs, telling scripts which packs are there,
and content that the published game did not know about. The header of a pack
already lists its project paths and digests for the last one. A digest in the
game's own index is what makes content trusted, so new content also needs a signature.

The tooling validates a complete source project before emitting the browser index. The index lists content hashes, logical sprite grids, startup paths and startup byte totals. Both preview and static web hosts use this index. Startup reads the manifest, scene definitions, scripts, prefab data and the entry scene's transitive requirements. A registered `ui-<scene>` HUD and the scene atlas count as requirements. Preview also reads registered test documents. Scripts may request additional media during entry.

For a scene transition or dynamic request, residency identifies missing source paths. The browser fetches up to four hashes at a time, coalesces duplicates within a batch and verifies each payload against the BLAKE3 digest in the index. The last committed frame remains visible while simulation waits. A transfer lasting more than 180 ms displays a cancel button. Escape also cancels. A failed transfer offers retry and cancel. A retry processes the same input, including its original calendar value. Writes to state, audio and checkpoints occur once after the complete tick succeeds. A canceled request discards staged payloads. While a transition is pending the preview defers applying a newer revision.

WebAssembly drops transferred source buffers after activation or cancellation. Decoded meshes and images stay until the last owner releases them. HTML and audio bytes belong to active leases. A streamed sound gets a temporary lease for the triggering tick. The web host hands its own copy to the audio decoder. Re-entering a scene may read released assets again, subject to browser caching. Live preview requests only changed documents and needed media on reload.

Before requesting a decode, the runtime checks the source digest, PNG dimensions or mesh layout, and the cumulative residency budget for the requested assets. For startup, scene transitions and live reload, the browser partitions admitted PNG and RGM files among short-lived module workers based on reported hardware concurrency. Each reuses the compiled player Wasm in a separate heap. The workers return transferable RGBA and vertex buffers with source digests. The runtime verifies each digest, media type and length against the staged source and applies the same vertex finiteness, nonnegative RGB and [0,1] UV checks as the source mesh decoder before retrying the pending operation. Cancellation terminates the workers and discards temporary buffers. The player needs no shared memory or separate decoder download.

Browsers without workers decode synchronously. If worker startup or messaging fails, the host finishes the pending batch locally and disables worker creation for the rest of the page. Invalid media still fails the load. Source copies, hashing, result imports, scene activation and GPU uploads can still interrupt the main thread. Startup and reload revalidate the staged inputs on retry. The residency limit excludes temporary copies and worker heaps.

Native cooked replay opens project documents before simulation and uses a bounded background dispatcher for on-demand digest reads and PNG/RGM decoding. Independent files in each batch run across the reported available CPU parallelism, and results return in request order before scene activation. `BundlePlayer::open` returns a pollable player so a native loop can present its last committed frame while a tick loads. The existing `rgine --project PATH test --scenario NAME --target TARGET` uses this path, releases the authoring project before replay, and reports `bundleReads` plus `bundleStreaming`. The test remains outside the bundle. A target selects cooking settings while simulation runs on the host CPU. Source editing and ordinary headless previews continue to use the complete authoring project.

## Dependency licenses

Rgine uses the MIT license. Runtime, toolchain and platform dependencies must use an explicitly accepted permissive license that allows commercial use, modification and redistribution without requiring downstream games to use a matching free-software license. The current Cargo allow-list is MIT, Apache-2.0, ISC, Zlib, BSD-2-Clause, BSD-3-Clause, CC0-1.0, MIT-0, 0BSD and Unicode-3.0. An unrecognized license blocks the workspace check until reviewed. Browser builds include upstream notices. Rhai's `compact_str` backend avoids its default `smartstring` backend, which is MPL licensed. A pinned check verifies that Cargo's remaining `smartstring` entry is unused by the selected Rhai feature. Review fonts, game content, native SDKs, Python import tools and future providers separately.

## Asset origins

[origins.toml](origins.toml) says where each published picture, sound, font, video and model comes from. `python3 tools/check-origins.py` is part of `tools/check` and fails when a media file has no record, a record has no file, or a license is not accepted. It cannot tell whether a record is true or whether a picture resembles another game, so a person still looks at each new asset.

| `origin` | Use it for | Required fields |
| --- | --- | --- |
| `generated` | Files that a script here writes | `source` |
| `original` | Work that a person made for the project | `author` |
| `capture` | Pictures and videos of our own games | `source` |
| `ai` | Output of an AI service | `tool`, `terms` |
| `third-party` | Work of others | `author`, `url`, `license`, `checked` |

The samples use free art by named authors instead of art that a script draws. Two marks of Rgine are exceptions and stay `generated`: [Mimi](mascot.md), the mascot, in every version in the samples, and the [Rgine Coin](../samples/gallery/game/shared/source/README.md#the-rgine-coin).

List files one by one. Only models that a script writes may use a pattern. Accepted licenses for work of others are CC0-1.0, CC-BY-3.0, CC-BY-4.0, OFL-1.1, MIT, Apache-2.0, BSD-3-Clause and Zlib. CC-BY needs a visible credit in the game and its package. Licenses with NC, ND or SA terms, GPL, "personal use" and store licenses that forbid sharing the source files are not accepted.

Each sample name also needs a record with the date and result of a search for games and trademarks. A web search is not legal advice. Ask a trademark lawyer before a commercial launch.

## Asset lifetime requirements

- The catalog maps a stable asset ID to source, import settings, dependencies, content hash, and target variants. Cook keys include source/dependency hashes and tool/profile versions. A scene load plan includes both authored required assets and their derived dependencies. Missing required assets produce diagnostics before activation.
- Strong runtime leases represent ownership by a scene, a dynamic consumer, an in-flight operation, or a declared retention policy. Dependencies stay alive while an owning resource needs them. A script-owned lease is released on explicit close or when its instance/scope ends. Weak IDs can locate an asset without retaining it. For preload across a transition, declare an owner, scope/end condition, and budget in data or code. Show every retention owner and reason to tooling.
- When the final lease ends, cancel irrelevant pending work and release CPU memory promptly. Retire GPU resources after submitted work completes and audio resources after last use. Use generation checks to discard stale asynchronous completions. Invalidate and replace cooked versions during reload while live consumers finish with the previous revision. A disk cook cache is distinct from memory residency.
- Instrument resident, pending retirement, staging, and explicitly retained bytes. When a transition temporarily needs both scenes, account for peak memory and either admit the load, stage it within budget, or fail with an explanation while preserving the current scene. Test shared, dynamic, retained, failed-load, and repeated-transition cases.

### Memory rules

Every target has a limit for CPU, GPU and audio memory. A project can set its own in `game.toml`, for all targets or for one:

```toml
asset_budget_bytes = 134217728

[budgets.android]
asset_budget_bytes = 100663296
gpu_budget_bytes = 134217728
audio_budget_bytes = 33554432
```

The limit of a target is its own value, then the project's, then the engine default:

| Limit | Web, Android and iOS | Windows, macOS and Linux | Counts |
| --- | --- | --- | --- |
| `asset_budget_bytes` | 256 MiB | 1 GiB | Decoded images and meshes, and other asset files in memory. |
| `gpu_budget_bytes` | 256 MiB | 1 GiB | Textures with their mip levels, vertices and instances of the scene. |
| `audio_budget_bytes` | 128 MiB | 128 MiB | Decoded sound samples. |

These are provisional values until tests on real devices replace them. An export writes the limits of its target into the package.

- **CPU.** An asset that does not fit rejects the tick, and the previous scene stays active.
- **GPU.** The runtime adds up what a scene needs with every entity shown and rejects the scene before it activates. Render targets, sprite vertices and driver memory are not included. HUD images and glyphs are not included either. The renderer reports the payload it holds, with the HUD images and glyphs, the frames it submitted and the frames that ended. Payload that it dropped stays pending until the last frame that used it has ended.
- **Audio.** Music that does not fit rejects its scene. The browser keeps decoded sounds and drops the least recently used idle one when a new one needs space. A sound that still does not fit is not played and counts as a dropped [audio pool](#failure-handling) entry. Native players keep only sounds that play.

`Session::memory` and `profile` report current, peak and pending bytes beside each limit.

**Retained assets.** Each one has an end condition. Releasing its tag ends every kind:

| Value in `retain` | The asset stays |
| --- | --- |
| `"theme"` | Until the script releases the tag. |
| `#{asset: "theme", scenes: 2}` | Through the next two scene changes. The third one drops it. |
| `#{asset: "theme", evictable: true}` | Until another asset needs its space. |

A map can combine `scenes` and `evictable`. Returning the same tag again starts a new lease. When an asset does not fit, the runtime drops the least recently used evictable assets and runs the tick again. It never drops an asset that another owner holds, and drops nothing when that would not make enough room.

**Preloading.** A scene lists assets of likely next scenes:

```json
"preload": ["harbor-models", "harbor-atlas"]
```

They load one at a time while the scene plays, without pausing it. The browser decodes them in its worker and native players in the asset thread. When the next scene activates, it keeps the assets that it requires or preloads itself, and the others go. A preload uses only free space and is the first to go under pressure. One that fails or does not fit writes a warning, and the next scene then loads the asset as usual. Preloads do not appear in the snapshot, because each device finishes them at a different tick.

**Script cycles.** A closure stored in an object that it captures would never be freed. The script host rejects such a script with its line and column, and [frees the memory](#script-limits).

`rgine soak` repeats a scenario and fails when memory grows. See [the memory soak](verification.md#memory-soak).

## Release protection and threat model

Use `rgine export --harden` or set `harden: true` in the MCP
`build_export` request to compact the packaged Rhai scripts. The exporter uses
Rhai's tokenizer, validates the resulting project, and recalculates content
hashes before publication. The option applies to static web folders, itch.io
ZIPs, native desktop and Android packages, and iOS Simulator development
packages. Native release builds enable it by default. Native development
builds keep scripts readable unless explicitly hardened. Game WGSL shaders
and HUD documents ship as authored on every target. The artifact manifest
and build report record original and packaged script bytes. Native player builds
strip public symbols
from the package while keeping a matching debug image outside it. Release
archives retain the original scripts and line maps for `rgine explain-error`.
Authored scripts and the ordinary cook cache retain their source text.
Packaged script text remains readable and retains identifiers and string
literals.

Use `rgine export --encrypt-assets` or MCP `build_export` with
`encryptAssets: true` to protect cooked media in a static web directory or
itch.io ZIP. AES-256-GCM authenticates each deduplicated payload and its
plaintext content address. The browser opens media through Web Crypto before
passing the bytes to the existing runtime digest check and decoder.
Encrypted exports require a secure browser context, such as HTTPS or
localhost. The exporter generates a fresh key for each build and embeds it in
`project.json` for local play without a key server. Encrypted builds therefore
produce different bytes on each export. Source files and the cook cache retain
their normal representation. Package-size budgets count encrypted bytes.
[Web Crypto AES-GCM parameters](https://developer.mozilla.org/en-US/docs/Web/API/AesGcmParams).

`rgine verify --package PATH` verifies content-addressed payloads in an
exported web folder. For a ZIP, point it at the extracted directory. It checks
the stored digest, opens encrypted media, and checks the authenticated
plaintext digest. Verification assumes a trusted package index. Someone who
can replace the index and its bundled key can create a new valid package.

Release builds may strip symbols, optimize and obfuscate code, bundle scripts into a compact runtime format, and encrypt selected cooked data or asset packs. Treat these as friction against casual inspection and extraction. A client-controlled game must contain the material needed to run and the logic or key path needed to decrypt its content, so a determined player can inspect runtime behavior or recover data; encryption cannot make client-side code or content undecompilable. Do not place signing credentials, service secrets, or authoritative economy logic in a client build. Use server-side authority for valuable secrets or competitive state. Keep project sources readable and editable in the game repository; protection applies to shipped artifacts. Record enabled protection steps in the build manifest and test that each target can still load content offline where offline play is supported.

## Saves and native services

### Native audio output

The native runtime exposes `AudioMixer` as a device-independent PCM mixer. Decode WAV data and enqueue voices away from the audio callback, then call `render` with a caller-owned interleaved stereo block. Sound effects are decoded when they start. Music plays from the bytes of its asset, so a long track starts at once. It still counts at its decoded size. Rendering allocates no memory, resamples linearly to the configured output rate, applies equal-power pan and gain, mixes a bounded number of voices, clamps output, and retires completed voices. Invalid or over-limit WAV files fail before a voice is queued. The default decoder accepts mono or stereo, uncompressed 8-bit or 16-bit PCM at 8–384 kHz. An instance bounds voice count at 256 and decoded sample memory at 128 MiB.

Enable the optional Cargo feature `rgine-runtime/audio-device` to use `AudioOutput::open`. It selects the OS default output device through CPAL, supports F32, I16 and U16 device output, and converts mono or multichannel device layouts from the stereo mix. `play_wav` decodes on its caller and hands bounded voices through a nonblocking queue. The callback accepts at most eight queued voice commands per audio block and uses a fixed stack buffer for conversion. Master gain changes apply on the next callback. `clear` schedules all active voices to stop at the next callback. Tests cover gain control, mono, stereo and multichannel output without requiring an audio device. The backend and CPAL are Apache-2.0 licensed. CPAL 0.18.2 declares Rust 1.85 support, below Rgine's 1.89 minimum, and documents Android, iOS, macOS, Windows, Linux and browser backends. This feature currently covers native OS device output. The no-default-feature runtime stays headless and has no CPAL dependency. Device selection, callback scheduling policy, suspend/resume, streaming compressed music, effects, bus routing and real-device checks remain open.

#### Audio cue variation

Define an audio cue in `game.toml` to choose among recordings and apply a
volume and pitch range for each occurrence.

```toml
[audio_cues.footstep]
clips = ["footstep-soft", "footstep-hard"]
volume = [0.65, 0.9]
pitch = [0.92, 1.08]
```

Declare each clip as a WAV asset and include every clip in the playing
scene's `required` or `streamed` list. Use `sound: "footstep"` in Rhai.
Using a WAV asset ID directly still plays it at its default gain and rate.
Cue IDs are distinct from asset IDs. A cue accepts 1 to 32 unique clips.
Volume ranges from 0 to 4 and pitch is a playback-rate multiplier from 0.25
to 4. Both ranges default to `[1.0, 1.0]`. Pitch also changes duration.

The replay seed, fixed tick, scene, cue ID and script phase determine the
clip and the two independent draws. Retries use the same values without
advancing a random generator. The snapshot carries the chosen asset as
`sound` and its `soundPlayback` gain and pitch. A streamed cue requests
only the selected clip for that tick. Browser variation playback releases
its decoded buffer after the source finishes. Cues apply to ordinary
one-shot sounds.

#### Scene music

Set `"music": {"asset": "theme", "gain": 0.8}` in a scene to loop a WAV asset
while that scene is active. Gain ranges from 0 to 4 and defaults to 1. The
asset joins the scene's `required` list. A change to a scene naming the same
asset continues the track, a different asset replaces it and a scene without
music stops it. Suspension pauses the track in place. Snapshots report the
active scene's setting under `music`. The browser starts it after the first
input that allows audio. The whole track is decoded, at 8 bytes per sample
frame on native, and counts toward the 128 MiB mixer limit.

#### Spatial sounds

Return `spatial_sound: #{asset:"bell", position:[2.0,0.0,-1.0], gain:0.8}`
from an active Rhai step. The WAV asset must be required or streamed by that
scene. Emit one spatial cue per step and leave the ordinary `sound` field
empty on that step. The position is world-fixed. The camera acts as the
listener. Gain defaults to 1 and falls off inversely with distance outside
one world unit. Stereo pan follows the listener's right vector with equal-power
gains. Stereo source files are downmixed to mono before spatial playback.

Native and Wasm snapshots expose live spatial voices under `audio.voices`.
The tick-based lifetime tracks the authored PCM duration. Each clip is limited
to five seconds. The runtime retires the oldest voices at 32 live voices or
16 seconds of total clip duration. Streamed input is held for cue delivery,
then released. Suspension, scene replacement and reload clear spatial voices.
Invalid cues and malformed WAV payloads fail before the tick commits.

The browser updates Web Audio pan and gain as the listener moves. Native
players submit new cues while their streamed payload is available, then send
the current `Snapshot::spatial_voices()` set to the mixer each committed tick.
The native mixer updates pan and gain by voice ID and retires absent spatial
voices without clearing ordinary cues. Device output passes a fixed-capacity
snapshot through its bounded command queue to the callback. Installed-device
playback and queue latency under device stalls remain unverified.

For browser checkpoints, set a stable `save_id` in `game.toml`. A Rhai step can return a complete `checkpoint` object of up to 256 KiB alongside `state`. The browser replaces one IndexedDB slot per save ID and origin. On the next launch, a saved object arrives through `event.input.saved` on an initial step after entry. Keep a payload version in the game and handle missing data. In headless replays, supply `input.saved` explicitly and assert the emitted `/checkpoint`. The browser reports unavailable storage and allows play to continue. This initial bridge covers one snapshot slot. Multi-slot transactions and native host integration remain separate work.

The IndexedDB record version describes the storage format. The game manages
its own payload version. If startup cannot read or restore a checkpoint, the
player retains the saved data and disables checkpoint writes for that session.
Each write checks for a newer record version within its read-write transaction
so a second tab can upgrade a record without an older tab downgrading it.
Same-version writes still replace the whole checkpoint in commit order. A
transient write failure allows a later checkpoint to retry.

A game can emit a migrated checkpoint while handling the startup restore.
The browser commits it before publishing readiness and starting the frame
loop. A game that accepts the current payload format can skip the write by
omitting `checkpoint`.

The browser save store also exposes `migrate(slot, version, update)` for atomic synchronous schema upgrades and `replace(slot, version, payload)` for complete versioned snapshots. Migrations reject newer records, and a thrown upgrade leaves the old value intact. Use stable slot names and keep migration callbacks deterministic; do not perform network or asynchronous work inside the callback.

Provide an asynchronous save-slot interface with versioned payloads, transactions, migrations, and explicit failure results. Use embedded SQLite in the app data directory for native players. Use IndexedDB in browsers for the initial save contract, with the same logical slot schema and explicit handling for unavailable/quota-limited storage. Consider SQLite WASM backed by OPFS if a game needs SQLite-specific browser behavior and the browser matrix supports it. Keep runtime saves, project metadata, and tool caches independent. [MDN IndexedDB](https://developer.mozilla.org/en-US/docs/Web/API/IndexedDB_API), [SQLite WASM persistence](https://sqlite.org/wasm/doc/trunk/persistence.md).

Expose lifecycle events and allow games to checkpoint committed state during play, with suspend as an additional opportunity to flush. When a game consumes a claim, store the resulting balance and claim consumption in one transaction, keyed by an operation ID if callbacks or retries can repeat it. Legacy data adapters read source saves, validate the converted state, and mark an import complete only after its destination commits. Keep installed-app upgrade tests tied to the original identity and signing configuration when a game needs to preserve data on upgrade.

Define services by capability, such as achievements or rewarded ads. Opt into the concrete provider per target. Tooling validates configuration and build-time SDK availability. Keep account and signing credentials outside project files. Use fake providers in preview/CI, and expose vendor-neutral status, lifecycle events, and declared fallbacks for unsupported targets. Publish adapter compatibility with engine versions. A game receives a shared adapter fix when it takes the compatible engine update and ships a rebuilt artifact. [Steamworks SDK](https://partner.steamgames.com/doc/sdk).

For rewarded ads, distinguish availability, request acceptance, closure, and confirmed reward. Return a correlated attempt ID and an explicit result for cancel, failure, or unavailable. Use controllable fake results in scripts and test sessions. The game owns its claim rules and commits any confirmed credit through its save transaction.

The runtime supports the opt-in `[services]` setting `rewarded_ads = "fake"`.
Rhai requests a reward by returning `services: [#{capability: "rewarded_ads",
attempt: id}]` on an active tick. The host or replay supplies results with
the same capability and attempt ID. Scripts receive the accepted sequence in
`event.services` after correlation. A confirmation needs a prior acceptance.
Confirmation, closure, cancellation, failure and unavailable results settle
the attempt. The runtime ignores stale, duplicate and out-of-order results.
It commits request state with the tick. Rejected updates preserve the request
for retry, and leaving a scene drops that scene's pending request.

A session allows one pending request and up to 4,096 unique attempt IDs.
A tick accepts at most 16 fake callbacks. Inspection exposes the current
attempt under `services.rewardedAds`. A browser HUD can trigger fake outcomes
through `data-fake-reward` controls. A game saves its confirmed credit through
the existing checkpoint contract. Attempt IDs belong to the live session.

`review_prompts = "fake"` opts into a second capability without a platform SDK.
Scripts request `review_prompts` with an attempt ID and receive `accepted`,
`closed`, `cancelled`, `failed` or `unavailable` callbacks. A review prompt cannot
confirm a reward. The pending request and provider declarations appear under
`services.reviewPrompts` and `services.providers` in snapshots used by replay,
CLI and MCP preview. `services.diagnostics` counts ignored callbacks and records
the last callback, outcome and reason. Diagnostics commit with the tick. The
browser HUD can send fake review outcomes with `data-fake-review` buttons and
display the last callback with `data-service-diagnostic="last_callback"`.

## Rebindable controls

Add `[input]` to `game.toml` to give the players a **Controls** menu. The web
player shows a button for it and native desktop players open it with F1. A HUD
button with `data-controls` opens it on every platform and replaces the web
player's button. iOS and Android players show their own button when the HUD has
none. The game keeps running without input while the menu is open.
Set `input.hide_default_menu_button = true` when the game places its own button
on selected HUDs. Desktop players still accept F1.

Projects can override the defaults of every control. Each device list is
optional. An empty list removes its default assignments.

```toml
[input.bindings.interact]
keyboard = ["KeyE"]
mouse = [0]
gamepad = [{mapping = "standard", button = 2}]

[input.bindings."move.left"]
keyboard = ["KeyA", "ArrowLeft"]
gamepad = [{mapping = "standard", axis = 0, direction = "negative"}]

[input.bindings."look.stick"]
gamepad = [{mapping = "standard", stick = "right"}]
```

| Input | Written as |
| --- | --- |
| Key | Physical key code of the browser, such as `KeyE` |
| Mouse button | `mouse` with browser numbers. 0 is left, 1 middle and 2 right |
| Controller button, stick or axis | `button`, `stick` or `axis` with `mapping = "standard"` and the browser's numbers. `direction` takes half of an axis |
| Raw joystick | The same with `mapping = "raw"` and the reported name in `device`. Raw joysticks have no defaults and no `stick` |

The engine controls are `move` and `look`. Each has four directions, such as
`move.left` or `look.up`, and one `stick`. Actions and declared buttons use
their own name. An `axis` control has `NAME.negative`, `NAME.positive` and
`NAME.axis`. An `axis2d` control has the four directions and `NAME.stick`.

Sticks have a dead zone, and the triggers of a standard controller are analog.
A controller that appears, or returns after a loss of focus, must release its
buttons and center its sticks before they act. Browsers and operating systems
may reserve some controls.

A build with a `save_id` keeps the changes with the saved game, in IndexedDB
or SQLite. Records from before several players existed load as player 1. A
record that no longer fits the project leaves the defaults in place. If
storage is unavailable, the active session retains its changes. Refresh live
preview after editing the project's defaults. A physical device compatibility
matrix remains open.

### Virtual controller and remapping

Input passes through three layers. Game scripts see only the last one.

1. **Devices.** Keyboard, mouse, touch controls, controllers and joysticks report physical state.
2. **Mapping.** The project's defaults and the player's changes connect physical inputs to virtual controls. Each player has a separate mapping.
3. **Virtual controller.** The game reads named controls for one player or for all players.

`InputMapper` in `crates/runtime/src/input_map.rs` owns the first two layers for
native and web players, so both follow the same rules.

```toml
[input]
max_players = 2                    # 1 to 8, default 1
join = "automatic"                 # or "press"
remap = "free"                     # or "fixed-layout"
remap_targets = { macos = "fixed-layout" }
layouts = ["standard-gamepad", "keyboard"]
menu = ["pause", "confirm"]

[input.controls]
boost = { kind = "button" }
steer = { kind = "axis" }
aim = { kind = "axis2d" }

[input.players.2.bindings."move.left"]
keyboard = ["ArrowLeft"]
```

Existing actions are buttons and need no entry in `controls`. Player 1 uses
`input.bindings`. The other players share its controller defaults and have
keys only from their own table, because all players share one keyboard.

| `event.input` | Value |
| --- | --- |
| `actions` | Buttons pressed in this tick, by any player or device |
| `held`, `released` | Buttons that are down, and buttons that went up. A letter or digit whose action has the same name counts too |
| `movement`, `look`, `axes` | The device pushed furthest. Look values add up |
| `sources` | `action`, `device` and `player` of each press. Player 0 has no place yet |
| `players` | One entry for each place, with `player`, `status` and the same control fields |
| `pointers` | Contacts and mouse events of this tick in the order they happened |

A script reads `event.input.players` for play and the global fields for menus.
[`fixtures/players`](../fixtures/players/gameplay/src/lib.rs) does both.

| Join | Rule |
| --- | --- |
| `automatic` | The keyboard serves every player with keys. Each controller goes to the first player without one. Touch belongs to player 1 |
| `press` | A device takes the next open place when one of its buttons is pressed. That press reaches the game as the player's |

When a player's controller disconnects, the status becomes `disconnected` and
the place stays reserved. The same controller returns to it. Input from
another device of that player also ends the state.

| Style | What the player can change | Rules |
| --- | --- | --- |
| Free ("PC") | Any button or direction to any key, mouse button, controller button or half axis. Whole axes and sticks to another axis or stick | A conflict is reported and changes nothing. A control can be left unassigned |
| Fixed layout ("console") | Which control sits on each position of a device in `layouts` | Assigning an occupied position swaps the two. A swap needs two controls of the same kind. Every control stays assigned. Raw joysticks are ignored |

- `remap_targets` selects another style for single targets, for example free on desktop and fixed layout on consoles.
- Controls in `menu` keep their default inputs. In the free style a player can add one more, and in the fixed layout they stay in place. A player cannot lock themselves out of the settings.
- Set `input.physical_controls` to list the controls that players can bind. It accepts built-in and declared control names or individual channels such as `look.stick`. Other declared actions remain available to HUDs and replays. Omitting the list keeps the default channels.
- `[input.keyboard_shortcuts]` maps physical codes such as `KeyQ` to button actions that can stay outside the remapping menu. The shortcuts produce presses and held input for player 1 with automatic joining, or global input with press-to-join. They reserve their keys across players and pause with gameplay input when the Controls menu is open.
- An HTML element with `data-prompt="jump"` shows the input of that control on the device in use. `data-player="2"` shows another player's.
- Replays record virtual controller values by player, so changing a mapping does not invalidate a replay. A step with only the single-player fields still means player 1 in a project with one player.
- In a replay, `held` and `movement` last for all ticks of a step. `actions` and `pointers` apply to its first tick.

## Pixel grid, touch controls and scripted 3D

Nine individual [gallery samples](../samples/gallery/README.md) run through the same runtime. Each scene sets a pixel-perfect [view style](#view-styles). A game that uses one grid everywhere can set it once in `game.toml`. [Verdant Reach](../samples/gallery/game/verdant-walk/README.md) demonstrates filtered material atlases, foliage wind, planar water reflections, an animated cascade, directional shadows, metal/roughness lighting, atmospheric scattering and distance fog.

```toml
[pixel]
width = 256
height = 224
lock = "expand"
```

Omit this section for the standard resolution. Both dimensions are configurable positive integers. The player chooses the largest whole number of device pixels per logical pixel that fits the constrained axes. It centres any remainder and leaves black bars. If even 1× cannot fit, the view shrinks fractionally with nearest sampling. The canvas or window always has the display's own resolution, so other cameras stay sharp. HUD text and controls use independent CSS coordinates.

This is the default for every scene. A scene or camera replaces it with its own [`view_style`](#view-styles), including `{"kind":"realistic"}`.

| Lock | Result |
| --- | --- |
| `width` | Keep logical width, adapt height and preserve the base horizontal field of view. |
| `height` | Keep logical height, adapt width and preserve vertical field of view. |
| `fit` | Keep both dimensions and add bars where needed. |
| `expand` | Fit the full base area and reveal additional logical pixels along either axis. |

<a id="pointers-in-the-scene"></a>In a project with an `interact` action, a mouse click on the scene captures the mouse to look around. Set `"free_mouse": true` in a scene where the player clicks on things instead, such as a board or a garden. The mouse then stays free and its clicks reach the script in `event.input.pointers`, as touches do.

The scene's minimum horizontal field of view can widen the camera for portrait displays. Use `event.viewport` for logical coordinates and safe area insets. Surface pointers map through the same scale and offsets. Clicks in the bars can produce coordinates outside the logical view. A project controls how to fill additional space. The arcade centres the playfield with a finite decorative border around its 2D backgrounds.

The [sprite contract](#sprite-contract) covers logical coordinates, scrolling, transforms, atlas selection and filtering.

Use these controls inside a scene HUD. Declare the button action in the manifest. Use CSS to position additional controls and handle safe areas.

```html
<div data-stick="move" data-deadzone="0.14" aria-label="Move"></div>
<button data-button="press" data-action="jump">Jump</button>
```

Canvas HUDs accept `data-button="press"`, which activates on contact, but not
sticks or `hold`. There, a script can build its own stick from
`event.input.pointers`, which lists contacts outside HUD buttons in viewport
pixels. `event.input.touch` is true after a touch and false after a mouse
press, so a scene can show touch controls when they are needed. Outside buttons
the browser host also sends `interact` for a tap. A script with its own touch
buttons can give them separate action names and ignore that one.

Add `data-floating` to a `move` stick to cover the left half of the screen. The stick then appears where the finger lands, and the finger moves around that anchor. Its full strength is 44 CSS pixels away. A finger that lands anywhere else outside the buttons turns the camera, as in a HUD with `data-move` or `data-look`, and sends no `interact`. Place the stick before the buttons in the HUD so that buttons over it stay reachable. The faint stick of an idle control rests at the bottom left. Set `--anchor-x` and `--anchor-y` in CSS to move it. First-person games should use this layout.

```html
<div data-stick="move" data-floating aria-label="Move"></div>
```

A `look` stick produces look deltas. A `hold` button repeats its action each simulation step. Each active control captures one pointer, so players can move and act simultaneously. The host clears contacts on cancellation, focus loss, resize and scene replacement.

For 3D scripts, a mesh entity with `movable: true` accepts a frame pose in `poses[entity_id]` with world x, y, z and yaw in degrees. Omitted poses fall back to the authored position and zero yaw. A native module can also [turn the mesh in any direction](native-game-modules.md#rotations). Set `state.hidden[entity_id]` to hide an entity. The renderer retains vertex data on the GPU, updates a small transform buffer and draws each visible moving mesh. A movable mesh requires a registered RGM asset. Its script owns collision and cannot attach static bounds.

`event.target` is the nearest entity with authored `bounds` within three units of
the centre of the view. Moving meshes have no bounds. To hit them or anything
farther away, test your own shapes against `event.aim`, which holds the `origin`
of the main camera and its unit `direction`.

### Point and spot lights

Use `local_lights` in a scene's `lighting` settings. A point
light radiates in all directions. A spot light adds a direction pointing
out from the light and two cone half-angles in degrees. The inner angle
has full strength and intensity tapers to zero at the outer angle.
A rectangular `area` light uses `direction`, `up` and two world-space
`size` values. Four samples approximate its diffuse and specular response.

```json
{
  "ambient": [0.08, 0.08, 0.08],
  "local_lights": [
    {"kind": "point", "position": [0, 2, 0], "color": [1, 0.5, 0.2], "range": 8},
    {"kind": "spot", "position": [3, 2, 0], "color": [0.3, 0.5, 1], "range": 12,
     "direction": [0, -1, 0], "inner_angle": 14, "outer_angle": 28, "intensity": 2, "shadows": true},
    {"kind": "area", "position": [0, 3, 0], "color": [1, 0.8, 0.6], "range": 9,
     "direction": [0, -1, 0], "up": [0, 0, 1], "size": [3, 2]}
  ]
}
```

Colors are linear RGB. Intensity defaults to 1 and accepts values from
0 to 32. The falloff is zero beyond the range in world units. These lights
affect diffuse and PBR geometry in the main and planar reflection passes.
Set `entity` to an entity ID to switch the light off while that entity is
hidden. A scene can list up to 32 lights when all but eight name an entity.
The first eight that are on light the scene. With `shadows: true`, supported
tiers allocate depth tiles to point and spot lights in authored order, up
to the [tier limit](#rendering-tiers). A point light uses six projections
and a spot uses one. Area lights illuminate without a shadow map. Use
`set_lighting` in an MCP edit batch to author local lights. Direct lighting
on water remains open.

### Tilemaps

Add a `tilemap` to a scene with a PNG `atlas`. Choose the atlas tile size,
the displayed cell size, and the side length of each square chunk.

```json
{
  "tile_size": [16, 16],
  "cell_size": [32, 32],
  "chunk_size": 2,
  "layers": [
    {"id": "ground", "chunks": [{"at": [0, 0], "tiles": [1, 1, 2, 0]}]},
    {"id": "canopy", "phase": "foreground", "chunks": [{"at": [0, 0], "tiles": [0, 3, 0, 0]}]}
  ]
}
```

Chunks contain a row-major list of tile IDs. ID zero is empty, and atlas
tiles are numbered from one, left to right and top to bottom. Chunk and
cell coordinates can be negative. The renderer draws background layers,
scripted sprites, then foreground layers. Each phase preserves layer
order and skips tiles outside the logical viewport.

Rhai can return `tiles: [#{layer:"ground", cell:[1,0], tile:0}]` to change
a declared cell and `tilemap_offset: [-32,0]` to scroll the map in logical
pixels. A tick validates all edits before applying them, updates only the
affected chunks, and accepts at most 256 distinct cell edits. Compatible
reloads preserve edits; scene entry or a changed map definition restores
authored tiles. MCP scene inspection and batch editing use the same schema.

Each map has up to 16 layers, 512 chunks and 65,536 cells. The renderer
reuses the existing sprite batch and skips vertex uploads when the map,
sprites, sprite camera and viewport are unchanged. When they change, it rebuilds the
visible batch. Streaming tile data and tile collision remain open.

### 2D lighting

Add `lighting_2d` to a scene with a sprite atlas. Set `sprites` to true to
light scripted sprites and set `lit` to true on any tile layer that should
receive light. Other layers and the HTML HUD keep their authored colors.

```json
{
  "ambient": [0.12, 0.14, 0.2],
  "sprites": true,
  "lights": [
    {"position": [128, 96], "radius": 72, "color": [1, 0.6, 0.35], "space": "tilemap"}
  ]
}
```

Positions and radii use logical pixels. `tilemap` lights follow the map
offset and require a tilemap. The default `viewport` space stays fixed to
the viewport. Up to eight radial lights add falloff-weighted linear RGB
to the ambient term, which multiplies the atlas color. Intensity defaults
to 1 and accepts values from 0 to 8. Lighting preserves sprite alpha and
draw order. Use `set_lighting_2d` for revisioned edits through MCP. 2D
shadows and normal-map lighting remain open.

### Mesh level of detail

An unskinned movable mesh can declare up to four alternate registered RGM
assets in `components.lod`. Use one rule for the whole list.

- **Screen space.** `[{"screen_height":0.03,"asset":"coarse"}]` switches
  to the coarse mesh when the detailed mesh's projected bounds span 3% of
  the viewport height or less. List levels by decreasing screen height.
  The projection uses the current camera, actor transform and field of view.
  An additional 10% of coverage is needed to switch back to prevent rapid
  toggling. Bounds crossing the near plane use the detailed mesh.
- **Distance.** `[{"distance":25,"asset":"coarse"}]` uses the coarse mesh
  from 25 world units onward. List levels by increasing distance. The renderer
  measures from the current camera eye to the actor's origin.

Both rules reuse the selected mesh in the main, shadow and reflection passes.

By default, all variants join the scene's required assets and stay resident
until the scene releases them. Set `"stream_distance_lod": true` in scene
JSON to load distance LOD on demand for unskinned movable entities. Set
`"stream_screen_lod": true` and add a positive `components.lod_radius` on
each streamed screen-space entity to project an authored sphere before the
detailed mesh is resident. The main camera selects one mesh family per actor
for every view. A family includes the mesh and its animation frames. Crowd
variants remain resident.

The selected families and their dependencies share the `lod` lease in the
preview and replay asset reports. On entry, reload or a tick that crosses a
threshold, the runtime admits the new family under the CPU and GPU budgets.
The tick waits for missing assets through the player's existing transfer path.
Failure preserves the previous selection and frame. Replacing the lease releases
an unselected family unless a separate owner still needs it. Leave its IDs out
of the scene's explicit `required` list to defer them. All referenced families
ship in the cooked package. Budget for both the old and new CPU payloads during
a switch.

Actors using the same mesh and material share resident geometry and draw calls.
The renderer rebuilds the geometry buffers when a streamed selection changes
and retires the previous buffers after GPU work completes. Mesh switching
leaves collision and target IDs unchanged. Projected-error selection,
per-quality thresholds, transition blending, skinned alternatives and
on-demand crowd LOD remain open.

For occlusion culling, mark up to 16 static, opaque, vertex-color box entities
with `components.occluder: true`. A world camera skips a bounded mesh or box
only when every bounding corner falls behind the same occluder. Near-plane
intersections and skinned meshes retain their draws. The shadow and reflection
passes retain the original instances. Compatible consecutive static parts
share a draw call, and movable entities continue to batch by shared geometry.
Profiles expose occluded entities, mesh draws, instances and target memory.

### Mesh frames

A movable mesh can switch between whole meshes, for example the poses of a walk
cycle. List the others in `components.frames`. A script picks one per tick with
its number. 0 is `asset`, and so is an entity left out.

```rhai
#{state: s, frames: #{hero: s.walk / 6 % 8}}
```

Every frame is an RGM asset of the scene. Entities that show the same frame share
one draw call, so many small figures cost less than skinned ones. Memory grows
with the number of frames. An entity can have 64 meshes in total. A LOD level can
have its own `frames`. A shorter list plays in the same time as the detailed one.
There is no blending between frames, and skinned meshes cannot use them.

### Crowds

A crowd draws up to 8,192 figures that walk along closed paths. The engine places
them, so the script does no work per figure.

```json
"crowds": {"people": {
  "count": 600, "speed": [1.0, 1.7], "stride": 1.4,
  "members": [{"asset": "walker-0", "frames": ["walker-1", "walker-2"],
               "lod": [{"distance": 30, "asset": "walker-far"}]}],
  "paths": [{"points": [[-20,0,6],[20,0,6],[20,0,9],[-20,0,9]], "width": 1.5}]
}}
```

Each pose depends only on the figure's number and the clock. A crowd has no state
to save, and replays repeat it exactly. `width` spreads the figures around the
line, and longer paths carry more of them. The members are shared out evenly.
`stride` is the distance walked in one cycle of the frames.
`"groups": {"count": 4, "length": 3}` starts the figures in four groups at equal
distances along the paths, each three units long. With one speed the groups stay
together, for example to cross a street.

Return `crowds: #{people: #{count: 200, tick: s.clock.to_float()}}` to show fewer figures or
to run their clock from the script, for example to pause them. `count` cannot
exceed the scene's. Figures have no ID, collision or picking. Optional
`"avoidance": 0.45` gives them a personal-space radius in world units: nearby
walkers shift sideways before their authored routes meet. This bounded visual
steering is recomputed from the crowd clock, including across crowd groups, so
replay and saves remain deterministic. The radius must be from 0 to 2. It does
not plan paths around obstacles or replace the authored routes. Figures cast
shadows and appear in every camera that shows the world.
They are not culled, so give distant figures a coarse mesh.

A Rust module can place every figure itself, for example to simulate people who
react to each other. Leave out `paths` and `speed`, and send
`CommandV1::CrowdFigures` in each tick with the position, yaw and walk cycle of
each figure. The list can be shorter than `count`, and an update without the
command shows nobody. A figure keeps its place in the list, because the engine
blends its pose between two ticks and picks its member by that place. Snapshots
and replays show the number of figures under `crowdFigures`. The poses are not
saved, so keep what the simulation needs in the module's state.

### Skeletal animation

Declare `skeletons` by ID in a scene. Each skeleton contains a list of joints
with stable IDs, optional parents, and local bind translations and rotations.
Rotations use `[x,y,z,w]` quaternions. Joint declarations can appear in any
order. Each skeleton has a `clip` with a duration in simulation ticks, an
optional `loop` flag and tracks keyed by joint name. Tracks contain
`[tick,value]` keys for translation and rotation. Sampling uses linear
translation and spherical quaternion interpolation. Missing channels use
the bind pose. Non-looping clips hold their last pose. The scene clock starts
at zero on entry, pauses with the simulation, and survives compatible reload.

A movable mesh can declare `skin` with its skeleton ID and one weight record
per RGM triangle-list vertex. A record contains up to four named joint
influences whose weights sum to one. The renderer applies the sampled joint
transforms relative to their bind pose and uses the result in the main,
shadow and reflection passes. Surface normals come from the deformed
triangles. Scene validation caps the workload at 256 joints and 8,192
skinned vertices. The current renderer skins on the CPU and updates a
visible mesh when its clip tick or solved skin palette changes. Browser render stats expose
`skinUploadBytes` and native render profiles report `peakSkinUploadBytes`.
Snapshots expose joint positions in rig space and sample ticks under
`skeletons`. The entity pose is applied separately by the renderer.

The original [animation fixture](../fixtures/animation/stage.json) exercises
joint inheritance, weighted deformation and a blend between two clips.
glTF skin import and a GPU path remain open.

#### Clip selection and blending

A skeleton can declare up to 64 more clips by name under `clips`. They use the
format of `clip` and share its limit of 16,384 keys. Each skinned entity of
that skeleton then has its own clip and clock, even when several entities share
the skeleton. It starts with `clip`, which scripts select as `default`.

```rhai
#{state: state, animations: #{hero: #{clip: "run", blend_ticks: 8}}}
```

`update` returns `animations`, a map from entity ID to a selection:

| Field | Meaning |
| --- | --- |
| `clip` | A name from `clips`, or `default` |
| `blend_ticks` | Ticks to blend from the current pose. The default of 0 switches at once |
| `start_tick` | Clip tick to start at, up to its duration. The default is 0 |
| `restart` | Start again even if the clip is already selected |

- An entity left out keeps its clip. Selecting the current clip again changes
  nothing without `restart`, so a script can return its selection on every tick.
- The new clip shows its start tick in the frame that selects it. With a blend,
  that frame still shows the old pose. The new clip has full weight after
  `blend_ticks` more ticks.
- The old clip keeps playing during a blend. A new selection during a blend
  starts from the pose on screen, so the motion has no jump.
- `event.animations[id]` holds `clip`, `tick`, `finished` and `weight` from the
  end of the previous tick. `finished` is true once a clip without `loop`
  reaches its end. `weight` is the share of the selected clip and is 1 outside
  a blend. Entities whose skeleton has no `clips` are absent. Snapshots add the
  joint positions in rig space under `animations`.
- Selections work on `enter`, `step` and `reload`, and pause with the
  simulation. An unknown entity or clip rejects the tick, as does a selection
  in the tick that leaves the scene.
- A compatible reload keeps clips, clocks and blends. An entity whose clip was
  removed returns to `default`.

`skeletons` in the snapshot always shows `clip` on the scene clock, without
selections. Saves do not include selections, so select the clip again on `enter`.
Playback speed, weighted mixes of clips that stay active, joint masks and root
motion remain open.

#### Foot placement

A skinned entity in a 3D physics scene can declare a `foot_ik` list with
explicit hip, knee and foot joint IDs. Each chain uses a model-space pole
direction and a bounded downward ray from the sampled ankle. This chain
reduces its weight during the swing phase of the clip.

```json
{
  "id": "left",
  "hip": "thigh_l",
  "knee": "shin_l",
  "foot": "ankle_l",
  "pole": [0, 0, 1],
  "probe_above": 0.5,
  "probe_below": 0.6,
  "sole_offset": 0.05,
  "weight_keys": [[0, 1], [12, 0], [24, 1]]
}
```

The solver uses upward-facing fixed, solid 3D colliders such as terrain
triangles, slopes and stairs. It preserves both segment lengths, clamps
unreachable targets, and keeps the sampled ankle orientation. `weight`
defaults to 1 and can be set to 0 to preserve the authored animation.
Optional `weight_keys` multiply that weight at clip ticks so a swinging foot
can release contact. They apply to the skeleton's `clip`. Give other clips their
own keys with `clip_weight_keys`, such as `{"run": [[0, 1], [6, 0]]}`. A clip
without keys has weight 1, and a blend between clips also blends their weights.
A missing ground hit keeps the sampled pose. Each
actor gets its own solved palette even when it shares a rig with other
actors.

Snapshots report world-space joint positions under `footIk`, with
`grounded` for a solved ground probe and `clamped` when the probe target
exceeds reach. The runtime caches results for the same clip tick and actor
transform against fixed ground. Moving-platform contact, sole alignment to
terrain normals and pelvis adjustment remain open.

<a id="cpu-particle-emitters"></a>

### Particle emitters

A scene with an `atlas` can declare `particles` with a fixed `capacity`
of 1 to 4,096 and up to 32 named `emitters`. Each emitter selects an atlas
rectangle in `sprite` as `[x, y, width, height]`, a start and end `size`
in pixels, and a `lifetime` range of 1 to 600 ticks. Optional `velocity`
gives minimum and maximum 2D vectors in pixels per second. Optional
`acceleration` is a 2D vector in pixels per second squared. A
`continuous` block supplies `position`, `count` and `interval_ticks`.
Its schedule starts at scene entry, with the first emission after one
interval. An emitter can also specify `visual.color` as two linear RGBA
multipliers at the start and end of life. `visual.spin` sets clockwise degrees
per second around the sprite center. Color and opacity interpolate over life.

On an active tick without a scene transition, a Rust module with
`presentation` can request
`CommandV1::EmitParticles(vec![ParticleBurstV1 { emitter: "puff".into(), position: [40., 24.5], count: 6 }])`.
Each position coordinate accepts integer or fractional values. Bursts and
continuous emitters each have a separate limit of 256 spawn attempts per
tick. Unknown emitters and out-of-range bursts reject the update.

The runtime expires old particles before spawning new ones. Script bursts
run in array order before continuous emissions in emitter ID order. Full
pools drop incoming particles and count each overflow. Velocity and
lifetime sampling use the replay seed and tick. Suspension pauses aging and
emission. Entering a scene resets the pool. Reload preserves it when the
particle configuration, atlas ID and atlas grid dimensions are unchanged.

Particle positions are the top-left corners of square quads in logical
viewport pixels. The renderer draws them in the scene's sprite atlas batch
after script sprites and before foreground tiles. Draw order follows emission
order even when the pool reuses expired slots. Set an emitter's `lit` flag to
apply scene 2D lighting to its particles.

Set `particles.gpu` to true to evaluate motion, size, color, and spin on the
GPU on the standard and advanced tiers. The fixed-tick pool still owns
admission, seed, lifetime, and ordering. The renderer uploads one record per
live particle when pool contents change and draws the batch with instanced
quads. Between those changes, only the clock and viewport uniform needs an
upload. Portable devices use the CPU sprite path with the same authored
effect. Use `set_particles` through MCP to plan and replace the configuration.

Replay and preview snapshots expose `particlePool` counters and
`particleFirst`, the earliest live particle's sprite, position, size and
lighting flag, or null for an empty pool. CLI and MCP profiles report
capacity, final occupancy, peak sampled occupancy and overflows during the
measured frames. `particleUpdateUs` gives the CPU time of the particle step,
and [performance budgets](#performance-budgets) can limit it and the number of
live particles. Render reports include the selected particle backend, capacity,
GPU instance count, upload bytes, and buffer bytes. Prior CPU acceptance covers
source and web-cooked simulation, including expiration, slot reuse,
suspension, overflow and seeded motion. The web acceptance case checks
packaged rendering on both browser backends. GPU comparison captures and
effect profile measurements remain open.

### Transient presentation cues

A scene can set `presentation_capacity` to reserve up to 64 slots. On an
active step, a script can return `present: [#{text: "Field pulse", ticks: 30}]`.
The engine expires old cues before inserting new ones. Each cue holds up to
128 UTF-8 bytes for 1 to 600 simulation ticks. Full pools drop incoming
cues and increment an overflow counter. Game state and checkpoints are
independent of the pool. Suspension pauses cue lifetime. Entering a scene
resets the pool. Reload preserves it when the capacity is unchanged.

The preview snapshot reports `presentationPool` counters and the latest live
`presentationCue`. An HTML element marked `data-presentation` displays that
cue as plain text and clears when no cue remains. The browser's render stats
also report the current scene's pool counters. The CLI and MCP profilers
report maximum configured capacity, maximum live occupancy, final live count
and total rejected cues across measured frames. Before the measurement starts,
warmup can leave live cues in the pool. Its overflow counts are excluded.
Reports have a null `presentationPool` when no measured frame uses a pool.

An optional frame `camera` array sets world x, y, z, yaw and pitch in degrees. Zero yaw looks down negative Z, positive yaw turns right, and positive pitch looks up. Pitch must stay strictly between −90° and 90°. Use `fixed_camera: true` to disable built-in movement for a scripted rig. Static ray targeting uses the active camera. The sample uses these primitives for tracking jumps, driving and a fixed high-angle arena view.
