#!/usr/bin/env python3
"""Replay the original Sunwake routes against its staged Rust gameplay crate."""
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
    assert result.returncode == 0, (args, result.stderr[-3000:])
    return json.loads(result.stdout)


def main():
    with tempfile.TemporaryDirectory(prefix="gallery-sunwake-", dir=ROOT / "target") as folder:
        game = Path(folder)
        shutil.copytree(GALLERY / "game", game / "game",
                        ignore=shutil.ignore_patterns(".rgine", "target", "Cargo.lock"))
        manifest = (GALLERY / "game.toml").read_text()
        manifest = section(manifest, "scenes", '''menu = "game/menu/scenes/menu.json"
sunwake-title = "game/sunwake/scenes/title.json"
hall = "game/sunwake/scenes/hall.json"
court = "game/sunwake/scenes/court.json"
sunrise = "game/sunwake/scenes/sunrise.json"''')
        manifest = section(manifest, "tests", '''crossing = "game/sunwake/tests/crossing.json"
resume = "game/sunwake/tests/resume.json"
first_save = "game/sunwake/tests/first-save.json"''')
        manifest += '''
[[modules]]
id = "gallery-menu"
crate = "game/menu/gameplay"
interface = "v1"
state_version = 1
scenes = ["menu"]
capabilities = ["checkpoint", "presentation", "scene-state"]

[[modules]]
id = "gallery-sunwake"
crate = "game/sunwake/gameplay"
interface = "v1"
state_version = 1
scenes = ["sunwake-title", "hall", "court", "sunrise"]
capabilities = ["checkpoint", "presentation", "scene-state"]
'''
        (game / "game.toml").write_text(manifest)
        for folder_name, scene, owner in (("menu", "menu", "gallery-menu"),
                                          ("sunwake", "title", "gallery-sunwake"),
                                          ("sunwake", "hall", "gallery-sunwake"),
                                          ("sunwake", "court", "gallery-sunwake"),
                                          ("sunwake", "sunrise", "gallery-sunwake")):
            source = game / "game" / folder_name / "scenes" / f"{scene}.json"
            value = json.loads(source.read_text())
            value.pop("script")
            value["gameplay"] = owner
            source.write_text(json.dumps(value))
        run(game, "modules", "build")
        for route in ("first_save", "resume", "crossing"):
            report = run(game, "test", "--scenario", route)
            print(route, report["assertions"], "assertions passed")


if __name__ == "__main__":
    main()
