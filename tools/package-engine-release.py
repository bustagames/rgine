#!/usr/bin/env python3
"""Package a clean, built desktop engine checkout for a GitHub Release."""

import argparse
from pathlib import Path
import platform as host_platform
import stat
import subprocess
import sys
import tomllib
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
PLATFORMS = {"linux": "Linux", "macos": "Darwin", "windows": "Windows"}


def output(*command):
    return subprocess.check_output(command, cwd=ROOT, text=True).strip()


def archive_file(archive, source, name):
    info = ZipInfo(name, (1980, 1, 1, 0, 0, 0))
    info.compress_type = ZIP_DEFLATED
    info.create_system = 3
    executable = name.endswith(("/rgine", "/rgine-player", "/rgine.exe", "/rgine-player.exe"))
    info.external_attr = (stat.S_IFREG | (0o755 if executable else 0o644)) << 16
    archive.writestr(info, source.read_bytes(), compresslevel=9)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=PLATFORMS)
    args = parser.parse_args()
    if host_platform.system() != PLATFORMS[args.platform]:
        parser.error(f"build the {args.platform} archive on its target OS")
    if output("git", "status", "--porcelain=v1", "--untracked-files=all"):
        parser.error("a release archive requires a clean checkout")

    commit = output("git", "rev-parse", "HEAD")
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    label = version
    executable = ".exe" if args.platform == "windows" else ""
    cli = ROOT / f"target/release/rgine{executable}"
    host = ROOT / f"target/{args.platform}-host"
    player = host / f"rgine-player{executable}"
    notices = host / "NOTICES.txt"
    receipt = host / "rgine-host.lock"
    for path in (cli, player, notices, receipt):
        if not path.is_file():
            parser.error(f"missing {path.relative_to(ROOT)}; build the CLI and native host first")
    if output(str(cli), "--version") != f"rgine {label}":
        parser.error("the CLI is not an official build; run tools/release-version.py, then build it again")
    expected = [commit, "", output("git", "hash-object", "--no-filters", "--", str(player)),
                output("git", "hash-object", "--no-filters", "--", str(notices))]
    if receipt.read_text().splitlines() != expected:
        parser.error("native host receipt does not match the checked-out commit and files")

    triple = output("tools/cargo" if args.platform != "windows" else "cargo", "-vV")
    triple = next(line.removeprefix("host: ") for line in triple.splitlines()
                  if line.startswith("host: "))
    cli_notices = ROOT / "target/release-assets/CLI-NOTICES.txt"
    cli_notices.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run([sys.executable, str(ROOT / "tools/licenses.py"), str(cli_notices), "", triple,
                    "rgine"], cwd=ROOT, check=True)

    machine = host_platform.machine().lower()
    arch = {"arm64": "aarch64", "amd64": "x86_64"}.get(machine, machine)
    destination = cli_notices.parent / f"rgine-{label}-{args.platform}-{arch}.zip"
    files = {
        f"bin/rgine{executable}": cli,
        "LICENSE": ROOT / "LICENSE",
        "CLI-NOTICES.txt": cli_notices,
        f"hosts/{args.platform}-host/rgine-player{executable}": player,
        f"hosts/{args.platform}-host/NOTICES.txt": notices,
        f"hosts/{args.platform}-host/rgine-host.lock": receipt,
    }
    with ZipFile(destination, "w") as archive:
        for name, source in files.items():
            archive_file(archive, source, name)
        archive.writestr("VERSION.txt", f"{label}\n{commit}\n")
        archive.writestr("README.txt", "Extract beside the matching clean source checkout.\n"
                         f"Copy hosts/{args.platform}-host into that checkout's "
                         f"target/{args.platform}-host.\n"
                         "Use bin/rgine with an explicit engine path when linking a project.\n")
    print(destination.relative_to(ROOT))


if __name__ == "__main__":
    main()
