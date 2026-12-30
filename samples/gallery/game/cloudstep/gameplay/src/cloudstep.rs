use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, TickInputV1, TickOutputV1, Value, json, math,
};

use gallery_sample_common::{array, cell, number, texts, win};

/// The controls work in 256ths of a pixel per tick. The cat reaches her full speed
/// at once and stops at once, on the ground and in the air.
const RUN: i64 = 546;
const JUMP: i64 = -1570;
const SPRING: i64 = -2100;
const GRAVITY: i64 = 56;
const FALL: i64 = 3400;
/// Half of her width, her height, and the step that she climbs without a jump.
const HALF: i64 = 6;
const TALL: i64 = 21;
const STEP: i64 = 8;

fn sprite(draw: &mut Vec<[i32; 6]>, a: i64, b: i64, c: i64, d: i64, x: i64, y: i64) {
    draw.push([a as i32, b as i32, c as i32, d as i32, x as i32, y as i32]);
}

fn mask(level: &Value, key: &str, col: i64, row: i64) -> bool {
    col >= 0
        && col < number(&level["wide"])
        && row >= 0
        && row < number(&level["tall"])
        && (number(&level[key][col as usize]) >> row) & 1 == 1
}

fn solid(level: &Value, col: i64, row: i64) -> bool {
    col < 0 || col >= number(&level["wide"]) || mask(level, "solid", col, row)
}

/// One pixel of the ground. A tile of a slope is solid between two rows in each column.
fn filled(level: &Value, x: i64, y: i64) -> bool {
    let (col, row) = (x.div_euclid(16), y.div_euclid(16));
    solid(level, col, row)
        || array(&level["slopes"][col as usize]).iter().any(|slope| {
            let form = &level["forms"][number(&slope[1]) as usize];
            let (dx, dy) = (x.rem_euclid(16) as usize, y.rem_euclid(16));
            number(&slope[0]) == row && dy >= number(&form[0][dx]) && dy < number(&form[1][dx])
        })
}

/// The surface at `x`, from `up` pixels above `y` to `down` pixels below it.
fn surface(level: &Value, x: i64, y: i64, up: i64, down: i64) -> Option<i64> {
    if filled(level, x, y - up) {
        return None;
    }
    (y - up + 1..=y + down).find(|&at| filled(level, x, at))
}

/// The same way for every flying enemy: wait, rise, wait, fall. Each part lasts a second.
fn hover(clock: i64) -> i64 {
    let t = clock.rem_euclid(240);
    let ease = |t: i64| 48 * (3600 - (60 - t) * (60 - t)) / 3600;
    match t / 60 {
        0 => 0,
        1 => ease(t - 60),
        2 => 48,
        _ => 48 - ease(t - 180),
    }
}

fn near(a: i64, b: i64, x: i64, y: i64, w: i64, h: i64) -> bool {
    (a - x).abs() < w && (b - y).abs() < h
}

fn slide(way: &Value, clock: i64) -> [i64; 2] {
    let far = (number(&way[2]) - number(&way[0]))
        .abs()
        .max((number(&way[3]) - number(&way[1])).abs());
    let step = far - (clock % (2 * far) - far).abs();
    [
        number(&way[0]) + (number(&way[2]) - number(&way[0])) * step / far,
        number(&way[1]) + (number(&way[3]) - number(&way[1])) * step / far,
    ]
}

fn spark(state: &mut Value, x: i64, y: i64) {
    let clock = number(&state["clock"]);
    let sparks = state["sparks"].as_array_mut().expect("sparks");
    sparks.push(json!([x, y, clock]));
    if sparks.len() > 8 {
        sparks.remove(0);
    }
}

fn hurt(state: &mut Value) -> bool {
    if number(&state["safe"]) > 0 || state["won"] == true {
        return false;
    }
    state["life"] = json!(number(&state["life"]) - 1);
    state["safe"] = json!(90);
    state["vy"] = json!(JUMP);
    state["ground"] = json!(false);
    if number(&state["life"]) <= 0 {
        state["lost"] = json!(true);
        state["reason"] = json!("Out of hearts");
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

pub(super) fn update(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        let level = state["level"].clone();
        let start = cell(&level["start"]);
        for (key, value) in [
            ("x", json!(start[0] * 256)),
            ("y", json!(start[1] * 256)),
            ("vx", json!(0)),
            ("vy", json!(0)),
            ("home", level["start"].clone()),
            ("life", json!(3)),
            ("safe", json!(0)),
            ("ground", json!(true)),
            ("ready", json!(true)),
            ("left", json!(false)),
            ("air", json!(0)),
            ("stride", json!(0)),
            ("ride", json!(-1)),
            ("look", json!(0)),
            ("coins", level["coins"].clone()),
            ("stars", level["stars"].clone()),
            ("hearts", level["hearts"].clone()),
            ("flag", json!(-1)),
            ("got", json!(0)),
            ("slimes", level["slimes"].clone()),
            ("bats", level["bats"].clone()),
            ("frogs", level["frogs"].clone()),
            ("eagles", level["eagles"].clone()),
            ("falls", json!({})),
            ("sparks", json!([])),
            ("bounce", json!(-99)),
            ("sprung", json!(-1)),
            ("cy", json!(start[1] * 256)),
            ("cx", json!(start[0] * 256)),
        ] {
            state[key] = value;
        }
    }
    let level = state["level"].clone();
    let mut sound = None;
    let mut checkpoint = None;
    let clock = number(&state["clock"]);
    let movers = array(&level["movers"]).len();
    let mut plates = Vec::new();
    for way in array(&level["movers"]) {
        let at = slide(way, clock + 1);
        plates.push([at[0], at[1], 18]);
    }
    for (index, crumble) in array(&level["crumbles"]).iter().enumerate() {
        let id = index.to_string();
        let mut since = state["falls"][&id].as_i64();
        if since.is_some_and(|at| clock - at > 240) {
            state["falls"].as_object_mut().expect("falls").remove(&id);
            since = None;
        }
        plates.push([
            number(&crumble[0]),
            if since.is_some_and(|at| clock - at > 26) {
                9999
            } else {
                number(&crumble[1])
            },
            10,
        ]);
    }
    if input.phase == PhaseV1::Step && state["won"] != true && state["lost"] != true {
        state["clock"] = json!(clock + 1);
        state["time"] = json!(number(&state["time"]) + 1);
        state["safe"] = json!((number(&state["safe"]) - 1).max(0));
        let mx = input.controls.movement[0];
        let vx = if mx > 0.3 {
            RUN
        } else if mx < -0.3 {
            -RUN
        } else {
            0
        };
        if vx != 0 {
            state["left"] = json!(vx < 0);
        }
        state["vx"] = json!(vx);
        state["air"] = json!(if state["ground"] == true {
            0
        } else {
            number(&state["air"]) + 1
        });
        // A jump stays ready after a step off an edge, until it is used. Up jumps too.
        let up = state["holding"] == true || input.controls.movement[1] > 0.6;
        if up && state["ready"] == true {
            state["vy"] = json!(JUMP);
            state["ground"] = json!(false);
            state["ready"] = json!(false);
            state["ride"] = json!(-1);
            sound = Some("hop");
        }
        let ride = number(&state["ride"]);
        if ride >= 0 && (ride as usize) < movers {
            let old = slide(&level["movers"][ride as usize], clock);
            state["x"] = json!(number(&state["x"]) + (plates[ride as usize][0] - old[0]) * 256);
            state["y"] = json!(plates[ride as usize][1] * 256);
        }
        // Sideways, one pixel at a time. The feet climb slopes, so they do not stop her.
        let (mut x, mut y) = (number(&state["x"]), number(&state["y"]));
        let goal = x + vx;
        let on_ground = state["ground"] == true;
        while x != goal {
            let next = if vx > 0 {
                (x + 256).min(goal)
            } else {
                (x - 256).max(goal)
            };
            let side = next.div_euclid(256) + HALF * vx.signum();
            let feet = y.div_euclid(256);
            if [STEP, 14, TALL - 1]
                .iter()
                .any(|high| filled(&level, side, feet - high))
            {
                state["vx"] = json!(0);
                break;
            }
            x = next;
            if on_ground && let Some(top) = surface(&level, x.div_euclid(256), feet, STEP, 4) {
                y = top * 256;
            }
        }
        state["x"] = json!(x);
        let px = x.div_euclid(256);
        let mut vy = (number(&state["vy"]) + GRAVITY).min(FALL);
        let was = y.div_euclid(256);
        state["ground"] = json!(false);
        state["ride"] = json!(-1);
        let mut left = vy;
        while left != 0 {
            let part = left.clamp(-1024, 1024);
            left -= part;
            let from = y.div_euclid(256);
            y += part;
            let feet = y.div_euclid(256);
            if part < 0 {
                let head = feet - TALL;
                let low = [px, px - 4, px + 4]
                    .into_iter()
                    .filter_map(|x| (head..head + STEP).rev().find(|&at| filled(&level, x, at)));
                if let Some(low) = low.max() {
                    // Never push her into the ground below a low ceiling.
                    y = (low + 1 + TALL).min(was) * 256;
                    vy = 0;
                    break;
                }
                continue;
            }
            // The middle of her feet follows a slope. Their sides hold her at an edge.
            let hold = if on_ground { 4 } else { 0 };
            let edge = |x: i64| {
                surface(&level, x, feet, STEP, 0)
                    .filter(|at| at % 16 == 0 && solid(&level, x.div_euclid(16), at / 16))
            };
            let thin = |x: i64| {
                let top = feet.div_euclid(16) * 16;
                (from <= top && mask(&level, "thin", x.div_euclid(16), top / 16)).then_some(top)
            };
            let top = surface(&level, px, feet, STEP, hold)
                .or_else(|| [px - 4, px + 4].iter().filter_map(|&x| edge(x)).min())
                .or_else(|| [px, px - 4, px + 4].iter().find_map(|&x| thin(x)));
            if let Some(top) = top {
                y = top * 256;
                state["ground"] = json!(true);
                break;
            }
        }
        let mut py = y.div_euclid(256);
        if vy >= 0 {
            for (index, plate) in plates.iter().enumerate() {
                if (px - plate[0]).abs() <= plate[2] + 3
                    && py >= plate[1]
                    && was <= plate[1] + 3
                    && (state["ground"] != true || plate[1] * 256 < y)
                {
                    y = plate[1] * 256;
                    state["ground"] = json!(true);
                    state["ride"] = json!(index);
                    if index >= movers {
                        let id = (index - movers).to_string();
                        if state["falls"].get(&id).is_none() {
                            state["falls"][&id] = state["clock"].clone();
                        }
                    }
                }
            }
        }
        if state["ground"] == true {
            vy = 0;
            state["ready"] = json!(true);
        }
        state["y"] = json!(y);
        state["vy"] = json!(vy);
        py = y.div_euclid(256);
        for (index, spring) in array(&level["springs"]).iter().enumerate() {
            let t = cell(spring);
            if number(&state["vy"]) >= 0 && near(px, py, t[0], t[1] - 4, 11, 8) {
                state["vy"] = json!(SPRING);
                state["ground"] = json!(false);
                state["ready"] = json!(false);
                state["bounce"] = state["clock"].clone();
                state["sprung"] = json!(index);
                sound = Some("boing");
            }
        }
        for index in 0..array(&state["coins"]).len() {
            let t = cell(&state["coins"][index]);
            if near(px, py - 2, t[0], t[1], 14, 18) {
                state["coins"].as_array_mut().expect("coins").remove(index);
                state["got"] = json!(number(&state["got"]) + 1);
                spark(&mut state, t[0], t[1] - 8);
                sound = Some("coin-sound");
                break;
            }
        }
        for index in 0..array(&state["stars"]).len() {
            let t = cell(&state["stars"][index]);
            if near(px, py - 2, t[0], t[1], 14, 18) {
                state["stars"].as_array_mut().expect("stars").remove(index);
                spark(&mut state, t[0], t[1] - 8);
                sound = Some("light-sound");
                let message = if array(&state["stars"]).is_empty() {
                    "All stars found!"
                } else {
                    "Star found"
                };
                say(&mut state, message);
                break;
            }
        }
        for index in 0..array(&state["hearts"]).len() {
            let t = cell(&state["hearts"][index]);
            if number(&state["life"]) < 3 && near(px, py - 2, t[0], t[1], 14, 18) {
                state["hearts"]
                    .as_array_mut()
                    .expect("hearts")
                    .remove(index);
                state["life"] = json!(number(&state["life"]) + 1);
                sound = Some("light-sound");
                break;
            }
        }
        for (index, flag) in array(&level["flags"]).iter().enumerate() {
            let t = cell(flag);
            if index as i64 > number(&state["flag"]) && near(px, py, t[0], t[1], 12, 40) {
                state["flag"] = json!(index);
                state["home"] = flag.clone();
                say(&mut state, "Checkpoint");
                sound = Some("pop");
            }
        }
        let mut foes = Vec::new();
        for slime in array(&state["slimes"]) {
            let range = (number(&slime[1]) - number(&slime[0])).max(1);
            foes.push([
                number(&slime[0]) + ((number(&state["clock"]) / 2) % (2 * range) - range).abs(),
                number(&slime[2]),
                12,
            ]);
        }
        for bat in array(&state["bats"]) {
            let x = number(&bat[0]);
            foes.push([
                x + (math::sin(number(&state["clock"]) as f64 * 0.035 + x as f64) * 30.) as i64,
                number(&bat[1]) - 4
                    + (math::sin(number(&state["clock"]) as f64 * 0.07 + x as f64) * 12.) as i64,
                12,
            ]);
        }
        for frog in array(&state["frogs"]) {
            foes.push([number(&frog[0]), number(&frog[1]), 12]);
        }
        for eagle in array(&state["eagles"]) {
            let high = hover(number(&state["clock"]));
            foes.push([number(&eagle[0]), number(&eagle[1]) + 14 - high, 12]);
        }
        for (index, foe) in foes.iter().enumerate() {
            // She lands on an enemy with her feet above its middle.
            if near(px, py - TALL / 2, foe[0], foe[1] - 9, 18, 19) {
                if vy > 0 && was <= foe[1] - 7 {
                    let mut at = index;
                    for kind in ["slimes", "bats", "frogs", "eagles"] {
                        let list = state[kind].as_array_mut().expect("enemies");
                        if at < list.len() {
                            list.remove(at);
                            break;
                        }
                        at -= list.len();
                    }
                    state["vy"] = json!(JUMP);
                    state["ground"] = json!(false);
                    spark(&mut state, foe[0], foe[1] - 6);
                    sound = Some("splat");
                } else if hurt(&mut state) {
                    sound = Some("oops");
                }
                break;
            }
        }
        let row = py / 16;
        let sharp = px >= 0
            && px / 16 < number(&level["wide"])
            && row >= 0
            && row < number(&level["tall"])
            && (number(&level["spikes"][(px / 16) as usize]) >> row) & 1 == 1
            && py % 16 > 7;
        if sharp || py > number(&level["tall"]) * 16 + 60 {
            state["safe"] = json!(0);
            hurt(&mut state);
            sound = Some("oops");
            if state["lost"] != true {
                let home = cell(&state["home"]);
                state["x"] = json!(home[0] * 256);
                state["y"] = json!(home[1] * 256);
                state["vx"] = json!(0);
                state["vy"] = json!(0);
                state["cx"] = state["x"].clone();
                state["cy"] = state["y"].clone();
            }
        }
        let goal = cell(&level["goal"]);
        if state["ground"] == true && near(px, py, goal[0], goal[1], 10, 8) {
            let time = number(&state["time"]);
            checkpoint = Some(win(&mut state, time));
            sound = Some("clear");
            state["summary"] = json!(format!(
                "Stars {} / {} · Coins {} / {} · Time {}, best {}",
                array(&level["stars"]).len() - array(&state["stars"]).len(),
                array(&level["stars"]).len(),
                number(&state["got"]),
                array(&level["coins"]).len(),
                clock_text(time),
                clock_text(number(&state["best"]))
            ));
        }
    } else if state["won"] == true {
        state["clock"] = json!(clock + 1);
    }
    let clock = number(&state["clock"]);
    let vw = input.viewport[0] as i64;
    let vh = input.viewport[1] as i64;
    state["look"] = json!(
        number(&state["look"])
            + ((if state["left"] == true { -26 } else { 26 }) * 256 - number(&state["look"])) / 40
    );
    state["cx"] = json!(
        number(&state["cx"])
            + (number(&state["x"]) + number(&state["look"]) - number(&state["cx"])) / 7
    );
    if number(&state["y"]) > number(&state["cy"]) {
        state["cy"] =
            json!(number(&state["cy"]) + (number(&state["y"]) - number(&state["cy"])) / 6);
    } else if state["ground"] == true || number(&state["y"]) < number(&state["cy"]) - 70 * 256 {
        state["cy"] =
            json!(number(&state["cy"]) + (number(&state["y"]) - number(&state["cy"])) / 14);
    }
    let wide = number(&level["wide"]) * 16;
    let tall = number(&level["tall"]) * 16;
    let cx = if wide < vw {
        (wide - vw) / 2
    } else {
        (number(&state["cx"]) / 256 - vw / 2).clamp(0, wide - vw)
    };
    let below = 16.max(((vh - tall) / 2).min(180));
    let cy = if tall + below < vh {
        tall + below - vh
    } else {
        (number(&state["cy"]) / 256 - vh * 5 / 9).clamp(0, tall + below - vh)
    };
    let mut draw: Vec<[i32; 6]> = Vec::new();
    macro_rules! put {
        ($tile:expr, $x:expr, $y:expr $(,)?) => {
            sprite(&mut draw, $tile * 16, 96, 16, 16, $x - 8 - cx, $y - 16 - cy)
        };
    }
    let sky = 192 + number(&level["theme"]) * 352;
    let ground = tall - 48 - cy;
    let far = (ground + 2 * vh) / 3 - 212;
    let close = (ground + vh) / 2 - 86;
    // Each backdrop repeats after its own width.
    let theme = number(&level["theme"]) as usize;
    let wide = [384, 508, 384][theme];
    for x in 0..(vw / wide + 2) {
        let a = x * wide - cx / 6 % wide;
        let step = if theme == 0 { 64 } else { 40 };
        let mut y = far;
        let mut flipped = theme == 0;
        while y > 0 {
            y -= step;
            let from = if flipped { 1680 } else { sky };
            sprite(&mut draw, 0, from, wide, step, a, y);
            flipped = theme == 0 && !flipped;
        }
        sprite(&mut draw, 0, sky, wide, 240, a, far);
    }
    let wide = [352, 254, 384][theme];
    for x in 0..(vw / wide + 2) {
        let b = x * wide - cx / 3 % wide;
        sprite(&mut draw, 0, sky + 240, wide, 112, b, close);
        let mut y = close + 112;
        while y < vh {
            sprite(&mut draw, 0, sky + 340, wide, 12, b, y);
            y += 12;
        }
    }
    let seen = |x: i64| x > cx - 56 && x < cx + vw + 56;
    macro_rules! scenery {
        ($list:expr) => {
            for piece in array(&level[$list]) {
                let [a, b, w, h, x, y] = [0, 1, 2, 3, 4, 5].map(|at| number(&piece[at]));
                if x + w > cx && x < cx + vw && y + h > cy && y < cy + vh {
                    sprite(&mut draw, a, b, w, h, x - cx, y - cy);
                }
            }
        };
    }
    scenery!("behind");
    for tree in array(&level["trees"]) {
        let t = cell(tree);
        if seen(t[0]) {
            sprite(
                &mut draw,
                number(&level["theme"]) * 112,
                1248,
                112,
                96,
                t[0] - 56 - cx,
                t[1] - 96 - cy,
            );
        }
    }
    let goal = cell(&level["goal"]);
    sprite(
        &mut draw,
        336,
        1248,
        48,
        96,
        goal[0] - 24 - cx,
        goal[1] - 94 - cy,
    );
    for (index, flag) in array(&level["flags"]).iter().enumerate() {
        let t = cell(flag);
        if seen(t[0]) {
            sprite(
                &mut draw,
                if index as i64 <= number(&state["flag"]) {
                    416
                } else {
                    384
                },
                1248,
                32,
                48,
                t[0] - 4 - cx,
                t[1] - 48 - cy,
            );
        }
    }
    for (index, spring) in array(&level["springs"]).iter().enumerate() {
        let t = cell(spring);
        put!(
            if index as i64 == number(&state["sprung"]) && clock - number(&state["bounce"]) < 10 {
                19
            } else {
                18
            },
            t[0],
            t[1],
        );
    }
    let spin = [8, 9, 10, 11, 14, 15, 16, 17][(clock / 6 % 8) as usize];
    for coin in array(&state["coins"]) {
        let t = cell(coin);
        if seen(t[0]) {
            put!(spin, t[0], t[1]);
        }
    }
    for star in array(&state["stars"]) {
        let t = cell(star);
        if seen(t[0]) {
            put!(
                12 + clock / 16 % 2,
                t[0],
                t[1] + [0, 1, 2, 1][(clock / 10 % 4) as usize],
            );
        }
    }
    for heart in array(&state["hearts"]) {
        let t = cell(heart);
        if seen(t[0]) {
            put!(20, t[0], t[1]);
        }
    }
    for (index, plate) in plates.iter().enumerate() {
        if index < movers {
            sprite(
                &mut draw,
                416,
                96,
                32,
                16,
                plate[0] - 16 - cx,
                plate[1] - cy,
            );
        } else {
            let since = state["falls"][(index - movers).to_string()].as_i64();
            sprite(
                &mut draw,
                384,
                96,
                16,
                16,
                plate[0] - 8 - cx
                    + if since.is_some() {
                        clock / 2 % 3 - 1
                    } else {
                        0
                    },
                plate[1] - cy,
            );
        }
    }
    for slime in array(&state["slimes"]) {
        let range = (number(&slime[1]) - number(&slime[0])).max(1);
        let step = (clock / 2) % (2 * range) - range;
        let x = number(&slime[0]) + step.abs();
        if seen(x) {
            sprite(
                &mut draw,
                clock / 6 % 6 * 36,
                if step < 0 { 1344 } else { 1372 },
                36,
                28,
                x - 18 - cx,
                number(&slime[2]) - 28 - cy,
            );
        }
    }
    for bat in array(&state["bats"]) {
        let x = number(&bat[0]);
        if seen(x) {
            sprite(
                &mut draw,
                216 + clock / 7 % 4 * 40,
                1344,
                40,
                41,
                x + (math::sin(clock as f64 * 0.035 + x as f64) * 30.) as i64 - 20 - cx,
                number(&bat[1]) + (math::sin(clock as f64 * 0.07 + x as f64) * 12.) as i64
                    - 32
                    - cy,
            );
        }
    }
    for frog in array(&state["frogs"]) {
        let t = cell(frog);
        if seen(t[0]) {
            let puff = [0, 0, 0, 1, 2, 1][(clock / 8 % 6) as usize];
            sprite(
                &mut draw,
                puff * 35,
                1648,
                35,
                32,
                t[0] - 18 - cx,
                t[1] - 32 - cy,
            );
        }
    }
    for eagle in array(&state["eagles"]) {
        let t = cell(eagle);
        if seen(t[0]) {
            let frame = if clock.rem_euclid(120) < 60 {
                clock / 9 % 4
            } else {
                clock / 5 % 4
            };
            sprite(
                &mut draw,
                216 + frame * 40,
                1344,
                40,
                41,
                t[0] - 20 - cx,
                t[1] - 20 - hover(clock) - cy,
            );
        }
    }
    if number(&state["vx"]) != 0 && state["ground"] == true {
        state["stride"] = json!(number(&state["stride"]) + 1);
    }
    // Frames of the cat: 0-2 at rest, 3-8 running, 9 up, 10 down, 11-12 hurt.
    let pose = if number(&state["safe"]) > 60 {
        11 + clock / 5 % 2
    } else if state["won"] == true {
        if clock / 10 % 2 == 0 { 9 } else { 0 }
    } else if state["ground"] != true && number(&state["air"]) > 1 {
        if number(&state["vy"]) < 0 { 9 } else { 10 }
    } else if number(&state["vx"]) != 0 {
        3 + number(&state["stride"]) / 5 % 6
    } else {
        [0, 1, 2, 1][(clock / 10 % 4) as usize]
    };
    let lift = if state["won"] == true && clock / 10 % 2 == 0 {
        3
    } else {
        0
    };
    if number(&state["safe"]) / 4 % 2 == 0 {
        sprite(
            &mut draw,
            pose * 32,
            if state["left"] == true { 1504 } else { 1472 },
            32,
            32,
            number(&state["x"]) / 256 - 16 - cx,
            number(&state["y"]) / 256 - 32 - lift - cy,
        );
    }
    scenery!("before");
    for fall in array(&level["water"]) {
        let [x, y, wide, tall] = [0, 1, 2, 3].map(|at| number(&fall[at]) * 16);
        for at in (0..tall).step_by(32) {
            if x + wide > cx && x < cx + vw && y + at + 32 > cy && y + at < cy + vh {
                sprite(
                    &mut draw,
                    400,
                    1568 - clock * 2 % 32,
                    wide,
                    32.min(tall - at),
                    x - cx,
                    y + at - cy,
                );
            }
        }
    }
    for spark in array(&state["sparks"]) {
        let age = clock - number(&spark[2]);
        if age < 18 {
            put!(21 + age / 6, number(&spark[0]), number(&spark[1]) + 8);
        }
    }
    state["counter"] = json!(format!(
        "Stars {}/{}   Coins {}",
        array(&level["stars"]).len() - array(&state["stars"]).len(),
        array(&level["stars"]).len(),
        number(&state["got"])
    ));
    texts(&mut state);
    let mut output = TickOutputV1::state(state.clone());
    output.request(CommandV1::SceneState(state))?;
    output.request(CommandV1::Sprites(draw))?;
    output.request(CommandV1::TilemapOffset([
        -cx as i32,
        (-cy - number(&level["row"]) * 16) as i32,
    ]))?;
    if let Some(sound) = sound {
        output.request(CommandV1::Sound(sound.into()))?;
    }
    if let Some(checkpoint) = checkpoint {
        output.request(CommandV1::CheckpointData(checkpoint))?;
    }
    Ok(output)
}
