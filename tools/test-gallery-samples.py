#!/usr/bin/env python3
"""Build the gallery modules and replay every authored gallery route."""
import argparse
import json
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GALLERY = ROOT / "samples/gallery"
CLI = ROOT / "target/debug/rgine"


def run(cli, *args):
    result = subprocess.run([cli, "--project", GALLERY, *args], cwd=ROOT,
                            capture_output=True, text=True, timeout=900)
    if result.returncode:
        raise RuntimeError(f"{' '.join(args)} failed:\n{result.stderr[-5000:]}")
    return result.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, default=CLI)
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("scenarios", nargs="*")
    options = parser.parse_args()
    manifest = tomllib.loads((GALLERY / "game.toml").read_text())
    if not options.skip_build:
        run(options.cli, "modules", "build")
    names = options.scenarios or list(manifest["tests"])
    assertions = 0
    for name in names:
        report = json.loads(run(options.cli, "test", "--scenario", name))
        assertions += report["assertions"]
        print(f"{name}: passed", flush=True)
    print(f"{len(names)} gallery routes passed with {assertions} assertions.")


if __name__ == "__main__":
    main()
