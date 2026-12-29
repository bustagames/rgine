use std::collections::BTreeMap;

use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, PoseV1, TickInputV1, TickOutputV1, Value, json, math,
};

use gallery_sample_common::{array, number, real, texts, win};

fn spot(p: f64, r: f64, y: f64) -> [f64; 4] {
    [
        math::sin(p / 5.) * r,
        y,
        math::cos(p / 5.) * r,
        -p * 11.459156,
    ]
}
fn pad_place(pad: &Value, index: usize, clock: i64) -> f64 {
    if number(&pad[3]) == 1 {
        real(&pad[0]) + math::sin(clock as f64 * 0.03 + index as f64) * real(&pad[4])
    } else {
        real(&pad[0])
    }
}
fn there(pad: &Value, index: usize, clock: i64, since: Option<i64>) -> bool {
    if number(&pad[3]) == 6 {
        return (clock + index as i64 * 47) % 210 < 140;
    }
    since.is_none_or(|since| clock - since < 28)
}
fn since(state: &Value, index: usize) -> Option<i64> {
    state["falls"][index.to_string()].as_i64()
}
fn dust(state: &mut Value, p: f64, r: f64, y: f64) {
    let clock = number(&state["clock"]);
    let puffs = state["puffs"].as_array_mut().expect("puffs");
    puffs.push(json!([p, r, y, clock]));
    if puffs.len() > 4 {
        puffs.remove(0);
    }
}
fn clock_text(ticks: i64) -> String {
    format!("{}:{:02}", ticks / 3600, ticks / 60 % 60)
}
fn say(state: &mut Value, message: &str) {
    state["notice"] = json!(message);
    state["noticeEnd"] = json!(number(&state["clock"]) + 130);
}
fn pad(level: &Value, index: usize) -> &Value {
    &level["pads"][index]
}

pub(super) fn update(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        state["elsewhere"] = json!(number(&state["at"]) != number(&data["index"]));
        let level = data["tower"].clone();
        state["level"] = level.clone();
        for (key, value) in [
            ("p", json!(0.)),
            ("r", json!(5.)),
            ("y", json!(0.)),
            ("vp", json!(0.)),
            ("vr", json!(0.)),
            ("vy", json!(0.)),
            ("ground", json!(true)),
            ("on", json!(0)),
            ("air", json!(0)),
            ("buffer", json!(0)),
            ("jumping", json!(false)),
            ("face", json!(90.)),
            ("stride", json!(0)),
            ("life", json!(3)),
            ("safe", json!(0)),
            ("home", json!(0)),
            ("falls", json!({})),
            ("flags", json!({})),
            ("gems", level["gems"].clone()),
            ("got", json!(0)),
            ("puffs", json!([])),
            ("view", json!(0.)),
            ("cy", json!(0.)),
            ("bounce", json!(-99)),
        ] {
            state[key] = value;
        }
        state["notice"] = level["name"].clone();
        state["noticeEnd"] = json!(110);
    }
    let level = state["level"].clone();
    let pads = array(&level["pads"]);
    let mut sound = None;
    let mut checkpoint = None;
    if input.phase == PhaseV1::Step {
        state["clock"] = json!(number(&state["clock"]) + 1);
    }
    if input.phase == PhaseV1::Step && state["done"] != true {
        state["time"] = json!(number(&state["time"]) + 1);
        state["safe"] = json!((number(&state["safe"]) - 1).max(0));
        let (mut mx, mut my) = (
            f64::from(input.controls.movement[0]),
            f64::from(input.controls.movement[1]),
        );
        let size = (mx * mx + my * my).sqrt();
        if size > 1. {
            mx /= size;
            my /= size;
        }
        let grip = if state["ground"] == true { 0.22 } else { 0.1 };
        state["vp"] = json!(real(&state["vp"]) + (mx * 0.085 - real(&state["vp"])) * grip);
        state["vr"] = json!(real(&state["vr"]) + (-my * 0.07 - real(&state["vr"])) * grip);
        if size > 0.2 {
            state["face"] = json!(math::atan2(mx, my) * 57.29578);
            if state["ground"] == true {
                state["stride"] = json!(number(&state["stride"]) + 1);
            }
        }
        state["buffer"] = json!(if state["pressed"] == true {
            8
        } else {
            (number(&state["buffer"]) - 1).max(0)
        });
        state["air"] = json!(if state["ground"] == true {
            0
        } else {
            number(&state["air"]) + 1
        });
        if number(&state["buffer"]) > 0 && number(&state["air"]) < 8 && state["jumping"] != true {
            state["vy"] = json!(0.245);
            state["buffer"] = json!(0);
            state["jumping"] = json!(true);
            state["ground"] = json!(false);
            sound = Some("hop");
            let (p, r, y) = (real(&state["p"]), real(&state["r"]), real(&state["y"]));
            dust(&mut state, p, r, y);
        }
        if state["jumping"] == true && real(&state["vy"]) > 0.09 && state["holding"] != true {
            state["vy"] = json!(0.09);
        }
        if state["ground"] == true && number(&state["on"]) >= 0 {
            let on = number(&state["on"]) as usize;
            if number(&pad(&level, on)[3]) == 1 {
                let delta = pad_place(pad(&level, on), on, number(&state["clock"]))
                    - pad_place(pad(&level, on), on, number(&state["clock"]) - 1);
                state["p"] = json!(real(&state["p"]) + delta);
            }
        }
        state["p"] =
            json!(real(&state["p"]) + real(&state["vp"]) * 5. / real(&state["r"]).max(3.9));
        state["r"] = json!((real(&state["r"]) + real(&state["vr"])).clamp(3.7, 6.6));
        let was = real(&state["y"]);
        state["vy"] = json!((real(&state["vy"]) - 0.0125).max(-0.42));
        state["y"] = json!(was + real(&state["vy"]));
        let mut landed = None;
        if real(&state["vy"]) <= 0. && real(&state["r"]) > 3.7 && real(&state["r"]) < 6.3 {
            for (index, platform) in pads.iter().enumerate() {
                if real(&state["y"]) > real(&platform[1]) + 1e-9
                    || was < real(&platform[1]) - 0.02 - 1e-9
                {
                    continue;
                }
                if (real(&state["p"]) - pad_place(platform, index, number(&state["clock"]))).abs()
                    < real(&platform[2]) + 0.18 + 1e-9
                    && there(
                        platform,
                        index,
                        number(&state["clock"]),
                        since(&state, index),
                    )
                {
                    landed = Some(index);
                }
            }
        }
        if let Some(index) = landed {
            let platform = &pads[index];
            let id = index.to_string();
            if state["ground"] != true && real(&state["vy"]) < -0.2 {
                let (p, r) = (real(&state["p"]), real(&state["r"]));
                dust(&mut state, p, r, real(&platform[1]));
                sound = Some("wood");
            }
            state["y"] = platform[1].clone();
            state["vy"] = json!(0.);
            state["ground"] = json!(true);
            state["jumping"] = json!(false);
            state["on"] = json!(index);
            if number(&platform[3]) == 3 && (real(&state["p"]) - real(&platform[0])).abs() < 0.75 {
                state["vy"] = json!(0.385);
                state["ground"] = json!(false);
                state["air"] = json!(9);
                state["bounce"] = state["clock"].clone();
                sound = Some("boing");
            }
            if number(&platform[3]) == 2 && state["falls"].get(&id).is_none() {
                state["falls"][&id] = state["clock"].clone();
                sound = Some("crumble");
            }
            if number(&platform[3]) == 4 && index as i64 > number(&state["home"]) {
                state["home"] = json!(index);
                state["flags"][&id] = json!(true);
                state["life"] = json!((number(&state["life"]) + 1).min(3));
                say(&mut state, "Checkpoint");
                sound = Some("light-sound");
            }
            if number(&platform[3]) == 5 {
                let time = number(&state["time"]);
                checkpoint = Some(win(&mut state, time));
                sound = Some("clear");
                state["summary"] = json!(format!(
                    "Time {}, best {} · Gems {} / {}",
                    clock_text(time),
                    clock_text(number(&state["best"])),
                    number(&state["got"]),
                    number(&state["got"]) + array(&state["gems"]).len() as i64
                ));
            }
        } else {
            state["ground"] = json!(false);
        }
        let clock = number(&state["clock"]);
        let old: Vec<_> = state["falls"]
            .as_object()
            .expect("falls")
            .iter()
            .filter(|(_, at)| clock - number(at) > 200)
            .map(|(id, _)| id.clone())
            .collect();
        for id in old {
            state["falls"].as_object_mut().expect("falls").remove(&id);
        }
        for index in 0..array(&state["gems"]).len() {
            let gem = &state["gems"][index];
            if (real(&gem[0]) - real(&state["p"])).abs() < 0.8
                && (real(&gem[1]) - real(&state["y"]) - 0.5).abs() < 0.95
            {
                state["gems"].as_array_mut().expect("gems").remove(index);
                state["got"] = json!(number(&state["got"]) + 1);
                sound = Some("coin-sound");
                break;
            }
        }
        for bird in array(&level["birds"]) {
            let p = real(&bird[0]) + math::sin(clock as f64 * real(&bird[3])) * real(&bird[2]);
            if number(&state["safe"]) == 0
                && (p - real(&state["p"])).abs() < 0.62
                && (real(&state["y"]) + 0.55 - real(&bird[1])).abs() < 0.75
                && (real(&state["r"]) - 5.).abs() < 0.9
            {
                state["life"] = json!(number(&state["life"]) - 1);
                state["safe"] = json!(80);
                state["vp"] = json!(if real(&state["p"]) < p { -0.13 } else { 0.13 });
                state["vy"] = json!(0.14);
                state["ground"] = json!(false);
                state["jumping"] = json!(true);
                sound = Some("oops");
            }
        }
        let home = number(&state["home"]) as usize;
        let on = number(&state["on"]).max(0) as usize;
        if real(&state["y"]) < real(&pad(&level, home)[1]) - 7.
            || real(&state["y"]) < real(&pad(&level, on)[1]) - 9.
        {
            state["life"] = json!(number(&state["life"]) - 1);
            state["safe"] = json!(60);
            sound = Some("oops");
            if number(&state["life"]) > 0 {
                state["p"] = pad(&level, home)[0].clone();
                state["r"] = json!(5.);
                state["y"] = pad(&level, home)[1].clone();
                state["vy"] = json!(0.);
                state["vp"] = json!(0.);
                state["vr"] = json!(0.);
                state["on"] = json!(home);
                state["ground"] = json!(true);
                state["jumping"] = json!(false);
            }
        }
        if number(&state["life"]) <= 0 {
            state["lost"] = json!(true);
            state["reason"] = json!("Out of hearts");
            state["summary"] = json!(format!(
                "You reached {}% of the way.",
                (real(&state["y"]) * 100. / real(&pads.last().expect("end")[1])).max(0.) as i64
            ));
        }
    }

    let mut poses = BTreeMap::new();
    let mut frames = BTreeMap::new();
    let clock = number(&state["clock"]);
    for (index, platform) in pads.iter().enumerate() {
        let kind = number(&platform[3]);
        if kind == 4 {
            let at = spot(
                real(&platform[0]) + real(&platform[2]) - 0.35,
                4.2,
                real(&platform[1]),
            );
            frames.insert(
                format!("flag-{index}"),
                u32::from(index as i64 <= number(&state["home"])),
            );
            poses.insert(format!("flag-{index}"), at);
        }
        if ![1, 2, 6].contains(&kind) {
            continue;
        }
        let since = since(&state, index);
        let age = since.map(|at| clock - at).unwrap_or(0);
        let drop = if age > 28 {
            (age - 28).pow(2) as f64 * 0.006
        } else if age > 0 {
            math::sin(age as f64 * 1.5) * 0.04
        } else {
            0.
        };
        let show = if kind == 6 {
            let tick = (clock + index as i64 * 47) % 210;
            tick < 110 || tick < 140 && tick / 4 % 2 == 0
        } else {
            age < 90
        };
        state["hidden"][format!("pad-{index}")] = json!(!show);
        poses.insert(
            format!("pad-{index}"),
            [
                0.,
                real(&platform[1]) - drop,
                0.,
                -pad_place(platform, index, clock) * 11.459156,
            ],
        );
    }
    for index in 0..array(&level["gems"]).len() {
        state["hidden"][format!("gem-{index}")] = json!(index >= array(&state["gems"]).len());
        if index < array(&state["gems"]).len() {
            let gem = &state["gems"][index];
            let mut at = spot(
                real(&gem[0]),
                5.,
                real(&gem[1]) + math::sin(clock as f64 * 0.06 + index as f64) * 0.1,
            );
            at[3] = (clock * 3 % 360) as f64;
            poses.insert(format!("gem-{index}"), at);
        }
    }
    for (index, bird) in array(&level["birds"]).iter().enumerate() {
        let mut at = spot(
            real(&bird[0]) + math::sin(clock as f64 * real(&bird[3])) * real(&bird[2]),
            5.,
            real(&bird[1]),
        );
        at[3] += if math::cos(clock as f64 * real(&bird[3])) > 0. {
            90.
        } else {
            -90.
        };
        poses.insert(format!("bird-{index}"), at);
        frames.insert(format!("bird-{index}"), (clock / 3 % 4) as u32);
    }
    let mut hero = spot(real(&state["p"]), real(&state["r"]), real(&state["y"]));
    hero[3] += real(&state["face"]);
    poses.insert("hero".to_owned(), hero);
    state["hidden"]["hero"] = json!(number(&state["safe"]) / 4 % 2 == 1 && state["done"] != true);
    let moves = real(&state["vp"]).abs() + real(&state["vr"]).abs() > 0.02;
    let frame = if state["won"] == true {
        if clock / 12 % 2 == 0 { 5 } else { 0 }
    } else if state["ground"] != true {
        if real(&state["vy"]) > 0. { 5 } else { 6 }
    } else if moves {
        1 + number(&state["stride"]) / 5 % 4
    } else {
        0
    };
    frames.insert("hero".to_owned(), frame as u32);
    let mut below = -1000.;
    if real(&state["r"]) < 6.2 {
        for (index, platform) in pads.iter().enumerate() {
            if real(&platform[1]) <= real(&state["y"]) + 0.01
                && real(&platform[1]) > below
                && (real(&state["p"]) - pad_place(platform, index, clock)).abs()
                    < real(&platform[2]) + 0.1
                && there(platform, index, clock, since(&state, index))
            {
                below = real(&platform[1]);
            }
        }
    }
    state["hidden"]["shade"] = json!(below < -900.);
    poses.insert(
        "shade".to_owned(),
        spot(real(&state["p"]), real(&state["r"]), below + 0.03),
    );
    for index in 0..4 {
        let show =
            index < array(&state["puffs"]).len() && clock - number(&state["puffs"][index][3]) < 18;
        state["hidden"][format!("dust-{index}")] = json!(!show);
        if show {
            let puff = &state["puffs"][index];
            poses.insert(
                format!("dust-{index}"),
                spot(real(&puff[0]), real(&puff[1]), real(&puff[2])),
            );
            frames.insert(
                format!("dust-{index}"),
                ((clock - number(&puff[3])) / 6) as u32,
            );
        }
    }
    state["view"] = json!(
        real(&state["view"])
            + (real(&state["p"]) + 1.3 + real(&state["vp"]) * 14. - real(&state["view"])) * 0.09
    );
    state["cy"] = json!(
        real(&state["cy"])
            + (real(&state["y"]) - real(&state["cy"]))
                * if real(&state["y"]) < real(&state["cy"]) {
                    0.16
                } else {
                    0.07
                }
    );
    let eye = spot(real(&state["view"]), 13.4, real(&state["cy"]) + 3.8);
    let camera = [
        eye[0],
        eye[1],
        eye[2],
        -real(&state["view"]) * 11.459156,
        -13.,
    ];
    state["counter"] = json!(format!(
        "Gems {} · {}% · {}",
        number(&state["got"]),
        (real(&state["y"]) * 100. / real(&pads.last().expect("end")[1])).max(0.) as i64,
        clock_text(number(&state["time"]))
    ));
    texts(&mut state);
    let mut output = TickOutputV1::state(state.clone());
    output.request(CommandV1::SceneState(state.clone()))?;
    for (entity, pose) in poses {
        output.request(CommandV1::Pose {
            entity,
            pose: PoseV1 {
                position: [pose[0], pose[1], pose[2]],
                yaw: pose[3],
            },
        })?;
    }
    for (entity, index) in frames {
        output.request(CommandV1::Frame { entity, index })?;
    }
    for (entity, hidden) in state["hidden"].as_object().expect("hidden") {
        output.request(CommandV1::Active {
            entity: entity.clone(),
            active: hidden != true,
        })?;
    }
    output.request(CommandV1::Camera(camera))?;
    if let Some(sound) = sound {
        output.request(CommandV1::Sound(sound.into()))?;
    }
    if let Some(checkpoint) = checkpoint {
        output.request(CommandV1::CheckpointData(checkpoint))?;
    }
    Ok(output)
}
