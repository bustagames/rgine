"""Resolve imported rectangles in a top-left, Y-down HUD coordinate system."""

from math import ceil


def place(parent, child):
    """Resolve anchors, pivot, signed offsets and stretching in design pixels."""
    x, y, w, h = parent
    left, bottom = child["min"]
    right, top = child["max"]
    px, py = child["pivot"]
    dx, dy = child["offset"]
    dw, dh = child["size"]
    sx, sy = child["scale"]
    width = max(0, w * (right - left) + dw) * abs(sx)
    height = max(0, h * (top - bottom) + dh) * abs(sy)
    return (
        x + w * left + dx + (w * (right - left) - width) * px,
        y + h * (1 - top) - dy + (h * (top - bottom) - height) * (1 - py),
        width,
        height,
    )


def preferred(child, axis, images):
    key = ("Width", "Height")[axis]
    item = child.get("layoutItem", {})
    fixed = item.get("Preferred" + key, -1)
    if fixed >= 0:
        return fixed
    size = child["size"][axis]
    if child.get("label"):
        label = child["label"]
        size = label["size"] * (0.52 * len(label["text"]) if axis == 0 else 1.2)
    elif child.get("layout") and child.get("fit", [0, 0])[axis]:
        layout = child["layout"]
        sizes = [preferred(c, axis, images) for c in child["children"] if c["active"]]
        if sizes and "CellSize" not in layout:
            size = (
                sum(sizes) + (len(sizes) - 1) * layout["Spacing"]
                if axis == layout["axis"]
                else max(sizes)
            )
    if size <= 0:
        sprite = images.get(child.get("image", {}).get("guid"))
        if sprite:
            size = sprite["size"][axis]
    return max(0, size, item.get("Min" + key, -1))


def arrange(n, box, images):
    """Use authored order, including child order overrides on nested instances."""
    children = [c for c in n["children"] if c["active"]]
    layout = n.get("layout")
    if not layout:
        return [(c, place(box, c)) for c in children]
    unmanaged = [c for c in children if c.get("layoutItem", {}).get("IgnoreLayout")]
    result = [(c, place(box, c)) for c in unmanaged]
    children = [c for c in children if not c.get("layoutItem", {}).get("IgnoreLayout")]
    if not children:
        return result
    if layout.get("ReverseArrangement"):
        children.reverse()
    x, y, w, h = box
    p = layout["Padding"]
    x += p["m_Left"]
    y += p["m_Top"]
    w -= p["m_Left"] + p["m_Right"]
    h -= p["m_Top"] + p["m_Bottom"]
    count = len(children)
    spacing = layout["Spacing"]
    if "CellSize" in layout:
        cw, ch = (layout["CellSize"][k] for k in "xy")
        dx, dy = cw + spacing["x"], ch + spacing["y"]
        cols = {1: layout["ConstraintCount"], 2: ceil(count / max(1, layout["ConstraintCount"]))}.get(
            layout["Constraint"], int((w + spacing["x"]) / max(1, dx))
        )
        cols = max(1, cols)
        return result + [
            (c, (x + (i % cols) * dx, y + (i // cols) * dy, cw, ch)) for i, c in enumerate(children)
        ]
    sizes = []
    for i, dim in enumerate(("Width", "Height")):
        sizes.append(
            [
                preferred(c, i, images) if layout.get("ChildControl" + dim) else max(0, c["size"][i])
                for c in children
            ]
        )
    axis = layout["axis"]
    across = 1 - axis
    align = layout["ChildAlignment"]
    fraction = [(align % 3) / 2, (align // 3) / 2]
    room = [w, h]
    free = room[axis] - sum(sizes[axis]) - spacing * (count - 1)
    cursor = [x, y]
    expand = [
        layout.get("ChildForceExpand" + d) and layout.get("ChildControl" + d) for d in ("Width", "Height")
    ]
    if not expand[axis]:
        cursor[axis] += max(free, 0) * fraction[axis]
    for i, c in enumerate(children):
        at = cursor.copy()
        size = [sizes[0][i], sizes[1][i]]
        if expand[axis]:
            size[axis] += max(free, 0) / count
        if expand[across]:
            size[across] = max(0, room[across])
        at[across] += (room[across] - size[across]) * fraction[across]
        result.append((c, (*at, *size)))
        cursor[axis] += size[axis] + spacing
    return result


def flatten(root, size, images, overrides):
    """Generate display order while retaining child controls and live fill targets."""

    def visit(n, box, clip, options, fills):
        if options.get("hide"):
            return
        identifier = n.get("instance", n["id"])
        fill = fills.get(identifier)
        if "instance" in n:
            fills = {}
        if "slider" in n:
            s = n["slider"]
            value = options.get("fill", (s["value"] - s["min"]) / max(1e-8, s["max"] - s["min"]))
            direction = ("left", "right", "bottom", "top")[s["direction"]]
            fills = {**fills, s["target"]: (direction, value)}
        yield n, box, clip, options, fill
        if n.get("clip"):
            clip = intersect(clip, box)
        for child, child_box in arrange(n, box, images):
            key = child.get("instance", child["id"])
            if key in fills:
                child_box = place(box, dict(child, min=[0, 0], max=[1, 1]))
            local = overrides.get(key, overrides.get(child["name"], {}))
            if n.get("control", {}).get("type") == "toggle" and not options.get(
                "checked", n["control"]["checked"]
            ):
                continue
            yield from visit(child, child_box, clip, local, fills)

    yield from visit(root, (0, 0, *size), None, overrides.get("root", {}), {})


def intersect(a, b):
    if a is None:
        return b
    x, y = max(a[0], b[0]), max(a[1], b[1])
    return (x, y, max(0, min(a[0] + a[2], b[0] + b[2]) - x), max(0, min(a[1] + a[3], b[1] + b[3]) - y))
