"""Isolated, versioned asset conversion. All user paths are relative to the project."""

import hashlib
import json
import sys
import tempfile
from pathlib import Path

sys.path[:0] = [str(Path(__file__).parent), sys.argv[1]]

from adapter import import_pack
from compose import compose

MARKER = ".rgine-ui.json"


def inside(root, relative):
    if (
        not relative
        or any(c in relative for c in ("\\", ":", "\0"))
        or any(
            part in ("", ".", "..") or part.lower() in (".git", ".rgine", ".codex", ".agents")
            for part in relative.split("/")
        )
    ):
        raise ValueError("expected project-relative path")
    path = root / relative
    if path.is_absolute() and (not path.is_relative_to(root) or path.resolve() != path):
        raise ValueError("path must stay inside project without symlinks")
    return path


def digest(root):
    if not root.exists():
        return None
    if not root.is_dir() or root.is_symlink():
        raise ValueError("expected a directory without links")
    h = hashlib.sha256()
    total = 0
    for i, path in enumerate(sorted(root.rglob("*"))):
        if path.is_symlink() or i >= 50000:
            raise ValueError("unsupported link or directory too large")
        if path.is_dir() or path == root / MARKER:
            continue
        size = path.stat().st_size
        total += size
        if not path.is_file() or size > 64 << 20 or total > 1024 << 20:
            raise ValueError("unsupported file or oversized UI library")
        h.update(path.relative_to(root).as_posix().encode() + b"\0")
        with path.open("rb") as handle:
            h.update(hashlib.file_digest(handle, "sha256").digest())
    return h.hexdigest()


def current(out):
    value = digest(out)
    if value is None:
        return "absent"
    marker = out / MARKER
    if not marker.is_file() or json.loads(marker.read_text()).get("revision") != value:
        raise ValueError("destination is unmanaged or locally edited")
    return value


def check(expected, key, actual, message):
    if expected.get(key) is not None and expected[key] != actual:
        raise ValueError(message)


def run(args):
    request = args["request"]
    root = Path.cwd()
    source = inside(root, request["source"])
    out = inside(root, request["output"])
    if not source.is_dir() or source.is_relative_to(out) or out.is_relative_to(source):
        raise ValueError("source and output must be separate directories")
    layout = inside(root, request["layout"]) if request["layout"] else None
    if layout and (not layout.is_file() or layout.is_relative_to(out) or layout.stat().st_size > 1 << 20):
        raise ValueError("expected a separate layout file up to 1 MiB")
    if bool(request["font"]) != bool(request["fontAtlas"]) or (layout and request["font"]):
        raise ValueError("specify a font and atlas together during library import")
    font = [inside(source, request[k]) for k in ("font", "fontAtlas")] if request["font"] else []
    # Recover the previous complete directory if interrupted between renames.
    previous = root / ".rgine/temp" / ("ui-backup-" + hashlib.sha256(str(out).encode()).hexdigest())
    if previous.exists() and not out.exists():
        current(previous)
        if args["apply"]:
            previous.rename(out)
        else:
            raise ValueError("interrupted import, retry the previous apply")
    before = current(out)
    layout_bytes = layout.read_bytes() if layout else b""
    original = digest(source)
    source_hash = hashlib.sha256(
        original.encode() + layout_bytes + json.dumps(request, sort_keys=True).encode()
    ).hexdigest()
    check(args, "sourceHash", source_hash, "source changed since plan")
    with tempfile.TemporaryDirectory(dir=root / ".rgine/temp") as tmp:
        stage = Path(tmp) / "candidate"
        stage.mkdir()
        if layout:
            result = compose(source, stage, json.loads(layout_bytes))
        else:
            result = import_pack(source, stage, *font)
        after = digest(stage)
        check(args, "nextRevision", after, "candidate changed since plan")
        if before != after:
            check(args, "revision", before, "destination changed since plan")
        if args["apply"] and before != after:
            if (
                current(out) != before
                or digest(source) != original
                or (layout and layout.read_bytes() != layout_bytes)
            ):
                raise ValueError("files changed during import")
            (stage / MARKER).write_text(json.dumps(dict(version=1, revision=after)))
            out.parent.mkdir(parents=True, exist_ok=True)
            if previous.exists():
                current(previous)
                previous.rename(Path(tmp) / "recovered")
            if out.exists():
                out.rename(previous)
            try:
                stage.rename(out)
            except OSError:
                if previous.exists() and not out.exists():
                    previous.rename(out)
                raise
            if previous.exists():
                previous.rename(Path(tmp) / "old")
        return dict(
            result,
            adapterVersion=1,
            output=request["output"],
            sourceHash=source_hash,
            revision=before,
            nextRevision=after,
            applied=args["apply"],
            changed=before != after,
        )


if __name__ == "__main__":
    try:
        print(json.dumps(run(json.load(sys.stdin)), allow_nan=False))
    except Exception as error:
        raise SystemExit(f"{type(error).__name__}: {error}") from None
