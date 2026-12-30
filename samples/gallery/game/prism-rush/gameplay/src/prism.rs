use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, PoseV1, TickInputV1, TickOutputV1, Value, json, math,
};

use gallery_sample_common::{array, number, real, texts, win};

fn solid(rows: &Value, x: f64, z: f64) -> bool {
    let c = (x / 3.).floor() as i64;
    let r = (z / 3.).floor() as i64;
    c < 0 || r < 0 || r >= array(rows).len() as i64 || (number(&rows[r as usize]) >> c) & 1 == 1
}

fn wall_distance(rows: &Value, x: f64, z: f64, dx: f64, dz: f64, most: f64) -> f64 {
    let mut c = (x / 3.).floor() as i64;
    let mut r = (z / 3.).floor() as i64;
    let mut cs = 1;
    let mut rs = 1;
    let mut cn = 1e9;
    let mut rn = 1e9;
    let mut cd = 1e9;
    let mut rd = 1e9;
    if dx > 0.00001 {
        cd = 3. / dx;
        cn = ((c + 1) as f64 * 3. - x) / dx;
    } else if dx < -0.00001 {
        cs = -1;
        cd = -3. / dx;
        cn = (c as f64 * 3. - x) / dx;
    }
    if dz > 0.00001 {
        rd = 3. / dz;
        rn = ((r + 1) as f64 * 3. - z) / dz;
    } else if dz < -0.00001 {
        rs = -1;
        rd = -3. / dz;
        rn = (r as f64 * 3. - z) / dz;
    }
    loop {
        let at;
        if cn < rn {
            at = cn;
            cn += cd;
            c += cs;
        } else {
            at = rn;
            rn += rd;
            r += rs;
        }
        if at > most {
            return most;
        }
        if c < 0
            || r < 0
            || r >= array(rows).len() as i64
            || (number(&rows[r as usize]) >> c) & 1 == 1
        {
            return at;
        }
    }
}

fn sees(rows: &Value, x: f64, z: f64, a: f64, b: f64) -> bool {
    let dx = a - x;
    let dz = b - z;
    let far = (dx * dx + dz * dz).sqrt().max(0.01);
    wall_distance(rows, x, z, dx / far, dz / far, far) >= far - 0.01
}

fn hits(from: [f64; 3], ray: [f64; 3], at: [f64; 3], size: f64) -> f64 {
    let a = at[0] - from[0];
    let b = at[1] - from[1];
    let c = at[2] - from[2];
    let along = a * ray[0] + b * ray[1] + c * ray[2];
    if along < 0. || a * a + b * b + c * c - along * along > size * size {
        -1.
    } else {
        along
    }
}

fn prism_at(p: &Value, i: usize, clock: i64) -> [f64; 3] {
    let t = clock as f64 * 0.022 + i as f64 * 1.7;
    match number(&p[2]) {
        1 => [
            real(&p[0]) + math::cos(t) * 1.15,
            1.7,
            real(&p[1]) + math::sin(t) * 1.15,
        ],
        2 => [real(&p[0]), 1.9 + math::sin(t * 1.3) * 1.15, real(&p[1])],
        _ => [real(&p[0]), 1.55 + math::sin(t * 2.) * 0.08, real(&p[1])],
    }
}

fn burst(state: &mut Value, at: [f64; 3]) {
    let clock = number(&state["clock"]);
    let bursts = state["bursts"].as_array_mut().expect("bursts");
    bursts.push(json!([at[0], at[1], at[2], clock]));
    if bursts.len() > 6 {
        bursts.remove(0);
    }
}

fn throw_orb(state: &mut Value, at: [f64; 3], velocity: [f64; 3]) {
    let orbs = state["orbs"].as_array_mut().expect("orbs");
    if orbs.len() < 20 {
        orbs.push(json!([
            at[0],
            at[1],
            at[2],
            velocity[0],
            velocity[1],
            velocity[2]
        ]));
    }
}

fn hurt(state: &mut Value) -> bool {
    if number(&state["safe"]) > 0 || state["done"] == true {
        return false;
    }
    state["life"] = json!(number(&state["life"]) - 1);
    state["safe"] = json!(60);
    if number(&state["life"]) <= 0 {
        state["lost"] = json!(true);
        state["reason"] = json!("Out of hearts");
        state["summary"] = json!("Step aside when a sentry glows red.");
    }
    true
}

fn say(state: &mut Value, message: &str) {
    state["notice"] = json!(message);
    state["noticeEnd"] = json!(number(&state["clock"]) + 130);
}

fn clock_text(ticks: i64) -> String {
    format!("{}:{:02}", ticks / 3600, ticks / 60 % 60)
}

fn pose(
    output: &mut TickOutputV1,
    entity: String,
    position: [f64; 3],
    yaw: f64,
) -> Result<(), ModuleErrorV1> {
    output.request(CommandV1::Pose {
        entity,
        pose: PoseV1 { position, yaw },
    })
}

fn frame(output: &mut TickOutputV1, entity: String, index: i64) -> Result<(), ModuleErrorV1> {
    output.request(CommandV1::Frame {
        entity,
        index: index as u32,
    })
}

fn hidden(
    state: &mut Value,
    output: &mut TickOutputV1,
    entity: String,
    hide: bool,
) -> Result<(), ModuleErrorV1> {
    state["hidden"][&entity] = json!(hide);
    output.request(CommandV1::Active {
        entity,
        active: !hide,
    })
}

pub(super) fn update(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        let temple = &data["temple"];
        state["elsewhere"] = json!(number(&state["at"]) != number(&data["index"]));
        state["aim"] = json!(true);
        state["fixed"] = json!(false);
        state["rows"] = temple["rows"].clone();
        for (key, value) in [
            ("life", json!(5)),
            ("safe", json!(0)),
            ("wait", json!(0)),
            ("kick", json!(0)),
            ("stage", json!(0)),
            ("open", json!(0)),
            ("broken", json!(0)),
            ("great", json!(24)),
            ("fight", json!(0)),
            ("flash", json!(0)),
            ("shown", json!([])),
            ("orbs", json!([])),
            ("bursts", json!([])),
            ("guards", json!([true, true, true])),
        ] {
            state[key] = value;
        }
        state["prisms"] = json!(vec![true; array(&temple["prisms"]).len()]);
        state["sentries"] = json!(vec![json!([2, 60, 0]); array(&temple["sentries"]).len()]);
        state["hearts"] = json!(vec![true; array(&temple["hearts"]).len()]);
        state["notice"] = temple["name"].clone();
        state["noticeEnd"] = json!(120);
    }
    if input.phase != PhaseV1::Step {
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        state["title"] = data["title"].clone();
        state["help"] = data["help"].clone();
        state["level"] = data["temple"].clone();
    }
    if input.phase == PhaseV1::Step && state["elsewhere"] == true {
        let at = number(&state["at"]) as usize;
        let scene = array(&state["scenes"])
            .get(at)
            .and_then(Value::as_str)
            .unwrap_or("aim")
            .to_owned();
        let next = json!({"saves":state["saves"],"at":at});
        let mut output = TickOutputV1::state(state);
        output.request(CommandV1::SceneState(next))?;
        output.request(CommandV1::Transition(scene))?;
        return Ok(output);
    }
    let level = state["level"].clone();
    let from = input.view_origin.map(f64::from);
    let ray = input.view_direction.map(f64::from);
    let mut sound: Option<&str> = None;
    let mut checkpoint = None;
    let mut active = Vec::new();
    let now = number(&state["clock"]) as f64;
    let boss = number(&state["stage"]) >= array(&level["gates"]).len() as i64;
    let gx = real(&level["great"][0]);
    let gz = real(&level["great"][1]);
    let gy = 1.95 + math::sin(now * 0.03) * 0.15;
    if input.phase == PhaseV1::Step {
        state["clock"] = json!(number(&state["clock"]) + 1);
    }
    if input.phase == PhaseV1::Step && state["done"] != true {
        state["time"] = json!(number(&state["time"]) + 1);
        for key in ["safe", "wait", "kick", "flash"] {
            state[key] = json!((number(&state[key]) - 1).max(0));
        }
        let x = from[0];
        let z = from[2];
        let fire = state["holding"] == true || input.held("interact") || input.action("interact");
        if fire && number(&state["wait"]) == 0 {
            state["wait"] = json!(11);
            state["kick"] = json!(8);
            sound = Some("zap");
            let flat = (ray[0] * ray[0] + ray[2] * ray[2]).sqrt().max(0.001);
            let mut reach =
                wall_distance(&state["rows"], x, z, ray[0] / flat, ray[2] / flat, 45.) / flat;
            let mut what = "";
            let mut which = 0;
            let mut at = [0.; 3];
            for (i, p) in array(&level["prisms"]).iter().enumerate() {
                if state["prisms"][i] != true || number(&p[3]) > number(&state["stage"]) {
                    continue;
                }
                let point = prism_at(p, i, number(&state["clock"]));
                let far = hits(from, ray, point, 0.68);
                if far >= 0. && far < reach {
                    reach = far;
                    what = "prism";
                    which = i;
                    at = point;
                }
            }
            for (i, p) in array(&level["sentries"]).iter().enumerate() {
                if number(&state["sentries"][i][0]) <= 0 {
                    continue;
                }
                let point = [real(&p[0]), 1.9, real(&p[1])];
                let far = hits(from, ray, point, 0.85);
                if far >= 0. && far < reach {
                    reach = far;
                    what = "sentry";
                    which = i;
                    at = point;
                }
            }
            if boss {
                let far = hits(from, ray, [gx, gy, gz], 1.15);
                if far >= 0. && far < reach + 0.9 {
                    reach = far;
                    what = "great";
                    at = [
                        from[0] + ray[0] * far,
                        from[1] + ray[1] * far,
                        from[2] + ray[2] * far,
                    ];
                }
                for i in 0..3 {
                    if state["guards"][i] != true {
                        continue;
                    }
                    let t = now * 0.024 + i as f64 * 2.0944;
                    let point = [gx + math::cos(t) * 1.9, gy, gz + math::sin(t) * 1.9];
                    let far = hits(from, ray, point, 0.6);
                    if far >= 0. && far < reach + 0.9 {
                        reach = far;
                        what = "guard";
                        which = i;
                        at = point;
                    }
                }
            }
            match what {
                "prism" => {
                    state["prisms"][which] = json!(false);
                    state["broken"] = json!(number(&state["broken"]) + 1);
                    burst(&mut state, at);
                    sound = Some("shatter");
                }
                "sentry" => {
                    let life = number(&state["sentries"][which][0]) - 1;
                    state["sentries"][which][0] = json!(life);
                    state["sentries"][which][2] = json!(8);
                    burst(&mut state, at);
                    sound = Some(if life == 0 { "boom" } else { "splat" });
                }
                "guard" => {
                    state["guards"][which] = json!(false);
                    burst(&mut state, at);
                    sound = Some("splat");
                }
                "great" => {
                    burst(&mut state, at);
                    if array(&state["guards"]).contains(&json!(true)) {
                        if number(&state["clock"]) > number(&state["noticeEnd"]) {
                            say(&mut state, "Break its three guards first");
                        }
                    } else {
                        let great = number(&state["great"]) - 1;
                        state["great"] = json!(great);
                        state["flash"] = json!(6);
                        sound = Some("splat");
                        if [8, 16].contains(&great) {
                            state["guards"] = json!([true, true, true]);
                            say(&mut state, "The guards return");
                        }
                        if great == 0 {
                            for k in 0..5 {
                                let k = k as f64;
                                burst(
                                    &mut state,
                                    [
                                        gx + math::cos(k * 1.26) * 0.9,
                                        gy + math::sin(k * 2.) * 0.9,
                                        gz + math::sin(k * 1.26) * 0.9,
                                    ],
                                );
                            }
                            state["orbs"] = json!([]);
                            let score = number(&state["time"]);
                            checkpoint = Some(win(&mut state, score));
                            sound = Some("awaken");
                            state["summary"] = json!(format!(
                                "Time {}, best {}",
                                clock_text(score),
                                clock_text(number(&state["best"]))
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        if number(&state["open"]) > 0 {
            let opening = number(&state["open"]) + 1;
            state["open"] = json!(opening);
            if opening == 28 {
                let stage = number(&state["stage"]) as usize;
                let gate = &level["gates"][stage];
                active.push(format!("lock-{stage}"));
                for cell in array(&gate["cells"]) {
                    let row = number(&cell[1]) as usize;
                    state["rows"][row] =
                        json!(number(&state["rows"][row]) - (1 << number(&cell[0])));
                }
                state["stage"] = json!(stage + 1);
                state["open"] = json!(0);
            }
        } else if (number(&state["stage"]) as usize) < array(&level["gates"]).len() {
            let left = array(&level["prisms"])
                .iter()
                .enumerate()
                .filter(|(i, p)| {
                    state["prisms"][*i] == true && number(&p[3]) <= number(&state["stage"])
                })
                .count();
            if left == 0 {
                state["open"] = json!(1);
                sound = Some("door");
                say(&mut state, "The gate opens");
            }
        }
        for (i, p) in array(&level["sentries"]).iter().enumerate() {
            let mut foe = state["sentries"][i].clone();
            if number(&foe[0]) <= 0 || number(&p[2]) > number(&state["stage"]) {
                continue;
            }
            foe[2] = json!((number(&foe[2]) - 1).max(0));
            let dx = x - real(&p[0]);
            let dz = z - real(&p[1]);
            let far = (dx * dx + dz * dz).sqrt().max(0.1);
            if number(&foe[1]) > 24
                || far < 20. && sees(&state["rows"], real(&p[0]), real(&p[1]), x, z)
            {
                foe[1] = json!(number(&foe[1]) - 1);
            } else {
                foe[1] = json!(number(&foe[1]).max(25));
            }
            if number(&foe[1]) <= 0 {
                foe[1] = json!(105);
                sound = Some("throw");
                throw_orb(
                    &mut state,
                    [
                        real(&p[0]) + dx / far * 0.7,
                        1.9,
                        real(&p[1]) + dz / far * 0.7,
                    ],
                    [
                        dx / far * 0.12,
                        (from[1] - 0.25 - 1.9) / far * 0.12,
                        dz / far * 0.12,
                    ],
                );
            }
            state["sentries"][i] = foe;
        }
        if boss && state["won"] != true {
            let dx = x - gx;
            let dz = z - gz;
            let far = (dx * dx + dz * dz).sqrt().max(0.1);
            if number(&state["fight"]) > 0 || far < 9. && sees(&state["rows"], gx, gz, x, z) {
                if number(&state["fight"]) == 0 {
                    say(&mut state, "The Great Prism wakes");
                    sound = Some("boom");
                }
                let fight = number(&state["fight"]) + 1;
                state["fight"] = json!(fight);
                let beat = if number(&state["great"]) <= 8 { 75 } else { 95 };
                if fight % beat == beat - 1 {
                    sound = Some("throw");
                    if fight / beat % 2 == 0 {
                        for k in [-0.32_f64, 0., 0.32] {
                            let a = dx / far * math::cos(k) - dz / far * math::sin(k);
                            let b = dx / far * math::sin(k) + dz / far * math::cos(k);
                            throw_orb(
                                &mut state,
                                [gx + a, gy, gz + b],
                                [a * 0.13, (from[1] - 0.25 - gy) / far * 0.13, b * 0.13],
                            );
                        }
                    } else {
                        for k in 0..8 {
                            let angle = k as f64 * 0.7854 + fight as f64 * 0.01;
                            throw_orb(
                                &mut state,
                                [gx + math::cos(angle), gy - 0.3, gz + math::sin(angle)],
                                [math::cos(angle) * 0.09, -0.004, math::sin(angle) * 0.09],
                            );
                        }
                    }
                }
            }
        }
        let mut flying = Vec::new();
        for mut orb in array(&state["orbs"]).to_vec() {
            for k in 0..3 {
                orb[k] = json!(real(&orb[k]) + real(&orb[k + 3]));
            }
            let a = real(&orb[0]) - x;
            let b = real(&orb[2]) - z;
            let c = real(&orb[1]) - from[1] + 0.35;
            if a * a + b * b < 0.3 && c.abs() < 0.95 {
                if hurt(&mut state) {
                    sound = Some("oops");
                }
            } else if real(&orb[1]) > 0.1 && !solid(&state["rows"], real(&orb[0]), real(&orb[2])) {
                flying.push(orb);
            }
        }
        state["orbs"] = json!(flying);
        for (i, heart) in array(&level["hearts"]).iter().enumerate() {
            let a = real(&heart[0]) - x;
            let b = real(&heart[1]) - z;
            if state["hearts"][i] == true && number(&state["life"]) < 5 && a * a + b * b < 1.4 {
                state["hearts"][i] = json!(false);
                state["life"] = json!(number(&state["life"]) + 1);
                sound = Some("light-sound");
            }
        }
    }
    let mut output = TickOutputV1::state(state.clone());
    for entity in active {
        output.request(CommandV1::Active {
            entity,
            active: false,
        })?;
    }
    let clock = number(&state["clock"]);
    let turn = (clock * 2 % 360) as f64;
    for (i, prism) in array(&level["prisms"]).iter().enumerate() {
        let entity = format!("prism-{i}");
        let visible = state["prisms"][i] == true;
        hidden(&mut state, &mut output, entity.clone(), !visible)?;
        if visible {
            pose(&mut output, entity, prism_at(prism, i, clock), turn)?;
        }
    }
    for (i, sentry) in array(&level["sentries"]).iter().enumerate() {
        let entity = format!("sentry-{i}");
        let foe = state["sentries"][i].clone();
        let hide = number(&foe[0]) <= 0 || number(&foe[2]) / 2 % 2 == 1;
        hidden(&mut state, &mut output, entity.clone(), hide)?;
        pose(
            &mut output,
            entity.clone(),
            [
                real(&sentry[0]),
                1.9 + math::sin(now * 0.05 + i as f64) * 0.08,
                real(&sentry[1]),
            ],
            math::atan2(from[0] - real(&sentry[0]), real(&sentry[1]) - from[2]).to_degrees(),
        )?;
        frame(
            &mut output,
            entity,
            if number(&foe[1]) < 24 { 1 } else { 0 },
        )?;
    }
    for (i, gate) in array(&level["gates"]).iter().enumerate() {
        let up = if i < number(&state["stage"]) as usize {
            1.
        } else if i == number(&state["stage"]) as usize {
            number(&state["open"]) as f64 / 28.
        } else {
            0.
        };
        pose(
            &mut output,
            format!("gate-{i}"),
            [real(&gate["at"][0]), -up * 4.3, real(&gate["at"][1])],
            real(&gate["yaw"]),
        )?;
    }
    for (i, heart) in array(&level["hearts"]).iter().enumerate() {
        let entity = format!("heart-{i}");
        let hide = state["hearts"][i] != true;
        hidden(&mut state, &mut output, entity.clone(), hide)?;
        pose(
            &mut output,
            entity,
            [
                real(&heart[0]),
                0.9 + math::sin(now * 0.05) * 0.08,
                real(&heart[1]),
            ],
            turn,
        )?;
    }
    let hide_great = state["won"] == true || number(&state["flash"]) % 4 > 1;
    hidden(&mut state, &mut output, "great".into(), hide_great)?;
    pose(&mut output, "great".into(), [gx, gy, gz], turn * 0.5)?;
    let great = number(&state["great"]);
    frame(
        &mut output,
        "great".into(),
        if great > 16 {
            0
        } else if great > 8 {
            1
        } else {
            2
        },
    )?;
    for i in 0..3 {
        let t = now * 0.024 + i as f64 * 2.0944;
        let entity = format!("guard-{i}");
        let hide = state["guards"][i] != true || state["won"] == true;
        hidden(&mut state, &mut output, entity.clone(), hide)?;
        pose(
            &mut output,
            entity,
            [gx + math::cos(t) * 1.9, gy, gz + math::sin(t) * 1.9],
            turn,
        )?;
    }
    for i in 0..20 {
        let entity = format!("orb-{i}");
        let orb = array(&state["orbs"]).get(i).cloned();
        hidden(&mut state, &mut output, entity.clone(), orb.is_none())?;
        if let Some(orb) = orb {
            pose(
                &mut output,
                entity,
                [real(&orb[0]), real(&orb[1]), real(&orb[2])],
                turn * 5.,
            )?;
        }
    }
    for i in 0..6 {
        let entity = format!("burst-{i}");
        let burst = array(&state["bursts"]).get(i).cloned();
        let show = burst.as_ref().is_some_and(|p| clock - number(&p[3]) < 18);
        hidden(&mut state, &mut output, entity.clone(), !show)?;
        if let Some(burst) = burst.filter(|_| show) {
            pose(
                &mut output,
                entity.clone(),
                [real(&burst[0]), real(&burst[1]), real(&burst[2])],
                0.,
            )?;
            frame(&mut output, entity, (clock - number(&burst[3])) / 6)?;
        }
    }
    let flat = (ray[0] * ray[0] + ray[2] * ray[2]).sqrt().max(0.01);
    let right = [-ray[2] / flat, ray[0] / flat];
    let up = [-ray[0] * ray[1] / flat, flat, -ray[2] * ray[1] / flat];
    let yaw = math::atan2(ray[0], -ray[2]).to_degrees();
    let moves = input.controls.movement[0].abs() + input.controls.movement[1].abs() > 0.1;
    let sway = if moves {
        math::sin(now * 0.2) * 0.007
    } else {
        0.
    };
    let ahead = 0.42 - number(&state["kick"]) as f64 * 0.007;
    let side = 0.15 + sway;
    let down = 0.13 + sway.abs();
    let hide_wand = state["done"] == true;
    let hide_spark = number(&state["kick"]) < 6;
    hidden(&mut state, &mut output, "wand".into(), hide_wand)?;
    hidden(&mut state, &mut output, "spark".into(), hide_spark)?;
    pose(
        &mut output,
        "wand".into(),
        [
            from[0] + ray[0] * ahead + right[0] * side - up[0] * down,
            from[1] + ray[1] * ahead - up[1] * down,
            from[2] + ray[2] * ahead + right[1] * side - up[2] * down,
        ],
        yaw,
    )?;
    pose(
        &mut output,
        "spark".into(),
        [
            from[0] + ray[0] * 0.8 + right[0] * 0.2 - up[0] * 0.13,
            from[1] + ray[1] * 0.8 - up[1] * 0.13,
            from[2] + ray[2] * 0.8 + right[1] * 0.2 - up[2] * 0.13,
        ],
        yaw,
    )?;
    state["goal"] = json!(if boss {
        "Shatter the Great Prism"
    } else {
        "Break every prism to open the gate"
    });
    let mut left = 0;
    let mut all = 0;
    for (i, prism) in array(&level["prisms"]).iter().enumerate() {
        if number(&prism[3]) == number(&state["stage"]) {
            all += 1;
            if state["prisms"][i] != true {
                left += 1;
            }
        }
    }
    state["counter"] = json!(format!(
        "{} · {}",
        if boss {
            format!("Great Prism {}", great)
        } else {
            format!("Prisms {left} / {all}")
        },
        clock_text(number(&state["time"]))
    ));
    texts(&mut state);
    let mut output_state = TickOutputV1::state(state.clone());
    output_state.request(CommandV1::SceneState(state))?;
    for command in output.into_parts().1 {
        output_state.request(command)?;
    }
    if let Some(sound) = sound {
        output_state.request(CommandV1::Sound(sound.into()))?;
    }
    if let Some(checkpoint) = checkpoint {
        output_state.request(CommandV1::CheckpointData(checkpoint))?;
    }
    Ok(output_state)
}
