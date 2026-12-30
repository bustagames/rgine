#!/usr/bin/env python3
"""Summarize automated and manually recorded evidence for one engine commit."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys


NATIVE = ("Linux", "Darwin", "Windows")
BROWSERS = ("chrome:BrowserWebGpu", "chrome:Gl", "firefox:Gl", "webkit:Gl")
MANUAL = (
    "desktop-installs",
    "android-install",
    "ios-install",
    "physical-browsers",
    "checkpoint-upgrade",
    "itch-draft",
    "diagnostics",
    "performance-review",
    "checklist-review",
)


def summarize(directory, commit):
    gates = {f"{system}:{lane}": [] for system in NATIVE for lane in ("quick", "native")}
    gates.update({name: [] for name in (
        "Linux:migration", "Linux:web", *BROWSERS, "hosted-ci", "licenses", "compatibility",
        "clean-incremental-cook", "itch-package", "repeat-itch-export", *MANUAL,
    )})
    rejected = []
    profiles = []
    receipts = []
    itch_digests = set()

    def record(gate, passed, source, **details):
        gates[gate].append({"status": "passed" if passed else "failed", "source": source, **details})

    for file in sorted(directory.rglob("*.json")):
        data = json.loads(file.read_text(encoding="utf-8"))
        if not isinstance(data, dict) or not data.get("kind"):
            continue
        kind = data["kind"]
        source = file.relative_to(directory).as_posix()
        engine = data.get("engine") or {}
        if kind == "profile-comparison":
            revision, clean = data.get("candidateEngineCommit"), data.get("candidateDirty") is False
        elif kind == "cook-comparison":
            # This report uses "clean" for the cold cook's results.
            revision, clean = engine.get("commit"), engine.get("dirty") is False
        else:
            revision = data.get("commit", engine.get("commit"))
            clean = data.get("clean", engine.get("dirty") is False)
        if revision != commit or clean is not True:
            rejected.append({"source": source, "reason": "different or dirty engine revision"})
            continue
        if kind == "workflow":
            record("hosted-ci", data["checks"] == data["packages"] == "success", source,
                   checks=data["checks"], packages=data["packages"])
        elif kind == "lanes":
            for lane, outcome in data["lanes"].items():
                gate = f"{data['system']}:{lane}"
                if gate in gates and outcome["status"] in ("passed", "failed"):
                    record(gate, outcome["status"] == "passed", source, seconds=outcome.get("seconds"))
        elif kind == "browser":
            for case in data["cases"]:
                gate = f"{data['browser']}:{case['backend']}"
                if gate in BROWSERS:
                    record(gate, case["status"] == "passed", source, version=data["version"],
                           buildId=data["buildId"], playerSha256=data["playerSha256"])
        elif kind == "licenses" and data["platform"] == "all":
            record("licenses", data["status"] == "passed" and bool(data["packages"]),
                   source, packages=len(data["packages"]))
        elif kind == "compatibility":
            record("compatibility", engine.get("lockedCommit") == commit,
                   source, revision=data["revision"], formats=data["formats"])
        elif kind == "cook-comparison" and data["target"] == "web":
            record("clean-incremental-cook", data["identical"], source,
                   bundle=data["bundle"], timingsMs={
                       phase: data[phase]["timingsMs"] for phase in ("clean", "incremental")
                   })
        elif kind == "itch-package":
            released = data["buildProfile"] == "release" and data.get("lockedCommit") == commit
            record("itch-package", released, source, buildId=data["buildId"],
                   sha256=data["sha256"], noticesSha256=data["noticesSha256"],
                   bytes=data["uncompressedBytes"], largestFileBytes=data["largestFileBytes"])
            if released:
                itch_digests.add(data["sha256"])
            if data["reproduced"]:
                record("repeat-itch-export", released, source, sha256=data["sha256"])
        elif kind == "profile-comparison":
            profiles.append({"source": source, **data})
        elif kind == "manual":
            receipts.append((source, data))

    for source, data in receipts:
        gate = data.get("gate")
        if gate not in MANUAL or data.get("status") not in ("passed", "failed") or not data.get("notes"):
            rejected.append({"source": source, "reason": "manual evidence needs a known gate, status and notes"})
            continue
        if gate == "itch-draft" and data.get("sha256") not in itch_digests:
            rejected.append({"source": source, "reason": "hosted draft must match an audited itch.io ZIP"})
            continue
        record(gate, data["status"] == "passed", source,
               buildId=data.get("buildId"), notes=data["notes"])

    if any((item.get("candidateBudget") or {}).get("passed") is False for item in profiles):
        gates["performance-review"].append({"status": "failed", "source": "profile comparison budget"})

    result = {}
    for name, evidence in gates.items():
        status = "pending"
        if evidence:
            status = "failed" if any(item["status"] == "failed" for item in evidence) else "passed"
        result[name] = {"status": status, "evidence": evidence}
    return {"commit": commit, "gates": result, "profiles": profiles, "rejected": rejected,
            "complete": all(gate["status"] == "passed" for gate in result.values())}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--commit", help="full engine commit ID, defaults to HEAD")
    parser.add_argument("--require-complete", action="store_true", help="exit nonzero for an open gate")
    args = parser.parse_args()
    if not args.directory.is_dir():
        parser.error("provide the directory containing evidence JSON files")
    commit = args.commit or subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if not re.fullmatch(r"(?:[a-f0-9]{40}|[a-f0-9]{64})", commit):
        parser.error("provide a full Git commit ID")
    result = summarize(args.directory, commit)
    print(json.dumps(result, indent=2))
    if args.require_complete and not result["complete"]:
        sys.exit(1)


if __name__ == "__main__":
    main()
