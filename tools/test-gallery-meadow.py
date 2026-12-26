#!/usr/bin/env python3
"""Run the staged meadow port in unit tests and its original gallery route."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "samples/gallery/game/verdant-walk/gameplay"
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
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--web", action="store_true", help="export and open both browser backends")
    parser.add_argument("--desktop", action="store_true", help="render the meadow with the native GPU")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="gallery-meadow-", dir=ROOT / "target") as folder:
        crate = Path(folder)
        shutil.copytree(SOURCE, crate, dirs_exist_ok=True)
        subprocess.run([
            ROOT / "tools/cargo", "test", "--offline", "--manifest-path", crate / "Cargo.toml",
            "--config", f'patch.crates-io.rgine-module-api.path="{ROOT / "crates/module-api"}"',
        ], cwd=ROOT, check=True, timeout=900)
    with tempfile.TemporaryDirectory(prefix="gallery-meadow-route-", dir=ROOT / "target") as folder:
        game = Path(folder)
        shutil.copytree(GALLERY / "game", game / "game")
        manifest = (GALLERY / "game.toml").read_text()
        manifest = section(manifest, "scenes", '''menu = "game/menu/scenes/menu.json"
meadow = "game/verdant-walk/scenes/meadow.json"''')
        manifest = section(manifest, "tests", 'walk = "game/verdant-walk/tests/walk.json"')
        manifest += '''
[[modules]]
id = "gallery-menu"
crate = "game/menu/gameplay"
interface = "v1"
state_version = 1
scenes = ["menu"]
capabilities = ["checkpoint", "presentation", "scene-state"]

[[modules]]
id = "gallery-meadow"
crate = "game/verdant-walk/gameplay"
interface = "v1"
state_version = 1
scenes = ["meadow"]
capabilities = ["presentation", "scene-state"]
'''
        (game / "game.toml").write_text(manifest)
        for scene, owner in (("menu", "gallery-menu"), ("meadow", "gallery-meadow")):
            source = game / "game" / ("menu" if scene == "menu" else "verdant-walk") / "scenes" / f"{scene}.json"
            value = json.loads(source.read_text())
            value.pop("script")
            value["gameplay"] = owner
            source.unlink()
            source.write_text(json.dumps(value))
        run(game, "modules", "build")
        report = run(game, "test", "--scenario", "walk")
        assert report["snapshot"]["scene"] == "meadow"
        assert report["snapshot"]["state"]["visited"] is True
        print("gallery meadow original route passed")
        if args.desktop:
            profile = run(game, "profile", "--scenario", "walk", "--warmup", "0",
                          "--frames", "3", "--render")
            assert profile["renderAvailable"] is True
            assert profile["gpuMs"]["samples"] == 3
            print("gallery meadow native render passed")
        if args.web:
            run(game, "modules", "build", "--target", "web")
            package = game / ".rgine/meadow-web"
            run(game, "export", "--development", "--output", package)
            subprocess.run(["node", "tools/test-gallery-meadow.mjs", package],
                           cwd=ROOT, check=True, timeout=300)


if __name__ == "__main__":
    main()
