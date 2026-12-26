use std::collections::BTreeMap;

use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, PointerPhaseV1, PoseV1, ServiceRequestV1,
    StateV1, TickInputV1, TickOutputV1, Value, export_module, json, math,
};

#[derive(Default)]
struct PocketOrchard;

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
fn guest(order: i64, x: f64) -> Value {
    json!({"order":order,"x":x,"leaving":0,"pace":0})
}
fn names(kind: usize) -> &'static str {
    ["apples", "pears", "oranges", "cherries"][kind]
}
fn saved_record(s: &Value) -> Value {
    let orders: Vec<_> = seq(&s["guests"])
        .iter()
        .map(|g| g["order"].clone())
        .collect();
    json!({"version":3,"last":s["last"],"credits":s["credits"],"claims":s["claims"],
        "adClaims":s["adClaims"],"done":s["done"],"next":s["next"],"hives":s["hives"],
        "plots":s["plots"],"basket":s["basket"],"orders":orders,"party":s["party"]})
}
fn begin(saves: Value, data: Value) -> Value {
    json!({"saves":saves,"last":0,"credits":0,"claims":0,"adClaims":0,
        "adPending":false,"reviewPending":false,"status":"Harvest is growing","noticeEnd":0,
        "loaded":false,"rules":data,"done":0,"next":3,"hives":0,"party":false,
        "plots":[[0,2500],[0,1700],[0,900],[-2,0],[-2,0],[-2,0],[-2,0],[-2,0],[-2,0]],
        "basket":[0,0,0,0],"water":5,"refill":0,"clock":0,
        "guests":[guest(0,11.),guest(1,15.),guest(2,19.)],
        "gardener":[2.2,6.4,0.],"goal":[2.2,6.4],"pace":0,"cheer":0,"flying":[],
        "crow":{"on":false,"plot":0,"time":0,"away":0},"rain":{"plot":0,"time":0},
        "cursor":0,"keys":false,"wait":0,"picker":-1,"digging":false,"gift":false})
}
fn restore(s: &mut Value, saved: &Value) -> Result<(), ModuleErrorV1> {
    let version = i(&saved["version"]);
    if ![1, 2, 3].contains(&version) {
        return Err(ModuleErrorV1::new(
            "save-version",
            "Unsupported orchard save version",
        ));
    }
    s["last"] = saved["last"].clone();
    s["credits"] = saved["credits"].clone();
    if version < 3 {
        s["credits"] = json!(i(&s["credits"]) + i(&saved["pending"]) * (2 + i(&saved["level"])));
        for index in 3..(3 + i(&saved["level"])).min(9) as usize {
            s["plots"][index] = json!([-1, 0]);
        }
        if version == 2 {
            s["claims"] = saved["claims"].clone();
            s["adClaims"] = saved["adClaims"].clone();
        }
        s["status"] = json!("Older progress restored");
    } else {
        for key in [
            "claims", "adClaims", "done", "next", "hives", "plots", "basket", "party",
        ] {
            s[key] = saved[key].clone();
        }
        for index in 0..3 {
            s["guests"][index] = guest(i(&saved["orders"][index]), (index as i64 - 1) as f64 * 3.5);
        }
        s["status"] = json!("Progress restored");
    }
    s["loaded"] = json!(true);
    Ok(())
}
fn say(s: &mut Value, text: impl Into<String>) {
    s["status"] = json!(text.into());
    s["noticeEnd"] = json!(i(&s["clock"]) + 170);
}
fn ripe(plot: &Value, fruits: &Value) -> i64 {
    let kind = i(&plot[0]);
    if kind < 0 {
        return 0;
    }
    (i(&plot[1]) / (i(&fruits[kind as usize]["time"]) * 100) - 1).clamp(0, 3)
}
fn order_of<'a>(s: &'a Value, index: i64) -> &'a Value {
    let all = &s["rules"]["orders"];
    let slot = if index < (seq(all).len() as i64) {
        index
    } else {
        8 + (index - 8) % 12
    };
    &all[slot as usize]
}
fn known(s: &Value, kind: usize) -> bool {
    i(&s["done"]) >= i(&s["rules"]["fruits"][kind]["orders"])
}
fn throw_fruit(s: &mut Value, kind: i64, from: [f64; 3], to: [f64; 3], late: i64) {
    if seq(&s["flying"]).len() < 9 {
        s["flying"]
            .as_array_mut()
            .expect("flying")
            .push(json!({"kind":kind,"from":from,"to":to,"time":-late}));
    }
}
fn pick(s: &mut Value, index: usize) -> i64 {
    let plot = s["plots"][index].clone();
    let count = ripe(&plot, &s["rules"]["fruits"]);
    if count == 0 {
        return 0;
    }
    let kind = i(&plot[0]) as usize;
    s["basket"][kind] = json!(i(&s["basket"][kind]) + count);
    s["plots"][index][1] = json!(i(&s["rules"]["fruits"][kind]["time"]) * 100);
    let at = s["rules"]["plots"][index].clone();
    for number in 0..count {
        let from = [n(&at[0]) + (number - 1) as f64 * 0.6, 1.9, n(&at[1]) + 0.8];
        let to = [n(&s["goal"][0]), 0.9, n(&s["goal"][1])];
        throw_fruit(s, kind as i64, from, to, number * 6);
    }
    s["claims"] = json!(i(&s["claims"]) + 1);
    count
}
fn tend(s: &mut Value, index: usize) -> bool {
    let plot = s["plots"][index].clone();
    let at = s["rules"]["plots"][index].clone();
    s["cursor"] = json!(index);
    s["goal"] = json!([n(&at[0]) + 0.5, n(&at[1]) + 1.45]);
    if yes(&s["crow"]["on"])
        && i(&s["crow"]["plot"]) == index as i64
        && i(&s["crow"]["away"]) == 0
        && i(&s["crow"]["time"]) > 40
    {
        s["crow"]["away"] = json!(1);
        s["credits"] = json!(i(&s["credits"]) + 3);
        throw_fruit(
            s,
            4,
            [n(&at[0]), 2.6, n(&at[1])],
            [n(&at[0]), 4.2, n(&at[1])],
            0,
        );
        say(s, "Shoo! It dropped 3 coins");
        s["sound"] = json!("caw");
        return true;
    }
    if i(&plot[0]) < 0 || yes(&s["digging"]) {
        s["picker"] = json!(index);
        s["sound"] = json!("turn");
        return false;
    }
    if pick(s, index) > 0 {
        s["sound"] = json!("orchard-pick");
        return true;
    }
    if i(&s["water"]) == 0 {
        say(s, "The can is empty. It refills soon");
        s["sound"] = json!("oops");
        return false;
    }
    s["water"] = json!(i(&s["water"]) - 1);
    s["plots"][index][1] = json!(
        i(&s["plots"][index][1]) + i(&s["rules"]["fruits"][i(&plot[0]) as usize]["time"]) * 45
    );
    s["rain"] = json!({"plot":index,"time":50});
    s["sound"] = json!("water-plot");
    true
}
fn plant(s: &mut Value, kind: usize) -> bool {
    let index = i(&s["picker"]);
    if index < 0 {
        return false;
    }
    let seed = i(&s["rules"]["fruits"][kind]["seed"]);
    if i(&s["plots"][index as usize][0]) == -2 || !known(s, kind) {
        return false;
    }
    if i(&s["credits"]) < seed {
        say(s, format!("You need {seed} coins"));
        s["sound"] = json!("oops");
        return false;
    }
    s["credits"] = json!(i(&s["credits"]) - seed);
    s["plots"][index as usize] = json!([kind, 0]);
    s["picker"] = json!(-1);
    s["digging"] = json!(false);
    s["sound"] = json!("plant-seed");
    say(s, format!("Planted. It bears {} soon", names(kind)));
    true
}
fn clear_plot(s: &mut Value) -> bool {
    let index = i(&s["picker"]);
    if index < 0 || i(&s["plots"][index as usize][0]) != -2 {
        return false;
    }
    let cost = i(&s["rules"]["clear"][index as usize]);
    if i(&s["credits"]) < cost {
        say(s, format!("You need {cost} coins"));
        s["sound"] = json!("oops");
        return false;
    }
    s["credits"] = json!(i(&s["credits"]) - cost);
    s["plots"][index as usize] = json!([-1, 0]);
    s["sound"] = json!("light-sound");
    say(s, "The plot is clear. Choose a tree");
    true
}
fn can_sell(s: &Value, slot: usize) -> bool {
    let guest = &s["guests"][slot];
    if i(&guest["leaving"]) > 0 || (n(&guest["x"]) - (slot as i64 - 1) as f64 * 3.5).abs() > 0.1 {
        return false;
    }
    for want in seq(&order_of(s, i(&guest["order"]))["wants"]) {
        if i(&s["basket"][i(&want[0]) as usize]) < i(&want[1]) {
            return false;
        }
    }
    true
}
fn sell(s: &mut Value, slot: usize) -> bool {
    if !can_sell(s, slot) {
        if i(&s["guests"][slot]["leaving"]) == 0 {
            say(s, "Not enough fruit yet");
            s["sound"] = json!("oops");
        }
        return false;
    }
    let order = order_of(s, i(&s["guests"][slot]["order"])).clone();
    for want in seq(&order["wants"]) {
        let kind = i(&want[0]) as usize;
        s["basket"][kind] = json!(i(&s["basket"][kind]) - i(&want[1]));
    }
    s["credits"] = json!(i(&s["credits"]) + i(&order["coins"]));
    s["done"] = json!(i(&s["done"]) + 1);
    s["guests"][slot]["leaving"] = json!(1);
    let x = n(&s["guests"][slot]["x"]);
    for number in 0..4 {
        throw_fruit(
            s,
            4,
            [x, 1.6, -6.2],
            [x + (number - 1) as f64 * 0.7 - 0.35, 3.8, -5.4],
            number * 4,
        );
    }
    s["cheer"] = json!(70);
    s["sound"] = json!("sale");
    say(s, format!("Sold for {} coins", i(&order["coins"])));
    for kind in 1..4 {
        if i(&s["rules"]["fruits"][kind]["orders"]) == i(&s["done"]) {
            say(s, format!("New tree: {}!", names(kind)));
            s["sound"] = json!("light-sound");
        }
    }
    if i(&s["done"]) == seq(&s["rules"]["orders"]).len() as i64 {
        s["party"] = json!(true);
        s["sound"] = json!("awaken");
    }
    true
}

fn under(
    s: &Value,
    p: &rgine_module_api::PointerV1,
    view: [u32; 2],
    eye: [f64; 3],
    slope: f64,
) -> i64 {
    let aspect = f64::from(view[0]) / f64::from(view[1]);
    let half = math::tan(17_f64.to_radians()).max(math::tan(16_f64.to_radians()) / aspect);
    let x = (f64::from(p.x) / f64::from(view[0]) * 2. - 1.) * half * aspect;
    let y = (1. - f64::from(p.y) / f64::from(view[1]) * 2.) * half;
    let ray = [
        x,
        math::sin(slope) + y * math::cos(slope),
        -math::cos(slope) + y * math::sin(slope),
    ];
    let mut found = -1;
    let mut best = 1.;
    for index in 0..12 {
        let at = if index < 9 {
            [
                n(&s["rules"]["plots"][index][0]),
                n(&s["rules"]["plots"][index][1]),
            ]
        } else {
            [(index as i64 - 10) as f64 * 3.5, -6.5]
        };
        let tall = index > 8
            || i(&s["plots"][index][0]) >= 0
                && i(&s["plots"][index][1])
                    >= i(&s["rules"]["fruits"][i(&s["plots"][index][0]) as usize]["time"]) * 50;
        let middle = if tall { 1.2 } else { 0.3 };
        let reach = (at[1] - eye[2]) / ray[2];
        let side = (eye[0] + ray[0] * reach - at[0]) / 1.5;
        let high = (eye[1] + ray[1] * reach - middle) / if tall { 1.9 } else { 1.5 };
        let away = side * side + high * high;
        if away < best {
            best = away;
            found = index as i64;
        }
    }
    found
}
fn animate(s: &mut Value) {
    s["clock"] = json!(i(&s["clock"]) + 1);
    s["refill"] = json!(if i(&s["water"]) < 5 {
        i(&s["refill"]) + 1
    } else {
        0
    });
    if i(&s["refill"]) >= 300 {
        s["water"] = json!(i(&s["water"]) + 1);
        s["refill"] = json!(0);
    }
    s["rain"]["time"] = json!((i(&s["rain"]["time"]) - 1).max(0));
    s["cheer"] = json!((i(&s["cheer"]) - 1).max(0));
    let mut me = s["gardener"].clone();
    let goal = s["goal"].clone();
    let mut dx = 0.;
    let mut dz = 0.;
    if (n(&goal[1]) - n(&me[1])).abs() > 0.1 {
        let lane = if n(&me[0]) < 0. { -2.2 } else { 2.2 };
        if (lane - n(&me[0])).abs() > 0.1 {
            dx = lane - n(&me[0]);
        } else {
            dz = n(&goal[1]) - n(&me[1]);
        }
    } else if (n(&goal[0]) - n(&me[0])).abs() > 0.1 {
        dx = n(&goal[0]) - n(&me[0]);
    }
    if dx != 0. || dz != 0. {
        me[0] = json!(n(&me[0]) + dx.clamp(-0.13, 0.13));
        me[1] = json!(n(&me[1]) + dz.clamp(-0.13, 0.13));
        me[2] = json!(math::atan2(dx, -dz).to_degrees());
        s["pace"] = json!(i(&s["pace"]) + 1);
    } else {
        me[2] = json!(if i(&s["cheer"]) > 0 { 180. } else { 0. });
        s["pace"] = json!(0);
    }
    s["gardener"] = me;
    for index in 0..3 {
        let mut g = s["guests"][index].clone();
        let stand = (index as i64 - 1) as f64 * 3.5;
        if i(&g["leaving"]) > 0 {
            g["leaving"] = json!(i(&g["leaving"]) + 1);
            if i(&g["leaving"]) > 50 {
                g["x"] = json!(n(&g["x"]) - 0.09);
                g["pace"] = json!(i(&g["pace"]) + 1);
            }
            if n(&g["x"]) < -19. {
                g = guest(i(&s["next"]), 19.);
                s["next"] = json!(i(&s["next"]) + 1);
            }
        } else if n(&g["x"]) > stand {
            g["x"] = json!((n(&g["x"]) - 0.09).max(stand));
            g["pace"] = json!(i(&g["pace"]) + 1);
        } else {
            g["pace"] = json!(0);
        }
        s["guests"][index] = g;
    }
    for fruit in s["flying"].as_array_mut().expect("flying") {
        fruit["time"] = json!(i(&fruit["time"]) + 1);
    }
    s["flying"]
        .as_array_mut()
        .expect("flying")
        .retain(|fruit| i(&fruit["time"]) < 34);
    let mut crow = s["crow"].clone();
    if yes(&crow["on"]) {
        crow["time"] = json!(i(&crow["time"]) + 1);
        if i(&crow["away"]) > 0 {
            crow["away"] = json!(i(&crow["away"]) + 1);
            if i(&crow["away"]) > 70 {
                crow["on"] = json!(false);
            }
        } else if i(&crow["time"]) > 420
            || ripe(
                &s["plots"][i(&crow["plot"]) as usize],
                &s["rules"]["fruits"],
            ) == 0
        {
            let plot = i(&crow["plot"]) as usize;
            if ripe(&s["plots"][plot], &s["rules"]["fruits"]) > 0 {
                let kind = i(&s["plots"][plot][0]) as usize;
                s["plots"][plot][1] =
                    json!(i(&s["plots"][plot][1]) - i(&s["rules"]["fruits"][kind]["time"]) * 100);
                say(s, "The crow stole a fruit!");
            }
            crow["away"] = json!(1);
        }
    } else if i(&s["done"]) >= 2 && i(&s["clock"]) % 1500 == 0 {
        for number in 0..9 {
            let plot = (number + i(&s["clock"]) / 1500 * 4) % 9;
            if ripe(&s["plots"][plot as usize], &s["rules"]["fruits"]) > 0 {
                crow = json!({"on":true,"plot":plot,"time":0,"away":0});
                s["sound"] = json!("caw");
                break;
            }
        }
    }
    s["crow"] = crow;
}
fn show(s: &mut Value) {
    let fruits = s["rules"]["fruits"].clone();
    let goal = seq(&s["rules"]["orders"]).len() as i64;
    s["fair"] = json!(i(&s["done"]) >= goal);
    s["doneText"] = json!(format!("{} / {}", i(&s["done"]).min(goal), goal));
    s["message"] = json!(i(&s["clock"]) < i(&s["noticeEnd"]) && !yes(&s["party"]));
    s["playing"] = json!(!yes(&s["party"]));
    for kind in 0..4 {
        s[format!("basket{kind}")] = s["basket"][kind].clone();
        s[format!("known{kind}")] = json!(known(s, kind));
        s[format!("seed{kind}")] = fruits[kind]["seed"].clone();
    }
    for index in 0..5 {
        s[format!("water{index}")] = json!(index < i(&s["water"]));
    }
    let mut ready = false;
    for index in 0..3 {
        let g = s["guests"][index].clone();
        let order = order_of(s, i(&g["order"])).clone();
        let here = i(&g["leaving"]) == 0 && n(&g["x"]) <= (index as i64 - 1) as f64 * 3.5 + 0.1;
        let id = format!("order{index}");
        s[&id] = json!(here);
        s[format!("{id}Text")] = order["text"].clone();
        s[format!("{id}Coins")] = order["coins"].clone();
        let sale = can_sell(s, index);
        s[format!("{id}Ready")] = json!(sale);
        ready |= sale;
        for item in 0..2 {
            let wanted = item < seq(&order["wants"]).len();
            s[format!("{id}want{item}")] = json!(wanted);
            s[format!("{id}count{item}")] = json!(if wanted {
                let want = &order["wants"][item];
                format!(
                    "{}/{}",
                    i(&s["basket"][i(&want[0]) as usize]).min(i(&want[1])),
                    i(&want[1])
                )
            } else {
                String::new()
            });
            for kind in 0..4 {
                s[format!("{id}want{item}fruit{kind}")] =
                    json!(wanted && i(&order["wants"][item][0]) == kind);
            }
        }
    }
    let choosing = i(&s["picker"]) >= 0;
    s["choosing"] = json!(choosing);
    let wild = choosing && i(&s["plots"][i(&s["picker"]) as usize][0]) == -2;
    s["wild"] = json!(wild);
    s["sowing"] = json!(choosing && !wild);
    s["clearCost"] = json!(if wild {
        i(&s["rules"]["clear"][i(&s["picker"]) as usize])
    } else {
        0
    });
    let more_bees = i(&s["hives"]) < 3;
    s["moreBees"] = json!(more_bees);
    s["beesCost"] = json!(if more_bees {
        i(&s["rules"]["hives"][i(&s["hives"]) as usize])
    } else {
        0
    });
    let mut any = false;
    s["hidden"] = json!({});
    for index in 0..9 {
        let kind = i(&s["plots"][index][0]);
        any |= ripe(&s["plots"][index], &fruits) > 0;
        s["hidden"][format!("tree-{index}")] = json!(kind < 0);
        s["hidden"][format!("soil-{index}")] = json!(kind != -1);
        s["hidden"][format!("wild-{index}")] = json!(kind != -2);
        s["hidden"][format!("fly-{index}")] =
            json!(index >= seq(&s["flying"]).len() || i(&s["flying"][index]["time"]) < 0);
    }
    for index in 0..3 {
        s["hidden"][format!("hive-{index}")] = json!(index >= i(&s["hives"]));
        s["hidden"][format!("bee-{index}")] = json!(index >= i(&s["hives"]));
    }
    s["hidden"]["crow"] = json!(!yes(&s["crow"]["on"]));
    s["hidden"]["drops"] = json!(i(&s["rain"]["time"]) == 0);
    s["hidden"]["ring"] = json!(!(yes(&s["keys"]) || choosing));
    s["hidden"]["flags"] = json!(i(&s["done"]) < 10);
    s["hidden"]["fair"] = json!(!yes(&s["fair"]));
    s["hidden"]["balloon"] = json!(!yes(&s["fair"]));
    s["hint"] = json!(if i(&s["done"]) > 2 {
        ""
    } else if ready {
        "The basket is full enough. Tap the guest to sell"
    } else if any {
        "Tap a tree with fruit to pick it"
    } else {
        "Tap a growing tree to water it"
    });
    s["helping"] = json!(
        name(&s["hint"]) != ""
            && yes(&s["playing"])
            && !yes(&s["message"])
            && !choosing
            && !yes(&s["digging"])
    );
    s["replacing"] = json!(yes(&s["digging"]) && !choosing);
}
fn poses(s: &Value) -> BTreeMap<String, [f64; 4]> {
    let clock = i(&s["clock"]) as f64;
    let mut poses = BTreeMap::new();
    let plots = &s["rules"]["plots"];
    for index in 0..9 {
        let shake = if i(&s["rain"]["time"]) > 0 && i(&s["rain"]["plot"]) == index as i64 {
            math::sin(clock * 0.8) * 5.
        } else {
            0.
        };
        poses.insert(
            format!("tree-{index}"),
            [n(&plots[index][0]), 0., n(&plots[index][1]), shake],
        );
    }
    for index in 0..3 {
        let g = &s["guests"][index];
        poses.insert(
            format!("guest-{index}"),
            [
                n(&g["x"]),
                0.,
                -6.5,
                if i(&g["pace"]) > 0 { -90. } else { 180. },
            ],
        );
        let turn = clock * 0.05 + index as f64 * 2.;
        poses.insert(
            format!("bee-{index}"),
            [
                8.8 + math::sin(turn) * 1.1,
                1.2 + math::sin(turn * 2.3) * 0.3,
                -3.4 + index as f64 * 1.7 + math::cos(turn) * 0.8,
                turn.to_degrees() % 360.,
            ],
        );
    }
    let me = &s["gardener"];
    poses.insert("gardener".into(), [n(&me[0]), 0., n(&me[1]), n(&me[2])]);
    let cursor = i(&s["cursor"]);
    let spot = if cursor < 9 {
        [n(&plots[cursor as usize][0]), n(&plots[cursor as usize][1])]
    } else {
        [(cursor - 10) as f64 * 3.5, -6.5]
    };
    poses.insert(
        "ring".into(),
        [
            spot[0],
            0.05 + math::sin(clock * 0.1).abs() * 0.08,
            spot[1],
            clock % 360.,
        ],
    );
    let rain = &s["rain"];
    let rain_plot = i(&rain["plot"]) as usize;
    poses.insert(
        "drops".into(),
        [
            n(&plots[rain_plot][0]),
            1. + i(&rain["time"]) as f64 * 0.03,
            n(&plots[rain_plot][1]) + 0.5,
            0.,
        ],
    );
    let crow = &s["crow"];
    let seat = &plots[i(&crow["plot"]) as usize];
    let far = if i(&crow["away"]) > 0 {
        i(&crow["away"]) as f64 / 70.
    } else {
        (1. - i(&crow["time"]) as f64 / 70.).max(0.)
    };
    poses.insert(
        "crow".into(),
        [
            n(&seat[0]) + far * 13.,
            2.75 + far * 6.,
            n(&seat[1]) + 0.2 - far * 5.,
            if i(&crow["away"]) > 0 {
                70.
            } else if far > 0. {
                -110.
            } else {
                160.
            },
        ],
    );
    for (index, fruit) in seq(&s["flying"]).iter().enumerate() {
        let part = i(&fruit["time"]).max(0) as f64 / 34.;
        let from = &fruit["from"];
        let to = &fruit["to"];
        poses.insert(
            format!("fly-{index}"),
            [
                n(&from[0]) + (n(&to[0]) - n(&from[0])) * part,
                n(&from[1]) + (n(&to[1]) - n(&from[1])) * part + math::sin(part * 3.14159) * 1.3,
                n(&from[2]) + (n(&to[2]) - n(&from[2])) * part,
                clock * 9. % 360.,
            ],
        );
    }
    poses.insert(
        "balloon".into(),
        [
            11.5,
            math::sin(clock * 0.012) * 0.7 - 3.5,
            -15.,
            clock * 0.2 % 360.,
        ],
    );
    poses
}
fn frames(s: &Value) -> BTreeMap<String, u32> {
    let mut frames = BTreeMap::new();
    let fruits = &s["rules"]["fruits"];
    for index in 0..9 {
        let plot = &s["plots"][index];
        let kind = i(&plot[0]);
        if kind < 0 {
            continue;
        }
        let full = i(&fruits[kind as usize]["time"]) * 100;
        let stage = if i(&plot[1]) < full / 2 {
            0
        } else if i(&plot[1]) < full {
            1
        } else {
            2 + ripe(plot, fruits)
        };
        frames.insert(format!("tree-{index}"), (kind * 6 + stage) as u32);
    }
    for index in 0..3 {
        let g = &s["guests"][index];
        let step = if i(&g["leaving"]) > 0 && i(&g["leaving"]) < 50 {
            5
        } else if i(&g["pace"]) > 0 {
            1 + i(&g["pace"]) / 6 % 4
        } else {
            0
        };
        frames.insert(
            format!("guest-{index}"),
            (i(&order_of(s, i(&g["order"]))["who"]) * 6 + step) as u32,
        );
    }
    frames.insert(
        "gardener".into(),
        (if i(&s["pace"]) > 0 {
            1 + i(&s["pace"]) / 5 % 4
        } else if i(&s["cheer"]) > 0 {
            i(&s["cheer"]) / 10 % 2 * 5
        } else {
            0
        }) as u32,
    );
    frames.insert(
        "crow".into(),
        (if i(&s["crow"]["away"]) > 0 || i(&s["crow"]["time"]) < 70 {
            1 + i(&s["clock"]) / 5 % 4
        } else {
            0
        }) as u32,
    );
    for (index, fruit) in seq(&s["flying"]).iter().enumerate() {
        frames.insert(format!("fly-{index}"), i(&fruit["kind"]) as u32);
    }
    frames
}

impl GameModuleV1 for PocketOrchard {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut s = state.into_value();
        if input.phase == PhaseV1::Enter {
            let saves = input
                .scene_state
                .as_ref()
                .and_then(|v| v.get("saves"))
                .cloned()
                .or_else(|| s.get("saves").cloned())
                .unwrap_or_else(|| json!({}));
            s = begin(saves, input.data.as_deref().cloned().unwrap_or(Value::Null));
            s["last"] = json!(input.calendar);
            let saved = s["saves"]["orchard"].clone();
            if !saved.is_null() {
                restore(&mut s, &saved)?;
                s["noticeEnd"] = json!(170);
            }
        }
        if input.phase == PhaseV1::Reload {
            if let Some(data) = &input.data {
                s["rules"] = data.as_ref().clone();
            }
        }
        if !yes(&s["loaded"]) && input.phase != PhaseV1::Enter {
            s["last"] = json!(input.calendar);
            s["loaded"] = json!(true);
        }
        s["sound"] = Value::Null;
        let fruits = s["rules"]["fruits"].clone();
        let elapsed = (input.calendar - i(&s["last"])).max(0);
        if elapsed > 0 {
            for index in 0..9 {
                let plot = s["plots"][index].clone();
                let kind = i(&plot[0]);
                if kind >= 0 {
                    s["plots"][index][1] = json!(
                        (i(&plot[1]) + elapsed.min(100000) * (100 + 25 * i(&s["hives"])))
                            .min(i(&fruits[kind as usize]["time"]) * 400)
                    );
                }
            }
            if elapsed > 60 {
                s["water"] = json!(5);
            }
        }
        s["last"] = json!(i(&s["last"]).max(input.calendar));
        let mut save = false;
        if input.lifecycle == Some(rgine_module_api::LifecycleV1::Suspend) {
            say(&mut s, "Progress saved for your return");
            save = true;
        }
        if input.lifecycle == Some(rgine_module_api::LifecycleV1::Resume) {
            say(
                &mut s,
                if elapsed > 60 {
                    "Welcome back! Your trees kept growing"
                } else {
                    "Welcome back"
                },
            );
            save = true;
        }
        if input.phase == PhaseV1::Step
            && input.lifecycle != Some(rgine_module_api::LifecycleV1::Suspend)
        {
            animate(&mut s);
        }
        let eye = [0., 17.2, 18.4];
        let slope = -0.735;
        if yes(&s["party"]) && (input.action("next") || input.action("start")) {
            s["party"] = json!(false);
            save = true;
        } else if !yes(&s["party"]) {
            if input.action("claim") {
                let mut count = 0;
                for index in 0..9 {
                    count += pick(&mut s, index);
                }
                if count > 0 {
                    s["sound"] = json!("orchard-pick");
                    say(&mut s, format!("Picked {count} fruits"));
                    save = true;
                } else {
                    say(&mut s, "Nothing is ripe yet");
                    s["sound"] = json!("oops");
                }
            }
            if input.action("upgrade") && clear_plot(&mut s) {
                save = true;
            }
            if input.action("bees") && i(&s["hives"]) < 3 {
                let cost = i(&s["rules"]["hives"][i(&s["hives"]) as usize]);
                if i(&s["credits"]) >= cost {
                    s["credits"] = json!(i(&s["credits"]) - cost);
                    s["hives"] = json!(i(&s["hives"]) + 1);
                    s["sound"] = json!("light-sound");
                    say(&mut s, "The bees help every tree grow faster");
                    save = true;
                } else {
                    say(&mut s, format!("You need {cost} coins"));
                    s["sound"] = json!("oops");
                }
            }
            if input.action("dig") {
                s["digging"] = json!(!yes(&s["digging"]));
                s["picker"] = json!(-1);
            }
            if input.action("gift") {
                s["gift"] = json!(!yes(&s["gift"]));
                s["picker"] = json!(-1);
            }
            if input.action("close") {
                s["picker"] = json!(-1);
                s["digging"] = json!(false);
            }
            for index in 0..3 {
                if input.action(&format!("sell_{}", index + 1)) && sell(&mut s, index) {
                    save = true;
                }
            }
            for kind in 0..4 {
                if i(&s["picker"]) >= 0
                    && input.action(&(kind + 1).to_string())
                    && plant(&mut s, kind)
                {
                    save = true;
                }
            }
            for p in &input.pointers {
                if p.phase != PointerPhaseV1::Down || yes(&s["gift"]) {
                    continue;
                }
                s["keys"] = json!(false);
                let found = under(&s, p, input.viewport, eye, slope);
                if found < 0 {
                    s["picker"] = json!(-1);
                } else if found < 9 {
                    s["picker"] = json!(-1);
                    if tend(&mut s, found as usize) {
                        save = true;
                    }
                } else if sell(&mut s, (found - 9) as usize) {
                    save = true;
                }
            }
            let x = f64::from(input.controls.movement[0]);
            let y = f64::from(input.controls.movement[1]);
            if x.abs() < 0.5 && y.abs() < 0.5 {
                s["wait"] = json!(0);
            } else if i(&s["wait"]) > 0 {
                s["wait"] = json!(i(&s["wait"]) - 1);
            } else {
                s["wait"] = json!(14);
                s["keys"] = json!(true);
                s["picker"] = json!(-1);
                let cursor = i(&s["cursor"]);
                let mut column = [1, 0, 2][(cursor % 3) as usize];
                let mut row = cursor / 3;
                if cursor > 8 {
                    column = cursor - 9;
                    row = 3;
                }
                if x.abs() >= y.abs() {
                    column = (column + if x > 0. { 1 } else { -1 }).clamp(0, 2);
                } else {
                    row = (row + if y > 0. { 1 } else { -1 }).clamp(0, 3);
                }
                s["cursor"] = json!(if row == 3 {
                    9 + column
                } else {
                    row * 3 + [1, 0, 2][column as usize]
                });
            }
            if (input.action("start") || input.action("jump")) && !yes(&s["gift"]) {
                s["keys"] = json!(true);
                let cursor = i(&s["cursor"]);
                if cursor > 8 {
                    if sell(&mut s, (cursor - 9) as usize) {
                        save = true;
                    }
                } else if tend(&mut s, cursor as usize) {
                    save = true;
                }
            }
        }
        for event in &input.services {
            let status = event.status.as_str();
            if event.capability == "review_prompts" {
                if status != "accepted" {
                    s["reviewPending"] = json!(false);
                }
                say(&mut s, format!("Fake review prompt: {status}"));
                continue;
            }
            if status == "accepted" {
                say(&mut s, "Fake provider accepted the request");
            } else {
                s["adPending"] = json!(false);
                if status == "confirmed" {
                    s["credits"] = json!(i(&s["credits"]) + i(&s["rules"]["fakeReward"]));
                    s["adClaims"] = json!(i(&s["adClaims"]) + 1);
                    say(&mut s, "Fake provider confirmed the reward");
                    save = true;
                } else {
                    say(&mut s, format!("Fake provider: {status}"));
                }
            }
        }
        let mut requests = Vec::new();
        if input.action("service_request") && !yes(&s["adPending"]) && !yes(&s["reviewPending"]) {
            s["adPending"] = json!(true);
            say(&mut s, "Waiting for the fake reward provider");
            requests.push(ServiceRequestV1 {
                capability: "rewarded_ads".into(),
                attempt: format!("reward-{}", input.tick),
            });
        }
        if input.action("review_request") && !yes(&s["reviewPending"]) && !yes(&s["adPending"]) {
            s["reviewPending"] = json!(true);
            say(&mut s, "Waiting for the fake review provider");
            requests.push(ServiceRequestV1 {
                capability: "review_prompts".into(),
                attempt: format!("review-{}", input.tick),
            });
        }
        let leave = input.action("Escape");
        if save || leave {
            s["saves"]["orchard"] = saved_record(&s);
        }
        if leave {
            let saved = json!({"saves":s["saves"]});
            let mut out = TickOutputV1::state(saved.clone());
            out.request(CommandV1::SceneState(saved))?;
            out.request(CommandV1::Transition("menu".into()))?;
            out.request(CommandV1::CheckpointData(
                json!({"version":1,"games":s["saves"]}),
            ))?;
            return Ok(out);
        }
        show(&mut s);
        let poses = poses(&s);
        let frames = frames(&s);
        let sound = s["sound"].as_str().map(str::to_owned);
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
        out.request(CommandV1::Camera([
            eye[0],
            eye[1],
            eye[2],
            0.,
            slope.to_degrees(),
        ]))?;
        if let Some(sound) = sound {
            out.request(CommandV1::Sound(sound))?;
        }
        for request in requests {
            out.request(CommandV1::Service(request))?;
        }
        if save {
            out.request(CommandV1::CheckpointData(
                json!({"version":1,"games":s["saves"]}),
            ))?;
        }
        Ok(out)
    }
}

export_module!("gallery-pocket-orchard", state_version = 1, PocketOrchard);
