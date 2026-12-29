#!/usr/bin/env python3
"""Note the engine that is built, and remind developers of growing build output."""

import hashlib
import os
from pathlib import Path
import subprocess
import sys
import time


LIMIT_KIB = 30 * 1024 * 1024
DAY = 24 * 60 * 60


COMPILES = {"build", "b", "check", "c", "clippy", "test", "t", "run", "r", "rustc", "bench"}


def data_folder() -> Path:
    """The Rgine data folder, as in crates/rgine/src/engines/installed.rs."""
    if os.name == "nt":
        return Path(os.environ["LOCALAPPDATA"]) / "Rgine"
    if sys.platform == "darwin":
        return Path(os.environ["HOME"]) / "Library/Application Support/Rgine"
    if data := os.environ.get("XDG_DATA_HOME"):
        return Path(data) / "rgine"
    return Path(os.environ["HOME"]) / ".local/share/rgine"


def note_build(engine: Path) -> None:
    """Leave the path for `rgine engines`, also when only a player is compiled."""
    folder = data_folder() / "tools/builds"
    folder.mkdir(parents=True, exist_ok=True)
    name = hashlib.sha256(str(engine).encode()).hexdigest()[:16]
    (folder / f"cargo-{name}.txt").write_text(str(engine), encoding="utf-8")


def main() -> None:
    target = Path(sys.argv[1])
    if len(sys.argv) > 2 and sys.argv[2] in COMPILES:
        try:
            note_build(target.parent.resolve())
        except (OSError, KeyError):
            pass  # The list is a convenience and must not hide the reminder.
    if not target.is_dir():
        return
    stamp = target / ".build-space-checked"
    try:
        if time.time() - stamp.stat().st_mtime < DAY:
            return
    except FileNotFoundError:
        pass
    # Measure the whole ignored build tree, including copied sample projects.
    # This is only a reminder to inspect the cleanup plan, not a deletion rule.
    result = subprocess.run(
        ["du", "-sk", str(target)], capture_output=True, text=True, check=True
    )
    size_kib = int(result.stdout.split()[0])
    stamp.touch()
    if size_kib >= LIMIT_KIB:
        print(
            f"Rgine build output uses {size_kib / 1024 / 1024:.1f} GiB. "
            "Run `rgine engines clean` to review reclaimable compiler files."
        )


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError):
        pass  # A reminder must never block a build.
