"""Rust scene ownership and fresh-project build acceptance."""
from pathlib import Path
import subprocess
import sys
import unittest


ROOT = Path(__file__).resolve().parents[2]


class RustGameplay(unittest.TestCase):
    def test_m2_40_rust_scene_binding(self):
        subprocess.run([sys.executable, "tools/test-rust-gameplay.py"],
                       cwd=ROOT, check=True, timeout=900)
