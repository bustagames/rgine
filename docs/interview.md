# Design interview

Decisions so far: keep the engine, shipped samples, and tests game-agnostic; use open-source dependencies with permissive commercial-use licenses; defer the visual editor; and start with a Mac development preview plus desktop browser export. Keep engine and game code in separate repositories. During development, sibling checkouts are sufficient when Codex's MCP connection explicitly points the engine CLI at the game project. Commit the canonical engine repository and full Git commit ID as the project's version pin; machine-local checkout paths stay ignored. The first installable target, parity budgets, and device matrix remain open.

**Logo and icons.** Use the copper logo as the engine default and the cyan version as an alternative. Use the Small page for favicons and native sizes below 64 pixels. Use the Big page for larger native sizes. A game can supply its own icon as a square PNG in `game.toml`.

**Gallery menu tags.** Show all nineteen games in one grid, including games
rendered on a pixel grid. A single selected tag filters the covers. Choosing
it again or choosing All restores the full list. Offer only tags that match a
current game. Sandbox can be added when a game fits it. Keep the keyboard and
controller choice within the visible covers.

**Gallery on phones.** Keep the menu and settings dynamic. Center the covers
inside the safe area in both orientations and let players scroll them. Open
games in landscape by default and keep Monster Match in portrait. On mobile
players and touch browsers, show the rotation hint on entry when the device is
held the other way.

## Round 1 · Workflow and authoring

**Production graphics and scaling.** Keep surface bindings on scene entities
and prefab components, with game-owned texture assets and engine-owned render
passes. Grade world color before drawing the HUD. Use authored probe surfaces
for the first dynamic bounce, with portable content based on baked maps.
Stream movable mesh families using one main-camera selection per simulation
tick. Require explicit opaque boxes for occlusion and retain shadow and
reflection geometry. Use Verdant Reach's dedicated pilot scene for captures
and budget measurements before making any threshold a release requirement.

**Development agent roles.** Coordinate one acceptance case from the main
Codex thread. Use Astra for architecture and independent review, Sol for
implementation, and Luna for bounded game-port tasks. The
[handoff workflow](test-plan.md#codex-agent-handoff) keeps the engine and game
changes in their own checkouts. Compare usage and rework on the first delegated
case before expanding the workflow.

### Effects authoring

For Verdant Reach, emitter shape and timing are scene data, the signal's light
response is WGSL source, and its motion and pulse come from Rust. Keep scene and
material changes in revisioned CLI and MCP batches and use the development
inspector for placement and live values. Use the existing HTML/CSS preview
for HUD edits. This covers the pilot's current changes with shared schemas.
Reversing a saved edit uses the prior values in a fresh batch so it can detect
an intervening revision.

Defer a full visual scene/UI editor. The pilot has no current requirement for
layout handles, drag-and-drop asset authoring or a separate serialized undo
stack. If those become necessary, add an editor over the same project
documents and revisioned commands. Measure authoring and recovery time in
the verification pass before reconsidering the scope.

### Release candidate

**Rgine 0.5 scope.** Use the `v0.4.23+dcbdb61` release as the baseline for
0.5. The changes since then include platform language selection and Chinese
text rendering, gallery credits and asset provenance, new and updated samples,
moving mesh rotation, and the walk grid. Use named asset bundles for packaged
builds across targets. The gallery uses one bundle per sample and one shared
bundle. Verify that the bundled gallery meets the itch.io file limit and
preserves on-demand loading and release of unused assets.

**Scope of 0.5 and 0.6.** Decided on 2026-12-30: close 0.5 with the work already
in progress and no other features. The original 0.6 scope covered smart cameras,
interfaces in the world, animated characters, phone textures and compressed
music. Cutscenes and ragdolls depend on the cameras and characters, so they
follow later. See the [checklist](checklist.md).

**0.6 development.** 0.5.27 has shipped and 0.6 work is underway. The
[0.6 sample playtest backlog](sample-playtest-0.6.md) tracks the requested gallery
changes alongside the engine work.

**UI layout importer.** Include reusable UI layout imports in the 0.6 backlog.
Keep the conversion in the versioned importer. Use serialized source files
and independent fixtures to test HUD layout, controls and repeat imports.

**Minor version changes.** Start the next minor at the first development
iteration after its predecessor ships. The builds numbered 0.5.28 through
0.5.34 were already in the 0.6 development cycle. The development manifest
switches to 0.6.0 with the button feedback work.

**HUD button feedback.** Use a quiet synthesized click and a small scale
animation on HUD buttons by default. Let games switch individual buttons to a
tint, disable their animation, and replace or silence the sound independently.

**HUD image fills.** Start a linear fill at a chosen edge or a radial fill
at a chosen angle and sweep direction. A fill amount can follow game state,
and the fill leaves the image layout and input area in place.

**Website updates.** Publish site changes automatically from `main`. The site
deployments reuse the latest stable release's playable gallery. A gallery update
goes through the engine release workflow.

**Asset pack compression.** Support packs that ship in the game, which must be
smaller without loading much slower, and packs that players download later,
which must be as small as possible. The first kind compresses each payload with
Zstandard, or zlib on the web. The second is one LZMA2 stream that the player
converts once. Audio stays lossless. A store, a download service and content
for already published games are later work.

Keep the source pin as the boundary for updating a game. Report save and module
declarations before changing the pin and verify installed upgrades against a
prior checkpoint. Use an ignored temporary cache for clean cook comparisons.
Keep candidate artifacts and evidence together so a reported result can name
the exact commit or ZIP it exercised. Treat a hosted draft, physical-device
runs, and measured performance as separate evidence gates. The candidate
workflow stages artifacts for review. Publication uses the release workflow.

**Linux release build timings.** Run the measurement on a fresh hosted runner
after the release exists. Attach the JSON to that release. Gallery deployment
and publication do not depend on the timing job.

| Question | Proposed default | What the answer determines |
| --- | --- | --- |
| Where should the first installable build run after desktop browser, and should its first test use touch, keyboard, or both? | Keep the order open until the target audience and available devices are set. | Toolchain and device priorities, browser fallback, touch controls, signing and packaging schedule. |
| What should a person be able to edit directly in the first version? | Use Codex/CLI and live preview first. Add a visual scene/UI editor later, sharing the same schemas and commands. | Editor scope and MCP operations. |
| How should a game select and resolve its engine version? | Decided: `rgine.lock` names an official version by its number alone, and games use that installed engine by default. To change or test the engine, it names a full Git commit instead, which tells several working trees apart. The checkout path stays a local setting. | Pin format, setup/link command, local override behavior, and release provenance. |
| Should a release build use a dirty engine checkout? | Require the exact clean commit from the project lock for release builds. Allow deliberate overrides for development preview and tests, and report the actual commit plus a hash of uncommitted changes. | Reproducibility and whether development exports need an explicit override. |
| Which agent actions should run without review, and which should be explicitly reviewed? | Let agents inspect, plan, validate, replay and profile; require the developer's normal approval for file changes and exports. | MCP capability and trust boundaries. |
| Which UI behaviors must HTML/CSS authoring support beyond semantic elements, text, buttons, images and responsive layout? | Begin with a portable documented subset and explicit state/action bindings. | Native/web rendering parity, accessibility, browser embedding tradeoffs, and import needs. |
| Which parts of gameplay state should survive script or UI reload? Are interpreted scripts sufficient, or are native extensions also needed? | Superseded by the [Rust-only decision](#rust-only-gameplay-decision). Compatible data edits stay live. Code changes can require a restart. | Script host, state migration, and reload behavior. |
| Do you need starter templates, promptable asset creation, or only importing and editing existing content first? | Start with one engine-owned sample and fixtures, then add workflows proven useful by those projects. | First-run workflow and content tooling. |

## Round 2 · Shipping and migration

| Question | Proposed default | What the answer determines |
| --- | --- | --- |
| Which OS versions, devices, browsers and stores are required? What frame rate, package size or startup time matters most? | Set concrete floors from the intended audience and accessible hardware. | Renderer tiers, storage/device matrix, delivery budgets and hardware test fleet. |
| What baseline and tolerance should the engine-owned samples use for visual and performance comparisons? | Pin sample content, build settings, and target hardware before enabling regression thresholds. | Screenshot baselines, performance budgets and reproducibility. |
| Which standalone workload should follow the first sample: 2D mobile UI, scheduled action gameplay, time-based progression, or first-person interaction? | Use small synthetic fixtures for all four, then build the first full sample around the most important workload. | Next implementation slice, device matrix and production content scope. |
| Which native integrations matter first for a shipping title? Do you need cloud or cross-device saves? | Use local save slots and fake providers first, then validate real providers in isolated platform builds. | Provider order, test environments and save model. |
| How should games author and select localized UI text? | The browser path uses game-owned catalogs in `game.toml`, an explicit fallback catalog, `?locale=TAG` for preview/export checks, `data-locale` buttons for in-game changes, and a versioned saved locale when `save_id` is configured. The first run follows the languages of the browser or system. Native players follow the same rules. Their exports get glyphs from the engine's Arabic, Japanese or Chinese font, or from fonts of the project, for the characters in its texts and in `characters` lists. A player loads those of the selected language. | Whether catalogs should move to separate files. |
| How should engine source, modules, templates and games be licensed and distributed? | Use MIT for Rgine and permissively licensed dependencies that allow commercial modification and use without reciprocal source-disclosure requirements. Track notices per target. | Dependency selection, module distribution and support commitments. |

**Port UI acceptance decision.** A port is not complete on a claimed target
until its authored UI is presented and interactive there and a comparable
full-frame capture includes both world and UI. Treat a gameplay replay or a
world-only screenshot as partial evidence. Missing shared UI behavior belongs
in the engine with standalone fixtures; keep target-specific fidelity gaps in
the game's conversion report. [Port gate](migration.md#ui-and-full-frame-parity-gate).

**Source metadata during imports.** Keep simple Godot groups, Unity tags and
layers, and glTF node extras in entity properties, where tools and the script of
a targeted entity can inspect them after import. Keep a fidelity finding until the project's gameplay,
physics or presentation mapping gives those values their intended effect.

## Round 3 · Production scale

**Rendering scope decision.** Include tilemaps, 2D lighting, light types,
baked lightmaps, light and reflection probes, global illumination,
post-processing, occlusion culling, batching modes, VFX and particle systems.
The engine owns the pipeline and exposes its controls through the game
configuration and MCP. User-scriptable pipelines and dedicated graphical
shader, pipeline and VFX graph editors are out of scope. Choose specific
algorithms and quality tiers using the pilot and target devices.

**Platform, rendering and extension decisions.** Define console interfaces
now and port after vendor agreements. Precompute global illumination on web
and mobile, and make it dynamic on desktop and consoles. Allow game-supplied
material shaders within engine-owned passes. The [Rust-only decision](#rust-only-gameplay-decision) replaces the earlier
choice to allow Rust modules alongside scripts. Key input by player and separate match state from each screen.

**View style decision.** One game can mix pixel-perfect and realistic scenes.
This replaces the earlier choice of one visual style per game. The developer
left the granularity open, and we chose to set the style on each camera with an
optional scene default. [Contract](architecture.md#view-styles).

**Generated project files.** A new project ignores common root-level exports,
temporary output, local settings and release symbols while keeping `game/`
authored files visible to Git. Validation and export report generated paths
that would enter version control. The default list is a convenience; projects
can keep additional authored files at the root.

**Failure decision.** Show failures in a dismissible error window with
copyable text on every platform. Dismissing it resumes play, and a persistent
failure brings it back. Keep release logs on the device unless sending is
enabled by the game and accepted by the player. Limit logging to 1% of frame
time. [Contract](architecture.md#failure-handling).

**Crash report email.** A game opts in with a `report_email` mailbox in its manifest. The error window opens a mail draft only when the player chooses the email action. Its body is the same copyable report, including recent log lines, and the player reviews it in the mail application before sending. No engine mail service or credentials are needed. Composer availability and URL length can vary by device; Copy remains the fallback.

**Memory, sprite, material and itch.io decisions.** Adopt the
[memory rules](architecture.md#memory-rules), [sprite contract](architecture.md#sprite-contract)
and [realistic materials](architecture.md#realistic-materials). Complete the
materials before global illumination. Accept web features only after a hosted
itch.io check.

**RGM3 format decision.** Store consecutive material sections with explicit
triangle counts, followed by position, linear color, UV, smooth normal and
handed tangent per vertex. Keep RGM1 and RGM2 decoders. The material-ID
namespace and source texture mapping remain open until PBR materials are
implemented. Blender and FBX import use authored normals and tangents when
present, and derive them from triangle geometry and UVs otherwise.

**Smooth-basis rendering decision.** Keep the 36-byte legacy GPU vertex and
allocate a separate normal/tangent buffer only for scenes that use RGM3.
Legacy scenes keep their prior geometry budget and face-normal shader path.
The new path has passed a Metal capture; browser backends and GPU memory
across scene changes still need verification.

**Sprite authoring defaults.** Keep the six-integer rectangle and use a
map for optional transforms. The sprite camera scrolls scripted sprites
in whole logical pixels independently of the tilemap and HUD. The 16-sheet
limit per scene, scale and pivot limits, and eight-bit tint and opacity are
initial implementation choices. See the [sprite contract](architecture.md#sprite-contract).

**CPU particle scope.** Use the fixed simulation tick and the scene's
sprite atlas for [2D emitters](architecture.md#cpu-particle-emitters).
Draw them between script sprites and foreground tiles. Choose particle
profile limits after measuring representative scenes across target devices.

**Feature priorities.** Runtime character IK, audio cue variation, physical
gamepad and joystick coverage, keyboard and controller rebinding, and FBX
import are required. Use configured local Blender for automatic GLB derivation
from `.blend` sources. Add reusable UI behavior to the engine when the first
game needs it. Defer multi-window support, advanced physics, navigation and
perception, VR inputs, and multiplayer. A real-time online game is expected
to drive the first networking implementation.

**Build and diagnostics priorities.** Add ADB inspection now for running Android
apps on devices and emulators. Plan named project build profiles and a desktop
build manager. Add a flagged debug build with a live hierarchy and temporary
object edits. Defer the interactive profiler, allocation snapshots, draw-call
stepper, physics debugger, stack-trace console and native debugger attachment.

**Android development package.** Start with an arm64 NativeActivity APK and a
local development key. Derive a stable application ID from `save_id` when set,
or the project name otherwise. Add an explicit application ID and release
credential selection before store export. The AAudio backend sets the current
development APK floor at API 26. An older Android floor would require another
audio backend or a separate optional player. The player currently assumes
Android's window-local content rectangle shares the surface coordinate system;
confirm the resulting viewport insets after rotation and system-bar changes on
hardware. Android release export stages an aligned APK for external signing.
It requires a clean pinned player receipt and saves compilation symbols outside
the package. Device graphics, audio, save paths, suspend/resume and signing
with project credentials need validation.

**iOS safe-area geometry.** Convert the host's screen-positioned content
rectangle to window-local coordinates and apply the shared bounded-rectangle
check before exposing viewport insets. If the host reports inconsistent
geometry, use zero insets for that frame. The installed iOS Simulator app
passed after this conversion change. Confirm rotation and system-bar updates
on hardware.

**Native HUD layout.** The first shared geometry stage treats a safe-area
container as fixed to the platform's inset rectangle; siblings retain the
full viewport and child offsets use their containing rectangle. The same
placed rectangles serve pointer hit testing. HTML/CSS parsing, text and image
compositing, and input routing must use this geometry before claiming native
HUD support. Compare the native result with the browser HUD in portrait and
landscape and keep a full-bleed sibling in the acceptance fixture.

The desktop/iOS and Android players parse the bounded authored HTML subset on
scene entry.
They retain text and stylesheet source, resolve pixel and percentage offsets
from inline and simple tag/class rules, and composite solid backgrounds and
direct text for positioned nodes and safe-area containers. The first text face
is bundled Noto Sans, with a retained glyph-mask pass; wrapping, nested text,
font fallback, shaping and bidirectional layout remain open. An installed iOS Simulator probe
samples the resulting GPU regions and injects a button tap through the normal
pointer queue; its declared action reaches the script. HUDs that need flow,
flex, grid or richer styling use the separate
[document layout](architecture.md#native-document-layout) on native hosts, so
the browser keeps its own layout and the web player does not grow. Richer
controls and physical touch confirmation are still needed.

The browser export should present the engine viewport through its canvas and
draw UI through the engine's shared layout and compositor. HTML and CSS are
authoring inputs, not a separately displayed browser overlay. Offscreen CLI
and MCP captures should include that same HUD. The current capture milestone
uses the native box and direct-text subset. The web player now selects that
same Rust renderer for HUDs limited to positioned boxes, direct text, simple
inline or tag/class stylesheet rules, safe areas and actions. Richer HTML
remains on the browser DOM
until layout, state binding, image drawing and controls move into the engine;
the target views are not yet equivalent for those HUDs.
For canvas HUDs, authored pixel lengths are logical display units. The shared
layout multiplies them by the target's display scale before rendering and hit
testing in physical pixels; safe insets are already physical. This keeps the
same visible offsets at 1× and 2× browser density and follows the native
window scale. Offscreen capture uses scale 1 unless a target-specific capture
scale is supplied in a future interface.
For pixel-grid browser exports with a supported canvas HUD, present the
low-resolution world as a nearest-sampled texture inside the full drawing
buffer, then draw UI at display resolution on the same canvas. Keep richer
HTML on the existing DOM path until the shared compositor supports it.
Use the same world presentation in offscreen captures. The capture dimensions
come from the session's physical surface viewport; HUD geometry uses that
viewport while the world renderer keeps the pixel-grid simulation dimensions.
Use the shared presenter for installed native windows too, including their
GPU HUD smoke capture, so letterboxing and HUD geometry agree with exports.
Resolve `data-bind` and `data-visible` against top-level scene state in the
shared HUD layout for positioned nodes. Hidden subtrees leave both the draw
list and hit regions; bound leaf text uses the same value in browser, native
and offscreen capture. Cap the drawn value to the compositor's text budget.
Resolve `data-l10n` leaf text through the same layout and fallback catalog.
Native players and the browser pass their selected locale. Native players
shape text in any direction with the fonts of the package. On the web, keep
messages with unsupported direction, shaping, length or missing glyphs on the
browser DOM path, so that web players need no fonts of their own.

**Native checkpoints.** Use the existing `save_id` as the stable storage
identity. The native player writes complete version-one checkpoints to SQLite
in the platform app data directory and refuses unsupported records before a
new write. Keep migrations in game logic through the saved input contract;
verify installed upgrades on each platform before release.

**Native input bindings.** Use the project's resolved physical keyboard codes
for native action edges and held movement, sharing the browser binding defaults
and overrides. Preserve the older direct character actions only for projects
without an explicit input table. Controller preference storage and physical
device compatibility remain separate validation work.

**Gallery controls.** Share a standard controller layout across the samples.
Keep the gallery and sample HUD actions available through their buttons. The
numbered gallery shortcuts and the slot cars' selectable letter keys retain
fixed bindings where they fall outside the shared layout.

**Gallery sound direction.** Use natural effects with recognizable materials
and original instrumental music for every playable demo. Document each sound
so it can be replaced or reused. The [gallery](../samples/gallery/audio.md)
uses a separate loop per game and one for the menu. The 32 kHz PCM16 files
keep stereo music and mono effects portable across the current players.
Compare device playback and download costs before reducing the rate further.

**Native spatial audio updates.** Submit a spatial cue while its streamed bytes
are available on the starting tick. Send the bounded set of active voice IDs and
listener gains each committed tick so the mixer updates motion and retires
expired voices. Device output uses its bounded callback command queue. Verify
physical playback and queue delay separately before claiming device coverage.

**Mac memory measurement.** Read the current process's resident size through
the Mach task API for native soaks. The shell `ps` command can be unavailable
in sandboxed runs. Treat short runs as smoke checks. The 30-minute Metal and
browser gate for M2.32 [passed on 2026-12-24](verification.md#memory-soak).
Device GPU allocation accounting remains open where the backend does not expose
it.

**Native release code protection before M2.40.** Keep authored Rhai readable in ordinary
development packages, and compact it in native release packages. Allow an
explicit hardened development export to test the same code path. Keep the
matching original scripts, line maps and player debug image outside the app so
release errors remain traceable. The shipped binary has its public symbols
stripped. This adds friction to casual inspection, not secrecy; native binary
obfuscation beyond stripping and platform device acceptance remain open.

| Question | Proposed default | What the answer determines |
| --- | --- | --- |
| What measurable workload represents the high-end goal? Which entity counts, content sizes, effects and frame budgets make it demanding? | Use an engine-owned advanced sample to select algorithms, quality tiers and budgets for the mapped features. | Render passes, streaming, world partitioning, parallelism, memory limits and benchmark scale. |
| Which measured asset workloads benefit from concurrent reads or decoding, and how should each platform schedule them within memory budgets? | Let the game request the entire independent set and wait at a synchronization point. Use platform-reported CPU parallelism for the current loaders, then benchmark it against a serial baseline before tuning worker limits. | Native and browser scheduling policies, join behavior, responsiveness and peak staging memory. |
| Which timer and coroutine-style waits should scripts support first, and what happens to them on pause, scene exit, save restore and hot reload? | Begin with bounded tick-based timers and waits for asset batches; resume in stable order at tick boundaries. Specify real-time waits separately. | Script API, determinism, ownership, cancellation, persistence and migration tests. |
| Which planned multiplayer game should drive the first networking release, and which gameplay results must replay exactly across devices? | Keep fixed-tick offline replay as the starting point. Choose the first authority model, topology and transports using the game's latency and hosting requirements. | Network authority, prediction/rollback, physics guarantees and persistence boundaries. |
| How long can a physics scene run before saving, and how much time can loading spend on restoration? | Use the bounded command history for short scenes on the pinned engine. Measure representative long-running scenes before choosing a compact checkpoint format. | Restore latency, save size, engine-version migrations, and whether solver state needs a portable snapshot format. |
| What authoring and production workflows matter most: collaboration, large asset catalogs, animation, cinematics, localization, accessible UI, mods, or world editing? | Prioritize workflows exercised by the selected standalone workload. | Editor investment, content cooking, compatibility policy and collaboration format. |

After each round, record the decision, why it matters, the document or milestone it changes, and any experiment needed to validate it.

## Release branch automation

The owner asked for a `release` branch that builds engine artifacts and updates
the playable gallery on each push. The workflow uses one tag for each version
and native CLI and player-host ZIPs for Linux, macOS and Windows. It deploys
the gallery directly through GitHub Pages Actions, so no generated site commit
is needed. The repository's Pages source and `github-pages` environment must
permit that branch before the first deployment. The first hosted run still
needs to verify binary downloads and the live Pages URL.

## Rust-only gameplay decision

The owner requested a detailed public roadmap assigning feature packages to
each minor version through 1.0. The planned sequence has no dates. It uses the
existing checklist as the acceptance source; features may move between minor
versions as pilot measurements and device results come in. Game-driven features
remain outside the numbered 1.0 gate until a concrete game requires them.

For the gallery port, the owner subsequently requested that old gameplay and
all 31 replay routes be preserved exactly. Stage each Rust game separately and
switch the gallery only when every original route passes.

On 2026-12-26 the owner prioritized removing Rhai from the engine before
porting the gallery and legacy games. They may stop running on the new engine
revision while their Rust implementations are written. Keep their old pinned
revisions available and report the open validation gates.

The owner chose Rust for the engine and all executable gameplay. Remove Rhai
entirely, including its use in development, examples and tests. One gameplay
implementation must run in preview, headless tests and shipped players. The
reason is to avoid maintaining separate behavior for development and release.
This supersedes the earlier choices to keep Rhai alongside Rust, require live
script replacement and compact scripts for distribution. Those earlier choices
describe the original implementation.

Compile game crates into each program. A clear rebuild and restart is acceptable
for any Rust change, including large refactors. Compatible data and HUD edits
should stay live. Automatic rebuild and resume is an optional experiment.
Failure to preserve a live session must never block engine improvements or
weaken durable save migration.

The [M2.40 plan](rust-gameplay.md) proposes the API and migration sequence.
The exact Rust types, build times and performance gains remain unverified.
No speedup is assumed. The authoring and release contracts change as their
replacement tests pass.

The 0.3 roadmap review found that the Rust port added rebuild and restart
guidance and preserved versioned checkpoint restoration. Games still own
their cooldowns and other tick counters. The runtime joins required asset
batches at scene activation. Rust modules have no scheduler or asset-batch
completion API. Keep the 0.3 package and its native and browser replay gate.

The first 0.3 scheduler increment uses module-local IDs for one-shot scene
timers. A rejected tick leaves its pending timers in place, and a compatible
reload preserves timers for modules that remain active. Checkpoint restore and
scene exit clear pending timers. Games keep durable sequence progress in their
versioned module state and can schedule the next step on restore.

The asset wait API joins a bounded set of declared scene assets at a requested
future tick. A late load pauses simulation at that tick while the host keeps
rendering. This gives authored and cooked replays the same result timing.
Batch residency ends on cancellation or when the scene ends. Compatible reload,
checkpoint restore, and restart also clear asset waits so the module can request
the assets for its current state again.

Use the Sunwake altar for the 0.3 gallery check. Start the asset batch halfway
through the animation and keep the original transition tick and version 2
save format. Recover a compatible scene reload from its animation counter.
Exercise a failed Rust rebuild separately with the small counter fixture.

Consolidate the unreleased workflow, platform, graphics, scale, effects,
and release-candidate work into the 0.4 series. Resume testing, validation
and local commits. Record the acceptance evidence before publishing 0.4.

## Native game module decisions

The project owner accepted the eight recommendations for M2.30 on 2026-12-24.
They set the first version of the [native module contract](native-game-modules.md),
which is now implemented. The [Rust-only decision](#rust-only-gameplay-decision)
supersedes the scripting parts of this table.

| Question | Options considered | Decision | Why it matters and how to validate it |
| --- | --- | --- | --- |
| Which first workload needs Rust instead of Rhai? | (a) The counter fixture first, then a measured bottleneck. (b) Start from one game's bottleneck. (c) Wait until a game shows a need. | (a) Use one small engine-owned deterministic counter fixture, then select a real performance bottleneck from a game. | Determines the smallest useful API; compare fixed-tick CPU and iteration cost before adding more commands. |
| How stable should the module API be? | (a) `v1` pinned to the exact engine commit. (b) A stable interface across engine versions. (c) No stability promise. | (a) Version `rgine-module-api` as `v1` and pin it to the exact engine commit for the first release; require an explicit adapter for later versions. | Prevents a game crate from silently compiling against changed engine internals; test a mismatched version at build time. |
| Can modules be loaded or replaced while a player is running? | (a) Static linking, with a rebuild and restart. (b) Dynamic libraries on desktop development builds only. (c) Hot replacement wherever the system allows it. | (a) Statically link trusted game crates and require a rebuild and restart for module changes. Keep Rhai and HUD live editing. | Works on iOS and web without dynamic loading; verify the restart notice and save restoration. |
| Which target may omit a module? | (a) None; the build fails. (b) Omit it with a warning. (c) Require a Rhai fallback for that target. | (a) None when a scene declares it; fail the target build with a capability diagnostic. | Preserves replay and gameplay parity; test a deliberately unsupported capability on each claimed target. |
| What state and migration format should v1 use? | (a) Bounded JSON-compatible value with a schema version. (b) Versioned binary format. (c) Bytes that only the game understands. | (a) A bounded JSON-compatible value with a declared schema version and deterministic migration owned by the game. | Reuses the existing save contract; test old, current, newer and malformed checkpoints. |
| What should a module failure do? | (a) Roll back returned errors and end the session after a panic. (b) End the session after any failure. (c) Try to continue after a panic where unwinding works. | (a) Roll back returned errors and invalid commands, and let play continue. After a panic or a web trap, end the session and keep its last checkpoint. | Avoids claiming recovery that a Wasm target cannot guarantee; run error and panic fixtures on native and web. |
| Which permissions belong in v1? | (a) Deterministic observations and typed requests only. (b) Also storage through an engine interface. (c) Also network and SDK access. | (a) Only deterministic observations and typed state, checkpoint and presentation requests. Defer direct storage, network and SDK access. | Limits the public API and supports offline replay; verify a missing capability fails at build time. Native Rust still requires trusted source review. |
| What budgets and order should apply? | (a) One declared order per scene, with limits set from measurements. (b) One order for the whole project. (c) Order derived from declared dependencies. | (a) One declared module order per scene, with fixed state size and command limits and per-target CPU budgets for profiling, chosen from measurements. | Makes state transitions repeatable and controls cost; profile the fixture and a representative game workload before setting release thresholds. |

**Distance LOD residency.** Use an opt-in scene flag for distance LOD on
movable actors. All views share the selected distance level of the main
camera. Keep screen-space and crowd residency unchanged until the pilot
provides a workload to evaluate their loading policy.

**Home page gallery footage.** The owner chose a 30-second loop with five seconds
each from Sunwake, Verdant Reach, Ember Depths, Crosswalk City, Lantern Isles and Ridge
Rush. Use the [selected gameplay moments](site-footage.md), including the altar
assembly, the trail bend, the gold-room fight, the mushroom bounce and beetle
stomp, and the race overtakes. Keep the Sunwake image visible when the video
cannot play or the visitor prefers reduced motion.

**Gallery playtest follow-up.** The owner wants the six recorded games improved
alongside the footage. They identified Verdant Reach's short bridge, which clipped
rocks and ended in the pool, as the disconnected object; it should join both
banks and permit a crossing. They chose to keep the fox protagonists for this
pass and to plan Ember Depths' second level and boss separately. The immediate
work covers the specific visual and control feedback recorded in each game's
README, with open items kept unchecked until verified.

The first-person jump follow-up uses an optional scene camera jump with a
fixed spawn-height landing plane for the current flat Ember Depths level.
That keeps the input and motion reusable in other games. Landing on elevated
platforms remains open for the separately planned second level. Verdant
Reach keeps its procedural sky and gains a higher cloud layer and stronger
atmosphere; the shared reflective water shader receives a softer close view.

**Verdant Reach walking.** The owner reported floating over the lake and
passing through the handrails. The player should follow the terrain and
cross on the bridge. This pass assumes dry land only, with no swimming.
The scene generator samples the terrain and uses a continuous surface over
the planks. It preserves the original opening view. The pilot inherits the
same route and keeps its additional markers as rendering fixtures.

**Gallery protagonist.** The owner later replaced the foxes with a white and gray
cat modeled on their own: gray cap, ears and fluffy tail, a white blaze, golden
eyes, a pink nose with a small gray spot, and a blue collar. The 3D body stays the
same; the ears and muzzle change. The 2D games redraw her in their pixel style.

**Mascot.** The owner chose the same white and gray cat as the [mascot of the
engine](mascot.md). An earlier draft of a different cat was dropped before it
reached the repository. The logo stays as it is. The owner later named her Mimi, as an internal
name and for dialogue in games, not for branding.

**Own marks.** The samples replace art that a script drew with free art by named
authors. Mimi and the [Rgine Coin](../samples/gallery/game/shared/source/README.md#the-rgine-coin)
are the exceptions. The owner keeps both as marks of Rgine, although scripts of the
repository draw them.

**Unified gallery samples.** The owner retired the Pocket Arcade grouping.
Cloudstep, Cargo Cove, Prism Rush, Twin Posts, Pine Circuit, Foxglove, Sky
Steps, Mesa Karts and Grove Quest are individual gallery samples alongside the
others. The gallery uses tags for optional filtering; a Pocket tag is optional.
Keep old checkpoint records readable while moving their content and Rust scene
owners out of the former grouped layout.

**Game build defaults.** Publish versioned artifacts under the project's
`builds/<platform>/` so they can be found and cleaned up independently of
engine caches. Advance the game's patch and build number once on successful
publication. A project can override the directory or manage versions itself.

**Development storage.** Repeated engine and isolated module builds filled the
current checkout while both installed engine versions were still used by active
projects. Keep the checkouts and saved build products; trim intermediate Cargo
output deliberately with `rgine engines clean --apply` when its dry run shows a
useful saving. Default the repository Cargo wrapper to non-incremental builds and
line-table debug information, and prompt when the ignored build tree passes
30 GiB. Notify on first use of a newly recorded checkout if earlier engines have
become unused. No automatic deletion or game-pin changes.
