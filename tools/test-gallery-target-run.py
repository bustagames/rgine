#!/usr/bin/env python3
"""Replay the original Target Run routes against its staged Rust module."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
GALLERY = ROOT / "samples/gallery"
CLI = ROOT / "target/debug/rgine"


def section(text, name, content):
    start = text.index(f"[{name}]\n")
    end = text.find("\n[", start + 1)
    return text[:start] + f"[{name}]\n{content}\n" + text[end:]


def run(game, *args):
    result = subprocess.run([CLI, "--project", game, *args], cwd=ROOT,
                            capture_output=True, text=True, timeout=900)
    assert result.returncode == 0, (args, result.stderr[-3500:])
    return json.loads(result.stdout)


def main():
    with tempfile.TemporaryDirectory(prefix="gallery-target-", dir=ROOT / "target") as folder:
        game = Path(folder)
        shutil.copytree(GALLERY / "game", game / "game",
                        ignore=shutil.ignore_patterns(".rgine", "target", "Cargo.lock"))
        manifest = (GALLERY / "game.toml").read_text()
        manifest = section(manifest, "scenes", '''menu = "game/menu/scenes/menu.json"
range = "game/target-run/scenes/range.json"''')
        manifest = section(manifest, "tests", '''round = "game/target-run/tests/round.json"
blocked = "game/target-run/tests/blocked.json"
pause_retry = "game/target-run/tests/pause-retry.json"
save_restore = "game/target-run/tests/save-restore.json"''')
        manifest += '''
[[modules]]
id = "gallery-menu"
crate = "game/menu/gameplay"
interface = "v1"
state_version = 1
scenes = ["menu"]
capabilities = ["checkpoint", "presentation", "scene-state"]

[[modules]]
id = "gallery-target-run"
crate = "game/target-run/gameplay"
interface = "v1"
state_version = 1
scenes = ["range"]
capabilities = ["checkpoint", "presentation", "scene-state"]
'''
        (game / "game.toml").write_text(manifest)
        for folder_name, scene, owner in (("menu", "menu", "gallery-menu"),
                                          ("target-run", "range", "gallery-target-run")):
            source = game / "game" / folder_name / "scenes" / f"{scene}.json"
            value = json.loads(source.read_text())
            value.pop("script")
            value["gameplay"] = owner
            source.write_text(json.dumps(value))
        run(game, "modules", "build")
        for route in ("blocked", "pause_retry", "save_restore", "round"):
            report = run(game, "test", "--scenario", route)
            print(route, report["assertions"], "assertions passed")


if __name__ == "__main__":
    main()
