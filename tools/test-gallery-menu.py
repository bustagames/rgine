#!/usr/bin/env python3
"""Exercise the staged Rust gallery menu without switching the full gallery yet."""
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "samples/gallery/game/menu/gameplay"
GAME = ROOT / "target/test-gallery-menu"
CLI = ROOT / "target/debug/rgine"


def run(*args, reject=None):
    result = subprocess.run([CLI, "--project", GAME, *args], cwd=ROOT,
                            capture_output=True, text=True, timeout=900)
    if reject:
        assert result.returncode and reject in result.stderr, (args, result.stderr)
        return
    assert result.returncode == 0, (args, result.stderr)
    return json.loads(result.stdout)


def main():
    GAME.mkdir(parents=True, exist_ok=True)
    module = GAME / "modules/menu"
    (module / "src").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(SOURCE / "Cargo.toml", module / "Cargo.toml")
    shutil.copyfile(SOURCE / "src/lib.rs", module / "src/lib.rs")
    (GAME / "game.toml").write_text('''version = 1
name = "Gallery menu port"
description = "Isolated replay for the staged gallery menu"
entry = "menu"
save_id = "rgine.gallery.menu-port"
actions = ["filter_2d", "filter_3d", "filter_racing", "filter_pocket", "settings", "Escape", "start", "retro_8"]
[scenes]
menu = "menu.json"
settings = "settings.json"
kart = "kart.json"
[assets.menu-tick]
path = "game/menu/assets/audio/menu-tick.wav"
[assets.menu-back]
path = "game/menu/assets/audio/menu-back.wav"
[assets.turn]
path = "game/shared/assets/audio/turn.wav"
[[modules]]
id = "gallery-menu"
crate = "modules/menu"
interface = "v1"
state_version = 1
scenes = ["menu", "settings", "kart"]
capabilities = ["checkpoint", "presentation", "scene-state"]
[tests]
filters = "filters.json"
save = "save.json"
''')
    for scene in ("menu", "settings", "kart"):
        required = ["turn"] if scene == "settings" else ["menu-tick", "menu-back"]
        (GAME / f"{scene}.json").write_text(json.dumps({
            "version": 1, "id": scene, "gameplay": "gallery-menu", "fixed_camera": True,
            "required": required,
        }))
    for source in ("game/menu/assets/audio/menu-tick.wav", "game/menu/assets/audio/menu-back.wav",
                   "game/shared/assets/audio/turn.wav"):
        path = GAME / source
        path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / "samples/gallery" / source, path)
    (GAME / "filters.json").write_text(json.dumps({"seed": 7, "steps": [
        {"expect": {"/state/active_all": True, "/state/pick0": True}},
        {"input": {"actions": ["filter_2d"]},
         "expect": {"/state/pick": 7, "/state/show7": True, "/state/show0": False}},
        {"input": {"movement": [1, 0]}, "expect": {"/state/pick": 8}},
        {"input": {"actions": ["filter_3d"]}, "expect": {"/state/pick": 0}},
        {"input": {"actions": ["settings"]}, "expect": {"/scene": "settings"}},
        {"input": {"actions": ["Escape"]}, "expect": {"/scene": "menu", "/state/pick": 0}},
        {"input": {"actions": ["filter_racing"]}, "expect": {"/state/pick": 11}},
        {"input": {"actions": ["filter_pocket"]},
         "expect": {"/state/active_pocket": True, "/state/show0": False,
                    "/state/show7": True, "/state/show15": True}},
        {"input": {"actions": ["filter_pocket"]},
         "expect": {"/state/active_all": True, "/state/show0": True}},
        {"input": {"actions": ["retro_8"]}, "expect": {"/scene": "kart"}},
    ]}))
    (GAME / "save.json").write_text(json.dumps({"seed": 7, "steps": [
        {"input": {"saved": {"version": 1, "games": {
            "arcade": {"version": 1, "completed": ["jump", "jump"]}
        }}}, "expect": {"/state/completionCount": 1,
                       "/checkpoint/games/arcade/version": 2,
                       "/checkpoint/games/arcade/completed": ["jump"]}}
    ]}))
    run("modules", "build")
    assert run("test", "--scenario", "filters")["assertions"] == 18
    assert run("test", "--scenario", "save")["assertions"] == 3
    print("gallery menu Rust replay passed")


if __name__ == "__main__":
    main()
