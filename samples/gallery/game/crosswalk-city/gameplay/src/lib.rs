//! Crosswalk City: a city whose people and cars all move on their own.
pub mod avoidance;
pub mod cars;
pub mod city;
pub mod people;
pub mod signals;
pub mod simulation;
pub mod store;

use rgine_module_api::{
    CommandV1, CrowdFigureV1, GameModuleV1, LifecycleV1, Map, ModuleErrorV1, PhaseV1,
    PointerPhaseV1, PoseV1, StateV1, TickInputV1, TickOutputV1, Value, export_module, json, math,
};
use signals::Phase;
use simulation::City;

#[derive(Default)]
struct CrosswalkCity;

fn n(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.)
}

fn thousands(number: u64) -> String {
    if number < 1000 {
        number.to_string()
    } else {
        format!("{},{:03}", number / 1000, number % 1000)
    }
}

/// One of the numbers that the scene offers, and whether there is a lower and a
/// higher one.
fn option(state: &Value, name: &str) -> (usize, bool, bool) {
    let options = state["options"][name].as_array();
    let options = options.map(Vec::as_slice).unwrap_or(&[]);
    let last = options.len().saturating_sub(1);
    let level = (state["levels"][name].as_u64().unwrap_or(0) as usize).min(last);
    let number = options.get(level).and_then(Value::as_u64).unwrap_or(0);
    (number as usize, level > 0, level < last)
}

fn choose(state: &mut Value, name: &str, up: bool) {
    let (_, lower, higher) = option(state, name);
    let level = state["levels"][name].as_u64().unwrap_or(0);
    if up && higher {
        state["levels"][name] = json!(level + 1);
    } else if !up && lower {
        state["levels"][name] = json!(level - 1);
    }
}

/// Turn and zoom with the keys, the mouse, a finger or a stick.
fn look(input: &TickInputV1, s: &mut Value, idle: bool) {
    let mut drag = input.controls.look.map(f64::from);
    for pointer in &input.pointers {
        let at = [f64::from(pointer.x), f64::from(pointer.y)];
        if pointer.phase == PointerPhaseV1::Down {
            s["drag"] = json!({"id":pointer.id, "x":at[0], "y":at[1]});
        } else if s["drag"]["id"].as_u64() == Some(pointer.id.into()) {
            if pointer.phase != PointerPhaseV1::Cancel {
                drag[0] += (at[0] - n(&s["drag"]["x"])) * 0.25;
                drag[1] -= (at[1] - n(&s["drag"]["y"])) * 0.25;
                s["drag"]["x"] = json!(at[0]);
                s["drag"]["y"] = json!(at[1]);
            }
            if pointer.phase != PointerPhaseV1::Move {
                s["drag"] = Value::Null;
            }
        }
    }
    let movement = input.controls.movement.map(f64::from);
    let drift = if idle { 0. } else { 0.015 };
    s["turn"] = json!((n(&s["turn"]) + movement[0] * 0.8 - drag[0] + drift).rem_euclid(360.));
    s["zoom"] = json!((n(&s["zoom"]) - movement[1] * 0.02 - drag[1] * 0.01).clamp(-1., 1.));
}

fn draw(city: &City, s: &Value, out: &mut TickOutputV1) -> Result<(), ModuleErrorV1> {
    let figures = city.people.iter().map(|person| {
        let [x, z] = person.at;
        CrowdFigureV1 {
            position: [x, city::ground(person.at), z],
            yaw: person.yaw,
            cycle: person.cycle,
        }
    });
    out.request(CommandV1::CrowdFigures {
        crowd: "people".into(),
        figures: figures.collect(),
    })?;
    let pose = |[x, z]: [f32; 2], y: f64, yaw: f32| PoseV1 {
        position: [x.into(), y, z.into()],
        yaw: yaw.into(),
    };
    let mut poses = Map::new();
    for (index, car) in city.cars.iter().enumerate() {
        let place = car.place();
        poses.insert(format!("car-{index}"), pose(place.at, 0., place.yaw));
    }
    for number in 0..city::SIGNALS {
        let (at, yaw) = city::signal(number);
        let entity = format!("signal-{number}");
        poses.insert(entity.clone(), pose(at, 0.12, yaw));
        // The mesh frames: red, amber, green, and red with the people's green.
        let index = match (city.signals[number / 4].phase, number % 4 < 2) {
            (Phase::Street, true) | (Phase::Avenue, false) => 2,
            (Phase::StreetClears, true) | (Phase::AvenueClears, false) => 1,
            (Phase::Walk, _) => 3,
            _ => 0,
        };
        out.request(CommandV1::Frame { entity, index })?;
    }
    out.request(CommandV1::Poses(poses))?;
    let angle = (45. + n(&s["turn"])).to_radians();
    let zoom = n(&s["zoom"]);
    let (reach, high) = (36. + zoom * 17., 31. + zoom * 17.);
    out.request(CommandV1::Camera([
        math::sin(angle) * reach,
        high,
        math::cos(angle) * reach,
        -angle.to_degrees(),
        -math::atan(high / reach).to_degrees() + 2.,
    ]))
}

impl GameModuleV1 for CrosswalkCity {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut s = state.into_value();
        if input.action("Escape") {
            let state = json!({"saves":s["saves"]});
            let mut out = TickOutputV1::state(state.clone());
            out.request(CommandV1::SceneState(state))?;
            out.request(CommandV1::Transition("menu".into()))?;
            return Ok(out);
        }
        let enter = input.phase == PhaseV1::Enter;
        if enter {
            // Records of the other games pass through untouched.
            let shared = input.scene_state.as_ref().and_then(|v| v.get("saves"));
            let saves = shared.or_else(|| s.get("saves")).cloned();
            s = json!({"saves":saves.unwrap_or_else(|| json!({})), "levels":{},
                "turn":0., "zoom":0., "drag":null, "paused":false});
        }
        if let Some(data) = &input.data {
            s["options"] = json!({"people":data["people"], "cars":data["cars"]});
            if enter {
                s["levels"] = data["start"].clone();
            }
        }
        for (action, name, up) in [
            ("1", "people", false),
            ("2", "people", true),
            ("3", "cars", false),
            ("4", "cars", true),
        ] {
            // The menu opens this scene with a number, too.
            if !enter && input.action(action) {
                choose(&mut s, name, up);
            }
        }
        if !enter && (input.action("pause") || input.action("p")) {
            s["paused"] = json!(s["paused"] != true);
        }
        let ((people, ..), (cars, ..)) = (option(&s, "people"), option(&s, "cars"));
        let mut city = if enter {
            City::new(people, cars, input.seed)
        } else {
            City::load(&s["city"])
        };
        let run = input.phase == PhaseV1::Step
            && s["paused"] != true
            && input.lifecycle != Some(LifecycleV1::Suspend);
        if run {
            city.step(people, cars);
        }
        look(&input, &mut s, !run);
        // The HUD gets the numbers. Only the module needs the agents.
        let mut hud = json!({"saves":s["saves"], "paused":s["paused"], "turn":s["turn"],
            "zoom":s["zoom"], "clock":city.clock, "walking":city.people.len(),
            "driving":city.cars.len(),
            "pauseLabel":if s["paused"] == true { "Resume" } else { "Pause" }});
        for (name, text, less, more) in [
            ("people", "peopleText", "fewerPeople", "morePeople"),
            ("cars", "carsText", "fewerCars", "moreCars"),
        ] {
            let (number, lower, higher) = option(&s, name);
            hud[name] = json!(number);
            hud[text] = json!(thousands(number as u64));
            hud[less] = json!(lower);
            hud[more] = json!(higher);
        }
        // Parked cars of the pool stay out of sight.
        let most = s["options"]["cars"].as_array().and_then(|all| all.last());
        let parked = city.cars.len()..most.and_then(Value::as_u64).unwrap_or(0) as usize;
        hud["hidden"] = parked
            .map(|index| (format!("car-{index}"), json!(true)))
            .collect();
        s["city"] = city.save();
        let mut out = TickOutputV1::state(s.clone());
        out.request(CommandV1::SceneState(hud))?;
        draw(&city, &s, &mut out)?;
        Ok(out)
    }

    /// Version 1 was a game about running the lights. A city starts afresh.
    fn migrate(&self, _: u32, _: StateV1) -> Result<StateV1, ModuleErrorV1> {
        Ok(StateV1::default())
    }
}

export_module!("gallery-crosswalk-city", state_version = 2, CrosswalkCity);
