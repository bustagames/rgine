#!/usr/bin/env python3
"""Build the Rgine Gallery as a static site for GitHub Pages.

The site goes to the ignored target/pages/site. Build the gallery from this
checkout or assemble the website around an existing gallery export.
"""
import argparse
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / "target/pages"
GAME = "samples/gallery"
# Pages rejects larger files in a push and larger sites in a deployment.
MAX_FILE = 100 * 1024 * 1024
MAX_SITE = 1024 * 1024 * 1024

def run(*args):
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(list(map(str, args)), cwd=ROOT, check=True)


def output(*args):
    return subprocess.check_output(list(map(str, args)), cwd=ROOT)


def check_limits(site):
    sizes = {path: path.stat().st_size for path in site.rglob("*") if path.is_file()}
    large = [path.name for path, size in sizes.items() if size >= MAX_FILE]
    if large or sum(sizes.values()) >= MAX_SITE:
        raise SystemExit(f"The site exceeds the GitHub Pages limits: {large or sum(sizes.values())}")
    return len(sizes), sum(sizes.values())


def build(itch_output=None):
    if output("git", "status", "--porcelain=v1", "--untracked-files=all"):
        raise SystemExit("Commit or set aside the changes in this checkout first, "
                         "so the version label names the exact source")
    # Pin a copy of the committed sample. The engine cannot commit a lock on itself.
    shutil.rmtree(WORK, ignore_errors=True)
    WORK.mkdir(parents=True)
    with tarfile.open(fileobj=io.BytesIO(output("git", "archive", "HEAD", GAME))) as archive:
        archive.extractall(WORK, filter="data")
    project = WORK / GAME
    run("tools/cargo", "build", "--locked", "-p", "rgine")
    cli = [ROOT / "target/debug/rgine", "--project", project]
    # Only a build of a release tag has a plain version number.
    official = b"+" not in output(cli[0], "--version")
    run(*cli, "link", *([] if official else ["--commit"]))
    run(*cli, "modules", "build", "--target", "web")
    # Release exports require committed game sources and resolved dependencies.
    # The pin belongs to this disposable copy, since the engine cannot pin itself.
    git = ["git", "-C", project]
    run(*git, "init", "--quiet")
    run(*git, "add", "--", ".")
    run(*git, "-c", "user.name=Rgine Build", "-c", "user.email=build@rgine.invalid",
        "-c", "commit.gpgSign=false", "-c", f"core.hooksPath={os.devnull}",
        "commit", "--quiet", "-m", "Pin the gallery release inputs")
    site = WORK / "site"
    # Keep the symbols of earlier builds: players can still report their errors.
    if itch_output is not None:
        run(*cli, "export", "--keep-version", "--itch", "--output", itch_output,
            "--symbols", ROOT / "target/pages-symbols")
    run(*cli, "export", "--keep-version", "--version-label", "--output", site / "play",
        "--symbols", ROOT / "target/pages-symbols")
    return site


def reuse_gallery(gallery):
    site = WORK / "site"
    if not all((gallery / name).is_file() for name in ("index.html", "project.json")):
        raise SystemExit("Expected a gallery export containing index.html and project.json")
    if gallery.is_relative_to(site.resolve()) or site.resolve().is_relative_to(gallery):
        raise SystemExit("The gallery export must be separate from target/pages/site")
    if site.exists():
        shutil.rmtree(site)
    shutil.copytree(gallery, site / "play")
    return site


def copy_website(site):
    # The empty .nojekyll makes Pages serve the repository files as they are.
    for name in ("index.html", ".nojekyll"):
        shutil.copyfile(ROOT / name, site / name)
    shutil.copytree(ROOT / "site", site / "site")
    (site / "assets/mascot").mkdir(parents=True)
    for name in ("logo.svg", "mascot/cat-walk.png"):
        shutil.copyfile(ROOT / "assets" / name, site / "assets" / name)


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--itch", type=Path, help="also write a local itch.io ZIP from the pinned gallery")
    mode.add_argument("--gallery", type=Path, help="assemble the site around an existing play directory")
    args = parser.parse_args()
    os.chdir(ROOT)
    site = reuse_gallery(args.gallery.resolve()) if args.gallery else build(args.itch)
    copy_website(site)
    files, size = check_limits(site)
    label = json.loads((site / "play/project.json").read_text(encoding="utf8"))["versionLabel"]
    print(f"{label}: {files} files, {size / 1e6:.1f} MB in {site.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
