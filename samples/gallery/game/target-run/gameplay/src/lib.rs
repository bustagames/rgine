use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, PoseV1, StateV1, TickInputV1, TickOutputV1,
    Value, export_module, json, math,
};
use std::collections::BTreeMap;

#[derive(Default)]
struct TargetRun;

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
fn kind(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

// half width, bottom, top, hits, points, speed, ticks in the open
fn monster(kind: &str) -> [f64; 7] {
    match kind {
        "blob" => [0.55, -0.1, 1.4, 1., 10., 0.055, 110.],
        "imp" => [0.52, -0.1, 1.5, 1., 20., 0.1, 80.],
        "brute" => [0.9, -0.1, 2.2, 3., 50., 0.04, 170.],
        "moth" => [0.8, -0.5, 0.5, 1., 30., 0.065, 90.],
        _ => [0.42, 0., 0.95, 1., 0., 0.06, 90.],
    }
}
fn obstacle_x(o: &Value, clock: i64) -> f64 {
    if n(&o["speed"]) == 0. {
        return n(&o["x"]);
    }
    (n(&o["x"]) + 14. + clock as f64 * n(&o["speed"])) % 28. - 14.
}
fn fresh(saves: Value, best: i64, level: &Value) -> Value {
    let slots: Vec<_> = seq(&level["monsters"])
        .iter()
        .map(|m| {
            json!({
                "id":m["id"],"kind":m["kind"],"on":false,"x":0.,"y":0.,"z":0.,
                "way":1,"stop":0.,"wait":0,"hp":0,"hurt":0,"gone":0,"pace":0
            })
        })
        .collect();
    json!({"saves":saves,"best":best,"slots":slots,"clock":0,"wave":0,"since":-90,
        "sent":0,"score":0,"combo":1,"streak":0,"shots":0,"hits":0,"beaten":0,
        "escaped":0,"cooldown":0,"paused":false,"over":false,"newBest":false,
        "fallen":{},"notice":"","noticeEnd":0,"stars":0})
}
fn send_out(s: &mut Value, level: &Value, line: &Value) {
    let kind = kind(&line[1]);
    for slot in s["slots"].as_array_mut().expect("slots") {
        if yes(&slot["on"]) || slot["kind"] != line[1] {
            continue;
        }
        let rail = i(&line[2]) as usize;
        slot["on"] = json!(true);
        slot["way"] = json!(-i(&line[3]));
        slot["x"] = json!(n(&line[3]) * (9. + rail as f64 * 2.5));
        slot["y"] = json!(if kind == "moth" {
            2.5 + rail as f64 * 0.4
        } else {
            0.
        });
        slot["z"] = json!(n(&level["rails"][rail]) - 1.2);
        slot["stop"] = line[4].clone();
        slot["wait"] = json!(monster(kind)[6] as i64);
        slot["hp"] = json!(monster(kind)[3] as i64);
        slot["hurt"] = json!(0);
        slot["gone"] = json!(0);
        slot["pace"] = json!(0);
        break;
    }
}
enum Hit {
    Nothing,
    Block,
    Bullseye(String),
    Slot(usize),
}
fn trace(s: &Value, level: &Value, from: [f64; 3], ray: [f64; 3]) -> Hit {
    if ray[2] > -0.05 {
        return Hit::Nothing;
    }
    for rail in seq(&level["rails"]) {
        let rail = n(rail);
        let reach = (rail - from[2]) / ray[2];
        let x = from[0] + ray[0] * reach;
        let y = from[1] + ray[1] * reach;
        for o in seq(&level["obstacles"]) {
            if n(&o["z"]) != rail {
                continue;
            }
            let away = x - obstacle_x(o, i(&s["clock"]));
            if away.abs() < n(&o["half"]) && y > n(&o["low"]) && y < n(&o["high"]) {
                let up = y - 1.02;
                if let Some(bullseye) = o["bullseye"].as_str() {
                    if s["fallen"].get(bullseye).is_none() && away * away + up * up < 0.17 {
                        return Hit::Bullseye(bullseye.into());
                    }
                }
                return Hit::Block;
            }
        }
        let reach = (rail - 1.2 - from[2]) / ray[2];
        let x = from[0] + ray[0] * reach;
        let y = from[1] + ray[1] * reach;
        for (index, m) in seq(&s["slots"]).iter().enumerate() {
            if !yes(&m["on"]) || i(&m["gone"]) > 0 || n(&m["z"]) != rail - 1.2 {
                continue;
            }
            let size = monster(kind(&m["kind"]));
            let away = x - n(&m["x"]);
            if away.abs() < size[0] && y > n(&m["y"]) + size[1] && y < n(&m["y"]) + size[2] {
                return Hit::Slot(index);
            }
        }
    }
    Hit::Nothing
}

impl GameModuleV1 for TargetRun {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut s = state.into_value();
        if input.action("Escape") {
            let scene_state = json!({"saves":s["saves"]});
            let mut out = TickOutputV1::state(s);
            out.request(CommandV1::SceneState(scene_state))?;
            out.request(CommandV1::Transition("menu".into()))?;
            return Ok(out);
        }
        if input.phase == PhaseV1::Enter {
            let saves = input
                .scene_state
                .as_ref()
                .and_then(|v| v.get("saves"))
                .cloned()
                .or_else(|| s.get("saves").cloned())
                .unwrap_or_else(|| json!({}));
            let saved = &saves["target_run"];
            if !saved.is_null() && i(&saved["version"]) != 1 {
                return Err(ModuleErrorV1::new(
                    "save-version",
                    "Unsupported Target Run save version",
                ));
            }
            s = fresh(
                saves.clone(),
                i(&saves["target_run"]["bestScore"]),
                input.data.as_deref().unwrap_or(&Value::Null),
            );
        }
        if input.phase != PhaseV1::Step {
            if let Some(data) = &input.data {
                s["level"] = data.as_ref().clone();
            }
        }
        let level = s["level"].clone();
        if input.action("restart") {
            let saves = s["saves"].clone();
            let best = i(&s["best"]);
            s = fresh(saves, best, &level);
            s["level"] = level.clone();
        }
        if (input.action("pause") || input.action("p")) && !yes(&s["over"]) {
            s["paused"] = json!(!yes(&s["paused"]));
        }
        let mut sound: Option<&str> = None;
        let mut checkpoint = false;
        let from = input.view_origin.map(f64::from);
        let ray = input.view_direction.map(f64::from);
        if input.phase == PhaseV1::Step && !yes(&s["paused"]) && !yes(&s["over"]) {
            s["clock"] = json!(i(&s["clock"]) + 1);
            s["since"] = json!(i(&s["since"]) + 1);
            s["cooldown"] = json!((i(&s["cooldown"]) - 1).max(0));
            let wave = &level["waves"][i(&s["wave"]) as usize]["monsters"];
            let sent = i(&s["sent"]) as usize;
            if sent < seq(wave).len() && i(&s["since"]) >= i(&wave[sent][0]) {
                send_out(&mut s, &level, &wave[sent]);
                s["sent"] = json!(i(&s["sent"]) + 1);
            }
            if let Some(fallen) = s["fallen"].as_object_mut() {
                for age in fallen.values_mut() {
                    *age = json!(i(age) + 1);
                }
            }
            let mut busy = false;
            for index in 0..seq(&s["slots"]).len() {
                let mut m = s["slots"][index].clone();
                if !yes(&m["on"]) {
                    continue;
                }
                busy = true;
                if i(&m["gone"]) > 0 {
                    m["gone"] = json!(i(&m["gone"]) + 1);
                    if kind(&m["kind"]) == "owl" {
                        m["y"] = json!(n(&m["y"]) + 0.07);
                        m["x"] = json!(n(&m["x"]) + 0.05 * i(&m["way"]) as f64);
                        if i(&m["gone"]) > 90 {
                            m["on"] = json!(false);
                        }
                    } else {
                        if kind(&m["kind"]) == "moth" {
                            m["y"] = json!((n(&m["y"]) - i(&m["gone"]) as f64 * 0.0075).max(0.3));
                        }
                        if i(&m["gone"]) > 44 {
                            m["on"] = json!(false);
                        }
                    }
                } else if i(&m["hurt"]) > 0 {
                    m["hurt"] = json!(i(&m["hurt"]) - 1);
                } else {
                    let way = i(&m["way"]) as f64;
                    if (n(&m["stop"]) - n(&m["x"])) * way <= 0. && i(&m["wait"]) > 0 {
                        m["wait"] = json!(i(&m["wait"]) - 1);
                    } else {
                        m["x"] = json!(n(&m["x"]) + monster(kind(&m["kind"]))[5] * way);
                        m["pace"] = json!(i(&m["pace"]) + 1);
                        if n(&m["x"]) * way
                            > 9. + (n(&level["rails"][0]) - 1.2 - n(&m["z"])) / 6. * 2.5
                        {
                            m["on"] = json!(false);
                            if kind(&m["kind"]) != "owl" {
                                s["escaped"] = json!(i(&s["escaped"]) + 1);
                            }
                        }
                    }
                }
                s["slots"][index] = m;
            }
            if (input.action("interact") || input.action("jump")) && i(&s["cooldown"]) == 0 {
                s["shots"] = json!(i(&s["shots"]) + 1);
                s["cooldown"] = json!(14);
                sound = Some("range-miss");
                match trace(&s, &level, from, ray) {
                    Hit::Slot(index) => {
                        let mut m = s["slots"][index].clone();
                        sound = Some("range-hit");
                        m["hp"] = json!(i(&m["hp"]) - 1);
                        m["hurt"] = json!(12);
                        if kind(&m["kind"]) == "owl" {
                            sound = Some("range-owl");
                            m["gone"] = json!(1);
                            s["score"] = json!((i(&s["score"]) - 30).max(0));
                            s["streak"] = json!(0);
                            s["notice"] = json!("Not the owl!  -30");
                        } else {
                            s["hits"] = json!(i(&s["hits"]) + 1);
                            s["streak"] = json!(i(&s["streak"]) + 1);
                            if i(&m["hp"]) > 0 {
                                s["notice"] = json!(if i(&m["hp"]) == 1 {
                                    "One more!"
                                } else {
                                    "Two more!"
                                });
                            } else {
                                let points = monster(kind(&m["kind"]))[4] as i64 * i(&s["combo"]);
                                m["gone"] = json!(1);
                                s["score"] = json!(i(&s["score"]) + points);
                                s["beaten"] = json!(i(&s["beaten"]) + 1);
                                s["notice"] = json!(format!("+{points}"));
                            }
                        }
                        s["slots"][index] = m;
                    }
                    Hit::Bullseye(id) => {
                        let points = 25 * i(&s["combo"]);
                        s["fallen"][&id] = json!(0);
                        s["hits"] = json!(i(&s["hits"]) + 1);
                        s["streak"] = json!(i(&s["streak"]) + 1);
                        s["score"] = json!(i(&s["score"]) + points);
                        s["notice"] = json!(format!("Bullseye!  +{points}"));
                        sound = Some("range-bell");
                    }
                    Hit::Block => {
                        s["streak"] = json!(0);
                        s["notice"] = json!("Blocked");
                        sound = Some("range-board");
                    }
                    Hit::Nothing => {
                        s["streak"] = json!(0);
                        s["notice"] = json!("Miss");
                    }
                }
                s["combo"] = json!((1 + i(&s["streak"]) / 4).min(5));
                s["noticeEnd"] = json!(i(&s["clock"]) + 45);
            }
            if i(&s["sent"]) as usize == seq(wave).len() && !busy {
                if i(&s["wave"]) + 1 < seq(&level["waves"]).len() as i64 {
                    s["wave"] = json!(i(&s["wave"]) + 1);
                    s["sent"] = json!(0);
                    s["since"] = json!(-120);
                    s["fallen"] = json!({});
                } else {
                    s["over"] = json!(true);
                    sound = Some("awaken");
                    s["stars"] = json!(if i(&s["escaped"]) <= 2
                        && i(&s["hits"]) * 100 >= i(&s["shots"]) * 75
                    {
                        3
                    } else if i(&s["escaped"]) <= 10 {
                        2
                    } else if i(&s["beaten"]) > 0 {
                        1
                    } else {
                        0
                    });
                    s["newBest"] = json!(i(&s["score"]) > i(&s["best"]));
                    if yes(&s["newBest"]) {
                        s["best"] = s["score"].clone();
                        s["saves"]["target_run"] = json!({"version":1,"bestScore":s["best"]});
                        checkpoint = true;
                    }
                }
            }
        }
        let mut poses = BTreeMap::new();
        let mut frames = BTreeMap::new();
        s["hidden"] = json!({});
        let display_slots = s["slots"].clone();
        for m in seq(&display_slots) {
            let id = kind(&m["id"]).to_string();
            s["hidden"][&id] = json!(!yes(&m["on"]));
            let waiting =
                i(&m["wait"]) > 0 && (n(&m["stop"]) - n(&m["x"])) * i(&m["way"]) as f64 <= 0.;
            let mut y = n(&m["y"]);
            if kind(&m["kind"]) == "moth" && i(&m["gone"]) == 0 {
                y += math::sin(i(&s["clock"]) as f64 * 0.07) * 0.2;
            }
            poses.insert(
                id.clone(),
                [
                    n(&m["x"]),
                    y,
                    n(&m["z"]),
                    if i(&m["gone"]) > 0 || i(&m["hurt"]) > 0 || waiting {
                        180.
                    } else {
                        180. - 60. * i(&m["way"]) as f64
                    },
                ],
            );
            let gone = i(&m["gone"]);
            let frame = if kind(&m["kind"]) == "owl" && gone > 0 {
                8 + gone / 2 % 8
            } else if gone > 0 {
                8 + [0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 6, 7][(gone * 12 / 45).min(11) as usize]
            } else if i(&m["hurt"]) > 0 {
                8
            } else if kind(&m["kind"]) == "moth" {
                i(&s["clock"]) / 3 % 8
            } else if waiting {
                i(&s["clock"]) / if kind(&m["kind"]) == "blob" { 6 } else { 12 } % 8
                    * if kind(&m["kind"]) == "blob" { 1 } else { 0 }
            } else {
                i(&m["pace"]) / if kind(&m["kind"]) == "brute" { 7 } else { 4 } % 8
            };
            frames.insert(id, frame as u32);
        }
        for o in seq(&level["obstacles"]) {
            let x = obstacle_x(o, i(&s["clock"]));
            poses.insert(kind(&o["id"]).into(), [x, n(&o["y"]), n(&o["z"]), 180.]);
            if let Some(id) = o["bullseye"].as_str() {
                let fall = s["fallen"].get(id);
                let t = fall.map_or(0., |age| i(age).min(24) as f64);
                s["hidden"][id] = json!(fall.is_some_and(|age| i(age) > 60));
                poses.insert(
                    id.into(),
                    [
                        x,
                        (1.02 + t * 0.03 - t * t * 0.0033).max(0.12),
                        n(&o["z"]) + 0.1 + t * 0.025,
                        180.,
                    ],
                );
                frames.insert(id.into(), ((t as i64 / 6).min(3)) as u32);
            }
        }
        let flat = (ray[0] * ray[0] + ray[2] * ray[2]).sqrt().max(0.01);
        let right = [-ray[2] / flat, ray[0] / flat];
        let up = [-ray[0] * ray[1] / flat, flat, -ray[2] * ray[1] / flat];
        let ahead = 0.8 - (i(&s["cooldown"]) - 6).max(0) as f64 * 0.018;
        poses.insert(
            "crossbow".into(),
            [
                from[0] + ray[0] * ahead + right[0] * 0.2 - up[0] * 0.24,
                from[1] + ray[1] * ahead - up[1] * 0.24,
                from[2] + ray[2] * ahead + right[1] * 0.2 - up[2] * 0.24,
                math::atan2(ray[0], -ray[2]).to_degrees(),
            ],
        );
        s["waveText"] = json!(format!(
            "{} / {}",
            i(&s["wave"]) + 1,
            seq(&level["waves"]).len()
        ));
        s["comboText"] = json!(format!("x{}", i(&s["combo"])));
        s["playing"] = json!(!yes(&s["paused"]) && !yes(&s["over"]));
        s["message"] = json!(yes(&s["playing"]) && i(&s["clock"]) < i(&s["noticeEnd"]));
        s["banner"] = json!(yes(&s["playing"]) && i(&s["since"]) < 0);
        s["waveTitle"] = level["waves"][i(&s["wave"]) as usize]["title"].clone();
        s["star1"] = json!(i(&s["stars"]) > 0);
        s["star2"] = json!(i(&s["stars"]) > 1);
        s["star3"] = json!(i(&s["stars"]) > 2);
        s["accuracy"] = json!(if i(&s["shots"]) == 0 {
            "No shots fired".into()
        } else {
            format!("{}% of the shots hit", i(&s["hits"]) * 100 / i(&s["shots"]))
        });
        s["beatenText"] = json!(format!(
            "{} beaten, {} got away",
            i(&s["beaten"]),
            i(&s["escaped"])
        ));
        s["bestText"] = json!(if yes(&s["newBest"]) {
            "New best score!".into()
        } else {
            format!("Best score {}", i(&s["best"]))
        });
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
        for (entity, index) in frames {
            out.request(CommandV1::Frame { entity, index })?;
        }
        if let Some(sound) = sound {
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

export_module!("gallery-target-run", state_version = 1, TargetRun);
