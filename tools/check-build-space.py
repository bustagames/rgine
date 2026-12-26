#!/usr/bin/env python3
"""Occasionally remind engine developers to inspect growing build output."""

from pathlib import Path
import subprocess
import sys
import time


LIMIT_KIB = 30 * 1024 * 1024
DAY = 24 * 60 * 60


def main() -> None:
    target = Path(sys.argv[1])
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
