use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, TickInputV1, TickOutputV1, TileEditV1, Value, json,
};

use gallery_sample_common::{array, cell, cells, number, texts, win};

fn floor(level: &Value, col: i64, row: i64) -> bool {
    row >= 0
        && row < number(&level["tall"])
        && col >= 0
        && (number(&level["floor"][row as usize]) >> col) & 1 == 1
}

fn stored(cells: &[[i64; 2]]) -> Value {
    json!(
        cells
            .iter()
            .map(|cell| cell[0] * 32 + cell[1])
            .collect::<Vec<_>>()
    )
}

pub(super) fn update(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        let level = state["level"].clone();
        state["x"] = level["start"][0].clone();
        state["y"] = level["start"][1].clone();
        state["boxes"] = level["boxes"].clone();
        state["gaps"] = level["gaps"].clone();
        state["undo"] = json!([]);
        state["moves"] = json!(0);
        state["wait"] = json!(0);
        state["way"] = json!([0, 0]);
        state["pushed"] = json!(-1);
        state["left"] = json!(false);
        state["last"] = json!([0, 0]);
    }
    let level = state["level"].clone();
    let mut sound = None;
    let mut checkpoint = None;
    let mut tiles = Vec::new();
    let [at_x, at_y] = cell(&level["at"]);
    if input.phase == PhaseV1::Step {
        state["clock"] = json!(number(&state["clock"]) + 1);
    }
    if input.phase == PhaseV1::Step && state["won"] != true {
        let mut wait = (number(&state["wait"]) - 1).max(0);
        let [mx, my] = input.controls.movement;
        let (mut dx, mut dy) = (0, 0);
        if mx.abs() >= my.abs() {
            if mx.abs() > 0.4 {
                dx = if mx > 0. { 1 } else { -1 };
            }
        } else if my.abs() > 0.4 {
            dy = if my > 0. { -1 } else { 1 };
        }
        if [dx, dy] != cell(&state["last"]) && wait < 5 {
            wait = 0;
        }
        state["last"] = json!([dx, dy]);
        let mut boxes = cells(&state["boxes"]);
        let mut gaps = cells(&state["gaps"]);
        if state["pressed"] == true && !array(&state["undo"]).is_empty() {
            let old = state["undo"]
                .as_array_mut()
                .expect("undo")
                .pop()
                .expect("previous move");
            for gap in array(&old[3])
                .iter()
                .map(|value| [number(value) / 32, number(value) % 32])
            {
                if !gaps.contains(&gap) {
                    tiles.push(TileEditV1 {
                        layer: "ground".into(),
                        cell: [(at_x + gap[0]) as i32, (at_y + gap[1]) as i32],
                        tile: (number(&level["fill"]) - 1) as u32,
                    });
                }
            }
            state["x"] = old[0].clone();
            state["y"] = old[1].clone();
            boxes = array(&old[2])
                .iter()
                .map(|value| [number(value) / 32, number(value) % 32])
                .collect();
            gaps = array(&old[3])
                .iter()
                .map(|value| [number(value) / 32, number(value) % 32])
                .collect();
            state["moves"] = json!(number(&state["moves"]) - 1);
            wait = 0;
            state["way"] = json!([0, 0]);
            state["pushed"] = json!(-1);
            sound = Some("pop");
        } else if (dx != 0 || dy != 0) && wait == 0 {
            if dx != 0 {
                state["left"] = json!(dx < 0);
            }
            let (x, y) = (number(&state["x"]), number(&state["y"]));
            let (a, b) = (x + dx, y + dy);
            let box_index = boxes.iter().position(|box_cell| *box_cell == [a, b]);
            let (u, v) = (a + dx, b + dy);
            let free = floor(&level, a, b) && !gaps.contains(&[a, b]);
            if free && (box_index.is_none() || floor(&level, u, v) && !boxes.contains(&[u, v])) {
                let undo = state["undo"].as_array_mut().expect("undo");
                undo.push(json!([x, y, stored(&boxes), stored(&gaps)]));
                if undo.len() > 200 {
                    undo.remove(0);
                }
                state["x"] = json!(a);
                state["y"] = json!(b);
                state["way"] = json!([dx, dy]);
                wait = 9;
                state["moves"] = json!(number(&state["moves"]) + 1);
                state["pushed"] = json!(box_index.map(|index| index as i64).unwrap_or(-1));
                if let Some(index) = box_index {
                    boxes[index] = [u, v];
                    sound = Some("crate-slide");
                    if let Some(gap_index) = gaps.iter().position(|gap| *gap == [u, v]) {
                        boxes.remove(index);
                        gaps.remove(gap_index);
                        state["pushed"] = json!(-1);
                        tiles.push(TileEditV1 {
                            layer: "ground".into(),
                            cell: [(at_x + u) as i32, (at_y + v) as i32],
                            tile: number(&level["fill"]) as u32,
                        });
                        sound = Some("splash");
                    } else if cells(&level["pads"]).contains(&[u, v]) {
                        sound = Some("light-sound");
                    }
                }
            }
        }
        state["wait"] = json!(wait);
        state["boxes"] = json!(boxes);
        state["gaps"] = json!(gaps);
        let pads = cells(&level["pads"]);
        let set = pads.iter().filter(|pad| boxes.contains(pad)).count() as i64;
        if set == pads.len() as i64 {
            let moves = number(&state["moves"]);
            checkpoint = Some(win(&mut state, moves));
            sound = Some("clear");
            state["summary"] = json!(format!(
                "{moves} moves · Best {} · Our best {}",
                number(&state["best"]),
                number(&level["par"])
            ));
        }
        state["counter"] = json!(format!(
            "Crates {set}/{}   Moves {}",
            pads.len(),
            number(&state["moves"])
        ));
    }
    let (vw, vh) = (input.viewport[0] as i64, input.viewport[1] as i64);
    let (ox, oy) = (
        (vw - number(&level["wide"]) * 16) / 2,
        (vh - number(&level["tall"]) * 16) / 2 + if vh > 220 { -12 } else { 8 },
    );
    let mut sprites = Vec::new();
    let clock = number(&state["clock"]);
    let boat = number(&state["at"]) % 3;
    let mut sprite = |a: i64, b: i64, c: i64, d: i64, x: i64, y: i64| {
        sprites.push([a as i32, b as i32, c as i32, d as i32, x as i32, y as i32])
    };
    sprite(
        144 + boat * 48,
        96,
        48,
        48,
        (clock / 5 + 40) % (vw + 160) - 60,
        oy - 56 + (clock / 40) % 2,
    );
    sprite(
        144 + (boat + 1) % 3 * 48,
        96,
        48,
        48,
        vw + 60 - (clock / 7 + 200) % (vw + 180),
        oy + number(&level["tall"]) * 16 + 14 + (clock / 36) % 2,
    );
    sprite(
        288,
        96,
        48,
        48,
        ox + number(&level["wide"]) * 16 + 12,
        oy + 4,
    );
    let slide = if number(&state["wait"]) > 1 {
        (number(&state["wait"]) - 1) * 16 / 8
    } else {
        0
    };
    let way = cell(&state["way"]);
    let pads = cells(&level["pads"]);
    let mut boxes = cells(&state["boxes"])
        .into_iter()
        .enumerate()
        .collect::<Vec<_>>();
    boxes.sort_by_key(|(_, box_cell)| box_cell[1]);
    for (index, box_cell) in boxes {
        let back = if index as i64 == number(&state["pushed"]) {
            slide
        } else {
            0
        };
        sprite(
            if pads.contains(&box_cell) && back == 0 {
                16
            } else {
                0
            },
            96,
            16,
            21,
            ox + box_cell[0] * 16 - way[0] * back,
            oy + box_cell[1] * 16 - way[1] * back - 6,
        );
    }
    let step = if slide > 0 || state["won"] == true {
        clock / 5 % 2
    } else {
        0
    };
    sprite(
        48 + (step + if state["left"] == true { 2 } else { 0 }) * 16,
        96,
        16,
        16,
        ox + number(&state["x"]) * 16 - way[0] * slide,
        oy + number(&state["y"]) * 16
            - 3
            - way[1] * slide
            - if state["won"] == true { step * 3 } else { 0 },
    );
    for index in 0..3 {
        sprite(
            112 + (clock / 14 + index) % 2 * 16,
            96,
            16,
            16,
            (clock / 2 + index * 170) % (vw + 60) - 30,
            34 + index * 31 + (clock / 30 + index) % 3,
        );
    }
    texts(&mut state);
    let mut output = TickOutputV1::state(state.clone());
    output.request(CommandV1::SceneState(state))?;
    output.request(CommandV1::Sprites(sprites))?;
    output.request(CommandV1::Tiles(tiles))?;
    output.request(CommandV1::TilemapOffset([
        (ox - at_x * 16) as i32,
        (oy - at_y * 16) as i32,
    ]))?;
    if let Some(sound) = sound {
        output.request(CommandV1::Sound(sound.into()))?;
    }
    if let Some(checkpoint) = checkpoint {
        output.request(CommandV1::CheckpointData(checkpoint))?;
    }
    Ok(output)
}
