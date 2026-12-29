"""World passes of the rendering tiers, measured on small synthetic scenes."""
import json
from pathlib import Path

from project import MODULE, ProjectCase, png, png_rows, quads

TIERS = ("portable", "standard", "advanced")


def wall(left, right, z=0.0, half=6.0):
    return [(left, -half, z), (right, -half, z), (right, half, z), (left, half, z)]


def grey(value, width=4, height=4):
    return png(width, height, bytes((value, value, value, 255)) * (width * height))


class Graphics(ProjectCase):
    def setUp(self):
        super().setUp()
        self.static_scene()
        self.scene.update(fixed_camera=True, lighting=dict(
            ambient=[0.2, 0.2, 0.2], sunlight=[0.5, 0.5, 0.5], direction=[0, 0, 1]))
        self.shots = 0

    def asset(self, name, data):
        kind = "png" if data[:4] == b"\x89PNG" else "rgm"
        self.manifest += f'\n[assets.{name}]\npath = "{name}.{kind}"\n'
        (self.root / f"{name}.{kind}").write_bytes(data)

    def shot(self, *args, tier="standard"):
        """Capture the scene and return a function that reads a pixel at a fraction of the image."""
        self.write()
        self.shots += 1
        path = self.root.parent / f"shot-{self.shots}.png"
        report = self.invoke("capture", "--tier", tier, "--output", path, *args)
        self.assertEqual(report["renderingTier"], tier)
        width, height, rows = png_rows(path.read_bytes())

        def pixel(x, y=0.5):
            at = int(x * width) * 4
            return tuple(rows[int(y * height)][at:at + 3])
        pixel.rows = rows
        return pixel

    def profile(self, tier="standard", frames=2):
        self.write()
        report = self.invoke("profile", "--scenario", "probe", "--warmup", "0",
                             "--frames", str(frames), "--render", "--tier", tier)
        self.assertTrue(report["renderAvailable"], report["renderError"])
        return report

    def test_m3_9_surfaces_follow_mesh_sections(self):
        self.asset("panel", quads((3, wall(-6, 0)), (7, wall(0, 6))))
        self.scene["entities"] = [dict(id="panel", position=[0, 0, -5], components=dict(
            asset="panel", mesh_materials={"3": "left", "7": "right"}))]
        self.scene["graphics"] = dict(surfaces=dict(
            left=dict(base_color=[1, 0, 0], roughness=1), right=dict(base_color=[0, 1, 0], roughness=1)))
        for tier in TIERS:
            with self.subTest(tier=tier):
                pixel = self.shot(tier=tier)
                left, right = pixel(0.3), pixel(0.7)
                self.assertGreater(left[0], left[1] + 60)
                self.assertGreater(right[1], right[0] + 60)

        surfaces = self.scene["graphics"]["surfaces"]
        before = self.shot()(0.3)
        surfaces["left"]["emissive"] = [0, 0, 1]
        self.assertGreater(self.shot()(0.3)[2], before[2] + 60)
        del surfaces["left"]["emissive"]

        # A flat tangent-space normal changes nothing. One along the surface turns it from the sun.
        self.asset("flat", png(4, 4, bytes((128, 128, 255, 255)) * 16))
        self.asset("tilted", png(4, 4, bytes((255, 128, 128, 255)) * 16))
        surfaces["left"]["normal_texture"] = "flat"
        for old, new in zip(before, self.shot()(0.3)):
            self.assertLessEqual(abs(old - new), 3)
        surfaces["left"]["normal_texture"] = "tilted"
        self.assertLess(self.shot()(0.3)[0], before[0] - 30)

        self.scene["entities"][0]["components"]["mesh_materials"] = {"3": "missing"}
        self.write()
        self.invoke("validate", reject="panel uses an unknown mesh surface missing")

    def test_m3_9_large_maps_are_averaged(self):
        """A one-pixel checker reduced to a quarter of its size is even grey, not black or white."""
        edge = 64
        checker = b"".join(bytes(((x ^ y) & 1) * 255 for _ in range(3)) + b"\xff"
                           for y in range(edge) for x in range(edge))
        self.asset("checker", png(edge, edge, checker))
        # 188 is the sRGB value of half the light.
        self.asset("half", grey(188, edge, edge))
        self.asset("panel", quads((1, wall(-6, 6))))
        self.scene["entities"] = [dict(id="panel", position=[0, 0, -5], components=dict(
            asset="panel", mesh_materials={"1": "map"}))]
        surface = dict(base_color_texture="checker", roughness=1)
        self.scene["graphics"] = dict(texture_edge=16, surfaces=dict(map=surface))
        reduced = self.shot()
        surface["base_color_texture"] = "half"
        reference = self.shot()
        for x in (0.3, 0.41, 0.52, 0.7):
            for a, b in zip(reduced(x), reference(x)):
                self.assertLessEqual(abs(a - b), 3)

    def test_m3_9_post_processing_leaves_the_hud(self):
        self.asset("panel", quads((1, wall(-6, 6))))
        self.manifest += '\n[assets.ui-stage]\npath = "hud.html"\n'
        (self.root / "hud.html").write_text(
            '<div style="position:absolute;left:0;top:0;width:20%;height:100%;background:#336699"></div>',
            encoding="utf8")
        self.scene["required"] = ["ui-stage"]
        self.scene["entities"] = [dict(id="panel", position=[0, 0, -5], components=dict(
            asset="panel", mesh_materials={"1": "paint"}))]
        post = dict(tone_mapping="none")
        self.scene["graphics"] = dict(post=post, surfaces=dict(paint=dict(base_color=[0.4, 0.1, 0.1], roughness=1)))
        for tier in TIERS:
            with self.subTest(tier=tier):
                post.update(exposure=0, saturation=1)
                plain = self.shot(tier=tier)
                post["exposure"] = 1
                bright = self.shot(tier=tier)
                post.update(exposure=0, saturation=0)
                faded = self.shot(tier=tier)
                self.assertGreater(bright(0.5)[0], plain(0.5)[0] + 20)
                self.assertGreater(plain(0.5)[0], plain(0.5)[1] + 40)
                self.assertLessEqual(max(faded(0.5)) - min(faded(0.5)), 2)
                for image in (plain, bright, faded):
                    self.assertEqual(image(0.05), (0x33, 0x66, 0x99))

        report = self.profile("standard")["productionGraphics"]
        self.assertTrue(report["hdrRequested"])
        self.assertFalse(self.profile("portable")["productionGraphics"]["hdrActive"])
        # Bloom spreads light brighter than white, which only a float target holds.
        if report["hdrActive"]:
            self.scene["entities"][0]["components"]["mesh_materials"] = {"1": "lamp"}
            self.scene["graphics"]["surfaces"]["lamp"] = dict(base_color=[0, 0, 0], emissive=[8, 8, 8])
            self.asset("lamp", quads((1, wall(-0.5, 0.5, half=0.5))))
            self.scene["entities"][0]["components"]["asset"] = "lamp"
            post.update(exposure=0, saturation=1, bloom=0)
            dark = self.shot()
            post["bloom"] = 4
            glow = self.shot()
            self.assertGreater(sum(map(sum, glow.rows)), sum(map(sum, dark.rows)))

    def test_m3_9_scene_change_switches_the_target_format(self):
        """A scene with a float target can follow one without, and the other way round."""
        self.asset("panel", quads((1, wall(-6, 6))))
        self.scene["entities"] = [dict(id="panel", position=[0, 0, -5], components=dict(asset="panel"))]
        self.scene["graphics"] = dict(post=dict(tone_mapping="none"))
        other = json.loads(json.dumps(self.scene))
        other.update(id="other", graphics={})
        other.pop("static_scene")
        for scene, name in ((self.scene, "stage"), (other, "other")):
            scene["gameplay"] = "acceptance"
        self.scene.pop("static_scene")
        self.manifest = self.manifest.replace('stage = "stage.json"', 'stage = "stage.json"\nother = "other.json"')
        self.manifest += "\n" + MODULE.replace('scenes = ["stage"]', 'scenes = ["stage", "other"]')
        self.rust('''
if input.phase == PhaseV1::Step && input.tick % 2 == 0 {
    commands.push(CommandV1::Transition(if input.scene == "stage" { "other" } else { "stage" }.into()));
}
''')
        (self.root / "other.json").write_text(json.dumps(other))
        report = self.profile(frames=12)
        self.assertEqual(report["cpuUpdateUs"]["samples"], 12)

    def shadow_scene(self, light):
        self.scene["lighting"] = dict(ambient=[0.1, 0.1, 0.1], sunlight=[0, 0, 0], direction=[0, 0, 1],
                                      local_lights=[light])
        self.asset("panel", quads((1, wall(-6, 6))))
        self.asset("card", quads((1, wall(-0.4, 0.4, half=0.4))))
        # The card is between the light and the left of the wall, away from the middle of the view.
        self.scene["entities"] = [
            dict(id="panel", position=[0, 0, -8], components=dict(asset="panel")),
            dict(id="card", position=[-1.5, 0, -6], components=dict(asset="card"))]

    def test_m3_9_local_lights_cast_shadows(self):
        for kind, faces in (("spot", 1), ("point", 6)):
            with self.subTest(kind=kind):
                super().setUp()
                self.static_scene()
                self.scene["fixed_camera"] = True
                light = dict(kind=kind, position=[0, 0, -4], range=20, color=[1, 1, 1], intensity=6, shadows=True)
                if kind == "spot":
                    light.update(direction=[0, 0, -1], inner_angle=55, outer_angle=65)
                self.shadow_scene(light)
                lit = self.shot(tier="portable")
                shadowed = self.shot()
                changed = sum(sum(a) - sum(b) > 40 * 255 for a, b in zip(lit.rows, shadowed.rows))
                self.assertGreater(changed, 0, "the card casts no shadow")
                # Light and shadow agree where nothing is in the way.
                for a, b in zip(lit(0.7), shadowed(0.7)):
                    self.assertLessEqual(abs(a - b), 3)
                self.assertEqual(self.profile("portable")["productionGraphics"]["localShadowFaces"], 0)
                self.assertEqual(self.profile("standard")["productionGraphics"]["localShadowFaces"], faces)
                light["shadows"] = False
                self.assertEqual(self.shot().rows, lit.rows)

    def test_m3_2_occluders_keep_the_image(self):
        self.asset("panel", quads((1, wall(-0.5, 0.5, half=0.5))))
        box = dict(id="box", position=[0, 0, -4], components=dict(bounds=[3, 3, 1], color=[200, 60, 40]))
        self.scene["entities"] = [box] + [
            dict(id=f"behind-{i}", position=[i * 0.3 - 0.3, 0, -9 - i], components=dict(asset="panel"))
            for i in range(3)] + [
            dict(id="beside", position=[4, 0, -9], components=dict(asset="panel"))]
        plain, before = self.shot(), self.profile()
        self.assertEqual(before["peakOccludedEntities"], 0)
        box["components"]["occluder"] = True
        culled, after = self.shot(), self.profile()
        self.assertEqual(after["peakOccludedEntities"], 3)
        self.assertLess(after["peakTriangles"], before["peakTriangles"])
        self.assertEqual(culled.rows, plain.rows)
        # A box that the game switched off hides nothing.
        self.scene.pop("static_scene")
        self.scene["gameplay"] = "acceptance"
        self.manifest += "\n" + MODULE
        self.rust('commands.push(CommandV1::Active { entity: "box".into(), active: false });')
        self.assertEqual(self.profile()["peakOccludedEntities"], 0)

    def test_m3_9_gpu_particles_match_the_portable_tier(self):
        self.scene.update(atlas="dot", view_style=dict(kind="pixel", width=160, height=90, lock="fit"), particles=dict(
            capacity=64, gpu=True, emitters=dict(puff=dict(
                sprite=[0, 0, 4, 4], size=[10, 4], lifetime=[30, 60], velocity=[[-40, -40], [40, 40]],
                acceleration=[0, 20], visual=dict(color=[[1, 0.8, 0.2, 1], [0.2, 0.4, 1, 0]], spin=90),
                continuous=dict(position=[80, 45], count=2, interval_ticks=2)))))
        self.asset("dot", grey(255))
        cpu = self.shot("--ticks", "40", tier="portable")
        gpu = self.shot("--ticks", "40")
        empty = self.shot("--ticks", "0", tier="portable")
        drawn = sum(a != b for x, y in zip(cpu.rows, empty.rows) for a, b in zip(x, y))
        self.assertGreater(drawn, 100)
        different = sum(abs(a - b) > 24 for x, y in zip(cpu.rows, gpu.rows) for a, b in zip(x, y))
        self.assertLess(different, drawn * 0.05)
        self.steps = [dict(ticks=40, expect={"/tick": 40})]
        report = self.profile(frames=20)["productionGraphics"]["particles"]
        self.assertEqual(report["backend"], "gpu")
        self.assertGreater(report["gpuInstances"], 0)
        self.assertEqual(self.profile("portable", frames=20)["productionGraphics"]["particles"]["backend"], "cpu")

    def test_m3_9_baked_light_matches_the_runtime(self):
        self.scene["lighting"] = dict(ambient=[0.2, 0.2, 0.2], sunlight=[0.6, 0.6, 0.6], direction=[0, 0, 1])
        self.asset("panel", quads((1, wall(-6, 6))))
        surface = dict(base_color=[0.8, 0.8, 0.8], roughness=1)
        self.scene["graphics"] = dict(surfaces=dict(paint=surface))
        self.scene["entities"] = [dict(id="panel", position=[0, 0, -8], components=dict(
            asset="panel", mesh_materials={"1": "paint"}))]
        live = self.shot()
        open_bake = self.invoke("bake-lightmap", "--scene", "stage", "--entity", "panel", "--size", "32")
        self.assertEqual(open_bake["coveredTexels"], 32 * 32)

        def texel(report, x, y):
            _, _, rows = png_rows(Path(report["path"]).read_bytes())
            return rows[y][x * 4]
        self.assertAlmostEqual(texel(open_bake, 16, 16), 0.8 * 255, delta=1)
        self.asset("baked", Path(open_bake["path"]).read_bytes())
        surface["lightmap"] = "baked"
        for a, b in zip(live(0.5), self.shot()(0.5)):
            self.assertLessEqual(abs(a - b), 8)

        # A box between the receiver and the sun leaves the ambient light.
        self.scene["entities"].append(dict(id="box", position=[0, 0, 4], components=dict(
            bounds=[2, 2, 1], color=[9, 9, 9], occluder=True)))
        self.write()
        blocked = self.invoke("bake-lightmap", "--scene", "stage", "--entity", "panel", "--size", "32")
        self.assertNotEqual(blocked["digest"], open_bake["digest"])
        self.assertAlmostEqual(texel(blocked, 16, 16), 0.2 * 255, delta=1)
        self.assertAlmostEqual(texel(blocked, 2, 2), 0.8 * 255, delta=1)
        self.invoke("bake-lightmap", "--scene", "stage", "--entity", "box", reject="needs a mesh")
        self.invoke("bake-lightmap", "--scene", "stage", "--entity", "panel", "--size", "8",
                    reject="between 16 and 512")
