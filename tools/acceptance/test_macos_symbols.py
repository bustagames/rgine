"""Look up real errors from stripped macOS players without driving a window."""
import json
import os
import re
import subprocess
import sys

from project import CLI, ProjectCase


class MacSymbols(ProjectCase):
    def test_m2_11_native_hardened_scripts(self):
        self.assertEqual(sys.platform, "darwin", "run this case in the native-macos lane")
        self.copy_project("fixtures/failures")
        source_path = self.root / "gameplay/src/lib.rs"
        source = source_path.read_text()
        plain = self.root / ".rgine/builds/plain.app"
        changed = self.root / ".rgine/builds/changed.app"
        archives = self.root / "kept"

        def packaged_files(output):
            resources = output / "Contents/Resources"
            index = json.loads((resources / "project.json").read_text())
            return index, {path.name for path in output.rglob("*") if path.is_file()}

        self.invoke("modules", "build", "--target", "macos")
        self.invoke("export", "--development", "--target", "macos", "--output", plain)
        plain_index, plain_files = packaged_files(plain)
        self.assertNotIn("lib.rs", plain_files)
        self.assertNotIn("protection", plain_index)

        source_path.write_text(source.replace('let mut state = if input.phase == PhaseV1::Enter {',
            'if input.phase == PhaseV1::Enter { return Err(ModuleErrorV1::new("injected", "injected failure")); }\n        let mut state = if input.phase == PhaseV1::Enter {'))
        self.invoke("modules", "build", "--target", "macos")
        report = self.invoke("export", "--development", "--target", "macos",
                             "--symbols", archives, "--output", changed)
        index, changed_files = packaged_files(changed)
        self.assertNotEqual(index["buildId"], plain_index["buildId"])
        self.assertNotIn("lib.rs", changed_files)
        self.assertNotIn("archive.json", changed_files)
        archive = archives / report["buildId"]
        self.assertEqual(report["symbols"], str(archive))
        self.assertFalse(str(archive).startswith(str(changed)))
        self.assertIn("modules", json.loads((archive / "archive.json").read_text()))

        home = self.root / "changed-home"
        home.mkdir()
        player = changed / "Contents/MacOS/rgine-player"
        try:
            subprocess.run([player], cwd=self.root, capture_output=True, text=True,
                           env=dict(os.environ, HOME=str(home)), timeout=12)
        except subprocess.TimeoutExpired:
            pass  # The error window stays open until a person dismisses it.
        log = home / "Library/Application Support/Rgine/logs/Rgine-failure-probes.log"
        text = log.read_text() if log.exists() else ""
        self.assertIn("RG-MODULE: module fixture-failures failed in enter", text)
        explained = subprocess.run([CLI, "--project", self.root, "explain-error",
                                    "--symbols", archives], input=text, text=True,
                                   capture_output=True, timeout=30, check=True)
        resolved = json.loads(explained.stdout)
        self.assertEqual(resolved["code"], "RG-MODULE")
        self.assertEqual(resolved["buildId"], report["buildId"])
        self.assertIn("injected failure", resolved["message"])

    def test_m2_24_macos_error_lookup(self):
        self.assertEqual(sys.platform, "darwin", "run this case in the native-macos lane")
        self.copy_project("fixtures/failures")
        source_path = self.root / "gameplay/src/lib.rs"
        source = source_path.read_text()
        archives = self.root / "kept"

        def package(name):
            output = self.root / f".rgine/builds/{name}.app"
            self.invoke("modules", "build", "--target", "macos")
            report = self.invoke("export", "--development", "--target", "macos",
                                 "--symbols", archives, "--output", output)
            archive = archives / report["buildId"]
            self.assertEqual(report["path"], str(output))
            self.assertEqual(report["symbols"], str(archive))
            self.assertTrue((archive / "rgine-player").is_file(),
                            "build the player with tools/build-macos")
            self.assertIn("modules", json.loads((archive / "archive.json").read_text()))

            # Exercise the release error wording using a development export;
            # the CLI requires a clean pinned engine for a release export.
            index_path = output / "Contents/Resources/project.json"
            index = json.loads(index_path.read_text())
            index["buildProfile"] = "release"
            index_path.write_text(json.dumps(index))

            player = output / "Contents/MacOS/rgine-player"
            packaged = {path.name for path in output.rglob("*") if path.is_file()}
            self.assertFalse(packaged & {"archive.json", "lib.rs", "rgine-player.dSYM"})
            sections = subprocess.run(["otool", "-l", player], text=True,
                                      capture_output=True, check=True).stdout
            self.assertNotIn("__DWARF", sections)
            names = subprocess.run(["nm", "-a", player], text=True, capture_output=True)
            self.assertNotIn("rgine_symbol_anchor", names.stdout)
            self.assertNotIn("rgine_render::", names.stdout)
            return report, archive, player

        def explain(text, folder=archives, ok=True):
            result = subprocess.run([CLI, "--project", self.root, "explain-error",
                                     "--symbols", folder], input=text, text=True,
                                    capture_output=True, timeout=30)
            self.assertEqual(result.returncode == 0, ok, result.stderr)
            return json.loads(result.stdout) if ok else result.stderr

        def logged(player, name, pattern, **extra):
            home = self.root / name
            home.mkdir()
            log = home / "Library/Application Support/Rgine/logs/Rgine-failure-probes.log"
            try:
                subprocess.run([player], cwd=self.root, capture_output=True, text=True,
                               env=dict(os.environ, HOME=str(home), **extra), timeout=12)
            except subprocess.TimeoutExpired:
                pass  # The error window stays open until a person dismisses it.
            text = log.read_text() if log.exists() else ""
            match = re.search(pattern, text, re.M | re.S)
            self.assertIsNotNone(match, f"no {pattern} in player log: {text[-2000:]}")
            return text[match.start():]

        # A failure on entry supplies a real error report without macOS key
        # injection or Accessibility permission.
        self.assertIn('let mut state = if input.phase == PhaseV1::Enter {', source)
        source_path.write_text(source.replace('let mut state = if input.phase == PhaseV1::Enter {',
            'if input.phase == PhaseV1::Enter { return Err(ModuleErrorV1::new("injected", "injected failure")); }\n        let mut state = if input.phase == PhaseV1::Enter {'))
        module_report, _, module_player = package("module")
        module_error = logged(module_player, "module-home", r"RG-MODULE: .*injected failure")
        self.assertIn(f"Build: {module_report['buildId']} (release)", module_error)
        resolved = explain(module_error)
        self.assertEqual(resolved["code"], "RG-MODULE")
        self.assertIn("injected failure", resolved["message"])

        source_path.write_text(source)
        panic_report, archive, panic_player = package("panic")
        panic = logged(panic_player, "panic-home", r"RG-PANIC:.*?Stack:\n",
                       RGINE_PANIC_TICK="0")
        self.assertIn(f"Build: {panic_report['buildId']} (release)", panic)
        self.assertNotIn("rgine_render::", panic)
        calls = [call for frame in explain(panic)["stack"] for call in frame]
        self.assertTrue(any((call.get("file") or "").endswith("player.rs") and call.get("line")
                            for call in calls), calls)
        self.assertTrue(any("rgine_" in (call.get("function") or "") for call in calls), calls)

        other = panic.replace(panic_report["buildId"], "0123456789abcdef")
        self.assertIn("no archive for build 0123456789abcdef", explain(other, ok=False))
        self.assertIn("belongs to build", explain(other, folder=archive, ok=False))
        self.assertIn("no build ID", explain("RG-MODULE: x", ok=False))
