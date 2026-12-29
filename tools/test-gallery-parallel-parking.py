#!/usr/bin/env python3
"""Compare the handling of the Parallel Parking car with the earlier version of the game."""
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "samples/gallery/game/parallel-parking/gameplay"
API = ROOT / "crates/module-api"


def main():
    lock = CRATE / "Cargo.lock"
    fresh = not lock.exists()
    try:
        env = os.environ | {"CARGO_TARGET_DIR": str(ROOT / "target/parallel-parking")}
        subprocess.run(["cargo", "test", "--config",
                        f"patch.crates-io.rgine-module-api.path='{API}'"],
                       cwd=CRATE, env=env, check=True)
    finally:
        # The engine pins the dependencies of the modules itself.
        if fresh:
            lock.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
