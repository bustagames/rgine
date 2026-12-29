"""Assemble an Android App Bundle base module from AAPT2's proto archive."""
from pathlib import Path
import shutil
import sys
from zipfile import ZIP_DEFLATED, ZipFile


proto, root, output = map(Path, sys.argv[1:])
with ZipFile(proto) as source, ZipFile(output, "w", compression=ZIP_DEFLATED) as module:
    for entry in sorted(source.infolist(), key=lambda entry: entry.filename):
        name = entry.filename
        if name == "AndroidManifest.xml":
            destination = "manifest/AndroidManifest.xml"
        elif name == "resources.pb" or name.startswith(("res/", "assets/")):
            destination = name
        else:
            continue
        if not entry.is_dir():
            with source.open(entry) as reader, module.open(destination, "w") as writer:
                shutil.copyfileobj(reader, writer)
    library = "lib/arm64-v8a/librgine_render.so"
    module.write(root / library, library)
