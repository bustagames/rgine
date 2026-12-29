#!/usr/bin/env python3
"""Check the records, tables and release check of build-times.py without compiling."""

import copy
from pathlib import Path
import runpy

tool = runpy.run_path(Path(__file__).with_name("build-times.py"))


def record(version, cpu="Test CPU", busy=()):
    build = {"cleanSeconds": {"runs": [80.0], "median": 80.0},
             "rebuildSeconds": {"runs": [9.5], "median": 9.5}, "outputMiB": 12.0}
    return {"version": version, "commit": "0123456789abcdef", "date": "2026-01-02",
            "machine": {"cpu": cpu, "cores": 8, "memoryGiB": 16, "system": "macOS 1.2"},
            "rustc": "rustc 1.2.3 (abc 2026-01-01)", "busy": list(busy),
            "builds": {"release": build, "dev": copy.deepcopy(build)}}


# Newest first by number, and a repeated measurement replaces the old one.
records = []
for one in (record("0.9.0"), record("0.10.0"), record("0.9.0", busy=["load"])):
    records = tool["merge"](records, one)
assert [one["version"] for one in records] == ["0.10.0", "0.9.0"]
assert records[1]["busy"] == ["load"]

# Another computer keeps its own record and its own table.
records = tool["merge"](records, record("0.10.0", "Other CPU"))
assert len(records) == 3
table = tool["document"](records)
assert table.count("| Version |") == 2
assert "| 0.10.0+0123456 | 2026-01-02 | 1.2.3 | 1 min 20 s / 9.5 s |" in table
assert "| 0.9.0+0123456* |" in table and "not measured" in table

# The release check needs the exact version and a current table.
problem = tool["problem"]
assert problem(records, "0.10.0", table) is None
assert "no recorded build time" in problem(records, "0.10.1", table)
assert "does not match" in problem(records, "0.10.0", table + "edited")
notes = tool["notes_for"](records, "0.9.0")
assert "0.9.0+" in notes and "0.10.0+" not in notes and "busy" in notes

# Wrappers and flags cannot reach a measured build, and their values are not recorded.
environment, removed = tool["build_environment"](
    {"PATH": "/bin", "RUSTC_WRAPPER": "sccache", "CARGO_INCREMENTAL": "1", "CARGO_HOME": "/cargo"})
assert removed == ["CARGO_INCREMENTAL", "RUSTC_WRAPPER"]
assert environment["RUSTC_WRAPPER"] == "" and "CARGO_INCREMENTAL" not in environment
assert environment["CARGO_HOME"]

assert set(tool["machine"]()) == {"cpu", "cores", "memoryGiB", "system"}
assert [tool["duration"](value) for value in (59.4, 59.96, 125)] == ["59.4 s", "1 min 00 s", "2 min 05 s"]
print("Build time records passed")
