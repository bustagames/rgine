#!/usr/bin/env python3
"""Check that the suite selects Git Bash on Windows."""

from pathlib import Path
import runpy
import tempfile


git_bash = runpy.run_path(Path(__file__).with_name("test-suite.py"))["git_bash"]
with tempfile.TemporaryDirectory() as temporary:
    root = Path(temporary) / "Git"
    git = root / "cmd/git.exe"
    bash = root / "bin/bash.exe"
    git.parent.mkdir(parents=True)
    bash.parent.mkdir(parents=True)
    git.touch()
    bash.touch()
    assert git_bash(str(git)) == str(bash.resolve())
print("Windows shell selection passed")
