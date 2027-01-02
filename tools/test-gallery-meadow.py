#!/usr/bin/env python3
"""Run the meadow unit tests and both routes through the gallery."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "samples/gallery/game/verdant-walk/gameplay"
GALLERY = ROOT / "samples/gallery"
CLI = ROOT / "target/debug/rgine"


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
    run(GALLERY, "modules", "build")
    overlook = run(GALLERY, "test", "--scenario", "walk")["snapshot"]
    assert overlook["scene"] == "meadow" and overlook["state"]["visited"]
    scene = json.loads((SOURCE.parent / "scenes/meadow.json").read_text())
    offset = scene["walk_grid"]["height_offset"]
    assert abs(overlook["position"][1] - offset - .08) < .001
    voices = {v["asset"]: v for v in overlook["audio"]["voices"]}
    assert voices["falls-loop"]["gain"] > .2 and voices["falls-loop"]["pan"] < 0
    bank = run(GALLERY, "test", "--scenario", "shoreline")["snapshot"]
    x, y, z = bank["position"]
    assert x > 9.5 and y < offset + .05 and z < -9, bank["position"]
    print("gallery meadow overlook, shoreline and crossing passed")
    if args.desktop:
        profile = run(GALLERY, "profile", "--scenario", "walk", "--warmup", "0",
                      "--frames", "3", "--render")
        assert profile["renderAvailable"] is True
        assert profile["gpuMs"]["samples"] == 3
        print("gallery meadow native render passed")
    if args.web:
        run(GALLERY, "modules", "build", "--target", "web")
        with tempfile.TemporaryDirectory(prefix="meadow-web-", dir=GALLERY / ".rgine") as folder:
            package = Path(folder) / "web"
            run(GALLERY, "export", "--development", "--keep-version", "--output", package)
            for probe in ("test-gallery-meadow", "test-verdant"):
                subprocess.run(["node", f"tools/{probe}.mjs", package],
                               cwd=ROOT, check=True, timeout=300)
            for name in ("shoreline", "walk"):
                subprocess.run([sys.executable, "tools/test-parity.py", GALLERY,
                                "--package", package, "--scenario", name],
                               cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
