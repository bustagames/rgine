#!/usr/bin/env python3
"""Check that a release tags one commit per version number."""
from pathlib import Path
import runpy
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
tag_release = runpy.run_path(str(ROOT / "tools/release-version.py"))["tag_release"]


def git(directory, *args):
    subprocess.run(["git", "-c", "user.name=Rgine Test", "-c", "user.email=rgine-test@example.invalid",
                    "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", *args],
                   cwd=directory, check=True, stdout=subprocess.DEVNULL)


def fails(directory, message):
    try:
        tag_release(directory)
    except SystemExit as error:
        assert message in str(error), error
    else:
        raise AssertionError(f"expected: {message}")


with tempfile.TemporaryDirectory(prefix="rgine-release-version-") as folder:
    origin, work = Path(folder, "origin"), Path(folder, "work")
    origin.mkdir()
    git(origin, "init", "-q")
    (origin / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.3"\n')
    git(origin, "add", ".")
    git(origin, "commit", "-qm", "version")
    git(folder, "clone", "-q", str(origin), str(work))

    # The tag stays in this checkout, and a second run changes nothing.
    assert tag_release(work) == tag_release(work) == "1.2.3"
    assert not subprocess.check_output(["git", "tag"], cwd=origin)

    # The same commit can be released again, also with an annotated tag.
    git(origin, "tag", "-a", "v1.2.3", "-m", "version")
    assert tag_release(work) == "1.2.3"

    git(work, "commit", "-qm", "later", "--allow-empty")
    fails(work, "already another commit")
    git(work, "tag", "-d", "v1.2.3")
    fails(work, "already another commit")
    (work / "new.txt").write_text("change")
    fails(work, "clean checkout")
print("release version checks passed")
