"""The four tracks as closed splines, and the points that the game and the meshes share."""
import math

STEP = .5  # Between two points of the finished line.
ROAD = .3  # Height of a track that lies on the ground.
LOOP = 3.9  # Radius of a vertical loop.
APART = 5.6  # Sideways distance between the two ends of a loop.
RAMP = 15  # How long the line takes to make room for it.

# Control points of a uniform cubic B-spline: x, z and height above ROAD. The
# race starts at the first one. `loop` is the control point under a loop.
TRACKS = [
    {"name": "Toy Room", "points": [
        (-2, 11.5, 0), (-8, 11.5, 0), (-15, 11.5, 0), (-21, 9, 0), (-23, 3, 0), (-19, -2, 0), (-13, -3.5, .1), (-8, -7, .8),
        (-2, -11.5, 1.6), (5, -13, 2), (12, -13, 1.8), (18, -11, 1.3), (19, -5, .6), (15.5, -.5, .1), (18, 4, 0),
        (23, 3, 0), (29, 4.5, 0), (29, 11, 0), (23, 12.5, 0), (17, 12, 0), (10.5, 11.5, 0), (4, 11.5, 0)]},
    {"name": "Garden Bridge", "points": [
        (10, -9, 0), (5, -4.5, 0), (0, 0, 0), (-5, 4.5, 0), (-10, 9, 0), (-16, 11, 0), (-22, 9, 0), (-24.5, 3.5, 0), (-24.5, -3.5, 0),
        (-22, -9, 0), (-16, -11, .1), (-10, -9, .8), (-5, -4.5, 2.4), (0, 0, 3.6), (5, 4.5, 3.6), (10, 9, 2.4),
        (16, 11, .9), (22, 9, .1), (24.5, 3.5, 0), (24.5, -3.5, 0), (22, -9, 0), (16, -11, 0)]},
    {"name": "Starlight Loop", "loop": 20, "points": [
        (6, 12, 0), (0, 12, 0), (-6, 12, 0), (-12, 12, 0), (-18, 12, 0), (-24, 12.2, 0), (-28.5, 9, 0), (-28, 4, 0),
        (-22, 2.2, 0), (-16, 2.8, .2), (-9.5, 2.2, .8), (-6.5, -2.5, 1.3), (-10, -7, 1.2), (-17, -5.8, .8), (-23.5, -5.8, .3), (-28, -9, .1), (-26.5, -14, 0),
        (-21, -15, 0), (-15, -15, 0), (-9, -15, 0), (-3, -15, 0), (3, -15, 0), (9, -15, 0), (13, -15, 0), (16, -15, 0),
        (19, -15, 0), (23, -15, 0), (29, -15, 0), (34, -12.5, 0), (34.5, -7, 0), (30, -4, 0), (25, -1, 0), (24.5, 4.5, 0),
        (23, 10, 0), (18, 12, 0), (12, 12, 0)]},
    {"name": "Breakfast Bends", "points": [
        (0, 14.5, 0), (-7, 14.5, 0), (-14, 14.5, 0), (-21, 14.5, 0), (-27, 13, 0), (-27, 6, 0), (-21, 4.5, .1), (-14, 5, .5), (-8, 5.5, 1),
        (-1.5, 4.5, 1.4), (-1.5, -3, 1.6), (-8, -4.5, 1.8), (-14, -4, 1.8), (-21, -4.5, 1.7), (-27, -6, 1.5), (-27, -13.5, 1.2),
        (-21, -15, .9), (-14, -15, .5), (-7, -14.5, .2), (-1, -11.5, 0), (3, -6, 0), (4.5, 0, 0), (7.5, 5, 0), (13, 5, 0), (15.5, 0, 0),
        (15.5, -6, 0), (17, -12.5, 0), (22.5, -14.5, 0), (27, -11, 0), (27, -4, 0), (27, 3, 0), (26, 10, 0), (21, 14.5, 0),
        (14, 14.5, 0), (7, 14.5, 0)]},
]


def spline(points, t):
    i, u = int(t), t % 1
    w = ((1 - u) ** 3 / 6, (3 * u ** 3 - 6 * u * u + 4) / 6, (-3 * u ** 3 + 3 * u * u + 3 * u + 1) / 6, u ** 3 / 6)
    return [sum(a * points[(i + k - 1) % len(points)][axis] for k, a in enumerate(w)) for axis in range(3)]


def smooth(t):
    t = max(0, min(1, t))
    return t * t * (3 - 2 * t)


def line(track):
    """Evenly spaced points: x, y, z, yaw, pitch and sideways curvature. Yaw 0
    faces negative Z and grows to the right. Pitch grows upward, to 360 in a loop."""
    points, loop = track["points"], track.get("loop")
    fine = []  # x, y, z, forced yaw, forced pitch
    for k in range(len(points) * 60):
        x, z, y = spline(points, k / 60)
        fine.append([x, y + ROAD, z, None, None])
    if loop is not None:
        at = loop * 60
        x, y, z = fine[at][:3]
        ahead = [b - a for a, b in zip(fine[at - 1], fine[at + 1][:3])]
        size = math.hypot(ahead[0], ahead[2])
        fx, fz = ahead[0] / size, ahead[2] / size
        side, yaw = (-fz, fx), math.degrees(math.atan2(fx, -fz))
        for index, p in enumerate(fine):
            along = (p[0] - x) * fx + (p[2] - z) * fz
            if abs((p[0] - x) * side[0] + (p[2] - z) * side[1]) > 1:
                continue
            # Before the loop the line gives way to one side, and after it to the other.
            move = (-1 if index < at else 1) * APART / 2 * (1 - smooth((abs(along) - 2) / RAMP))
            p[0] += side[0] * move
            p[2] += side[1] * move
        turns = []
        for k in range(361):
            a = math.radians(k)
            move = -APART / 2 + APART * smooth(k / 360)
            ahead = LOOP * math.sin(a)
            turns.append([x + fx * ahead + side[0] * move, y + LOOP * (1 - math.cos(a)),
                          z + fz * ahead + side[1] * move, yaw, k])
        fine[at:at + 1] = turns
    # Even steps along the line.
    fine.append(fine[0][:])
    length, marks = 0, [0]
    for a, b in zip(fine, fine[1:]):
        length += math.dist(a[:3], b[:3])
        marks.append(length)
    count = round(length / STEP)
    out, j = [], 0
    for i in range(count):
        s = i * length / count
        while marks[j + 1] < s:
            j += 1
        u = (s - marks[j]) / (marks[j + 1] - marks[j])
        a, b = fine[j], fine[j + 1]
        p = [a[k] + (b[k] - a[k]) * u for k in range(3)]
        forced = a[3] is not None and b[3] is not None
        out.append(p + ([a[3], a[4] + (b[4] - a[4]) * u] if forced else [None, None]))
    for i, p in enumerate(out):
        if p[3] is None:
            a, b = out[i - 1], out[(i + 1) % count]
            flat = math.hypot(b[0] - a[0], b[2] - a[2])
            p[3] = math.degrees(math.atan2(b[0] - a[0], -(b[2] - a[2])))
            p[4] = math.degrees(math.atan2(b[1] - a[1], flat))
    # Unwind the yaw, so that neighbours can be mixed.
    for a, b in zip(out, out[1:]):
        b[3] += round((a[3] - b[3]) / 360) * 360
    step = length / count
    turn = round((out[-1][3] - out[0][3]) / 360) * 360
    bend = []
    for i in range(count):
        a, b = out[i - 1][3], out[(i + 1) % count][3]
        a -= turn if i == 0 else 0
        b += turn if i == count - 1 else 0
        # The way into and out of a loop changes the pitch only.
        level = 5 < out[i][4] % 360 < 355 and loop is not None and out[i][1] > 1.6 + ROAD
        bend.append(0 if level else math.radians(b - a) / (2 * step))
    for i, p in enumerate(out):
        p.append(sum(bend[(i + k) % count] for k in range(-3, 4)) / 7)
    return length, turn, out


def right(yaw):
    a = math.radians(yaw)
    return math.cos(a), math.sin(a)


if __name__ == "__main__":
    for track in TRACKS:
        length, turn, points = line(track)
        tight = max(abs(p[5]) for p in points)
        near = min((math.dist(p[:3], q[:3]), i, j) for i, p in enumerate(points) for j, q in enumerate(points)
                   if 24 < (j - i) % len(points) < len(points) - 24)
        print(f"{track['name']}: {length:.0f} long, {len(points)} points, tightest radius {1 / tight:.1f}, "
              f"steepest {max(min(p[4] % 360, 360 - p[4] % 360) for p in points):.0f}, turn {turn}, "
              f"closest {near[0]:.1f} at {near[1]} and {near[2]}, "
              f"x {min(p[0] for p in points):.0f}..{max(p[0] for p in points):.0f} "
              f"z {min(p[2] for p in points):.0f}..{max(p[2] for p in points):.0f}")
