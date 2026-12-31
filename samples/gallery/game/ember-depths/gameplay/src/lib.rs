use std::collections::BTreeMap;

use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, PoseV1, StateV1, TickInputV1, TickOutputV1,
    Value, export_module, json, math,
};

#[derive(Default)]
struct EmberDepths;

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
fn contains(v: &Value, text: &str) -> bool {
    seq(v).iter().any(|item| item.as_str() == Some(text))
}
fn cell(rows: &Value, c: i64, r: i64) -> bool {
    c < 0 || r < 0 || r as usize >= seq(rows).len() || (i(&rows[r as usize]) >> c) & 1 == 1
}
fn solid(rows: &Value, x: f64, z: f64) -> bool {
    cell(rows, (x / 3.).floor() as i64, (z / 3.).floor() as i64)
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
        if cell(rows, c, r) {
            return at;
        }
    }
}
// Half width, height, health, speed, sight, reach, damage, attack delay.
fn foe_kind(kind: &str) -> [f64; 8] {
    match kind {
        "gunner" => [0.5, 1.9, 40., 0.05, 26., 20., 9., 78.],
        "hound" => [0.6, 1.1, 30., 0.115, 24., 1.7, 10., 42.],
        _ => [0.95, 2.5, 170., 0.036, 30., 26., 13., 96.],
    }
}
fn roll(s: &mut Value, most: i64) -> i64 {
    s["dice"] = json!((i(&s["dice"]) * 1103515245 + 12345) % 2147483648_i64);
    i(&s["dice"]) / 65536 % most
}
fn say(s: &mut Value, text: impl Into<String>, ticks: i64) {
    s["notice"] = json!(text.into());
    s["noticeEnd"] = json!(i(&s["clock"]) + ticks);
}
fn hurt(s: &mut Value, amount: i64) {
    if yes(&s["dead"]) || yes(&s["won"]) {
        return;
    }
    let held = i(&s["armor"]).min(amount * 2 / 3);
    s["armor"] = json!(i(&s["armor"]) - held);
    s["health"] = json!(i(&s["health"]) - amount + held);
    s["pain"] = json!(14);
    if i(&s["health"]) <= 0 {
        s["health"] = json!(0);
        s["dead"] = json!(true);
    }
}
fn wound(s: &mut Value, index: usize, amount: i64) {
    let mut foe = s["foes"][index].clone();
    if i(&foe["health"]) <= 0 {
        return;
    }
    foe["health"] = json!(i(&foe["health"]) - amount);
    foe["awake"] = json!(true);
    if i(&foe["health"]) <= 0 {
        foe["fall"] = json!(1);
        s["kills"] = json!(i(&s["kills"]) + 1);
        s["blood"]
            .as_array_mut()
            .expect("blood")
            .push(json!({"x":foe["x"],"z":foe["z"],"age":0}));
        if seq(&s["blood"]).len() > 6 {
            s["blood"].as_array_mut().expect("blood").remove(0);
        }
    } else if name(&foe["kind"]) != "brute" || amount > 40 {
        foe["stun"] = json!(12);
        foe["swing"] = json!(0);
    }
    s["foes"][index] = foe;
}
fn strike(s: &mut Value, from: [f64; 3], ray: [f64; 3], damage: i64) -> bool {
    let flat = (ray[0] * ray[0] + ray[2] * ray[2]).sqrt().max(0.001);
    let dx = ray[0] / flat;
    let dz = ray[2] / flat;
    let rise = ray[1] / flat;
    let mut reach = wall_distance(&s["rows"], from[0], from[2], dx, dz, 60.);
    if rise < 0. {
        reach = reach.min(-from[1] / rise);
    }
    let mut best = None;
    for (index, foe) in seq(&s["foes"]).iter().enumerate() {
        if i(&foe["health"]) <= 0 {
            continue;
        }
        let x = n(&foe["x"]) - from[0];
        let z = n(&foe["z"]) - from[2];
        let along = x * dx + z * dz;
        if along < 0. || along > reach {
            continue;
        }
        let size = foe_kind(name(&foe["kind"]));
        let side = (x * dz - z * dx).abs();
        let height = from[1] + rise * along;
        if side < size[0] && height > -0.1 && height < size[1] {
            reach = along;
            best = Some(index);
        }
    }
    if let Some(index) = best {
        wound(s, index, damage);
    }
    best.is_some()
}
fn explode(s: &mut Value, x: f64, y: f64, z: f64) {
    s["booms"]
        .as_array_mut()
        .expect("booms")
        .push(json!({"x":x,"y":y,"z":z,"age":0}));
    if seq(&s["booms"]).len() > 5 {
        s["booms"].as_array_mut().expect("booms").remove(0);
    }
    for index in 0..seq(&s["foes"]).len() {
        let foe = &s["foes"][index];
        if i(&foe["health"]) <= 0 {
            continue;
        }
        let away = ((n(&foe["x"]) - x).powi(2) + (n(&foe["z"]) - z).powi(2)).sqrt();
        if away < 3.2 {
            wound(s, index, (75. - away * 18.) as i64);
        }
    }
    let away = ((n(&s["x"]) - x).powi(2) + (n(&s["z"]) - z).powi(2)).sqrt();
    if away < 2.4 {
        hurt(s, (24. - away * 8.) as i64);
    }
}
fn throw_fire(s: &mut Value, from: [f64; 3], dx: f64, dy: f64, dz: f64, damage: i64) {
    if seq(&s["shots"]).len() < 20 {
        s["shots"]
            .as_array_mut()
            .expect("shots")
            .push(json!({"x":from[0],"y":from[1],"z":from[2],
            "dx":dx,"dy":dy,"dz":dz,"damage":damage}));
    }
}

fn spread(s: &mut Value, wide: i64) {
    if i(&s["head"]) as usize >= seq(&s["queue"]).len() {
        let here = (n(&s["z"]) / 3.).floor() as i64 * wide + (n(&s["x"]) / 3.).floor() as i64;
        s["field"] = s["fresh"].clone();
        if here == i(&s["root"]) {
            return;
        }
        s["root"] = json!(here);
        let mut fresh = vec![json!(9999); (wide as usize) * seq(&s["rows"]).len()];
        if let Some(value) = fresh.get_mut(here as usize) {
            *value = json!(0);
        }
        s["fresh"] = json!(fresh);
        s["queue"] = json!([here]);
        s["head"] = json!(0);
    }
    let most = seq(&s["queue"]).len().min(i(&s["head"]) as usize + 36);
    while (i(&s["head"]) as usize) < most {
        let cell = i(&s["queue"][i(&s["head"]) as usize]);
        s["head"] = json!(i(&s["head"]) + 1);
        let next = i(&s["fresh"][cell as usize]) + 1;
        for way in [1, -1, wide, -wide] {
            let other = cell + way;
            if other < 0 || other as usize >= seq(&s["fresh"]).len() {
                continue;
            }
            if i(&s["fresh"][other as usize]) > next && !cell_is_wall(&s["rows"], other, wide) {
                s["fresh"][other as usize] = json!(next);
                s["queue"].as_array_mut().expect("queue").push(json!(other));
            }
        }
    }
}
fn cell_is_wall(rows: &Value, cell: i64, wide: i64) -> bool {
    let row = cell / wide;
    let col = cell % wide;
    row < 0 || row as usize >= seq(rows).len() || (i(&rows[row as usize]) >> col) & 1 == 1
}
fn foe_step(s: &mut Value, index: usize, level: &Value) {
    let mut foe = s["foes"][index].clone();
    let kind_name = name(&foe["kind"]).to_owned();
    let kind = foe_kind(&kind_name);
    foe["stun"] = json!((i(&foe["stun"]) - 1).max(0));
    foe["wait"] = json!((i(&foe["wait"]) - 1).max(0));
    let dx = n(&s["x"]) - n(&foe["x"]);
    let dz = n(&s["z"]) - n(&foe["z"]);
    let away = (dx * dx + dz * dz).sqrt().max(0.01);
    if (i(&s["clock"]) + index as i64) % 8 == 0 {
        let sees = away < kind[4]
            && wall_distance(
                &s["rows"],
                n(&foe["x"]),
                n(&foe["z"]),
                dx / away,
                dz / away,
                away,
            ) >= away;
        foe["sees"] = json!(sees);
        if sees || i(&s["noise"]) > 0 && away < 9. {
            foe["awake"] = json!(true);
        }
    }
    if yes(&foe["awake"]) && i(&foe["stun"]) == 0 {
        if i(&foe["swing"]) > 0 {
            foe["swing"] = json!(i(&foe["swing"]) - 1);
            foe["yaw"] = json!(math::atan2(dx, -dz).to_degrees());
            if i(&foe["swing"]) == 8 {
                if kind_name == "hound" {
                    if away < 2.1 {
                        hurt(s, kind[6] as i64);
                        s["cue"] = json!("oops");
                    }
                } else {
                    let up = if kind_name == "brute" { 1.5 } else { 1.25 };
                    let speed = if kind_name == "brute" { 0.21 } else { 0.18 };
                    let dy = (1.2 - up) / away * speed;
                    let from = [
                        n(&foe["x"]) + dx / away * 0.8,
                        up,
                        n(&foe["z"]) + dz / away * 0.8,
                    ];
                    throw_fire(
                        s,
                        from,
                        dx / away * speed,
                        dy,
                        dz / away * speed,
                        kind[6] as i64,
                    );
                    if kind_name == "brute" {
                        for turn in [-0.16, 0.16] {
                            let c = math::cos(turn);
                            let sn = math::sin(turn);
                            throw_fire(
                                s,
                                from,
                                (dx * c - dz * sn) / away * speed,
                                dy,
                                (dx * sn + dz * c) / away * speed,
                                kind[6] as i64,
                            );
                        }
                    }
                    if name(&s["cue"]).is_empty() {
                        s["cue"] = json!("splat");
                    }
                }
            }
        } else if yes(&foe["sees"]) && i(&foe["wait"]) == 0 && away < kind[5] {
            foe["swing"] = json!(22);
            foe["wait"] = json!(kind[7] as i64 + roll(s, 30));
        } else {
            let mut mx = dx / away;
            let mut mz = dz / away;
            if yes(&foe["sees"]) && kind_name == "gunner" && away < 8. {
                let way = if (i(&s["clock"]) / 90 + index as i64) % 2 == 0 {
                    1.
                } else {
                    -1.
                };
                let x = mx;
                mx = -mz * way;
                mz = x * way;
            } else if !yes(&foe["sees"]) && !seq(&s["field"]).is_empty() {
                let c = (n(&foe["x"]) / 3.).floor() as i64;
                let r = (n(&foe["z"]) / 3.).floor() as i64;
                let cell = r * i(&level["wide"]) + c;
                let mut best = i(&s["field"][cell as usize]);
                let mut to = cell;
                for way in [1, -1, i(&level["wide"]), -i(&level["wide"])] {
                    let candidate = cell + way;
                    if candidate >= 0
                        && (candidate as usize) < seq(&s["field"]).len()
                        && i(&s["field"][candidate as usize]) < best
                    {
                        best = i(&s["field"][candidate as usize]);
                        to = candidate;
                    }
                }
                mx = (to % i(&level["wide"])) as f64 * 3. + 1.5 - n(&foe["x"]);
                mz = (to / i(&level["wide"])) as f64 * 3. + 1.5 - n(&foe["z"]);
                let size = (mx * mx + mz * mz).sqrt().max(0.01);
                mx /= size;
                mz /= size;
                if best > 9000 {
                    mx = 0.;
                    mz = 0.;
                }
            }
            if yes(&foe["sees"]) && away < 1.4 {
                mx = 0.;
                mz = 0.;
            }
            let foes = s["foes"].clone();
            for offset in 1..4 {
                let other = &foes[(index + offset + i(&s["clock"]) as usize) % seq(&foes).len()];
                let ox = n(&foe["x"]) - n(&other["x"]);
                let oz = n(&foe["z"]) - n(&other["z"]);
                let gap = ox * ox + oz * oz;
                if gap < 1.7 && gap > 0.0001 && i(&other["health"]) > 0 {
                    mx += ox * 0.8;
                    mz += oz * 0.8;
                }
            }
            let pace = kind[3];
            let edge = kind[0] * 0.9;
            let x = n(&foe["x"]) + mx * pace;
            let z = n(&foe["z"]) + mz * pace;
            let sx = if mx > 0. { edge } else { -edge };
            let sz = if mz > 0. { edge } else { -edge };
            if !solid(&s["rows"], x + sx, n(&foe["z"]) - edge * 0.8)
                && !solid(&s["rows"], x + sx, n(&foe["z"]) + edge * 0.8)
            {
                foe["x"] = json!(x);
            }
            if !solid(&s["rows"], n(&foe["x"]) - edge * 0.8, z + sz)
                && !solid(&s["rows"], n(&foe["x"]) + edge * 0.8, z + sz)
            {
                foe["z"] = json!(z);
            }
            if mx * mx + mz * mz > 0.01 {
                foe["yaw"] = json!(math::atan2(mx, -mz).to_degrees());
                foe["stride"] = json!(i(&foe["stride"]) + 1);
            }
        }
    }
    s["foes"][index] = foe;
}

fn take(s: &mut Value, item: &str) -> String {
    match item {
        "health" => {
            if i(&s["health"]) >= 100 {
                return String::new();
            }
            s["health"] = json!((i(&s["health"]) + 25).min(100));
            "+25 health".into()
        }
        "armor" => {
            if i(&s["armor"]) >= 100 {
                return String::new();
            }
            s["armor"] = json!((i(&s["armor"]) + 50).min(100));
            "+50 armour".into()
        }
        "bullets" => {
            s["ammo"][0] = json!((i(&s["ammo"][0]) + 50).min(200));
            "+50 bullets".into()
        }
        "shells" => {
            s["ammo"][1] = json!((i(&s["ammo"][1]) + 12).min(50));
            "+12 shells".into()
        }
        "cells" => {
            s["ammo"][2] = json!((i(&s["ammo"][2]) + 12).min(60));
            "+12 cells".into()
        }
        "scatter" => {
            s["owned"][1] = json!(true);
            s["ammo"][1] = json!(i(&s["ammo"][1]) + 12);
            s["gun"] = json!(1);
            "Scatter gun! Press 2".into()
        }
        "plasma" => {
            s["owned"][2] = json!(true);
            s["ammo"][2] = json!(i(&s["ammo"][2]) + 16);
            s["gun"] = json!(2);
            "Plasma gun! Press 3".into()
        }
        _ => {
            let color = item.strip_prefix("key-").unwrap_or(item);
            s["keys"].as_array_mut().expect("keys").push(json!(color));
            format!("You have the {color} key")
        }
    }
}
fn clock_text(ticks: i64) -> String {
    let seconds = ticks / 60;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
fn transition(scene: &str, saves: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    let state = json!({"saves":saves});
    let mut out = TickOutputV1::state(state.clone());
    out.request(CommandV1::SceneState(state))?;
    out.request(CommandV1::Transition(scene.into()))?;
    Ok(out)
}

impl GameModuleV1 for EmberDepths {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut s = state.into_value();
        if input.action("Escape") {
            return transition("menu", s["saves"].clone());
        }
        if input.action("restart") || input.action("start") && (yes(&s["dead"]) || yes(&s["won"])) {
            return transition("depths", s["saves"].clone());
        }
        let from = input.view_origin.map(f64::from);
        let ray = input.view_direction.map(f64::from);
        if input.phase == PhaseV1::Enter {
            let saves = input
                .scene_state
                .as_ref()
                .and_then(|v| v.get("saves"))
                .cloned()
                .or_else(|| s.get("saves").cloned())
                .unwrap_or_else(|| json!({}));
            let best = i(&saves["ember_depths"]["best"]);
            let data = input.data.as_deref().unwrap_or(&Value::Null);
            s = json!({"saves":saves,"best":best,"clock":0,"dice":77,"rows":data["rows"],
                "health":100,"armor":0,"ammo":[100,0,0],"owned":[true,false,false],"gun":0,
                "cooldown":0,"kick":0,"keys":[],"kills":0,"foes":[],"shots":[],"balls":[],
                "booms":[],"blood":[],"taken":[],"opened":{},"pain":0,"noise":0,"lift":0,
                "field":[],"fresh":[],"queue":[],"head":0,"root":-1,
                "notice":"Find three keys and reach the lift","noticeEnd":240,
                "dead":false,"won":false,"paused":false,"cue":"","hidden":{}});
            for foe in seq(&data["foes"]) {
                s["foes"]
                    .as_array_mut()
                    .expect("foes")
                    .push(json!({"kind":foe["kind"],
                    "x":foe["at"][0],"z":foe["at"][1],"yaw":180.,
                    "health":foe_kind(name(&foe["kind"]))[2] as i64,
                    "awake":false,"sees":false,"stun":0,"wait":20,"swing":0,"fall":0,"stride":0}));
            }
            for _ in seq(&data["items"]) {
                s["taken"].as_array_mut().expect("taken").push(json!(false));
            }
            for door in seq(&data["doors"]) {
                s["opened"][name(&door["color"])] = json!(0);
            }
        }
        if input.phase != PhaseV1::Step {
            if let Some(data) = &input.data {
                s["level"] = data.as_ref().clone();
            }
        }
        let level = s["level"].clone();
        if (input.action("pause") || input.action("p")) && !yes(&s["dead"]) && !yes(&s["won"]) {
            s["paused"] = json!(!yes(&s["paused"]));
        }
        let mut active = BTreeMap::new();
        let mut checkpoint = false;
        s["cue"] = json!("");
        if input.phase == PhaseV1::Enter {
            active.insert("lift-lock".to_string(), false);
        }
        if input.phase == PhaseV1::Step && !yes(&s["paused"]) && !yes(&s["dead"]) && !yes(&s["won"])
        {
            s["clock"] = json!(i(&s["clock"]) + 1);
            s["x"] = json!(from[0]);
            s["z"] = json!(from[2]);
            for key in ["cooldown", "kick", "pain", "noise"] {
                s[key] = json!((i(&s[key]) - 1).max(0));
            }
            for gun in 0..3 {
                if input.action(&(gun + 1).to_string()) && yes(&s["owned"][gun]) {
                    s["gun"] = json!(gun);
                    s["cooldown"] = json!(i(&s["cooldown"]).max(10));
                }
            }
            let fire = input.controls.held.contains("interact") || input.action("interact");
            if fire && i(&s["cooldown"]) == 0 {
                let gun = i(&s["gun"]) as usize;
                if i(&s["ammo"][gun]) == 0 {
                    for index in 0..3 {
                        if yes(&s["owned"][index]) && i(&s["ammo"][index]) > 0 {
                            s["gun"] = json!(index);
                        }
                    }
                    if i(&s["ammo"][i(&s["gun"]) as usize]) == 0 {
                        say(&mut s, "Out of ammunition", 60);
                    }
                    s["cooldown"] = json!(14);
                } else {
                    s["ammo"][gun] = json!(i(&s["ammo"][gun]) - 1);
                    s["kick"] = json!(8);
                    s["noise"] = json!(20);
                    if gun == 0 {
                        s["cooldown"] = json!(9);
                        s["cue"] = json!("revolver-fire");
                        if strike(&mut s, from, ray, 14) {
                            s["cue"] = json!("bullet-hit");
                        }
                    } else if gun == 1 {
                        s["cooldown"] = json!(42);
                        s["cue"] = json!("blast");
                        for _ in 0..8 {
                            let a = (roll(&mut s, 200) - 100) as f64 * 0.0009;
                            let b = (roll(&mut s, 200) - 100) as f64 * 0.0005;
                            strike(
                                &mut s,
                                from,
                                [ray[0] - ray[2] * a, ray[1] + b, ray[2] + ray[0] * a],
                                11,
                            );
                        }
                    } else {
                        s["cooldown"] = json!(24);
                        s["cue"] = json!("hand-cannon");
                        s["balls"].as_array_mut().expect("balls").push(
                            json!({"x":from[0]+ray[0]*0.6,
                            "y":from[1]-0.15+ray[1]*0.6,"z":from[2]+ray[2]*0.6,
                            "dx":ray[0]*0.5,"dy":ray[1]*0.5,"dz":ray[2]*0.5}),
                        );
                        if seq(&s["balls"]).len() > 6 {
                            s["balls"].as_array_mut().expect("balls").remove(0);
                        }
                    }
                }
            }
            spread(&mut s, i(&level["wide"]));
            for index in 0..seq(&s["foes"]).len() {
                if i(&s["foes"][index]["health"]) > 0 {
                    foe_step(&mut s, index, &level);
                } else if i(&s["foes"][index]["fall"]) < 24 {
                    s["foes"][index]["fall"] = json!(i(&s["foes"][index]["fall"]) + 1);
                }
            }
            let mut flying = Vec::new();
            let shots = s["shots"].clone();
            for shot in seq(&shots) {
                let mut shot = shot.clone();
                for axis in ["x", "y", "z"] {
                    let delta = match axis {
                        "x" => "dx",
                        "y" => "dy",
                        _ => "dz",
                    };
                    shot[axis] = json!(n(&shot[axis]) + n(&shot[delta]));
                }
                let a = n(&shot["x"]) - n(&s["x"]);
                let b = n(&shot["z"]) - n(&s["z"]);
                if a * a + b * b < 0.3 && n(&shot["y"]) > 0. && n(&shot["y"]) < 1.8 {
                    hurt(&mut s, i(&shot["damage"]));
                    s["cue"] = json!("oops");
                } else if n(&shot["y"]) > 0.
                    && n(&shot["y"]) < 4.
                    && !solid(&s["rows"], n(&shot["x"]), n(&shot["z"]))
                {
                    flying.push(shot);
                }
            }
            s["shots"] = json!(flying);
            let mut sent = Vec::new();
            let balls = s["balls"].clone();
            for ball in seq(&balls) {
                let mut ball = ball.clone();
                for axis in ["x", "y", "z"] {
                    let delta = match axis {
                        "x" => "dx",
                        "y" => "dy",
                        _ => "dz",
                    };
                    ball[axis] = json!(n(&ball[axis]) + n(&ball[delta]));
                }
                let mut burst = n(&ball["y"]) < 0.1
                    || n(&ball["y"]) > 3.9
                    || solid(&s["rows"], n(&ball["x"]), n(&ball["z"]));
                if burst {
                    ball["x"] = json!(n(&ball["x"]) - n(&ball["dx"]));
                    ball["z"] = json!(n(&ball["z"]) - n(&ball["dz"]));
                }
                for foe in seq(&s["foes"]) {
                    let size = foe_kind(name(&foe["kind"]));
                    let a = n(&foe["x"]) - n(&ball["x"]);
                    let b = n(&foe["z"]) - n(&ball["z"]);
                    if i(&foe["health"]) > 0
                        && a * a + b * b < (size[0] + 0.25).powi(2)
                        && n(&ball["y"]) < size[1]
                    {
                        burst = true;
                    }
                }
                if burst {
                    explode(&mut s, n(&ball["x"]), n(&ball["y"]), n(&ball["z"]));
                    s["cue"] = json!("depths-plasma-burst");
                } else {
                    sent.push(ball);
                }
            }
            s["balls"] = json!(sent);
            for (index, item) in seq(&level["items"]).iter().enumerate() {
                if yes(&s["taken"][index]) {
                    continue;
                }
                let a = n(&item["at"][0]) - n(&s["x"]);
                let b = n(&item["at"][1]) - n(&s["z"]);
                if a * a + b * b < 1.3 {
                    let kind = name(&item["kind"]);
                    let text = take(&mut s, kind);
                    if !text.is_empty() {
                        s["taken"][index] = json!(true);
                        say(&mut s, text, 110);
                        s["cue"] = json!(if kind.starts_with("key") {
                            "key-ring"
                        } else {
                            "coin-sound"
                        });
                    }
                }
            }
            for door in seq(&level["doors"]) {
                let color = name(&door["color"]);
                let open = i(&s["opened"][color]);
                if open > 0 {
                    if open < 40 {
                        s["opened"][color] = json!(open + 1);
                    }
                    if open == 26 {
                        active.insert(format!("lock-{color}"), false);
                        for cell in seq(&door["cells"]) {
                            let row = i(&cell[1]) as usize;
                            s["rows"][row] = json!(i(&s["rows"][row]) - (1 << i(&cell[0])));
                        }
                        s["root"] = json!(-1);
                    }
                    continue;
                }
                let a = n(&door["at"][0]) - n(&s["x"]);
                let b = n(&door["at"][1]) - n(&s["z"]);
                if a * a + b * b < 14. {
                    if contains(&s["keys"], color) {
                        s["opened"][color] = json!(1);
                        s["cue"] = json!("door");
                        say(&mut s, format!("The {color} door opens"), 100);
                    } else if i(&s["clock"]) > i(&s["noticeEnd"]) {
                        say(&mut s, format!("You need the {color} key"), 70);
                    }
                }
            }
            if i(&s["lift"]) > 0 || n(&s["x"]) > 39.4 && n(&s["x"]) < 44.6 && n(&s["z"]) < 5.4 {
                if i(&s["lift"]) == 0 {
                    s["cue"] = json!("lift");
                    active.insert("lift-lock".into(), true);
                    say(&mut s, "Going up", 100);
                }
                s["lift"] = json!(i(&s["lift"]) + 1);
                if i(&s["lift"]) > 80 {
                    s["won"] = json!(true);
                    s["cue"] = json!("awaken");
                    s["newBest"] = json!(i(&s["best"]) == 0 || i(&s["clock"]) < i(&s["best"]));
                    if yes(&s["newBest"]) {
                        s["best"] = s["clock"].clone();
                        s["saves"]["ember_depths"] = json!({"version":1,"best":s["best"]});
                        checkpoint = true;
                    }
                }
            }
        }
        present(input, s, level, active, checkpoint, from, ray)
    }
}

fn present(
    input: TickInputV1,
    mut s: Value,
    level: Value,
    active: BTreeMap<String, bool>,
    checkpoint: bool,
    from: [f64; 3],
    ray: [f64; 3],
) -> Result<TickOutputV1, ModuleErrorV1> {
    let mut poses = BTreeMap::new();
    let mut frames = BTreeMap::new();
    for (index, foe) in seq(&s["foes"]).iter().enumerate() {
        let id = format!("foe-{index}");
        poses.insert(id.clone(), [n(&foe["x"]), 0., n(&foe["z"]), n(&foe["yaw"])]);
        let frame = if i(&foe["fall"]) > 0 {
            11 + (i(&foe["fall"]) / 6).min(3)
        } else if i(&foe["stun"]) > 0 {
            10
        } else if i(&foe["swing"]) > 8 {
            8
        } else if i(&foe["swing"]) > 0 {
            9
        } else {
            i(&foe["stride"]) / if name(&foe["kind"]) == "hound" { 3 } else { 6 } % 8
        };
        frames.insert(id, frame as u32);
    }
    let turn = (i(&s["clock"]) * 2 % 360) as f64;
    for (index, item) in seq(&level["items"]).iter().enumerate() {
        let id = format!("item-{index}");
        s["hidden"][&id] = s["taken"][index].clone();
        if !yes(&s["taken"][index]) {
            poses.insert(
                id,
                [
                    n(&item["at"][0]),
                    0.12 + math::sin(i(&s["clock"]) as f64 * 0.06) * 0.08,
                    n(&item["at"][1]),
                    turn,
                ],
            );
        }
    }
    for (key, prefix, limit) in [("shots", "shot", 20), ("balls", "plasma", 6)] {
        for index in 0..limit {
            let id = format!("{prefix}-{index}");
            s["hidden"][&id] = json!(index >= seq(&s[key]).len());
            if index < seq(&s[key]).len() {
                let shot = &s[key][index];
                let yaw = if key == "shots" {
                    turn * 4.
                } else {
                    math::atan2(n(&shot["dx"]), -n(&shot["dz"])).to_degrees()
                };
                poses.insert(id, [n(&shot["x"]), n(&shot["y"]), n(&shot["z"]), yaw]);
            }
        }
    }
    if input.phase == PhaseV1::Step && !yes(&s["paused"]) {
        for key in ["booms", "blood"] {
            for effect in s[key].as_array_mut().expect("effects") {
                effect["age"] = json!(i(&effect["age"]) + 1);
            }
            let max = if key == "booms" { 16 } else { 18 };
            s[key]
                .as_array_mut()
                .expect("effects")
                .retain(|effect| i(&effect["age"]) < max);
        }
    }
    for (key, prefix, limit) in [("booms", "boom", 5), ("blood", "blood", 6)] {
        for index in 0..limit {
            let id = format!("{prefix}-{index}");
            s["hidden"][&id] = json!(index >= seq(&s[key]).len());
            if index < seq(&s[key]).len() {
                let effect = &s[key][index];
                poses.insert(
                    id.clone(),
                    [
                        n(&effect["x"]),
                        if key == "booms" { n(&effect["y"]) } else { 0. },
                        n(&effect["z"]),
                        0.,
                    ],
                );
                frames.insert(
                    id,
                    (i(&effect["age"]) / if key == "booms" { 4 } else { 6 })
                        .min(if key == "booms" { 3 } else { 2 }) as u32,
                );
            }
        }
    }
    for door in seq(&level["doors"]) {
        let color = name(&door["color"]);
        let opening_ticks = i(&s["opened"][color]);
        // The collision lock is removed as the opening counter advances past 26.
        frames.insert(format!("reader-{color}"), u32::from(opening_ticks > 26));
        let open = (opening_ticks as f64 / 34.).min(1.);
        poses.insert(
            format!("door-{color}"),
            [
                n(&door["at"][0]),
                -open * 4.05,
                n(&door["at"][1]),
                n(&door["yaw"]),
            ],
        );
    }
    poses.insert(
        "lift-gate".into(),
        [42., (4. - i(&s["lift"]) as f64 * 0.12).max(0.), 6.2, 0.],
    );
    s["hidden"]["lift-gate"] = json!(i(&s["lift"]) == 0);
    let flat = (ray[0] * ray[0] + ray[2] * ray[2]).sqrt().max(0.01);
    let right = [-ray[2] / flat, ray[0] / flat];
    let up = [-ray[0] * ray[1] / flat, flat, -ray[2] * ray[1] / flat];
    let yaw = math::atan2(ray[0], -ray[2]).to_degrees();
    let moves = input.controls.movement[0].abs() + input.controls.movement[1].abs() > 0.1;
    let sway = if moves {
        math::sin(i(&s["clock"]) as f64 * 0.2) * 0.007
    } else {
        0.
    };
    let ahead = 0.37 - i(&s["kick"]) as f64 * 0.007;
    let side = 0.13 + sway;
    let down = 0.14 + sway.abs();
    for (index, id) in ["gun-pistol", "gun-scatter", "gun-plasma"]
        .iter()
        .enumerate()
    {
        s["hidden"][*id] = json!(index != i(&s["gun"]) as usize || yes(&s["dead"]));
        if index == i(&s["gun"]) as usize {
            poses.insert(
                (*id).into(),
                [
                    from[0] + ray[0] * ahead + right[0] * side - up[0] * down,
                    from[1] + ray[1] * ahead - up[1] * down,
                    from[2] + ray[2] * ahead + right[1] * side - up[2] * down,
                    yaw,
                ],
            );
        }
    }
    s["hidden"]["flash"] = json!(i(&s["kick"]) < 6);
    if i(&s["kick"]) >= 6 {
        poses.insert(
            "flash".into(),
            [
                from[0] + ray[0] * 0.8 + right[0] * side - up[0] * 0.135,
                from[1] + ray[1] * 0.8 - up[1] * 0.135,
                from[2] + ray[2] * 0.8 + right[1] * side - up[2] * 0.135,
                yaw,
            ],
        );
    }
    s["playing"] = json!(!yes(&s["paused"]) && !yes(&s["dead"]) && !yes(&s["won"]));
    s["message"] = json!(yes(&s["playing"]) && i(&s["clock"]) < i(&s["noticeEnd"]));
    s["red"] = json!(i(&s["pain"]) > 0);
    s["armorText"] = json!(i(&s["armor"]).to_string());
    s["ammoText"] = json!(i(&s["ammo"][i(&s["gun"]) as usize]).to_string());
    s["gunText"] = json!(["Pistol", "Scatter gun", "Plasma gun"][i(&s["gun"]) as usize]);
    s["keyBlue"] = json!(contains(&s["keys"], "blue"));
    s["keyGold"] = json!(contains(&s["keys"], "gold"));
    s["keyRed"] = json!(contains(&s["keys"], "red"));
    s["has2"] = s["owned"][1].clone();
    s["has3"] = s["owned"][2].clone();
    s["killText"] = json!(format!("{} / {}", i(&s["kills"]), seq(&s["foes"]).len()));
    s["timeText"] = json!(clock_text(i(&s["clock"])));
    s["bestText"] = json!(if yes(&s["won"]) && yes(&s["newBest"]) {
        "New best time!".into()
    } else if i(&s["best"]) > 0 {
        format!("Best time {}", clock_text(i(&s["best"])))
    } else {
        String::new()
    });
    let cue = name(&s["cue"]).to_owned();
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
    for (entity, enabled) in active {
        out.request(CommandV1::Active {
            entity,
            active: enabled,
        })?;
    }
    if !cue.is_empty() {
        out.request(CommandV1::Sound(cue))?;
    }
    if checkpoint {
        out.request(CommandV1::CheckpointData(
            json!({"version":1,"games":s["saves"]}),
        ))?;
    }
    Ok(out)
}

export_module!("gallery-ember-depths", state_version = 1, EmberDepths);
