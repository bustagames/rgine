# Release candidate and compatibility

## Compatibility

Rgine projects pin the canonical engine repository and an official version in
`rgine.lock`, or a full commit while they change or test the engine. The engine
minor version describes a feature package. Both pins identify the exact source
used to build a game, because the tag of a version never moves. Use development
overrides for previews of an upgrade and update the pin explicitly once
the game is ready to take that revision.

| Contract | Version and upgrade rule |
| --- | --- |
| Source project and scenes | The engine reads version 1 of `game.toml` and scene documents. New optional fields get defaults. A different document version needs an explicit migration that preserves scene and entity IDs. |
| Engine lock | Format 2 stores a canonical repository and an official version. Format 1 stores a repository and an immutable commit, and is the only one that engines before 0.5.9 read. Rebuild the CLI, generated Rust runners, and hosts from the new revision when changing it. |
| Rust module interface | The current source interface is `v1`. Rebuild modules and hosts together from the same engine revision. The module interface does not provide binary compatibility across revisions. |
| Checkpoints | SQLite on native and IndexedDB on web use a version 1 checkpoint envelope. Keep the same save namespace, application identity, and module IDs for an in-place upgrade. A newer envelope or module state is rejected and remains intact. |
| Module state | Declare the module's current `state_version` and implement `migrate` to upgrade older state. Preserve each supported migration until the game ends support for that older save version. |
| Package and cook index | Players accept package format 1, including older format-1 packages that predate the header. A newer format requires a new export with the matching player. Cook indexes use version 1 and are regenerated from the original assets. |
| Replay files | Keep source scenarios alongside the game. Replay compatibility depends on the pinned engine, gameplay, input mappings, and assets. Re-run the authored scenarios when a pin or input contract changes. |

Use `rgine compatibility` or inspect
`rgine://project/compatibility` through MCP. The report identifies the
versions the engine reads, the save namespace and declared distribution
identities, and the interface and state version of each module. Pass
`--previous previous.json` to identify namespace and application ID
changes, removed modules, module migrations, downgrades and nonincreasing
build numbers. The comparison describes the declarations. An installed
upgrade proves that real saves migrate and the platform keeps the same
storage identity.

Before upgrading a game, keep a tagged copy of its source, pin, installable
package, and a representative old checkpoint. Preserve Android and Apple
signing identity outside the project. Increase the store build number for
an update. Install the candidate over the old build without removing it,
resume the old state, save again, and restart. Record the old and new build
IDs and the migration observed. Check that an older player rejects a newer
record without replacing it.

## Hosted candidate workflow

Dispatch **Release candidate evidence** for the candidate commit. The
[workflow](../.github/workflows/candidate.yml) runs the regular hosted lanes,
extends the embedded browser fixture to Firefox and WebKit, and stages a
release gallery ZIP. It creates CI artifacts for review. Publication still
uses the repository's release workflow and authorized store processes.

The browser lane records the actual backend for nested iframe input,
audio activation, resizing, and IndexedDB persistence. Chrome covers WebGPU
and WebGL2. Firefox and Playwright WebKit cover WebGL2. Record installed
desktop Safari and representative phone browsers separately. Software
rendering provides functional evidence. Use physical hardware for performance.

The package job stages a clean gallery copy from the selected commit, pins it,
and exports twice using the same host. The archive audit checks the ZIP
contents, notices, expanded sizes, and repeat SHA-256. The limit for one
itch.io file is 200,000,000 bytes. The cook comparison separately starts
with an empty target-variant cache and repeats the cook in that cache. It
reports byte identity through the bundle index digest, along with timings
and reuse counts. Run it locally with `rgine cook --target web --compare-cache`
or use `asset_cook` with `compareCache: true` through MCP. This comparison
holds the project snapshot, resolved model inputs, and tools fixed.

## Record the release gates

Download the `candidate-evidence-*` artifacts into one ignored folder.
Keep the exact gallery ZIP from `candidate-gallery-package`. Stage it in
an itch.io draft when authorized, then test its nested player on desktop
and mobile. Record the ZIP SHA-256 and the observed storage, touch, and audio
results. Keep the draft unpublished until approval.

Add one JSON result per manual gate. Use the gate names below and identify
the hardware, OS/browser versions, build IDs, and observed results in
`notes`. The itch draft result must include the audited archive's `sha256`.
Only record `passed` after observing the result.

| Gate | Evidence to record |
| --- | --- |
| `desktop-installs` | Windows, macOS and Linux package launch, play, save and resume |
| `android-install`, `ios-install` | Physical devices, signed packages, touch and controller inputs, audio, safe areas and resume |
| `physical-browsers` | Installed desktop and mobile browsers, backend, input and storage behavior |
| `checkpoint-upgrade` | In-place installs with the same IDs and a migrated checkpoint, including downgrade rejection |
| `itch-draft` | Draft player observations for the audited ZIP |
| `diagnostics` | Release failure message, matching build ID, local symbol resolution and report draft |
| `performance-review` | Matched portable and pilot profiles, baseline deltas, memory and package budgets |
| `checklist-review` | Remaining acceptance items, evidence references, and documented target limits |

```json
{
  "kind": "manual",
  "commit": "FULL_CANDIDATE_COMMIT",
  "clean": true,
  "gate": "ios-install",
  "status": "passed",
  "buildId": "CANDIDATE_BUILD_ID",
  "notes": "Record the installed package, device model, OS version and observed results here."
}
```

Save `rgine profile --render --output candidate.json` measurements with their
scenario, tier and frame count. Compare them with the same baseline conditions
using `rgine profile compare baseline.json candidate.json` and keep the
comparison JSON with the evidence. Review the CPU and GPU deltas separately,
confirm timing coverage and record unavailable measurements. The evidence
summary displays budget misses from the candidate comparison.

Run `python3 tools/release-evidence.py EVIDENCE_DIRECTORY --commit COMMIT`
to assemble the dossier. Use `--require-complete` for a release gate.
The tool separates missing evidence from failed checks and rejects records
from another or dirty engine revision. Close the [implementation checklist](checklist.md)
before promoting a candidate.
