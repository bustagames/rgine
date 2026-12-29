"""Keep the credits screen in step with the third-party assets of each game."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

from project import ROOT

SCRIPT = ROOT / "samples/gallery/credits.py"
CREDIT = '''[[credit]]
kind = "{kind}"
author = "{author}"
source = "{source}"
url = "https://example.com"
license = "{license}"
works = [{works}]
{extra}
'''


def run(script, *args):
    return subprocess.run([sys.executable, script, *args], text=True, capture_output=True, timeout=60)


class GalleryCredits(unittest.TestCase):
    def test_gallery_credits_are_current(self):
        proc = run(SCRIPT, "--check")
        self.assertEqual(proc.returncode, 0, proc.stderr)

    def test_gallery_credits_join_games(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            script = root / "credits.py"
            shutil.copyfile(SCRIPT, script)
            screen = root / "game/menu/ui/credits.html"
            screen.parent.mkdir(parents=True)

            def game(name, **values):
                (root / "game" / name).mkdir(exist_ok=True)
                (root / "game" / name / "README.md").write_text(f"# {name.title()}\n", encoding="utf8")
                credit = {"kind": "Music", "author": "Ada", "source": "Tunes", "license": "CC-BY-4.0",
                          "extra": 'changes = "None"'} | values
                (root / "game" / name / "credits.toml").write_text(CREDIT.format(**credit), encoding="utf8")

            game("alpha", works='"One & Two"', extra='changes = "Cut to a loop"')
            game("beta", works='"Three"')
            game("gamma", works='"rock_01"', source="Stones", author="Bo", kind="Textures",
                 license="CC0-1.0", extra="")
            self.assertEqual(run(script).returncode, 0)
            html = screen.read_text(encoding="utf8")
            self.assertEqual(html.count('class="entry"'), 2)
            for text in ("Ada (Tunes)", "&quot;One &amp; Two&quot;, &quot;Three&quot;", "licenses/by/4.0/",
                         "Changes: Cut to a loop (Alpha)", "Used in Alpha, Beta", "By Bo"):
                self.assertIn(text, html)
            self.assertNotIn("rock_01", html)

            game("beta", works='"Four"')
            stale = run(script, "--check")
            self.assertNotEqual(stale.returncode, 0)
            self.assertIn("out of date", stale.stderr)
            for wrong, message in (({"extra": ""}, "changes"), ({"license": "CC-BY-NC-4.0"}, "CC-BY-NC-4.0")):
                game("beta", works='"Four"', **wrong)
                proc = run(script)
                self.assertNotEqual(proc.returncode, 0)
                self.assertIn("game/beta/credits.toml", proc.stderr)
                self.assertIn(message, proc.stderr)
