#!/usr/bin/env python3
"""Check that every published media file and sample name has a recorded origin.

docs/origins.toml holds the records. See "Asset origins" in docs/architecture.md.
"""
from fnmatch import fnmatch
from pathlib import Path
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
RECORDS = "docs/origins.toml"
MEDIA = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif", ".svg", ".ico", ".hdr", ".exr", ".ktx2",
         ".wav", ".ogg", ".mp3", ".flac", ".opus", ".mid", ".mp4", ".webm", ".mov",
         ".ttf", ".otf", ".woff", ".woff2", ".rgm", ".glb", ".gltf", ".fbx", ".obj", ".blend"}
# Licenses that allow commercial use, changes and redistribution of the files themselves.
# CC-BY also needs a visible credit in the game and its package.
LICENSES = {"CC0-1.0", "CC-BY-3.0", "CC-BY-4.0", "OFL-1.1", "MIT", "Apache-2.0", "BSD-3-Clause", "Zlib"}
# What each kind of origin has to say.
NEEDS = {
    "generated": ("source",),          # Written by a script or source file of this repository.
    "original": ("author",),           # Drawn or recorded by a person for this project.
    "capture": ("source",),            # A picture or video of our own games.
    "ai": ("tool", "terms"),           # Made by an AI service, with the terms that applied.
    "third-party": ("author", "url", "license", "checked"),
}


def problems(files, records):
    """Compare repository paths with the records. Returns readable problems."""
    found, owners = [], {}
    for number, record in enumerate(records.get("asset", []), 1):
        kind, patterns = record.get("origin"), record.get("files", [])
        label = f"asset {number} ({patterns[0] if patterns else 'no files'})"
        if kind not in NEEDS:
            found.append(f"{label}: unknown origin {kind!r}")
            continue
        found += [f"{label}: {kind} needs {field!r}" for field in NEEDS[kind] if not record.get(field)]
        if kind in ("generated", "capture"):
            for source in record.get("source", []):
                if source not in files:
                    found.append(f"{label}: missing source {source}")
        if kind == "third-party" and record.get("license") not in LICENSES:
            found.append(f"{label}: license {record.get('license')!r} is not accepted")
        for pattern in patterns:
            # Only models may use a pattern: scripts write hundreds. A new picture, sound
            # or font always needs a person to look at where it came from.
            if "*" in pattern and not (kind == "generated" and pattern.endswith(".rgm")):
                found.append(f"{label}: list {pattern} file by file")
            matches = [name for name in files if fnmatch(name, pattern)]
            if not matches:
                found.append(f"{label}: {pattern} matches no file")
            for name in matches:
                if name in owners:
                    found.append(f"{name}: recorded twice, in assets {owners[name]} and {number}")
                owners[name] = number
    for name in sorted(files):
        if Path(name).suffix.lower() in MEDIA and name not in owners:
            found.append(f"{name}: no recorded origin")
    return found


def name_problems(titles, records):
    names = {record.get("name"): record for record in records.get("name", [])}
    found = [f"{title}: search for games and trademarks with this name, then record the result"
             for title in sorted(titles - names.keys())]
    found += [f"{name}: no sample has this name" for name in sorted(names.keys() - titles)]
    return found + [f"{name}: needs 'checked' and 'result'" for name, record in names.items()
                    if not (record.get("checked") and record.get("result"))]


def sample_titles(files):
    titles = set()
    for name in files:
        if match := re.fullmatch(r"(samples/[^/]+/game/[^/]+)/README\.md", name):
            if any(other.startswith(match[1] + "/scenes/") for other in files):
                titles.add((ROOT / name).read_text(encoding="utf8").splitlines()[0].lstrip("# "))
    return titles


def self_test():
    base = {"files": ["a.png"], "origin": "third-party", "author": "A", "url": "https://a.example",
            "license": "CC0-1.0", "checked": 1}
    assert not problems({"a.png"}, {"asset": [base]})
    assert problems({"a.png", "b.wav"}, {"asset": [base]}) == ["b.wav: no recorded origin"]
    assert "not accepted" in problems({"a.png"}, {"asset": [base | {"license": "CC-BY-NC-4.0"}]})[0]
    assert "file by file" in problems({"a.png"}, {"asset": [base | {"files": ["*.png"]}]})[0]
    assert "needs 'url'" in problems({"a.png"}, {"asset": [base | {"url": ""}]})[0]
    assert "recorded twice" in problems({"a.png"}, {"asset": [base, base]})[0]
    assert name_problems({"New Game"}, {}) and name_problems(set(), {"name": [{"name": "Old"}]})


def main():
    self_test()
    listed = subprocess.check_output(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT)
    files = {name for name in listed.decode().split("\0") if name and (ROOT / name).is_file()}
    records = tomllib.loads((ROOT / RECORDS).read_text(encoding="utf8"))
    titles = sample_titles(files)
    found = problems(files, records) + name_problems(titles, records)
    if found:
        raise SystemExit(f"Record these in {RECORDS}:\n" + "\n".join(found))
    media = sum(Path(name).suffix.lower() in MEDIA for name in files)
    print(f"{media} media files and {len(titles)} sample names have a recorded origin.")


if __name__ == "__main__":
    main()
