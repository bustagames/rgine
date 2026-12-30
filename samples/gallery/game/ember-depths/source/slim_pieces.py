"""Copy the wall fittings of Ember Depths from the free pack with fewer triangles.

Run it with the Python of Blender 5.3, or with its `bpy` module, and the OBJ
folder of the modular pack that ../ASSETS.md lists:

    python slim_pieces.py OBJ_FOLDER
"""
from pathlib import Path
import sys

import bpy

COUNTS = {"Column_2": 200, "Props_Computer": 420}

for name, count in COUNTS.items():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.wm.obj_import(filepath=str(Path(sys.argv[1], name + ".obj")))
    piece = next(o for o in bpy.data.objects if o.type == "MESH")
    bpy.context.view_layer.objects.active = piece
    flat = piece.modifiers.new("flat", "DECIMATE")  # join the faces of flat areas first
    flat.decimate_type, flat.angle_limit, flat.delimit = "DISSOLVE", .02, {"MATERIAL"}
    bpy.ops.object.modifier_apply(modifier="flat")
    total = sum(len(p.vertices) - 2 for p in piece.data.polygons)
    slim = piece.modifiers.new("slim", "DECIMATE")
    slim.ratio = min(1, count / total)
    bpy.ops.wm.obj_export(filepath=str(Path(__file__).parent / "models" / (name + ".obj")), apply_modifiers=True,
                          export_uv=False, export_normals=False, export_triangulated_mesh=True)
    print(name, total, "->", min(total, count))
