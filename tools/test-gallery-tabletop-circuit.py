#!/usr/bin/env python3
"""Drive every Tabletop Circuit track alone, with each computer driver.

Fails if a better driver is not faster, cars leave the slot too often, or
holding the button all the time wins.
"""
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "samples/gallery/game/tabletop-circuit/gameplay"
API = ROOT / "crates/module-api"


def main():
    lock = CRATE / "Cargo.lock"
    fresh = not lock.exists()
    try:
        env = os.environ | {"CARGO_TARGET_DIR": str(ROOT / "target/tabletop-circuit")}
        subprocess.run(["cargo", "test", "--release", "--test", "laps", "--config",
                        f"patch.crates-io.rgine-module-api.path='{API}'", "--", "--nocapture"],
                       cwd=CRATE, env=env, check=True)
    finally:
        # The engine pins the dependencies of the modules itself.
        if fresh:
            lock.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
