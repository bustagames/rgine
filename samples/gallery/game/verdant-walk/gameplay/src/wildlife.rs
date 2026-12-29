//! Birds, bees and the sounds that belong to a place in the valley.
//!
//! One tick can start one sound, so cues wait in a short queue. The waterfall
//! and the hive repeat a take that fades at both ends and overlap the copies.
use rgine_module_api::{Map, PoseV1, RandomV1, Value, json};
use std::f64::consts::TAU;

type Point = [f64; 3];

/// Where the water lands, and the opening of the hive under its branch.
const FALLS: Point = [5.9, 0.3, -9.9];
pub const HIVE: Point = [-2.3, 2.42, 1.05];
/// Centre and radii of the pond.
const POND: [f64; 4] = [4.55, -4.6, 4.5, 4.65];

const BIRDS: usize = 9;
const SOARING: usize = 5;
const BEES: usize = 26;
/// A person this close makes a bird leave, and it may take its neighbours along.
const ALARM: f64 = 3.4;
const FLOCK: f64 = 2.1;
const FLIGHT_FRAMES: u64 = 6;

/// Ground heights sampled beside the trail and the tops of the deck rails.
#[rustfmt::skip]
const PERCHES: [Point; 18] = [
    [0.55, 0.005, 0.9], [0.95, 0.000, 0.35], [-1.75, 0.025, -2.6], [-2.2, 0.056, -3.3],
    [2.3, 0.79, -8.79], [2.75, 0.79, -8.79], [5.35, 0.79, -7.21], [7.4, 0.79, -8.79],
    [0.6, -0.003, -9.6], [9.9, 0.007, -4.2], [10.3, 0.048, -5.0], [6.9, 0.078, 1.9],
    [-6.2, -0.017, 2.6], [-5.6, -0.036, 3.2], [3.2, -0.058, 2.7], [-4.6, 0.023, -5.0],
    [9.6, -0.040, -8.0], [1.9, -0.047, 3.6],
];

pub enum Cue {
    Step,
    At(&'static str, Point),
}

#[derive(Default)]
pub struct Scene {
    pub poses: Map<String, PoseV1>,
    pub frames: Vec<(String, u32)>,
    pub sound: Option<Cue>,
}

#[derive(Clone, Copy)]
struct Bird {
    from: usize,
    to: usize,
    start: u64,
    /// Ticks in the air. Zero while the bird sits on `to`.
    flight: u64,
}

pub struct Wildlife {
    birds: Vec<Bird>,
    /// Waiting cues: an index into `SOUNDS` and a place.
    queue: Vec<(usize, Point)>,
    falls_at: u64,
    bees_at: u64,
    shore_at: u64,
    song_at: u64,
    /// How excited the hive is, from 0 to 1.
    stir: f64,
}

/// Assets by queue index. The first one is an ordinary footstep.
const SOUNDS: [&str; 9] = [
    "grass-step",
    "falls-loop",
    "bees-loop",
    "shore-lap",
    "bird-wings",
    "bird-alarm",
    "bird-warbler",
    "bird-tit",
    "bird-thrush",
];
const STEP: usize = 0;
const WATER: usize = 1;
const BUZZ: usize = 2;
const SHORE: usize = 3;
const WINGS: usize = 4;
const ALERT: usize = 5;
const FIRST_SONG: usize = 6;

/// Ticks between two copies of a take, half a second less than its length.
const FALLS_EVERY: u64 = 210;
const BEES_EVERY: u64 = 90;

fn away(a: Point, b: Point) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Degrees that turn a mesh facing -z towards a direction on the ground.
fn heading(x: f64, z: f64) -> f64 {
    if x * x + z * z < 1e-12 {
        0.
    } else {
        libm::atan2(x, -z).to_degrees()
    }
}

/// A fixed number from 0 to 1 for each pair.
fn varied(index: u64, salt: u64) -> f64 {
    RandomV1::new(index * 7919 + salt * 104_729 + 17).unit()
}

impl Bird {
    fn flying(&self, tick: u64) -> bool {
        self.flight > 0 && tick < self.start + self.flight
    }

    /// Position and heading. A bird that waits to start still sits.
    fn pose(&self, index: usize, tick: u64) -> PoseV1 {
        if !self.flying(tick) || tick < self.start {
            let perch = if tick < self.start {
                self.from
            } else {
                self.to
            };
            // It looks around, and now and then hops on the spot.
            let glance = (tick + index as u64 * 37) / 100;
            let yaw = varied(perch as u64, 5) * 360. + varied(glance, index as u64) * 70.;
            let since = (tick + index as u64 * 37) % 100;
            let hop = if since < 9 && varied(glance, 90 + index as u64) > 0.5 {
                libm::sin(since as f64 / 9. * TAU / 2.) * 0.035
            } else {
                0.
            };
            let [x, y, z] = PERCHES[perch];
            return PoseV1 {
                position: [x, y + hop, z],
                yaw,
            };
        }
        let t = (tick - self.start) as f64 / self.flight as f64;
        let here = self.path(index, t);
        let ahead = self.path(index, t + 0.01);
        PoseV1 {
            position: here,
            yaw: heading(ahead[0] - here[0], ahead[2] - here[2]),
        }
    }

    fn path(&self, index: usize, t: f64) -> Point {
        let (a, b) = (PERCHES[self.from], PERCHES[self.to]);
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        // Slow at the end only, since a startled bird leaves at full speed.
        let s = 1. - (1. - t) * (1. - t * 0.6);
        let side = (varied(index as u64, self.start) - 0.5) * 0.7;
        let swing = libm::sin(s * TAU / 2.) * side;
        let climb = 2.2 + varied(self.start, index as u64) * 1.7;
        let lift = 4. * s * (1. - s);
        [
            a[0] + dx * s - dz * swing,
            a[1] + (b[1] - a[1]) * s + climb * libm::pow(lift, 0.7),
            a[2] + dz * s + dx * swing,
        ]
    }
}

impl Wildlife {
    pub fn load(state: Option<&Value>) -> Self {
        let mut life = Self {
            birds: (0..BIRDS)
                .map(|i| Bird {
                    from: i,
                    to: i,
                    start: 0,
                    flight: 0,
                })
                .collect(),
            queue: Vec::new(),
            falls_at: 0,
            bees_at: 0,
            shore_at: 0,
            song_at: 0,
            stir: 0.,
        };
        let Some(state) = state else {
            return life;
        };
        let whole = |value: &Value| value.as_u64().unwrap_or(0);
        for (bird, saved) in life
            .birds
            .iter_mut()
            .zip(state["birds"].as_array().into_iter().flatten())
        {
            let perch = |i: usize| (whole(&saved[i]) as usize).min(PERCHES.len() - 1);
            *bird = Bird {
                from: perch(0),
                to: perch(1),
                start: whole(&saved[2]),
                flight: whole(&saved[3]),
            };
        }
        for cue in state["queue"].as_array().into_iter().flatten() {
            let place = [1, 2, 3].map(|i| cue[i].as_f64().unwrap_or(0.));
            life.queue
                .push(((whole(&cue[0]) as usize).min(SOUNDS.len() - 1), place));
        }
        let [falls, bees, shore, song] = [0, 1, 2, 3].map(|i| whole(&state["next"][i]));
        (life.falls_at, life.bees_at, life.shore_at, life.song_at) = (falls, bees, shore, song);
        life.stir = state["stir"].as_f64().unwrap_or(0.);
        life
    }

    pub fn save(&self) -> Value {
        let birds: Vec<_> = self
            .birds
            .iter()
            .map(|b| json!([b.from, b.to, b.start, b.flight]))
            .collect();
        let queue: Vec<_> = self
            .queue
            .iter()
            .map(|(id, [x, y, z])| json!([id, x, y, z]))
            .collect();
        json!({"birds":birds, "queue":queue, "stir":self.stir,
            "next":[self.falls_at, self.bees_at, self.shore_at, self.song_at]})
    }

    /// `fresh` starts the loops over, since entering, reloading or resuming a
    /// scene ends every sound that was playing.
    pub fn advance(
        &mut self,
        tick: u64,
        here: Point,
        step: bool,
        fresh: bool,
        random: &mut RandomV1,
    ) -> Scene {
        if fresh {
            self.queue.clear();
            (self.falls_at, self.bees_at) = (tick + 1, tick + 2);
            self.shore_at = tick + 60;
            self.song_at = tick + 45;
        }
        self.startle(tick, here, random);
        // Neighbours lift off in sequence. Give each one its own wing beat.
        for bird in &self.birds {
            if bird.flight > 0 && bird.start == tick {
                let [x, y, z] = PERCHES[bird.from];
                self.queue.push((WINGS, [x, y + 0.3, z]));
            }
        }
        if step {
            self.queue.push((STEP, here));
        }
        if tick >= self.song_at {
            self.sing(tick, here, random);
        }
        if tick >= self.shore_at {
            self.lap(here);
            self.shore_at = tick + 170 + u64::from(random.below(130));
        }
        // A late loop would leave a gap, so it goes first.
        if tick >= self.bees_at {
            self.bees_at = tick + BEES_EVERY;
            if away(here, HIVE) < 14. {
                self.queue.insert(0, (BUZZ, HIVE));
            }
        }
        if tick >= self.falls_at {
            self.falls_at = tick + FALLS_EVERY;
            self.queue.insert(0, (WATER, FALLS));
        }
        let near = ((5.5 - away(here, HIVE)) / 3.5).clamp(0., 1.);
        self.stir += (near - self.stir) * 0.02;

        let mut scene = Scene::default();
        if !self.queue.is_empty() {
            let (id, place) = self.queue.remove(0);
            scene.sound = Some(if id == STEP {
                Cue::Step
            } else {
                Cue::At(SOUNDS[id], place)
            });
        }
        self.show(tick, &mut scene);
        scene
    }

    fn startle(&mut self, tick: u64, here: Point, random: &mut RandomV1) {
        let sitting = |bird: &Bird| !bird.flying(tick);
        let close = |bird: &Bird| sitting(bird) && away(PERCHES[bird.to], here) < ALARM;
        let Some(first) = self.birds.iter().find(|b| close(b)).map(|b| PERCHES[b.to]) else {
            return;
        };
        let leaving: Vec<usize> = (0..BIRDS)
            .filter(|&i| {
                let bird = &self.birds[i];
                close(bird) || sitting(bird) && away(PERCHES[bird.to], first) < FLOCK
            })
            .collect();
        for (order, index) in leaving.into_iter().enumerate() {
            let free: Vec<usize> = (0..PERCHES.len())
                .filter(|&p| self.birds.iter().all(|b| b.to != p) && away(PERCHES[p], here) > 6.)
                .collect();
            if free.is_empty() {
                return;
            }
            let from = self.birds[index].to;
            // Prefer an escape heading away from the visitor. A cornered
            // bird can still fly over them to reach an unoccupied perch.
            let [x, _, z] = PERCHES[from];
            let outward: Vec<_> = free
                .iter()
                .copied()
                .filter(|&p| {
                    let [tx, _, tz] = PERCHES[p];
                    (tx - x) * (x - here[0]) + (tz - z) * (z - here[2]) > 0.
                })
                .collect();
            let choices = if outward.is_empty() { &free } else { &outward };
            let to = choices[random.below(choices.len() as u32) as usize];
            self.birds[index] = Bird {
                from,
                to,
                start: tick + 1 + order as u64 * 7,
                flight: (away(PERCHES[from], PERCHES[to]) * 11.) as u64 + 70,
            };
            let [x, y, z] = PERCHES[from];
            if order == 0 {
                self.queue.push((ALERT, [x, y + 0.6, z]));
            }
        }
    }

    /// A perched bird sings, or one hidden in the trees answers from farther away.
    fn sing(&mut self, tick: u64, here: Point, random: &mut RandomV1) {
        let song = FIRST_SONG + random.below(3) as usize;
        let perched: Vec<Point> = self
            .birds
            .iter()
            .filter(|b| !b.flying(tick))
            .map(|b| PERCHES[b.to])
            .collect();
        let place = if !perched.is_empty() && random.below(3) > 0 {
            perched[random.below(perched.len() as u32) as usize]
        } else {
            let turn = random.unit() * TAU;
            [
                here[0] + 7. * libm::cos(turn),
                4.,
                here[2] + 7. * libm::sin(turn),
            ]
        };
        self.queue.push((song, place));
        self.song_at = tick + 100 + u64::from(random.below(210));
    }

    /// Water turns over at the point of the shore closest to the listener.
    fn lap(&mut self, here: Point) {
        let [cx, cz, rx, rz] = POND;
        let (x, z) = ((here[0] - cx) / rx, (here[2] - cz) / rz);
        let reach = (x * x + z * z).sqrt().max(1.);
        let shore = [cx + x / reach * rx, -0.1, cz + z / reach * rz];
        if away(shore, here) < 7. {
            self.queue.push((SHORE, shore));
        }
    }

    fn show(&self, tick: u64, scene: &mut Scene) {
        for (i, bird) in self.birds.iter().enumerate() {
            let id = format!("bird-{i}");
            let airborne = bird.flying(tick) && tick >= bird.start;
            // Two ticks per picture gives a small bird five beats a second.
            let frame = if airborne {
                1 + (tick / 2 + i as u64) % FLIGHT_FRAMES
            } else {
                0
            };
            scene.poses.insert(id.clone(), bird.pose(i, tick));
            scene.frames.push((id, frame as u32));
        }
        let time = tick as f64 / 60.;
        for i in 0..SOARING {
            let id = format!("soaring-{i}");
            let n = i as u64;
            let radius = 9. + 7. * varied(n, 1);
            let speed = 3.2 / radius * if i % 2 == 0 { 1. } else { -1. };
            let turn = varied(n, 2) * TAU + time * speed;
            let (sin, cos) = libm::sincos(turn);
            let height = 9.5 + 4. * varied(n, 3) + libm::sin(time * 0.31 + i as f64) * 0.8;
            // A few beats, then a long glide on spread wings.
            let beat = (tick / 4 + n * 23) % 46;
            let frame = if beat < 2 * FLIGHT_FRAMES {
                1 + beat % FLIGHT_FRAMES
            } else {
                2
            };
            scene.poses.insert(
                id.clone(),
                PoseV1 {
                    position: [2. + radius * cos, height, -7. + radius * 0.8 * sin],
                    yaw: heading(-sin * speed, 0.8 * cos * speed),
                },
            );
            scene.frames.push((id, frame as u32));
        }
        for i in 0..BEES {
            let here = self.bee(i, time);
            let ahead = self.bee(i, time + 0.05);
            scene.poses.insert(
                format!("bee-{i}"),
                PoseV1 {
                    position: here,
                    yaw: heading(ahead[0] - here[0], ahead[2] - here[2]),
                },
            );
        }
    }

    /// Most bees circle the hive. Every sixth one commutes to the flowers.
    fn bee(&self, index: usize, time: f64) -> Point {
        let n = index as u64;
        let wave = |salt: u64, speed: f64| {
            libm::sin(time * speed * (0.75 + varied(n, salt) * 0.5) + varied(n, salt + 50) * TAU)
        };
        let shake = 0.05 + 0.03 * self.stir;
        let jitter = [wave(11, 9.), wave(12, 11.), wave(13, 10.)].map(|v| v * shake);
        let [x, y, z] = HIVE;
        if index % 6 == 5 {
            let trip = (1. - libm::cos(time * 0.5 + varied(n, 3) * TAU)) * 0.5;
            let turn = varied(n, 4) * 1.6 - 0.8;
            let reach = 2.4 * trip;
            return [
                x + reach * libm::cos(turn) + jitter[0],
                y - 1.75 * trip * trip + jitter[1] + 0.05,
                z + reach * libm::sin(turn) + wave(5, 1.3) * 0.25 * trip + jitter[2],
            ];
        }
        let radius = (0.2 + 0.34 * varied(n, 1)) * (1. + 0.9 * self.stir) + wave(6, 1.1) * 0.08;
        let sense = if index % 2 == 0 { 1. } else { -1. };
        let turn =
            varied(n, 2) * TAU + sense * (time * (1.7 + varied(n, 7) * 1.6) + wave(8, 0.9) * 0.8);
        [
            x + radius * libm::cos(turn) + jitter[0],
            y + wave(9, 1.6) * (0.2 + 0.16 * self.stir) + jitter[1],
            z + radius * libm::sin(turn) + jitter[2],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAR: Point = [0., 0.9, 40.];

    fn run(
        life: &mut Wildlife,
        ticks: std::ops::Range<u64>,
        here: Point,
    ) -> Vec<(u64, &'static str)> {
        let mut heard = Vec::new();
        for tick in ticks {
            let scene = life.advance(tick, here, false, tick == 0, &mut RandomV1::new(tick));
            if let Some(Cue::At(asset, _)) = scene.sound {
                heard.push((tick, asset));
            }
        }
        heard
    }

    #[test]
    fn loops_overlap_without_a_gap() {
        let mut life = Wildlife::load(None);
        let heard = run(&mut life, 0..1200, [-1., 0.9, 1.]);
        for (asset, longest) in [("falls-loop", 4 * 60), ("bees-loop", 2 * 60)] {
            let starts: Vec<u64> = heard
                .iter()
                .filter(|(_, a)| *a == asset)
                .map(|(t, _)| *t)
                .collect();
            assert!(starts.len() > 4, "{asset} repeats");
            assert!(
                starts.windows(2).all(|w| w[1] - w[0] < longest),
                "{asset} never stops"
            );
        }
    }

    #[test]
    fn birds_leave_a_visitor_and_land_elsewhere() {
        let mut life = Wildlife::load(None);
        run(&mut life, 0..30, FAR);
        assert!(life.birds.iter().all(|bird| !bird.flying(29)));
        let visitor = [PERCHES[0][0] + 1., 0.9, PERCHES[0][2]];
        let heard = run(&mut life, 30..60, visitor);
        let wings: Vec<_> = heard
            .iter()
            .filter(|(_, asset)| *asset == "bird-wings")
            .map(|(tick, _)| *tick)
            .collect();
        assert_eq!(wings, [31, 38]);
        assert!(PERCHES[life.birds[0].to][0] < PERCHES[0][0]);
        assert!(
            life.birds[0].flying(60) && life.birds[1].flying(60),
            "neighbours leave too"
        );
        run(&mut life, 60..900, visitor);
        for (i, bird) in life.birds.iter().enumerate() {
            let [x, _, z] = bird.pose(i, 899).position;
            assert!(
                away([x, visitor[1], z], visitor) > 3.,
                "bird {i} keeps its distance"
            );
        }
    }

    #[test]
    fn a_flight_joins_both_perches_without_a_jump() {
        let bird = Bird {
            from: 0,
            to: 9,
            start: 10,
            flight: 150,
        };
        let mut last = bird.pose(0, 9).position;
        for tick in 10..=170 {
            let next = bird.pose(0, tick).position;
            assert!(away(last, next) < 0.4, "tick {tick}: {}", away(last, next));
            last = next;
        }
        assert_eq!([last[0], last[2]], [PERCHES[9][0], PERCHES[9][2]]);
    }

    #[test]
    fn state_survives_a_round_trip() {
        let mut life = Wildlife::load(None);
        run(&mut life, 0..200, [0.5, 0.9, 1.]);
        let saved = life.save();
        assert_eq!(Wildlife::load(Some(&saved)).save(), saved);
    }

    #[test]
    fn bees_spread_out_when_someone_comes_close() {
        let spread = |here| {
            let mut life = Wildlife::load(None);
            run(&mut life, 0..400, here);
            (0..BEES).map(|i| away(life.bee(i, 7.), HIVE)).sum::<f64>()
        };
        assert!(spread([-1.6, 0.9, 1.]) > spread(FAR) * 1.2);
    }
}
