use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, PointerPhaseV1, TickInputV1, TickOutputV1, Value, json,
};

use gallery_sample_common::{array, number, texts, win};

#[derive(Clone, Copy)]
struct Post {
    x: i64,
    y: i64,
    kind: i64,
    side: i64,
    men: i64,
    clock: i64,
}

impl Post {
    fn read(value: &Value) -> Self {
        Self {
            x: number(&value[0]),
            y: number(&value[1]),
            kind: number(&value[2]),
            side: number(&value[3]),
            men: number(&value[4]),
            clock: number(&value[5]),
        }
    }
    fn value(self) -> Value {
        json!([self.x, self.y, self.kind, self.side, self.men, self.clock])
    }
}

#[derive(Clone, Copy)]
struct Squad {
    from: usize,
    to: usize,
    side: i64,
    men: i64,
    distance: f64,
}

impl Squad {
    fn read(value: &Value) -> Self {
        Self {
            from: number(&value[0]) as usize,
            to: number(&value[1]) as usize,
            side: number(&value[2]),
            men: number(&value[3]),
            distance: value[4].as_f64().unwrap_or(0.),
        }
    }
    fn value(self) -> Value {
        json!([self.from, self.to, self.side, self.men, self.distance])
    }
}

fn joined(roads: &Value, a: usize, b: usize) -> bool {
    array(roads).iter().any(|road| {
        let x = number(&road[0]) as usize;
        let y = number(&road[1]) as usize;
        x == a && y == b || x == b && y == a
    })
}

fn far(posts: &[Post], a: usize, b: usize) -> f64 {
    let x = (posts[a].x - posts[b].x) as f64;
    let y = (posts[a].y - posts[b].y) as f64;
    (x * x + y * y).sqrt()
}

fn send(posts: &mut [Post], squads: &mut Vec<Squad>, from: usize, to: usize) -> bool {
    let men = posts[from].men / 2;
    if men < 1 {
        return false;
    }
    posts[from].men -= men;
    squads.push(Squad {
        from,
        to,
        side: posts[from].side,
        men,
        distance: 6.,
    });
    true
}

fn toward(posts: &[Post], from: usize, dx: f64, dy: f64) -> usize {
    let mut best = 1e9;
    let mut found = from;
    for (i, p) in posts.iter().enumerate() {
        if i == from {
            continue;
        }
        let x = (p.x - posts[from].x) as f64;
        let y = (p.y - posts[from].y) as f64;
        let along = x * dx + y * dy;
        let across = (x * dy - y * dx).abs();
        let score = along + across * 1.6;
        if along > 4. && across < along * 1.7 && score < best {
            best = score;
            found = i;
        }
    }
    found
}

fn count(posts: &[Post], side: i64) -> i64 {
    posts.iter().filter(|p| p.side == side).count() as i64
}
fn most(kind: i64) -> i64 {
    [22, 45, 16, 20][kind as usize]
}
fn pace(kind: i64) -> i64 {
    [80, 48, 150, 110][kind as usize]
}

fn plan(posts: &[Post], squads: &[Squad], roads: &Value, clock: i64) -> Option<(usize, usize)> {
    let mut best = 0.;
    let mut chosen = None;
    for road in array(roads) {
        let x = number(&road[0]) as usize;
        let y = number(&road[1]) as usize;
        for (a_index, b_index) in [(x, y), (y, x)] {
            let a = posts[a_index];
            let b = posts[b_index];
            if a.side != 2 || a.men < 6 {
                continue;
            }
            let men = a.men / 2;
            let coming: i64 = squads
                .iter()
                .filter(|q| q.to == b_index)
                .map(|q| if q.side == 2 { q.men } else { -q.men })
                .sum();
            let distance = far(posts, a_index, b_index);
            let mut score = 0.;
            if b.side != 2 {
                let need = b.men
                    + if b.side == 1 {
                        (distance * 2.) as i64 / pace(b.kind)
                    } else {
                        0
                    }
                    + if b.kind == 2 { 3 } else { 0 }
                    - coming;
                if need < 0 {
                    continue;
                }
                if men > need {
                    score = ([20., 28., 22., 42.][b.kind as usize]
                        + if b.side == 1 { 8. } else { 0. })
                        / (6. + need as f64 + distance * 0.06);
                } else if a.men >= most(a.kind) - 1 {
                    score = 0.5;
                }
            } else {
                let front = array(roads).iter().any(|q| {
                    let q0 = number(&q[0]) as usize;
                    let q1 = number(&q[1]) as usize;
                    q0 == b_index && posts[q1].side != 2 || q1 == b_index && posts[q0].side != 2
                });
                let edge = array(roads).iter().any(|q| {
                    let q0 = number(&q[0]) as usize;
                    let q1 = number(&q[1]) as usize;
                    q0 == a_index && posts[q1].side != 2 || q1 == a_index && posts[q0].side != 2
                });
                if b.men + coming + men < most(b.kind) {
                    score = if front && !edge {
                        0.9
                    } else if !edge && a.men > 14 {
                        0.3 + 0.1 * ((clock / 60 + b_index as i64) % 3) as f64
                    } else {
                        0.
                    };
                }
            }
            if score > best {
                best = score;
                chosen = Some((a_index, b_index));
            }
        }
    }
    chosen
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
        state["posts"] = json!(
            array(&state["level"]["posts"])
                .iter()
                .map(|p| json!([p[0], p[1], p[2], p[3], p[4], 0]))
                .collect::<Vec<_>>()
        );
        for (key, value) in [
            ("squads", json!([])),
            ("pick", json!(-1)),
            ("at_", json!(0)),
            ("stick", json!(0)),
            ("think", state["level"]["delay"].clone()),
            ("hold", json!(0)),
            ("holder", json!(0)),
            ("shots", json!([])),
            ("puffs", json!([])),
            ("touch", json!(false)),
            ("shown", json!(false)),
        ] {
            state[key] = value;
        }
    }
    if input.phase != PhaseV1::Step {
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        state["title"] = data["title"].clone();
        state["goal"] = data["goal"].clone();
        state["help"] = data["help"].clone();
        state["art"] = data["art"].clone();
    }
    let level = state["level"].clone();
    let mut posts = array(&state["posts"])
        .iter()
        .map(Post::read)
        .collect::<Vec<_>>();
    let mut squads = array(&state["squads"])
        .iter()
        .map(Squad::read)
        .collect::<Vec<_>>();
    let mut sound = None;
    let mut checkpoint = None;
    let vw = i64::from(input.viewport[0]);
    let vh = i64::from(input.viewport[1]);
    let ox = (vw - 256) / 2;
    let oy = (30).max((vh - 180) / 2 + if vh < 260 { 10 } else { 0 });
    if input.phase == PhaseV1::Step {
        state["clock"] = json!(number(&state["clock"]) + 1);
    }
    if input.phase == PhaseV1::Step && state["done"] != true {
        state["time"] = json!(number(&state["time"]) + 1);
        let mut act = -1;
        for pointer in &input.pointers {
            if pointer.phase != PointerPhaseV1::Down && pointer.phase != PointerPhaseV1::Up {
                continue;
            }
            let mut near = 24.;
            let mut hit = -1;
            for (i, p) in posts.iter().enumerate() {
                let x = f64::from(pointer.x) - ox as f64 - p.x as f64;
                let y = f64::from(pointer.y) - oy as f64 - p.y as f64 + 4.;
                let distance = (x * x + y * y).sqrt();
                if distance < near {
                    near = distance;
                    hit = i as i64;
                }
            }
            if pointer.phase == PointerPhaseV1::Down {
                act = if hit < 0 { -2 } else { hit };
                state["touch"] = json!(true);
                state["from"] = json!(hit);
            } else if hit >= 0
                && number(&state["pick"]) >= 0
                && hit != number(&state["pick"])
                && number(&state["from"]) == number(&state["pick"])
            {
                act = hit;
            }
        }
        let mx = f64::from(input.controls.movement[0]);
        let my = -f64::from(input.controls.movement[1]);
        if mx * mx + my * my < 0.2 {
            state["stick"] = json!(0);
        } else {
            state["touch"] = json!(false);
            if number(&state["stick"]) == 0 {
                state["at_"] = json!(toward(&posts, number(&state["at_"]) as usize, mx, my));
                state["stick"] = json!(16);
                sound = Some("turn");
            } else {
                state["stick"] = json!(number(&state["stick"]) - 1);
            }
        }
        if state["pressed"] == true {
            act = number(&state["at_"]);
            state["touch"] = json!(false);
        }
        if act == -2 {
            state["pick"] = json!(-1);
        } else if act >= 0 {
            let at = act as usize;
            state["at_"] = json!(act);
            let mut pick = number(&state["pick"]);
            if pick >= 0 && posts[pick as usize].side != 1 {
                pick = -1;
            }
            if pick == act {
                pick = -1;
            } else if pick >= 0 && joined(&level["roads"], pick as usize, at) {
                if send(&mut posts, &mut squads, pick as usize, at) {
                    sound = Some("march");
                } else {
                    sound = Some("oops");
                    pick = -1;
                }
            } else if posts[at].side == 1 {
                pick = act;
                sound = Some("pop");
            } else if pick >= 0 {
                say(&mut state, "No road leads there");
                pick = -1;
            } else {
                say(&mut state, "Pick one of your orange posts");
            }
            state["pick"] = json!(pick);
        }
        state["think"] = json!(number(&state["think"]) - 1);
        if number(&state["think"]) <= 0 {
            state["think"] = level["wait"].clone();
            if let Some((from, to)) =
                plan(&posts, &squads, &level["roads"], number(&state["clock"]))
            {
                send(&mut posts, &mut squads, from, to);
            }
        }
        let clock = number(&state["clock"]);
        for i in 0..posts.len() {
            let mut p = posts[i];
            p.clock += 1;
            if p.kind == 2 && p.side > 0 && p.clock % 34 == 0 {
                for k in 0..squads.len() {
                    let q = squads[k];
                    if q.side == p.side {
                        continue;
                    }
                    let a = posts[q.from];
                    let b = posts[q.to];
                    let t = q.distance / far(&posts, q.from, q.to);
                    let x = a.x + ((b.x - a.x) as f64 * t) as i64;
                    let y = a.y + ((b.y - a.y) as f64 * t) as i64;
                    if (x - p.x) * (x - p.x) + (y - p.y) * (y - p.y) < 2900 {
                        state["shots"].as_array_mut().expect("shots").push(json!([
                            p.x,
                            p.y - 22,
                            x,
                            y,
                            clock
                        ]));
                        squads[k].men -= 1;
                        sound = Some("crossbow");
                        break;
                    }
                }
            }
            if p.side > 0 && p.clock % pace(p.kind) == 0 && p.men < most(p.kind) {
                p.men += 1;
            }
            posts[i] = p;
        }
        for q in &mut squads {
            q.distance += 0.42;
        }
        for i in 0..squads.len() {
            for j in i + 1..squads.len() {
                let a = squads[i];
                let b = squads[j];
                if a.side != b.side
                    && a.from == b.to
                    && a.to == b.from
                    && a.men > 0
                    && b.men > 0
                    && a.distance + b.distance >= far(&posts, a.from, a.to)
                {
                    let lost = a.men.min(b.men);
                    squads[i].men -= lost;
                    squads[j].men -= lost;
                    sound = Some("splat");
                    let p = posts[a.from];
                    let o = posts[a.to];
                    let t = a.distance / far(&posts, a.from, a.to);
                    state["puffs"].as_array_mut().expect("puffs").push(json!([
                        p.x + ((o.x - p.x) as f64 * t) as i64,
                        p.y + ((o.y - p.y) as f64 * t) as i64,
                        clock
                    ]));
                }
            }
        }
        let mut left = Vec::new();
        for q in squads {
            if q.men <= 0 {
                continue;
            }
            if q.distance < far(&posts, q.from, q.to) - 5. {
                left.push(q);
                continue;
            }
            let mut p = posts[q.to];
            if p.side == q.side {
                p.men = (most(p.kind) + 20).min(p.men + q.men);
            } else {
                let men = if p.kind == 2 { q.men * 4 / 5 } else { q.men };
                p.men -= men;
                state["puffs"]
                    .as_array_mut()
                    .expect("puffs")
                    .push(json!([p.x, p.y - 6, clock]));
                sound = Some("splat");
                if p.men < 0 {
                    if p.side == 1 && number(&state["pick"]) == q.to as i64 {
                        state["pick"] = json!(-1);
                    }
                    p.men = -p.men;
                    p.side = q.side;
                    p.clock = 0;
                    sound = Some(if q.side == 1 { "light-sound" } else { "oops" });
                }
            }
            posts[q.to] = p;
        }
        squads = left;
        state["shots"]
            .as_array_mut()
            .expect("shots")
            .retain(|q| clock - number(&q[4]) < 14);
        state["puffs"]
            .as_array_mut()
            .expect("puffs")
            .retain(|q| clock - number(&q[2]) < 18);
        let mut owner = -1;
        for p in &posts {
            if p.kind == 3 {
                owner = if owner == -1 || owner == p.side {
                    p.side
                } else {
                    0
                };
            }
        }
        if owner != number(&state["holder"]) {
            state["holder"] = json!(owner);
            state["hold"] = json!(0);
            if owner > 0 {
                say(
                    &mut state,
                    if owner == 1 {
                        "Hold both gold posts!"
                    } else {
                        "Take back a gold post!"
                    },
                );
            }
        }
        if owner > 0 {
            state["hold"] = json!(number(&state["hold"]) + 1);
            if number(&state["hold"]) % 60 == 0 {
                sound = Some("turn");
            }
        }
        let mut foes = count(&posts, 2);
        let mut ours = count(&posts, 1);
        for q in &squads {
            if q.side == 2 {
                foes += 1;
            } else {
                ours += 1;
            }
        }
        if owner == 1 && number(&state["hold"]) >= 600 || foes == 0 {
            let score = number(&state["time"]);
            checkpoint = Some(win(&mut state, score));
            sound = Some("clear");
            state["summary"] = json!(format!(
                "Time {}, best {}",
                clock_text(score),
                clock_text(number(&state["best"]))
            ));
        } else if owner == 2 && number(&state["hold"]) >= 1800 || ours == 0 {
            state["lost"] = json!(true);
            state["reason"] = json!("The islands are lost");
            state["summary"] = json!("Take the camps nearby first, then both gold posts.");
            sound = Some("oops");
        }
        if clock == 170 && number(&state["at"]) == 0 {
            say(&mut state, "Pick your fort, then a post beside it");
        }
    }
    state["posts"] = json!(posts.iter().copied().map(Post::value).collect::<Vec<_>>());
    state["squads"] = json!(squads.iter().copied().map(Squad::value).collect::<Vec<_>>());
    state["counter"] = json!(format!("Posts {} : {}", count(&posts, 1), count(&posts, 2)));
    let draw = render(&state, &level, &posts, &squads, vw, vh, ox, oy);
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

fn render(
    state: &Value,
    level: &Value,
    posts: &[Post],
    squads: &[Squad],
    vw: i64,
    vh: i64,
    ox: i64,
    oy: i64,
) -> Vec<[i32; 6]> {
    let mut draw = Vec::new();
    let kx = number(&state["art"][0]);
    let ky = number(&state["art"][1]);
    let left = ox - 72;
    let top = oy - 60;
    macro_rules! put {
        ($a:expr,$b:expr,$c:expr,$d:expr,$x:expr,$y:expr) => {
            draw.push([
                $a as i32, $b as i32, $c as i32, $d as i32, $x as i32, $y as i32,
            ]);
        };
    }
    if left > 0 || top > 0 || top + 300 < vh {
        for x in 0..vw / 64 + 1 {
            for y in 0..vh / 66 + 1 {
                if x * 64 < left
                    || x * 64 + 64 > left + 400
                    || y * 66 < top
                    || y * 66 + 66 > top + 300
                {
                    put!(kx + 480, ky, 64, 66, x * 64, y * 66);
                }
            }
        }
    }
    put!(
        number(&level["at"][0]),
        number(&level["at"][1]),
        400,
        300,
        left,
        top
    );
    let clock = number(&state["clock"]);
    let pulse = clock / 14 % 2;
    let pick = number(&state["pick"]);
    if pick >= 0 {
        let a = posts[pick as usize];
        for road in array(&level["roads"]) {
            let r0 = number(&road[0]);
            let r1 = number(&road[1]);
            let other = if r0 == pick {
                r1
            } else if r1 == pick {
                r0
            } else {
                continue;
            } as usize;
            let b = posts[other];
            let distance = far(posts, pick as usize, other);
            let mut d = 18. + (clock % 24) as f64 * 0.33;
            while d < distance - 14. {
                put!(
                    kx + 264,
                    ky + 40,
                    8,
                    4,
                    ox + a.x - 3 + ((b.x - a.x) as f64 * d / distance) as i64,
                    oy + a.y - 2 + ((b.y - a.y) as f64 * d / distance) as i64
                );
                d += 8.;
            }
        }
        put!(
            kx + 80 + pulse * 40,
            ky + 66,
            40,
            40,
            ox + a.x - 20,
            oy + a.y - 19
        );
    }
    if state["touch"] != true && state["done"] != true {
        let a = posts[number(&state["at_"]) as usize];
        put!(
            kx + pulse * 40,
            ky + 66,
            40,
            40,
            ox + a.x - 20,
            oy + a.y - 19
        );
    }
    let mut order = posts
        .iter()
        .enumerate()
        .map(|(i, p)| (p.y, i))
        .collect::<Vec<_>>();
    order.sort_by_key(|(y, _)| *y);
    for (_, i) in order {
        let p = posts[i];
        put!(
            kx + (p.kind * 3 + p.side) * 36,
            ky,
            36,
            36,
            ox + p.x - 18,
            oy + p.y - 27
        );
    }
    for q in squads {
        let a = posts[q.from];
        let b = posts[q.to];
        let distance = far(posts, q.from, q.to);
        let show = 7.min((q.men + 1) / 2);
        for k in 0..show {
            let d = q.distance - k as f64 * 7.;
            if d < 4. {
                continue;
            }
            put!(
                kx + (q.side - 1) * 32 + (clock / 8 + k) % 2 * 16,
                ky + 110,
                16,
                16,
                ox + a.x - 8 + ((b.x - a.x) as f64 * d / distance) as i64 + (k % 2) * 3 - 1,
                oy + a.y - 13 + ((b.y - a.y) as f64 * d / distance) as i64 + (k % 2) * 2
            );
        }
        let t = q.distance / distance;
        let x = ox + a.x + ((b.x - a.x) as f64 * t) as i64;
        let y = oy + a.y + ((b.y - a.y) as f64 * t) as i64 - 19;
        if q.men > 9 {
            put!(
                kx + q.men / 10 % 10 * 6 + q.side * 64,
                ky + 54,
                6,
                9,
                x - 6,
                y
            );
            put!(kx + q.men % 10 * 6 + q.side * 64, ky + 54, 6, 9, x - 1, y);
        } else {
            put!(kx + q.men * 6 + q.side * 64, ky + 54, 6, 9, x - 3, y);
        }
    }
    for p in posts {
        let x = ox + p.x;
        let y = oy + p.y + 6;
        if p.men > 9 {
            put!(
                kx + p.men / 10 % 10 * 6 + p.side * 64,
                ky + 54,
                6,
                9,
                x - 6,
                y
            );
            put!(kx + p.men % 10 * 6 + p.side * 64, ky + 54, 6, 9, x - 1, y);
        } else {
            put!(kx + p.men * 6 + p.side * 64, ky + 54, 6, 9, x - 3, y);
        }
    }
    for q in array(&state["shots"]) {
        let age = clock - number(&q[4]);
        put!(
            kx + 250,
            ky + 40,
            6,
            6,
            ox + number(&q[0]) + (number(&q[2]) - number(&q[0])) * age / 14 - 3,
            oy + number(&q[1]) + (number(&q[3]) - 4 - number(&q[1])) * age / 14 - 3
        );
    }
    for q in array(&state["puffs"]) {
        put!(
            kx + 200 + 2.min((clock - number(&q[2])) / 6) * 16,
            ky + 40,
            16,
            16,
            ox + number(&q[0]) - 8,
            oy + number(&q[1]) - 10
        );
    }
    let holder = number(&state["holder"]);
    if holder > 0 && state["done"] != true {
        put!(kx + 280, ky + 66, 100, 8, vw / 2 - 50, oy - 14);
        put!(
            kx + 280 + (holder - 1) * 100,
            ky + 54,
            (number(&state["hold"]) / if holder == 1 { 6 } else { 18 }).clamp(1, 100),
            8,
            vw / 2 - 50,
            oy - 14
        );
    }
    draw
}
