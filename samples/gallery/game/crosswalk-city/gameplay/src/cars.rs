//! Drivers. Each one watches only the car ahead, the next light, the crosswalk
//! behind it and the room beyond the junction.
use crate::{
    signals::{JUNCTIONS, Signal},
    store::{Reader, Writer, pick, share, snap},
};
use rgine_module_api::math;

/// Two directions on each of three streets and three avenues.
pub const LANES: usize = 12;
/// A lane leaves the map at one end and enters at the other.
pub const LENGTH: f32 = 132.;
/// Positions of the three junctions along every lane, and the way between them.
const FIRST: f32 = 22.;
const BLOCK: f32 = 44.;
/// From the center of a junction to the line where cars wait.
pub const LINE: f32 = 10.6;
/// Between two waiting cars.
const GAP: f32 = 1.5;
const TICK: f32 = 1. / 60.;
const BRAKE: f32 = 5.;
const ACCELERATION: f32 = 2.4;
/// A turn to the right is a quarter circle of this radius.
const TURN: f32 = 7.;
const ARC: f32 = TURN * std::f32::consts::FRAC_PI_2;
/// Where a turning car is on its new lane when it starts to turn.
const JOIN: f32 = 10. - ARC;

pub const KINDS: [&str; 5] = ["car-a", "car-b", "car-c", "car-taxi", "bus"];
/// The kinds of twelve cars in a row.
const MIX: [u8; 12] = [0, 1, 3, 2, 0, 4, 1, 2, 3, 0, 1, 2];

#[derive(Clone, Copy, Debug, Default)]
pub struct Car {
    pub lane: usize,
    /// Center of the car along its lane.
    pub at: f32,
    pub speed: f32,
    pub turning: bool,
    /// Turn right at the next junction.
    pub right: bool,
    /// Junctions passed, which also numbers the choices.
    pub trips: u8,
}

pub struct Place {
    pub at: [f32; 2],
    pub yaw: f32,
}

pub fn kind(index: usize) -> usize {
    MIX[index % MIX.len()] as usize
}

pub fn half(index: usize) -> f32 {
    if kind(index) == 4 { 5. } else { 2.1 }
}

pub fn width(index: usize) -> f32 {
    if kind(index) == 4 { 2.4 } else { 1.76 }
}

/// Lanes 0 to 2 lead north, 3 to 5 south, 6 to 8 west and 9 to 11 east.
pub fn on_street(lane: usize) -> bool {
    lane < 6
}

fn northwest(lane: usize) -> bool {
    (lane / 3).is_multiple_of(2)
}

/// The junction with this number along the lane.
pub fn junction(lane: usize, number: usize) -> usize {
    let other = if northwest(lane) { 2 - number } else { number };
    if on_street(lane) {
        lane % 3 * 3 + other
    } else {
        other * 3 + lane % 3
    }
}

/// The lane to the right, and the number of the same junction along it.
fn right(lane: usize, number: usize) -> (usize, usize) {
    let here = junction(lane, number);
    let way = [3, 2, 0, 1][lane / 3];
    let line = if way < 2 { here / 3 } else { here % 3 };
    let next = way * 3 + line;
    let number = (0..3).find(|number| junction(next, *number) == here);
    (next, number.expect("every lane meets every cross street"))
}

fn center(number: usize) -> f32 {
    FIRST + BLOCK * number as f32
}

fn ahead(from: f32, to: f32) -> f32 {
    (to - from).rem_euclid(LENGTH)
}

/// The next junction whose waiting line the front of the car has not passed.
fn next_line(car: &Car, half: f32) -> (usize, f32) {
    let front = car.at + half;
    (0..3)
        .map(|number| (number, ahead(front - 0.2, center(number) - LINE) - 0.2))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .expect("three junctions")
}

fn stopping(speed: f32) -> f32 {
    speed * speed / (2. * BRAKE)
}

impl Car {
    pub fn load(from: &mut Reader) -> Self {
        let (lane, flags, trips) = (from.byte(), from.byte(), from.byte());
        Self {
            lane: lane as usize % LANES,
            at: from.place() + 64. + if flags & 4 == 0 { 0. } else { 120. },
            speed: f32::from(from.word()) / 4096.,
            turning: flags & 1 != 0,
            right: flags & 2 != 0,
            trips,
        }
    }

    pub fn save(&self, to: &mut Writer) {
        let far = self.at >= 120.;
        to.byte(self.lane as u8);
        to.byte(u8::from(self.turning) | u8::from(self.right) << 1 | u8::from(far) << 2);
        to.byte(self.trips);
        to.place(snap(self.at - 64. - if far { 120. } else { 0. }));
        to.word((self.speed * 4096.) as u16);
    }

    /// Progress along the turn, from the last junction of the new lane.
    fn turned(&self) -> (usize, f32) {
        (0..3)
            .map(|number| (number, ahead(center(number) + JOIN - 0.01, self.at) - 0.01))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("three junctions")
    }

    pub fn place(&self) -> Place {
        let straight = |lane: usize, at: f32| {
            let way = if northwest(lane) { -1. } else { 1. };
            let line = crate::city::LINES[lane % 3];
            let along = way * (at - LENGTH / 2.);
            match lane / 3 {
                0 => ([line + 3., along], 0.),
                1 => ([line - 3., along], 180.),
                2 => ([along, line - 3.], -90.),
                _ => ([along, line + 3.], 90.),
            }
        };
        if !self.turning {
            let (at, yaw) = straight(self.lane, self.at);
            return Place { at, yaw };
        }
        let (number, progress) = self.turned();
        let (end, yaw) = straight(self.lane, center(number) + 10.);
        // Go back along the circle from its end.
        let left = (ARC - progress).max(0.) / TURN;
        let (sin, cos) = (math::sinf(left), math::cosf(left));
        let radians = yaw.to_radians();
        let forward = [math::sinf(radians), -math::cosf(radians)];
        let side = [-forward[1], forward[0]];
        let at = [0, 1]
            .map(|axis| end[axis] + side[axis] * TURN * (1. - cos) - forward[axis] * TURN * sin);
        Place {
            at,
            yaw: yaw - left.to_degrees(),
        }
    }
}

/// Junctions with a car inside, or with one that can no longer stop before it.
pub fn busy(cars: &[Car]) -> [bool; JUNCTIONS] {
    let mut busy = [false; JUNCTIONS];
    for (index, car) in cars.iter().enumerate() {
        let half = half(index);
        for number in 0..3 {
            // From the waiting line to the far side of the crosswalk.
            let front = ahead(center(number) - LINE, car.at + half + stopping(car.speed));
            if front > 0.05 && front < 2. * LINE + 2. * half + stopping(car.speed) {
                busy[junction(car.lane, number)] = true;
            }
        }
    }
    busy
}

/// Move every car by one tick. `walkers` says where people are on a crosswalk.
pub fn step(cars: &mut [Car], signals: &[Signal; JUNCTIONS], walkers: &[bool; JUNCTIONS]) {
    for index in 0..cars.len() {
        let mut car = cars[index];
        let half = half(index);
        // The car ahead, even if it is just turning away.
        let mut free = LENGTH;
        for (other, next) in cars.iter().enumerate() {
            if other == index {
                continue;
            }
            let room = half + self::half(other);
            if next.lane == car.lane {
                free = free.min(ahead(car.at, next.at) - room - GAP);
            } else if next.turning {
                let (number, progress) = next.turned();
                // The lane that it came from is the one that turns into its own.
                if !car.turning
                    && self::right(car.lane, junction_number(car.lane, next.lane, number)).0
                        == next.lane
                {
                    let number = junction_number(car.lane, next.lane, number);
                    let at = center(number) - 10. + progress;
                    let gap = ahead(car.at, at);
                    if gap < BLOCK {
                        free = free.min(gap - room - GAP);
                    }
                }
            }
        }
        let mut limit = 8. + share(index, 7) * 2.;
        if car.turning {
            limit = 4.5;
        } else {
            let (number, line) = next_line(&car, half);
            if line >= stopping(car.speed) - 0.05 && line < 22. {
                let here = junction(car.lane, number);
                let green = signals[here].cars_go(on_street(car.lane)) && !walkers[here];
                let mut enter = green && room_beyond(cars, index, &car, number);
                if green && !enter && line < 1. {
                    // No room there. Try the other way.
                    car.right = !car.right && self::half(index) < 3.;
                    enter = room_beyond(cars, index, &car, number);
                }
                if !enter {
                    free = free.min(line);
                }
            }
            if car.right {
                let start = ahead(car.at, center(number) - 10.);
                if start < BLOCK {
                    limit = limit.min((4.5 * 4.5 + 2. * BRAKE * 0.7 * start).sqrt());
                }
            }
        }
        let free = free.max(0.);
        // Fast enough to arrive, slow enough to stop.
        let safe = (2. * BRAKE * 0.8 * free).sqrt().min(free / TICK / 4.);
        let goal = limit.min(safe);
        car.speed =
            (car.speed + (goal - car.speed).clamp(-BRAKE * 2. * TICK, ACCELERATION * TICK)).max(0.);
        let way = (car.speed * TICK).min(free);
        car.speed = car.speed.min(way / TICK);
        let before = car.at;
        car.at += way;
        if car.turning {
            if car.turned().1 >= ARC {
                car.turning = false;
                decide(&mut car, index, cars);
            }
        } else {
            for number in 0..3 {
                let start = center(number) - 10.;
                if car.right && before < start && car.at >= start {
                    let (lane, there) = right(car.lane, number);
                    car.at = center(there) + JOIN + (car.at - start);
                    car.lane = lane;
                    car.turning = true;
                    break;
                }
                if before < center(number) && car.at >= center(number) {
                    decide(&mut car, index, cars);
                }
            }
        }
        car.at = snap(car.at.rem_euclid(LENGTH) - 64.) + 64.;
        cars[index] = car;
    }
}

/// Meters that the other cars of a lane need when they stand.
fn load(cars: &[Car], index: usize, lane: usize) -> f32 {
    let others = cars.iter().enumerate();
    let there = others.filter(|(other, car)| *other != index && car.lane == lane);
    there.map(|(other, _)| 2. * half(other) + GAP).sum()
}

/// Which way to take at the next junction. Drivers like the emptier road.
fn decide(car: &mut Car, index: usize, cars: &[Car]) {
    car.trips = car.trips.wrapping_add(1);
    let (other, _) = right(car.lane, next_line(car, half(index)).0);
    let more = load(cars, index, car.lane) - load(cars, index, other);
    let chance = if more > 8. { 3 } else { u32::from(more > -8.) };
    car.right = half(index) < 3. && pick(index, 100 + u32::from(car.trips)) % 4 < chance;
}

/// The number along `lane` of its junction with the `number`th one of `other`.
fn junction_number(lane: usize, other: usize, number: usize) -> usize {
    let here = junction(other, number);
    (0..3)
        .find(|number| junction(lane, *number) == here)
        .unwrap_or(0)
}

/// Whether the block after the junction has room for one more car, counting the
/// cars that are already on their way there. A car never waits on a crosswalk.
fn room_beyond(cars: &[Car], index: usize, car: &Car, number: usize) -> bool {
    let (lane, number) = if car.right {
        right(car.lane, number)
    } else {
        (car.lane, number)
    };
    let mut room = BLOCK - 2. * LINE - 2. * half(index);
    let line = next_line(car, half(index)).1;
    for (other, next) in cars.iter().enumerate() {
        if other != index
            && next.lane == car.lane
            && ahead(car.at, next.at) < line + half(index) + 1.
        {
            // It goes first, and may turn the same way.
            room -= 2. * half(other) + GAP;
        } else if other != index && next.lane == lane {
            let from = ahead(center(number) - LINE, next.at + half(other));
            // Until its rear has left through the next junction's line.
            if from > 0.05 && from < BLOCK + 0.3 {
                room -= 2. * half(other) + GAP;
            }
        }
    }
    room >= 0.
}

/// Add a car between two junctions, if a random place there is free.
pub fn spawn(cars: &mut Vec<Car>, turn: u32) -> bool {
    let index = cars.len();
    let half = half(index);
    let lane = pick(index, turn) as usize % LANES;
    let number = pick(index, turn + 1) as usize % 3;
    let room = BLOCK - 2. * (LINE + half) - 1.;
    let at = center(number) + LINE + half + 0.5 + room * share(index, turn + 2);
    let at = at.rem_euclid(LENGTH);
    let free = cars.iter().enumerate().all(|(other, car)| {
        let both = half + self::half(other) + GAP;
        car.lane != lane
            || ahead(at, car.at) > both && ahead(car.at, at) > both + 2. * stopping(car.speed)
    });
    // Whoever is already on the way into this block must still find room.
    let used: f32 = cars
        .iter()
        .enumerate()
        .filter(|(_, car)| {
            car.lane == lane && ahead(center(number) - LINE - 8., car.at) < BLOCK + 8.
        })
        .map(|(other, _)| 2. * self::half(other) + GAP)
        .sum();
    // Buses never turn. One in each lane at most, or they could all wait for each
    // other. A lane that is mostly full takes nobody new.
    let bus = |index| self::half(index) > 3.;
    let taken = bus(index) && (0..index).any(|other| bus(other) && cars[other].lane == lane);
    if taken || load(cars, index, lane) > 44. || !free || used + 2. * half + 6. > BLOCK - 2. * LINE
    {
        return false;
    }
    let mut car = Car {
        lane,
        at: snap(at - 64.) + 64.,
        ..Car::default()
    };
    decide(&mut car, index, cars);
    cars.push(car);
    true
}
