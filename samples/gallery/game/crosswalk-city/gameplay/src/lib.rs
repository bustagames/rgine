use std::collections::BTreeMap;

use rgine_module_api::{
    CommandV1, CrowdControlV1, GameModuleV1, LifecycleV1, ModuleErrorV1, PhaseV1, PointerPhaseV1,
    PoseV1, StateV1, TickInputV1, TickOutputV1, Value, export_module, json, math,
};

#[derive(Default)]
struct CrosswalkCity;

fn n(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}
fn i(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}
fn yes(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn seq(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn name(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn half(kind: &str) -> f64 {
    if kind == "bus" {
        5.
    } else if kind == "ambulance" {
        2.6
    } else {
        2.1
    }
}
fn seats(kind: &str) -> i64 {
    if kind == "bus" { 30 } else { 2 }
}
fn thousands(number: i64) -> String {
    if number < 1000 {
        number.to_string()
    } else {
        format!("{},{:03}", number / 1000, number % 1000)
    }
}
fn place(lane: usize, at: f64, y: f64) -> [f64; 4] {
    let sides = [3., -3., -3., 3.];
    let ways = [-1., 1., -1., 1.];
    let yaws = [0., 180., -90., 90.];
    let along = at * ways[lane];
    if lane < 2 {
        [sides[lane], y, along, yaws[lane]]
    } else {
        [along, y, sides[lane], yaws[lane]]
    }
}
fn fresh(saves: Value, record: Value, level: Value) -> Value {
    json!({"saves":saves,"record":record,"level":level,"ready":true,"paused":false,
        "over":false,"won":false,"turn":0.,"zoom":0.,"drag":null,"clock":0,"since":0,
        "roads":[[],[],[],[]],"sent":[0,0,0,0],"busy":[],"open":0,"want":0,"walk":0,
        "crossings":0,"walked":0.,"waiting":20.,"mood":[0.,0.,0.],"complaints":0,
        "moved":0,"notice":"","noticeEnd":0,"stars":0,"newBest":false})
}
fn notify(s: &mut Value, text: impl Into<String>) {
    s["notice"] = json!(text.into());
    s["noticeEnd"] = json!(i(&s["clock"]) + 150);
}
fn complain(s: &mut Value, text: &str) {
    s["complaints"] = json!(i(&s["complaints"]) + 1);
    notify(s, text);
    s["sound"] = json!("oops");
}
fn finish(s: &mut Value, won: bool) {
    s["over"] = json!(true);
    s["won"] = json!(won);
    s["sound"] = json!(if won { "awaken" } else { "oops" });
    if !won {
        return;
    }
    let shift = i(&s["level"]["shift"]) as usize;
    s["stars"] = json!(3 - i(&s["complaints"]));
    s["newBest"] = json!(i(&s["moved"]) > i(&s["record"]["best"][shift]));
    s["record"]["best"][shift] = json!(i(&s["record"]["best"][shift]).max(i(&s["moved"])));
    s["record"]["stars"][shift] = json!(i(&s["record"]["stars"][shift]).max(i(&s["stars"])));
    s["saves"]["crosswalk_city"] = s["record"].clone();
}
fn restart(s: &mut Value) {
    let turn = s["turn"].clone();
    let zoom = s["zoom"].clone();
    let arrivals = s["arrivals"].clone();
    let pool = s["pool"].clone();
    *s = fresh(s["saves"].clone(), s["record"].clone(), s["level"].clone());
    s["arrivals"] = arrivals;
    s["pool"] = pool;
    s["turn"] = turn;
    s["zoom"] = zoom;
    s["ready"] = json!(false);
    s["sound"] = json!("whistle");
}
fn drive(s: &mut Value, lane: usize, green: bool) -> bool {
    let mut cars = s["roads"][lane].clone();
    let next = i(&s["sent"][lane]) as usize;
    if next < seq(&s["arrivals"][lane]).len() && i(&s["since"]) >= i(&s["arrivals"][lane][next][0])
    {
        let kind = name(&s["arrivals"][lane][next][1]).to_owned();
        let room = if seq(&cars).is_empty() {
            99.
        } else {
            let last = &cars[seq(&cars).len() - 1];
            n(&last["at"]) + 66. - half(name(&last["kind"])) - half(&kind) - 1.6
        };
        if room > 0. {
            let busy_items = s["busy"].clone();
            let busy = seq(&busy_items);
            let available = |item: &&Value| !busy.iter().any(|id| id == &item["id"]);
            let pool_items = s["pool"].clone();
            let pool = seq(&pool_items);
            let slot = pool
                .iter()
                .find(|item| name(&item["kind"]) == kind && available(item))
                .or_else(|| {
                    pool.iter()
                        .find(|item| name(&item["kind"]).starts_with("car") && available(item))
                });
            if let Some(chosen) = slot {
                s["busy"]
                    .as_array_mut()
                    .expect("busy")
                    .push(chosen["id"].clone());
                cars.as_array_mut()
                    .expect("cars")
                    .push(json!({"id":chosen["id"],"kind":chosen["kind"],
                    "at":-66.,"speed":(room*0.035).min(0.17),"held":0}));
                s["sent"][lane] = json!(next + 1);
            }
        }
    }
    let mut inside = false;
    let mut ahead: f64 = 999.;
    let mut held = 0;
    for index in 0..seq(&cars).len() {
        let mut car = cars[index].clone();
        let kind = name(&car["kind"]).to_owned();
        let size = half(&kind);
        let mut free = ahead - size - 1.6 - n(&car["at"]);
        let line = -10.8 - size - n(&car["at"]);
        if !green && line > -0.6 {
            free = free.min(line);
        }
        let goal = (if kind == "ambulance" {
            0.24_f64
        } else {
            0.17_f64
        })
        .min(free * 0.035)
        .max(0.);
        car["speed"] = json!(n(&car["speed"]) + (goal - n(&car["speed"])).clamp(-0.014, 0.004));
        if free < 0.05 {
            car["speed"] = json!(0.);
        }
        let before = n(&car["at"]);
        car["at"] = json!(n(&car["at"]) + n(&car["speed"]));
        if before < 0. && n(&car["at"]) >= 0. {
            s["moved"] = json!(i(&s["moved"]) + seats(&kind));
            if kind == "ambulance" {
                notify(s, "The ambulance is through");
                s["moved"] = json!(i(&s["moved"]) + 50);
                s["sound"] = json!("coin-sound");
            }
        }
        if line <= -0.6 && n(&car["at"]) - size < 10. {
            inside = true;
        }
        if line > -0.6 && n(&car["speed"]) < 0.03 {
            car["held"] = json!(i(&car["held"]) + 1);
            held += if kind == "bus" { 2 } else { 1 };
            if kind == "ambulance" && i(&car["held"]) == 480 {
                complain(s, "The ambulance is stuck!");
            }
        }
        ahead = n(&car["at"]) - size;
        cars[index] = car;
    }
    if !seq(&cars).is_empty() && n(&cars[0]["at"]) > 66. {
        let gone = cars.as_array_mut().expect("cars").remove(0)["id"].clone();
        s["busy"]
            .as_array_mut()
            .expect("busy")
            .retain(|id| id != &gone);
    }
    s["roads"][lane] = cars;
    let road = lane / 2;
    s["mood"][road] = json!(n(&s["mood"][road]) + held as f64 * 0.0118);
    inside
}

fn step(s: &mut Value) {
    s["clock"] = json!(i(&s["clock"]) + 1);
    s["since"] = json!(i(&s["since"]) + 1);
    let level = s["level"].clone();
    if i(&s["walk"]) > 0 {
        s["walk"] = json!(i(&s["walk"]) - 1);
        s["walked"] = json!((i(&s["crossings"]) * 600) as f64 + (375 - i(&s["walk"])) as f64 * 1.6);
        if i(&s["walk"]) == 0 {
            s["crossings"] = json!(i(&s["crossings"]) + 1);
            s["moved"] = json!(i(&s["moved"]) + n(&s["waiting"]) as i64);
            s["waiting"] = json!(0.);
            s["open"] = json!(-1);
            if i(&s["want"]) == 2 {
                s["want"] = json!(-1);
            }
        }
    }
    let mut inside = false;
    for lane in 0..4 {
        if drive(s, lane, i(&s["open"]) == lane as i64 / 2) {
            inside = true;
        }
    }
    if i(&s["open"]) != i(&s["want"]) && i(&s["walk"]) == 0 {
        if i(&s["open"]) >= 0 && i(&s["open"]) < 2 {
            s["open"] = json!(-1);
        } else if !inside {
            s["open"] = s["want"].clone();
            if i(&s["open"]) == 2 {
                s["walk"] = json!(375);
            }
            if s["sound"].is_null() {
                s["sound"] = json!("relay");
            }
        }
    }
    let share = i(&s["since"]) as f64 / i(&level["length"]) as f64;
    if i(&s["walk"]) == 0 {
        s["waiting"] =
            json!((n(&s["waiting"]) + n(&level["people"]) * (0.055 + 0.04 * share)).min(192.));
        s["mood"][2] = json!(n(&s["mood"][2]) + n(&s["waiting"]) * 0.00062);
    } else {
        s["mood"][2] = json!((n(&s["mood"][2]) - 0.4).max(0.));
    }
    if i(&s["open"]) == 0 || i(&s["open"]) == 1 {
        let open = i(&s["open"]) as usize;
        s["mood"][open] = json!((n(&s["mood"][open]) - 0.3).max(0.));
    }
    for index in 0..3 {
        if n(&s["mood"][index]) < 100. {
            continue;
        }
        s["mood"][index] = json!(45.);
        complain(
            s,
            [
                "Harbor Street waited too long",
                "Garden Avenue waited too long",
                "The people waited too long",
            ][index],
        );
    }
    for lane in 0..4 {
        let cars = s["roads"][lane].clone();
        for car in seq(&cars) {
            if name(&car["kind"]) == "ambulance"
                && n(&car["at"]) < 0.
                && i(&s["clock"]) > i(&s["noticeEnd"])
                && s["sound"].is_null()
            {
                notify(
                    s,
                    format!(
                        "Ambulance on {}",
                        ["Harbor Street", "Garden Avenue"][lane / 2]
                    ),
                );
                s["sound"] = json!("siren");
            }
        }
    }
    let tense = n(&s["mood"][0]).max(n(&s["mood"][1]));
    if s["sound"].is_null() && tense > 60. && i(&s["clock"]) % 210 == 0 {
        s["sound"] = json!("horn");
    }
    if i(&s["complaints"]) >= 3 {
        finish(s, false);
    } else if i(&s["since"]) >= i(&level["length"]) {
        finish(s, true);
    }
}

fn transition(scene: &str, state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    let mut out = TickOutputV1::state(state.clone());
    out.request(CommandV1::SceneState(state))?;
    out.request(CommandV1::Transition(scene.into()))?;
    Ok(out)
}

impl GameModuleV1 for CrosswalkCity {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut s = state.into_value();
        if input.action("Escape") {
            return transition("menu", json!({"saves":s["saves"]}));
        }
        if input.phase == PhaseV1::Enter {
            let saves = input
                .scene_state
                .as_ref()
                .and_then(|v| v.get("saves"))
                .cloned()
                .or_else(|| s.get("saves").cloned())
                .unwrap_or_else(|| json!({}));
            let record = if saves["crosswalk_city"].is_null() {
                json!({"version":1,"best":[0,0,0],"stars":[0,0,0]})
            } else {
                if i(&saves["crosswalk_city"]["version"]) != 1 {
                    return Err(ModuleErrorV1::new(
                        "save-version",
                        "Unsupported Crosswalk City save version",
                    ));
                }
                saves["crosswalk_city"].clone()
            };
            let turn = input
                .scene_state
                .as_ref()
                .and_then(|v| v.get("turn"))
                .cloned()
                .or_else(|| s.get("turn").cloned())
                .unwrap_or_else(|| json!(0.));
            let zoom = input
                .scene_state
                .as_ref()
                .and_then(|v| v.get("zoom"))
                .cloned()
                .or_else(|| s.get("zoom").cloned())
                .unwrap_or_else(|| json!(0.));
            s = fresh(
                saves,
                record,
                input.data.as_deref().cloned().unwrap_or(Value::Null),
            );
            s["turn"] = turn;
            s["zoom"] = zoom;
        }
        if input.phase != PhaseV1::Step {
            if let Some(data) = &input.data {
                s["level"] = data.as_ref().clone();
                s["arrivals"] = s["level"]
                    .as_object_mut()
                    .and_then(|o| o.remove("arrivals"))
                    .unwrap_or(Value::Null);
                s["pool"] = s["level"]
                    .as_object_mut()
                    .and_then(|o| o.remove("pool"))
                    .unwrap_or(Value::Null);
            }
        }
        let level = s["level"].clone();
        s["sound"] = Value::Null;
        let mut checkpoint = false;
        if yes(&s["ready"]) || yes(&s["over"]) {
            for shift in 0..3 {
                if input.action(&format!("shift_{}", shift + 1))
                    && (shift == 0 || i(&s["record"]["stars"][shift - 1]) > 0)
                    && shift as i64 != i(&level["shift"])
                {
                    return transition(
                        name(&level["scenes"][shift]),
                        json!({"saves":s["saves"],"turn":s["turn"],"zoom":s["zoom"]}),
                    );
                }
            }
            if yes(&s["ready"]) && input.action("start") {
                s["ready"] = json!(false);
                s["sound"] = json!("whistle");
            } else if yes(&s["over"])
                && yes(&s["won"])
                && i(&level["shift"]) < 2
                && (input.action("next") || input.action("start"))
            {
                return transition(
                    name(&level["scenes"][(i(&level["shift"]) + 1) as usize]),
                    json!({"saves":s["saves"],"turn":s["turn"],"zoom":s["zoom"]}),
                );
            } else if yes(&s["over"]) && (input.action("restart") || input.action("start")) {
                restart(&mut s);
            }
        } else {
            if input.action("p") {
                s["paused"] = json!(!yes(&s["paused"]));
            }
            if input.action("restart") && yes(&s["paused"]) {
                restart(&mut s);
            }
            for shift in 0..3 {
                if !yes(&s["paused"]) && input.action(&(shift + 1).to_string()) {
                    s["want"] = json!(shift);
                }
            }
        }
        if input.phase == PhaseV1::Step
            && !yes(&s["ready"])
            && !yes(&s["paused"])
            && !yes(&s["over"])
            && input.lifecycle != Some(LifecycleV1::Suspend)
        {
            step(&mut s);
            if yes(&s["over"]) && yes(&s["won"]) {
                checkpoint = true;
            }
        }
        let mut drag = [
            f64::from(input.controls.look[0]),
            f64::from(input.controls.look[1]),
        ];
        for pointer in &input.pointers {
            if pointer.phase == PointerPhaseV1::Down {
                s["drag"] = json!({"id":pointer.id,"x":pointer.x,"y":pointer.y});
            } else if !s["drag"].is_null() && i(&s["drag"]["id"]) == i64::from(pointer.id) {
                if pointer.phase == PointerPhaseV1::Move || pointer.phase == PointerPhaseV1::Up {
                    drag[0] += (f64::from(pointer.x) - n(&s["drag"]["x"])) * 0.25;
                    drag[1] -= (f64::from(pointer.y) - n(&s["drag"]["y"])) * 0.25;
                    s["drag"]["x"] = json!(pointer.x);
                    s["drag"]["y"] = json!(pointer.y);
                }
                if pointer.phase != PointerPhaseV1::Move {
                    s["drag"] = Value::Null;
                }
            }
        }
        s["turn"] = json!(
            (n(&s["turn"]) + f64::from(input.controls.movement[0]) * 0.8 - drag[0])
                .clamp(-60., 60.)
        );
        s["zoom"] = json!(
            (n(&s["zoom"]) - f64::from(input.controls.movement[1]) * 0.02 - drag[1] * 0.01)
                .clamp(-1., 1.)
        );
        let mut poses = BTreeMap::new();
        let angle = (45. + n(&s["turn"])).to_radians();
        s["hidden"] = json!({});
        let display_pool = s["pool"].clone();
        for item in seq(&display_pool) {
            s["hidden"][name(&item["id"])] = json!(true);
        }
        let bob = math::sin(i(&s["clock"]) as f64 * 0.12) * 0.35;
        for lane in 0..4 {
            let cars = s["roads"][lane].clone();
            for car in seq(&cars) {
                poses.insert(name(&car["id"]).into(), place(lane, n(&car["at"]), 0.));
                s["hidden"][name(&car["id"])] = json!(false);
            }
            let green = i(&s["open"]) == lane as i64 / 2;
            s["hidden"][format!("stop-{lane}")] = json!(green);
            s["hidden"][format!("go-{lane}")] = json!(!green);
            poses.insert(format!("stop-{lane}"), place(lane, -10.3, 0.));
            poses.insert(format!("go-{lane}"), place(lane, -10.3, 0.));
            poses.insert(format!("arrow-{lane}"), place(lane, -14.5, 0.));
            s["hidden"][format!("alert-{lane}")] = json!(n(&s["mood"][lane / 2]) < 66.);
            let mut spot = place(lane, -13.5, 5.2 + bob);
            spot[3] = angle.to_degrees();
            poses.insert(format!("alert-{lane}"), spot);
        }
        s["hidden"]["walk-on"] = json!(i(&s["walk"]) == 0);
        poses.insert("walk-on".into(), [0., 0., 0., 0.]);
        s["hidden"]["alert-people"] = json!(n(&s["mood"][2]) < 66.);
        poses.insert(
            "alert-people".into(),
            [8.2, 4.6 + bob, 8.2, angle.to_degrees()],
        );
        let minutes = i(&level["start"]) * 60 + i(&s["since"]) * 120 / i(&level["length"]);
        s["time"] = json!(format!("{}:{:02}", minutes / 60, minutes % 60));
        s["shiftText"] = json!(format!("Shift {}", i(&level["shift"]) + 1));
        s["title"] = level["title"].clone();
        s["text"] = level["text"].clone();
        s["playing"] = json!(!yes(&s["ready"]) && !yes(&s["paused"]) && !yes(&s["over"]));
        s["message"] = json!(yes(&s["playing"]) && i(&s["clock"]) < i(&s["noticeEnd"]));
        s["movedText"] = json!(thousands(i(&s["moved"])));
        for index in 0..3 {
            let mood = n(&s["mood"][index]);
            let pips = if mood < 6. {
                0
            } else {
                (1 + (mood / 20.) as i64).min(5)
            };
            for pip in 0..5 {
                s[format!("m{index}{pip}")] = json!((pip as i64) < pips);
            }
            s[format!("on{index}")] = json!(i(&s["open"]) == index as i64);
            s[format!("next{index}")] =
                json!(i(&s["want"]) == index as i64 && i(&s["open"]) != index as i64);
            s[format!("mark{index}")] = json!((index as i64) < i(&s["complaints"]));
            s[format!("star{index}")] = json!((index as i64) < i(&s["stars"]));
            let free = index == 0 || i(&s["record"]["stars"][index.saturating_sub(1)]) > 0;
            s[format!("free{index}")] = json!(free);
            s[format!("locked{index}")] = json!(!free);
            s[format!("here{index}")] = json!(i(&level["shift"]) == index as i64);
            s[format!("best{index}")] = json!(if i(&s["record"]["stars"][index]) == 0 {
                "Not finished".into()
            } else {
                format!("{} of 3 stars", i(&s["record"]["stars"][index]))
            });
        }
        s["panel"] = json!(yes(&s["ready"]) || yes(&s["over"]));
        s["lost"] = json!(yes(&s["over"]) && !yes(&s["won"]));
        s["success"] = json!(yes(&s["over"]) && yes(&s["won"]));
        s["canNext"] = json!(yes(&s["success"]) && i(&level["shift"]) < 2);
        s["result"] = json!(match i(&s["complaints"]) {
            0 => "Not a single complaint!",
            1 => "Only one complaint.",
            _ => "Two complaints. That was close.",
        });
        s["bestText"] = json!(if yes(&s["newBest"]) {
            "Your best shift so far!".into()
        } else {
            format!(
                "Best {}",
                thousands(i(&s["record"]["best"][i(&level["shift"]) as usize]))
            )
        });
        let reach = 34. + n(&s["zoom"]) * 14.;
        let high = 35. + n(&s["zoom"]) * 13.;
        let camera = [
            math::sin(angle) * reach,
            high,
            math::cos(angle) * reach,
            -angle.to_degrees(),
            -math::atan(high / reach).to_degrees() + 1.,
        ];
        let clock = i(&s["clock"]) as f64;
        let crowds = BTreeMap::from([
            (
                "strollers".into(),
                CrowdControlV1 {
                    count: Some(i(&level["strollers"]) as u32),
                    tick: Some(clock),
                },
            ),
            (
                "plaza".into(),
                CrowdControlV1 {
                    count: None,
                    tick: Some(clock),
                },
            ),
            (
                "crossers".into(),
                CrowdControlV1 {
                    count: None,
                    tick: Some(n(&s["walked"])),
                },
            ),
        ]);
        let mut out = TickOutputV1::state(s.clone());
        out.request(CommandV1::SceneState(s.clone()))?;
        for (entity, pose) in poses {
            out.request(CommandV1::Pose {
                entity,
                pose: PoseV1 {
                    position: [pose[0], pose[1], pose[2]],
                    yaw: pose[3],
                },
            })?;
        }
        out.request(CommandV1::Crowds(crowds))?;
        out.request(CommandV1::Camera(camera))?;
        if let Some(sound) = s["sound"].as_str() {
            out.request(CommandV1::Sound(sound.into()))?;
        }
        if checkpoint {
            out.request(CommandV1::CheckpointData(
                json!({"version":1,"games":s["saves"]}),
            ))?;
        }
        Ok(out)
    }
}

export_module!("gallery-crosswalk-city", state_version = 1, CrosswalkCity);
