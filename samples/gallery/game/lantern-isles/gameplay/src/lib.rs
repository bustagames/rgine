use std::collections::BTreeMap;

use rgine_module_api::{
    CommandV1, GameModuleV1, LifecycleV1, ModuleErrorV1, PhaseV1, PoseV1, StateV1, TickInputV1,
    TickOutputV1, Value, export_module, json, math,
};

#[derive(Default)]
struct LanternIsles;

fn n(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}
fn i(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}
fn yes(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn entries(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn xyz(v: &Value) -> [f64; 3] {
    [n(&v[0]), n(&v[1]), n(&v[2])]
}
fn near(s: &Value, x: f64, y: f64, z: f64, reach: f64) -> bool {
    (n(&s["x"]) - x).powi(2) + (n(&s["y"]) - y).powi(2) + (n(&s["z"]) - z).powi(2) < reach * reach
}
fn over(b: &[f64; 5], x: f64, z: f64) -> bool {
    (x - b[0]).abs() <= b[3] + 0.15 && (z - b[2]).abs() <= b[4] + 0.15
}
fn turn(from: f64, to: f64, most: f64) -> f64 {
    let mut left = (to - from) % 360.;
    if left > 180. {
        left -= 360.;
    }
    if left < -180. {
        left += 360.;
    }
    from + left.clamp(-most, most)
}
fn respawn(s: &mut Value) {
    s["x"] = s["home"][0].clone();
    s["y"] = s["home"][1].clone();
    s["z"] = s["home"][2].clone();
    s["vx"] = json!(0.);
    s["vy"] = json!(0.);
    s["vz"] = json!(0.);
    s["ground"] = json!(-1);
    s["hurt"] = json!(50);
}
fn set_pose(poses: &mut BTreeMap<String, [f64; 4]>, id: impl Into<String>, pose: [f64; 4]) {
    poses.insert(id.into(), pose);
}

impl GameModuleV1 for LanternIsles {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut s = state.into_value();
        if input.phase == PhaseV1::Enter {
            let saves = input
                .scene_state
                .as_ref()
                .and_then(|state| state.get("saves"))
                .cloned()
                .or_else(|| s.get("saves").cloned())
                .unwrap_or_else(|| json!({}));
            let best = i(&saves["lantern_isles"]["best"]);
            s = json!({"saves":saves,"clock":0,"time":0,"best":best,
                "home":[0.,0.,3.],"yaw":0.,"frame":0,"air":0,"buffer":0,"landed":0,"stride":0.,
                "hidden":{},"coins":0,"lit":[false,false,false],"lights":0,"won":false,
                "notice":"","noticeEnd":0,"beetles":[true,true,true],"pickups":[],"stomps":[],
                "focus":[0.,0.,3.]});
            respawn(&mut s);
            s["hurt"] = json!(0);
        }
        if input.action("Escape") {
            let scene_state = json!({"saves":s["saves"]});
            let mut out = TickOutputV1::state(s);
            out.request(CommandV1::SceneState(scene_state))?;
            out.request(CommandV1::Transition("menu".into()))?;
            return Ok(out);
        }
        if input.action("restart") {
            let scene_state = json!({"saves":s["saves"]});
            let mut out = TickOutputV1::state(s);
            out.request(CommandV1::SceneState(scene_state))?;
            out.request(CommandV1::Transition("isles".into()))?;
            return Ok(out);
        }
        if input.phase != PhaseV1::Step {
            if let Some(data) = &input.data {
                s["level"] = data.as_ref().clone();
            }
        }
        let level = s["level"].clone();
        let run = input.phase == PhaseV1::Step && input.lifecycle != Some(LifecycleV1::Suspend);
        let mut sound: Option<&str> = None;
        let mut checkpoint = false;
        let mut poses = BTreeMap::new();
        let mut frames = BTreeMap::new();
        let old_y = n(&s["y"]);
        let mut blocks: Vec<[f64; 5]> = entries(&level["ground"])
            .iter()
            .map(|b| [n(&b[0]), n(&b[1]), n(&b[2]), n(&b[3]), n(&b[4])])
            .collect();
        let first = blocks.len();
        let mut slides = Vec::new();
        let ahead = if run { 1 } else { 0 };
        for lift in entries(&level["lifts"]) {
            let before = 0.5 - 0.5 * math::cos(i(&s["clock"]) as f64 * n(&lift["rate"]));
            let after = 0.5 - 0.5 * math::cos((i(&s["clock"]) + ahead) as f64 * n(&lift["rate"]));
            let from = xyz(&lift["from"]);
            let to = xyz(&lift["to"]);
            let at = [
                from[0] + (to[0] - from[0]) * after,
                from[1] + (to[1] - from[1]) * after,
                from[2] + (to[2] - from[2]) * after,
            ];
            slides.push([
                (to[0] - from[0]) * (after - before),
                (to[2] - from[2]) * (after - before),
            ]);
            set_pose(
                &mut poses,
                lift["id"].as_str().unwrap_or(""),
                [at[0], at[1], at[2], 0.],
            );
            blocks.push([at[0], at[1], at[2], 1.25, 1.25]);
        }
        if run {
            s["clock"] = json!(i(&s["clock"]) + 1);
            if !yes(&s["won"]) {
                s["time"] = json!(i(&s["time"]) + 1);
            }
            s["hurt"] = json!((i(&s["hurt"]) - 1).max(0));
            s["landed"] = json!((i(&s["landed"]) - 1).max(0));
            let mut mx = if yes(&s["won"]) {
                0.
            } else {
                f64::from(input.controls.movement[0])
            };
            let mut mz = if yes(&s["won"]) {
                0.
            } else {
                -f64::from(input.controls.movement[1])
            };
            let mut length = (mx * mx + mz * mz).sqrt();
            if length > 1. {
                mx /= length;
                mz /= length;
                length = 1.;
            }
            let grip = if i(&s["ground"]) >= 0 { 0.22 } else { 0.09 };
            s["vx"] = json!(n(&s["vx"]) + (mx * 0.105 - n(&s["vx"])) * grip);
            s["vz"] = json!(n(&s["vz"]) + (mz * 0.105 - n(&s["vz"])) * grip);
            if length > 0.1 {
                s["yaw"] = json!(turn(n(&s["yaw"]), math::atan2(mx, -mz).to_degrees(), 14.));
            }
            s["buffer"] = json!(if input.action("jump") && !yes(&s["won"]) {
                7
            } else {
                (i(&s["buffer"]) - 1).max(0)
            });
            s["air"] = json!(if i(&s["ground"]) >= 0 {
                0
            } else {
                i(&s["air"]) + 1
            });
            if i(&s["buffer"]) > 0 && i(&s["air"]) < 7 && n(&s["vy"]) <= 0. {
                s["vy"] = json!(0.215);
                s["buffer"] = json!(0);
                s["air"] = json!(7);
                s["ground"] = json!(-1);
                sound = Some("hop");
            }
            let ground = i(&s["ground"]);
            if ground >= first as i64 && (ground as usize) < blocks.len() {
                s["x"] = json!(n(&s["x"]) + slides[ground as usize - first][0]);
                s["z"] = json!(n(&s["z"]) + slides[ground as usize - first][1]);
                s["y"] = json!(blocks[ground as usize][1]);
            }
            s["vy"] = json!(n(&s["vy"]) - 0.0105);
            s["x"] = json!(n(&s["x"]) + n(&s["vx"]));
            s["y"] = json!(n(&s["y"]) + n(&s["vy"]));
            s["z"] = json!(n(&s["z"]) + n(&s["vz"]));
            let wall = &level["goal"];
            let dx = n(&s["x"]) - n(&wall[0]);
            let dz = n(&s["z"]) - n(&wall[2]);
            let away = (dx * dx + dz * dz).sqrt();
            if away < 2.1 && away > 0.01 {
                s["x"] = json!(n(&wall[0]) + dx / away * 2.1);
                s["z"] = json!(n(&wall[2]) + dz / away * 2.1);
            }
            let was = i(&s["ground"]);
            s["ground"] = json!(-1);
            for (index, b) in blocks.iter().enumerate() {
                if over(b, n(&s["x"]), n(&s["z"]))
                    && n(&s["vy"]) <= 0.
                    && n(&s["y"]) <= b[1]
                    && old_y >= b[1] - 0.12
                {
                    s["y"] = json!(b[1]);
                    s["ground"] = json!(index);
                }
            }
            if i(&s["ground"]) >= 0 {
                if was < 0 && n(&s["vy"]) < -0.12 {
                    s["landed"] = json!(8);
                    sound = Some("grass-step");
                }
                s["vy"] = json!(0.);
            }
            if n(&s["y"]) < -9. {
                respawn(&mut s);
                sound = Some("oops");
            }
            for (index, c) in entries(&level["coins"]).iter().enumerate() {
                let id = format!("coin-{index}");
                if !yes(&s["hidden"][&id]) && near(&s, n(&c[0]), n(&c[1]) - 0.45, n(&c[2]), 0.95) {
                    s["hidden"][&id] = json!(true);
                    s["coins"] = json!(i(&s["coins"]) + 1);
                    sound = Some("coin-sound");
                    s["pickups"]
                        .as_array_mut()
                        .expect("pickups")
                        .push(json!({"x":c[0],"y":c[1],"z":c[2],"age":0}));
                    if entries(&s["pickups"]).len() > 5 {
                        s["pickups"].as_array_mut().expect("pickups").remove(0);
                    }
                }
            }
            for spring in entries(&level["springs"]) {
                if n(&s["vy"]) <= 0.
                    && near(&s, n(&spring[0]), n(&spring[1]) + 0.3, n(&spring[2]), 0.75)
                {
                    s["vy"] = json!(0.36);
                    s["ground"] = json!(-1);
                    s["air"] = json!(7);
                    sound = Some("boing");
                }
            }
            for index in 0..3 {
                let l = &level["lanterns"][index];
                if !yes(&s["lit"][index]) && near(&s, n(&l[0]), n(&l[1]), n(&l[2]), 1.5) {
                    s["lit"][index] = json!(true);
                    s["lights"] = json!(i(&s["lights"]) + 1);
                    s["home"] = json!([n(&l[0]), n(&l[1]), n(&l[2]) + 1.]);
                    s["notice"] = json!(if i(&s["lights"]) == 3 {
                        "The lighthouse is open"
                    } else {
                        "Lantern lit"
                    });
                    s["noticeEnd"] = json!(i(&s["clock"]) + 150);
                    sound = Some(
                        ["wick-one", "wick-two", "wick-three"][(i(&s["lights"]) - 1) as usize],
                    );
                }
            }
            if !yes(&s["won"])
                && i(&s["lights"]) == 3
                && near(&s, n(&wall[0]), n(&wall[1]), n(&wall[2]) + 2.2, 1.3)
            {
                s["won"] = json!(true);
                s["yaw"] = json!(180.);
                sound = Some("awaken");
                let new_best = i(&s["best"]) == 0 || i(&s["time"]) < i(&s["best"]);
                s["newBest"] = json!(new_best);
                if new_best {
                    s["best"] = s["time"].clone();
                }
                s["saves"]["lantern_isles"] = json!({"version":1,"best":s["best"]});
                checkpoint = true;
            }
        }
        for (index, b) in entries(&level["beetles"]).iter().enumerate() {
            let id = format!("beetle-{index}");
            let t = i(&s["clock"]) as f64 * 0.02 + index as f64;
            let x = n(&b[0]) + math::sin(t) * n(&b[3]);
            set_pose(
                &mut poses,
                &id,
                [
                    x,
                    n(&b[1]),
                    n(&b[2]),
                    if math::cos(t) > 0. { 90. } else { -90. },
                ],
            );
            frames.insert(id.clone(), (i(&s["clock"]) / 4 % 8) as u32);
            if run
                && yes(&s["beetles"][index])
                && i(&s["hurt"]) == 0
                && near(&s, x, n(&b[1]) + 0.1, n(&b[2]), 0.72)
            {
                if n(&s["vy"]) < -0.02 || old_y > n(&b[1]) + 0.3 {
                    s["beetles"][index] = json!(false);
                    s["hidden"][&id] = json!(true);
                    s["vy"] = json!(0.17);
                    s["ground"] = json!(-1);
                    s["air"] = json!(7);
                    sound = Some("wood");
                    s["stomps"]
                        .as_array_mut()
                        .expect("stomps")
                        .push(json!({"x":x,"y":b[1],"z":b[2],"age":0}));
                    if entries(&s["stomps"]).len() > 3 {
                        s["stomps"].as_array_mut().expect("stomps").remove(0);
                    }
                } else {
                    s["hurt"] = json!(60);
                    s["vy"] = json!(0.13);
                    s["ground"] = json!(-1);
                    s["air"] = json!(7);
                    sound = Some("oops");
                    s["vx"] = json!(if n(&s["x"]) > x { 0.2 } else { -0.2 });
                }
            }
        }
        let speed = (n(&s["vx"]).powi(2) + n(&s["vz"]).powi(2)).sqrt();
        if run {
            s["stride"] = json!(n(&s["stride"]) + speed * 5.2);
        }
        let hero_frame = if yes(&s["won"]) {
            16 + i(&s["clock"]) / 8 % 4
        } else if i(&s["ground"]) < 0 {
            if n(&s["vy"]) > 0. { 12 } else { 13 }
        } else if speed > 0.02 {
            4 + n(&s["stride"]) as i64 % 8
        } else if i(&s["landed"]) > 0 {
            if i(&s["landed"]) > 4 { 14 } else { 15 }
        } else {
            i(&s["clock"]) / 14 % 4
        };
        frames.insert("hero".into(), hero_frame as u32);
        set_pose(
            &mut poses,
            "hero",
            [n(&s["x"]), n(&s["y"]), n(&s["z"]), n(&s["yaw"])],
        );
        s["hidden"]["hero"] = json!(i(&s["hurt"]) > 0 && i(&s["hurt"]) / 4 % 2 == 1);
        let mut floor = -100_f64;
        for b in &blocks {
            if over(b, n(&s["x"]), n(&s["z"])) && b[1] <= n(&s["y"]) + 0.05 {
                floor = floor.max(b[1]);
            }
        }
        s["hidden"]["shade"] = json!(floor < -50. || i(&s["ground"]) >= 0);
        set_pose(
            &mut poses,
            "shade",
            [n(&s["x"]), floor.max(-9.) + 0.06, n(&s["z"]), 0.],
        );
        for (index, c) in entries(&level["coins"]).iter().enumerate() {
            set_pose(
                &mut poses,
                format!("coin-{index}"),
                [
                    n(&c[0]),
                    n(&c[1]) + math::sin((i(&s["clock"]) + index as i64 * 9) as f64 * 0.06) * 0.08,
                    n(&c[2]),
                    ((i(&s["clock"]) * 3 + index as i64 * 20) % 360) as f64,
                ],
            );
        }
        if run {
            for key in ["pickups", "stomps"] {
                for effect in s[key].as_array_mut().expect("effects") {
                    effect["age"] = json!(i(&effect["age"]) + 1);
                }
                s[key]
                    .as_array_mut()
                    .expect("effects")
                    .retain(|effect| i(&effect["age"]) < 18);
            }
        }
        for (key, prefix, limit) in [("pickups", "pickup", 5), ("stomps", "stomp", 3)] {
            for index in 0..limit {
                let id = format!("{prefix}-{index}");
                s["hidden"][&id] = json!(index >= entries(&s[key]).len());
                if index < entries(&s[key]).len() {
                    let effect = &s[key][index];
                    set_pose(
                        &mut poses,
                        &id,
                        [n(&effect["x"]), n(&effect["y"]), n(&effect["z"]), 0.],
                    );
                    frames.insert(id, (i(&effect["age"]) / 6).min(2) as u32);
                }
            }
        }
        for index in 0..3 {
            s["hidden"][format!("unlit-{index}")] = s["lit"][index].clone();
            s["hidden"][format!("lit-{index}")] = json!(!yes(&s["lit"][index]));
        }
        s["hidden"]["tower"] = json!(i(&s["lights"]) == 3);
        s["hidden"]["beacon"] = json!(i(&s["lights"]) < 3);
        if input.phase != PhaseV1::Step {
            s["focus"] = json!([s["x"], s["y"], s["z"]]);
        }
        let rest = if floor > -50. {
            floor
        } else {
            n(&s["focus"][1])
        };
        s["focus"][0] = json!(n(&s["focus"][0]) + (n(&s["x"]) - n(&s["focus"][0])) * 0.1);
        s["focus"][1] =
            json!(n(&s["focus"][1]) + (rest.max(n(&s["y"]) - 2.4) - n(&s["focus"][1])) * 0.05);
        s["focus"][2] = json!(n(&s["focus"][2]) + (n(&s["z"]) - n(&s["focus"][2])) * 0.1);
        let f = xyz(&s["focus"]);
        let camera = if yes(&s["won"]) {
            [f[0] + 3., f[1] + 2.4, f[2] + 8.5, -16., 6.]
        } else {
            [f[0] * 0.92, f[1] + 5.2, f[2] + 9., 0., -24.]
        };
        s["message"] = json!(i(&s["clock"]) < i(&s["noticeEnd"]));
        s["lanternText"] = json!(format!("{} / 3", i(&s["lights"])));
        s["coinText"] = json!(format!(
            "{} / {}",
            i(&s["coins"]),
            entries(&level["coins"]).len()
        ));
        let seconds = i(&s["time"]) / 60;
        s["clockText"] = json!(format!("{}:{:02}", seconds / 60, seconds % 60));
        let record = i(&s["best"]) / 60;
        s["bestText"] = json!(format!("Best time {}:{:02}", record / 60, record % 60));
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
        out.request(CommandV1::Camera(camera))?;
        out.request(CommandV1::Cameras(BTreeMap::from([(
            "map".into(),
            [f[0], f[1] + 40., f[2] - 4., 0., -89.9],
        )])))?;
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

export_module!("gallery-lantern-isles", state_version = 1, LanternIsles);
