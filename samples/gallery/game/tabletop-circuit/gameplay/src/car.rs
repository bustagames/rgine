//! A slot car: one button for the motor, and a guide pin that holds the car in
//! its slot until it takes a curve too fast.
use crate::state::record;
use crate::tracks::{ANGLES, TRACKS, Track};
use rgine_module_api::{RandomV1, math};

const TICK: f64 = 1. / 60.;
/// Speed that the motor cannot pass, in units per second.
pub const TOP: f64 = 31.;
const MOTOR: f64 = 36.;
const GRAVITY: f64 = 30.;
/// Sideways acceleration that the slot can hold.
const GRIP: f64 = 62.;
/// Slower than this, a car drops out of a loop.
const LOOP_SPEED: f64 = 8.;
/// Ticks between leaving the slot and standing in it again.
const OUT: i64 = 85;
/// Ticks in which a car that came back blinks.
const BACK: i64 = 45;
pub const LANES: [f64; 4] = [-1.65, -0.55, 0.55, 1.65];

record! {
    Car {
        /// Distance from the start line along the middle of the road.
        at: f64,
        speed: f64,
        laps: i64,
        gas: bool,
        /// How much of the slot's hold is gone. The car leaves at 1.
        slip: f64,
        /// Sideways slide of the rear in degrees.
        tail: f64,
        /// Counts down while the car is out of the slot, then while it blinks.
        out: i64,
        place: [f64; 3],
        flight: [f64; 3],
        yaw: f64,
        pitch: f64,
        /// When the current lap began, the best lap, and the end of the race.
        began: i64,
        best: i64,
        finish: i64,
        /// How bold a computer driver feels for a while.
        nerve: f64,
        mood: i64,
    }
}

/// What a tick did that the race wants to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    None,
    Slides,
    Leaves,
    Lap,
}

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub position: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub bend: f64,
}

/// The middle of the road, `at` units after the start line.
pub fn point(track: &Track, at: f64) -> Point {
    let count = track.points.len();
    let step = at.rem_euclid(track.length) / track.length * count as f64;
    let index = (step.floor() as usize).min(count - 1);
    let t = step - index as f64;
    let (a, b) = (track.points[index], track.points[(index + 1) % count]);
    let mix = |k: usize| f64::from(a[k]) + (f64::from(b[k]) - f64::from(a[k])) * t;
    let mut yaw = mix(3);
    if index + 1 == count {
        yaw += track.turn * t;
    }
    Point {
        position: [mix(0), mix(1), mix(2)],
        yaw,
        pitch: mix(4),
        bend: mix(5),
    }
}

/// The fastest that the slot holds a car here for long.
fn limit(bend: f64) -> f64 {
    (GRIP / bend.abs().max(1e-4)).sqrt()
}

/// The mesh of a car whose nose points up by this many degrees.
pub fn frame(pitch: f64) -> u32 {
    let gap = |angle: f32| {
        let turn = (pitch - f64::from(angle)).rem_euclid(360.);
        turn.min(360. - turn)
    };
    (0..ANGLES.len())
        .min_by(|&a, &b| gap(ANGLES[a]).total_cmp(&gap(ANGLES[b])))
        .unwrap_or(0) as u32
}

/// How a computer opponent drives.
#[derive(Clone, Copy, Debug)]
pub struct Driver {
    /// Share of a curve's limit that it dares, and how far that varies.
    pub nerve: f64,
    pub spread: f64,
    /// Share of the top speed that it uses.
    pub top: f64,
}

pub const DRIVERS: [Driver; 3] = [
    Driver {
        nerve: 0.84,
        spread: 0.1,
        top: 0.78,
    },
    Driver {
        nerve: 0.94,
        spread: 0.09,
        top: 0.88,
    },
    Driver {
        nerve: 1.02,
        spread: 0.05,
        top: 0.97,
    },
];

impl Car {
    pub fn progress(&self, track: &Track) -> f64 {
        self.laps as f64 + self.at / track.length
    }

    pub fn racing(&self) -> bool {
        self.out <= BACK
    }

    pub fn visible(&self) -> bool {
        !(1..=BACK).contains(&self.out) || self.out / 4 % 2 == 0
    }

    /// Whether a computer driver would press the button now.
    pub fn decide(&mut self, track: &Track, driver: Driver, random: &mut RandomV1) -> bool {
        self.mood -= 1;
        if self.mood <= 0 {
            self.mood = 50 + i64::from(random.below(90));
            self.nerve = driver.nerve + (random.unit() * 2. - 1.) * driver.spread;
        }
        if point(track, self.at + 2.).pitch > 8. {
            return true;
        }
        self.speed < TOP * driver.top
            && (0..28).all(|ahead| {
                let distance = f64::from(ahead);
                let safe = limit(point(track, self.at + distance).bend) * self.nerve;
                // The motor alone slows the car by about this much.
                self.speed * self.speed < safe * safe + 2. * 19. * distance
            })
    }

    pub fn step(&mut self, track: &Track, lane: f64, clock: i64) -> Event {
        if self.out > BACK {
            self.fly();
            self.out -= 1;
            if self.out == BACK {
                self.return_to_slot(track);
            }
            return Event::None;
        }
        self.out = (self.out - 1).max(0);
        let here = point(track, self.at);
        let motor = if self.gas {
            MOTOR * (1. - self.speed / TOP)
        } else {
            -7. - self.speed * 0.62
        };
        let slope = -GRAVITY * 0.7 * math::sin(here.pitch.to_radians());
        // A car at rest stays where it is, also on a slope.
        let pull = if self.gas || self.speed > 1. {
            slope
        } else {
            0.
        };
        self.speed = (self.speed + (motor + pull) * TICK).clamp(0., TOP * 1.15);
        self.at += self.speed * TICK;

        let load = self.speed * self.speed * here.bend.abs() / GRIP;
        let before = self.slip;
        self.slip = if load > 1. {
            self.slip + (load - 1.) * 0.1
        } else {
            (self.slip - 0.06).max(0.)
        };
        let slide = -here.bend.signum() * (load.min(1.6) * 7. + self.slip * 16.);
        self.tail += (slide - self.tail) * 0.25;
        let upside = (70. ..290.).contains(&here.pitch);
        if self.slip >= 1. || (upside && self.speed < LOOP_SPEED) {
            self.leave(track, lane);
            return Event::Leaves;
        }
        if self.at >= track.length {
            self.at -= track.length;
            self.laps += 1;
            let time = clock - self.began;
            self.began = clock;
            if self.best == 0 || time < self.best {
                self.best = time;
            }
            return Event::Lap;
        }
        if before < 0.25 && self.slip >= 0.25 {
            return Event::Slides;
        }
        Event::None
    }

    fn leave(&mut self, track: &Track, lane: f64) {
        let here = point(track, self.at);
        let (sin, cos) = (
            math::sin(here.yaw.to_radians()),
            math::cos(here.yaw.to_radians()),
        );
        let (rise, flat) = (
            math::sin(here.pitch.to_radians()),
            math::cos(here.pitch.to_radians()),
        );
        self.place = self.seat(track, lane).0;
        // On along the slot's direction, and a little to the outside.
        let away = -here.bend.signum() * self.speed * 0.3;
        let on = self.speed * 0.75;
        let hop = if (70. ..290.).contains(&here.pitch) {
            0.
        } else {
            8.
        };
        self.flight = [
            sin * flat * on + cos * away,
            rise * on + hop,
            -cos * flat * on + sin * away,
        ];
        self.yaw = here.yaw + self.tail;
        self.pitch = here.pitch;
        self.out = OUT + BACK;
        self.slip = 0.;
    }

    fn fly(&mut self) {
        self.flight[1] -= GRAVITY * TICK;
        for axis in 0..3 {
            self.place[axis] += self.flight[axis] * TICK;
        }
        let speed = math::hypot(self.flight[0], self.flight[2]);
        if self.place[1] < 0.05 {
            self.place[1] = 0.05;
            self.flight[1] = if self.flight[1] < -3. {
                -self.flight[1] * 0.42
            } else {
                0.
            };
            self.flight[0] *= 0.8;
            self.flight[2] *= 0.8;
        }
        // It tumbles in the air and comes to rest on its wheels.
        if self.place[1] > 0.06 {
            self.pitch += 5. + speed * 0.35;
        } else {
            let rest = (self.pitch / 360.).round() * 360.;
            self.pitch += (rest - self.pitch) * 0.3;
        }
        self.yaw += speed * 0.4;
    }

    fn return_to_slot(&mut self, track: &Track) {
        // Nobody can start inside a loop.
        while (12. ..348.).contains(&point(track, self.at).pitch) && self.at > 1. {
            self.at -= 0.5;
        }
        if point(track, self.at + 4.).pitch > 20. {
            self.at = (self.at - 12.).max(0.);
        }
        self.speed = 0.;
        self.tail = 0.;
    }

    fn seat(&self, track: &Track, lane: f64) -> ([f64; 3], f64, f64) {
        let here = point(track, self.at);
        let (sin, cos) = (
            math::sin(here.yaw.to_radians()),
            math::cos(here.yaw.to_radians()),
        );
        let [x, y, z] = here.position;
        ([x + cos * lane, y, z + sin * lane], here.yaw, here.pitch)
    }

    /// Position, yaw and pitch to draw.
    pub fn pose(&self, track: &Track, lane: f64) -> ([f64; 3], f64, f64) {
        if self.out > BACK {
            // The meshes turn around the wheels, and the tumble around the middle.
            let half = 0.25 * (1. - math::cos(self.pitch.to_radians()));
            let [x, y, z] = self.place;
            return ([x, y + half * 1.6, z], self.yaw, self.pitch);
        }
        let (mut position, yaw, pitch) = self.seat(track, lane);
        // The rear swings out around the guide pin, which is near the nose.
        let swing = self.tail.to_radians();
        let heading = yaw.to_radians();
        if pitch.abs() < 40. {
            let pin = 0.5;
            position[0] += (math::sin(heading) - math::sin(heading + swing)) * pin;
            position[2] -= (math::cos(heading) - math::cos(heading + swing)) * pin;
            return (position, yaw + self.tail, pitch);
        }
        (position, yaw, pitch)
    }
}

pub fn track(index: i64) -> &'static Track {
    &TRACKS[index.clamp(0, TRACKS.len() as i64 - 1) as usize]
}
