"""Check the authored gallery filter and HUDs against the real session and menu state."""
import json
import re
import subprocess
import tomllib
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
        self.assertEqual([line for line in warnings if "no font for" in line], [])

    def test_settings_offer_every_language(self):
        gallery = ROOT / "samples/gallery"
        manifest = tomllib.loads((gallery / "game.toml").read_text(encoding="utf8"))
        settings = (gallery / "game/menu/ui/settings.html").read_text(encoding="utf8")
        self.assertEqual(sorted(re.findall(r'data-locale="([^"]+)"', settings)),
                         sorted(manifest["localization"]["locales"]))

    def test_gallery_tag_filters(self):
        scenario = ROOT / "samples/gallery/game/menu/tests/filters.json"
        assertions = sum(len(step.get("expect", {})) for step in json.loads(scenario.read_text())["steps"])
        report = json.loads(self.invoke("test", "--scenario", "filters"))
        self.assertEqual(report["assertions"], assertions)

    def test_gallery_controls_fit_standard_gamepad(self):
        manifest = tomllib.loads((ROOT / "samples/gallery/game.toml").read_text(encoding="utf8"))
        settings = manifest["input"]
        self.assertEqual(set(settings["physical_controls"]), {
            "move", "look.stick", "start", "Escape", "jump", "interact", "restart", "pause", "camera",
            "1", "2", "3", "4",
        })
        self.assertEqual(settings["keyboard_shortcuts"]["Digit7"], "7")
        self.assertEqual(settings["keyboard_shortcuts"]["KeyJ"], "j")
        self.invoke("validate")
