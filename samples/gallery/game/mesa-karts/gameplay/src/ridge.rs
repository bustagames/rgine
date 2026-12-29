use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, PoseV1, TickInputV1, TickOutputV1, Value, json, math,
};

use gallery_sample_common::{array, number, real, texts, win};

fn point(line: &Value, at: f64) -> [f64; 6] {
    let points = array(line);
    let n = points.len() as i64;
    let index = at.floor() as i64;
    let t = at - index as f64;
    let i = index.rem_euclid(n) as usize;
    let a = &points[i];
    let b = &points[(i + 1) % points.len()];
    let dx = real(&b[0]) - real(&a[0]);
    let dz = real(&b[1]) - real(&a[1]);
    let dy = real(&b[2]) - real(&a[2]);
    [
        real(&a[0]) + dx * t,
        real(&a[1]) + dz * t,
        dx,
        dz,
        real(&a[2]) + dy * t,
        dy,
    ]
}

fn along(line: &Value, x: f64, z: f64, near: i64) -> [f64; 2] {
    let points = array(line);
    let n = points.len() as i64;
    let mut best = 1e9;
    let mut found = [near as f64, 0.];
    for k in near - 3..near + 4 {
        let j = k.rem_euclid(n) as usize;
        let a = &points[j];
        let b = &points[(j + 1) % points.len()];
        let wx = real(&b[0]) - real(&a[0]);
        let wz = real(&b[1]) - real(&a[1]);
        let size = wx * wx + wz * wz;
        let dx = x - real(&a[0]);
        let dz = z - real(&a[1]);
        let t = ((dx * wx + dz * wz) / size).clamp(0., 1.);
        let ex = dx - t * wx;
        let ez = dz - t * wz;
        let far = ex * ex + ez * ez;
        if far < best {
            best = far;
            found = [k as f64 + t, (wx * dz - wz * dx) / size.sqrt()];
        }
    }
    found
}

fn place(rank: i64) -> &'static str {
    match rank {
        1 => "1st",
        2 => "2nd",
        3 => "3rd",
        _ => "4th",
    }
}
fn clock_text(ticks: i64) -> String {
    format!("{}:{:02}", ticks / 3600, ticks / 60 % 60)
}
fn lean(rise: f64) -> i64 {
    ((rise * 8.2 + 2.5).floor() as i64).clamp(0, 4)
}

fn dust(state: &mut Value, x: f64, y: f64, z: f64) {
    let clock = number(&state["clock"]);
    let puffs = state["puffs"].as_array_mut().expect("puffs");
    puffs.push(json!([x, y, z, clock]));
    if puffs.len() > 8 {
        puffs.remove(0);
    }
}

fn say(state: &mut Value, message: &str) {
    state["notice"] = json!(message);
    state["noticeEnd"] = json!(number(&state["clock"]) + 130);
}

fn pose(
    out: &mut TickOutputV1,
    entity: String,
    position: [f64; 3],
    yaw: f64,
) -> Result<(), ModuleErrorV1> {
    out.request(CommandV1::Pose {
        entity,
        pose: PoseV1 { position, yaw },
    })
}
fn frame(out: &mut TickOutputV1, entity: String, index: i64) -> Result<(), ModuleErrorV1> {
    out.request(CommandV1::Frame {
        entity,
        index: index as u32,
    })
}
fn visible(
    state: &mut Value,
    out: &mut TickOutputV1,
    entity: String,
    show: bool,
) -> Result<(), ModuleErrorV1> {
    state["hidden"][&entity] = json!(!show);
    out.request(CommandV1::Active {
        entity,
        active: show,
    })
}

pub(super) fn update(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        let level = state["level"].clone();
        state["press"] = json!(false);
        state["drive"] = json!(true);
        state["puffs"] = json!([]);
        state["noticeEnd"] = json!(60);
        let at = point(&level["line"], -3.6);
        for (key, value) in [
            ("x", json!(at[0])),
            ("z", json!(at[1])),
            ("y", json!(at[4])),
            ("vy", json!(0.)),
            ("air", json!(false)),
            ("rise", json!(at[5] / 4.)),
            ("along", json!(-3.6)),
            ("offset", json!(0.)),
            ("seg", json!(-4)),
            ("coins", json!(0)),
            ("taken", json!({})),
            ("heading", json!(math::atan2(at[2], -at[3]))),
            ("vx", json!(0.)),
            ("vz", json!(0.)),
            ("boost", json!(0)),
            ("wait", json!(0)),
            ("lap", json!(1)),
            ("rank", json!(4)),
            ("speed", json!(0.)),
        ] {
            state[key] = value;
        }
        state["cars"] = json!(
            (0..3)
                .map(|i| {
                    let offset = [2., -2., 2.][i];
                    json!({
                        "along":-2.7 + i as f64 * 0.9, "offset":offset,
                        "v":0., "x":0., "z":0.
                    })
                })
                .collect::<Vec<_>>()
        );
        state["view"] = state["heading"].clone();
        state["cy"] = state["y"].clone();
    }
    if input.phase != PhaseV1::Step {
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        state["title"] = data["title"].clone();
        state["goal"] = data["goal"].clone();
        state["help"] = data["help"].clone();
    }
    let level = state["level"].clone();
    let line = &level["line"];
    let n = array(line).len() as i64;
    let mut sound = None;
    let mut checkpoint = None;
    let step = input.phase == PhaseV1::Step;
    if step {
        state["clock"] = json!(number(&state["clock"]) + 1);
    }
    let clock = number(&state["clock"]);
    let race = clock > 200;
    if step && [50, 100, 150].contains(&clock) {
        sound = Some("count-in");
    }
    if step && clock == 201 {
        sound = Some("race-start");
    }
    let mut cars = array(&state["cars"]).to_vec();
    if step && race {
        if state["done"] != true {
            state["time"] = json!(number(&state["time"]) + 1);
        }
        let mut mx = f64::from(input.controls.movement[0]);
        let my = f64::from(input.controls.movement[1]);
        let mut gas = state["holding"] == true || my > 0.35;
        let brake = my < -0.45;
        if state["done"] == true {
            gas = false;
            mx = 0.;
        }
        let mut fx = math::sin(real(&state["heading"]));
        let mut fz = -math::cos(real(&state["heading"]));
        let mut ahead = real(&state["vx"]) * fx + real(&state["vz"]) * fz;
        let mut sideways = real(&state["vz"]) * fx - real(&state["vx"]) * fz;
        let off = real(&state["offset"]).abs() > 4.5 && state["air"] != true;
        state["boost"] = json!((number(&state["boost"]) - 1).max(0));
        state["wait"] = json!((number(&state["wait"]) - 1).max(0));
        let top: f64 = if number(&state["boost"]) > 0 {
            0.8
        } else if off {
            0.26
        } else {
            0.54 + number(&state["coins"]) as f64 * 0.006
        };
        if state["air"] != true {
            if gas && ahead + f64::EPSILON < top {
                ahead = (ahead
                    + if number(&state["boost"]) > 0 {
                        0.03
                    } else {
                        0.0075 * (1.15 - ahead / 0.62)
                    })
                .min(top);
            } else if brake {
                ahead = (ahead - 0.014).max(-0.16);
            } else {
                ahead *= 0.988;
            }
            if ahead > top {
                ahead = (ahead - if off { 0.018 } else { 0.005 }).max(top);
            }
        }
        let speed = ahead.abs();
        state["heading"] = json!(
            real(&state["heading"])
                + mx * 0.0335
                    * (speed / 0.22).min(1.)
                    * if ahead < 0. { -1. } else { 1. }
                    * if state["air"] == true { 0.35 } else { 1. }
        );
        if state["air"] != true {
            sideways *= 0.86;
        }
        fx = math::sin(real(&state["heading"]));
        fz = -math::cos(real(&state["heading"]));
        state["vx"] = json!(fx * ahead - fz * sideways);
        state["vz"] = json!(fz * ahead + fx * sideways);
        state["x"] = json!(real(&state["x"]) + real(&state["vx"]));
        state["z"] = json!(real(&state["z"]) + real(&state["vz"]));
        state["speed"] = json!(ahead);
        let at = along(
            line,
            real(&state["x"]),
            real(&state["z"]),
            number(&state["seg"]),
        );
        let p = point(line, at[0]);
        let size = (p[2] * p[2] + p[3] * p[3]).sqrt();
        if at[1].abs() > 8.4 {
            let push = (at[1].abs() - 8.4) * if at[1] > 0. { 1. } else { -1. };
            let ux = p[2] / size;
            let uz = p[3] / size;
            state["x"] = json!(real(&state["x"]) + uz * push);
            state["z"] = json!(real(&state["z"]) - ux * push);
            let keep = real(&state["vx"]) * ux + real(&state["vz"]) * uz;
            state["vx"] = json!(ux * keep);
            state["vz"] = json!(uz * keep);
            let cross =
                math::sin(real(&state["heading"])) * uz + math::cos(real(&state["heading"])) * ux;
            state["heading"] = json!(real(&state["heading"]) + (cross * 0.2).clamp(-0.03, 0.03));
        }
        state["along"] = json!(at[0]);
        state["offset"] = json!(at[1]);
        state["seg"] = json!(at[0].floor() as i64);
        let ground = p[4] - (real(&state["offset"]).abs() - 4.2).max(0.) * 0.2;
        if state["air"] == true {
            state["vy"] = json!(real(&state["vy"]) - 0.012);
            state["y"] = json!(real(&state["y"]) + real(&state["vy"]));
            if real(&state["y"]) <= ground {
                state["air"] = json!(false);
                if real(&state["vy"]) < -0.16 {
                    sound = Some("suspension");
                    let x = real(&state["x"]);
                    let z = real(&state["z"]);
                    for k in 0..3 {
                        dust(&mut state, x + (k as f64 - 1.) * 0.7, ground, z);
                    }
                }
                state["y"] = json!(ground);
                state["vy"] = json!(0.);
            }
        } else {
            let climb = ground - real(&state["y"]);
            if climb < real(&state["vy"]) - 0.02 && speed > 0.3 && real(&state["vy"]) > 0.02 {
                state["air"] = json!(true);
                state["vy"] = json!(real(&state["vy"]) * 1.25 + 0.03);
                state["y"] = json!(real(&state["y"]) + real(&state["vy"]));
            } else {
                state["vy"] = json!(climb);
                state["y"] = json!(ground);
            }
        }
        let road = p[5] / size;
        let rise = if state["air"] == true {
            (real(&state["vy"]) * 1.6).clamp(-0.25, 0.25)
        } else {
            road
        };
        state["rise"] = json!(real(&state["rise"]) + (rise - real(&state["rise"])) * 0.2);
        if (off || sideways.abs() > 0.13) && speed > 0.12 && state["air"] != true && clock % 5 == 0
        {
            let x = real(&state["x"]) - fx;
            let y = real(&state["y"]);
            let z = real(&state["z"]) - fz;
            dust(&mut state, x, y, z);
        }
        let part = real(&state["along"]).rem_euclid(n as f64);
        for boost in array(&level["boosts"]) {
            if (part - real(&boost[0])).abs() < 0.6
                && (real(&state["offset"]) - real(&boost[1])).abs() < 2.1
                && state["air"] != true
                && number(&state["boost"]) < 40
            {
                state["boost"] = json!(60);
                sound = Some("rev");
            }
        }
        for (i, coin) in array(&level["coins"]).iter().enumerate() {
            if (part - real(&coin[0])).abs() < 0.4
                && (real(&state["offset"]) - real(&coin[1])).abs() < 1.3
                && number(&state["taken"][i.to_string()]) != number(&state["lap"])
            {
                state["taken"][i.to_string()] = state["lap"].clone();
                state["coins"] = json!((number(&state["coins"]) + 1).min(10));
                sound = Some("coin-sound");
            }
        }
        for i in 0..3 {
            let mut car = cars[i].clone();
            let k = (real(&car["along"]).floor() as i64).rem_euclid(n) as usize;
            let mut want =
                0.55 * real(&level["pace"]) * (1. + 0.035 * i as f64) * real(&level["ease"][k]);
            let lead = real(&car["along"]) - real(&state["along"]);
            want *= 1. - (lead * 0.003).clamp(-0.05, 0.08);
            if real(&car["along"]) > number(&level["laps"]) as f64 * n as f64 {
                want = 0.14;
            }
            car["v"] = json!(real(&car["v"]) + (want - real(&car["v"])).clamp(-0.015, 0.0062));
            car["along"] = json!(real(&car["along"]) + real(&car["v"]) / 4.);
            let mut side = math::sin(real(&car["along"]) * 0.09 + i as f64 * 2.1) * 2.3;
            let mut near = vec![[real(&state["along"]), real(&state["offset"])]];
            for (j, other) in cars.iter().enumerate() {
                if j != i {
                    near.push([real(&other["along"]), real(&other["offset"])]);
                }
            }
            for other in near {
                let gap = other[0] - real(&car["along"]);
                if gap > 0. && gap < 2.2 && (other[1] - real(&car["offset"])).abs() < 2. {
                    side = if other[1] > 0. {
                        other[1] - 2.7
                    } else {
                        other[1] + 2.7
                    };
                }
            }
            car["offset"] = json!(
                real(&car["offset"]) + ((side - real(&car["offset"])) * 0.05).clamp(-0.08, 0.08)
            );
            cars[i] = car;
        }
    }
    let mut output = TickOutputV1::state(state.clone());
    frame(&mut output, "track".into(), number(&state["at"]))?;
    for i in 0..3 {
        let mut car = cars[i].clone();
        let p = point(line, real(&car["along"]));
        let q = point(line, real(&car["along"]) + 1.);
        let size = (p[2] * p[2] + p[3] * p[3]).sqrt();
        car["x"] = json!(p[0] - p[3] / size * real(&car["offset"]));
        car["z"] = json!(p[1] + p[2] / size * real(&car["offset"]));
        let dx = real(&state["x"]) - real(&car["x"]);
        let dz = real(&state["z"]) - real(&car["z"]);
        let distance = (dx * dx + dz * dz).sqrt().max(0.05);
        if step && race && distance < 1.75 && (real(&state["y"]) - p[4]).abs() < 1.2 {
            state["x"] = json!(real(&state["x"]) + dx / distance * (1.75 - distance) * 0.6);
            state["z"] = json!(real(&state["z"]) + dz / distance * (1.75 - distance) * 0.6);
            state["vx"] = json!(real(&state["vx"]) + dx / distance * 0.05);
            state["vz"] = json!(real(&state["vz"]) + dz / distance * 0.05);
            if real(&state["along"]) < real(&car["along"]) {
                state["vx"] = json!(real(&state["vx"]) * 0.94);
                state["vz"] = json!(real(&state["vz"]) * 0.94);
            } else {
                car["v"] = json!(real(&car["v"]) * 0.93);
            }
            if number(&state["wait"]) == 0 {
                state["wait"] = json!(25);
                sound = Some("skid");
            }
        }
        cars[i] = car.clone();
        pose(
            &mut output,
            format!("rival-{i}"),
            [real(&car["x"]), p[4], real(&car["z"])],
            math::atan2(p[2] + q[2], -(p[3] + q[3])) * 57.29578,
        )?;
        frame(&mut output, format!("rival-{i}"), lean(p[5] / size))?;
        pose(
            &mut output,
            format!("shade-{}", i + 1),
            [real(&car["x"]), p[4] + 0.05, real(&car["z"])],
            0.,
        )?;
    }
    state["cars"] = json!(cars.clone());
    if state["done"] != true {
        let rank = 1 + cars
            .iter()
            .filter(|car| real(&car["along"]) > real(&state["along"]))
            .count() as i64;
        state["rank"] = json!(rank);
        let lap = ((real(&state["along"]) / n as f64).floor() as i64 + 1)
            .clamp(1, number(&level["laps"]));
        if lap > number(&state["lap"]) {
            state["lap"] = json!(lap);
            say(
                &mut state,
                if lap == number(&level["laps"]) {
                    "Final lap!"
                } else {
                    "Lap"
                },
            );
            if lap != number(&level["laps"]) {
                say(&mut state, &format!("Lap {lap}"));
            }
            sound = Some("lap");
        }
        if real(&state["along"]) >= (number(&level["laps"]) * n) as f64 {
            if rank == 1 {
                let score = number(&state["time"]);
                checkpoint = Some(win(&mut state, score));
                sound = Some("clear");
                state["summary"] = json!(format!(
                    "Time {}, best {}",
                    clock_text(score),
                    clock_text(number(&state["best"]))
                ));
            } else {
                state["lost"] = json!(true);
                state["reason"] = json!(format!("You came {}", place(rank)));
                state["summary"] = json!("Only the winner moves on. Coins make your car faster.");
                sound = Some("oops");
            }
        }
    }
    let best = state["saves"]["arcade"]["best"][format!("kart-{}", number(&state["at"]))].as_i64();
    state["counter"] = json!(format!(
        "Lap {} / {} · {} · Coins {} · {}",
        number(&state["lap"]),
        number(&level["laps"]),
        place(number(&state["rank"])),
        number(&state["coins"]),
        clock_text(number(&state["time"]))
    ));
    state["goal"] = json!(best.map_or_else(
        || "Finish first".to_owned(),
        |best| format!("Best {}", clock_text(best))
    ));
    state["view"] = json!(
        real(&state["view"])
            + (real(&state["heading"]) - real(&state["view"])) * 0.11
            + if state["done"] == true { 0.012 } else { 0. }
    );
    state["cy"] = json!(real(&state["cy"]) + (real(&state["y"]) - real(&state["cy"])) * 0.16);
    let back = 5.6 + real(&state["speed"]) * 2.2;
    output.request(CommandV1::Camera([
        real(&state["x"]) - math::sin(real(&state["view"])) * back,
        real(&state["cy"]) + 2.7,
        real(&state["z"]) + math::cos(real(&state["view"])) * back,
        real(&state["view"]) * 57.29578,
        -12. + real(&state["rise"]) * 14.,
    ]))?;
    pose(
        &mut output,
        "hero".into(),
        [real(&state["x"]), real(&state["y"]), real(&state["z"])],
        real(&state["heading"]) * 57.29578,
    )?;
    frame(&mut output, "hero".into(), lean(real(&state["rise"])))?;
    let below = point(line, real(&state["along"]))[4];
    pose(
        &mut output,
        "shade-0".into(),
        [real(&state["x"]), below + 0.06, real(&state["z"])],
        0.,
    )?;
    let part = real(&state["along"]).rem_euclid(n as f64);
    let mut slot = 0;
    for (i, coin) in array(&level["coins"]).iter().enumerate() {
        let mut ahead = real(&coin[0]) - part;
        if ahead < -4. {
            ahead += n as f64;
        }
        if slot < 10
            && ahead > -2.
            && ahead < 26.
            && number(&state["taken"][i.to_string()]) != number(&state["lap"])
        {
            let p = point(line, real(&coin[0]));
            let size = (p[2] * p[2] + p[3] * p[3]).sqrt();
            let entity = format!("coin-{slot}");
            pose(
                &mut output,
                entity.clone(),
                [
                    p[0] - p[3] / size * real(&coin[1]),
                    p[4] + 0.1,
                    p[1] + p[2] / size * real(&coin[1]),
                ],
                (clock * 4 + i as i64 * 20) as f64 % 360.,
            )?;
            visible(&mut state, &mut output, entity, true)?;
            slot += 1;
        }
    }
    for i in slot..10 {
        visible(&mut state, &mut output, format!("coin-{i}"), false)?;
    }
    for i in 0..8 {
        let puff = array(&state["puffs"]).get(i).cloned();
        let show = puff.as_ref().is_some_and(|p| clock - number(&p[3]) < 21);
        let entity = format!("dust-{i}");
        visible(&mut state, &mut output, entity.clone(), show)?;
        if let Some(p) = puff.filter(|_| show) {
            let age = clock - number(&p[3]);
            pose(
                &mut output,
                entity.clone(),
                [real(&p[0]), real(&p[1]) + age as f64 * 0.025, real(&p[2])],
                0.,
            )?;
            frame(&mut output, entity, age / 7)?;
        }
    }
    let vw = i64::from(input.viewport[0]);
    let vh = i64::from(input.viewport[1]);
    let mut draw = Vec::new();
    if vw > 210 {
        let mx = 6 + i64::from(input.viewport_insets[3]);
        let my = 44 + i64::from(input.viewport_insets[0]);
        draw.push([
            (number(&state["at"]) * 72) as i32,
            32,
            72,
            64,
            mx as i32,
            my as i32,
        ]);
        let mut all = cars
            .iter()
            .enumerate()
            .map(|(i, car)| [real(&car["x"]), real(&car["z"]), (i + 1) as f64])
            .collect::<Vec<_>>();
        all.push([real(&state["x"]), real(&state["z"]), 0.]);
        for car in all {
            draw.push([
                (48 + car[2] as i64 * 8) as i32,
                0,
                8,
                8,
                (mx + 5 + ((car[0] + 144.) / 4.6) as i64 - 3) as i32,
                (my + 5 + ((car[1] + 144.) / 5.2) as i64 - 3) as i32,
            ]);
        }
    }
    if clock > 49 && clock < 250 {
        draw.push([
            (96 + ((clock - 50) / 50).min(3) * 64) as i32,
            0,
            64,
            24,
            (vw / 2 - 32) as i32,
            (vh / 4) as i32,
        ]);
    }
    texts(&mut state);
    let mut result = TickOutputV1::state(state.clone());
    result.request(CommandV1::SceneState(state))?;
    for command in output.into_parts().1 {
        result.request(command)?;
    }
    result.request(CommandV1::Sprites(draw))?;
    if let Some(sound) = sound {
        result.request(CommandV1::Sound(sound.into()))?;
    }
    if let Some(checkpoint) = checkpoint {
        result.request(CommandV1::CheckpointData(checkpoint))?;
    }
    Ok(result)
}
