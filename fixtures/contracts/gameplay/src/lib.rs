use rgine_module_api::{
    CommandV1, GameModuleV1, LifecycleV1, ModuleErrorV1, PhaseV1, PointerPhaseV1, StateV1,
    TickInputV1, TickOutputV1, Value, export_module, json,
};

#[derive(Default)]
struct Contracts;

fn whole(value: &Value) -> i64 {
    value.as_i64().unwrap_or(0)
}

fn output(state: Value, commands: Vec<CommandV1>) -> Result<TickOutputV1, ModuleErrorV1> {
    let mut out = TickOutputV1::state(state.clone());
    out.request(CommandV1::SceneState(state))?;
    for command in commands {
        out.request(command)?;
    }
    Ok(out)
}

fn bank(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        state = json!({"last":input.calendar,"pending":0,"credits":0,"claims":0});
    }
    if input.phase != PhaseV1::Step {
        let data = input.data.as_deref().unwrap_or(&Value::Null);
        state["capacity"] = json!(
            (whole(&data["baseHours"]) + whole(&data["level"]) * whole(&data["hoursPerLevel"]))
                * 3600
        );
        state["rate"] = data["creditsPerSecond"].clone();
        return output(state, vec![]);
    }
    if input.lifecycle == Some(LifecycleV1::Suspend) {
        state["last"] = json!(input.calendar.max(whole(&state["last"])));
    }
    if input.lifecycle == Some(LifecycleV1::Resume) {
        let elapsed = (input.calendar - whole(&state["last"])).max(0);
        state["pending"] =
            json!((whole(&state["pending"]) + elapsed).min(whole(&state["capacity"])));
        state["last"] = json!(input.calendar.max(whole(&state["last"])));
    }
    if input.action("claim") && whole(&state["pending"]) > 0 {
        state["credits"] =
            json!(whole(&state["credits"]) + whole(&state["pending"]) * whole(&state["rate"]));
        state["pending"] = json!(0);
        state["claims"] = json!(whole(&state["claims"]) + 1);
    }
    output(state, vec![])
}

fn board(input: TickInputV1, mut state: Value) -> Result<TickOutputV1, ModuleErrorV1> {
    if input.phase == PhaseV1::Enter {
        state = json!({"captured":-1,"column":-1,"seed":input.seed});
    }
    if input.phase != PhaseV1::Step {
        state["board"] = input.data.as_deref().unwrap_or(&Value::Null).clone();
        let columns = whole(&state["board"]["columns"]);
        let rows = whole(&state["board"]["rows"]);
        if columns <= 0 || rows <= 0 {
            return Err(ModuleErrorV1::new("board", "Invalid board size"));
        }
        state["column"] = json!(whole(&state["column"]).min(columns - 1));
    }
    let mut commands = Vec::new();
    let mut sound = false;
    if input.action("ArrowLeft") {
        state["column"] = json!((whole(&state["column"]) - 1).max(0));
        sound = true;
    }
    if input.action("bank") {
        return output(state, vec![CommandV1::Transition("bank".into())]);
    }
    if input.action("bad_transition") {
        return output(state, vec![CommandV1::Transition("absent".into())]);
    }
    let [top, right, bottom, left] = input.viewport_insets.map(i64::from);
    let width = i64::from(input.viewport[0]) - left - right;
    let height = i64::from(input.viewport[1]) - top - bottom;
    let size =
        (width / whole(&state["board"]["columns"])).min(height / whole(&state["board"]["rows"]));
    if size <= 0 {
        return Err(ModuleErrorV1::new("board", "Board cannot fit"));
    }
    for pointer in &input.pointers {
        if pointer.phase == PointerPhaseV1::Down && whole(&state["captured"]) == -1 {
            state["captured"] = json!(pointer.id);
        } else if whole(&state["captured"]) == i64::from(pointer.id) {
            if pointer.phase == PointerPhaseV1::Up {
                let x = ((f64::from(pointer.x) - left as f64) / size as f64).floor() as i64;
                let y = ((f64::from(pointer.y) - top as f64) / size as f64).floor() as i64;
                if x >= 0
                    && x < whole(&state["board"]["columns"])
                    && y >= 0
                    && y + whole(&state["board"]["length"]) <= whole(&state["board"]["rows"])
                {
                    state["column"] = json!(x);
                    sound = true;
                }
                state["captured"] = json!(-1);
            } else if pointer.phase == PointerPhaseV1::Cancel {
                state["captured"] = json!(-1);
            }
        }
    }
    state["centerX"] = json!(left + whole(&state["column"]) * size + size / 2);
    if input.action("p") && !sound {
        commands.push(CommandV1::SpatialSound {
            asset: "spatial-tone".into(),
            position: [2.0, 0.0, -1.0],
        });
    }
    if sound {
        commands.push(CommandV1::Sound("click".into()));
    }
    output(state, commands)
}

impl GameModuleV1 for Contracts {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        if input.scene == "bank" {
            bank(input, state.into_value())
        } else {
            board(input, state.into_value())
        }
    }
}

export_module!("fixture-contracts", state_version = 1, Contracts);
