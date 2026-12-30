use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, PoseV1, TickInputV1, TickOutputV1, Value, json, math,
};

use gallery_sample_common::{array, number, real, texts, win};

fn blocked(rows: &Value, x: f64, z: f64) -> bool {
    let c = (x / 2.).floor() as i64;
    let r = (z / 2.).floor() as i64;
    c < 0 || r < 0 || r >= array(rows).len() as i64 || (number(&rows[r as usize]) >> c) & 1 == 1
}
fn fits(rows: &Value, x: f64, z: f64, w: f64) -> bool {
    !blocked(rows, x - w, z - w)
        && !blocked(rows, x + w, z - w)
        && !blocked(rows, x - w, z + w)
        && !blocked(rows, x + w, z + w)
}
fn near(x: f64, z: f64, a: f64, b: f64, reach: f64) -> bool {
    (x - a) * (x - a) + (z - b) * (z - b) < reach * reach
}
fn roll(state: &mut Value, most: i64) -> i64 {
    let dice = (number(&state["dice"]) * 1103515245 + 12345) % 2147483648;
    state["dice"] = json!(dice);
    dice / 65536 % most
}
// Health, speed, sight, radius, damage, experience.
fn foe_kind(kind: &str) -> [f64; 6] {
    match kind {
        "slime" => [40., 0.062, 8.5, 0.55, 11., 10.],
        "red" => [80., 0.085, 10., 0.6, 15., 18.],
        "thrower" => [45., 0., 11., 0.6, 13., 16.],
        "guard" => [230., 0.08, 10., 0.95, 20., 45.],
        _ => [900., 0.09, 16., 1.75, 26., 0.],
    }
}
fn dust(state: &mut Value, x: f64, y: f64, z: f64) {
    let clock = number(&state["clock"]);
    let puffs = state["puffs"].as_array_mut().expect("puffs");
    puffs.push(json!([x, y, z, clock]));
    if puffs.len() > 6 {
        puffs.remove(0);
    }
}
fn seed(state: &mut Value, x: f64, z: f64, dx: f64, dz: f64) {
    let seeds = state["seeds"].as_array_mut().expect("seeds");
    if seeds.len() < 10 {
        seeds.push(json!([x, z, dx, dz, 0]));
    }
}
fn hurt(state: &mut Value, amount: i64, x: f64, z: f64) -> bool {
    if number(&state["safe"]) > 0 || state["done"] == true {
        return false;
    }
    state["health"] = json!(number(&state["health"]) - (amount - number(&state["rank"])).max(3));
    state["safe"] = json!(50);
    let dx = real(&state["x"]) - x;
    let dz = real(&state["z"]) - z;
    let far = (dx * dx + dz * dz).sqrt().max(0.1);
    state["push"] = json!([dx / far * 0.2, dz / far * 0.2]);
    true
}
fn need(state: &Value, level: &Value) -> &'static str {
    for (i, gate) in array(&level["gates"]).iter().enumerate() {
        if state["gates"][i] != true {
            continue;
        }
        for key in array(&gate["needs"]) {
            if state[format!("key{}", number(key))] != true {
                return if array(&gate["needs"]).len() > 1 {
                    "Two blue guardians hold the keys of the great gate"
                } else {
                    "Find the blue guardian and take its key"
                };
            }
        }
        return "Open the gate";
    }
    if state["king"] == true {
        "Defeat the Slime King"
    } else {
        "Go through the golden arch"
    }
}
fn say(state: &mut Value, text: &str) {
    state["notice"] = json!(text);
    state["noticeEnd"] = json!(number(&state["clock"]) + 130);
}
fn clock_text(ticks: i64) -> String {
    format!("{}:{:02}", ticks / 3600, ticks / 60 % 60)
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
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        let land = data["land"].clone();
        state["elsewhere"] = json!(number(&state["at"]) != number(&data["index"]));
        state["level"] = land.clone();
        state["rows"] = land["rows"].clone();
        state["high"] = land["high"].clone();
        state["level"]
            .as_object_mut()
            .expect("level")
            .remove("rows");
        state["level"]
            .as_object_mut()
            .expect("level")
            .remove("high");
        let x = real(&land["start"][0]);
        let z = real(&land["start"][1]);
        state["x"] = json!(x);
        state["z"] = json!(z);
        state["cx"] = json!(x);
        state["cz"] = json!(z);
        state["home"] = land["start"].clone();
        let rank = 1 + number(&state["at"]) * 2;
        for (key, value) in [
            ("face", json!(0.)),
            ("push", json!([0., 0.])),
            ("stride", json!(0)),
            ("rank", json!(rank)),
            ("most", json!(60 + rank * 14)),
            ("health", json!(60 + rank * 14)),
            ("xp", json!(0)),
            ("goalXp", json!(40 + rank * 16)),
            ("safe", json!(0)),
            ("swing", json!(0)),
            ("hit", json!([])),
            ("combo", json!(0)),
            ("rest", json!(0)),
            ("glow", json!(0)),
            ("gates", json!(vec![true; array(&land["gates"]).len()])),
            ("chests", json!(vec![false; array(&land["chests"]).len()])),
            ("gems", json!(vec![true; array(&land["gems"]).len()])),
            ("hearts", json!(vec![true; array(&land["hearts"]).len()])),
            ("king", json!(false)),
            ("awake", json!(false)),
            ("got", json!(0)),
            ("shrine", json!(-1)),
            ("seeds", json!([])),
            ("puffs", json!([])),
            ("drops", json!([])),
            ("keyAt", json!([])),
            ("dice", json!(91)),
        ] {
            state[key] = value;
        }
        let mut foes = Vec::new();
        for foe in array(&land["foes"]) {
            let kind = foe["kind"].as_str().unwrap_or("");
            if kind == "king" {
                state["king"] = json!(true);
            }
            let x = real(&foe["at"][0]);
            let z = real(&foe["at"][1]);
            foes.push(json!({"kind":kind,"x":x,"z":z,"home":foe["at"],
                "hp":foe_kind(kind)[0] as i64,"key":foe["key"],"wait":30,"stun":0,
                "dx":0.,"dz":0.,"yaw":180.,"y":0.,"dead":false}));
        }
        state["foes"] = json!(foes);
        state["notice"] = land["name"].clone();
        state["noticeEnd"] = json!(110);
    }
    if input.phase != PhaseV1::Step {
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        state["title"] = data["title"].clone();
        state["help"] = data["help"].clone();
    }
    if input.phase == PhaseV1::Step && state["elsewhere"] == true {
        let at = number(&state["at"]) as usize;
        let scene = array(&state["scenes"])
            .get(at)
            .and_then(Value::as_str)
            .unwrap_or("grove")
            .to_owned();
        let next = json!({"saves":state["saves"],"at":at});
        let mut out = TickOutputV1::state(state);
        out.request(CommandV1::SceneState(next))?;
        out.request(CommandV1::Transition(scene))?;
        return Ok(out);
    }
    let level = state["level"].clone();
    let mut sound = None;
    let mut checkpoint = None;
    if input.phase == PhaseV1::Step {
        state["clock"] = json!(number(&state["clock"]) + 1);
    }
    if input.phase == PhaseV1::Step && state["done"] != true {
        state["time"] = json!(number(&state["time"]) + 1);
        for key in ["safe", "swing", "rest", "glow"] {
            state[key] = json!((number(&state[key]) - 1).max(0));
        }
        let mut mx = f64::from(input.controls.movement[0]);
        let mut mz = -f64::from(input.controls.movement[1]);
        let size = (mx * mx + mz * mz).sqrt();
        if size > 1. {
            mx /= size;
            mz /= size;
        }
        if size > 0.2 && number(&state["swing"]) < 6 {
            state["face"] = json!(math::atan2(mx, -mz));
            state["stride"] = json!(number(&state["stride"]) + 1);
        }
        let pace = if number(&state["swing"]) > 5 {
            0.03
        } else {
            0.1
        };
        let vx = mx * pace + real(&state["push"][0]);
        let vz = mz * pace + real(&state["push"][1]);
        state["push"] = json!([
            real(&state["push"][0]) * 0.82,
            real(&state["push"][1]) * 0.82
        ]);
        if fits(
            &state["rows"],
            real(&state["x"]) + vx,
            real(&state["z"]),
            0.34,
        ) {
            state["x"] = json!(real(&state["x"]) + vx);
        }
        if fits(
            &state["rows"],
            real(&state["x"]),
            real(&state["z"]) + vz,
            0.34,
        ) {
            state["z"] = json!(real(&state["z"]) + vz);
        }
        if state["pressed"] == true && number(&state["swing"]) < 5 {
            let combo = if number(&state["rest"]) > 0 {
                (number(&state["combo"]) + 1) % 3
            } else {
                0
            };
            state["combo"] = json!(combo);
            state["swing"] = json!(if combo == 2 { 22 } else { 15 });
            state["rest"] = json!(34);
            state["hit"] = json!([]);
            sound = Some(if combo == 2 { "spin" } else { "swing" });
            let mut best = 2.6;
            let mut turn = None;
            for foe in array(&state["foes"]) {
                if foe["dead"] == true {
                    continue;
                }
                let dx = real(&foe["x"]) - real(&state["x"]);
                let dz = real(&foe["z"]) - real(&state["z"]);
                let far = (dx * dx + dz * dz).sqrt();
                if far < best
                    && dx * math::sin(real(&state["face"])) - dz * math::cos(real(&state["face"]))
                        > -0.3 * far
                {
                    best = far;
                    turn = Some(math::atan2(dx, -dz));
                }
            }
            if let Some(turn) = turn {
                state["face"] = json!(turn);
            }
            state["push"] = json!([
                math::sin(real(&state["face"])) * 0.1,
                -math::cos(real(&state["face"])) * 0.1
            ]);
        }
        let strength = 13 + number(&state["rank"]) * 3;
        let mut calls = Vec::new();
        let mut foes = array(&state["foes"]).to_vec();
        for (i, foe) in foes.iter_mut().enumerate() {
            if foe["dead"] == true {
                continue;
            }
            let name = foe["kind"].as_str().unwrap_or("").to_owned();
            let kind = foe_kind(&name);
            let dx = real(&state["x"]) - real(&foe["x"]);
            let dz = real(&state["z"]) - real(&foe["z"]);
            let far = (dx * dx + dz * dz).sqrt().max(0.05);
            let boss = name == "king";
            if far > 22. && !boss {
                continue;
            }
            foe["stun"] = json!((number(&foe["stun"]) - 1).max(0));
            foe["wait"] = json!(number(&foe["wait"]) - 1);
            let sees = far < kind[2]
                && (boss
                    || near(
                        real(&foe["x"]),
                        real(&foe["z"]),
                        real(&foe["home"][0]),
                        real(&foe["home"][1]),
                        9.,
                    ));
            if number(&foe["stun"]) > 0 {
            } else if boss {
                if state["awake"] != true {
                    if far < 9. && !array(&state["gates"]).contains(&json!(true)) {
                        state["awake"] = json!(true);
                        say(&mut state, "The Great Slime!");
                        sound = Some("boom");
                        foe["wait"] = json!(70);
                    }
                } else {
                    if number(&foe["wait"]) == 0 {
                        foe["dx"] = json!(dx / 42.);
                        foe["dz"] = json!(dz / 42.);
                    }
                    if number(&foe["wait"]) < 0 {
                        let wait = number(&foe["wait"]) as f64;
                        foe["y"] = json!(-wait * (42. + wait) / 130.);
                    }
                    if number(&foe["wait"]) <= -42 {
                        foe["y"] = json!(0.);
                        foe["dx"] = json!(0.);
                        foe["dz"] = json!(0.);
                        foe["wait"] = json!(if number(&foe["hp"]) < 350 { 32 } else { 58 });
                        sound = Some("boom");
                        for k in 0..4 {
                            let angle = k as f64 * 1.57;
                            dust(
                                &mut state,
                                real(&foe["x"]) + math::sin(angle) * 1.5,
                                0.1,
                                real(&foe["z"]) + math::cos(angle) * 1.5,
                            );
                        }
                        let rays = if number(&foe["hp"]) < 600 { 8 } else { 6 };
                        for k in 0..rays {
                            let angle = k as f64 * 6.2832 / rays as f64
                                + number(&state["clock"]) as f64 * 0.01;
                            seed(
                                &mut state,
                                real(&foe["x"]) + math::sin(angle),
                                real(&foe["z"]) + math::cos(angle),
                                math::sin(angle) * 0.09,
                                math::cos(angle) * 0.09,
                            );
                        }
                    }
                }
                foe["yaw"] = json!(math::atan2(dx, -dz) * 57.29578);
            } else if name == "thrower" {
                if sees {
                    foe["yaw"] = json!(math::atan2(dx, -dz) * 57.29578);
                    if number(&foe["wait"]) <= 0 {
                        foe["wait"] = json!(90);
                        seed(
                            &mut state,
                            real(&foe["x"]) + dx / far * 0.6,
                            real(&foe["z"]) + dz / far * 0.6,
                            dx / far * 0.105,
                            dz / far * 0.105,
                        );
                        sound = Some("throw");
                    }
                }
            } else if sees {
                if number(&foe["wait"]) <= 0 {
                    foe["wait"] = json!(if name == "guard" { 46 } else { 38 });
                    foe["dx"] = json!(dx / far * kind[1] * if name == "guard" { 1.3 } else { 1. });
                    foe["dz"] = json!(dz / far * kind[1] * if name == "guard" { 1.3 } else { 1. });
                    foe["yaw"] = json!(math::atan2(dx, -dz) * 57.29578);
                }
            } else if number(&foe["wait"]) <= 0 {
                foe["wait"] = json!(60 + roll(&mut state, 60));
                let angle = roll(&mut state, 63) as f64 / 10.;
                if near(
                    real(&foe["x"]),
                    real(&foe["z"]),
                    real(&foe["home"][0]),
                    real(&foe["home"][1]),
                    2.,
                ) {
                    foe["dx"] = json!(math::sin(angle) * 0.03);
                    foe["dz"] = json!(math::cos(angle) * 0.03);
                } else {
                    foe["dx"] = json!((real(&foe["home"][0]) - real(&foe["x"])) * 0.012);
                    foe["dz"] = json!((real(&foe["home"][1]) - real(&foe["z"])) * 0.012);
                }
                foe["yaw"] = json!(math::atan2(real(&foe["dx"]), -real(&foe["dz"])) * 57.29578);
            }
            let flies;
            if !boss {
                let t = number(&foe["wait"]) - if name == "guard" { 20 } else { 12 };
                if t < 0 || name == "thrower" {
                    foe["y"] = json!(0.);
                    if number(&foe["stun"]) == 0 {
                        foe["dx"] = json!(0.);
                        foe["dz"] = json!(0.);
                    }
                } else {
                    foe["y"] = json!(math::sin((t as f64).min(26.) / 26. * 3.14).max(0.) * 0.42);
                }
                flies = false;
            } else {
                flies = real(&foe["y"]) > 1.3;
            }
            let half = if boss { 0.9 } else { 0.4 };
            if fits(
                &state["rows"],
                real(&foe["x"]) + real(&foe["dx"]),
                real(&foe["z"]),
                half,
            ) {
                foe["x"] = json!(real(&foe["x"]) + real(&foe["dx"]));
            }
            if fits(
                &state["rows"],
                real(&foe["x"]),
                real(&foe["z"]) + real(&foe["dz"]),
                half,
            ) {
                foe["z"] = json!(real(&foe["z"]) + real(&foe["dz"]));
            }
            let reach = kind[3]
                + if number(&state["combo"]) == 2 {
                    1.55
                } else {
                    1.35
                };
            let ahead = (-dx * math::sin(real(&state["face"]))
                + dz * math::cos(real(&state["face"])))
                / far;
            if number(&state["swing"]) > 4
                && number(&state["swing"]) < 14 + number(&state["combo"]) * 4
                && !array(&state["hit"]).contains(&json!(i))
                && !flies
                && far < reach
                && (number(&state["combo"]) == 2 || ahead > 0.25)
            {
                state["hit"].as_array_mut().expect("hit").push(json!(i));
                foe["hp"] = json!(
                    number(&foe["hp"])
                        - strength * if number(&state["combo"]) == 2 { 2 } else { 1 }
                );
                sound = Some("splat");
                dust(
                    &mut state,
                    real(&foe["x"]) + dx / far * kind[3],
                    0.6,
                    real(&foe["z"]) + dz / far * kind[3],
                );
                if !boss {
                    foe["stun"] = json!(if name == "guard" { 8 } else { 18 });
                    foe["dx"] = json!(-dx / far * 0.09);
                    foe["dz"] = json!(-dz / far * 0.09);
                    foe["wait"] = json!(number(&foe["wait"]).max(18));
                } else if state["awake"] != true {
                    state["awake"] = json!(true);
                } else if number(&foe["hp"]) < 600 && number(&foe["hp"]) + strength * 2 >= 600
                    || number(&foe["hp"]) < 300 && number(&foe["hp"]) + strength * 2 >= 300
                {
                    calls.push([real(&foe["x"]), real(&foe["z"])]);
                }
                if number(&foe["hp"]) <= 0 {
                    foe["dead"] = json!(true);
                    sound = Some("boom");
                    for k in 0..3 {
                        let angle = k as f64 * 2.1;
                        dust(
                            &mut state,
                            real(&foe["x"]) + math::sin(angle) * 0.5,
                            0.3,
                            real(&foe["z"]) + math::cos(angle) * 0.5,
                        );
                    }
                    if boss {
                        state["king"] = json!(false);
                        state["seeds"] = json!([]);
                        say(&mut state, "The arch is open");
                    }
                    if number(&foe["key"]) > 0 {
                        state["keyAt"] = json!([foe["x"], foe["z"], foe["key"]]);
                    }
                    state["xp"] = json!(number(&state["xp"]) + kind[5] as i64);
                    if array(&state["drops"]).len() < 8 && !boss {
                        let reward = if roll(&mut state, 4) == 0 { 1 } else { 0 };
                        let clock = number(&state["clock"]);
                        state["drops"]
                            .as_array_mut()
                            .expect("drops")
                            .push(json!([foe["x"], foe["z"], reward, clock]));
                    }
                }
            } else if !flies
                && number(&foe["stun"]) == 0
                && far < kind[3] + 0.28
                && hurt(&mut state, kind[4] as i64, real(&foe["x"]), real(&foe["z"]))
            {
                sound = Some("oops");
            }
        }
        for at in calls {
            if foes.len() < array(&level["foes"]).len() + 4 {
                for k in [-1.6, 1.6] {
                    let name = if foes.len() < array(&level["foes"]).len() + 2 {
                        "red"
                    } else {
                        "slime"
                    };
                    foes.push(json!({"kind":name,"x":at[0]+k,"z":at[1]+1.2,"home":at,
                        "hp":foe_kind(name)[0] as i64,"key":0,"wait":30,"stun":0,
                        "dx":0.,"dz":0.,"yaw":0.,"y":0.,"dead":false}));
                }
            }
        }
        state["foes"] = json!(foes);
        if number(&state["xp"]) >= number(&state["goalXp"]) {
            state["xp"] = json!(number(&state["xp"]) - number(&state["goalXp"]));
            state["rank"] = json!(number(&state["rank"]) + 1);
            state["goalXp"] = json!(number(&state["goalXp"]) + 18);
            state["most"] = json!(number(&state["most"]) + 14);
            state["health"] = state["most"].clone();
            state["glow"] = json!(50);
            let rank = number(&state["rank"]);
            say(&mut state, &format!("Level {rank}!"));
            sound = Some("light-sound");
        }
        let mut seeds = Vec::new();
        for mut d in array(&state["seeds"]).to_vec() {
            d[0] = json!(real(&d[0]) + real(&d[2]));
            d[1] = json!(real(&d[1]) + real(&d[3]));
            d[4] = json!(number(&d[4]) + 1);
            let x = real(&d[0]);
            let z = real(&d[1]);
            if number(&state["swing"]) > 5
                && near(
                    x,
                    z,
                    real(&state["x"]) + math::sin(real(&state["face"])) * 0.8,
                    real(&state["z"]) - math::cos(real(&state["face"])) * 0.8,
                    0.95,
                )
            {
                dust(&mut state, x, 0.6, z);
                continue;
            }
            if near(x, z, real(&state["x"]), real(&state["z"]), 0.5) {
                if hurt(&mut state, 14, x - real(&d[2]), z - real(&d[3])) {
                    sound = Some("oops");
                }
                continue;
            }
            if number(&d[4]) < 130 && !blocked(&state["high"], x, z) {
                seeds.push(d);
            }
        }
        state["seeds"] = json!(seeds);
        let mut drops = Vec::new();
        for d in array(&state["drops"]).to_vec() {
            let age = number(&state["clock"]) - number(&d[3]);
            if age > 14
                && near(
                    real(&d[0]),
                    real(&d[1]),
                    real(&state["x"]),
                    real(&state["z"]),
                    0.9,
                )
            {
                if number(&d[2]) == 1 {
                    state["health"] =
                        json!(number(&state["most"]).min(number(&state["health"]) + 20));
                    sound = Some("light-sound");
                } else {
                    state["got"] = json!(number(&state["got"]) + 1);
                    state["xp"] = json!(number(&state["xp"]) + 3);
                    sound = Some("coin-sound");
                }
            } else if age < 800 {
                drops.push(d);
            }
        }
        state["drops"] = json!(drops);
        for (i, gem) in array(&level["gems"]).iter().enumerate() {
            if state["gems"][i] == true
                && near(
                    real(&gem[0]),
                    real(&gem[1]),
                    real(&state["x"]),
                    real(&state["z"]),
                    0.9,
                )
            {
                state["gems"][i] = json!(false);
                state["got"] = json!(number(&state["got"]) + 5);
                state["xp"] = json!(number(&state["xp"]) + 8);
                sound = Some("coin-sound");
            }
        }
        for (i, heart) in array(&level["hearts"]).iter().enumerate() {
            if state["hearts"][i] == true
                && number(&state["health"]) < number(&state["most"])
                && near(
                    real(&heart[0]),
                    real(&heart[1]),
                    real(&state["x"]),
                    real(&state["z"]),
                    0.9,
                )
            {
                state["hearts"][i] = json!(false);
                state["health"] = json!(number(&state["most"]).min(number(&state["health"]) + 45));
                sound = Some("light-sound");
            }
        }
        for (i, chest) in array(&level["chests"]).iter().enumerate() {
            if state["chests"][i] != true
                && near(
                    real(&chest[0]),
                    real(&chest[1]),
                    real(&state["x"]),
                    real(&state["z"]),
                    1.35,
                )
            {
                state["chests"][i] = json!(true);
                state["most"] = json!(number(&state["most"]) + 25);
                state["health"] = state["most"].clone();
                state["got"] = json!(number(&state["got"]) + 20);
                state["glow"] = json!(50);
                say(&mut state, "Stronger heart!");
                sound = Some("light-sound");
            }
        }
        for (i, shrine) in array(&level["shrines"]).iter().enumerate() {
            let sx = real(&shrine[0]);
            let sz = real(&shrine[1]);
            if near(sx, sz, real(&state["x"]), real(&state["z"]), 1.5)
                && (number(&state["shrine"]) != i as i64
                    || number(&state["health"]) < number(&state["most"]))
            {
                state["shrine"] = json!(i);
                state["home"] = json!([sx, sz + 1.3]);
                state["health"] = state["most"].clone();
                say(&mut state, "The shrine heals you");
                sound = Some("light-sound");
            }
        }
        if !array(&state["keyAt"]).is_empty()
            && near(
                real(&state["keyAt"][0]),
                real(&state["keyAt"][1]),
                real(&state["x"]),
                real(&state["z"]),
                1.1,
            )
        {
            let key = format!("key{}", number(&state["keyAt"][2]));
            state[&key] = json!(true);
            state["keyAt"] = json!([]);
            say(&mut state, "You have the key");
            sound = Some("key-ring");
        }
        for (i, gate) in array(&level["gates"]).iter().enumerate() {
            if state["gates"][i] != true
                || !near(
                    real(&gate["at"][0]),
                    real(&gate["at"][1]),
                    real(&state["x"]),
                    real(&state["z"]),
                    2.6,
                )
            {
                continue;
            }
            let ready = array(&gate["needs"])
                .iter()
                .all(|key| state[format!("key{}", number(key))] == true);
            if ready {
                state["gates"][i] = json!(false);
                sound = Some("door");
                say(&mut state, "The gate opens");
                for cell in array(&gate["cells"]) {
                    let c = number(&cell[0]);
                    let r = number(&cell[1]) as usize;
                    state["rows"][r] = json!(number(&state["rows"][r]) - (1 << c));
                    state["high"][r] = json!(number(&state["high"][r]) - (1 << c));
                }
            } else if number(&state["clock"]) > number(&state["noticeEnd"]) {
                say(&mut state, "The gate is locked");
            }
        }
        if number(&state["health"]) <= 0 {
            state["health"] = json!(0);
            state["lost"] = json!(true);
            state["reason"] = json!("The cat needs a rest");
            state["summary"] = json!("Three quick strokes end with a spin. Shrines heal you.");
        }
        if near(
            real(&level["exit"][0]),
            real(&level["exit"][1]),
            real(&state["x"]),
            real(&state["z"]),
            1.1,
        ) {
            if state["king"] == true {
                if number(&state["clock"]) > number(&state["noticeEnd"]) {
                    say(&mut state, "The Great Slime holds the arch");
                }
            } else {
                let score = number(&state["time"]);
                checkpoint = Some(win(&mut state, score));
                sound = Some(if number(&state["at"]) + 1 == number(&state["count"]) {
                    "awaken"
                } else {
                    "clear"
                });
                state["summary"] = json!(format!(
                    "Time {}, best {} · Level {} · Gold {}",
                    clock_text(score),
                    clock_text(number(&state["best"])),
                    number(&state["rank"]),
                    number(&state["got"])
                ));
            }
        }
    }
    present(input, state, level, sound, checkpoint)
}

fn present(
    input: TickInputV1,
    mut state: Value,
    level: Value,
    sound: Option<&str>,
    checkpoint: Option<Value>,
) -> Result<TickOutputV1, ModuleErrorV1> {
    let clock = number(&state["clock"]);
    let turn = (clock * 3 % 360) as f64;
    let moves = input.controls.movement[0].abs() + input.controls.movement[1].abs() > 0.2;
    let spin = if number(&state["swing"]) > 0 && number(&state["combo"]) == 2 {
        (22 - number(&state["swing"])) as f64 * 24.
    } else {
        0.
    };
    let hop = if state["won"] == true {
        math::sin(clock as f64 * 0.25).abs() * 0.4
    } else {
        0.
    };
    let mut out = TickOutputV1::state(state.clone());
    pose(
        &mut out,
        "hero".into(),
        [real(&state["x"]), hop, real(&state["z"])],
        real(&state["face"]) * 57.29578 + spin,
    )?;
    let show_hero = !(number(&state["safe"]) / 4 % 2 == 1 && state["done"] != true);
    visible(&mut state, &mut out, "hero".into(), show_hero)?;
    let hero_frame = if number(&state["swing"]) > 8 {
        3
    } else if number(&state["swing"]) > 0 {
        4
    } else if moves && state["done"] != true {
        1 + number(&state["stride"]) / 6 % 2
    } else {
        0
    };
    frame(&mut out, "hero".into(), hero_frame)?;
    let arc_visible = number(&state["swing"]) >= 5;
    visible(&mut state, &mut out, "arc".into(), arc_visible)?;
    pose(
        &mut out,
        "arc".into(),
        [real(&state["x"]), 0., real(&state["z"])],
        real(&state["face"]) * 57.29578 + spin,
    )?;
    frame(
        &mut out,
        "arc".into(),
        ((14 - number(&state["swing"])) / 3).clamp(0, 2),
    )?;
    let glow_visible = number(&state["glow"]) > 0;
    visible(&mut state, &mut out, "glow".into(), glow_visible)?;
    pose(
        &mut out,
        "glow".into(),
        [
            real(&state["x"]),
            (50 - number(&state["glow"])) as f64 * 0.03,
            real(&state["z"]),
        ],
        turn * 2.,
    )?;
    let mut shades = vec![[real(&state["x"]), real(&state["z"])]];
    for (i, foe) in array(&state["foes"]).to_vec().iter().enumerate() {
        let entity = format!("foe-{i}");
        visible(
            &mut state,
            &mut out,
            entity.clone(),
            foe["dead"] != true && number(&foe["stun"]) / 3 % 2 != 1,
        )?;
        let low = if foe["kind"] == "thrower" {
            if number(&foe["wait"]) > 85 { 1 } else { 0 }
        } else if real(&foe["y"]) > 0.05 {
            0
        } else {
            // Four steps of a walk. Each foe starts at another one.
            (clock / 6 + i as i64) % 4
        };
        pose(
            &mut out,
            entity.clone(),
            [real(&foe["x"]), real(&foe["y"]), real(&foe["z"])],
            real(&foe["yaw"]),
        )?;
        frame(&mut out, entity, low)?;
        if foe["dead"] != true
            && real(&foe["y"]) > 0.02
            && shades.len() < 5
            && near(
                real(&foe["x"]),
                real(&foe["z"]),
                real(&state["x"]),
                real(&state["z"]),
                14.,
            )
        {
            shades.push([real(&foe["x"]), real(&foe["z"])]);
        }
    }
    for i in array(&state["foes"]).len()
        ..array(&level["foes"]).len()
            + if number(&state["at"]) + 1 == number(&state["count"]) {
                4
            } else {
                0
            }
    {
        visible(&mut state, &mut out, format!("foe-{i}"), false)?;
    }
    for i in 0..5 {
        let entity = format!("shade-{i}");
        visible(&mut state, &mut out, entity.clone(), i < shades.len())?;
        if let Some(shade) = shades.get(i) {
            pose(&mut out, entity, [shade[0], 0.03, shade[1]], 0.)?;
        }
    }
    for (i, gate) in array(&level["gates"]).iter().enumerate() {
        for (k, cell) in array(&gate["cells"]).iter().enumerate() {
            let entity = format!("gate-{i}-{k}");
            let gate_visible = state["gates"][i] == true;
            visible(&mut state, &mut out, entity.clone(), gate_visible)?;
            pose(
                &mut out,
                entity,
                [real(&cell[0]) * 2. + 1., 0., real(&cell[1]) * 2. + 1.],
                real(&gate["yaw"]),
            )?;
        }
    }
    for (i, chest) in array(&level["chests"]).iter().enumerate() {
        let entity = format!("chest-{i}");
        pose(
            &mut out,
            entity.clone(),
            [real(&chest[0]), 0., real(&chest[1])],
            180.,
        )?;
        frame(
            &mut out,
            entity,
            if state["chests"][i] == true { 1 } else { 0 },
        )?;
    }
    for (i, shrine) in array(&level["shrines"]).iter().enumerate() {
        let entity = format!("shrine-{i}");
        pose(
            &mut out,
            entity.clone(),
            [real(&shrine[0]), 0., real(&shrine[1])],
            0.,
        )?;
        frame(
            &mut out,
            entity,
            if number(&state["shrine"]) == i as i64 {
                1
            } else {
                0
            },
        )?;
    }
    for (i, gem) in array(&level["gems"]).iter().enumerate() {
        let entity = format!("gem-{i}");
        let gem_visible = state["gems"][i] == true;
        visible(&mut state, &mut out, entity.clone(), gem_visible)?;
        pose(&mut out, entity, [real(&gem[0]), 0.6, real(&gem[1])], turn)?;
    }
    for (i, heart) in array(&level["hearts"]).iter().enumerate() {
        let entity = format!("heart-{i}");
        let heart_visible = state["hearts"][i] == true;
        visible(&mut state, &mut out, entity.clone(), heart_visible)?;
        pose(
            &mut out,
            entity,
            [real(&heart[0]), 0.65, real(&heart[1])],
            turn,
        )?;
    }
    let key = array(&state["keyAt"]).to_vec();
    visible(&mut state, &mut out, "key".into(), !key.is_empty())?;
    if !key.is_empty() {
        pose(
            &mut out,
            "key".into(),
            [
                real(&key[0]),
                0.35 + math::sin(clock as f64 * 0.1) * 0.1,
                real(&key[1]),
            ],
            turn,
        )?;
    }
    for i in 0..10 {
        let seed = array(&state["seeds"]).get(i).cloned();
        let entity = format!("seed-{i}");
        visible(&mut state, &mut out, entity.clone(), seed.is_some())?;
        if let Some(seed) = seed {
            pose(
                &mut out,
                entity,
                [real(&seed[0]), 0.6, real(&seed[1])],
                turn,
            )?;
        }
    }
    let mut stars = 0;
    let mut hearts = 6;
    for drop in array(&state["drops"]).to_vec() {
        let blink = clock - number(&drop[3]) > 680 && clock / 5 % 2 == 0;
        let slot = if number(&drop[2]) == 0 && stars < 6 {
            let slot = stars;
            stars += 1;
            Some(slot)
        } else if number(&drop[2]) == 1 && hearts < 8 {
            let slot = hearts;
            hearts += 1;
            Some(slot)
        } else {
            None
        };
        if let Some(slot) = slot {
            let entity = format!("drop-{slot}");
            pose(
                &mut out,
                entity.clone(),
                [
                    real(&drop[0]),
                    if number(&drop[2]) == 0 { 0.4 } else { 0.5 },
                    real(&drop[1]),
                ],
                turn,
            )?;
            visible(&mut state, &mut out, entity, !blink)?;
        }
    }
    for i in stars..6 {
        visible(&mut state, &mut out, format!("drop-{i}"), false)?;
    }
    for i in hearts..8 {
        visible(&mut state, &mut out, format!("drop-{i}"), false)?;
    }
    for i in 0..6 {
        let puff = array(&state["puffs"]).get(i).cloned();
        let show = puff.as_ref().is_some_and(|q| clock - number(&q[3]) < 18);
        let entity = format!("dust-{i}");
        visible(&mut state, &mut out, entity.clone(), show)?;
        if let Some(puff) = puff.filter(|_| show) {
            pose(
                &mut out,
                entity.clone(),
                [real(&puff[0]), real(&puff[1]), real(&puff[2])],
                0.,
            )?;
            frame(&mut out, entity, (clock - number(&puff[3])) / 6)?;
        }
    }
    state["cx"] = json!(
        real(&state["cx"])
            + (real(&state["x"]) + math::sin(real(&state["face"])) * 0.7 - real(&state["cx"]))
                * 0.09
    );
    state["cz"] = json!(
        real(&state["cz"])
            + (real(&state["z"]) - math::cos(real(&state["face"])) * 0.5 - real(&state["cz"]))
                * 0.09
    );
    out.request(CommandV1::Camera([
        real(&state["cx"]),
        9.6,
        real(&state["cz"]) + 7.4,
        0.,
        -52.,
    ]))?;
    state["life"] = json!(if number(&state["health"]) <= 0 {
        0
    } else {
        1 + (number(&state["health"]) - 1) * 6 / number(&state["most"])
    });
    state["goal"] = json!(need(&state, &level));
    state["counter"] = json!(format!(
        "Level {} · {}% · HP {} / {}",
        number(&state["rank"]),
        number(&state["xp"]) * 100 / number(&state["goalXp"]),
        number(&state["health"]),
        number(&state["most"])
    ));
    texts(&mut state);
    let mut result = TickOutputV1::state(state.clone());
    result.request(CommandV1::SceneState(state))?;
    for command in out.into_parts().1 {
        result.request(command)?;
    }
    if let Some(sound) = sound {
        result.request(CommandV1::Sound(sound.into()))?;
    }
    if let Some(checkpoint) = checkpoint {
        result.request(CommandV1::CheckpointData(checkpoint))?;
    }
    Ok(result)
}
