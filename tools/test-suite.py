#!/usr/bin/env python3
"""Run Rgine checks from a checkout, with isolated outputs and a JSON result per lane."""
import argparse
import collections
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PYTHON = sys.executable
CLI = "target/debug/rgine"
# Matches `patience` in browser-host.mjs: software rendering needs longer limits.
PATIENCE = 10 if os.environ.get("RGINE_SOFTWARE_GPU") == "1" else 1
WEB = {
    "fixtures/animation": ["animation"],
    "fixtures/lod": ["lod"],
    "fixtures/contracts": ["web", "iframe", "spatial"],
    "fixtures/materials": ["materials"],
    "fixtures/memory": ["preload"],
    "fixtures/physics": ["physics"],
    "fixtures/outline": ["outline"],
    "fixtures/players": ["players"],
    "fixtures/signal-vault": ["signal-vault"],
    "samples/gallery": ["sunwake", "target-run", "save-recovery",
                        "orchard", "verdant", "decode", "gallery-grid", "stream", "loading",
                        "parameters"],
}


def git_bash(git=None):
    """Find Git for Windows Bash without selecting the Windows WSL launcher."""
    git = git if git is not None else shutil.which("git")
    roots = Path(git).resolve().parents if git else ()
    for root in roots:
        for relative in ("bin/bash.exe", "usr/bin/bash.exe"):
            bash = root / relative
            if bash.is_file():
                return str(bash)
    for variable in ("ProgramFiles", "ProgramFiles(x86)"):
        if folder := os.environ.get(variable):
            bash = Path(folder) / "Git/bin/bash.exe"
            if bash.is_file():
                return str(bash)
    raise FileNotFoundError("Git for Windows bash.exe is required to run Rgine shell tools")


def run(*args, capture=False, timeout=1800):
    command = list(map(str, args))
    if os.name == "nt" and command[0] in {"tools/cargo", "tools/build-web", "tools/build-windows", "tools/check"}:
        command.insert(0, git_bash())
    print("+", " ".join(command), flush=True)
    if os.environ.get("GITHUB_ACTIONS") == "true" and not capture:
        return run_hosted(command, timeout)
    result = subprocess.run(command, check=True, text=True, timeout=timeout,
                            stdout=subprocess.PIPE if capture else None)
    return result.stdout


def annotate(command, reason, lines):
    """Show why a step failed on the page of the run, which needs no sign-in."""
    text = "\n".join(line[:300] for line in lines)
    # Colours only add noise, and a workflow command escapes these characters.
    # GitHub cuts the end of a longer message, which is the part that names the failure.
    text = "\n".join([reason, re.sub(r"\x1b\[[0-9;]*m", "", text)[-3500:]])
    text = text.replace("%", "%25").replace("\r", "").replace("\n", "%0A")
    title = " ".join(command[-6:]).replace("%", "%25").replace(",", "%2C").replace(":", "%3A")
    print(f"::error title={title}::{text}", flush=True)


def run_hosted(command, timeout):
    """Run a step on GitHub Actions and keep its last lines for an annotation."""
    lines = collections.deque(maxlen=80)
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)

    def follow():
        for raw in process.stdout:
            sys.stdout.buffer.write(raw)
            sys.stdout.buffer.flush()
            lines.append(raw.decode("utf8", "replace").rstrip())

    # Programs that the step left behind can hold the pipe open, so never wait for its end.
    reader = threading.Thread(target=follow, daemon=True)
    reader.start()
    try:
        code = process.wait(timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()
        reader.join(5)
        annotate(command, f"timed out after {timeout} seconds", list(lines))
        raise
    reader.join(5)
    if code:
        annotate(command, f"exit code {code}", list(lines))
        raise subprocess.CalledProcessError(code, command)
    return None


def quick():
    # The whole list takes 20 minutes with four cores, and a hosted Mac has three.
    run("tools/check", timeout=3600)


def native():
    run("tools/cargo", "build", "--release", "--locked", "-p", "rgine")
    run(PYTHON, "tools/test-native-stream.py")
    if sys.platform == "darwin":
        run("tools/cargo", "test", "--locked", "-p", "rgine-runtime",
            "--features", "audio-device", "audio::tests")
    # The player modules are optional, so the workspace tests skip them.
    run("tools/cargo", "test", "--locked", "-p", "rgine-render",
        "--features", "desktop-player", "--lib", "native_")
    if sys.platform != "win32":
        # Pixel checks that ordinary test runs skip for lack of an adapter. Each opens a
        # device of its own, and the Vulkan loader of Ubuntu 26.04 crashes when several do at once.
        run("tools/cargo", "test", "--locked", "-p", "rgine-render", "--features", "game-modules",
            "--lib", "--", "--ignored", "--test-threads=1")
    desktop = {"darwin": "macos", "linux": "linux", "win32": "windows"}.get(sys.platform)
    if desktop:
        run("tools/cargo", "clippy", "--locked", "-p", "rgine-render",
            "--features", "desktop-player", "--bin", "rgine-player", "--", "-D", "warnings")
        run(f"tools/build-{desktop}")
        run(PYTHON, "tools/test-next.py", "--lane", f"native-{desktop}", timeout=3600)
        run(PYTHON, "tools/test-modules.py", "--desktop", timeout=3600)


def web():
    run("node", "tools/test-crash-email.mjs")
    run("node", "tools/test-pointer-queue.mjs")
    run("node", "tools/test-sounds.mjs")
    run("tools/cargo", "build", "--locked", "-p", "rgine")
    for features in ("", "physics-2d", "physics-3d", "physics-2d,physics-3d"):
        run("tools/build-web", features)
        host = Path("target/web-host") / features
        notices = (host / "NOTICES.txt").read_text(encoding="utf8")
        for dimension in ("2d", "3d"):
            for package in ("parry", "rapier"):
                assert (f"\n{package}{dimension} " in notices) == (dimension in features), (features, package)
    run(PYTHON, "tools/test-cook.py", "--web")
    run(PYTHON, "tools/test-jobs.py", "--host", "target/web-host")
    with tempfile.TemporaryDirectory(dir="target", prefix="browser-") as temporary:
        root = Path(temporary)
        projects = {path.parent.as_posix() for area in ("fixtures", "samples")
                    for path in Path(area).glob("*/game.toml")}
        required = WEB.keys() | json.loads(Path("tools/replay-baseline.json").read_text()).keys()
        assert required <= projects, f"missing browser projects: {required - projects}"
        projects.remove("fixtures/modules")  # Needs players of its own, see below.
        for project in sorted(projects):
            folder = root / project
            folder.parent.mkdir(exist_ok=True)
            archive = root / (project + ".zip")
            if "[[modules]]" in (Path(project) / "game.toml").read_text(encoding="utf8"):
                for options in ((), ("--target", "web")):
                    run(CLI, "--project", project, "modules", "build", *options, timeout=1800)
            export = [CLI, "--project", project, "export", "--development", "--keep-version", "--itch", "--output"]
            run(*export, archive, capture=True)
            run(PYTHON, "tools/test-itch-package.py", archive)
            run(PYTHON, "tools/check-tree.py", "--zip", archive)
            if project == "samples/gallery":
                repeat = root / "second.zip"
                run(*export, repeat, capture=True)
                assert archive.read_bytes() == repeat.read_bytes(), "repeat export changed"
            with zipfile.ZipFile(archive) as package:
                assert len(set(package.namelist())) == len(package.namelist()), "duplicate ZIP entries"
                leaked = {"rgine-host.lock", "rgine.lock", "preview.js"} & {
                    Path(name).name for name in package.namelist()
                }
                assert not leaked, f"{project} includes development files: {sorted(leaked)}"
                package.extractall(folder)
            if project == "fixtures/contracts":
                static = root / "static"
                run(CLI, "--project", project, "export", "--development", "--keep-version", "--output", static, capture=True)
                files = lambda path: {p.name: p.read_bytes() for p in path.iterdir()}
                loose, packed = files(static), files(folder)
                # The two manifests name different targets and so different builds.
                indexes = [json.loads(side.pop("project.json")) for side in (loose, packed)]
                for index in indexes:
                    assert index.pop("target") and index.pop("buildId")
                assert indexes[0] == indexes[1], "static and zipped manifests differ"
                assert loose == packed, "static and zipped game differ"
            run(PYTHON, "tools/test-parity.py", project, "--package", folder, timeout=1800 * PATIENCE)
            for test in WEB.get(project, []):
                if test == "iframe" and os.environ.get("RGINE_EXTENDED_BROWSER_MATRIX") == "1":
                    for browser in ("chrome", "firefox", "webkit"):
                        report = Path("target/test-results") / f"browser-{browser}.json"
                        run("node", "tools/test-iframe.mjs", folder, browser, report,
                            timeout=240 * PATIENCE)
                else:
                    run("node", f"tools/test-{test}.mjs", folder, timeout=240 * PATIENCE)
        run("tools/build-web", "--inspector", "physics-2d,physics-3d")
        inspected = root / "inspected"
        run(CLI, "--project", "fixtures/physics", "modules", "build", "--target", "web",
            "--inspector", timeout=1800)
        run(CLI, "--project", "fixtures/physics", "export", "--development", "--keep-version", "--inspector",
            "--output", inspected, capture=True)
        run("node", "tools/test-inspector.mjs", inspected, timeout=240 * PATIENCE)
    run(PYTHON, "tools/test-modules.py", "--web", timeout=3600)
    run("node", "tools/test-preview.mjs", timeout=240 * PATIENCE)
    run("node", "tools/test-errors.mjs", timeout=240 * PATIENCE)
    run("node", "tools/test-instance-grid.mjs", "fixtures/instance-grid", timeout=240 * PATIENCE)
    run("node", "tools/test-views.mjs", "fixtures/views", timeout=240 * PATIENCE)
    run("node", "tools/test-hud-pointer.mjs", timeout=240 * PATIENCE)
    run("node", "tools/test-play-area.mjs", timeout=240 * PATIENCE)
    run("node", "tools/test-camera-area.mjs", timeout=240 * PATIENCE)
    for backend in ("default", "webgl2"):
        run("node", "tools/test-touch-pages.mjs", backend, timeout=240 * PATIENCE)
    run("node", "tools/test-motion.mjs", timeout=240 * PATIENCE)


def migration():
    run(PYTHON, "tools/test-migration.py")


LANES = {"quick": quick, "native": native, "migration": migration, "web": web}


def main():
    if not __debug__ or os.environ.get("PYTHONOPTIMIZE"):
        raise SystemExit("Run with Python assertions enabled")
    os.chdir(ROOT)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lane", choices=["all", *LANES], nargs="?", default="quick")
    args = parser.parse_args()
    os.environ.setdefault("RGINE_MODULE_TARGET_DIR", str(ROOT / "target/module-runners"))
    report = Path(f"target/test-results/{args.lane}.json")
    report.parent.mkdir(parents=True, exist_ok=True)
    # Bind exported evidence to the checkout, including local runs.
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    clean = not subprocess.check_output(
        ["git", "status", "--porcelain=v1", "--untracked-files=normal"], text=True).strip()
    os.environ["RGINE_EVIDENCE_COMMIT"] = commit
    os.environ["RGINE_EVIDENCE_CLEAN"] = "1" if clean else "0"
    results = {"kind": "lanes", "commit": commit, "platform": platform.platform(),
               "system": platform.system(), "clean": clean, "lanes": {}}
    failures = []
    for name, execute in LANES.items():
        if args.lane not in ("all", name):
            continue
        entry = results["lanes"][name] = {"status": "running"}
        report.write_text(json.dumps(results, indent=2) + "\n")
        started = time.monotonic()
        try:
            execute()
            if name != "quick":
                run(PYTHON, "tools/test-next.py", "--lane", name)
            entry["status"] = "passed"
        except Exception as error:
            failures.append(name)
            entry.update(status="failed", error=f"{type(error).__name__}: {error}")
            traceback.print_exc()
            if os.environ.get("GITHUB_ACTIONS") == "true":
                annotate([name], f"{type(error).__name__}: {error}", [])
        finally:
            entry["seconds"] = round(time.monotonic() - started, 2)
            report.write_text(json.dumps(results, indent=2) + "\n")
    print(report.read_text())
    if failures:
        raise SystemExit("Failed lanes: " + ", ".join(failures))


if __name__ == "__main__":
    main()
