use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, TickInputV1, TickOutputV1, Value, json, math,
};

use gallery_sample_common::{array, number, real, texts, win};

fn line_point(line: &Value, at: f64) -> [f64; 4] {
    let points = array(line);
    let n = points.len() as i64;
    let index = at.floor() as i64;
    let t = at - index as f64;
    let i = index.rem_euclid(n) as usize;
    let a = &points[i];
    let b = &points[(i + 1) % points.len()];
    let dx = real(&b[0]) - real(&a[0]);
    let dy = real(&b[1]) - real(&a[1]);
    [real(&a[0]) + dx * t, real(&a[1]) + dy * t, dx, dy]
}

fn line_along(line: &Value, x: f64, y: f64, near: i64) -> [f64; 2] {
    let points = array(line);
    let n = points.len() as i64;
    let mut best = 1.0e9;
    let mut found = [near as f64, 0.];
    for k in near - 4..near + 5 {
        let i = k.rem_euclid(n) as usize;
        let a = &points[i];
        let b = &points[(i + 1) % points.len()];
        let wx = real(&b[0]) - real(&a[0]);
        let wy = real(&b[1]) - real(&a[1]);
        let size = wx * wx + wy * wy;
        let dx = x - real(&a[0]);
        let dy = y - real(&a[1]);
        let t = ((dx * wx + dy * wy) / size).clamp(0., 1.);
        let ex = dx - t * wx;
        let ey = dy - t * wy;
        let far = ex * ex + ey * ey;
        if far < best {
            best = far;
            found = [k as f64 + t, (wx * dy - wy * dx) / size.sqrt()];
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

fn dust(state: &mut Value, x: f64, y: f64) {
    let clock = number(&state["clock"]);
    let puffs = state["puffs"].as_array_mut().expect("puffs");
    puffs.push(json!([x, y, clock]));
    if puffs.len() > 12 {
        puffs.remove(0);
    }
}

fn say(state: &mut Value, message: String) {
    state["notice"] = json!(message);
    state["noticeEnd"] = json!(number(&state["clock"]) + 130);
}

pub(super) fn update(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    let level = state["level"].clone();
    if input.phase == PhaseV1::Enter {
        state["press"] = json!(false);
        state["drive"] = json!(true);
        state["puffs"] = json!([]);
        state["notice"] = level["name"].clone();
        state["noticeEnd"] = json!(60);
        let at = line_point(&level["line"], -7.);
        state["x"] = json!(at[0]);
        state["y"] = json!(at[1]);
        state["along"] = json!(-7.);
        state["offset"] = json!(0.);
        state["seg"] = json!(-7);
        state["heading"] = json!(math::atan2(at[2], -at[3]));
        for key in ["vx", "vy"] {
            state[key] = json!(0.);
        }
        for key in ["boost", "slip", "wait"] {
            state[key] = json!(0);
        }
        state["lap"] = json!(1);
        state["rank"] = json!(4);
        state["cars"] = json!(
            (0..3)
                .map(|i| {
                    let offset = [13., -13., 13.][i];
                    let side = [13., -13., 4.][i];
                    json!({"along":-5.2 + i as f64 * 1.8,
                        "offset":offset,"v":0.,"side":side,
                        "x":0.,"y":0.,"heading":0.,"done":false})
                })
                .collect::<Vec<_>>()
        );
        state["cx"] = state["x"].clone();
        state["cy"] = state["y"].clone();
    }
    if input.phase != PhaseV1::Step {
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        state["title"] = data["title"].clone();
        state["goal"] = data["goal"].clone();
        state["help"] = data["help"].clone();
        state["car"] = data["car"].clone();
    }
    let n = array(&level["line"]).len() as i64;
    let step = input.phase == PhaseV1::Step;
    let mut sound = None;
    let checkpoint = None;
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
        let mut fy = -math::cos(real(&state["heading"]));
        let mut ahead = real(&state["vx"]) * fx + real(&state["vy"]) * fy;
        let mut sideways = real(&state["vy"]) * fx - real(&state["vx"]) * fy;
        let off = real(&state["offset"]).abs() > 32.;
        for key in ["boost", "slip", "wait"] {
            state[key] = json!((number(&state[key]) - 1).max(0));
        }
        let top: f64 = if number(&state["boost"]) > 0 {
            4.5
        } else if off {
            1.5
        } else {
            3.25
        };
        // Rhai treats a value one representable step below the cap as equal
        // to it. Keep that boundary while the legacy race routes are ported.
        if gas && ahead < f64::from_bits(top.to_bits() - 1) {
            ahead = (ahead
                + if number(&state["boost"]) > 0 {
                    0.16
                } else {
                    0.022 + 0.03 * (1. - ahead / 3.6)
                })
            .min(top);
        } else if brake {
            ahead = (ahead - 0.08).max(-0.9);
        } else {
            ahead *= 0.987;
        }
        if ahead > top {
            ahead = (ahead - if off { 0.1 } else { 0.03 }).max(top);
        }
        let speed = ahead.abs();
        state["heading"] = json!(
            real(&state["heading"])
                + mx * 0.047
                    * (speed / 1.3).min(1.)
                    * if ahead < 0. { -1. } else { 1. }
                    * if speed > 3.4 { 0.85 } else { 1. }
        );
        sideways *= if number(&state["slip"]) > 0 {
            0.985
        } else {
            0.87
        };
        fx = math::sin(real(&state["heading"]));
        fy = -math::cos(real(&state["heading"]));
        state["vx"] = json!(fx * ahead - fy * sideways);
        state["vy"] = json!(fy * ahead + fx * sideways);
        state["x"] = json!(real(&state["x"]) + real(&state["vx"]));
        state["y"] = json!(real(&state["y"]) + real(&state["vy"]));
        if (off || sideways.abs() > 0.75) && speed > 1. && clock % 4 == 0 {
            let x = real(&state["x"]) - fx * 8.;
            let y = real(&state["y"]) - fy * 8.;
            dust(&mut state, x, y);
        }
        let at = line_along(
            &level["line"],
            real(&state["x"]),
            real(&state["y"]),
            number(&state["seg"]),
        );
        if at[1].abs() > 50. {
            let p = line_point(&level["line"], at[0]);
            let size = (p[2] * p[2] + p[3] * p[3]).sqrt();
            let push = (at[1].abs() - 50.) * if at[1] > 0. { 1. } else { -1. };
            state["x"] = json!(real(&state["x"]) + p[3] / size * push);
            state["y"] = json!(real(&state["y"]) - p[2] / size * push);
            let ux = p[2] / size;
            let uy = p[3] / size;
            let keep = real(&state["vx"]) * ux + real(&state["vy"]) * uy;
            state["vx"] = json!(ux * keep);
            state["vy"] = json!(uy * keep);
            let cross =
                math::sin(real(&state["heading"])) * uy + math::cos(real(&state["heading"])) * ux;
            state["heading"] = json!(real(&state["heading"]) + (cross * 0.2).clamp(-0.03, 0.03));
        }
        state["along"] = json!(at[0]);
        state["offset"] = json!(at[1]);
        state["seg"] = json!(at[0].floor() as i64);
        for boost in array(&level["boosts"]) {
            if (real(&boost[0]) - real(&state["x"])).abs() < 13.
                && (real(&boost[1]) - real(&state["y"])).abs() < 13.
                && number(&state["boost"]) < 30
            {
                state["boost"] = json!(50);
                sound = Some("rev");
            }
        }
        for puddle in array(&level["puddles"]) {
            if (real(&puddle[0]) - real(&state["x"])).abs() < 12.
                && (real(&puddle[1]) - real(&state["y"])).abs() < 9.
                && number(&state["slip"]) == 0
            {
                state["slip"] = json!(45);
                sound = Some("splash");
            }
        }
        // Rivals and finish ordering follow below.
    }
    finish_frame(input, state, level, n, step, race, sound, checkpoint)
}

fn finish_frame(
    input: TickInputV1,
    mut state: Value,
    level: Value,
    n: i64,
    step: bool,
    race: bool,
    mut sound: Option<&str>,
    mut checkpoint: Option<Value>,
) -> Result<TickOutputV1, ModuleErrorV1> {
    if step && race {
        for i in 0..3 {
            let mut rival = state["cars"][i].clone();
            let k = (real(&rival["along"]).floor() as i64).rem_euclid(n) as usize;
            let mut want =
                3.2 * real(&level["pace"]) * (1. + 0.035 * i as f64) * real(&level["ease"][k]);
            let lead = real(&rival["along"]) - real(&state["along"]);
            want *= 1. - (lead * 0.0028).clamp(-0.05, 0.08);
            if real(&rival["along"]) > (number(&level["laps"]) * n) as f64 {
                rival["done"] = json!(true);
            }
            if rival["done"] == true {
                want = 0.8;
            }
            rival["v"] = json!(real(&rival["v"]) + (want - real(&rival["v"])).clamp(-0.09, 0.036));
            rival["along"] = json!(real(&rival["along"]) + real(&rival["v"]) / 16.);
            let mut side = math::sin(real(&rival["along"]) * 0.09 + i as f64 * 2.1) * 15.;
            let mut near = vec![[real(&state["along"]), real(&state["offset"])]];
            for j in 0..3 {
                if j != i {
                    near.push([
                        real(&state["cars"][j]["along"]),
                        real(&state["cars"][j]["offset"]),
                    ]);
                }
            }
            for other in near {
                let gap = other[0] - real(&rival["along"]);
                if gap > 0. && gap < 3.2 && (other[1] - real(&rival["offset"])).abs() < 15. {
                    side = if other[1] > 0. {
                        other[1] - 19.
                    } else {
                        other[1] + 19.
                    };
                }
            }
            rival["offset"] = json!(
                real(&rival["offset"])
                    + ((side - real(&rival["offset"])) * 0.06).clamp(-0.55, 0.55)
            );
            state["cars"][i] = rival;
        }
    }
    for i in 0..3 {
        let mut rival = state["cars"][i].clone();
        let p = line_point(&level["line"], real(&rival["along"]));
        let q = line_point(&level["line"], real(&rival["along"]) + 1.);
        let size = (p[2] * p[2] + p[3] * p[3]).sqrt();
        rival["x"] = json!(p[0] - p[3] / size * real(&rival["offset"]));
        rival["y"] = json!(p[1] + p[2] / size * real(&rival["offset"]));
        rival["heading"] = json!(math::atan2(p[2] + q[2], -(p[3] + q[3])));
        let dx = real(&state["x"]) - real(&rival["x"]);
        let dy = real(&state["y"]) - real(&rival["y"]);
        let far = (dx * dx + dy * dy).sqrt().max(0.1);
        if step && race && far < 15. {
            state["x"] = json!(real(&state["x"]) + dx / far * (15. - far) * 0.6);
            state["y"] = json!(real(&state["y"]) + dy / far * (15. - far) * 0.6);
            state["vx"] = json!(real(&state["vx"]) + dx / far * 0.35);
            state["vy"] = json!(real(&state["vy"]) + dy / far * 0.35);
            if real(&state["along"]) < real(&rival["along"]) {
                state["vx"] = json!(real(&state["vx"]) * 0.94);
                state["vy"] = json!(real(&state["vy"]) * 0.94);
            } else {
                rival["v"] = json!(real(&rival["v"]) * 0.93);
            }
            if number(&state["wait"]) == 0 {
                state["wait"] = json!(25);
                sound = Some("skid");
            }
        }
        state["cars"][i] = rival;
    }
    if state["done"] != true {
        let mut rank = 1;
        for rival in array(&state["cars"]) {
            if real(&rival["along"]) > real(&state["along"]) {
                rank += 1;
            }
        }
        state["rank"] = json!(rank);
        let lap = ((real(&state["along"]) / n as f64).floor() as i64 + 1)
            .clamp(1, number(&level["laps"]));
        if lap > number(&state["lap"]) {
            state["lap"] = json!(lap);
            say(
                &mut state,
                if lap == number(&level["laps"]) {
                    "Final lap!".into()
                } else {
                    format!("Lap {lap}")
                },
            );
            sound = Some("lap");
        }
        if real(&state["along"]) >= (number(&level["laps"]) * n) as f64 {
            if rank == 1 {
                let time = number(&state["time"]);
                checkpoint = Some(win(&mut state, time));
                sound = Some("clear");
                state["summary"] = json!(format!(
                    "Time {}, best {}",
                    clock_text(time),
                    clock_text(number(&state["best"]))
                ));
            } else {
                state["lost"] = json!(true);
                state["reason"] = json!(format!("You came {}", place(rank)));
                state["summary"] = json!("Only the winner moves on. Use the arrows on the road.");
                sound = Some("oops");
            }
        }
    }
    let key = format!("drive-{}", number(&state["at"]));
    let best = state["saves"]["arcade"]["best"][&key].as_i64();
    state["counter"] = json!(format!(
        "Lap {} / {} · {} · {}",
        number(&state["lap"]),
        number(&level["laps"]),
        place(number(&state["rank"])),
        clock_text(number(&state["time"]))
    ));
    state["goal"] = json!(
        best.map(|score| format!("Best {}", clock_text(score)))
            .unwrap_or_else(|| "Finish first".into())
    );
    let vw = input.viewport[0] as i64;
    let vh = input.viewport[1] as i64;
    state["cx"] = json!(
        real(&state["cx"])
            + (real(&state["x"]) + real(&state["vx"]) * 16. - real(&state["cx"])) * 0.12
    );
    state["cy"] = json!(
        real(&state["cy"])
            + (real(&state["y"]) + real(&state["vy"]) * 16. - real(&state["cy"])) * 0.12
    );
    let cx = ((real(&state["cx"]) as i64) - vw / 2).min(1024 - vw).max(0);
    let cy = ((real(&state["cy"]) as i64) - vh / 2 + if vh > 330 { 24 } else { 0 })
        .min(896 - vh)
        .max(0);
    let origin = [number(&level["at"][0]), number(&level["at"][1])];
    let mut draw = Vec::new();
    let mut sprite = |a: i64, b: i64, c: i64, d: i64, x: i64, y: i64| {
        draw.push([a as i32, b as i32, c as i32, d as i32, x as i32, y as i32]);
    };
    sprite(
        origin[0] + cx,
        origin[1] + cy,
        vw.min(1024),
        vh.min(896),
        0,
        0,
    );
    let ox = number(&state["car"][0]);
    let oy = number(&state["car"][1]);
    for puff in array(&state["puffs"]) {
        let age = number(&state["clock"]) - number(&puff[2]);
        if age < 24 {
            sprite(
                ox + age / 8 * 16,
                oy + 96,
                16,
                16,
                real(&puff[0]) as i64 - 8 - cx,
                real(&puff[1]) as i64 - 8 - cy,
            );
        }
    }
    let mut all = Vec::new();
    for i in 0..3 {
        let rival = &state["cars"][i];
        all.push([
            real(&rival["x"]),
            real(&rival["y"]),
            real(&rival["heading"]),
            (i + 1) as f64,
        ]);
    }
    all.push([
        real(&state["x"]),
        real(&state["y"]),
        real(&state["heading"]),
        0.,
    ]);
    for car in &all {
        let turn = ((car[2] * 5.09296 + 0.5).floor() as i64).rem_euclid(32);
        sprite(
            ox + turn * 24,
            oy + car[3] as i64 * 24,
            24,
            24,
            car[0] as i64 - 12 - cx,
            car[1] as i64 - 12 - cy,
        );
    }
    if vw > 210 {
        let mx = 6 + i64::from(input.viewport_insets[3]);
        let my = 44 + i64::from(input.viewport_insets[0]);
        sprite(ox + number(&state["at"]) * 72, oy + 128, 72, 64, mx, my);
        for car in &all {
            sprite(
                ox + 48 + car[3] as i64 * 8,
                oy + 96,
                8,
                8,
                mx + 4 + car[0] as i64 / 16 - 3,
                my + 4 + car[1] as i64 / 16 - 3,
            );
        }
    }
    let clock = number(&state["clock"]);
    if clock > 49 && clock < 250 {
        sprite(
            ox + 96 + (3.min((clock - 50) / 50)) * 64,
            oy + 96,
            64,
            24,
            vw / 2 - 32,
            vh / 4,
        );
    }
    texts(&mut state);
    let mut output = TickOutputV1::state(state.clone());
    output.request(CommandV1::SceneState(state))?;
    output.request(CommandV1::Sprites(draw))?;
    if let Some(sound) = sound {
        output.request(CommandV1::Sound(sound.into()))?;
    }
    if let Some(checkpoint) = checkpoint {
        output.request(CommandV1::CheckpointData(checkpoint))?;
    }
    Ok(output)
}
