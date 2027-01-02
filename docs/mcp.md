# Agent workflow and MCP contract

Status **Partially implemented** · The stdio server implements project inspection, revisioned single and multi-file edits, a fixed-tick preview, scenarios, profiling, and asynchronous test/profile/cook/export jobs. A real Codex app-server probe verified project linking, guide discovery, editing, reload, tests, profiles and a pinned release ZIP. Codex app-server also submitted, polled and cancelled jobs and returned Metal timings from direct and queued profiles.

## Connection and discovery

One engine can serve multiple games with the same pin; each game gets its own MCP entry bound to that project root. Installed versions sit side by side. If games need different engine commits at the same time, use separate Git worktrees.

Keep the engine and game checkouts in separate repositories. To use an official version, run `rgine engines install VERSION`, then `link` with the program that it reports. To change or test the engine, run `rgine --project ../game link --commit --engine-path .` from its checkout. The command writes `rgine.lock` with the engine origin and the version or full commit ID, stores the absolute local checkout path under ignored `.rgine/local.toml`, and creates an ignored project-scoped `.codex/config.toml` entry that launches the selected engine CLI with `mcp` and the game project path. It also adds those machine-local files to the game's `.gitignore`. If the project already has a lock for another engine, pass `--update-pin` to change it explicitly. If the engine checkout is dirty, commit it or pass `--allow-engine-override` for development; this records its diff hash in reports and enables the override for this project's MCP entry. Codex loads project MCP configuration only for trusted projects, so trust the project after reviewing the generated server command. The MCP server binds to one project root per session and does not copy project content into the engine repository. Log to stderr and reserve stdout for the protocol. [Codex MCP project configuration](https://developers.openai.com/codex/extend/mcp), [MCP transports](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports), [MCP Rust SDK](https://github.com/modelcontextprotocol/rust-sdk).

The selected game's ignored `.rgine/` directory is its local generated workspace. MCP screenshots go in `.rgine/captures/`, and revisioned-edit journals go in `.rgine/transactions/`; generated caches, logs, profiles, temporary staging, and builds use their corresponding subdirectories. Keep the authored project and its original assets outside this directory. The engine creates the directory layout and ignore entry on first write. Keep `.rgine/transactions` until all pending edits have been recovered. Removing the generated directory discards retry history and any journal needed for recovery.

Release exports require a clean checkout at the project pin. Build the CLI
and the game's player in that checkout. For Rust projects, run
`rgine modules build --target web` or queue the corresponding module job.
The default host comes from the selected game and target for each export.
An explicit `--host` overrides the ordinary browser player directory.
Release builds check the selected modules, receipt and staged bytes against
the pin. Use `export --development` for local browser playtests, and combine it
with `--allow-engine-override` only when intentionally testing dirty engine
changes.

Expose three discovery paths so a fresh agent can work from the engine's actual schemas and state. MCP resources carry project context and API definitions. Tools perform queries and actions with typed inputs and outputs. Prompts provide reusable workflows users can select, such as changing gameplay, adding a scene, or diagnosing a frame regression. Include a generated project `AGENTS.md` pointing to the same versioned instructions and CLI commands for clients that surface MCP context differently. [MCP resources](https://modelcontextprotocol.io/specification/2025-11-25/server/resources), [MCP tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools), [MCP prompts](https://modelcontextprotocol.io/specification/2025-11-25/server/prompts).

| Proposed resource | Content |
| --- | --- |
| `rgine://project/guide` | Game purpose, entry scenes, project conventions, available modules, approved test/build commands, and project-specific instructions |
| `rgine://project/schemas` | Versioned schemas, component types, UI bindings, script API declarations, and minimal examples |
| `rgine://project/project` | Compact project summary with entry scene and declared scene, prefab, asset and test IDs |
| `rgine://project/prefabs`, `rgine://project/prefabs/{id}` | Prefab catalog or one parsed prefab component definition |
| `rgine://project/assets`, `rgine://project/assets/{id}` | Asset catalog or one registered asset and its dependencies |
| `rgine://project/tests`, `rgine://project/tests/{id}` | Scenario catalog or one parsed replay fixture |
| `rgine://project/capabilities` | Target and module requirements, current profile, runtime capabilities, and export readiness |
| `rgine://project/compatibility` | Authored format versions, engine pin, save namespace, and module state versions |
| `rgine://project/scenes/{id}` | Scene hierarchy, properties, asset dependencies, and links to source files |
| `rgine://session/{id}/diagnostics` | Latest applied revision, reload failures, logs, and bounded summaries of captures |

The current server exposes the project summary, guide, schemas, manifest, capabilities, scenes, prefabs, assets and replay scenarios as resources. Aggregate views are also available through `project_inspect` with the same names; the `/ID` views provide one scene, prefab, asset or scenario. Its capability resource lists the actual tool operations, registered Rust, HTML and WGSL source edit limits, preview mode, persistence backends, web exporter, and optional GPU timestamp support. Session diagnostics and pagination for larger catalogs are not available yet.

The `entityActivation` schema describes the optional Rhai `active` patch
keyed by current-scene entity IDs. A preview snapshot reports nonempty
`inactiveEntities` and the current `target`. See the
[tick boundary contract](architecture.md#simulation-scripting-and-reload).

The `physicsCheckpoint` schema describes the versioned physics field emitted
by Rhai `save_physics`. Replay scenarios can feed the complete checkpoint
back through `input.saved`. Use the same physics scene and engine revision.
See the [physics checkpoint contract](architecture.md#physics-checkpoints).

The `presentationCue` schema describes items returned in the Rhai `present`
array. Use preview tools to inspect the current cue and pool occupancy. Use
`profile_run` to measure occupancy and overflow across the requested frames.

For [sprites](architecture.md#sprite-contract), inspect the scene's `atlas`
and `sprite_atlases`, the asset's `sprite_filter` and the `sprite` and
`spriteCamera` schemas. Edit the registered Rhai script's `sprites` and
`sprite_camera` results, then check `sprites` and `spriteCamera` in a
preview snapshot. An invalid sprite rejects the tick or reload.

For [particle emitters](architecture.md#particle-emitters), inspect
`scene.particles` and the `particleBurst` schema. A batch edit can use
`{"op":"set_particles","scene":"room","particles":...}` to replace the
configuration or pass null to remove it. Use `preview_snapshot` or
`test_run` to inspect `particlePool` and `particleFirst`. `profile_run`
reports sampled occupancy and overflow after the warmup. For a GPU effect,
set `particles.gpu` and use a rendered profile to read the backend and upload
bytes. The same definition draws through the CPU path on the portable tier.

For [streaming LOD](architecture.md#mesh-level-of-detail), inspect
`stream_distance_lod` and `stream_screen_lod` in the scene schema. Use `preview_snapshot` to read
the current mesh lease in `assets.owners.lod` and its contribution to
`assets.residentBytes`.

Use `set_graphics` with `scene` and a `graphics` object to author mesh surfaces,
light and reflection probes, and post-processing together. Use a
`replace_entity` operation in the same batch to bind surface IDs by mesh
section. See the [material and lighting settings](architecture.md#realistic-materials).

Use `set_custom_material` with `scene`, entity `id` and a `material` object
with a registered shader ID and optional `params`. A null material clears
the entity's local override and lets a prefab supply it. Include a source edit
in the same batch when changing the WGSL. For the shared schema and shader
input details, see [game material shaders](architecture.md#game-material-shaders).

For [clip blending](architecture.md#clip-selection-and-blending), inspect
`scene.skeletons` and the `clipPlay` schema. Read the selected clip, tick and
blend weight of each entity in `animations` of a preview or test snapshot.

For [scene physics](architecture.md#physics-module-contract), inspect `scene` and
`physicsCommands` in the schemas resource. The capabilities resource includes
`physics.buildWeb` for the current scene set. Read `physics.bodies`,
`physics.movements` and `physics.events` in preview snapshots. Use
`preview_step` one tick at a time when inspecting individual events.

For [native game modules](native-game-modules.md), read `nativeModules` in the
capabilities resource. After a Rust change, queue `job_start` with the task
`{"kind":"build_modules"}`, or with a `target` before an export, and restart the
server when it has finished. The server runs the modules that it was started
with and rejects a project whose modules changed. Snapshots show the committed
`modules` and their `moduleDigest`.

For [audio variation](architecture.md#audio-cue-variation), inspect `audioCue`
in schemas and `audio_cues` in the project manifest. After a script emits
`sound`, the preview shows the selected clip in `sound` and applied gain and
pitch in `soundPlayback`.

Version domain schemas and structured results independently of MCP transport negotiation. List large catalogs with filters and pagination. Keep essential context retrievable through a `project_inspect` tool for hosts with limited resource presentation. Provide source locations and stable IDs in tool results. Prefer small typed queries with drill-down links for larger render captures, logs, and reports.

List game-defined content schemas and fixture parameters in the project guide. A fixture can set viewport, insets, locale, input events, a controlled calendar, and fake provider results. Expose the applied parameters and report structured output such as a puzzle solution result or an economy timeline through the existing test commands.

## Start a project through MCP

Create the project folder and point the server at it with
`rgine --project PATH mcp`. Call `project_create` with an optional `name`.
The response includes the starter's revision and the next CLI commands.
The server can inspect and edit Rust source before the first module build.

1. Use `project_inspect` to read the current revision and queue a
   `build_modules` task through `job_start` without a target. Restart the
   server after the build so preview and replay use the linked game code.
2. Use `import_plan` and `import_apply` for a source scene, or use the batch
   and source tools to edit the starter. Call `preview_start` with an
   optional `scene` and `seed`. Compatible scene and HUD edits can reload
   with `preview_reload`. The running preview keeps its last accepted
   revision when a candidate fails.
3. Use `test_run` to replay the starter's `start` route, or supply another
   declared scenario. After Rust edits, build and restart again. Give
   `preview_start` a previously returned `saved` checkpoint to resume it
   on the first tick of the new session.
4. Queue `build_modules` with `target: "web"`, then use
   `build_export_profile` with `profileName: "playtest"` and target
   `web-static` or `itch-html5-zip`. Use the current revision for each job
   and poll `job_status` for the artifact.

## Tool surface

| Tool | Input and observable result |
| --- | --- |
| `project_create`, `project_recover` | Create the Rust starter in the bound directory or recover an interrupted project edit. |
| `project_inspect` | Request project summary, schemas, scenes, prefabs, assets, tests, compatibility, or target capabilities. Return the requested view and current source revision. |
| `project_plan_batch`, `project_apply_batch` | Review and commit changes across scenes, prefabs, Rust game code, shaders and HUDs. Inspect authored coordinates in `source-scenes/ID` and resolved coordinates in `scenes/ID`. |
| `project_plan_edit`, `project_apply_edit` | Validate and commit a typed edit to an existing scene JSON field with an expected revision and operation ID. |
| `project_plan_prefab_edit`, `project_apply_prefab_edit` | Validate and commit a typed edit to an existing prefab component field with an expected revision and operation ID. |
| `project_read_source` | Read the current contents and revision of registered Rust, WGSL or HTML source. |
| `project_plan_source`, `project_apply_source` | Plan and atomically commit a full source update. Plans return source hashes and project revisions. Rust edits require a successful build and a restart. HTML and WGSL edits are validated during planning. |
| `preview_start`, `preview_reload`, `preview_stop` | Start from an optional scene, seed and checkpoint. Set `layout_camera_areas` to false to replay input-supplied camera areas without deriving them from the HUD. Reload compatible source changes into the current preview or release the session. |
| `preview_step`, `preview_input`, `preview_snapshot` | Advance fixed ticks, inject declared game actions, inspect selected entities and UI, or capture a frame. Return applied revision and tick, state summary, and artifact references. |
| `test_run` | Run a named scenario in the native simulator. Omit `target` for source replay, or supply a `cookTargets` value to test the derived files and see `bundleReads` with count and bytes. |
| `profile_run` | Benchmark a named scenario with warmup and measured frames. Optionally override `scene` and choose a `tier` when `render` is enabled. Reports include CPU subsystem timings and, when rendering is available, submission time, draw counts, asset and render target memory, backend and adapter. When a compatible graphics adapter is unavailable, CPU samples still succeed and GPU metrics are null. Check `gpuTimestampSupported` and `gpuTimestampCoverage` before interpreting `gpuMs`. GPU timings cover render passes through world composition. `performance` compares the report with the project's [scenario limits](architecture.md#performance-budgets). |
| `asset_cook` | Prepare a local bundle from the current project using a target from `cookTargets`. Return source revision, byte totals, settings, bundle digest, local index path, hits and misses. Set `compareCache` to run cold and incremental cooks in a disposable cache and compare their bundle digests. The same option works on queued cook jobs. See [profiles](architecture.md#project-profiles). |
| `lightmap_bake` | Bake a static mesh receiver with `scene`, `entity` and optional `size` (16–512, default 128). Return the source revision, hash, texel coverage and path to a linear PNG in `.rgine/cache`. Register the selected PNG as a project asset to use it in a surface. |
| `icon_preview` | Draw the game's icon with Android's `circle`, `square` and `squircle` masks and as the PC app shows it (`native`). Return the source revision, the path of each PNG in `.rgine/captures`, and a sheet with the four in `sheetOrder`. See [icons](architecture.md#native-desktop-players). |
| `android_device` | List ADB devices and running emulators with empty arguments. Supply `package` for a running app and optional `serial` and `logLines` for a bounded app log, CPU, memory, and Android UI frame snapshot. |
| `error_explain` | Supply the `text` copied from an error window or log. Return the script file, line, column and function, the calling lines, and the engine functions of a panic. `symbols` names another [symbols folder](architecture.md#finding-the-cause-in-release-builds) than the project's `symbols/`. |
| `ui_import_plan`, `ui_import_apply` | Convert a serialized [UI library or layout](migration.md#ui-layout-import). Plan with `source`, `output`, `adapterVersion` and optional `layout` or paired `font` and `fontAtlas`. Apply with the original `request`, `sourceHash`, `revision` and `nextRevision`. |
| `import_plan`, `import_apply` | Plan and apply a versioned scene import inside the selected project. Return stable IDs, provenance and findings for unsupported source features. |
| `build_export`, `job_status`, `job_cancel` | Queue a revision-pinned export with the [standard game build paths and versioning](architecture.md#game-builds). Poll progress or request cancellation before publication. A completed job reports the artifact, total uncompressed bytes, the configured budget if present, and an immutable `rgine://project/builds/JOB/project.json` manifest. The result's `sourceRevision` is the requested revision. Its `revision` includes any version bump and can be used for subsequent jobs. Pass `keepVersion` to rebuild at the current version. An oversized export fails before publication. Release builds require a clean matching engine pin. |
| `job_start`, `job_status`, `job_cancel` | Queue revision-pinned `test`, `profile`, `cook` or `build_modules` operations. Poll by the returned job ID. Duplicate operation IDs are idempotent for identical input in the current MCP session. |

For a scene import, call `import_plan` with the adapter, its version, the
project-relative original and the destination scene ID.

```json
{"adapter":"godot","adapterVersion":1,"source":"originals/stage.tscn","scene":"imported"}
```

Review the findings, then call `import_apply` with that input as `request` and
copy `sourceHash`, `revision` and `nextRevision` from the plan. The same
workflow applies to Unity text scenes and prefabs and Unreal glTF exports.
If the source, its sidecar or the project has changed, plan again.
If the import was interrupted, repeating the apply request recovers the
journal and accepts an already committed result at the same candidate
revision. See [adapter coverage](migration.md) for source formats and limits.

`build_export_profile` queues one target from a named project build profile.
Check `exportTargets` and `pendingExportTargets` in the capabilities resource
before queuing a build. Compare `renderingTier.minimum` with the target in
`renderingTier.targetMaximums`, because a target below it is refused. An unfinished packaging target can appear in a named
profile and supports `asset_cook`. An export job for that target fails before
publishing an artifact.
Supply `profileName`, `target`, `revision` and `operation`. Use
`project_inspect` with `view: "build-profiles"` to discover valid selections.
The job applies the profile's mode and target options and returns the same
status and manifest as `build_export`.

For a device IPA, queue `build_modules` with
`{"kind":"build_modules","target":"ios","iosDevice":true}` and export
`ios-device`. For Android, build the `android` player and export `android`
for an APK or `android-bundle` for a signed release AAB. Start the build
server with the appropriate signing environment. Tool requests and
artifact manifests carry no signing credentials.

For a development web build with live scene inspection, set `inspector: true`
on `build_export` or set `inspector = true` in the named target options.
Build the [dedicated WebAssembly host](architecture.md#development-scene-inspector)
before queuing the export.

Rust gameplay is compiled into the selected player. Build it with
`rgine modules build --target TARGET` before queuing an export. The result’s
`entrypoint` is relative to the package directory. Exports keep Rust source
and debug symbol archives outside the package.

`project_read_source` returns the current text, byte count, BLAKE3 hash, and
project revision. A full source edit can be up to 1 MiB. Applying requires the
revision returned by the plan and a unique operation ID. A retry with the
same request returns the committed result. `preview_reload` activates
compatible HTML and scene changes. A Rust edit reports the build and restart
requirement. Cook profiles are authored in `game.toml`. The `asset_cook`
tool writes generated cache data.

Follow the [recommended project layout](architecture.md#recommended-project-layout) when creating files. Edits accept registered paths in any folder. A batch can also [create and move files](architecture.md#creating-and-moving-files). Start a new project with `rgine new`, which has no MCP tool because a server belongs to an existing project.

`test_run` returns script `print` and `debug` output in `log`. Preview tools return the records written since the previous response. When a tool fails, its error text quotes the output that came before the failure. See [script errors and output](architecture.md#script-errors-and-output).

## Editing several files together

Use `project_plan_batch` with an ordered `changes` array. For example, this batch changes the placement and lighting of a prefab instance and adjusts the prefab color in a separate file. Try it on a disposable copy of `fixtures/contracts`.

```json
{
  "changes": [
    {"op":"add_entity","scene":"board","entity":{"id":"stand","position":[0.2,0,0]}},
    {"op":"reparent","scene":"board","id":"cat","parent":"stand"},
    {"op":"set_lighting","scene":"board","lighting":{"ambient":[0.3,0.3,0.4],"sunlight":[0.7,0.5,0.4],"direction":[0,1,1]}},
    {"op":"prefab_field","prefab":"piece","pointer":"/color/0","value":180}
  ]
}
```

Inspect `files`, the per-change diffs, `revision` and `nextRevision`. Call `project_apply_batch` with the exact input object under `batch`, both revision strings and a unique `operation` such as `board-setup-1`. An unchanged retry returns the original receipt. Use `preview_reload` and compare `appliedRevision` with `nextRevision`. Browser previews follow saved revisions automatically.

For the CLI, save the input as `changes.json`. Run `rgine --project PATH plan changes.json`, review the result, then run `rgine --project PATH apply changes.json --revision OLD --next-revision NEW --operation board-setup-1`. Replace OLD and NEW with the two returned hashes. `rgine schemas` includes the same `batch` and `batchCommit` schemas available via MCP.

- A batch has 1–256 changes. `add_entity` appends a complete entity. `replace_entity` replaces the entity matching the supplied entity ID. `remove_entity` uses an ID and does not cascade. `move_entity` changes document order by placing the ID before another ID or at the end if `before` is omitted.
- `set_position` changes local coordinates. `reparent` keeps local coordinates and detaches if `parent` is null or omitted. `set_lighting` replaces the [lighting settings](architecture.md#scene-transforms-and-lighting).
- `create_scene`, `create_script`, `create_prefab` and `create_hud` add a file, its folders and its entry in `game.toml`. Later changes in the batch can use the new ID. `path` is optional except for scripts.
- `move_file` takes `from` and `to`, updates every reference and keeps the ID. Moves run after the other changes, so those use the old paths. The plan lists unchanged files that move under `moves`.
- `set_tilemap` installs or replaces a scene's [tilemap](architecture.md#tilemaps). Supply `atlas` if the scene needs a new atlas, or use a null `tilemap` to remove the map.
- `set_lighting_2d` installs or replaces [2D lighting](architecture.md#2d-lighting). Pass a null `lighting` to remove it. Use the tilemap operation or an existing scene field to set a layer's `lit` flag.
- `scene_field` and `prefab_field` replace an existing JSON pointer. `source` replaces a registered Rust, WGSL or HTML source using `path` and `content` once per path. The planner resolves IDs in order and checks all references in the final project. A missing parent or cycle rejects the batch before any source write. Build saved Rust edits explicitly to get compiler diagnostics.
- Engine readers and writers coordinate through a project lock. Each source replacement is atomic. Other programs that ignore the lock may see intermediate files. After a process interruption, retry the same request or run `rgine --project PATH recover`. Recovery finalizes a complete write or restores the previous bytes of a partial one. An unexpected file change stops recovery. Preserve the outside edit separately, reconcile the conflicting file with the intended before or after version and retry recovery.

## Trying a parameter change

Use `preview_start` once. Call `project_plan_edit` with the scene ID, JSON pointer and new value, then `project_apply_edit` with the same edit, planned revision and a fresh operation ID. Call `preview_reload` and compare `appliedRevision` with the plan's `nextRevision`. Check a gameplay value or advance with `preview_input` to prove that gameplay used the new parameter. Have the game read edited data during the reload phase. See [live reload](architecture.md#live-browser-preview).

For a playable view, run `rgine --project PATH preview` from the engine checkout. A browser tab automatically picks up saved edits, including MCP writes. The browser and the headless MCP runner each own their own simulation state. An MCP step or screenshot targets the headless runner.

## Mutation and execution rules

- Bind each server to the configured project root. Validate paths, symlinks and archive entries before resolving writes. Give tools explicit capabilities and constrain build/test commands to supported project operations. Treat asset metadata and source-engine documents as data. The developer client decides who may invoke allowed operations. Include the MCP endpoint and preview controls only in developer tooling.
- Serialize write transactions across project command clients. Validate against source revisions or content hashes and surface concurrent manual edits as conflicts. Use staging and a recoverable commit journal for multi-file operations. Retried operation IDs resolve to the same committed result for the same request. A failed or cancelled operation cleans staging unless a commit has already completed, in which case it reports the committed revision.
- Track source revision and applied runtime revision separately. Include diagnostic code, location, and plain-language message on failures. Keep build and preview sessions scoped to explicit inputs and make long jobs pollable. Cancellation is best effort after an external compiler or packager begins.
- Treat execution of game content as a development capability. Use an engine-created runner process with script budgets and a restricted gameplay API. Keep arbitrary shell execution, credentials, and remote publishing outside the MCP tool surface.

## Acceptance workflow

1. Codex discovers the project guide, schemas, standalone scene, asset catalog and replay fixture. It reads a gameplay script and UI through `project_read_source`, starts the preview with a known seed, and notes the source and applied revisions.
2. It makes a reversible interaction-rule or HUD edit, validates it, and asks the preview to reload. It checks the returned revision and confirms that a malformed edit leaves the current preview playable.
3. It replays movement, inspection, and pickup actions, reads inventory and dialogue state, and captures a frame. It runs the regression fixture and a short performance check by name.
4. It exports to the agreed playtest target and reports the diff, test results, actual graphics profile, and build artifact. A human can run the same workflow with the CLI.
