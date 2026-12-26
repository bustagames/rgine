use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, TickInputV1, TickOutputV1, TileEditV1, Value, json, math,
};

use gallery_sample_common::{array, number, texts, win};

fn blocked(rows: &Value, x: i64, y: i64) -> bool {
    let c = x / 16;
    let r = y / 16;
    x < 0
        || y < 0
        || c >= array(rows).len() as i64
        || r > 60
        || (mask(&rows[c as usize]) >> r) & 1 == 1
}

fn mask(value: &Value) -> i64 {
    value
        .as_str()
        .and_then(|text| text.parse().ok())
        .unwrap_or_else(|| number(value))
}

fn store_masks(rows: &Value) -> Value {
    json!(
        array(rows)
            .iter()
            .map(|value| mask(value).to_string())
            .collect::<Vec<_>>()
    )
}

fn fits(rows: &Value, x: i64, y: i64, width: i64) -> bool {
    !blocked(rows, x - width, y - width)
        && !blocked(rows, x + width, y - width)
        && !blocked(rows, x - width, y + width)
        && !blocked(rows, x + width, y + width)
}

fn near(a: i64, b: i64, x: i64, y: i64, reach: i64) -> bool {
    (a - x).abs() < reach && (b - y).abs() < reach
}

fn puff(state: &mut Value, x: i64, y: i64) {
    let clock = number(&state["clock"]);
    let puffs = state["puffs"].as_array_mut().expect("puffs");
    puffs.push(json!([x, y, clock]));
    if puffs.len() > 8 {
        puffs.remove(0);
    }
}

fn roll(state: &mut Value, most: i64) -> i64 {
    let dice = (number(&state["dice"]) * 1103515245 + 12345) % 2147483648;
    state["dice"] = json!(dice);
    dice / 65536 % most
}

fn foe_kind(kind: &str) -> [i64; 4] {
    match kind {
        "slime" => [2, 130, 90, 11],
        "ember" => [3, 215, 120, 11],
        "bat" => [1, 260, 110, 10],
        "seeder" => [3, 0, 130, 11],
        "guard" => [5, 170, 110, 12],
        _ => [26, 260, 220, 20],
    }
}

fn hurt(state: &mut Value, x: i64, y: i64) -> bool {
    if number(&state["safe"]) > 0 || state["won"] == true {
        return false;
    }
    state["life"] = json!(number(&state["life"]) - 1);
    state["safe"] = json!(80);
    state["push"] = json!([
        if number(&state["x"]) / 256 < x {
            -700
        } else {
            700
        },
        if number(&state["y"]) / 256 < y {
            -700
        } else {
            700
        },
    ]);
    true
}

fn seed(state: &mut Value, x: i64, y: i64, dx: i64, dy: i64) {
    let seeds = state["seeds"].as_array_mut().expect("seeds");
    if seeds.len() < 24 {
        seeds.push(json!([x * 256, y * 256, dx, dy, 0]));
    }
}

fn need(state: &Value) -> &'static str {
    if state["key1"] != true {
        return "Find the green key in the forest, west of the village";
    }
    if state["key2"] != true {
        return "Find the blue key on the lake, east of the village";
    }
    if state["key3"] != true {
        return "Find the red key in the ruin, north of the village";
    }
    if state["king"] == true {
        return "Defeat the Slime King";
    }
    "Enter the tower"
}

fn say(state: &mut Value, text: &str) {
    state["notice"] = json!(text);
    state["noticeEnd"] = json!(number(&state["clock"]) + 130);
}

fn clock_text(ticks: i64) -> String {
    format!("{}:{:02}", ticks / 3600, ticks / 60 % 60)
}

pub(super) fn update(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        let level = state["level"].clone();
        let x = number(&level["start"][0]) * 256;
        let y = number(&level["start"][1]) * 256;
        state["x"] = json!(x);
        state["y"] = json!(y);
        state["cx"] = json!(x);
        state["cy"] = json!(y);
        state["home"] = level["start"].clone();
        state["solid"] = store_masks(&level["solid"]);
        state["level"]
            .as_object_mut()
            .expect("level")
            .remove("solid");
        state["level"]["high"] = store_masks(&level["high"]);
        state["level"]["bushes"] = store_masks(&level["bushes"]);
        state["level"]
            .as_object_mut()
            .expect("level")
            .remove("foes");
        for (key, value) in [
            ("life", json!(3)),
            ("most", json!(3)),
            ("safe", json!(0)),
            ("push", json!([0, 0])),
            ("face", json!(0)),
            ("swing", json!(0)),
            ("stride", json!(0)),
            ("hit", json!([])),
            ("gems", level["gems"].clone()),
            ("got", json!(0)),
            ("power", json!(1)),
            ("chests", json!([false, false, false, false])),
            ("found", json!(0)),
            ("gates", json!([true, true, true])),
            ("falls", json!(0)),
            ("king", json!(true)),
            ("awake", json!(false)),
            ("flash", json!(0)),
            ("seeds", json!([])),
            ("puffs", json!([])),
            ("drops", json!([])),
            ("shrine", json!(-1)),
            ("dice", json!(77)),
        ] {
            state[key] = value;
        }
        state["foes"] = json!(
            array(&level["foes"])
                .iter()
                .map(|f| {
                    let kind = f["kind"].as_str().unwrap_or("");
                    let x = number(&f["x"]);
                    let y = number(&f["y"]);
                    json!({"kind":kind,"x":x*256,"y":y*256,"home":[x,y],
                "hp":foe_kind(kind)[0],"wait":40,"stun":0,"dx":0,"dy":0})
                })
                .collect::<Vec<_>>()
        );
    }
    if input.phase != PhaseV1::Step {
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        state["title"] = data["title"].clone();
        state["help"] = data["help"].clone();
    }
    let mut level = state["level"].clone();
    let mut sound = None;
    let mut checkpoint = None;
    let mut tiles = Vec::new();
    if input.phase == PhaseV1::Step {
        state["clock"] = json!(number(&state["clock"]) + 1);
    }
    if input.phase == PhaseV1::Step && state["won"] != true {
        state["time"] = json!(number(&state["time"]) + 1);
        for key in ["safe", "swing", "flash"] {
            state[key] = json!((number(&state[key]) - 1).max(0));
        }
        let mut mx = f64::from(input.controls.movement[0]);
        let mut my = -f64::from(input.controls.movement[1]);
        let length = (mx * mx + my * my).sqrt();
        if length > 1. {
            mx /= length;
            my /= length;
        }
        if length > 0.25 {
            state["face"] = json!(if mx.abs() > my.abs() * 1.1 {
                if mx > 0. { 2 } else { 3 }
            } else if my > 0. {
                0
            } else {
                1
            });
            state["stride"] = json!(number(&state["stride"]) + 1);
        }
        let pace = if number(&state["swing"]) > 6 {
            150.
        } else {
            370.
        };
        let vx = (mx * pace) as i64 + number(&state["push"][0]);
        let vy = (my * pace) as i64 + number(&state["push"][1]);
        state["push"] = json!([
            number(&state["push"][0]) * 4 / 5,
            number(&state["push"][1]) * 4 / 5
        ]);
        if fits(
            &state["solid"],
            (number(&state["x"]) + vx) / 256,
            number(&state["y"]) / 256 + 3,
            4,
        ) {
            state["x"] = json!(number(&state["x"]) + vx);
        }
        if fits(
            &state["solid"],
            number(&state["x"]) / 256,
            (number(&state["y"]) + vy) / 256 + 3,
            4,
        ) {
            state["y"] = json!(number(&state["y"]) + vy);
        }
        if vx != 0
            && vy == 0
            && !fits(
                &state["solid"],
                (number(&state["x"]) + vx * 2) / 256,
                number(&state["y"]) / 256 + 3,
                4,
            )
        {
            if fits(
                &state["solid"],
                (number(&state["x"]) + vx * 3) / 256,
                number(&state["y"]) / 256 - 4,
                4,
            ) {
                state["y"] = json!(number(&state["y"]) - 200);
            } else if fits(
                &state["solid"],
                (number(&state["x"]) + vx * 3) / 256,
                number(&state["y"]) / 256 + 10,
                4,
            ) {
                state["y"] = json!(number(&state["y"]) + 200);
            }
        } else if vy != 0
            && vx == 0
            && !fits(
                &state["solid"],
                number(&state["x"]) / 256,
                (number(&state["y"]) + vy * 2) / 256 + 3,
                4,
            )
        {
            if fits(
                &state["solid"],
                number(&state["x"]) / 256 - 7,
                (number(&state["y"]) + vy * 3) / 256 + 3,
                4,
            ) {
                state["x"] = json!(number(&state["x"]) - 200);
            } else if fits(
                &state["solid"],
                number(&state["x"]) / 256 + 7,
                (number(&state["y"]) + vy * 3) / 256 + 3,
                4,
            ) {
                state["x"] = json!(number(&state["x"]) + 200);
            }
        }
        let x = number(&state["x"]) / 256;
        let y = number(&state["y"]) / 256;
        if state["pressed"] == true && number(&state["swing"]) == 0 {
            state["swing"] = json!(16);
            state["hit"] = json!([]);
            sound = Some("swing");
        }
        let face = number(&state["face"]) as usize;
        let ax = x + [0, 0, 13, -13][face];
        let ay = y + [13, -13, 0, 0][face];
        if number(&state["swing"]) > 8 {
            let mut cells = Vec::new();
            for dx in [-8, 0, 8] {
                for dy in [-8, 0, 8] {
                    let cell = [(ax + dx) / 16, (ay + dy) / 16];
                    if !cells.contains(&cell) {
                        cells.push(cell);
                    }
                }
            }
            for [c, r] in cells {
                if (mask(&level["bushes"][c as usize]) >> r) & 1 == 1 {
                    level["bushes"][c as usize] =
                        json!((mask(&level["bushes"][c as usize]) ^ (1 << r)).to_string());
                    state["solid"][c as usize] =
                        json!((mask(&state["solid"][c as usize]) ^ (1 << r)).to_string());
                    tiles.push(TileEditV1 {
                        layer: "ground".into(),
                        cell: [
                            (c + number(&level["margin"][0])) as i32,
                            (r + number(&level["margin"][1])) as i32,
                        ],
                        tile: 14,
                    });
                    puff(&mut state, c * 16 + 8, r * 16 + 8);
                    sound = Some("wood");
                    let luck = roll(&mut state, 5);
                    if luck < 2 {
                        let clock = number(&state["clock"]);
                        state["drops"].as_array_mut().expect("drops").push(json!([
                            c * 16 + 8,
                            r * 16 + 8,
                            luck,
                            clock
                        ]));
                    }
                }
            }
        }
        let mut mini = Vec::new();
        let mut foes = array(&state["foes"]).to_vec();
        for (i, foe) in foes.iter_mut().enumerate() {
            let mut fx = number(&foe["x"]) / 256;
            let mut fy = number(&foe["y"]) / 256;
            if !near(fx, fy, x, y, 300) {
                continue;
            }
            let kind_name = foe["kind"].as_str().unwrap_or("").to_owned();
            let kind = foe_kind(&kind_name);
            let dx = x - fx;
            let dy = y - fy;
            let distance = (((dx * dx + dy * dy) as f64).sqrt() as i64).max(1);
            let boss = kind_name == "king";
            foe["stun"] = json!((number(&foe["stun"]) - 1).max(0));
            foe["wait"] = json!(number(&foe["wait"]) - 1);
            let sees = distance < kind[2];
            if number(&foe["stun"]) > 0 {
            } else if boss {
                if state["awake"] != true && distance < 130 {
                    state["awake"] = json!(true);
                    say(&mut state, "The Slime King!");
                    foe["wait"] = json!(60);
                    sound = Some("boom");
                }
                if state["awake"] == true {
                    if number(&foe["wait"]) == 0 {
                        foe["wait"] = json!(-1);
                        foe["dx"] = json!(dx * 256 / 34);
                        foe["dy"] = json!(dy * 256 / 34);
                    }
                    if number(&foe["wait"]) < -34 {
                        foe["wait"] = json!(if number(&foe["hp"]) < 10 { 34 } else { 60 });
                        foe["dx"] = json!(0);
                        foe["dy"] = json!(0);
                        sound = Some("boom");
                        let rays = if number(&foe["hp"]) < 18 { 10 } else { 6 };
                        for k in 0..rays {
                            let angle = (k as f64 + (number(&state["clock"]) % 7) as f64 / 7.)
                                * 6.2832
                                / rays as f64;
                            seed(
                                &mut state,
                                fx,
                                fy,
                                (math::cos(angle) * 330.) as i64,
                                (math::sin(angle) * 330.) as i64,
                            );
                        }
                    }
                }
            } else if kind_name == "seeder" {
                if sees && number(&foe["wait"]) <= 0 {
                    foe["wait"] = json!(95);
                    seed(&mut state, fx, fy, dx * 380 / distance, dy * 380 / distance);
                    sound = Some("shot");
                }
            } else if kind_name == "bat" {
                if sees {
                    foe["dx"] = json!(
                        dx * kind[1] / distance
                            + (math::sin(number(&state["clock"]) as f64 * 0.09 + i as f64) * 230.)
                                as i64
                    );
                    foe["dy"] = json!(
                        dy * kind[1] / distance
                            + (math::cos(number(&state["clock"]) as f64 * 0.08 + i as f64) * 230.)
                                as i64
                    );
                } else {
                    foe["dx"] = json!((number(&foe["home"][0]) - fx) * 4);
                    foe["dy"] = json!((number(&foe["home"][1]) - fy) * 4);
                }
            } else if sees
                && near(
                    number(&foe["home"][0]),
                    number(&foe["home"][1]),
                    fx,
                    fy,
                    130,
                )
            {
                let phase = (number(&state["clock"]) + i as i64 * 13)
                    % if kind_name == "guard" { 90 } else { 50 };
                if phase == 0 {
                    foe["dx"] =
                        json!(dx * kind[1] / distance * if kind_name == "guard" { 2 } else { 1 });
                    foe["dy"] =
                        json!(dy * kind[1] / distance * if kind_name == "guard" { 2 } else { 1 });
                }
                if phase > if kind_name == "guard" { 45 } else { 34 } {
                    foe["dx"] = json!(0);
                    foe["dy"] = json!(0);
                }
            } else {
                let back = near(number(&foe["home"][0]), number(&foe["home"][1]), fx, fy, 24);
                if number(&foe["wait"]) <= 0 {
                    foe["wait"] = json!(60 + roll(&mut state, 70));
                    let way = roll(&mut state, 6) as usize;
                    foe["dx"] = json!(if back {
                        [90, -90, 0, 0, 0, 0][way]
                    } else {
                        (number(&foe["home"][0]) - fx) * 3
                    });
                    foe["dy"] = json!(if back {
                        [0, 0, 90, -90, 0, 0][way]
                    } else {
                        (number(&foe["home"][1]) - fy) * 3
                    });
                }
            }
            let half = if boss { 14 } else { 5 };
            if kind_name == "bat" {
                foe["x"] = json!(number(&foe["x"]) + number(&foe["dx"]));
                foe["y"] = json!(number(&foe["y"]) + number(&foe["dy"]));
            } else {
                if fits(
                    &state["solid"],
                    (number(&foe["x"]) + number(&foe["dx"])) / 256,
                    fy + 2,
                    half,
                ) {
                    foe["x"] = json!(number(&foe["x"]) + number(&foe["dx"]));
                }
                if fits(
                    &state["solid"],
                    number(&foe["x"]) / 256,
                    (number(&foe["y"]) + number(&foe["dy"])) / 256 + 2,
                    half,
                ) {
                    foe["y"] = json!(number(&foe["y"]) + number(&foe["dy"]));
                }
            }
            fx = number(&foe["x"]) / 256;
            fy = number(&foe["y"]) / 256;
            let airborne = boss && number(&foe["wait"]) < -4 && number(&foe["wait"]) > -30;
            if number(&state["swing"]) > 5
                && !array(&state["hit"]).contains(&json!(i))
                && !airborne
                && near(ax, ay, fx, fy, kind[3] + 11)
            {
                state["hit"].as_array_mut().expect("hit").push(json!(i));
                foe["hp"] = json!(number(&foe["hp"]) - number(&state["power"]));
                sound = Some("splat");
                puff(&mut state, fx, fy);
                if !boss {
                    foe["stun"] = json!(14);
                    foe["dx"] = json!(-dx * 500 / distance);
                    foe["dy"] = json!(-dy * 500 / distance);
                } else {
                    state["flash"] = json!(8);
                    let hp = number(&foe["hp"]);
                    if hp == 17 || hp == 8 || hp == 16 && number(&state["power"]) > 1 {
                        mini.push([fx, fy]);
                    }
                }
                if number(&foe["stun"]) > 0 && kind_name != "seeder" {
                    let px = (number(&foe["x"]) + number(&foe["dx"]) * 8) / 256;
                    let py = (number(&foe["y"]) + number(&foe["dy"]) * 8) / 256;
                    if fits(&state["solid"], px, py + 2, half) {
                        foe["x"] = json!(number(&foe["x"]) + number(&foe["dx"]) * 8);
                        foe["y"] = json!(number(&foe["y"]) + number(&foe["dy"]) * 8);
                    }
                    foe["dx"] = json!(0);
                    foe["dy"] = json!(0);
                }
                if number(&foe["hp"]) <= 0 {
                    puff(&mut state, fx, fy - 4);
                    if boss {
                        state["king"] = json!(false);
                        state["seeds"] = json!([]);
                        say(&mut state, "The tower is open");
                        sound = Some("boom");
                    } else {
                        let luck = roll(&mut state, 5);
                        if luck < 4 {
                            let clock = number(&state["clock"]);
                            state["drops"].as_array_mut().expect("drops").push(json!([
                                fx,
                                fy,
                                if luck == 0 { 0 } else { 1 },
                                clock
                            ]));
                        }
                    }
                }
            } else if number(&foe["hp"]) > 0
                && !airborne
                && near(x, y, fx, fy, kind[3])
                && hurt(&mut state, fx, fy)
            {
                sound = Some("oops");
            }
        }
        foes.retain(|foe| number(&foe["hp"]) > 0);
        for [fx, fy] in mini {
            for k in [-30, 30] {
                foes.push(
                    json!({"kind":"ember","x":(fx+k)*256,"y":fy*256,"home":[fx+k,fy],
                "hp":2,"wait":20,"stun":20,"dx":0,"dy":0}),
                );
            }
        }
        state["foes"] = json!(foes);
        let mut seeds = Vec::new();
        for seed_value in array(&state["seeds"]).to_vec() {
            let mut d = seed_value;
            d[0] = json!(number(&d[0]) + number(&d[2]));
            d[1] = json!(number(&d[1]) + number(&d[3]));
            d[4] = json!(number(&d[4]) + 1);
            let dx = number(&d[0]) / 256;
            let dy = number(&d[1]) / 256;
            if number(&state["swing"]) > 6 && near(ax, ay, dx, dy, 13) {
                puff(&mut state, dx, dy);
                continue;
            }
            if near(x, y, dx, dy, 7) {
                if hurt(&mut state, dx, dy) {
                    sound = Some("oops");
                }
                continue;
            }
            if number(&d[4]) < 150 && !blocked(&level["high"], dx, dy) {
                seeds.push(d);
            }
        }
        state["seeds"] = json!(seeds);
        let mut drops = Vec::new();
        for d in array(&state["drops"]).to_vec() {
            if near(x, y, number(&d[0]), number(&d[1]), 12)
                && number(&state["clock"]) - number(&d[3]) > 12
            {
                if number(&d[2]) == 0 {
                    state["life"] = json!(number(&state["most"]).min(number(&state["life"]) + 1));
                    sound = Some("light-sound");
                } else {
                    state["got"] = json!(number(&state["got"]) + 1);
                    sound = Some("coin-sound");
                }
            } else if number(&state["clock"]) - number(&d[3]) < 700 {
                drops.push(d);
            }
        }
        state["drops"] = json!(drops);
        let mut gems = array(&state["gems"]).to_vec();
        if let Some(i) = gems
            .iter()
            .position(|g| near(x, y, number(&g[0]), number(&g[1]), 12))
        {
            gems.remove(i);
            state["got"] = json!(number(&state["got"]) + 1);
            sound = Some("coin-sound");
        }
        state["gems"] = json!(gems);
        let power = 1 + number(&state["got"]) / 15;
        if power > number(&state["power"]) && power < 4 {
            state["power"] = json!(power);
            say(&mut state, "Your strike grows stronger");
            sound = Some("light-sound");
        }
        for i in 0..3 {
            let key = format!("key{}", i + 1);
            let target = &level["keys"][i];
            if state[&key] != true && near(x, y, number(&target[0]), number(&target[1]), 13) {
                state[&key] = json!(true);
                say(&mut state, ["Green key", "Blue key", "Red key"][i]);
                sound = Some("key-ring");
            }
            if state["gates"][i] == true && state[&key] == true {
                let opens = array(&level["gates"][i])
                    .iter()
                    .any(|g| near(x, y, number(&g[0]) * 16 + 8, number(&g[1]) * 16 + 8, 22));
                if opens {
                    state["gates"][i] = json!(false);
                    for gate in array(&level["gates"][i]).to_vec() {
                        let c = number(&gate[0]) as usize;
                        let r = number(&gate[1]);
                        state["solid"][c] =
                            json!((mask(&state["solid"][c]) ^ (1 << r)).to_string());
                        level["high"][c] = json!((mask(&level["high"][c]) ^ (1 << r)).to_string());
                        tiles.push(TileEditV1 {
                            layer: "ground".into(),
                            cell: [
                                (c as i64 + number(&level["margin"][0])) as i32,
                                (r + number(&level["margin"][1])) as i32,
                            ],
                            tile: 15,
                        });
                    }
                    sound = Some("door");
                    say(&mut state, "The gate opens");
                }
            }
        }
        for (i, chest) in array(&level["chests"]).iter().enumerate() {
            if state["chests"][i] != true && near(x, y, number(&chest[0]), number(&chest[1]), 15) {
                state["chests"][i] = json!(true);
                state["found"] = json!(number(&state["found"]) + 1);
                state["most"] = json!(number(&state["most"]) + 1);
                state["life"] = state["most"].clone();
                say(&mut state, "One more heart!");
                sound = Some("light-sound");
            }
        }
        for (i, shrine) in array(&level["shrines"]).iter().enumerate() {
            let sx = number(&shrine[0]);
            let sy = number(&shrine[1]);
            if near(x, y, sx, sy, 18)
                && (number(&state["shrine"]) != i as i64
                    || number(&state["life"]) < number(&state["most"]))
            {
                state["shrine"] = json!(i);
                state["home"] = json!([sx, sy + 14]);
                state["life"] = state["most"].clone();
                say(&mut state, "The shrine heals you");
                sound = Some("light-sound");
            }
        }
        if number(&state["life"]) <= 0 {
            state["life"] = state["most"].clone();
            state["falls"] = json!(number(&state["falls"]) + 1);
            state["x"] = json!(number(&state["home"][0]) * 256);
            state["y"] = json!(number(&state["home"][1]) * 256);
            state["push"] = json!([0, 0]);
            state["safe"] = json!(120);
            state["seeds"] = json!([]);
            state["cx"] = state["x"].clone();
            state["cy"] = state["y"].clone();
            say(&mut state, "You wake up at the last shrine");
            let foes = state["foes"].as_array_mut().expect("foes");
            for foe in foes {
                if foe["kind"] == "king" {
                    foe["hp"] = json!(26.min(number(&foe["hp"]) + 6));
                    foe["x"] = json!(number(&foe["home"][0]) * 256);
                    foe["y"] = json!(number(&foe["home"][1]) * 256);
                    foe["wait"] = json!(60);
                    foe["dx"] = json!(0);
                    foe["dy"] = json!(0);
                }
            }
            state["awake"] = json!(false);
        }
        if state["king"] != true
            && near(
                x,
                y,
                number(&level["goal"][0]),
                number(&level["goal"][1]),
                14,
            )
        {
            let score = number(&state["time"]);
            checkpoint = Some(win(&mut state, score));
            sound = Some("clear");
            state["summary"] = json!(format!(
                "Time {}, best {} · Gems {} · Extra hearts {} / {}",
                clock_text(score),
                clock_text(number(&state["best"])),
                number(&state["got"]),
                number(&state["found"]),
                array(&level["chests"]).len()
            ));
        }
    }
    state["level"] = level.clone();
    state["goal"] = json!(need(&state));
    state["counter"] = json!(format!(
        "Gems {} · Strike {}",
        number(&state["got"]),
        number(&state["power"])
    ));
    let vw = i64::from(input.viewport[0]);
    let vh = i64::from(input.viewport[1]);
    state["cx"] = json!(number(&state["cx"]) + (number(&state["x"]) - number(&state["cx"])) / 9);
    state["cy"] = json!(number(&state["cy"]) + (number(&state["y"]) - number(&state["cy"])) / 9);
    let cx = (-160)
        .max((number(&level["wide"]) * 16 + 160 - vw).min(number(&state["cx"]) / 256 - vw / 2));
    let cy = number(&state["cy"]) / 256 - vh / 2 + if vh > 330 { 24 } else { 0 };
    let draw = render(&state, &level, cx, cy, vw, vh);
    texts(&mut state);
    let mut output = TickOutputV1::state(state.clone());
    output.request(CommandV1::SceneState(state))?;
    output.request(CommandV1::Sprites(draw))?;
    if !tiles.is_empty() {
        output.request(CommandV1::Tiles(tiles))?;
    }
    output.request(CommandV1::TilemapOffset([
        (-cx - number(&level["margin"][0]) * 16) as i32,
        (-cy - number(&level["margin"][1]) * 16) as i32,
    ]))?;
    if let Some(sound) = sound {
        output.request(CommandV1::Sound(sound.into()))?;
    }
    if let Some(checkpoint) = checkpoint {
        output.request(CommandV1::CheckpointData(checkpoint))?;
    }
    Ok(output)
}

fn render(state: &Value, level: &Value, cx: i64, cy: i64, vw: i64, vh: i64) -> Vec<[i32; 6]> {
    let mut draw = Vec::new();
    macro_rules! put {
        ($cell:expr,$x:expr,$y:expr) => {{
            let x: i64 = $x;
            let y: i64 = $y;
            if x > cx - 16 && x < cx + vw + 16 && y > cy - 16 && y < cy + vh + 16 {
                draw.push([
                    ($cell * 16) as i32,
                    96,
                    16,
                    16,
                    (x - 8 - cx) as i32,
                    (y - 8 - cy) as i32,
                ]);
            }
        }};
    }
    for (i, house) in array(&level["houses"]).iter().enumerate() {
        draw.push([
            (192 + i * 48) as i32,
            112,
            48,
            48,
            (number(&house[0]) - cx) as i32,
            (number(&house[1]) - 16 - cy) as i32,
        ]);
    }
    draw.push([
        288,
        112,
        48,
        64,
        (number(&level["goal"][0]) - 24 - cx) as i32,
        (number(&level["goal"][1]) - 60 - cy) as i32,
    ]);
    let clock = number(&state["clock"]);
    for (i, shrine) in array(&level["shrines"]).iter().enumerate() {
        put!(
            if number(&state["shrine"]) == i as i64 {
                28
            } else {
                27
            },
            number(&shrine[0]),
            number(&shrine[1])
        );
    }
    for (i, chest) in array(&level["chests"]).iter().enumerate() {
        put!(
            if state["chests"][i] == true { 26 } else { 25 },
            number(&chest[0]),
            number(&chest[1])
        );
    }
    for gem in array(&state["gems"]) {
        put!(21 + clock / 20 % 2, number(&gem[0]), number(&gem[1]));
    }
    for drop in array(&state["drops"]) {
        if clock - number(&drop[3]) < 580 || clock / 4 % 2 == 0 {
            put!(
                if number(&drop[2]) == 0 { 23 } else { 21 },
                number(&drop[0]),
                number(&drop[1])
            );
        }
    }
    for i in 0..3 {
        if state[format!("key{}", i + 1)] != true {
            let key = &level["keys"][i];
            put!(
                18 + i as i64,
                number(&key[0]),
                number(&key[1]) - [0, 1, 2, 1][(clock / 10 % 4) as usize]
            );
        }
    }
    let mut front = Vec::new();
    for foe in array(&state["foes"]) {
        let x = number(&foe["x"]) / 256;
        let y = number(&foe["y"]) / 256;
        let kind = foe["kind"].as_str().unwrap_or("");
        if kind == "king" {
            let wait = number(&foe["wait"]);
            let jump = if wait < 0 { -wait * (34 + wait) / 8 } else { 0 };
            if number(&state["flash"]) / 2 % 2 == 0 {
                front.push([
                    (96 + if jump == 0 && clock / 16 % 2 == 0 {
                        48
                    } else {
                        0
                    }) as i32,
                    112,
                    48,
                    40,
                    (x - 24 - cx) as i32,
                    (y - 26 - jump - cy) as i32,
                ]);
            }
            continue;
        }
        let cell = match kind {
            "slime" => 8,
            "ember" => 10,
            "bat" => 12,
            "seeder" => 14,
            _ => 16,
        };
        let step = match kind {
            "bat" => clock / 6 % 2,
            "seeder" => {
                if number(&foe["wait"]) > 70 {
                    1
                } else {
                    0
                }
            }
            _ => {
                if number(&foe["dx"]) != 0 || number(&foe["dy"]) != 0 {
                    clock / 8 % 2
                } else {
                    0
                }
            }
        };
        if number(&foe["stun"]) / 3 % 2 == 0 {
            put!(
                cell + step,
                x,
                y - if step == 1 && cell < 12 { 2 } else { 0 }
            );
        }
    }
    let x = number(&state["x"]) / 256;
    let y = number(&state["y"]) / 256;
    let face = number(&state["face"]) as usize;
    let moving = number(&state["stride"]) / 7 % 2;
    if number(&state["safe"]) / 4 % 2 == 0 {
        put!(
            face as i64 * 2 + moving,
            x,
            y - if state["won"] == true && clock / 10 % 2 == 0 {
                4
            } else {
                0
            }
        );
    }
    if number(&state["swing"]) > 5 {
        draw.push([
            (face as i32) * 24,
            112,
            24,
            24,
            (x - 12 + [0, 0, 7, -7][face] - cx) as i32,
            (y - 12 + [7, -7, 0, 0][face] - cy) as i32,
        ]);
    }
    draw.extend(front);
    for seed in array(&state["seeds"]) {
        put!(24, number(&seed[0]) / 256, number(&seed[1]) / 256);
    }
    for puff in array(&state["puffs"]) {
        let age = clock - number(&puff[2]);
        if age < 15 {
            put!(29 + age / 5, number(&puff[0]), number(&puff[1]));
        }
    }
    draw
}
