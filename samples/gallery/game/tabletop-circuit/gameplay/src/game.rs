//! Setting up a match, and the race itself.
use crate::car::{Car, DRIVERS, Driver, Event, LANES, TOP, frame, point, track};
use crate::state::{Field, record};
use crate::tracks::TRACKS;
use rgine_module_api::{
    CameraFitV1, CommandV1, Map, ModuleErrorV1, PhaseV1, PointerPhaseV1, PoseV1, RandomV1,
    TickInputV1, TickOutputV1, Value, json, math,
};

pub const RECORD: &str = "tabletop_circuit";
const LAPS: [i64; 5] = [3, 5, 8, 12, 15];
const SKILLS: [&str; 3] = ["Easy", "Normal", "Hard"];
/// Keys that can join. The others move, pause, or belong to the page.
const KEYS: &str = "bfghijklmnoqtuvxyz";
const TEXTS: [&str; 4] = [
    "One hill and two hairpins around the toys. A good first race.",
    "A figure of eight. The bridge is fast, the way down is faster.",
    "Hold the button through the loop, or gravity takes your car.",
    "The longest track. Hairpins between the pancakes and the mugs.",
];
/// Ticks between the lights, and after the winner before the others must stop.
const LIGHT: i64 = 48;
const LAST_CALL: i64 = 720;

record! {
    Game {
        saves: Value,
        track: i64,
        laps: i64,
        skill: i64,
        /// `off`, `cpu`, `tap` for the screen, `jump` for Space, or a letter.
        seats: Vec<String>,
        /// Whether somebody has chosen a key, so that the first one replaces Space.
        chosen: bool,
        cars: Vec<Car>,
        clock: i64,
        /// `setup`, `lights`, `race` or `done`.
        phase: String,
        since: i64,
        paused: bool,
        close: bool,
        /// Center and size of what the closer camera shows.
        focus: Vec<f64>,
        wait: i64,
        fingers: Vec<i64>,
        order: Vec<i64>,
        fastest: bool,
    }
}

/// What a tick asks of the engine besides the picture.
#[derive(Default)]
pub struct Wishes {
    pub go: Option<String>,
    pub save: bool,
    sounds: Vec<(i64, &'static str)>,
}

impl Wishes {
    fn sound(&mut self, weight: i64, name: &'static str) {
        self.sounds.push((weight, name));
    }

    /// The engine plays one sound per tick, so the most important one wins.
    pub fn loudest(&self) -> Option<&'static str> {
        let best = self.sounds.iter().max_by_key(|(weight, _)| *weight);
        best.map(|(_, name)| *name)
    }
}

fn clock_text(ticks: i64) -> String {
    let hundredths = ticks * 100 / 60;
    let (minutes, rest) = (hundredths / 6000, hundredths % 6000);
    if minutes > 0 {
        format!("{minutes}:{:02}.{:02}", rest / 100, rest % 100)
    } else {
        format!("{}.{:02}", rest / 100, rest % 100)
    }
}

fn ordinal(place: usize) -> &'static str {
    ["1st", "2nd", "3rd", "4th"][place.min(3)]
}

fn key_text(seat: &str) -> String {
    match seat {
        "jump" => "Space".into(),
        "tap" => "Touch".into(),
        letter => letter.to_uppercase(),
    }
}

fn human(seat: &str) -> bool {
    !matches!(seat, "" | "off" | "cpu")
}

impl Game {
    pub fn open(&mut self, scene: &str, saves: Value) {
        self.saves = saves;
        if self.seats.len() != 4 {
            let record = self.saves[RECORD].clone();
            let pick = |name: &str, last: usize, or: i64| {
                let value = record[name].as_i64().unwrap_or(or);
                value.clamp(0, last as i64)
            };
            self.track = pick("track", TRACKS.len() - 1, 0);
            self.laps = pick("laps", LAPS.len() - 1, 1);
            self.skill = pick("skill", SKILLS.len() - 1, 0);
            self.seats = ["jump", "cpu", "cpu", "cpu"].map(str::to_owned).into();
        }
        let race = scene
            .strip_prefix("racers-")
            .and_then(|n| n.parse::<i64>().ok());
        if let Some(number) = race {
            self.track = (number - 1).clamp(0, TRACKS.len() as i64 - 1);
        }
        self.phase = if race.is_some() { "lights" } else { "setup" }.into();
        self.line_up();
    }

    /// Everybody back to the start line.
    fn line_up(&mut self) {
        self.cars = vec![Car::default(); 4];
        self.clock = 0;
        self.since = 0;
        self.paused = false;
        self.fingers.clear();
        self.focus.clear();
        self.fastest = false;
        self.order = (0..4).filter(|&seat| self.present(seat)).collect();
        if self.phase == "setup" {
            // The picture behind the menu starts with a field that is already spread out.
            for (index, car) in self.cars.iter_mut().enumerate() {
                car.at = 3. + index as f64 * 5.;
                car.speed = 10.;
            }
        }
    }

    fn enter(&mut self, phase: &str) {
        self.phase = phase.into();
        self.since = self.clock;
    }

    fn present(&self, seat: i64) -> bool {
        self.phase == "setup" || self.seats[seat as usize] != "off"
    }

    fn humans(&self) -> Vec<usize> {
        (0..4).filter(|&i| human(&self.seats[i])).collect()
    }

    pub fn step(&mut self, input: &TickInputV1, random: &mut RandomV1, out: &mut Wishes) {
        self.wait = (self.wait - 1).max(0);
        if self.phase == "setup" {
            self.clock += 1;
            self.setup(input, out);
            self.drive(input, random, &mut Wishes::default());
            return;
        }
        if input.action("Escape") {
            out.go = Some("racers".into());
            return;
        }
        if input.action("restart") {
            self.enter("lights");
            self.line_up();
            return;
        }
        if input.action("camera") || input.action("c") {
            self.close = !self.close;
        }
        if self.phase == "done" {
            if input.action("next") || (input.action("start") && self.clock > self.since + 40) {
                self.track = (self.track + 1) % TRACKS.len() as i64;
                out.go = Some(format!("racers-{}", self.track + 1));
                return;
            }
        } else if input.action("pause") || input.action("p") {
            self.paused = !self.paused;
            out.sound(3, "turn");
        }
        self.fingers(input);
        if self.paused {
            return;
        }
        self.clock += 1;
        if self.phase == "lights" {
            match self.clock {
                t if t == LIGHT || t == 2 * LIGHT || t == 3 * LIGHT => out.sound(5, "count-in"),
                t if t == 4 * LIGHT => {
                    out.sound(9, "race-start");
                    self.enter("race");
                    for car in &mut self.cars {
                        car.began = self.clock;
                    }
                }
                _ => {}
            }
            return;
        }
        self.drive(input, random, out);
        if self.phase == "race" {
            self.judge(out);
        }
    }

    /// With one person at the table the whole screen is the button.
    fn fingers(&mut self, input: &TickInputV1) {
        for pointer in &input.pointers {
            let id = i64::from(pointer.id);
            match pointer.phase {
                PointerPhaseV1::Down if !self.fingers.contains(&id) => self.fingers.push(id),
                PointerPhaseV1::Up | PointerPhaseV1::Cancel => self.fingers.retain(|&f| f != id),
                _ => {}
            }
        }
    }

    fn pressed(&self, input: &TickInputV1, seat: usize) -> bool {
        let name = &self.seats[seat];
        let pedal = format!("gas_{}", seat + 1);
        let alone = self.humans() == [seat];
        input.held(name)
            || input.action(name)
            || input.held(&pedal)
            || input.action(&pedal)
            || (alone && !self.fingers.is_empty())
            || (alone && input.controls.movement[1] > 0.5)
    }

    fn drive(&mut self, input: &TickInputV1, random: &mut RandomV1, out: &mut Wishes) {
        let track = track(self.track);
        let over = self.phase == "done";
        for seat in 0..4 {
            if !self.present(seat as i64) {
                continue;
            }
            let person = self.phase != "setup" && human(&self.seats[seat]);
            let press = person && self.pressed(input, seat);
            let driver = match self.phase.as_str() {
                "setup" => Driver {
                    nerve: 0.9 - seat as f64 * 0.03,
                    ..DRIVERS[1]
                },
                _ => DRIVERS[self.skill.clamp(0, 2) as usize],
            };
            let clock = self.clock;
            let car = &mut self.cars[seat];
            car.gas = if over || car.finish > 0 {
                // After the flag every car rolls home.
                false
            } else if person {
                press
            } else {
                car.decide(track, driver, random)
            };
            if car.finish > 0 && car.speed < 5. {
                car.speed = 0.;
                continue;
            }
            match car.step(track, LANES[seat], clock) {
                Event::Slides if person => out.sound(4, "skid"),
                Event::Leaves => out.sound(if person { 8 } else { 6 }, "boom"),
                Event::Lap if self.phase == "race" => {
                    if car.laps == LAPS[self.laps as usize] && car.finish == 0 {
                        car.finish = clock;
                        out.sound(9, "clear");
                    } else if person {
                        out.sound(7, "lap");
                    }
                }
                _ => {}
            }
        }
        let cars = &self.cars;
        let key = |seat: i64| {
            let car = &cars[seat as usize];
            let end = if car.finish > 0 { car.finish } else { i64::MAX };
            (end, -car.progress(track))
        };
        self.order.sort_by(|&a, &b| {
            let (a, b) = (key(a), key(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
    }

    /// The race ends when every person is home, or some time after the winner.
    fn judge(&mut self, out: &mut Wishes) {
        let ends: Vec<i64> = self
            .order
            .iter()
            .map(|&s| self.cars[s as usize].finish)
            .collect();
        let first = ends.iter().copied().filter(|&end| end > 0).min();
        let people = self.humans();
        let home = |seats: &[usize]| seats.iter().all(|&s| self.cars[s].finish > 0);
        let all: Vec<usize> = self.order.iter().map(|&s| s as usize).collect();
        let done = home(if people.is_empty() { &all } else { &people });
        let late = first.is_some_and(|end| self.clock > end + LAST_CALL);
        if !(done && first.is_some() || late) {
            return;
        }
        let laps = people.iter().map(|&s| self.cars[s].best);
        let best = laps.filter(|&time| time > 0).min().unwrap_or(0);
        let old = self.record_lap();
        self.fastest = best > 0 && (old == 0 || best < old);
        let mut bests: Vec<i64> = Vec::read(&self.saves[RECORD]["best"]);
        bests.resize(TRACKS.len(), 0);
        if self.fastest {
            bests[self.track as usize] = best;
        }
        self.remember(bests);
        out.save = true;
        self.enter("done");
    }

    fn record_lap(&self) -> i64 {
        i64::read(&self.saves[RECORD]["best"][self.track as usize])
    }

    fn remember(&mut self, best: Vec<i64>) {
        self.saves[RECORD] = json!({"version":1, "best":best, "track":self.track,
            "laps":self.laps, "skill":self.skill});
    }

    fn setup(&mut self, input: &TickInputV1, out: &mut Wishes) {
        if input.action("Escape") {
            out.go = Some("menu".into());
            return;
        }
        let last = TRACKS.len() as i64;
        let before = self.track;
        let [x, y] = input.controls.movement;
        if x.abs() < 0.5 && y.abs() < 0.5 {
            self.wait = 0;
        } else if self.wait == 0 {
            self.wait = 16;
            if x.abs() >= y.abs() {
                self.track += if x > 0. { 1 } else { -1 };
            } else {
                self.change_laps(if y > 0. { 1 } else { -1 }, out);
            }
        }
        self.track += i64::from(input.action("level_next")) - i64::from(input.action("level_prev"));
        self.track = self.track.rem_euclid(last);
        for number in 0..last {
            if input.action(&(number + 1).to_string()) {
                self.track = number;
            }
        }
        if self.track != before {
            self.line_up();
            out.sound(3, "turn");
        }
        if input.action("laps_less") {
            self.change_laps(-1, out);
        }
        if input.action("laps_more") {
            self.change_laps(1, out);
        }
        if input.action("skill") {
            self.skill = (self.skill + 1) % SKILLS.len() as i64;
            out.sound(3, "pop");
        }
        for seat in 0..4 {
            if input.action(&format!("seat_{}", seat + 1)) {
                let next = match self.seats[seat].as_str() {
                    "cpu" => "tap",
                    "tap" => "off",
                    _ => "cpu",
                };
                self.seats[seat] = next.into();
                self.chosen = true;
                out.sound(3, "pop");
            }
        }
        for name in &input.controls.actions {
            if name == "jump" || (name.len() == 1 && KEYS.contains(name.as_str())) {
                self.join(name);
                out.sound(3, "pop");
            }
        }
        if input.action("start") {
            let best = Vec::read(&self.saves[RECORD]["best"]);
            self.remember(best);
            out.save = true;
            out.sound(5, "rev");
            out.go = Some(format!("racers-{}", self.track + 1));
        }
    }

    fn change_laps(&mut self, by: i64, out: &mut Wishes) {
        self.laps = (self.laps + by).clamp(0, LAPS.len() as i64 - 1);
        out.sound(3, "pop");
    }

    /// Press a key to take a place, and again to give it back to the computer.
    fn join(&mut self, name: &str) {
        let mine = self.seats.iter().position(|seat| seat == name);
        if !self.chosen {
            self.chosen = true;
            self.seats[0] = name.into();
        } else if let Some(seat) = mine {
            self.seats[seat] = "cpu".into();
        } else if let Some(seat) = self.seats.iter().position(|seat| !human(seat)) {
            self.seats[seat] = name.into();
        }
    }

    // The picture.

    pub fn hud(&self) -> Value {
        let track_now = track(self.track);
        let laps = LAPS[self.laps.clamp(0, LAPS.len() as i64 - 1) as usize];
        let record = self.record_lap();
        let mut hud = json!({"saves":self.saves, "phase":self.phase, "track":self.track,
            "trackName":track_now.name, "trackText":TEXTS[self.track as usize],
            "lapsText":laps.to_string(), "fewer":self.laps > 0, "more":self.laps < LAPS.len() as i64 - 1,
            "skillText":SKILLS[self.skill as usize], "hasRecord":record > 0,
            "recordText":clock_text(record), "paused":self.paused, "clock":self.clock,
            "startText":if self.humans().is_empty() { "Watch" } else { "Start race" },
            "seats":self.seats, "racing":matches!(self.phase.as_str(), "lights" | "race"),
            "done":self.phase == "done", "newRecord":self.fastest && self.phase == "done",
            "pauseText":if self.paused { "Resume" } else { "Pause" },
            "cameraText":if self.close { "Whole track" } else { "Closer" }});
        for number in 0..TRACKS.len() {
            hud[format!("track{}", number + 1)] = json!(self.track == number as i64);
        }
        let light = match self.phase.as_str() {
            "lights" => ["", "3", "2", "1"][(self.clock / LIGHT).clamp(0, 3) as usize],
            "race" if self.clock < self.since + 45 => "GO!",
            _ => "",
        };
        hud["light"] = json!(light);
        hud["showLight"] = json!(!light.is_empty() && !self.paused);
        let mut hidden = json!({});
        for seat in 0..4 {
            let (name, car) = (&self.seats[seat], &self.cars[seat]);
            let n = seat + 1;
            let title = if human(name) {
                format!("P{n}")
            } else {
                "CPU".into()
            };
            hud[format!("human{n}")] = json!(human(name));
            hud[format!("cpu{n}")] = json!(name == "cpu");
            hud[format!("off{n}")] = json!(name == "off");
            hud[format!("on{n}")] = json!(name != "off");
            hud[format!("name{n}")] = json!(title);
            hud[format!("key{n}")] = json!(key_text(name));
            let place = self.order.iter().position(|&s| s == seat as i64);
            hud[format!("place{n}")] = json!(place.map_or("", ordinal));
            hud[format!("lap{n}")] = json!(if car.finish > 0 {
                "Finished".to_owned()
            } else {
                format!("Lap {}/{laps}", (car.laps + 1).min(laps))
            });
            hud[format!("out{n}")] = json!(!car.racing());
            hud[format!("slide{n}")] = json!(car.racing() && car.slip > 0.);
            let bars = (car.speed / TOP * 10.).ceil() as i64;
            for bar in 1..=10 {
                hud[format!("s{n}_{bar}")] = json!(car.racing() && bars >= bar);
            }
            hidden[format!("car-{seat}")] = json!(!self.present(seat as i64) || !car.visible());
            // One row of the results.
            let row = self.order.get(seat).map(|&s| s as usize);
            hud[format!("row{n}")] = json!(row.is_some());
            if let Some(who) = row {
                let car = &self.cars[who];
                let name = if human(&self.seats[who]) {
                    format!("Player {}", who + 1)
                } else {
                    "Computer".into()
                };
                hud[format!("rowName{n}")] = json!(name);
                for color in 0..4 {
                    hud[format!("row{n}color{}", color + 1)] = json!(color == who);
                }
                hud[format!("rowTime{n}")] = json!(if car.finish > 0 {
                    clock_text(car.finish - 4 * LIGHT)
                } else {
                    "Not home".into()
                });
                hud[format!("rowBest{n}")] = json!(if car.best > 0 {
                    clock_text(car.best)
                } else {
                    "–".into()
                });
            }
        }
        let winner = self.order.first().map(|&seat| seat as usize);
        hud["winnerText"] = json!(match winner {
            Some(seat) if human(&self.seats[seat]) => format!("Player {} wins!", seat + 1),
            _ => "The computer wins!".into(),
        });
        if self.phase == "setup" {
            for number in 0..TRACKS.len() {
                let away = self.track != number as i64;
                hidden[format!("track-{}", number + 1)] = json!(away);
                hidden[format!("set-{}", number + 1)] = json!(away);
            }
        }
        hud["hidden"] = hidden;
        hud
    }

    pub fn draw(
        &mut self,
        input: &TickInputV1,
        out: &mut TickOutputV1,
    ) -> Result<(), ModuleErrorV1> {
        let track = track(self.track);
        let mut poses = Map::new();
        for (seat, car) in self.cars.iter().enumerate() {
            let entity = format!("car-{seat}");
            let (position, yaw, pitch) = car.pose(track, LANES[seat]);
            poses.insert(entity.clone(), PoseV1 { position, yaw });
            let index = frame(pitch);
            out.request(CommandV1::Frame { entity, index })?;
        }
        out.request(CommandV1::Poses(poses))?;
        // A phone in portrait looks along the track instead of across it.
        let tall = input.viewport[1] > input.viewport[0];
        let sway = if self.phase == "setup" {
            math::sin(self.clock as f64 * 0.006) * 7.
        } else {
            0.
        };
        let yaw = if tall { 90. } else { 0. } + sway;
        let pitch = if self.phase == "setup" { -50. } else { -57. };
        let volume = self.view(input.phase == PhaseV1::Enter);
        let [center, _] = volume;
        out.request(CommandV1::Camera([
            f64::from(center[0]),
            60.,
            f64::from(center[2]) + 40.,
            yaw,
            pitch,
        ]))?;
        out.request(CommandV1::FitCamera {
            camera: "main".into(),
            fit: CameraFitV1 {
                volume: Some(volume),
                rect: None,
            },
        })
    }

    /// The box that the camera shows: the whole track, or the people's cars.
    fn view(&mut self, now: bool) -> [[f32; 3]; 2] {
        let track = track(self.track);
        let mut goal: Vec<f64> = track
            .area
            .as_flattened()
            .iter()
            .map(|&v| v.into())
            .collect();
        if self.close && self.phase != "setup" {
            let people = self.humans();
            let lead = self.order.first().map_or(0, |&seat| seat as usize);
            let seats = if people.is_empty() {
                vec![lead]
            } else {
                people
            };
            let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
            for seat in seats {
                let car = &self.cars[seat];
                // Look a little ahead of each car.
                for ahead in [0., 5.] {
                    let at = point(track, car.at + ahead).position;
                    for axis in 0..3 {
                        low[axis] = low[axis].min(at[axis]);
                        high[axis] = high[axis].max(at[axis]);
                    }
                }
            }
            for axis in 0..3 {
                let room = [13., 1., 11.][axis];
                goal[axis] = (low[axis] + high[axis]) / 2.;
                goal[axis + 3] = high[axis] - low[axis] + room;
            }
        }
        if self.focus.len() != 6 || now {
            self.focus = goal;
        } else {
            for (value, goal) in self.focus.iter_mut().zip(goal) {
                *value += (goal - *value) * 0.07;
            }
        }
        let f: Vec<f32> = self.focus.iter().map(|&v| v as f32).collect();
        [[f[0], f[1], f[2]], [f[3], f[4], f[5]]]
    }
}
