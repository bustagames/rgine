"""Build the door of Ember Depths from a free kit: its shape in models/, and a picture of its front.

The picture holds the surface detail of the kit with its own shading. surfaces.py puts it
into the atlas once for each key, and placeholders.py stretches it over the shape.
Run it with the Python of Blender 5.3, or with its `bpy` module:

    python import_doors.py GLTF_FOLDER

GLTF_FOLDER holds the glTF platforms of the kit that ../ASSETS.md lists, together with
the pictures of its Textures folder.
"""
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).parent
WIDE, TALL = 6, 4  # the opening, in metres
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def add(name, place):
    """Import a part and put it in place with its transform applied."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(Path(sys.argv[1], name + ".gltf")))
    found = []
    for o in set(bpy.data.objects) - before:
        if o.type == "MESH":
            o.data.transform(place @ o.matrix_world)
            if place.determinant() < 0:
                o.data.flip_normals()
            o.parent, o.matrix_world = None, Matrix()
            found.append(o)
    return found


# A frame 4.84 by 5 metres, and two leaves that meet behind its opening.
frame = add("Door_Frame_SquareTall", Matrix.Diagonal((WIDE / 4.86, 1.3, TALL / 5.01, 1)))
leaves = []
for side in (1, -1):
    leaves += add("Door_Metal", Matrix.Diagonal((side * 1.06, 1, TALL * .95 / 4.05, 1)))
parts = frame + leaves

world = scene.world = bpy.data.worlds.new("light")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (.75, .78, .85, 1)
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle = 2.2, .3
sun.rotation_euler = Vector((0, .75, -1)).to_track_quat("-Z", "Y").to_euler()
eye = scene.camera = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
eye.data.type, eye.data.ortho_scale = "ORTHO", TALL
# Both halves are alike, so the picture shows the right one.
eye.matrix_world = Matrix.Translation((WIDE / 4, -9, TALL / 2)) @ Matrix.Rotation(1.5707963, 4, "X")
for o in (sun, eye):
    scene.collection.objects.link(o)
scene.render.engine, scene.cycles.samples, scene.cycles.device = "CYCLES", 96, "CPU"
scene.render.resolution_x, scene.render.resolution_y = 768, 1024
scene.view_settings.view_transform = "Standard"
scene.render.filepath = str(HERE / "models/door.png")
bpy.ops.render.render(write_still=True)

# The back is the front turned around.
for o in parts:
    o.data.materials.clear()
    o.data.materials.append(bpy.data.materials.new("Frame" if o in frame else "Leaf"))
    for face in o.data.polygons:
        face.material_index = 0
bpy.ops.object.select_all(action="DESELECT")
for o in parts:
    o.select_set(True)
bpy.ops.wm.obj_export(filepath=str(HERE / "models/door.obj"), export_selected_objects=True, export_uv=False,
                      export_normals=False, export_triangulated_mesh=True)
(HERE / "models/door.mtl").unlink()
