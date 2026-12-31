"""Exercise a UI library through the public command without any installed game."""

import json
import shutil
import subprocess

from project import CLI, ROOT, ProjectCase, png_rows, solid_png

PREFAB = """%YAML 1.1
--- !u!1 &12
GameObject:
  m_Name: Capsule
  m_IsActive: 1
  m_Component:
  - component: {fileID: 13}
  - component: {fileID: 14}
--- !u!224 &13
RectTransform:
  m_GameObject: {fileID: 12}
  m_Father: {fileID: 0}
  m_Children: []
  m_LocalRotation: {x: 0, y: 0, z: 0, w: 1}
  m_LocalScale: {x: 1, y: 1, z: 1}
  m_AnchorMin: {x: 0, y: 0}
  m_AnchorMax: {x: 1, y: 1}
  m_SizeDelta: {x: -8, y: -4}
  m_Pivot: {x: 0.5, y: 0.5}
  m_AnchoredPosition: {x: 0, y: 0}
--- !u!114 &14
MonoBehaviour:
  m_Enabled: 1
  m_Sprite: {fileID: 21300000, guid: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa}
  m_Color: {r: 1, g: 1, b: 1, a: 1}
  m_Type: 1
  m_FillCenter: 1
  m_PreserveAspect: 0
  m_Material: {fileID: 0}
"""


class LayoutImport(ProjectCase):
    def test_v0_6_ui_layout_import(self):
        self.static_scene()
        self.write()
        source = self.root / "incoming" / "unusual folder"
        source.mkdir(parents=True)
        (source / "shape.png").write_bytes(solid_png(45, 72, 97, 6))
        (source / "shape.png.meta").write_text(
            "guid: " + "a" * 32 + "\nspriteBorder: {x: 2, y: 2, z: 2, w: 2}\n"
        )
        file = source / "widget.prefab"
        file.write_text(PREFAB)
        (source / "widget.prefab.meta").write_text("guid: " + "b" * 32 + "\n")
        # A slider references a nested instance by the stripped rectangle's local file ID.
        wrapper = (
            PREFAB.split("--- !u!114")[0].replace("m_Children: []", "m_Children: [{fileID: 22}]")
            + """--- !u!114 &14
MonoBehaviour:
  m_FillRect: {fileID: 22}
  m_Direction: 2
  m_MinValue: 0
  m_MaxValue: 2
  m_Value: 1
--- !u!1001 &21
PrefabInstance:
  m_SourcePrefab: {fileID: 100100000, guid: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb}
  m_Modification:
    m_Modifications:
    - target: {fileID: 13}
      propertyPath: m_AnchoredPosition.x
      value: 5
--- !u!224 &22 stripped
RectTransform:
  m_PrefabInstance: {fileID: 21}
"""
        )
        (source / "meter.prefab").write_text(wrapper)
        (source / "meter.prefab.meta").write_text("guid: " + "c" * 32 + "\n")
        cmd = ["import-ui", "--adapter-version", "1", "--source", "incoming", "--output", "ui-lib"]
        plan = self.invoke(*cmd, "--plan")
        self.assertEqual(plan["prefabs"], 2)
        self.assertFalse((self.root / "ui-lib").exists())
        file.write_text(PREFAB.replace("Capsule", "Toggle"))
        self.invoke(*cmd, "--apply", "--source-hash", plan["sourceHash"], reject="source changed")
        file.write_text(PREFAB)
        result = self.invoke(
            *cmd,
            "--apply",
            "--revision",
            plan["revision"],
            "--next-revision",
            plan["nextRevision"],
            "--source-hash",
            plan["sourceHash"],
        )
        self.assertEqual(plan["nextRevision"], result["nextRevision"])
        self.assertEqual(self.invoke(*cmd, "--plan")["revision"], result["nextRevision"])
        layout = self.root / "screen.json"
        layout.write_text(
            json.dumps(
                dict(
                    reference=[360, 720],
                    items=[
                        dict(id="go", prefab="widget", box=[20, 40, 120, 48], action="begin"),
                        dict(id="status", prefab="meter", box=[10, 20, 100, 50], fill="meter"),
                        dict(id="text", text="Ready and waiting", box=[5, 100, 150, 30]),
                        dict(id="value", bind="score", box=[5, 130, 150, 30]),
                    ],
                )
            )
        )
        compose = [
            "import-ui",
            "--adapter-version",
            "1",
            "--source",
            "ui-lib",
            "--layout",
            "screen.json",
            "--output",
            "preview",
        ]
        self.invoke(*compose, "--apply")
        hud = (self.root / "preview/hud.html").read_text()
        self.assertIn('data-action="begin"', hud)
        self.assertIn("left:19.00px;top:22.00px;width:92.00px;height:46.00px", hud)
        self.assertIn('data-image-fill="bottom" data-fill-amount="meter"', hud)
        self.assertIn("Ready and waiting", hud)
        self.assertIn('data-bind="score"', hud)
        width, height, rows = png_rows((self.root / "preview/hud-go.png").read_bytes())
        self.assertEqual((width, height), (120, 48))
        self.assertEqual(rows[21][4:8], bytes([45, 72, 97, 255]))
        shutil.move(source, source.with_name("elsewhere"))
        self.invoke(*cmd, "--apply")
        self.assertEqual(
            self.invoke(*compose, "--plan")["revision"], self.invoke(*compose, "--plan")["nextRevision"]
        )
        (self.root / "preview/hud.html").write_text("local edit")
        self.invoke(*compose, "--apply", reject="edited")
        self.assertEqual((self.root / "preview/hud.html").read_text(), "local edit")
        self.invoke(*cmd, "--plan", "--source-hash", "x", reject="--apply")
        self.invoke(
            "import-ui",
            "--source",
            "../outside",
            "--output",
            "x",
            "--adapter-version",
            "1",
            "--plan",
            reject="relative",
        )

        # A text entity forces flow layout, which cannot handle a reference canvas.
        layout.write_text(layout.read_text().replace("Ready and waiting", "Ready & waiting"))
        self.invoke(*compose[:-1], "literal", "--plan", reject="font atlas or a text binding")
        # Large screens must still load through the native positioned HUD parser.
        labels = [dict(id=f"label-{i}", text="Let's go", box=[1, 1, 64, 20]) for i in range(600)]
        layout.write_text(json.dumps(dict(reference=[960, 540], items=labels)))
        self.invoke(*compose[:-1], "dense", "--apply")
        self.manifest += '\n[assets.ui-stage]\npath = "dense/hud.html"\n'
        self.write()
        self.invoke("validate")

        request = dict(source="incoming", output="copy", adapterVersion=1)
        planned = self.mcp("ui_import_plan", request)
        self.assertFalse((self.root / "copy").exists())
        expected = {k: planned[k] for k in ("sourceHash", "revision", "nextRevision")}
        applied = self.mcp("ui_import_apply", dict(request=request, **expected))
        self.assertEqual(applied["nextRevision"], planned["nextRevision"])
        self.assertTrue((self.root / "copy/catalog.json").is_file())

    def prepare_imported_hud(self):
        self.static_scene()
        self.write()
        source = self.root / "incoming"
        source.mkdir()
        (source / "shape.png").write_bytes(solid_png(255, 0, 0, 6))
        (source / "shape.png.meta").write_text("guid: " + "a" * 32 + "\n")
        (source / "button.prefab").write_text(PREFAB)
        (source / "button.prefab.meta").write_text("guid: " + "b" * 32 + "\n")
        fill = PREFAB.replace(
            "  m_Type: 1\n",
            "  m_Type: 3\n  m_FillMethod: 1\n  m_FillOrigin: 0\n"
            "  m_FillAmount: 0.25\n  m_FillClockwise: 1\n",
        )
        (source / "meter.prefab").write_text(fill)
        (source / "meter.prefab.meta").write_text("guid: " + "c" * 32 + "\n")
        self.invoke("import-ui", "--adapter-version", "1", "--source", "incoming",
                    "--output", "ui-lib", "--apply")
        layout = dict(reference=[360, 240], items=[
            dict(id="go", prefab="button", box=[20, 20, 100, 48], action="begin", aria="Update"),
            dict(id="meter", prefab="meter", box=[20, 100, 100, 80], fill="amount"),
        ])
        (self.root / "screen.json").write_text(json.dumps(layout))
        request = dict(source="ui-lib", layout="screen.json", output="screen", adapterVersion=1)
        planned = self.mcp("ui_import_plan", request)
        expected = {key: planned[key] for key in ("sourceHash", "revision", "nextRevision")}
        applied = self.mcp("ui_import_apply", dict(request=request, **expected))
        self.assertEqual(applied["nextRevision"], planned["nextRevision"])
        bindings = json.loads((self.root / "screen/bindings.json").read_text())
        self.assertEqual(bindings["actions"], ["begin"])
        self.scene["ambient"] = [0, 0, 1]
        self.scene["required"] = ["ui-stage", *bindings["scene"]["required"]]
        self.manifest += '\n[assets.ui-stage]\npath = "screen/hud.html"\n'
        for asset, path in bindings["assets"].items():
            self.manifest += f'\n[assets.{asset}]\npath = "screen/{path}"\n'
        self.rust('''if input.phase == PhaseV1::Enter { state = json!({"amount":0.25}); }
if input.action("begin") { state["amount"] = json!(0.75); }''')
        self.write()

    def test_v0_6_imported_hud_in_browser(self):
        self.prepare_imported_hud()
        output = self.root / ".rgine/builds/imported-hud"
        self.invoke("export", "--development", "--output", output)
        subprocess.run(["node", "tools/test-imported-hud.mjs", output], cwd=ROOT,
                       check=True, timeout=180)

    def test_v0_6_capture_imported_hud(self):
        self.prepare_imported_hud()
        output = self.root / ".rgine/captures/imported-hud.png"
        self.invoke("capture", "--output", output)
        width, height, rows = png_rows(output.read_bytes())
        scale = min(width / 360, height / 240)
        x = round((width - 360 * scale) / 2 + 30 * scale)
        red, blue = bytes((255, 0, 0, 255)), bytes((0, 0, 255, 255))
        for position, color in [(44, red), (140, blue), (170, red)]:
            y = round((height - 240 * scale) / 2 + position * scale)
            self.assertEqual(rows[y][x * 4:x * 4 + 4], color, f"HUD pixel at {x}, {y}")

    def mcp(self, name, arguments):
        message = dict(
            jsonrpc="2.0", id=1, method="tools/call", params=dict(name=name, arguments=arguments)
        )
        response = subprocess.run(
            [CLI, "mcp", "--project", self.root],
            input=json.dumps(message) + "\n",
            text=True,
            capture_output=True,
            timeout=30,
            check=True,
        )
        result = json.loads(response.stdout)["result"]
        self.assertFalse(result.get("isError"), result)
        return result["structuredContent"]
