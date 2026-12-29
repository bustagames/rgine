//! The map: where people can walk, how its corners connect, and what stands in
//! the way. Everything here is constant.

/// Centers of the three streets and the three avenues.
pub const LINES: [f32; 3] = [-44., 0., 44.];
/// From the center of a road to its curb.
pub const CURB: f32 = 6.;
/// From the center of a road to the walls of the buildings.
pub const WALL: f32 = 10.5;
/// From the center of a road to the middle of its sidewalk and crosswalks.
pub const WALK: f32 = 8.;
/// Room for the center of a person beside the middle of a crosswalk.
const CROSSWALK: f32 = 1.6;
/// Center of the plaza, the one block without a building.
const PLAZA: [f32; 2] = [22., 22.];

pub const CORNERS: usize = 36;
/// One signal post for each of the four sides of nine junctions.
pub const SIGNALS: usize = 36;
/// The corners, and 8 places around the fountain.
pub const NODES: usize = CORNERS + 8;

/// Trees, lamps, benches and the bus stop, as circles. Those of the trees and
/// lamps reach the curb, so that nobody squeezes in between.
const FURNITURE: [([f32; 2], f32); 31] = [
    ([-6.45, -14.], 0.35),
    ([6.45, -14.], 0.35),
    ([-6.45, 14.], 0.35),
    ([6.45, 24.], 0.35),
    ([16., -6.45], 0.35),
    ([-28., 6.45], 0.35),
    ([-6.45, -24.], 0.35),
    ([-6.45, -32.], 0.35),
    ([6.45, -24.], 0.35),
    ([6.45, -32.], 0.35),
    ([-6.45, 24.], 0.35),
    ([6.45, 14.], 0.35),
    ([-16., -6.45], 0.35),
    ([-28., -6.45], 0.35),
    ([28., -6.45], 0.35),
    ([-16., 6.45], 0.35),
    ([16., 6.45], 0.35),
    ([28., 6.45], 0.35),
    ([13.5, 26.95], 0.45),
    ([14.5, 26.95], 0.45),
    ([29.5, 26.95], 0.45),
    ([30.5, 26.95], 0.45),
    ([13.5, 17.05], 0.45),
    ([14.5, 17.05], 0.45),
    ([29.5, 17.05], 0.45),
    ([30.5, 17.05], 0.45),
    ([10.1, -20.6], 0.45),
    ([10.1, -19.8], 0.45),
    ([10.1, -19.], 0.45),
    ([10.1, -18.2], 0.45),
    ([10.1, -17.4], 0.45),
];

/// Everything that people walk around: the furniture and the 36 signal posts.
pub const OBSTACLES: [([f32; 2], f32); FURNITURE.len() + SIGNALS] = {
    let mut all = [([0.; 2], 0.25); FURNITURE.len() + SIGNALS];
    let mut index = 0;
    while index < FURNITURE.len() {
        all[index] = FURNITURE[index];
        index += 1;
    }
    let mut number = 0;
    while number < SIGNALS {
        all[FURNITURE.len() + number].0 = signal(number).0;
        number += 1;
    }
    all
};

/// Place and yaw of the signal post that faces one of the four sides of a
/// junction. Drivers see it on their right, at the line where they wait.
pub const fn signal(number: usize) -> ([f32; 2], f32) {
    let x = LINES[number / 12];
    let z = LINES[number / 4 % 3];
    const SIDE: f32 = 6.4;
    const LINE: f32 = crate::cars::LINE;
    match number % 4 {
        0 => ([x + SIDE, z + LINE], 0.),
        1 => ([x - SIDE, z - LINE], 180.),
        2 => ([x + LINE, z - SIDE], -90.),
        _ => ([x - LINE, z + SIDE], 90.),
    }
}

/// The two ends of a walk between neighboring nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: u8,
    pub to: u8,
}

fn corner(street: usize, avenue: usize, east: bool, south: bool) -> u8 {
    ((street * 3 + avenue) * 4 + usize::from(east) * 2 + usize::from(south)) as u8
}

/// Street, avenue, east and south of a corner.
fn parts(node: u8) -> (usize, usize, bool, bool) {
    let junction = node as usize / 4;
    (junction / 3, junction % 3, node & 2 != 0, node & 1 != 0)
}

pub fn place(node: u8) -> [f32; 2] {
    let index = node as usize;
    if index < CORNERS {
        let (street, avenue, east, south) = parts(node);
        let side = |positive| if positive { WALK } else { -WALK };
        return [LINES[street] + side(east), LINES[avenue] + side(south)];
    }
    const DIAGONAL: f32 = 4.4;
    let [x, z] = [
        [6.2, 0.],
        [DIAGONAL, DIAGONAL],
        [0., 6.2],
        [-DIAGONAL, DIAGONAL],
        [-6.2, 0.],
        [-DIAGONAL, -DIAGONAL],
        [0., -6.2],
        [DIAGONAL, -DIAGONAL],
    ][index - CORNERS];
    [PLAZA[0] + x, PLAZA[1] + z]
}

/// The four corners at the ends of the map have crosswalks but no sidewalk, so
/// nobody goes there.
pub fn cut_off(node: u8) -> bool {
    if node as usize >= CORNERS {
        return false;
    }
    let (street, avenue, east, south) = parts(node);
    street == if east { 2 } else { 0 } && avenue == if south { 2 } else { 0 }
}

/// Nodes that a person can walk to from here. Crosswalks come last.
pub fn neighbors(node: u8) -> impl Iterator<Item = u8> {
    let mut found = [None; 4];
    if (node as usize) < CORNERS {
        let (street, avenue, east, south) = parts(node);
        let step = |line: usize, up: bool| {
            let next = line as i32 + if up { 1 } else { -1 };
            (0..3).contains(&next).then_some(next as usize)
        };
        found[0] = step(street, east).map(|next| corner(next, avenue, !east, south));
        found[1] = step(avenue, south).map(|next| corner(street, next, east, !south));
        found[2] = Some(corner(street, avenue, !east, south)).filter(|next| !cut_off(*next));
        found[3] = Some(corner(street, avenue, east, !south)).filter(|next| !cut_off(*next));
    } else {
        // Everybody walks around the fountain the same way.
        let place = node as usize - CORNERS;
        found[0] = Some((CORNERS + (place + 7) % 8) as u8);
    }
    found.into_iter().flatten()
}

impl Edge {
    /// The junction whose crosswalk this is, if it is one.
    pub fn crosswalk(self) -> Option<usize> {
        let (from, to) = (self.from as usize, self.to as usize);
        (from < CORNERS && to < CORNERS && from / 4 == to / 4).then_some(from / 4)
    }

    /// 0 for a walk along Z and 1 along X.
    pub fn axis(self) -> usize {
        usize::from(self.over_street())
    }

    /// Whether this crosswalk leads over a street, so that people walk along X.
    fn over_street(self) -> bool {
        (self.from ^ self.to) & 2 != 0
    }

    /// Whether the right half of this crosswalk is the one near the junction.
    pub fn keeps_inside(self) -> bool {
        let (_, _, east, south) = parts(self.from);
        (east == south) == self.over_street()
    }

    /// Start, unit direction and length.
    pub fn line(self) -> ([f32; 2], [f32; 2], f32) {
        let (from, to) = (place(self.from), place(self.to));
        let (x, z) = (to[0] - from[0], to[1] - from[1]);
        let length = (x * x + z * z).sqrt();
        (from, [x / length, z / length], length)
    }
}

/// Distance to the nearest road center on one axis.
fn off(value: f32) -> f32 {
    LINES
        .iter()
        .map(|line| (value - line).abs())
        .fold(f32::MAX, f32::min)
}

/// The corner that this place belongs to, if any.
pub fn corner_at(at: [f32; 2]) -> Option<u8> {
    let find = |value: f32| {
        let line = LINES.iter().position(|line| (value - line).abs() <= WALL)?;
        let side = value - LINES[line];
        (side.abs() >= CURB).then_some((line, side > 0.))
    };
    let ((street, east), (avenue, south)) = (find(at[0])?, find(at[1])?);
    Some(corner(street, avenue, east, south))
}

pub fn on_road(at: [f32; 2], radius: f32) -> bool {
    off(at[0]) < CURB + radius || off(at[1]) < CURB + radius
}

fn in_plaza(at: [f32; 2]) -> bool {
    (10.0..=34.0).contains(&at[0]) && (10.0..=34.0).contains(&at[1])
}

/// Whether a person of this radius can stand here. Only someone on a crosswalk
/// may stand on the road, and only between its edges.
pub fn open(at: [f32; 2], radius: f32, crossing: Option<Edge>) -> bool {
    let [x, z] = at;
    let limit = LINES[2] + WALL - radius;
    if x.abs() > limit || z.abs() > limit {
        return false;
    }
    if on_road(at, radius) {
        let Some(edge) = crossing else { return false };
        let from = place(edge.from);
        let junction = edge.from as usize / 4;
        let (side, along) = if edge.over_street() {
            (z - from[1], x - LINES[junction / 3])
        } else {
            (x - from[0], z - LINES[junction % 3])
        };
        return side.abs() <= CROSSWALK && along.abs() <= WALL - radius;
    }
    if off(x) <= WALL - radius || off(z) <= WALL - radius {
        return true;
    }
    if !(8.0..36.0).contains(&x) || !(8.0..36.0).contains(&z) {
        return false;
    }
    let (x, z) = (x - PLAZA[0], z - PLAZA[1]);
    let fountain = 4. + radius;
    // Four planters of 5 by 5 around the fountain.
    x * x + z * z > fountain * fountain
        && ((x.abs() - 8.).abs() > 2.5 + radius || (z.abs() - 8.).abs() > 2.5 + radius)
}

/// Height of the ground. The curb is a short ramp for the feet.
pub fn ground(at: [f32; 2]) -> f32 {
    if in_plaza(at) {
        return 0.24;
    }
    let edge = off(at[0]).min(off(at[1])) - CURB;
    0.12 * (edge / 0.3 + 0.5).clamp(0., 1.)
}
