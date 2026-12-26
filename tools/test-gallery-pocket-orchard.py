#!/usr/bin/env python3
"""Replay the original Pocket Orchard routes against its staged Rust module."""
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
    with tempfile.TemporaryDirectory(prefix="gallery-orchard-", dir=ROOT / "target") as folder:
        game = Path(folder)
        shutil.copytree(GALLERY / "game", game / "game",
                        ignore=shutil.ignore_patterns(".rgine", "target", "Cargo.lock"))
        manifest = (GALLERY / "game.toml").read_text()
        manifest = section(manifest, "scenes", '''menu = "game/menu/scenes/menu.json"
orchard = "game/pocket-orchard/scenes/orchard.json"''')
        manifest = section(manifest, "tests", '''growth = "game/pocket-orchard/tests/growth.json"
fair = "game/pocket-orchard/tests/fair.json"
offline = "game/pocket-orchard/tests/offline.json"
provider = "game/pocket-orchard/tests/provider.json"
clock_rollback = "game/pocket-orchard/tests/clock-rollback.json"
save_migration = "game/pocket-orchard/tests/save-migration.json"''')
        manifest += '''
[[modules]]
id = "gallery-menu"
crate = "game/menu/gameplay"
interface = "v1"
state_version = 1
scenes = ["menu"]
capabilities = ["checkpoint", "presentation", "scene-state"]

[[modules]]
id = "gallery-pocket-orchard"
crate = "game/pocket-orchard/gameplay"
interface = "v1"
state_version = 1
scenes = ["orchard"]
capabilities = ["checkpoint", "presentation", "scene-state", "services"]
'''
        (game / "game.toml").write_text(manifest)
        for folder_name, scene, owner in (("menu", "menu", "gallery-menu"),
                                          ("pocket-orchard", "orchard", "gallery-pocket-orchard")):
            source = game / "game" / folder_name / "scenes" / f"{scene}.json"
            value = json.loads(source.read_text())
            value.pop("script")
            value["gameplay"] = owner
            source.write_text(json.dumps(value))
        run(game, "modules", "build")
        for route in ("growth", "fair", "offline", "provider", "clock_rollback", "save_migration"):
            report = run(game, "test", "--scenario", route)
            print(route, report["assertions"], "assertions passed")


if __name__ == "__main__":
    main()
