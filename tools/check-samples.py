#!/usr/bin/env python3
"""Check that the engine contains no code, names or files of the sample games."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
ENGINE = ("crates", "web", "assets", "Cargo.toml")
SAMPLES = ROOT / "samples"
# A path into the samples, or the folder's name as a path part. Statistics have a "samples" key.
PATHS = r'\bsamples[/\\]|["\']samples["\'](?!\s*[:\]])'


def sample_names():
    """Folder names and titles, so a new sample is covered without a change here."""
    names = set()
    for manifest in SAMPLES.glob("*/game.toml"):
        names.add(manifest.parent.name)
        for readme in manifest.parent.glob("game/*/README.md"):
            # A folder without scenes holds files that several games use.
            if (readme.parent / "scenes").is_dir():
                title = readme.read_text(encoding="utf8").splitlines()[0].lstrip("# ")
                names.update((readme.parent.name, title))
    return names


def main():
    names = sample_names()
    if len(names) < 2:
        raise SystemExit("Found no sample games to check against")
    # Match sky-steps, sky_steps, SkySteps and "Sky Steps" alike.
    words = [r"[-_ ]?".join(map(re.escape, re.split(r"[-_ ]+", name))) for name in sorted(names)]
    pattern = re.compile(f"{PATHS}|(?<![a-z])(?:{'|'.join(words)})(?![a-z])", re.IGNORECASE)
    contents = {path.read_bytes(): path for path in SAMPLES.rglob("*")
                if path.is_file() and ".rgine" not in path.parts}
    files = [path for name in ENGINE for path in
             ([ROOT / name] if (ROOT / name).is_file() else sorted((ROOT / name).rglob("*")))
             if path.is_file()]
    problems = []
    for path in files:
        data, name = path.read_bytes(), path.relative_to(ROOT).as_posix()
        if data and data in contents:
            problems.append(f"{name}: same file as {contents[data].relative_to(ROOT).as_posix()}")
        if match := pattern.search(name):
            problems.append(f"{name}: file name contains {match[0]!r}")
        try:
            lines = data.decode("utf8").splitlines()
        except UnicodeDecodeError:
            continue
        problems += [f"{name}:{number}: {match[0]!r}" for number, line in enumerate(lines, 1)
                     if (match := pattern.search(line))]
    if problems:
        raise SystemExit("Sample games leak into the engine:\n" + "\n".join(problems))
    print(f"{len(files)} engine files are free of {len(names)} sample names, sample paths and sample files.")


if __name__ == "__main__":
    main()
