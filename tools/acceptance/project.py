"""Small isolated projects for black-box acceptance tests against the real CLI."""
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import unittest
import zlib

from runner_space import free_runners

ROOT = Path(__file__).resolve().parents[2]
CLI = ROOT / "target/debug" / ("rgine.exe" if os.name == "nt" else "rgine")
MODULE = '''[[modules]]
id = "acceptance"
crate = "gameplay"
interface = "v1"
state_version = 1
scenes = ["stage"]
capabilities = ["scene-state", "presentation", "checkpoint", "physics", "services"]
'''


def png(width, height, pixels):
    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data)))
    rows = b"".join(b"\0" + pixels[i:i+4*width] for i in range(0, len(pixels), 4*width))
    return (bytes.fromhex("89504e470d0a1a0a")
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def png_rows(data):
    """Width, height and the bytes of each row of an eight-bit RGBA image."""
    width, height = struct.unpack_from(">II", data, 16)
    offset, compressed = 8, bytearray()
    while offset < len(data):
        length = struct.unpack_from(">I", data, offset)[0]
        if data[offset + 4:offset + 8] == b"IDAT":
            compressed.extend(data[offset + 8:offset + 8 + length])
        offset += length + 12
    lines, stride, rows = zlib.decompress(compressed), width * 4 + 1, []
    above = bytes(width * 4)
    for y in range(height):
        kind, row = lines[y * stride], bytearray(lines[y * stride + 1:(y + 1) * stride])
        for x in range(len(row) if kind else 0):
            left, corner = (row[x - 4], above[x - 4]) if x >= 4 else (0, 0)
            up = above[x]
            nearest = min((left, up, corner), key=lambda value: abs(left + up - corner - value))
            row[x] = (row[x] + (left, up, (left + up) // 2, nearest)[kind - 1]) % 256
        rows.append(bytes(row))
        above = row
    return width, height, rows


def quads(*parts, normal=(0, 0, 1), tangent=(1, 0, 0, 1)):
    """An RGM3 mesh with one section per quad. Each part is a material ID and
    four corners in counter-clockwise order, which take the UVs of a full map."""
    mesh = b"RGM3" + struct.pack("<I", len(parts))
    mesh += b"".join(struct.pack("<II", material, 2) for material, _ in parts)
    corners = ((0, 1), (1, 1), (1, 0), (0, 0))
    for _, points in parts:
        for index in (0, 1, 2, 0, 2, 3):
            mesh += struct.pack("<15f", *points[index], 1, 1, 1, *corners[index], *normal, *tangent)
    return mesh


def solid_png(red, green, blue, size=2):
    """A square image of one opaque colour."""
    return png(size, size, bytes([red, green, blue, 255]) * size * size)


class ProjectCase(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="rgine-accept-")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name) / "game"
        self.root.mkdir()
        self.addCleanup(free_runners)
        self.manifest = '''version = 1
name = "Acceptance"
description = "Isolated engine probe"
entry = "stage"
actions = ["begin", "retry"]
[scenes]
stage = "stage.json"
[tests]
probe = "probe.json"
''' + MODULE
        self.scene = dict(version=1, id="stage", gameplay="acceptance")
        self.gameplay = '''use rgine_module_api::{GameModuleV1, ModuleErrorV1, StateV1,
    TickInputV1, TickOutputV1, export_module};

#[derive(Default)]
struct Acceptance;

impl GameModuleV1 for Acceptance {
    fn update(&self, _input: TickInputV1, state: StateV1)
        -> Result<TickOutputV1, ModuleErrorV1> {
        Ok(state.into())
    }
}

export_module!("acceptance", state_version = 1, Acceptance);
'''
        self.steps = [dict(expect={"/tick": 1})]
        self.body = None

    def replace_gameplay(self, module, body):
        self.rust(body)
        path = self.root / "gameplay/src/lib.rs"
        path.write_text(self.gameplay.replace('export_module!("acceptance"', f'export_module!("{module}"'),
                        encoding="utf8")

    def rust(self, body):
        """Set a small Rust update. The body may update state and queue commands."""
        if self.scene.pop("static_scene", False):
            self.scene["gameplay"] = "acceptance"
            self.manifest += "\n" + MODULE
        self.body = body
        self.gameplay = '''use rgine_module_api::*;

#[derive(Default)]
struct Acceptance;

impl GameModuleV1 for Acceptance {
    #[allow(unused_variables, unused_mut)]
    fn update(&self, input: TickInputV1, saved: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = saved.into_value();
        let mut commands = Vec::new();
''' + body + '''
        let mut output = TickOutputV1::state(state.clone());
        output.request(CommandV1::SceneState(state))?;
        for command in commands {
            output.request(command)?;
        }
        Ok(output)
    }
}

export_module!("acceptance", state_version = 1, Acceptance);
'''

    def write(self):
        (self.root / "game.toml").write_text(self.manifest, encoding="utf8")
        (self.root / "stage.json").write_text(json.dumps(self.scene))
        (self.root / "probe.json").write_text(json.dumps(dict(seed=17, steps=self.steps)))
        if self.scene.get("static_scene"):
            return
        crate = self.root / "gameplay"
        (crate / "src").mkdir(parents=True, exist_ok=True)
        (crate / "Cargo.toml").write_text('''[package]
name = "acceptance-gameplay"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
rgine-module-api = "1"

[workspace]
''', encoding="utf8")
        (crate / "src/lib.rs").write_text(self.gameplay, encoding="utf8")

    def static_scene(self):
        self.scene.pop("gameplay", None)
        self.scene["static_scene"] = True
        self.manifest = self.manifest.replace(MODULE, "")

    def build_modules(self, target=None):
        args = ("modules", "build")
        if target:
            args += ("--target", target)
        return self.invoke(*args, timeout=1200)

    def copy_project(self, path, entry=None):
        shutil.copytree(ROOT / path, self.root, dirs_exist_ok=True,
                        ignore=shutil.ignore_patterns(".rgine", ".codex", "rgine.lock"))
        if entry:
            # Start in one scene of a project that has several samples.
            manifest = self.root / "game.toml"
            text = manifest.read_text(encoding="utf8")
            self.assertEqual(text.count('\nentry = "menu"\n'), 1)
            manifest.write_text(text.replace('\nentry = "menu"\n', f'\nentry = "{entry}"\n'), encoding="utf8")

    def invoke(self, *args, reject=None, timeout=180):
        command = [CLI, "--project", self.root, *args]
        proc = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=timeout)
        if (args[0] in {"test", "profile", "soak", "capture", "validate"}
                and "Run `rgine modules build`" in proc.stderr
                and (reject is None or reject not in proc.stderr)):
            self.build_modules()
            proc = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=timeout)
        if (args[0] == "export" and "--development" in args and "--host" not in args
                and "rgine modules build" in proc.stderr
                and (reject is None or reject not in proc.stderr)):
            target = args[args.index("--target") + 1] if "--target" in args else "web"
            self.build_modules(target)
            proc = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=timeout)
        self.assertNotIn("panicked", proc.stderr)
        if reject is not None:
            self.assertGreater(proc.returncode, 0, args)
            self.assertIn(reject, proc.stderr)
            return
        self.assertEqual(proc.returncode, 0, proc.stderr)
        return json.loads(proc.stdout)

    def replay(self):
        self.write()
        count = sum(len(step.get("expect", {})) for step in self.steps)
        self.assertGreater(count, 0)
        report = self.invoke("test", "--scenario", "probe")
        self.assertEqual(report["assertions"], count)
        self.assertEqual(report["snapshot"]["seed"], 17)
        return report["snapshot"]
