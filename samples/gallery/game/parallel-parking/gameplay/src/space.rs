//! Vectors, rotations and convex solids.
use rgine_module_api::math;

pub type Vector = [f64; 3];
/// A unit quaternion as x, y, z and w.
pub type Turn = [f64; 4];

pub fn add(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: Vector, by: f64) -> Vector {
    a.map(|part| part * by)
}
pub fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn length(a: Vector) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: Vector) -> Vector {
    scale(a, 1. / length(a).max(1e-12))
}

/// A rotation around a unit vector, in radians.
pub fn around(axis: Vector, angle: f64) -> Turn {
    let [x, y, z] = scale(axis, math::sin(angle / 2.));
    [x, y, z, math::cos(angle / 2.)]
}
/// First `b`, then `a`.
pub fn join(a: Turn, b: Turn) -> Turn {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    let turn = [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ];
    let size = turn.iter().map(|part| part * part).sum::<f64>().sqrt();
    turn.map(|part| part / size)
}
pub fn turn(by: Turn, v: Vector) -> Vector {
    let axis = [by[0], by[1], by[2]];
    let twice = scale(cross(axis, v), 2.);
    add(add(v, scale(twice, by[3])), cross(axis, twice))
}
/// The opposite of [`turn`].
pub fn turn_back([x, y, z, w]: Turn, v: Vector) -> Vector {
    turn([-x, -y, -z, w], v)
}

/// A convex solid. Its faces list their corners counter-clockwise from outside.
#[derive(Clone, Default)]
pub struct Solid {
    corners: Vec<Vector>,
    faces: Vec<(Vector, Vec<usize>)>,
    /// One direction for each group of parallel edges.
    edges: Vec<Vector>,
}

/// Points where two solids touch.
pub struct Touch {
    /// From the second solid to the first.
    pub normal: Vector,
    /// Each point with its depth inside the other solid.
    pub points: Vec<(Vector, f64)>,
}

impl Solid {
    /// A solid between two outlines with the same number of corners.
    pub fn between(low: &[Vector], high: &[Vector]) -> Self {
        let count = low.len();
        let corners: Vec<_> = low.iter().chain(high).copied().collect();
        let middle = scale(
            corners.iter().copied().fold([0.; 3], add),
            1. / corners.len() as f64,
        );
        let mut outlines = vec![(0..count).collect(), (count..2 * count).collect()];
        outlines.extend((0..count).map(|i| {
            let next = (i + 1) % count;
            vec![i, next, count + next, count + i]
        }));
        let mut solid = Self::default();
        for mut outline in outlines {
            let at = |i: usize| corners[outline[i]];
            let mut normal = unit(cross(sub(at(1), at(0)), sub(at(2), at(1))));
            if dot(normal, sub(at(0), middle)) < 0. {
                normal = scale(normal, -1.);
                outline.reverse();
            }
            for i in 0..outline.len() {
                let edge = sub(
                    corners[outline[i]],
                    corners[outline[(i + 1) % outline.len()]],
                );
                let edge = unit(edge);
                if solid.edges.iter().all(|e| dot(*e, edge).abs() < 0.9999) {
                    solid.edges.push(edge);
                }
            }
            solid.faces.push((normal, outline));
        }
        solid.corners = corners;
        solid
    }

    pub fn block(size: Vector) -> Self {
        let [x, y, z] = scale(size, 0.5);
        let ring = |y| [[-x, y, -z], [x, y, -z], [x, y, z], [-x, y, z]];
        Self::between(&ring(-y), &ring(y))
    }

    pub fn placed(&self, at: Vector, by: Turn) -> Self {
        Self {
            corners: self.corners.iter().map(|c| add(at, turn(by, *c))).collect(),
            faces: self
                .faces
                .iter()
                .map(|(normal, outline)| (turn(by, *normal), outline.clone()))
                .collect(),
            edges: self.edges.iter().map(|edge| turn(by, *edge)).collect(),
        }
    }

    pub fn corners(&self) -> &[Vector] {
        &self.corners
    }

    /// The nearest and farthest extent along a direction.
    fn reach(&self, way: Vector) -> [f64; 2] {
        self.corners.iter().fold([f64::MAX, f64::MIN], |[a, b], c| {
            let along = dot(*c, way);
            [a.min(along), b.max(along)]
        })
    }

    /// How far a line gets before it enters the solid, and the face it meets.
    pub fn hit(&self, from: Vector, way: Vector, most: f64) -> Option<(f64, Vector)> {
        let (mut enter, mut leave, mut met) = (f64::MIN, most, [0.; 3]);
        for (normal, outline) in &self.faces {
            let above = dot(*normal, sub(from, self.corners[outline[0]]));
            let speed = dot(*normal, way);
            if speed.abs() < 1e-12 {
                if above > 0. {
                    return None;
                }
            } else if speed < 0. {
                let at = above / -speed;
                if at > enter {
                    (enter, met) = (at, *normal);
                }
            } else {
                leave = leave.min(above / -speed);
            }
        }
        (enter >= 0. && enter <= leave).then_some((enter, met))
    }

    /// Separating axis test, then the corners of one face inside the other solid.
    pub fn touch(&self, other: &Self) -> Option<Touch> {
        // Depth and direction of the way out that is shortest.
        let try_axis = |best: &mut (f64, Vector), way: Vector| {
            let ([a, b], [c, d]) = (self.reach(way), other.reach(way));
            let (up, down) = (d - a, b - c);
            if up <= 0. || down <= 0. {
                return false;
            }
            let found = if up < down {
                (up, way)
            } else {
                (down, scale(way, -1.))
            };
            if found.0 < best.0 {
                *best = found;
            }
            true
        };
        let mut face = (f64::MAX, [0.; 3]);
        for (normal, _) in self.faces.iter().chain(&other.faces) {
            if !try_axis(&mut face, *normal) {
                return None;
            }
        }
        let mut edge = (f64::MAX, [0.; 3]);
        for a in &self.edges {
            for b in &other.edges {
                let way = cross(*a, *b);
                if dot(way, way) > 1e-4 && !try_axis(&mut edge, unit(way)) {
                    return None;
                }
            }
        }
        // Faces give steadier contacts, so an edge has to be clearly better.
        let (depth, normal) = if edge.0 < face.0 * 0.9 - 0.005 {
            edge
        } else {
            face
        };
        let mut points = self.clipped(other, normal);
        if points.is_empty() {
            // Two edges cross: take the middle of the deepest corners.
            let deepest = |solid: &Self, way: Vector| {
                let [_, most] = solid.reach(way);
                let close = |c: &&Vector| dot(**c, way) > most - 0.02;
                let all: Vec<_> = solid.corners.iter().filter(close).copied().collect();
                scale(
                    all.iter().copied().fold([0.; 3], add),
                    1. / all.len() as f64,
                )
            };
            let one = deepest(self, scale(normal, -1.));
            points.push((scale(add(one, deepest(other, normal)), 0.5), depth));
        }
        Some(Touch { normal, points })
    }

    fn clipped(&self, other: &Self, normal: Vector) -> Vec<(Vector, f64)> {
        let facing = |solid: &'_ Self, way: Vector| {
            let along = |at: usize| dot(solid.faces[at].0, way);
            (0..solid.faces.len())
                .max_by(|a, b| along(*a).total_cmp(&along(*b)))
                .map(|at| (at, along(at)))
                .unwrap_or_default()
        };
        let (mine, theirs) = (facing(self, scale(normal, -1.)), facing(other, normal));
        // The face that is more square to the normal cuts the other one.
        let (cutter, cut, cutting, open) = if mine.1 > theirs.1 {
            (self, other, mine.0, theirs.0)
        } else {
            (other, self, theirs.0, mine.0)
        };
        let (flat, outline) = &cutter.faces[cutting];
        let mut shape: Vec<_> = cut.faces[open].1.iter().map(|c| cut.corners[*c]).collect();
        for i in 0..outline.len() {
            let from = cutter.corners[outline[i]];
            let to = cutter.corners[outline[(i + 1) % outline.len()]];
            let wall = cross(sub(to, from), *flat);
            let beyond = |p: Vector| dot(wall, sub(p, from));
            let mut kept = Vec::with_capacity(shape.len() + 1);
            for j in 0..shape.len() {
                let (a, b) = (shape[j], shape[(j + 1) % shape.len()]);
                let (out_a, out_b) = (beyond(a), beyond(b));
                if out_a <= 0. {
                    kept.push(a);
                }
                if out_a * out_b < 0. {
                    kept.push(add(a, scale(sub(b, a), out_a / (out_a - out_b))));
                }
            }
            shape = kept;
        }
        let base = cutter.corners[outline[0]];
        shape
            .into_iter()
            .map(|p| (p, dot(*flat, sub(base, p))))
            .filter(|(_, depth)| *depth > 0.)
            .collect()
    }
}
