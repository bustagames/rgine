use rgine_module_api::{
    CommandV1, GameModuleV1, Map, ModuleErrorV1, PhaseV1, PointerPhaseV1, PoseV1, StateV1,
    TickInputV1, TickOutputV1, Value, export_module, json,
};

#[derive(Default)]
struct Players;

fn start() -> Value {
    json!({"boxes":[[-1.5,1.0],[1.5,1.0]],"turns":[0.0,0.0],"shots":[0,0],"held":[0,0],
        "menu":false,"index":0,"choice":"","moved":false,"opened":0,"contacts":[],"score":"","devices":""})
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}
fn whole(value: &Value) -> i64 {
    value.as_i64().unwrap_or(0)
}

fn move_boxes(state: &mut Value, input: &TickInputV1) {
    for (at, player) in input.players.iter().enumerate().take(2) {
        let x = (number(&state["boxes"][at][0]) + f64::from(player.movement[0]) / 32.0)
            .clamp(-3.0, 3.0);
        let y =
            (number(&state["boxes"][at][1]) + f64::from(player.movement[1]) / 32.0).clamp(0.0, 3.0);
        state["boxes"][at][0] = json!(x);
        state["boxes"][at][1] = json!(y);
    }
}

fn poses(state: &Value) -> Map<String, PoseV1> {
    ["first", "second"]
        .into_iter()
        .enumerate()
        .map(|(at, id)| {
            (
                id.into(),
                PoseV1 {
                    position: [
                        number(&state["boxes"][at][0]),
                        number(&state["boxes"][at][1]),
                        0.0,
                    ],
                    yaw: number(&state["turns"][at]),
                },
            )
        })
        .collect()
}

fn court(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        state = start();
    }
    if input.action("pause") {
        state["menu"] = json!(state["menu"] != true);
        state["index"] = json!(0);
        for source in &input.sources {
            if source.action == "pause" {
                state["opened"] = json!(source.player);
            }
        }
    } else if state["menu"] == true {
        let step = -f64::from(input.controls.movement[1]);
        if step.abs() > 0.5 && state["moved"] != true {
            state["index"] = json!(if step > 0.0 { 1 } else { 0 });
        }
        state["moved"] = json!(step.abs() > 0.5);
        if input.action("confirm") {
            if whole(&state["index"]) == 1 {
                state = start();
            }
            state["menu"] = json!(false);
        }
    } else if input.action("match") {
        let mut output = TickOutputV1::state(state.clone());
        output.request(CommandV1::SceneState(state))?;
        output.request(CommandV1::Transition("arena".into()))?;
        return Ok(output);
    } else {
        move_boxes(&mut state, &input);
        for (at, player) in input.players.iter().enumerate().take(2) {
            state["turns"][at] = json!(
                number(&state["turns"][at])
                    + f64::from(player.axes.get("turn").map_or(0.0, |axis| axis[0]))
            );
            if player.actions.iter().any(|action| action == "fire") {
                state["shots"][at] = json!(whole(&state["shots"][at]) + 1);
            }
            if player.held.contains("fire") {
                state["held"][at] = json!(whole(&state["held"][at]) + 1);
            }
        }
    }
    let mut contacts = state["contacts"].as_array().cloned().unwrap_or_default();
    for pointer in &input.pointers {
        let phase = match pointer.phase {
            PointerPhaseV1::Down => "down",
            PointerPhaseV1::Move => "move",
            PointerPhaseV1::Up => "up",
            PointerPhaseV1::Cancel => "cancel",
        };
        contacts.push(json!(format!("{phase} {}", pointer.id)));
        if contacts.len() > 8 {
            contacts.remove(0);
        }
    }
    state["contacts"] = json!(contacts);
    state["choice"] = json!(if whole(&state["index"]) == 1 {
        "Restart"
    } else {
        "Continue"
    });
    state["score"] = json!(format!(
        "Player 1: {}. Player 2: {}.",
        whole(&state["shots"][0]),
        whole(&state["shots"][1])
    ));
    state["devices"] = json!(format!(
        "{}, {}",
        input
            .player_status
            .first()
            .map(String::as_str)
            .unwrap_or("open"),
        input
            .player_status
            .get(1)
            .map(String::as_str)
            .unwrap_or("open")
    ));
    let mut output = TickOutputV1::state(state.clone());
    output.request(CommandV1::SceneState(state.clone()))?;
    output.request(CommandV1::Poses(poses(&state)))?;
    Ok(output)
}

fn arena(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        state = json!({"boxes":[[-1.5,1.0],[1.5,1.0]],"tags":[0,0],"left":600,"result":""});
    }
    if input.phase == PhaseV1::Step && whole(&state["left"]) > 0 {
        state["left"] = json!(whole(&state["left"]) - 1);
        move_boxes(&mut state, &input);
        let gap_x = (number(&state["boxes"][0][0]) - number(&state["boxes"][1][0])).abs();
        let gap_y = (number(&state["boxes"][0][1]) - number(&state["boxes"][1][1])).abs();
        if gap_x < 1.0 && gap_y < 1.0 {
            for (at, player) in input.players.iter().enumerate().take(2) {
                if player.actions.iter().any(|action| action == "fire") {
                    state["tags"][at] = json!(whole(&state["tags"][at]) + 1);
                }
            }
        }
    }
    state["result"] = json!(format!(
        "{} : {}",
        whole(&state["tags"][0]),
        whole(&state["tags"][1])
    ));
    let mut view = if input.phase == PhaseV1::Enter {
        json!({"taps":0,"tags":0,"flash":0,"title":"","screen":""})
    } else {
        input
            .view_state
            .clone()
            .unwrap_or_else(|| json!({"taps":0,"tags":0,"flash":0}))
    };
    for pointer in &input.pointers {
        if pointer.phase == PointerPhaseV1::Down {
            view["taps"] = json!(whole(&view["taps"]) + 1);
        }
    }
    let tags = whole(&state["tags"][0]) + whole(&state["tags"][1]);
    view["flash"] = json!(if tags > whole(&view["tags"]) {
        20
    } else {
        (whole(&view["flash"]) - 1).max(0)
    });
    view["tags"] = json!(tags);
    view["title"] = json!(if input.locale == "pt" {
        "Partida"
    } else {
        "Match"
    });
    view["screen"] = json!(format!(
        "{}x{}, player {}",
        input.viewport[0], input.viewport[1], input.local_player
    ));
    let center = if input.local_player > 0 {
        number(&state["boxes"][usize::from(input.local_player - 1)][0])
    } else {
        0.0
    };
    let distance = if input.viewport[1] > input.viewport[0] {
        10.0
    } else {
        6.0
    };
    let mut output = TickOutputV1::state(state.clone());
    output.request(CommandV1::SceneState(state.clone()))?;
    output.request(CommandV1::Poses(poses(&state)))?;
    output.request(CommandV1::ViewState(view))?;
    output.request(CommandV1::Camera([center, 1.6, distance, 0.0, 0.0]))?;
    Ok(output)
}

impl GameModuleV1 for Players {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        if input.scene == "arena" {
            arena(input, state.into_value())
        } else {
            court(input, state.into_value())
        }
    }
}

export_module!("fixture-players", state_version = 1, Players);
