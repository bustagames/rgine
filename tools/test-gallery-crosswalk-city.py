#!/usr/bin/env python3
"""Replay the original Crosswalk City routes against its staged Rust module."""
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
    assert result.returncode == 0, (args, result.stderr[-4000:])
    return json.loads(result.stdout)


def main():
    with tempfile.TemporaryDirectory(prefix="gallery-rush-", dir=ROOT / "target") as folder:
        game = Path(folder)
        shutil.copytree(GALLERY / "game", game / "game",
                        ignore=shutil.ignore_patterns(".rgine", "target", "Cargo.lock"))
        manifest = (GALLERY / "game.toml").read_text()
        manifest = section(manifest, "scenes", '''menu = "game/menu/scenes/menu.json"
city = "game/crosswalk-city/scenes/city.json"
city-noon = "game/crosswalk-city/scenes/city-noon.json"
city-evening = "game/crosswalk-city/scenes/city-evening.json"''')
        manifest = section(manifest, "tests", '''traffic = "game/crosswalk-city/tests/traffic.json"
evening = "game/crosswalk-city/tests/evening.json"
gridlock = "game/crosswalk-city/tests/gridlock.json"''')
        manifest += '''
[[modules]]
id = "gallery-menu"
crate = "game/menu/gameplay"
interface = "v1"
state_version = 1
scenes = ["menu"]
capabilities = ["checkpoint", "presentation", "scene-state"]

[[modules]]
id = "gallery-crosswalk-city"
crate = "game/crosswalk-city/gameplay"
interface = "v1"
state_version = 1
scenes = ["city", "city-noon", "city-evening"]
capabilities = ["checkpoint", "presentation", "scene-state"]
'''
        (game / "game.toml").write_text(manifest)
        for folder_name, scene, owner in (("menu", "menu", "gallery-menu"),
                                          ("crosswalk-city", "city", "gallery-crosswalk-city"),
                                          ("crosswalk-city", "city-noon", "gallery-crosswalk-city"),
                                          ("crosswalk-city", "city-evening", "gallery-crosswalk-city")):
            source = game / "game" / folder_name / "scenes" / f"{scene}.json"
            value = json.loads(source.read_text())
            value.pop("script")
            value["gameplay"] = owner
            source.write_text(json.dumps(value))
        run(game, "modules", "build")
        for route in ("traffic", "evening", "gridlock"):
            report = run(game, "test", "--scenario", route)
            print(route, report["assertions"], "assertions passed")


if __name__ == "__main__":
    main()
