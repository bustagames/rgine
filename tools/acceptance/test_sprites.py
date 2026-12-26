"""Synthetic sprite sheets shared by replay, native capture and browser probes."""
import struct
import subprocess
import sys
import zlib

from project import ProjectCase, ROOT
from test_workloads import png_rows


def png(width, height, pixels):
    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data)))
    rows = b"".join(b"\0" + pixels[i:i+4*width] for i in range(0, len(pixels), 4*width))
    return (bytes.fromhex("89504e470d0a1a0a")
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


class Sprites(ProjectCase):
    def setUp(self):
        super().setUp()
        self.manifest += '''
[assets.white]
path = "white.png"
[assets.pattern]
path = "pattern.png"
[assets.ramp]
path = "ramp.png"
sprite_filter = "linear"
'''
        (self.root / "white.png").write_bytes(png(4, 4, b"\xff" * 64))
        (self.root / "pattern.png").write_bytes(png(2, 2, bytes.fromhex(
            "ff0000ff 00ff00ff 0000ffff ffff00ff")))
        (self.root / "ramp.png").write_bytes(png(2, 1, bytes.fromhex("000000ff ffffffff")))
        self.scene.update(atlas="white", sprite_atlases=["pattern", "ramp"], fixed_camera=True,
                          view_style=dict(kind="pixel", width=80, height=60, lock="expand"))
        self.rust('''
let x = if input.action("begin") { 2 } else { 1 };
commands.push(CommandV1::SpriteCamera([x,1]));
let pattern = Some("pattern".into());
let sprites = vec![
    SpriteV1::Rect([0,0,4,4,5,5]),
    SpriteV1::Styled(StyledSpriteV1 { atlas:pattern.clone(), pivot:Some([0.,0.]), scale:[3.,4.],
        ..StyledSpriteV1::new([0,0,1,1,6,5]) }),
    SpriteV1::Styled(StyledSpriteV1 { atlas:pattern, pivot:Some([1.,1.]), rotation:90.,
        scale:[4.,3.], flip:[true,true], ..StyledSpriteV1::new([0,0,2,2,21,13]) }),
    SpriteV1::Styled(StyledSpriteV1 { tint:[0.,0.,1.], opacity:0.5,
        ..StyledSpriteV1::new([0,0,2,4,7,5]) }),
    SpriteV1::Styled(StyledSpriteV1 { tint:[0.,1.,0.],
        ..StyledSpriteV1::new([0,0,4,4,11,5]) }),
    SpriteV1::Styled(StyledSpriteV1 { atlas:Some("ramp".into()), pivot:Some([0.,0.]), scale:[5.,4.],
        ..StyledSpriteV1::new([0,0,2,1,31,5]) }),
];
commands.push(CommandV1::DrawSprites(sprites));
''')

        self.steps = [dict(expect={"/sprites/0":[0,0,4,4,5,5], "/sprites/2/atlas":"pattern",
                                   "/sprites/2/rotation":90.0, "/spriteCamera":[1,1]}),
                      dict(input={"actions":["begin"]}, expect={"/spriteCamera":[2,1]})]

    def test_m2_33_sprite_contract(self):
        self.replay()
        # Presentation can have a separate projection without altering gameplay.
        single = self.body
        self.rust(single + 'commands.push(CommandV1::ViewState(json!({"x":x})));')
        self.assertEqual(self.replay()["viewState"], {"x":2})
        self.rust(single)
        original = self.manifest
        self.manifest = "gpu_budget_bytes = 87\n" + original
        self.write()
        self.invoke("test", "--scenario", "probe", reject="needs 88 bytes")
        self.manifest = original
        self.manifest += "\n[cook.web]\npng_max_edge = 1\n"
        self.write()
        self.invoke("test", "--scenario", "probe", "--target", "web")
        self.steps = [dict(expect={"/tick":1})]
        source = self.body
        for old, new, reason in [
            ('Some("pattern".into())', 'Some("ghost".into())', "undeclared sprite atlas"),
            ('new([0,0,2,2', 'new([1,0,2,2', "outside scene atlas"),
            ("scale:[4.,3.]", "scale:[0.,3.]", "sprite scale"),
            ("opacity:0.5", "opacity:1.1", "sprite opacity"),
            ("tint:[0.,1.,0.]", "tint:[0.,-1.,0.]", "sprite tint"),
        ]:
            self.rust(source.replace(old, new))
            self.write()
            self.invoke("test", "--scenario", "probe", reject=reason)
        for old, new, diagnostic in [
            ("rotation:90.", "rotation:90., typo:1", "no field named `typo`"),
            ("SpriteCamera([x,1])", "SpriteCamera([0.5,1])", "expected `i32`"),
            ("SpriteCamera([x,1])", "SpriteCamera([1,2,3])", "expected an array with a size of 2"),
            ("Rect([0,0,4,4,5,5])", "Rect([0,0,4,4,5,5,1])", "expected an array with a size of 6"),
        ]:
            self.rust(source.replace(old, new))
            self.write()
            self.invoke("modules", "build", reject=diagnostic)
        self.rust(source)
        self.scene["sprite_atlases"].append("white")
        self.write()
        self.invoke("validate", reject="duplicate sprite atlas")

    def test_m2_33_sprite_capture(self):
        self.write()
        image = self.root / ".rgine/captures/sprites.png"
        self.invoke("capture", "--output", image)
        width, height, rows = png_rows(image.read_bytes())
        scale = min(width // 80, height // 60)
        left = (width % scale) // 2
        top = (height % scale) // 2

        def pixel(x, y):
            start = 4 * (left + x * scale + scale // 2)
            return tuple(rows[top + y * scale + scale // 2][start:start+3])

        red, green, blue = (255, 0, 0), (0, 255, 0), (0, 0, 255)
        self.assertEqual(pixel(4, 5), (255, 255, 255))
        self.assertEqual(pixel(5, 5), red)
        self.assertEqual(pixel(10, 5), green)
        self.assertEqual([pixel(x, y) for y in (10, 15) for x in (19, 22)],
                         [green, (255, 255, 0), red, blue])
        r, g, b = pixel(7, 5)
        self.assertTrue(185 <= r <= 190 and g == 0 and 185 <= b <= 190, (r, g, b))
        self.assertTrue(160 < pixel(34, 5)[0] < 180, pixel(34, 5))

    def test_m2_33_sprite_package(self):
        # Cover the lit shader here and the unlit one in the native capture.
        self.scene["lighting_2d"] = dict(ambient=[1,1,1], sprites=True)
        self.write()
        output = self.root.parent / "web"
        self.invoke("export", "--development", "--output", output)
        subprocess.run([sys.executable, "tools/test-parity.py", self.root, "--package", output],
                       cwd=ROOT, check=True, timeout=90)
        subprocess.run(["node", "tools/test-sprites.mjs", output],
                       cwd=ROOT, check=True, timeout=90)
