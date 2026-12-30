#!/usr/bin/env python3
"""Validate an Rgine browser package against the itch.io HTML5 ZIP contract."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import sys
import zipfile

MAX_FILES = 1000
MAX_PATH_CHARS = 240
MAX_FILE = 200_000_000
MAX_UNCOMPRESSED = 500 * 1024 * 1024
REQUIRED = {
    "index.html",
    "favicon.png",
    "player.js",
    "errors.js",
    "sounds.js",
    "stream.js",
    "decode.js",
    "loading.js",
    "controls.js",
    "ui-scale.js",
    "text.js",
    "turn-hint.js",
    "saves.js",
    "rgine_render.js",
    "rgine_render_bg.wasm",
    "project.json",
    "NOTICES.txt",
}


def sha256(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    parser.add_argument("--report", type=Path, help="store the inspected ZIP's release evidence")
    parser.add_argument("--compare", type=Path, help="require the same bytes from a repeat export")
    args = parser.parse_args()
    package = args.package
    with zipfile.ZipFile(package) as archive:
        entries = [entry for entry in archive.infolist() if not entry.is_dir()]
        names = {entry.filename for entry in entries}
        if len(names) != len(entries) or len({name.casefold() for name in names}) != len(names):
            sys.exit("duplicate or case-conflicting ZIP entries")
        missing = REQUIRED - names
        if missing:
            raise SystemExit(f"missing required package files: {', '.join(sorted(missing))}")
        if len(entries) > MAX_FILES:
            raise SystemExit(f"package has {len(entries)} files; maximum is {MAX_FILES}")
        total = 0
        for entry in entries:
            path = entry.filename
            if len(path) > MAX_PATH_CHARS:
                raise SystemExit(f"path exceeds {MAX_PATH_CHARS} characters: {path}")
            if path.startswith(("/", "\\")) or any(part in ("", ".", "..") for part in path.split("/")):
                raise SystemExit(f"path is not relative and normalized: {path}")
            if "\\" in path or ":" in path or os.path.isabs(path):
                raise SystemExit(f"path is not portable: {path}")
            if entry.external_attr >> 28 == 0xA:
                raise SystemExit(f"symlink is not allowed in package: {path}")
            if entry.file_size > MAX_FILE:
                sys.exit(f"{path} exceeds the {MAX_FILE} byte per-file limit")
            total += entry.file_size
        if total > MAX_UNCOMPRESSED:
            raise SystemExit(f"package expands to {total} bytes; maximum is {MAX_UNCOMPRESSED}")
        bad_file = archive.testzip()
        if bad_file:
            sys.exit(f"CRC check failed for {bad_file}")
        notices = archive.read("NOTICES.txt")
        if not notices.strip():
            sys.exit("the package notices are empty")
        digest = sha256(package) if args.report or args.compare else None
        if args.compare and sha256(args.compare) != digest:
            sys.exit("repeat export changed the itch.io ZIP")
        if args.report:
            project = json.loads(archive.read("project.json"))
            evidence = {
                "kind": "itch-package", "commit": project["engine"]["commit"],
                "revision": project["revision"], "buildId": project["buildId"],
                "buildProfile": project["buildProfile"], "file": package.name, "sha256": digest,
                "clean": project["engine"]["dirty"] is False and project["engine"]["override"] is False,
                "lockedCommit": project["engine"]["lockedCommit"],
                "reproduced": args.compare is not None,
                "zipBytes": package.stat().st_size, "packageFiles": len(entries),
                "uncompressedBytes": total, "largestFileBytes": max(e.file_size for e in entries),
                "noticesSha256": hashlib.sha256(notices).hexdigest(),
            }
            args.report.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
    print(f"itch HTML5 ZIP passed: {len(entries)} files, {total} expanded bytes")


if __name__ == "__main__":
    main()
