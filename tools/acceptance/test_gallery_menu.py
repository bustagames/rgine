"""Check the authored gallery filter and HUDs against the real session and menu state."""
import json
import subprocess
import unittest

from project import CLI, ROOT


class GalleryMenu(unittest.TestCase):
    def invoke(self, *args, timeout=180):
        proc = subprocess.run([CLI, "--project", ROOT / "samples/gallery", *args],
                              cwd=ROOT, text=True, capture_output=True, timeout=timeout)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        return proc.stdout

    def setUp(self):
        self.invoke("modules", "build", timeout=900)

    def test_gallery_huds_work_without_a_browser(self):
        warnings = json.loads(self.invoke("validate"))["warnings"]
        self.assertEqual([line for line in warnings if "native players ignore" in line], [])

    def test_gallery_tag_filters(self):
        scenario = ROOT / "samples/gallery/game/menu/tests/filters.json"
        assertions = sum(len(step.get("expect", {})) for step in json.loads(scenario.read_text())["steps"])
        report = json.loads(self.invoke("test", "--scenario", "filters"))
        self.assertEqual(report["assertions"], assertions)
