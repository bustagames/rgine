#!/usr/bin/env python3
"""Replay the original Ember Depths routes against its staged Rust module."""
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
    assert result.returncode == 0, (args, result.stderr[-5000:])
    return json.loads(result.stdout)


def main():
    with tempfile.TemporaryDirectory(prefix="gallery-ember-", dir=ROOT / "target") as folder:
        game = Path(folder)
        shutil.copytree(GALLERY / "game", game / "game",
                        ignore=shutil.ignore_patterns(".rgine", "target", "Cargo.lock"))
        manifest = (GALLERY / "game.toml").read_text()
        manifest = section(manifest, "scenes", '''menu = "game/menu/scenes/menu.json"
depths = "game/ember-depths/scenes/depths.json"''')
        manifest = section(manifest, "tests", '''escape = "game/ember-depths/tests/escape.json"
fallen = "game/ember-depths/tests/fallen.json"
jump_rise = "game/ember-depths/tests/jump-rise.json"
jump_land = "game/ember-depths/tests/jump-land.json"''')
        manifest += '''
[[modules]]
id = "gallery-menu"
crate = "game/menu/gameplay"
interface = "v1"
state_version = 1
scenes = ["menu"]
capabilities = ["checkpoint", "presentation", "scene-state"]

[[modules]]
id = "gallery-ember-depths"
crate = "game/ember-depths/gameplay"
interface = "v1"
state_version = 1
scenes = ["depths"]
capabilities = ["checkpoint", "presentation", "scene-state"]
'''
        (game / "game.toml").write_text(manifest)
        for folder_name, scene, owner in (("menu", "menu", "gallery-menu"),
                                          ("ember-depths", "depths", "gallery-ember-depths")):
            source = game / "game" / folder_name / "scenes" / f"{scene}.json"
            value = json.loads(source.read_text())
            value.pop("script")
            value["gameplay"] = owner
            source.write_text(json.dumps(value))
        run(game, "modules", "build")
        for route in ("fallen", "escape"):
            report = run(game, "test", "--scenario", route)
            print(route, report["assertions"], "assertions passed")
        rise = run(game, "test", "--scenario", "jump_rise")["snapshot"]
        landed = run(game, "test", "--scenario", "jump_land")["snapshot"]
        assert 1.4 < rise["position"][1] < 2.1, rise["position"]
        assert abs(landed["position"][1] - 0.9) < 1e-5, landed["position"]
        assert rise["state"]["ammo"] == [100, 0, 0]
        print("jump rises once, leaves ammo alone, and lands at the spawn height")


if __name__ == "__main__":
    main()
