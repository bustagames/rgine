use rgine_module_api::{
    CommandV1, GameModuleV1, LifecycleV1, ModuleErrorV1, PhaseV1, PoseV1, StateV1, TickInputV1,
    TickOutputV1, Value, export_module, json, math,
};

#[derive(Default)]
struct Sunwake;

const JOIN_FINISH: u64 = 151;
const SUNRISE_PREPARATION_WINDOW: u32 = 70;
const PREPARE_SUNRISE: &str = "prepare-sunrise";
const SUNRISE_ASSETS: &str = "sunrise-assets";
const FINISH_JOIN: &str = "finish-join";

fn wait_for_sunrise(out: &mut TickOutputV1) -> Result<(), ModuleErrorV1> {
    out.request(CommandV1::WaitForAssets {
        id: SUNRISE_ASSETS.into(),
        ticks: 1,
        assets: ["terrace", "sun", "ui-sunrise", "awaken"]
            .map(str::to_owned)
            .to_vec(),
    })
}

fn n(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.)
}
fn u(value: &Value) -> u64 {
    value.as_u64().unwrap_or(0)
}
fn b(value: &Value) -> bool {
    value.as_bool().unwrap_or(false)
}
fn xy(value: &Value) -> [f64; 2] {
    [n(&value[0]), n(&value[1])]
}
fn pose(
    out: &mut TickOutputV1,
    id: impl Into<String>,
    place: [f64; 4],
) -> Result<(), ModuleErrorV1> {
    out.request(CommandV1::Pose {
        entity: id.into(),
        pose: PoseV1 {
            position: [place[0], place[1], place[2]],
            yaw: place[3],
        },
    })
}
fn save(out: &mut TickOutputV1, saves: &Value) -> Result<(), ModuleErrorV1> {
    out.request(CommandV1::CheckpointData(
        json!({"version":1,"games":saves}),
    ))
}
fn change(out: &mut TickOutputV1, scene: &str, state: Value) -> Result<(), ModuleErrorV1> {
    out.request(CommandV1::SceneState(state))?;
    out.request(CommandV1::Transition(scene.into()))
}

impl GameModuleV1 for Sunwake {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut s = state.into_value();
        if !s.get("saves").is_some_and(Value::is_object) {
            s["saves"] = input
                .scene_state
                .as_ref()
                .and_then(|scene| scene.get("saves"))
                .cloned()
                .unwrap_or_else(|| json!({}));
        }
        if input.phase == PhaseV1::Enter {
            if let Some(saves) = input
                .scene_state
                .as_ref()
                .and_then(|scene| scene.get("saves"))
            {
                s["saves"] = saves.clone();
            }
        }
        if input.action("Escape") {
            let mut out = TickOutputV1::state(json!({"saves":s["saves"]}));
            change(&mut out, "menu", json!({"saves":s["saves"]}))?;
            return Ok(out);
        }
        match input.scene.as_str() {
            "sunwake-title" => title(&input, s),
            "sunrise" => sunrise(&input, s),
            "hall" | "court" => sanctuary(&input, s),
            _ => Err(ModuleErrorV1::new("scene", "unknown Sunwake scene")),
        }
    }
}

fn title(input: &TickInputV1, mut s: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        let old = s["saves"]["sunwake"].clone();
        if u(&old["version"]) == 1 {
            s["saves"]["sunwake"] = json!({"version":2,"hall":b(&old["dawn"]) || b(&old["tide"]),
                "parts":[false,false,false],"complete":old["complete"]});
        }
        let saved = s["saves"]["sunwake"].clone();
        let continue_ = !saved.is_null() && !b(&saved["complete"]) && b(&saved["hall"]);
        let saves = s["saves"].clone();
        s = json!({"saves":saves,"next":if continue_ {"court"} else {"hall"},
            "label":if continue_ {"Continue crossing"} else {"Begin crossing"}});
    }
    let mut out = TickOutputV1::state(s.clone());
    if input.action("start") {
        change(
            &mut out,
            s["next"].as_str().unwrap_or("hall"),
            json!({"saves":s["saves"]}),
        )?;
    } else {
        out.request(CommandV1::SceneState(s))?;
    }
    Ok(out)
}

fn sunrise(input: &TickInputV1, s: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    let mut out = TickOutputV1::state(s.clone());
    if input.action("start") || input.action("restart") {
        change(&mut out, "sunwake-title", json!({"saves":s["saves"]}))?;
    } else {
        out.request(CommandV1::SceneState(s))?;
        if input.phase == PhaseV1::Enter {
            out.request(CommandV1::Sound("awaken".into()))?;
        }
    }
    Ok(out)
}

fn normal(turn: u64) -> [f64; 2] {
    [
        if turn < 2 { 1. } else { -1. },
        if turn == 0 || turn == 3 { -1. } else { 1. },
    ]
}
fn heading(x: f64, z: f64) -> f64 {
    if z < 0. {
        0.
    } else if x > 0. {
        90.
    } else if z > 0. {
        180.
    } else {
        270.
    }
}

fn trace(level: &Value, turns: &Value, sunk: bool) -> Value {
    let mut at = xy(&level["source"]["at"]);
    let mut way = xy(&level["source"]["way"]);
    let mut path = Vec::new();
    for _ in 0..u(&level["beams"]) {
        path.push([at[0] + way[0], at[1] + way[1], heading(way[0], way[1])]);
        at = [at[0] + way[0] * 2., at[1] + way[1] * 2.];
        let limit = xy(&level["limit"]);
        if at[0].abs() > limit[0] || at[1].abs() > limit[1] {
            break;
        }
        for (index, target) in level["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            if xy(&target["at"]) == at && !(sunk && target.get("sinks").is_some()) {
                return json!({"path":path,"reached":index});
            }
        }
        let mut blocked = level["walls"]
            .as_array()
            .is_some_and(|walls| walls.iter().any(|wall| xy(wall) == at));
        for (index, mirror) in level["mirrors"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            if xy(&mirror["at"]) != at {
                continue;
            }
            let norm = normal(turns.get(index).map(u).unwrap_or(0));
            if way[0] * norm[0] + way[1] * norm[1] < 0. {
                way = [way[0] + norm[0], way[1] + norm[1]];
            } else {
                blocked = true;
            }
        }
        if blocked {
            break;
        }
    }
    json!({"path":path,"reached":-1})
}

fn record(s: &Value, complete: bool) -> Value {
    json!({"version":2,"hall":s["hall"],"parts":s["taken"],"complete":complete})
}

fn sanctuary(input: &TickInputV1, mut s: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.action("restart") {
        s["saves"]["sunwake"] =
            json!({"version":2,"hall":false,"parts":[false,false,false],"complete":false});
        let mut out = TickOutputV1::state(json!({"saves":s["saves"]}));
        change(&mut out, "hall", json!({"saves":s["saves"]}))?;
        save(&mut out, &s["saves"])?;
        return Ok(out);
    }
    if input.phase == PhaseV1::Enter {
        let saves = s["saves"].clone();
        s = json!({"saves":saves,"hall":false,"taken":[false,false,false],"freed":[false,false,false],
            "turns":[],"turning":[],"hidden":{},"count":0,"opened":0,"joining":0,"since":0,"sunk":0,
            "notice":"","noticeEnd":0,"prompt":"","solved":false});
        let saved = s["saves"]["sunwake"].clone();
        if u(&saved["version"]) == 2 && !b(&saved["complete"]) {
            s["hall"] = saved["hall"].clone();
            s["taken"] = saved["parts"].clone();
        }
        let level = input
            .data
            .as_ref()
            .map(|data| data.as_ref().clone())
            .unwrap_or_else(|| json!({}));
        for mirror in level["mirrors"].as_array().into_iter().flatten() {
            s["turns"]
                .as_array_mut()
                .expect("turns")
                .push(mirror["turn"].clone());
            s["turning"].as_array_mut().expect("turning").push(json!(0));
        }
        for index in 0..3 {
            if b(&s["taken"][index]) {
                s["freed"][index] = json!(true);
                s["count"] = json!(u(&s["count"]) + 1);
            }
        }
        if level.get("door").is_some() && b(&s["hall"]) {
            s["solved"] = json!(true);
            s["opened"] = json!(90);
        }
    }
    if input.phase != PhaseV1::Step {
        if let Some(data) = &input.data {
            s["level"] = data.as_ref().clone();
        }
    }
    let level = s["level"].clone();
    let court = level.get("altar").is_some();
    let run = input.phase == PhaseV1::Step && input.lifecycle != Some(LifecycleV1::Suspend);
    let clock = input.tick;
    let mut out = TickOutputV1::state(json!({}));
    let mut sound: Option<&str> = None;
    let mut checkpoint = false;
    let mut started_join = false;
    s["prompt"] = json!("");
    if run && u(&s["joining"]) == 0 {
        if let (Some(_target), Some(properties)) = (&input.target, &input.target_properties) {
            let kind = properties.get("kind").and_then(Value::as_str).unwrap_or("");
            let index = properties.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
            let use_item = input.action("interact");
            if kind == "mirror" && index < s["turning"].as_array().map_or(0, Vec::len) {
                s["prompt"] = json!("Turn the mirror");
                if use_item && u(&s["turning"][index]) == 0 {
                    s["turning"][index] = json!(12);
                    s["since"] = json!(0);
                    sound = Some("turn");
                }
            } else if kind == "part" && index < 3 && !b(&s["taken"][index]) {
                let name = level["targets"][index]["name"].as_str().unwrap_or("part");
                s["prompt"] = json!(if b(&s["freed"][index]) {
                    format!("Take the {name}")
                } else {
                    "Sealed. Bring the light here".into()
                });
                if use_item && b(&s["freed"][index]) {
                    s["taken"][index] = json!(true);
                    s["count"] = json!(u(&s["count"]) + 1);
                    s["since"] = json!(0);
                    s["notice"] = json!(if level["targets"][index].get("sinks").is_some() {
                        "The stand sinks. Light can pass here now".into()
                    } else {
                        format!("You have the {name}")
                    });
                    s["noticeEnd"] = json!(clock + 110);
                    s["prompt"] = json!("");
                    sound = Some("chime");
                    s["saves"]["sunwake"] = record(&s, false);
                    checkpoint = true;
                }
            } else if kind == "altar" {
                s["prompt"] = json!(if u(&s["count"]) == 3 {
                    "Join the three parts".into()
                } else {
                    format!("{} parts are missing", 3 - u(&s["count"]))
                });
                if use_item && u(&s["count"]) == 3 {
                    s["joining"] = json!(1);
                    started_join = true;
                    s["prompt"] = json!("");
                    sound = Some("chime");
                }
            }
        }
    }
    if court && b(&s["taken"][0]) && u(&s["sunk"]) < 40 && (run || input.phase == PhaseV1::Enter) {
        s["sunk"] = json!(if input.phase == PhaseV1::Enter {
            40
        } else {
            u(&s["sunk"]) + 1
        });
        if u(&s["sunk"]) == 40 {
            s["since"] = json!(0);
            out.request(CommandV1::Active {
                entity: "part-base-0".into(),
                active: false,
            })?;
        }
    }
    let source = &level["source"];
    let source_at = xy(&source["at"]);
    pose(
        &mut out,
        "source",
        [source_at[0], 0., source_at[1], n(&source["yaw"])],
    )?;
    let mut still = true;
    for (index, mirror) in level["mirrors"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if run && u(&s["turning"][index]) > 0 {
            s["turning"][index] = json!(u(&s["turning"][index]) - 1);
            if u(&s["turning"][index]) == 0 {
                s["turns"][index] = json!((u(&s["turns"][index]) + 1) % 4);
            }
        }
        let done = if u(&s["turning"][index]) > 0 {
            12 - u(&s["turning"][index])
        } else {
            0
        };
        if done > 0 {
            still = false;
        }
        let at = xy(&mirror["at"]);
        pose(
            &mut out,
            format!("mirror-{index}"),
            [
                at[0],
                0.,
                at[1],
                u(&s["turns"][index]) as f64 * 90. + done as f64 * 7.5,
            ],
        )?;
    }
    if still {
        if u(&s["since"]) == 0 {
            s["light"] = trace(&level, &s["turns"], u(&s["sunk"]) == 40);
        }
        if run {
            s["since"] = json!(u(&s["since"]) + 1);
        }
    }
    let light = s["light"].clone();
    let path = light["path"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let shown = if still {
        (u(&s["since"]) / 2).min(path.len() as u64) as usize
    } else {
        0
    };
    for index in 0..u(&level["beams"]) as usize {
        let id = format!("beam-{index}");
        s["hidden"][&id] = json!(index >= shown);
        if index < shown {
            let part = &path[index];
            pose(&mut out, id, [n(&part[0]), 1.2, n(&part[1]), n(&part[2])])?;
        }
    }
    let reached = light["reached"].as_i64().unwrap_or(-1);
    if run && still && shown == path.len() && reached >= 0 {
        let index = reached as usize;
        if !court && !b(&s["solved"]) {
            s["solved"] = json!(true);
            s["hall"] = json!(true);
            sound = Some("light-sound");
            s["notice"] = json!("The door opens");
            s["noticeEnd"] = json!(clock + 150);
            s["saves"]["sunwake"] = record(&s, false);
            checkpoint = true;
        } else if court && !b(&s["freed"][index]) {
            s["freed"][index] = json!(true);
            sound = Some("light-sound");
            s["notice"] = json!(format!(
                "The {} is free",
                level["targets"][index]["name"].as_str().unwrap_or("part")
            ));
            s["noticeEnd"] = json!(clock + 110);
        }
    }
    if court {
        for index in 0..3 {
            let id = format!("part-{index}");
            let at = xy(&level["targets"][index]["at"]);
            let t = clock as f64;
            s["hidden"][format!("seal-{index}")] = s["freed"][index].clone();
            s["hidden"][format!("shape-{index}")] =
                json!(b(&s["taken"][index]) && u(&s["joining"]) == 0 || u(&s["joining"]) > 80);
            let down = if level["targets"][index].get("sinks").is_some() {
                u(&s["sunk"]) as f64 * 0.0185
            } else {
                0.
            };
            pose(
                &mut out,
                format!("stand-{index}"),
                [at[0], -down, at[1], 0.],
            )?;
            let y = n(&level["targets"][index]["y"])
                + if b(&s["freed"][index]) {
                    math::sin(t * 0.05) * 0.08
                } else {
                    0.
                };
            let mut shape = [
                at[0],
                y,
                at[1],
                if b(&s["freed"][index]) {
                    t * 1.5 % 360.
                } else {
                    0.
                },
            ];
            if u(&s["joining"]) > 0 {
                let joining = u(&s["joining"]) as f64;
                let near = (1. - joining / 80.).max(0.);
                let angle = (index as f64 * 120. + joining * 5.).to_radians();
                shape = [
                    math::sin(angle) * near * 1.7,
                    2.1 + near * 0.3,
                    n(&level["altar"][1]) + math::cos(angle) * near * 0.8,
                    joining * 6. % 360.,
                ];
            }
            pose(&mut out, format!("shape-{index}"), shape)?;
            if b(&s["taken"][index]) {
                out.request(CommandV1::Active {
                    entity: id,
                    active: false,
                })?;
            }
        }
        s["hidden"]["whole"] = json!(u(&s["joining"]) <= 80);
        pose(
            &mut out,
            "whole",
            [
                0.,
                2.1 + (u(&s["joining"]).saturating_sub(80) as f64) * 0.004,
                n(&level["altar"][1]),
                (u(&s["joining"]) * 3 % 360) as f64,
            ],
        )?;
        let joining = u(&s["joining"]);
        if joining > 0 {
            let joining = joining + u64::from(run);
            s["joining"] = json!(joining);
            let remaining = JOIN_FINISH.saturating_sub(joining) as u32;
            let ready = input
                .ready_asset_batches
                .iter()
                .any(|id| id == SUNRISE_ASSETS);
            if input.fired_timers.iter().any(|id| id == FINISH_JOIN)
                || (remaining == 0 && (ready || (run && input.saved)))
            {
                s["saves"]["sunwake"] = record(&s, true);
                out = TickOutputV1::state(json!({"saves":s["saves"]}));
                change(&mut out, "sunrise", json!({"saves":s["saves"]}))?;
                save(&mut out, &s["saves"])?;
                return Ok(out);
            }
            if started_join || input.phase == PhaseV1::Reload || input.saved {
                if remaining > SUNRISE_PREPARATION_WINDOW {
                    out.request(CommandV1::ScheduleTimer {
                        id: PREPARE_SUNRISE.into(),
                        ticks: remaining - SUNRISE_PREPARATION_WINDOW,
                    })?;
                } else {
                    wait_for_sunrise(&mut out)?;
                }
            } else if input.fired_timers.iter().any(|id| id == PREPARE_SUNRISE) {
                wait_for_sunrise(&mut out)?;
            } else if ready {
                out.request(CommandV1::ScheduleTimer {
                    id: FINISH_JOIN.into(),
                    ticks: remaining,
                })?;
            }
        }
    } else {
        if run && b(&s["solved"]) && u(&s["opened"]) < 90 {
            s["opened"] = json!(u(&s["opened"]) + 1);
        }
        if u(&s["opened"]) == 90 {
            out.request(CommandV1::Active {
                entity: "door".into(),
                active: false,
            })?;
        }
        let open = u(&s["opened"]) as f64;
        pose(&mut out, "door-left", [-2., 0., n(&level["door"][1]), open])?;
        pose(
            &mut out,
            "door-right",
            [2., 0., n(&level["door"][1]), -open],
        )?;
        s["hidden"]["lit"] = json!(!b(&s["solved"]));
        s["hidden"]["unlit"] = json!(b(&s["solved"]));
        if run && u(&s["opened"]) == 90 && f64::from(input.view_origin[2]) < n(&level["door"][1]) {
            out = TickOutputV1::state(json!({"saves":s["saves"]}));
            change(&mut out, "court", json!({"saves":s["saves"]}))?;
            return Ok(out);
        }
    }
    s["focus"] = json!(s["prompt"] != "");
    s["message"] = json!(clock < u(&s["noticeEnd"]) && !b(&s["focus"]));
    s["objective"] = json!(if !court {
        if b(&s["solved"]) {
            "Walk through the door"
        } else {
            "Turn the mirrors to light the crystal"
        }
    } else if u(&s["count"]) == 3 {
        "Join the parts at the altar"
    } else {
        "Free the three parts with light"
    });
    for index in 0..3 {
        s[format!("has{index}")] = s["taken"][index].clone();
    }
    if let Some(id) = sound {
        out.request(CommandV1::Sound(id.into()))?;
    }
    if checkpoint {
        save(&mut out, &s["saves"])?;
    }
    out.request(CommandV1::SceneState(s.clone()))?;
    let (_, requests) = out.into_parts();
    let mut result = TickOutputV1::state(s);
    for request in requests {
        result.request(request)?;
    }
    Ok(result)
}

export_module!("gallery-sunwake", state_version = 1, Sunwake);
