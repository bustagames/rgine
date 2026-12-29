//! The parking street: thirteen cars on springs, four walls and a ramp.
//!
//! A car is one rigid body on four rays, a common model for arcade vehicles. Each
//! ray holds the car up like a spring and gives the tire its grip. The numbers
//! of the cars keep the handling of the first version of this game.
use crate::space::*;
use rgine_module_api::{Value, json, math};

const STEP: f64 = 1. / 60.;
const GRAVITY: f64 = 9.8;
/// Share of its speed that a body loses in a second.
const DRAG: f64 = 0.1;
const MASS: f64 = 100.;
/// Resistance to turning around each axis of the car.
const INERTIA: Vector = [144.3, 167., 39.4];

const WHEELS: [Vector; 4] = [
    [-0.9, 0.062, -1.4456],
    [0.9, 0.062, -1.4456],
    [-0.9, 0.062, 0.8783],
    [0.9, 0.062, 0.8783],
];
const RADIUS: f64 = 0.35;
const REST: f64 = 0.15;
const TRAVEL: f64 = 0.2;
const STIFFNESS: f64 = 100.;
const GRIP: f64 = 10.5;
/// Part of the side force that also leans the car.
const LEAN: f64 = 0.01;

const STEERING: f64 = 20.;
const RESPONSE: f64 = 5.;
const TORQUE: f64 = 200.;
const MOST_RPM: f64 = 800.;
const COASTING: f64 = 2.;
const BRAKES: f64 = 15.;
const PARKED: f64 = 10.;

/// Half of the outline of a car from its nose to its tail.
const OUTLINE: [[f64; 2]; 6] = [
    [0.468, -2.362],
    [0.835, -2.244],
    [0.965, -2.043],
    [0.953, 1.48],
    [0.8265, 1.595],
    [0.47, 1.675],
];

pub const PLAYER: usize = 0;
/// Where every parked car stands, and whether it faces the other way.
pub const PARKING: [(f64, f64, bool); 12] = [
    (-4.8827, -12.5676, true),
    (-4.8827, -17.209, true),
    (-4.8827, -3.5388, true),
    (-4.8827, 1.1047, true),
    (-4.8827, 5.609, true),
    (-4.8827, 17.8053, true),
    (4.7702, -16.7781, false),
    (4.7702, -5.9664, false),
    (4.7702, 8.5346, false),
    (4.7702, 3.9005, false),
    (4.7702, -1.1195, false),
    (4.7702, 18.3121, false),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    /// How far the wheel hangs below its mount.
    pub drop: f64,
    pub roll: f64,
    /// Radians of the last tick.
    pub rolled: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub at: Vector,
    pub turn: Turn,
    pub speed: Vector,
    pub spin: Vector,
    pub wheels: [Wheel; 4],
    /// Ticks since the car last moved. It sleeps after a second.
    pub still: u32,
}

const ASLEEP: u32 = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    /// From -1, left, to 1, right.
    pub steer: f64,
    /// From -1, reverse, to 1, forward.
    pub gas: f64,
    pub brake: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lot {
    pub cars: Vec<Car>,
    /// Angle of the player's front wheels in radians. Left is positive.
    pub steering: f64,
    /// Speed of the player's engine, or 0 while it idles.
    pub rpm: f64,
}

struct Contact {
    cars: [Option<usize>; 2],
    at: Vector,
    normal: Vector,
    sides: [Vector; 2],
    push: f64,
    drag: [f64; 2],
    /// Speed that takes the bodies apart again.
    part: f64,
}

impl Car {
    fn new(at: Vector, yaw: f64) -> Self {
        Self {
            at,
            turn: around([0., 1., 0.], yaw),
            speed: [0.; 3],
            spin: [0.; 3],
            wheels: [Wheel::default(); 4],
            still: 0,
        }
    }

    pub fn awake(&self) -> bool {
        self.still < ASLEEP
    }

    pub fn place(&self, point: Vector) -> Vector {
        add(self.at, turn(self.turn, point))
    }

    fn speed_at(&self, point: Vector) -> Vector {
        add(self.speed, cross(self.spin, sub(point, self.at)))
    }

    fn eased(&self, twist: Vector) -> Vector {
        let local = turn_back(self.turn, twist);
        turn(self.turn, [0, 1, 2].map(|i| local[i] / INERTIA[i]))
    }

    fn push(&mut self, impulse: Vector, arm: Vector) {
        self.speed = add(self.speed, scale(impulse, 1. / MASS));
        self.spin = add(self.spin, self.eased(cross(arm, impulse)));
    }

    /// How easily a push along `way` moves the car at the end of `arm`.
    fn ease(&self, arm: Vector, way: Vector) -> f64 {
        1. / MASS + dot(way, cross(self.eased(cross(arm, way)), arm))
    }

    /// Body and cabin.
    fn solids(&self) -> [Solid; 2] {
        shapes().map(|solid| solid.placed(self.at, self.turn))
    }
}

fn shapes() -> [Solid; 2] {
    let ring = |y: f64| -> Vec<Vector> {
        let right = OUTLINE.iter().map(|[x, z]| [*x, y, *z]);
        let left = OUTLINE.iter().rev().map(|[x, z]| [-x, y, *z]);
        right.chain(left).collect()
    };
    let rect = |x: f64, y: f64, front: f64, back: f64| {
        [[-x, y, front], [x, y, front], [x, y, back], [-x, y, back]]
    };
    [
        Solid::between(&ring(0.), &ring(0.64)),
        Solid::between(
            &rect(0.93, 0.6, -1.117, 1.022),
            &rect(0.747, 1., -0.6, 0.67),
        ),
    ]
}

/// Walls around the street, and the ramp.
fn scenery() -> Vec<Solid> {
    let upright = [0., 0., 0., 1.];
    let mut solids: Vec<_> = [
        ([75., 2., 1.], [0., 0.504, -20.]),
        ([75., 2., 1.], [0., 0.504, 21.]),
        ([1., 2., 42.], [37.5, 0.504, 0.5]),
        ([1., 2., 42.], [-37.5, 0.504, 0.5]),
    ]
    .into_iter()
    .map(|(size, at)| Solid::block(size).placed(at, upright))
    .collect();
    // The ramp climbs 24 degrees toward the street.
    let climb = around([1., 0., 0.], -(24.125_f64).to_radians());
    let toward = around([0., 1., 0.], 88.62_f64.to_radians());
    solids.push(
        Solid::block([3., 0.5, 5.]).placed([-10.2772, 0.7034, -13.4009], join(toward, climb)),
    );
    solids
}

impl Lot {
    pub fn new() -> Self {
        // One car settles on its springs, and the parked ones copy it.
        let mut settled = Self {
            cars: vec![Car::new([0., 0.396, 0.], 0.)],
            steering: 0.,
            rpm: 0.,
        };
        for _ in 0..600 {
            settled.drive(0., PARKED);
        }
        let rest = settled.cars[0];
        let mut cars = vec![Car::new([2., 0.374, 15.7486], 0.)];
        cars.extend(PARKING.iter().map(|&(x, z, back)| {
            let half = around([0., 1., 0.], if back { std::f64::consts::PI } else { 0. });
            Car {
                at: [x, rest.at[1], z],
                turn: join(half, rest.turn),
                speed: [0.; 3],
                spin: [0.; 3],
                wheels: rest.wheels.map(|wheel| Wheel {
                    roll: 0.,
                    rolled: 0.,
                    ..wheel
                }),
                still: ASLEEP,
            }
        }));
        Self {
            cars,
            steering: 0.,
            rpm: 0.,
        }
    }

    /// Kilometers per hour of the player's car.
    pub fn pace(&self) -> f64 {
        // The springs and brakes keep a standing car trembling a little.
        let [x, _, z] = self.cars[PLAYER].speed;
        let pace = length([x, 0., z]) * 3.6;
        if pace < 1.5 { 0. } else { pace }
    }

    /// One tick. Tells how fast the player's car ran into something, if it did.
    pub fn step(&mut self, drive: Drive) -> Option<f64> {
        let wanted = -drive.steer * STEERING.to_radians();
        self.steering += (wanted - self.steering) * RESPONSE * STEP;
        let gas = drive.gas.clamp(-1., 1.);
        // The engine reads one of the driven wheels, whose rpm is negative while
        // the car drives forward.
        let wheel = self.cars[PLAYER].wheels[2].rolled / STEP * 60. / std::f64::consts::TAU;
        let left = if gas == 0. { 0. } else { 1. - wheel / MOST_RPM };
        self.rpm = left * MOST_RPM;
        let brake = match (drive.brake, gas == 0.) {
            (true, _) => BRAKES,
            (false, true) => COASTING,
            (false, false) => 0.,
        };
        self.drive(gas * left * TORQUE, brake)
    }

    fn drive(&mut self, torque: f64, brake: f64) -> Option<f64> {
        self.cars[PLAYER].still = 0;
        for car in self.cars.iter_mut().filter(|car| car.awake()) {
            car.speed = scale(car.speed, 1. - DRAG * STEP);
            car.spin = scale(car.spin, 1. - DRAG * STEP);
            car.speed[1] -= GRAVITY * STEP;
        }
        let scenery = scenery();
        // Only what is close to a moving car takes part.
        let solids: Vec<Option<[Solid; 2]>> = (0..self.cars.len())
            .map(|index| {
                let near = |other: &Car| {
                    let gap = sub(other.at, self.cars[index].at);
                    other.awake() && dot(gap, gap) < 36.
                };
                self.cars
                    .iter()
                    .any(near)
                    .then(|| self.cars[index].solids())
            })
            .collect();
        let mut contacts = self.contacts(&scenery, &solids);
        let hit = contacts
            .iter()
            .filter(|contact| contact.cars.contains(&Some(PLAYER)))
            .map(|contact| -self.closing(contact, contact.normal))
            .reduce(f64::max);
        self.settle(&mut contacts);
        for index in 0..self.cars.len() {
            let car = &mut self.cars[index];
            if !car.awake() {
                continue;
            }
            car.at = add(car.at, scale(car.speed, STEP));
            let size = length(car.spin);
            if size > 1e-9 {
                let change = around(scale(car.spin, 1. / size), size * STEP);
                car.turn = join(change, car.turn);
            }
            let player = index == PLAYER;
            let (torque, brake, steer) = if player {
                (torque, brake, self.steering)
            } else {
                (0., PARKED, 0.)
            };
            self.roll(index, &scenery, &solids, torque, brake, steer);
            let car = &mut self.cars[index];
            let calm = length(car.speed) < 0.03 && length(car.spin) < 0.03;
            car.still = if calm && !player { car.still + 1 } else { 0 };
            if !car.awake() {
                (car.speed, car.spin) = ([0.; 3], [0.; 3]);
            }
        }
        hit
    }

    fn contacts(&mut self, scenery: &[Solid], solids: &[Option<[Solid; 2]>]) -> Vec<Contact> {
        let mut found = Vec::new();
        for index in 0..self.cars.len() {
            let Some([body, cabin]) = &solids[index] else {
                continue;
            };
            let car = self.cars[index];
            let level = turn(car.turn, [0., 1., 0.])[1] > 0.95;
            let parts = || [body, cabin].into_iter().take(if level { 1 } else { 2 });
            if car.awake() {
                for corner in parts().flat_map(Solid::corners) {
                    if corner[1] < 0. {
                        let normal = [0., 1., 0.];
                        found.push(contact([Some(index), None], *corner, normal, -corner[1]));
                    }
                }
                for touch in scenery
                    .iter()
                    .flat_map(|s| parts().filter_map(|p| p.touch(s)))
                {
                    for (at, depth) in touch.points {
                        found.push(contact([Some(index), None], at, touch.normal, depth));
                    }
                }
            }
            for other in index + 1..self.cars.len() {
                let near = self.cars[other];
                let gap = sub(near.at, car.at);
                let (Some(theirs), true) = (
                    &solids[other],
                    (car.awake() || near.awake()) && dot(gap, gap) < 25.,
                ) else {
                    continue;
                };
                // Cars side by side touch with their bodies only.
                let flat = level && gap[1].abs() < 0.3 && turn(near.turn, [0., 1., 0.])[1] > 0.95;
                let count = if flat { 1 } else { 2 };
                for mine in [body, cabin].into_iter().take(count) {
                    for part in theirs.iter().take(count) {
                        let Some(touch) = mine.touch(part) else {
                            continue;
                        };
                        self.cars[index].still = 0;
                        self.cars[other].still = 0;
                        for (at, depth) in touch.points {
                            let cars = [Some(index), Some(other)];
                            found.push(contact(cars, at, touch.normal, depth));
                        }
                    }
                }
            }
        }
        found
    }

    /// Speed of the first car away from the second one, along a direction.
    fn closing(&self, contact: &Contact, way: Vector) -> f64 {
        let speed =
            |car: Option<usize>| car.map_or([0.; 3], |index| self.cars[index].speed_at(contact.at));
        dot(sub(speed(contact.cars[0]), speed(contact.cars[1])), way)
    }

    fn shove(&mut self, contact: &Contact, way: Vector, size: f64) {
        for (car, sign) in contact.cars.into_iter().zip([1., -1.]) {
            if let Some(index) = car {
                let car = &mut self.cars[index];
                car.push(scale(way, size * sign), sub(contact.at, car.at));
            }
        }
    }

    /// Repeated pushes until no contact closes in and friction holds.
    fn settle(&mut self, contacts: &mut [Contact]) {
        for _ in 0..10 {
            for contact in contacts.iter_mut() {
                let ease = |lot: &Self, way: Vector| {
                    let cars = contact.cars.into_iter().flatten();
                    cars.map(|index| {
                        let car = &lot.cars[index];
                        car.ease(sub(contact.at, car.at), way)
                    })
                    .sum::<f64>()
                };
                for side in 0..2 {
                    let way = contact.sides[side];
                    let change = -self.closing(contact, way) / ease(self, way);
                    let held = (contact.drag[side] + change).clamp(-contact.push, contact.push);
                    self.shove(contact, way, held - contact.drag[side]);
                    contact.drag[side] = held;
                }
                let way = contact.normal;
                let change = (contact.part - self.closing(contact, way)) / ease(self, way);
                let push = (contact.push + change).max(0.);
                self.shove(contact, way, push - contact.push);
                contact.push = push;
            }
        }
    }

    /// Springs, grip, engine and brakes of one car.
    fn roll(
        &mut self,
        index: usize,
        scenery: &[Solid],
        solids: &[Option<[Solid; 2]>],
        torque: f64,
        brake: f64,
        steering: f64,
    ) {
        let mut car = self.cars[index];
        let down = turn(car.turn, [0., -1., 0.]);
        let up = scale(down, -1.);
        // Point on the ground, normal, load, and speed of what is below.
        let mut ground: [Option<(Vector, Vector, f64, Vector)>; 4] = [None; 4];
        for (at, (mount, wheel)) in WHEELS.iter().zip(&mut car.wheels).enumerate() {
            let mount = add(car.at, turn(car.turn, *mount));
            // The ray starts at the top of the wheel, and the spring takes its
            // length from the share of the ray that is free.
            let from = add(mount, scale(up, RADIUS));
            let most = REST + 2. * RADIUS;
            let floor = (down[1] < 0. && from[1] >= 0.).then(|| (from[1] / -down[1], [0., 1., 0.]));
            let mut hit = floor.filter(|(far, _)| *far <= most).map(|hit| (hit, None));
            let mut nearest = |solid: &Solid, owner: Option<usize>| {
                if let Some(found) = solid.hit(from, down, most)
                    && hit.is_none_or(|(best, _)| found.0 < best.0)
                {
                    hit = Some((found, owner));
                }
            };
            for solid in scenery {
                nearest(solid, None);
            }
            for (other, parts) in solids.iter().enumerate() {
                if let (Some(parts), true) = (parts, other != index) {
                    parts.iter().for_each(|part| nearest(part, Some(other)));
                }
            }
            let Some(((far, normal), owner)) = hit else {
                wheel.drop = REST;
                continue;
            };
            wheel.drop =
                (far / most * (REST + RADIUS) - RADIUS).clamp(REST - TRAVEL, REST + TRAVEL);
            let point = add(from, scale(down, far));
            let below = owner.map_or([0.; 3], |other| self.cars[other].speed_at(point));
            let slope = dot(normal, down);
            let speed = dot(normal, add(car.speed, cross(car.spin, sub(point, car.at))));
            let (closing, stretch) = if slope >= -0.1 {
                (0., 10.)
            } else {
                (speed / -slope, 1. / -slope)
            };
            let damping = if closing < 0. { 0.8 } else { 1. };
            let force = STIFFNESS * (REST - wheel.drop) * stretch - damping * closing;
            ground[at] = Some((point, normal, (force * MASS).clamp(0., 6000.), below));
        }
        for (point, normal, load, _) in ground.into_iter().flatten() {
            car.push(scale(normal, load * STEP), sub(point, car.at));
        }
        let axle = turn(car.turn, [-1., 0., 0.]);
        let pushes: Vec<_> = (0..4)
            .filter_map(|at| {
                let (point, normal, load, below) = ground[at]?;
                let axle = if at < 2 {
                    turn(around(up, steering), axle)
                } else {
                    axle
                };
                let axle = unit(sub(axle, scale(normal, dot(axle, normal))));
                let ahead = unit(cross(normal, axle));
                let arm = sub(point, car.at);
                let speed = sub(car.speed_at(point), below);
                let mut side = -0.2 * dot(axle, speed) * MASS;
                let mut along = if at >= 2 && torque != 0. {
                    -torque * STEP
                } else {
                    (-dot(ahead, speed) / car.ease(arm, ahead)).clamp(-brake, brake)
                };
                // A tire holds only as much as the load on it allows.
                let most = load * STEP * GRIP;
                let wanted = (along * along * 0.25 + side * side).sqrt();
                if wanted > most && side != 0. {
                    along *= most / wanted;
                    side *= most / wanted;
                }
                let low = sub(arm, scale(up, dot(up, arm) * (1. - LEAN)));
                Some((scale(ahead, along), arm, scale(axle, side), low))
            })
            .collect();
        for (along, arm, side, low) in pushes {
            car.push(along, arm);
            car.push(side, low);
        }
        for at in 0..4 {
            if let Some((_, normal, ..)) = ground[at] {
                let back = turn(car.turn, [0., 0., 1.]);
                let back = sub(back, scale(normal, dot(back, normal)));
                let mount = car.place(WHEELS[at]);
                car.wheels[at].rolled = dot(back, car.speed_at(mount)) * STEP / RADIUS;
            }
            let wheel = &mut car.wheels[at];
            wheel.roll = (wheel.roll + wheel.rolled) % std::f64::consts::TAU;
            if ground[at].is_none() {
                wheel.rolled *= 0.99;
            }
        }
        self.cars[index] = car;
    }

    /// Position and rotation of a wheel in the world.
    pub fn wheel(&self, car: usize, at: usize) -> (Vector, Turn) {
        let steer = if car == PLAYER && at < 2 {
            self.steering
        } else {
            0.
        };
        let car = &self.cars[car];
        let wheel = car.wheels[at];
        let center = add(WHEELS[at], [0., -wheel.drop, 0.]);
        let own = join(
            around([0., 1., 0.], steer),
            around([1., 0., 0.], wheel.roll),
        );
        (car.place(center), join(car.turn, own))
    }

    pub fn save(&self) -> Value {
        let cars = self.cars.iter().map(|car| {
            let wheels = car.wheels.iter().flat_map(|w| [w.drop, w.roll, w.rolled]);
            let mut row: Vec<f64> = car.at.into_iter().chain(car.turn).collect();
            row.extend(car.speed.into_iter().chain(car.spin).chain(wheels));
            row.push(car.still.into());
            json!(row)
        });
        json!({"cars":cars.collect::<Vec<_>>(), "steering":self.steering, "rpm":self.rpm})
    }

    /// The saved street, or a fresh one if the state has none.
    pub fn load(saved: &Value) -> Self {
        let number = |value: &Value| value.as_f64().unwrap_or(0.);
        let car = |row: &Value| {
            let at = |index: usize| number(&row[index]);
            Car {
                at: [0, 1, 2].map(at),
                turn: [3, 4, 5, 6].map(at),
                speed: [7, 8, 9].map(at),
                spin: [10, 11, 12].map(at),
                wheels: [0, 1, 2, 3].map(|wheel| Wheel {
                    drop: at(13 + wheel * 3),
                    roll: at(14 + wheel * 3),
                    rolled: at(15 + wheel * 3),
                }),
                still: at(25) as u32,
            }
        };
        match saved["cars"].as_array() {
            Some(cars) if cars.len() == PARKING.len() + 1 => Self {
                cars: cars.iter().map(car).collect(),
                steering: number(&saved["steering"]),
                rpm: number(&saved["rpm"]),
            },
            _ => Self::new(),
        }
    }
}

impl Default for Lot {
    fn default() -> Self {
        Self::new()
    }
}

fn contact(cars: [Option<usize>; 2], at: Vector, normal: Vector, depth: f64) -> Contact {
    let across = if normal[1].abs() < 0.9 {
        [0., 1., 0.]
    } else {
        [1., 0., 0.]
    };
    let side = unit(cross(normal, across));
    Contact {
        cars,
        at,
        normal,
        sides: [side, cross(normal, side)],
        push: 0.,
        drag: [0.; 2],
        part: ((depth - 0.005).max(0.) * 0.2 / STEP).min(2.),
    }
}

/// Yaw and pitch in degrees of a direction. A yaw of 90 faces positive X.
pub fn heading([x, y, z]: Vector) -> [f64; 2] {
    let flat = (x * x + z * z).sqrt();
    [math::atan2(x, -z), math::atan2(y, flat)].map(f64::to_degrees)
}
