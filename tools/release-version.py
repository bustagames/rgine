#!/usr/bin/env python3
"""Tag the checked-out commit as the official version in Cargo.toml, only in this checkout.

The release workflow runs this before it builds, so the programs carry the plain version
number. It fails when the number already belongs to another commit of the engine
repository, because a published version never changes. It prints the version.
"""
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def output(root, *command):
    return subprocess.check_output(["git", *command], cwd=root, text=True).strip()


def published(root, tag):
    """The commit of a tag in the engine repository, or None."""
    lines = output(root, "ls-remote", "origin", f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}").splitlines()
    # An annotated tag has a second line with its commit.
    return lines[-1].split()[0] if lines else None


def tag_release(root):
    if output(root, "status", "--porcelain=v1", "--untracked-files=all"):
        raise SystemExit("an official version needs a clean checkout")
    version = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf8"))["workspace"]["package"]["version"]
    tag = f"v{version}"
    commit = output(root, "rev-parse", "HEAD")
    if published(root, tag) not in (None, commit):
        raise SystemExit(f"{tag} is already another commit. Run tools/bump-version.py before the release")
    if not output(root, "tag", "--list", tag):
        output(root, "tag", tag, commit)
    elif output(root, "rev-parse", f"{tag}^{{commit}}") != commit:
        raise SystemExit(f"{tag} is another commit in this checkout")
    return version


if __name__ == "__main__":
    print(tag_release(ROOT))
