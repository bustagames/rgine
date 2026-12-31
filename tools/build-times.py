#!/usr/bin/env python3
"""Measure how long the engine takes to compile and record it for each version.

measure  build the committed HEAD in a temporary checkout, then write the
         tracked history or a standalone report with --output
check    check the table and report whether the current version has a record
notes    print the release notes section of the current version
"""
import argparse
from datetime import date
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import tomllib

ROOT = Path(__file__).resolve().parents[1]
RECORDS = ROOT / "benchmarks/build-times.json"
TABLE = ROOT / "docs/build-times.md"
TOUCHED = "crates/runtime/src/lib.rs"
SLOW = 300  # A clean build above this many seconds runs once.
SUFFIX = ".exe" if os.name == "nt" else ""
# The release workflow and tools/check build the CLI with these commands.
BUILDS = {
    "release": ("tools/cargo build --release --locked -p rgine", f"target/release/rgine{SUFFIX}"),
    "dev": ("tools/cargo build --locked -p rgine", f"target/debug/rgine{SUFFIX}"),
    "web": ("tools/build-web", "target/web-host/rgine_render_bg.wasm"),
}
COMPILERS = {"cargo", "rustc", "clippy-driver", "rustdoc", "clang", "ld", "swift-frontend"}
KEPT = {"CARGO_HOME"}
SKEWING = {"RUSTFLAGS", "RUSTDOCFLAGS", "RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTC_BOOTSTRAP"}
INTRO = """# Engine build times

How long the engine itself takes to compile, for each version. The time of a
game built with it is separate. `tools/build-times.py` writes this file from
[build-times.json](../benchmarks/build-times.json), which also has every run,
the exact commands and the load of the computer. Do not edit it by hand.

Each cell shows a clean build, then a rebuild after touching
`{touched}`. Both are medians. Dependencies are downloaded
beforehand and compiler caches are off. *Release* and *Dev* build the
command line tools, and *Web* runs `tools/build-web`. An asterisk marks a
measurement taken while the computer was busy. Compare rows of one table only,
because each table is a different computer.

Run this once the commit with the new version exists, then commit both files:

```sh
python3 tools/build-times.py measure
```

The release workflow also measures Linux builds in a separate job and attaches
`rgine-build-times-linux.json` to the GitHub Release when measurements succeed.
The binaries and gallery can publish while this job is running. A normal
version bump does not measure anything.
"""


def output(*command, **options):
    return subprocess.check_output(command, text=True, **options).strip()


def version_of(root):
    manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf8"))
    return manifest["workspace"]["package"]["version"]


def load_records():
    return json.loads(RECORDS.read_text(encoding="utf8")) if RECORDS.is_file() else []


def build_environment(source):
    """The environment without settings that would change the timings, and their names."""
    environment = dict(source)
    removed = sorted(name for name in environment if name not in KEPT and
                     (name in SKEWING or name.startswith("CARGO_")))
    for name in removed:
        del environment[name]
    local = ROOT / ".toolchain/cargo/bin"
    if (local / f"cargo{SUFFIX}").is_file():
        environment["CARGO_HOME"] = str(ROOT / ".toolchain/cargo")
        environment["RUSTUP_HOME"] = str(ROOT / ".toolchain/rustup")
        environment["PATH"] = str(local) + os.pathsep + environment.get("PATH", "")
    # An empty value also overrides a wrapper such as sccache in Cargo's configuration.
    environment["RUSTC_WRAPPER"] = environment["RUSTC_WORKSPACE_WRAPPER"] = ""
    return environment, removed


def machine():
    """Hardware and system only. Never record the host name, the user or paths."""
    system, cpu, memory = f"{platform.system()} {platform.release()}", platform.processor(), None
    if sys.platform == "darwin":
        system = "macOS " + platform.mac_ver()[0]
        cpu = output("sysctl", "-n", "machdep.cpu.brand_string")
        memory = int(output("sysctl", "-n", "hw.memsize"))
    elif sys.platform == "linux":
        info = Path("/proc/cpuinfo").read_text()
        cpu = next((line.split(":", 1)[1].strip() for line in info.splitlines()
                    if line.startswith("model name")), platform.machine())
        memory = os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES")
    return {"cpu": cpu, "cores": os.cpu_count(), "memoryGiB": memory and round(memory / 2**30),
            "system": system}


def on_battery():
    if sys.platform == "darwin":
        return "Battery Power" in output("pmset", "-g", "batt").splitlines()[0]
    supplies = [path.read_text().strip() for path in Path("/sys/class/power_supply").glob("*/status")]
    return "Discharging" in supplies if supplies else None


def compilers():
    """Names of compilers that run now. Between runs, none of them is ours."""
    if os.name == "nt":
        return []
    names = {Path(line.strip()).name for line in output("ps", "-axo", "comm=").splitlines()}
    return sorted(names & COMPILERS)


def system_load():
    return [round(value, 2) for value in os.getloadavg()] if hasattr(os, "getloadavg") else None


def activity(first):
    """What would disturb a run. The load counts our own builds, so it only tells before the first."""
    found = [f"{name} running" for name in compilers()]
    load = system_load()
    if first and load and load[0] > os.cpu_count() / 2:
        found.append(f"load average {load[0]}")
    return found


def wait_until_quiet(minutes, first=False):
    limit = time.monotonic() + minutes * 60
    while (found := activity(first)) and time.monotonic() < limit:
        print(f"Waiting for a quiet computer: {', '.join(found)}", flush=True)
        time.sleep(15)
    return found


def summary(runs):
    return {"runs": [round(value, 1) for value in runs], "median": round(statistics.median(runs), 1)}


def web_problem(environment):
    sysroot = Path(output("rustc", "--print", "sysroot", env=environment))
    if not (sysroot / "lib/rustlib/wasm32-unknown-unknown").is_dir():
        return "the wasm32-unknown-unknown target is not installed"
    if not shutil.which("wasm-bindgen", path=environment["PATH"]):
        return "wasm-bindgen is not installed"
    return None


def measure(options):
    commit = output("git", "rev-parse", "HEAD", cwd=ROOT)
    environment, removed = build_environment(os.environ)
    notes = [f"Ignored environment settings: {', '.join(removed)}"] if removed else []
    # Python resolves a program through its own PATH, not through that of the child.
    os.environ["PATH"] = environment["PATH"]
    names = list(BUILDS)
    if problem := web_problem(environment):
        names.remove("web")
        notes.append(f"Web build skipped: {problem}")
    found = wait_until_quiet(options.wait, first=True)
    busy = {f"before the first run: {', '.join(found)}"} if found else set()
    load = system_load()
    battery = on_battery()

    work = Path(tempfile.mkdtemp(prefix="rgine-build-times-"))
    checkout = work / "engine"
    try:
        subprocess.run(["git", "worktree", "add", "--quiet", "--detach", str(checkout), commit],
                       cwd=ROOT, check=True)
        subprocess.run(["cargo", "fetch", "--locked"], cwd=checkout, env=environment, check=True)
        environment["CARGO_NET_OFFLINE"] = "true"

        def timed(name, kind):
            command = BUILDS[name][0].split()
            if os.name == "nt":
                command.insert(0, runpy.run_path(str(ROOT / "tools/test-suite.py"))["git_bash"]())
            before = wait_until_quiet(options.wait)
            log = work / "build.log"
            with log.open("w") as stream:
                start = time.perf_counter()
                code = subprocess.run(command, cwd=checkout, env=environment,
                                      stdout=stream, stderr=subprocess.STDOUT).returncode
                seconds = time.perf_counter() - start
            if code:
                print(log.read_text(errors="replace")[-4000:], file=sys.stderr)
                raise SystemExit(f"{name} build failed")
            if found := sorted({*before, *activity(first=False)}):
                busy.add(f"during {name}: {', '.join(found)}")
            print(f"{name} {kind}: {seconds:.1f} s", flush=True)
            return seconds

        builds = {}
        for name in names:
            clean = []
            while len(clean) < options.runs and not (clean and clean[0] > SLOW):
                shutil.rmtree(checkout / "target", ignore_errors=True)
                clean.append(timed(name, "clean"))
            rebuild = []
            for _ in range(options.runs):
                os.utime(checkout / TOUCHED)
                rebuild.append(timed(name, "rebuild"))
            command, product = BUILDS[name]
            builds[name] = {"command": command, "cleanSeconds": summary(clean),
                            "rebuildSeconds": summary(rebuild),
                            "outputMiB": round((checkout / product).stat().st_size / 2**20, 1)}
        record = {"version": version_of(checkout), "commit": commit, "date": date.today().isoformat(),
                  "machine": machine(), "rustc": output("rustc", "--version", env=environment),
                  "cargo": output("cargo", "--version", env=environment), "loadBefore": load,
                  "onBattery": battery, "busy": sorted(busy), "touched": TOUCHED,
                  "notes": notes, "builds": builds}
    finally:
        subprocess.run(["git", "worktree", "remove", "--force", str(checkout)], cwd=ROOT)
        shutil.rmtree(work, ignore_errors=True)
    if options.output:
        options.output.parent.mkdir(parents=True, exist_ok=True)
        options.output.write_text(json.dumps(record, indent=2) + "\n", encoding="utf8")
        records = [record]
    else:
        records = merge(load_records(), record)
        RECORDS.write_text(json.dumps(records, indent=2) + "\n", encoding="utf8")
        TABLE.write_text(document(records), encoding="utf8")
    print(notes_for(records, record["version"]))


def hardware(record):
    found = record["machine"]
    memory = f", {found['memoryGiB']} GiB" if found["memoryGiB"] else ""
    return f"{found['cpu']}, {found['cores']} cores{memory}, {found['system'].split()[0]}"


def merge(records, record):
    """Replace a previous measurement of the same version on the same hardware."""
    key = (record["version"], hardware(record))
    kept = [old for old in records if (old["version"], hardware(old)) != key]
    return sorted([*kept, record], key=lambda one: tuple(map(int, one["version"].split("."))), reverse=True)


def duration(seconds):
    if round(seconds) < 60:
        return f"{seconds:.1f} s"
    return "{} min {:02} s".format(*divmod(round(seconds), 60))


def tables(records):
    """One table for each computer, so that nobody compares different ones."""
    groups = {}
    for record in records:
        groups.setdefault(hardware(record), []).append(record)
    text = ""
    for name, group in groups.items():
        text += (f"\n### {name}\n\n| Version | Date | Rust | Release | Dev | Web | CLI size |\n"
                 "| --- | --- | --- | ---: | ---: | ---: | ---: |\n")
        for record in group:
            builds = record["builds"]
            cells = [" / ".join(duration(builds[kind][part]["median"]) for part in ("cleanSeconds", "rebuildSeconds"))
                     if kind in builds else "not measured" for kind in BUILDS]
            text += "| " + " | ".join([
                f"{record['version']}{'*' if record['busy'] else ''}", record["date"],
                record["rustc"].split()[1], *cells, f"{builds['release']['outputMiB']} MiB"]) + " |\n"
    return text


def document(records):
    return INTRO.format(touched=TOUCHED) + "\n## Results\n" + tables(records)


def notes_for(records, version):
    chosen = [record for record in records if record["version"] == version]
    busy = "\n\\* The computer was busy during this measurement.\n" if any(one["busy"] for one in chosen) else ""
    return ("## Engine build time\n\nClean build / rebuild after touching a core source file (medians).\n"
            + tables(chosen) + busy)


def problem(records, version, table):
    if not any(record["version"] == version for record in records):
        return (f"Rgine {version} has no recorded build time. "
                "Run python3 tools/build-times.py measure and commit the result.")
    if table != document(records):
        return "docs/build-times.md does not match benchmarks/build-times.json."
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    options = commands.add_parser("measure", help="build the committed HEAD several times and record it")
    options.add_argument("--runs", type=int, default=3, help="runs of each build (default 3)")
    options.add_argument("--wait", type=float, default=10,
                         help="minutes to wait for a quiet computer before each run (default 10)")
    options.add_argument("--output", type=Path, help="write one JSON report without changing the tracked history")
    commands.add_parser("check", help="check the table, and report whether the current version has a record")
    commands.add_parser("notes", help="print the release notes section of the current version")
    args = parser.parse_args()
    if args.command == "measure":
        if args.runs < 1:
            parser.error("--runs must be at least 1")
        return measure(args)
    records, version = load_records(), version_of(ROOT)
    table = TABLE.read_text(encoding="utf8") if TABLE.is_file() else ""
    if not any(record["version"] == version for record in records) and table == document(records):
        # A release does not wait for a measurement.
        print(f"No build-time record for Rgine {version} is committed in the source history.")
        return
    if found := problem(records, version, table):
        raise SystemExit(found)
    print(notes_for(records, version) if args.command == "notes" else f"Rgine {version} has a recorded build time.")


if __name__ == "__main__":
    main()
