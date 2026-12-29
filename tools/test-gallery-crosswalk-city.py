#!/usr/bin/env python3
"""Simulate Crosswalk City for a long time with the fewest and the most people and cars.

Fails if two people overlap, a car touches anybody, or somebody gets stuck.
"""
import argparse
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "samples/gallery/game/crosswalk-city/gameplay"
API = ROOT / "crates/module-api"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--minutes", type=int, default=3, help="simulated minutes per run")
    parser.add_argument("--seeds", type=int, nargs="+", default=[42])
    args = parser.parse_args()
    lock = CRATE / "Cargo.lock"
    fresh = not lock.exists()
    try:
        for seed in args.seeds:
            env = os.environ | {"CARGO_TARGET_DIR": str(ROOT / "target/crosswalk-city"),
                                "CROSSWALK_CITY_MINUTES": str(args.minutes), "CROSSWALK_CITY_SEED": str(seed)}
            subprocess.run(["cargo", "test", "--release", "--test", "long_run", "--config",
                            f"patch.crates-io.rgine-module-api.path='{API}'", "--", "--nocapture"],
                           cwd=CRATE, env=env, check=True)
    finally:
        # The engine pins the dependencies of the modules itself.
        if fresh:
            lock.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
