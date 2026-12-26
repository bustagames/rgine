#!/usr/bin/env python3
"""Smoke-check a fresh Rust-owned game and the scene binding contract."""
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "target/debug/rgine"


def run(project, *args, error=None):
    result = subprocess.run([CLI, "--project", project, *args], cwd=ROOT,
                            text=True, capture_output=True, timeout=900)
    if error:
        assert result.returncode and error in result.stderr, (args, result.stderr)
        return None
    assert result.returncode == 0, (args, result.stderr)
    return json.loads(result.stdout)


def main():
    with tempfile.TemporaryDirectory(prefix="rust-gameplay-", dir=ROOT / "target") as temporary:
        project = Path(temporary) / "game"
        created = run(project, "new", project, "--name", "Rust Gameplay")
        assert all(not path.endswith(".rhai") for path in created["files"])
        scene_path = project / "game/scenes/main.json"
        original = json.loads(scene_path.read_text())
        assert original["gameplay"] == "main" and "script" not in original

        for edit, message in [
            ({"gameplay": None}, "declare exactly one"),
            ({"gameplay": "missing"}, "gameplay owner missing"),
            ({"script": "old.rhai"}, "declare exactly one"),
            ({"gameplay": None, "script": "old.rhai"}, "still uses old.rhai"),
        ]:
            scene = dict(original, **edit)
            scene_path.write_text(json.dumps(scene))
            run(project, "validate", error=message)
        scene_path.write_text(json.dumps(original))

        run(project, "modules", "build")
        replay = run(project, "test", "--scenario", "start")
        assert replay["assertions"] == 2
        assert replay["snapshot"]["state"]["presses"] == 1
        original["data"]["prefix"] = "Hits"
        scene_path.write_text(json.dumps(original))
        replay = run(project, "test", "--scenario", "start")
        assert replay["snapshot"]["state"]["label"] == "Hits 1 times"
        run(project, "cook", "--target", "web")
        added = run(project, "create", "scene", "second")
        assert added["changes"][0]["gameplay"] == "main"
        assert json.loads((project / "game/scenes/second.json").read_text())["gameplay"] == "main"
        run(project, "validate")

        rust = project / "game/gameplay/src/lib.rs"
        rust.write_text(rust.read_text().replace("{prefix} {presses} times", "{prefix} {presses} events"))
        run(project, "test", "--scenario", "start", error="modules build")
        run(project, "modules", "build")
        replay = run(project, "test", "--scenario", "start")
        assert replay["snapshot"]["state"]["label"] == "Hits 1 events"


if __name__ == "__main__":
    main()
