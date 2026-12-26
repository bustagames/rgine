"""Check the authored gallery filter against the real session and menu state."""
import json
import subprocess
import unittest

from project import CLI, ROOT


class GalleryMenu(unittest.TestCase):
    def test_gallery_tag_filters(self):
        scenario = ROOT / "samples/gallery/game/menu/tests/filters.json"
        assertions = sum(len(step.get("expect", {})) for step in json.loads(scenario.read_text())["steps"])
        command = [CLI, "--project", ROOT / "samples/gallery"]
        build = subprocess.run([*command, "modules", "build"], cwd=ROOT,
                               text=True, capture_output=True, timeout=900)
        self.assertEqual(build.returncode, 0, build.stderr)
        proc = subprocess.run(
            [*command, "test", "--scenario", "filters"],
            cwd=ROOT, text=True, capture_output=True, timeout=180,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(json.loads(proc.stdout)["assertions"], assertions)
