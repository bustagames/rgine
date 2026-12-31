#!/usr/bin/env python3
"""Check that the suite selects Git Bash on Windows and explains hosted failures."""

import contextlib
import io
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile


suite = runpy.run_path(Path(__file__).with_name("test-suite.py"))
git_bash = suite["git_bash"]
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


def hosted(code, timeout):
    """Return the annotation of a failed step, as the page of the run gets it."""
    output = io.TextIOWrapper(io.BytesIO(), encoding="utf8")
    with contextlib.redirect_stdout(output):
        try:
            suite["run_hosted"]([sys.executable, "-c", code], timeout)
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired):
            pass
        output.flush()
    lines = output.buffer.getvalue().decode("utf8").splitlines()
    return [line for line in lines if line.startswith("::error ")]


assert hosted("print('fine')", 60) == []
error, = hosted("print('100% \\033[31mred\\033[0m', flush=True); raise SystemExit('last: words')", 60)
assert error.endswith("::exit code 1%0A100%25 red%0Alast: words"), error
error, = hosted("import time; print('stuck', flush=True); time.sleep(60)", 3)
assert error.endswith("::timed out after 3 seconds%0Astuck"), error
print("Annotations of hosted failures passed")
