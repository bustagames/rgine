"""Declared contracts of a project: distribution, formats, streaming and release evidence."""
import json
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from project import MODULE, ProjectCase, ROOT


class Contracts(ProjectCase):
    def test_m4_0_distribution_settings_are_checked(self):
        self.static_scene()
        plain = self.manifest

        def declare(text):
            self.manifest = plain + "\n[distribution]\n" + text + "\n"
            self.write()

        declare('android_application_id = "org.example.game"\nios_bundle_id = "org.example.my-game"\n'
                'version = "1.20.3"\nbuild_number = 7\nandroid_target_sdk = 35\n'
                'orientation = "landscape"\nrotation_hint = true')
        self.invoke("validate")
        for bad, error in (
                ('android_application_id = "game"', "dotted Android application ID"),
                ('android_application_id = "org.1example"', "dotted Android application ID"),
                ('ios_bundle_id = "org.example.my_game"', "dotted Apple bundle ID"),
                ('version = "1.0"', "major.minor.patch"),
                ('version = "1.0.70000"', "major.minor.patch"),
                ('build_number = 0', "between 1 and 2100000000"),
                ('android_target_sdk = 21', "minimum of 26"),
                ('orientation = "sideways"', "unknown variant"),
                ('rotation_hint = "yes"', "expected a boolean"),
                ('password = "x"', "unknown field")):
            with self.subTest(bad=bad):
                declare(bad)
                self.invoke("validate", reject=error)
        declare('orientation = "dynamic"')
        for orientation in ("dynamic", "landscape", "portrait"):
            self.scene["orientation"] = orientation
            self.write()
            self.invoke("validate")
        self.scene["orientation"] = "sideways"
        self.write()
        self.invoke("validate", reject="unknown variant")

    def test_m4_0_compatibility_names_upgrade_risks(self):
        base = 'save_id = "org.example.save"\n' + self.manifest
        shipping = '\n[distribution]\nandroid_application_id = "org.example.game"\nbuild_number = %d\n'
        self.manifest = base + shipping % 4
        self.write()
        first = self.invoke("compatibility")
        self.assertEqual(first["formats"]["package"], 1)
        self.assertEqual(first["saveContract"]["modules"], {
            "acceptance": {"interface": "v1", "stateVersion": 1}})
        self.assertNotIn("comparison", first)
        report = self.root.parent / "first.json"
        report.write_text(json.dumps(first))

        def findings(manifest):
            self.manifest = manifest
            self.write()
            result = self.invoke("compatibility", "--previous", report)["comparison"]
            self.assertEqual(result["revision"], first["revision"])
            return [finding["kind"] for finding in result["findings"]]

        self.assertEqual(findings(base + shipping % 5), [])
        self.assertEqual(findings(base + shipping % 4), ["build-number-did-not-increase"])
        renamed = (base + shipping % 5).replace("org.example.save", "org.example.other")
        self.assertEqual(findings(renamed), ["save-namespace-changed"])
        moved = (base + shipping % 5).replace("org.example.game", "org.example.moved")
        self.assertEqual(findings(moved), ["application-identity-changed"])
        newer = (base + shipping % 5).replace("state_version = 1", "state_version = 2")
        self.assertEqual(findings(newer), ["module-migration-required"])
        self.static_scene()
        self.assertEqual(findings(base.replace(MODULE, "") + shipping % 5), ["module-removed"])

        broken = dict(first, reportVersion=2)
        report.write_text(json.dumps(broken))
        self.invoke("compatibility", "--previous", report, reject="unsupported compatibility report version 2")

    def test_m3_2_streams_screen_lod(self):
        self.manifest += '\n[assets.detail]\npath = "detail.rgm"\n[assets.coarse]\npath = "coarse.rgm"\n'
        self.scene.update(stream_screen_lod=True, vertical_fov=90)
        actor = dict(id="actor", movable=True, position=[0, 0, -5], components=dict(
            asset="detail", lod_radius=1, lod=[dict(screen_height=0.1, asset="coarse")]))
        self.scene["entities"] = [actor]
        self.rust('''
let z = if input.action("begin") { 10. } else if input.action("retry") { 0. }
    else { state["z"].as_f64().unwrap_or(0.) + if input.tick > 1 { state["step"].as_f64().unwrap_or(0.) } else { 0. } };
state["z"] = json!(z);
state["step"] = json!(if input.action("begin") { -1.5 } else { 0. });
commands.push(CommandV1::Camera([0., 0., z, 0., 0.]));
''')
        triangle = struct.pack("<18f", -1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0, 0)
        (self.root / "detail.rgm").write_bytes(b"RGM1" + triangle * 4)
        (self.root / "coarse.rgm").write_bytes(b"RGM1" + triangle)

        def level(name):
            return {"/assets/owners/lod": [name], "/assets/live": 1}
        # With this lens the height is 1 / (distance - 1). It is 0.071 from 15 units away and
        # 0.080 from 13.5, below the 0.11 that brings the detail back.
        self.steps = [dict(expect=level("detail")),
                      dict(input={"actions": ["begin"]}, expect=level("coarse")),
                      dict(expect=level("coarse")),
                      dict(input={"actions": ["retry"]}, expect=level("detail"))]
        self.replay()
        self.assertEqual(self.invoke("test", "--scenario", "probe", "--target", "web")["assertions"], 8)
        del actor["components"]["lod_radius"]
        self.write()
        self.invoke("validate", reject="requires a positive lod_radius")

    def test_m3_7_scripts_change_material_parameters(self):
        self.copy_project("fixtures/materials")
        path = self.root / "game.toml"
        manifest = path.read_text(encoding="utf8")
        self.manifest = manifest.replace('capabilities = ["scene-state"]',
                                         'capabilities = ["scene-state", "presentation"]')
        path.write_text(self.manifest, encoding="utf8")
        (self.root / "visit.json").write_text(json.dumps(dict(seed=7, steps=[
            dict(expect={"/materialParams/pool/tint": [0.0, 1.0, 0.5]})])))

        def request(entity, name, value):
            self.replace_gameplay("fixture-materials", f'''
commands.push(CommandV1::MaterialParams {{ entity: "{entity}".into(),
    params: Map::from([("{name}".into(), MaterialParamV1::{value})]) }});
''')
        request("pool", "tint", "Vector(vec![0., 1., 0.5])")
        self.invoke("test", "--scenario", "visit")
        for entity, name, value in (("pool", "tint", "Number(1.)"), ("pool", "tint", "Vector(vec![1., 1.])"),
                                    ("pool", "missing", "Number(1.)"), ("wall0", "tint", "Vector(vec![1.; 3])"),
                                    ("nobody", "tint", "Vector(vec![1.; 3])")):
            with self.subTest(entity=entity, name=name, value=value):
                request(entity, name, value)
                self.invoke("test", "--scenario", "visit", reject=entity)
        path.write_text(manifest, encoding="utf8")
        request("pool", "tint", "Vector(vec![0., 1., 0.5])")
        self.invoke("test", "--scenario", "visit", reject="presentation")


class Evidence(ProjectCase):
    COMMIT = "a" * 40

    def summarize(self, *records):
        with TemporaryDirectory() as directory:
            for index, record in enumerate(records):
                (Path(directory) / f"{index}.json").write_text(json.dumps(record))
            run = subprocess.run([sys.executable, ROOT / "tools/release-evidence.py", directory,
                                  "--commit", self.COMMIT], text=True, capture_output=True, check=True)
            strict = subprocess.run([sys.executable, ROOT / "tools/release-evidence.py", directory,
                                     "--commit", self.COMMIT, "--require-complete"], capture_output=True)
            result = json.loads(run.stdout)
            self.assertEqual(strict.returncode, 0 if result["complete"] else 1)
            return result

    def test_m4_0_release_evidence_belongs_to_one_clean_commit(self):
        lanes = dict(kind="lanes", commit=self.COMMIT, clean=True, system="Linux",
                     lanes=dict(quick=dict(status="passed"), native=dict(status="failed")))
        result = self.summarize(lanes)
        self.assertEqual(result["gates"]["Linux:quick"]["status"], "passed")
        self.assertEqual(result["gates"]["Linux:native"]["status"], "failed")
        self.assertEqual(result["gates"]["Darwin:quick"]["status"], "pending")
        self.assertFalse(result["complete"])
        for change in (dict(commit="b" * 40), dict(clean=False)):
            with self.subTest(change=change):
                result = self.summarize(dict(lanes, **change))
                self.assertEqual(result["gates"]["Linux:quick"]["status"], "pending")
                self.assertEqual(len(result["rejected"]), 1)

        cook = dict(kind="cook-comparison", target="web", bundle="1" * 64, identical=True,
                    clean=dict(timingsMs={"total": 10}), incremental=dict(timingsMs={"total": 2}))
        for commit, dirty, wanted in ((self.COMMIT, False, "passed"),
                                      (self.COMMIT, True, "pending"),
                                      ("b" * 40, False, "pending")):
            with self.subTest(commit=commit, dirty=dirty):
                result = self.summarize(dict(cook, engine=dict(commit=commit, dirty=dirty)))
                gate = result["gates"]["clean-incremental-cook"]
                self.assertEqual(gate["status"], wanted)
                if wanted == "passed":
                    self.assertEqual(gate["evidence"][0]["timingsMs"],
                                     {"clean": {"total": 10}, "incremental": {"total": 2}})
                else:
                    self.assertEqual(len(result["rejected"]), 1)

        # A hosted draft counts only for the archive that was audited.
        draft = dict(kind="manual", commit=self.COMMIT, clean=True, gate="itch-draft",
                     status="passed", notes="played", sha256="1" * 64)
        self.assertEqual(self.summarize(draft)["gates"]["itch-draft"]["status"], "pending")
        package = dict(kind="itch-package", commit=self.COMMIT, clean=True, lockedCommit=self.COMMIT,
                       buildProfile="release", buildId="1", sha256="1" * 64, noticesSha256="2" * 64,
                       uncompressedBytes=1, largestFileBytes=1, reproduced=False)
        result = self.summarize(draft, package)
        self.assertEqual(result["gates"]["itch-draft"]["status"], "passed")
        self.assertEqual(result["gates"]["repeat-itch-export"]["status"], "pending")

    def test_m4_0_android_bundle_module_layout(self):
        folder = self.root
        library = folder / "lib/arm64-v8a/librgine_render.so"
        library.parent.mkdir(parents=True)
        library.write_bytes(b"library")
        proto, output = folder / "proto.apk", folder / "base.zip"
        with ZipFile(proto, "w") as archive:
            for name in ("AndroidManifest.xml", "resources.pb", "res/drawable/icon.png",
                         "assets/rgine/project.json", "META-INF/MANIFEST.MF"):
                archive.writestr(name, name)
        subprocess.run([sys.executable, "-I", "-B", ROOT / "tools/android-bundle-module.py",
                        proto, folder, output], check=True)
        with ZipFile(output) as module:
            self.assertEqual(set(module.namelist()), {
                "manifest/AndroidManifest.xml", "resources.pb", "res/drawable/icon.png",
                "assets/rgine/project.json", "lib/arm64-v8a/librgine_render.so"})
            self.assertEqual(module.read("manifest/AndroidManifest.xml"), b"AndroidManifest.xml")
