#!/usr/bin/env python3
"""Raise the engine version in Cargo.toml and every lock file. See "Engine versions" in docs/architecture.md."""
import argparse
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
VERSION = re.compile(r'(\[workspace\.package\]\nversion = ")(\d+)\.(\d+)\.(\d+)(")')

# The engine's crates have no source in the lock file of a game.
CRATE = re.compile(r'(\[\[package\]\]\nname = "rgine(?:-host|-render|-runtime)?"\nversion = ")[^"]+(")')


def bump(version, part):
    major, minor, patch = version
    return {"major": (major + 1, 0, 0), "minor": (major, minor + 1, 0),
            "patch": (major, minor, patch + 1)}[part]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", choices=["patch", "minor", "major"],
                        help="patch: another iteration, minor: the start of a feature package, "
                             "major: a finished checklist")
    part = parser.parse_args().part
    path = ROOT / "Cargo.toml"
    text = path.read_text(encoding="utf8")
    match = VERSION.search(text)
    if not match:
        raise SystemExit("Cargo.toml has no workspace version")
    new = ".".join(map(str, bump(tuple(map(int, match.group(2, 3, 4))), part)))
    path.write_text(VERSION.sub(rf"\g<1>{new}\g<5>", text), encoding="utf8")
    cargo = "cargo" if sys.platform == "win32" else "tools/cargo"
    subprocess.run([cargo, "update", "--workspace", "--offline"], cwd=ROOT, check=True)
    for lock in sorted(path for area in ("fixtures", "samples") for path in ROOT.glob(f"{area}/*/rgine.modules.lock")):
        text = lock.read_text(encoding="utf8")
        lock.write_text(CRATE.sub(rf"\g<1>{new}\g<2>", text), encoding="utf8", newline="\n")
    print(new)
    print("Before its release, commit and run: python3 tools/build-times.py measure", file=sys.stderr)


if __name__ == "__main__":
    main()
