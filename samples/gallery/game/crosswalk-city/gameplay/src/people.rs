//! Pedestrians. Each one picks a way at every corner, waits for the light, and
//! walks around the others. The state of a person is only what they need for that.
use crate::{
    avoidance::{self, Body, Compass, SIGHT, Wish},
    city::{self, CORNERS, Edge, NODES, OBSTACLES},
    signals::{JUNCTIONS, Signal},
    store::{Reader, Writer, pick, share, snap},
};
use rgine_module_api::math;

const TICK: f32 = 1. / 60.;
/// A person looks around ten times per second. The others keep their course.
const LOOK: usize = 6;
/// Half the width of each of the eight figures, arms included.
const RADII: [f32; 8] = [0.325, 0.305, 0.345, 0.295, 0.335, 0.285, 0.355, 0.315];
/// Ground covered in one cycle of the walk.
const STRIDE: f32 = 1.4;
/// People who wait at one crosswalk before others prefer another way.
const QUEUE: u16 = 5;
/// People on one corner, or on their way over a crosswalk to it, before others
/// turn around or wait on their side.
const FULL: u16 = 16;

/// A person who waits longer than this, and then up to half as long again, picks
/// another way. One round of the lights takes about 35 seconds.
const PATIENCE: f32 = 50.;

/// One of this many people strolls around the fountain and stays there.
const STROLLER: usize = 40;

/// What people see of the corners around them.
struct Crowding {
    /// People who wait at each corner to walk along Z and along X.
    waiting: [[u16; 2]; NODES],
    /// People on each corner, and those who cross toward it.
    here: [u16; NODES],
    /// People who cannot get ahead on the way between two nodes.
    held: Vec<u16>,
}

impl Crowding {
    fn new(people: &[Person]) -> Self {
        let mut seen = Self {
            waiting: [[0; 2]; NODES],
            here: [0; NODES],
            held: vec![0; NODES * NODES],
        };
        for person in people {
            if person.mode == Mode::Wait {
                seen.waiting[person.from as usize][person.edge().axis()] += 1;
            }
            if person.mode == Mode::Walk && person.stuck > 5 {
                seen.held[Self::way(person.edge())] += 1;
            }
            if person.mode == Mode::Cross {
                seen.here[person.to as usize] += 1;
            } else if let Some(corner) = city::corner_at(person.at) {
                seen.here[corner as usize] += 1;
            }
        }
        seen
    }

    /// The same number for both directions.
    fn way(edge: Edge) -> usize {
        let (low, high) = (edge.from.min(edge.to), edge.from.max(edge.to));
        low as usize * NODES + high as usize
    }

    fn jammed(&self, edge: Edge) -> bool {
        self.held[Self::way(edge)] >= 4
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Walk,
    /// Stand at the curb until the light changes.
    Wait,
    /// On a crosswalk, or one step before it.
    Cross,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Person {
    pub at: [f32; 2],
    /// Chosen velocity.
    wish: [f32; 2],
    pub speed: f32,
    /// Where the body faces, in degrees.
    pub yaw: f32,
    pub cycle: f32,
    pub from: u8,
    pub to: u8,
    pub mode: Mode,
    /// Looks in a row without getting ahead. Those who wait count about seconds.
    pub stuck: u8,
    /// Corners passed, which also numbers the choices.
    pub trips: u8,
}

pub fn radius(index: usize) -> f32 {
    RADII[index % RADII.len()]
}

fn length(vector: [f32; 2]) -> f32 {
    (vector[0] * vector[0] + vector[1] * vector[1]).sqrt()
}

impl Person {
    pub fn load(from: &mut Reader) -> Self {
        let at = [from.place(), from.place()];
        let wish = [from.byte(), from.byte()].map(|v| f32::from(v as i8) / 64.);
        let [speed, yaw, cycle, start, end] = std::array::from_fn(|_| from.byte());
        Self {
            at,
            wish,
            speed: f32::from(speed) / 128.,
            yaw: f32::from(yaw) * 360. / 256.,
            cycle: f32::from(cycle) / 256.,
            from: (start & 63).min(NODES as u8 - 1),
            to: end.min(NODES as u8 - 1),
            mode: match start >> 6 {
                0 => Mode::Walk,
                1 => Mode::Wait,
                _ => Mode::Cross,
            },
            stuck: from.byte(),
            trips: from.byte(),
        }
    }

    /// The mode travels in the two high bits of the first node.
    pub fn save(&self, to: &mut Writer) {
        to.place(self.at[0]);
        to.place(self.at[1]);
        for value in self.wish {
            to.byte((value * 64.).round() as i8 as u8);
        }
        to.byte((self.speed * 128.).round() as u8);
        to.byte((self.yaw.rem_euclid(360.) * 256. / 360.).round() as u32 as u8);
        to.byte((self.cycle * 256.).round() as u32 as u8);
        to.byte(self.from | (self.mode as u8) << 6);
        to.byte(self.to);
        to.byte(self.stuck);
        to.byte(self.trips);
    }

    fn edge(&self) -> Edge {
        Edge {
            from: self.from,
            to: self.to,
        }
    }

    /// The crosswalk that this person may step on now.
    fn crossing(&self) -> Option<Edge> {
        (self.mode == Mode::Cross).then(|| self.edge())
    }

    /// Unit direction to where this person wants to go right now.
    fn wish_or_way(&self) -> [f32; 2] {
        let way = length(self.wish);
        if way > 0.3 {
            return self.wish.map(|value| value / way);
        }
        self.edge().line().1
    }

    fn velocity(&self) -> [f32; 2] {
        let length = length(self.wish);
        if length < 0.01 {
            return [0.; 2];
        }
        self.wish.map(|value| value / length * self.speed)
    }
}

/// People on or about to enter the crosswalks of each junction.
pub fn crossing(people: &[Person]) -> [bool; JUNCTIONS] {
    let mut busy = [false; JUNCTIONS];
    for person in people {
        if let Some(junction) = person.crossing().and_then(Edge::crosswalk) {
            busy[junction] = true;
        }
    }
    busy
}

/// People sorted by place, so that each one meets only their neighbors.
struct Grid {
    starts: Vec<u32>,
    items: Vec<u32>,
}

const CELL: f32 = 1.5;
const SIDE: usize = 78;

impl Grid {
    fn cell(value: f32) -> usize {
        ((value + 57.) / CELL).clamp(1., SIDE as f32 - 2.) as usize
    }

    fn new(places: impl Iterator<Item = [f32; 2]> + Clone) -> Self {
        let cell = |at: [f32; 2]| Self::cell(at[0]) * SIDE + Self::cell(at[1]);
        let mut starts = vec![0; SIDE * SIDE + 1];
        for at in places.clone() {
            starts[cell(at)] += 1;
        }
        let mut sum = 0;
        for start in &mut starts {
            sum += *start;
            *start = sum;
        }
        let mut items = vec![0; sum as usize];
        for (index, at) in places.enumerate() {
            let start = &mut starts[cell(at)];
            *start -= 1;
            items[*start as usize] = index as u32;
        }
        Self { starts, items }
    }

    /// Everybody whose cell is at most `reach` cells away.
    fn near(&self, at: [f32; 2], reach: usize) -> impl Iterator<Item = usize> + '_ {
        let [x, z] = at.map(Self::cell);
        let columns = x.saturating_sub(reach)..=(x + reach).min(SIDE - 1);
        let (first, last) = (z.saturating_sub(reach), (z + reach).min(SIDE - 1));
        columns.flat_map(move |x| {
            let row = x * SIDE;
            let [from, to] = [self.starts[row + first], self.starts[row + last + 1]];
            self.items[from as usize..to as usize]
                .iter()
                .map(|item| *item as usize)
        })
    }
}

/// Whether a body stands clear of the walls, the furniture and everybody else.
/// Every new position passes this check, so two people can never overlap.
fn clear(
    people: &[Person],
    grid: &Grid,
    index: usize,
    at: [f32; 2],
    crossing: Option<Edge>,
) -> bool {
    let mine = radius(index);
    let apart = |other: [f32; 2], reach: f32| {
        let [x, z] = [at[0] - other[0], at[1] - other[1]];
        x * x + z * z >= reach * reach
    };
    city::open(at, mine, crossing)
        && OBSTACLES
            .iter()
            .all(|(place, size)| apart(*place, mine + size))
        && grid
            .near(at, 1)
            .all(|other| other == index || apart(people[other].at, mine + radius(other) + 0.004))
}

/// The next corner. A long queue at a crosswalk makes people choose another way.
fn choose(index: usize, person: &mut Person, seen: &Crowding, signals: &[Signal; JUNCTIONS]) {
    let here = person.to;
    person.trips = person.trips.wrapping_add(1);
    let mut best = (f32::MIN, person.from);
    for (number, next) in city::neighbors(here).enumerate() {
        let edge = Edge {
            from: here,
            to: next,
        };
        let mut like = share(index, 1000 + u32::from(person.trips) * 5 + number as u32);
        if next == person.from {
            like -= 1.6;
        }
        if let Some(junction) = edge.crosswalk() {
            let queue = seen.waiting[here as usize][edge.axis()];
            like += if signals[junction].people_go() {
                0.3
            } else {
                -0.15
            };
            if queue >= QUEUE {
                like -= 3.;
            }
        }
        if seen.jammed(edge) {
            like -= 1.;
        }
        if seen.here[next as usize] >= FULL {
            like -= 0.5;
        }
        if like > best.0 {
            best = (like, next);
        }
    }
    person.from = here;
    person.to = best.1;
    person.mode = if person.edge().crosswalk().is_some() {
        Mode::Wait
    } else {
        Mode::Walk
    };
    person.stuck = 0;
}

/// Look around once: follow the way, mind the light and pick a velocity.
fn look(
    index: usize,
    people: &mut [Person],
    grid: &Grid,
    compass: &Compass,
    signals: &[Signal; JUNCTIONS],
    seen: &Crowding,
    near: &mut Vec<Body>,
    clock: usize,
) {
    let mut person = people[index];
    let mine = radius(index);
    let habit = |number| share(index, u32::from(person.trips) * 16 + number);
    let (early, side) = (habit(1), habit(2));
    let (start, forward, long) = person.edge().line();
    let [x, z] = [person.at[0] - start[0], person.at[1] - start[1]];
    let mut along = x * forward[0] + z * forward[1];
    let mut line = (start, forward, long);
    // Decide at the corner, or a little earlier if a queue blocks the way there.
    let held = person.stuck > 3 && along > long - 5. && long > 10.;
    if person.mode == Mode::Walk && (along > long - 1. - early || held) {
        choose(index, &mut person, seen, signals);
        line = person.edge().line();
        let [x, z] = [person.at[0] - line.0[0], person.at[1] - line.0[1]];
        along = x * line.1[0] + z * line.1[1];
    }
    if person.mode == Mode::Wait
        && !signals[person.from as usize / 4].people_go()
        && f32::from(person.stuck) > PATIENCE * (1. + early / 2.)
    {
        std::mem::swap(&mut person.from, &mut person.to);
        choose(index, &mut person, seen, signals);
        line = person.edge().line();
        let [x, z] = [person.at[0] - line.0[0], person.at[1] - line.0[1]];
        along = x * line.1[0] + z * line.1[1];
    }
    let (start, forward, long) = line;
    // Turn around before a corner where nobody else fits.
    if person.mode == Mode::Walk
        && long > 10.
        && (seen.here[person.to as usize] >= FULL && (long - 7. ..long - 3.).contains(&along)
            || seen.jammed(person.edge()) && person.stuck > 3 && along < long / 2.
            || person.stuck > 15 + (early * 60.) as u8)
    {
        std::mem::swap(&mut person.from, &mut person.to);
        person.trips = person.trips.wrapping_add(1);
        person.stuck = 0;
        people[index] = person;
        return;
    }
    let right = [-forward[1], forward[0]];
    let across = (person.at[0] - start[0]) * right[0] + (person.at[1] - start[1]) * right[1];
    let mut speed = 1.05 + 0.55 * share(index, 3);
    // Keep to the right, each on a line of their own.
    let narrow = person.from >= CORNERS as u8 && person.to >= CORNERS as u8;
    let mut lane = if narrow { side * 0.9 } else { 0.3 + side * 1.3 };
    if let Some(junction) = person.edge().crosswalk() {
        let signal = signals[junction];
        let curb = city::WALK - city::CURB;
        let near_curb = along > -1.2 && across.abs() < 2.2;
        // Those who wait over there leave their place at the same time.
        let there = person.to as usize;
        let staying =
            seen.here[there].saturating_sub(seen.waiting[there][0] + seen.waiting[there][1]);
        let room = staying < FULL - 2;
        if person.mode == Mode::Wait && signal.people_go() && near_curb && room {
            person.mode = Mode::Cross;
            person.stuck = 0;
        }
        if person.mode == Mode::Cross {
            if along < curb - mine && !signal.people_go() {
                // Not on the road yet, so wait for the next light.
                person.mode = Mode::Wait;
                person.stuck = 0;
            } else if along > long / 2. && !city::on_road(person.at, mine) {
                person.mode = Mode::Walk;
            }
        }
        lane = 0.1 + side * 1.35;
        if person.mode == Mode::Cross {
            speed = speed.max(1.25);
        }
    }
    let ahead = match person.mode {
        // Stand a little behind the curb, or further back where the people from
        // the other crosswalk of this corner arrive.
        Mode::Wait if person.edge().keeps_inside() => 0.3 - early * 0.7,
        Mode::Wait => city::WALK - city::CURB - mine - 0.12 - early * 0.6,
        // Around the corner of a building first.
        Mode::Walk if across.abs() > 1.9 && long > 6. => along.min(long) + 0.8,
        Mode::Walk if long < 6. => (along + 2.5).min(long + 0.5),
        _ => (along + 4.).min(long),
    };
    if person.mode != Mode::Wait && person.stuck > 25 {
        // Try another line, first to one side and then to the other.
        lane += if person.stuck / 20 % 2 == 0 {
            0.8
        } else {
            -0.8
        };
        lane = lane.clamp(-0.2, 1.6);
    }
    if person.mode == Mode::Walk {
        // Choose a line beside a tree or a post before it is in the way.
        for (place, size) in OBSTACLES {
            let [x, z] = [place[0] - start[0], place[1] - start[1]];
            let before = x * forward[0] + z * forward[1] - along;
            let beside = x * right[0] + z * right[1];
            let room = size + mine + 0.15;
            if (-0.3..3.5).contains(&before) && beside.abs() < 2.5 && (beside - lane).abs() < room {
                lane = beside - room * beside.signum();
            }
        }
    }
    let mut goal = [0, 1]
        .map(|axis| start[axis] + forward[axis] * ahead + right[axis] * lane - person.at[axis]);
    // Whoever was pushed far from their place walks back first.
    let settled = person.mode == Mode::Wait && length(goal) < 2.;
    let mut yields = false;
    near.clear();
    let reach = (SIGHT / CELL) as usize;
    let edge = person.crossing();
    for other in grid.near(person.at, reach) {
        if other != index {
            let next = &people[other];
            let [x, z] = [person.at[0] - next.at[0], person.at[1] - next.at[1]];
            let [u, w] = next.wish_or_way();
            let (toward, beside) = (x * u + z * w, z * u - x * w);
            if settled
                && next.mode != Mode::Wait
                && (0.2..1.5).contains(&toward)
                && beside.abs() < 0.8
            {
                // Someone wants to pass. Step out of their line.
                let side = if beside < 0. { -1. } else { 1. };
                goal = [-w * side, u * side];
                yields = true;
            }
            near.push(Body {
                at: people[other].at,
                velocity: people[other].velocity(),
                radius: radius(other),
            });
        }
    }
    for (place, size) in OBSTACLES {
        if length([place[0] - person.at[0], place[1] - person.at[1]]) < SIGHT {
            near.push(Body {
                at: place,
                velocity: [0.; 2],
                radius: size,
            });
        }
    }
    // Whoever stands at their place stays, instead of shuffling on it.
    let arrived = person.mode == Mode::Wait && length(goal) < 0.25;
    person.wish = if arrived {
        [0.; 2]
    } else {
        avoidance::steer(
            compass,
            Body {
                at: person.at,
                velocity: person.velocity(),
                radius: mine,
            },
            &Wish {
                goal,
                speed,
                all_around: yields || person.mode != Mode::Wait && person.stuck > 3,
            },
            near,
            |[x, z]| city::open([person.at[0] + x, person.at[1] + z], mine, edge),
        )
    };
    if person.mode == Mode::Wait {
        person.stuck = person
            .stuck
            .saturating_add(u8::from(clock / LOOK % 10 == 0));
    } else if person.speed > 0.35 {
        person.stuck = person.stuck.saturating_sub(4);
    } else {
        person.stuck = person.stuck.saturating_add(1);
    }
    people[index] = person;
}

fn walk(index: usize, people: &mut [Person], grid: &Grid) {
    let mut person = people[index];
    let wish = length(person.wish);
    let before = person.at;
    // Speed up and slow down over about a quarter of a second.
    person.speed += (wish - person.speed).clamp(-6. * TICK, 4. * TICK);
    if wish > 0.02 && person.speed > 0. {
        let [x, z] = person.wish.map(|value| value / wish * person.speed * TICK);
        // Straight ahead, or slide along whoever is in the way.
        let ways = [
            [x, z],
            [0.6 * x - 0.6 * z, 0.6 * x + 0.6 * z],
            [0.6 * x + 0.6 * z, 0.6 * z - 0.6 * x],
            [-0.5 * z, 0.5 * x],
            [0.5 * z, -0.5 * x],
        ];
        let found = ways
            .iter()
            .map(|way| [snap(before[0] + way[0]), snap(before[1] + way[1])])
            .find(|at| clear(people, grid, index, *at, person.crossing()));
        person.at = found.unwrap_or(before);
    }
    let moved = [person.at[0] - before[0], person.at[1] - before[1]];
    let way = length(moved);
    if way < person.speed * TICK * 0.9 {
        person.speed = way / TICK;
    }
    // The feet finish their step before they rest. Both legs are straight at 0
    // and at half of the cycle.
    let half = (person.cycle * 2.).fract();
    if way > 0.004 {
        person.cycle += way / STRIDE;
    } else if half > 0.02 && half < 0.98 {
        person.cycle += 0.008_f32.max(way / STRIDE).min((1. - half) / 2.);
    }
    person.cycle = person.cycle.fract();
    let facing = if way > 0.006 {
        Some(moved)
    } else if person.mode == Mode::Wait {
        Some(person.edge().line().1)
    } else {
        None
    };
    if let Some([x, z]) = facing {
        let yaw = math::atan2f(x, -z).to_degrees();
        let turn = (yaw - person.yaw + 180.).rem_euclid(360.) - 180.;
        let share = if way > 0.006 { 0.16 } else { 0.06 };
        if turn.abs() > 4. {
            person.yaw += (turn * share).clamp(-7., 7.);
        }
    }
    people[index] = person;
}

/// Move everybody by one tick.
pub fn step(people: &mut [Person], signals: &[Signal; JUNCTIONS], clock: usize) {
    let grid = Grid::new(people.iter().map(|person| person.at));
    let seen = Crowding::new(people);
    let compass = Compass::default();
    let mut near = Vec::with_capacity(128);
    for index in (clock % LOOK..people.len()).step_by(LOOK) {
        look(
            index, people, &grid, &compass, signals, &seen, &mut near, clock,
        );
    }
    // Nobody always goes first.
    let count = people.len();
    for number in 0..count {
        walk((number + clock * 7) % count, people, &grid);
    }
}

/// Add up to `count` people at free places on the sidewalks.
pub fn spawn(people: &mut Vec<Person>, count: usize, turn: u32) {
    let grid = Grid::new(people.iter().map(|person| person.at));
    let settled = people.len();
    for attempt in 0..count as u32 * 4 {
        if people.len() - settled == count {
            return;
        }
        let index = people.len();
        let turn = turn.wrapping_add(attempt * 5);
        let from = pick(index, turn) as usize;
        let from = if index % STROLLER == STROLLER - 1 {
            CORNERS + from % (NODES - CORNERS)
        } else {
            from % CORNERS
        } as u8;
        let ways: Vec<u8> = city::neighbors(from).collect();
        let to = ways[pick(index, turn + 1) as usize % ways.len()];
        let edge = Edge { from, to };
        if edge.crosswalk().is_some() || city::cut_off(from) {
            continue;
        }
        let (start, forward, long) = edge.line();
        let along = share(index, turn + 2) * long;
        let across = share(index, turn + 3) * 3.4 - 1.7;
        let at = [
            snap(start[0] + forward[0] * along - forward[1] * across),
            snap(start[1] + forward[1] * along + forward[0] * across),
        ];
        let free = clear(people, &grid, index, at, None)
            && people[settled..].iter().enumerate().all(|(new, other)| {
                let reach = radius(index) + radius(settled + new) + 0.1;
                length([at[0] - other.at[0], at[1] - other.at[1]]) > reach
            });
        if free {
            people.push(Person {
                at,
                from,
                to,
                yaw: math::atan2f(forward[0], -forward[1]).to_degrees(),
                trips: turn as u8,
                ..Person::default()
            });
        }
    }
}
