"""Read low poly FBX models with Blender 5.3, or with its `bpy` module, and pose them."""
import bpy
import numpy as np

# Blender's Z is up and its models look along -Y. The game looks along -Z.
TURN = np.array([[-1, 0, 0], [0, 0, 1], [0, 1, 0]])


def texture(path):
    """The colours of a picture file, or of one inside the open model."""
    image = bpy.data.images.get(str(path)) or bpy.data.images.load(str(path))
    values = np.array(image.pixels[:], dtype=np.float64).reshape(image.size[1], image.size[0], -1)[:, :, :3]
    return np.where(values > .04045, ((values + .055) / 1.055) ** 2.4, values / 12.92)


def load(model, picture, triangles, only=()):
    """Open a model, or only some objects of it, with fewer triangles and return its texture."""
    if model.suffix == ".blend":
        bpy.ops.wm.open_mainfile(filepath=str(model), use_scripts=False)
    else:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        {".fbx": bpy.ops.import_scene.fbx, ".glb": bpy.ops.import_scene.gltf, ".obj": bpy.ops.wm.obj_import}[model.suffix](filepath=str(model))
    for o in list(bpy.data.objects):
        if o.type == "MESH" and only and o.name not in only:
            bpy.data.objects.remove(o)
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    total = sum(len(p.vertices) - 2 for o in meshes for p in o.data.polygons)
    for o in meshes:
        slim = o.modifiers.new("slim", "DECIMATE")
        slim.ratio = min(1, triangles / total)
        o.modifiers.move(len(o.modifiers) - 1, 0)  # before the bones move it
    return texture(picture) if picture else None


def pose(name, frame):
    rig = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    action = next(a for a in bpy.data.actions if a.name.split("|")[-1] == name)
    rig.animation_data_create()
    rig.animation_data.action = action
    rig.animation_data.action_slot = action.slots[0]
    bpy.context.scene.frame_set(round(frame))


def materials():
    """The colour of every material, for a model without a texture."""
    paints = {}
    for m in bpy.data.materials:
        node = next((n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None) if m.node_tree else None
        paints[m.name] = tuple(node.inputs["Base Color"].default_value if node else m.diffuse_color)[:3]
    return paints


def shape(picture, paints=None):
    """The triangles as they stand now, and one colour for each, from the texture
    or from the `paints` of the materials."""
    points, colors = [], []
    graph = bpy.context.evaluated_depsgraph_get()
    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        body = o.evaluated_get(graph)
        mesh = body.to_mesh()
        mesh.calc_loop_triangles()
        place = np.array(body.matrix_world)
        spots = np.array([v.co for v in mesh.vertices]) @ place[:3, :3].T + place[:3, 3]
        if paints:
            points += [spots[list(face.vertices)] @ TURN.T for face in mesh.loop_triangles]
            names = [m.name if m.name in paints else m.name.split(".")[0] for m in o.data.materials]
            colors += [paints[names[face.material_index]] for face in mesh.loop_triangles]
            body.to_mesh_clear()
            continue
        uv = np.array([p.uv for p in mesh.uv_layers.active.data])
        high, wide = picture.shape[:2]
        for face in mesh.loop_triangles:
            points.append(spots[list(face.vertices)] @ TURN.T)
            corners = uv[list(face.loops)]
            taken = [np.dot(k, corners) for k in ((.34, .33, .33), (.6, .2, .2), (.2, .6, .2), (.2, .2, .6))]
            colors.append(np.mean([picture[int(v % 1 * (high - 1)), int(u % 1 * (wide - 1))] for u, v in taken], 0))
        body.to_mesh_clear()
    return np.array(points), np.array(colors)


def textured():
    """The triangles as they stand now, their texture coordinates with V down, and the object of each."""
    points, spots, names = [], [], []
    graph = bpy.context.evaluated_depsgraph_get()
    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        body = o.evaluated_get(graph)
        mesh = body.to_mesh()
        mesh.calc_loop_triangles()
        place = np.array(body.matrix_world)
        corners = np.array([v.co for v in mesh.vertices]) @ place[:3, :3].T + place[:3, 3]
        uv = np.array([p.uv for p in mesh.uv_layers.active.data])
        for face in mesh.loop_triangles:
            points.append(corners[list(face.vertices)] @ TURN.T)
            spots.append(uv[list(face.loops)] * [1, -1] + [0, 1])
            names.append(o.name)
        body.to_mesh_clear()
    return np.array(points), np.array(spots), np.array(names)
