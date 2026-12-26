use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, PoseV1, StateV1, TickInputV1, TickOutputV1,
    Value, export_module, json,
};

#[derive(Default)]
struct Memory;

impl GameModuleV1 for Memory {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = state.into_value();
        if input.phase == PhaseV1::Enter {
            let rooms = state["rooms"].as_u64().unwrap_or(0) + 1;
            let next = input.data.as_deref().unwrap_or(&Value::Null)["next"].clone();
            state = json!({"next":next, "left":30, "rooms":rooms});
        }
        let mut output = TickOutputV1::state(state.clone());
        if input.phase != PhaseV1::Step {
            output.request(CommandV1::SceneState(state))?;
            return Ok(output);
        }
        if input.action("knot") {
            return Err(ModuleErrorV1::new("cycle", "injected cyclic allocation"));
        }
        let left = state["left"].as_i64().unwrap_or(0) - 1;
        state["left"] = json!(left);
        let turn = left as f64 * 0.1;
        output = TickOutputV1::state(state.clone());
        output.request(CommandV1::SceneState(state.clone()))?;
        for (entity, x, yaw) in [("left", -1.5, turn), ("right", 1.5, -turn)] {
            output.request(CommandV1::Pose {
                entity: entity.into(),
                pose: PoseV1 {
                    position: [x, 0.0, -1.0],
                    yaw,
                },
            })?;
        }
        if left == 20 {
            output.request(CommandV1::Sound("chime".into()))?;
        }
        if left == 15 {
            match state["next"].as_str() {
                Some("south") => output.request(CommandV1::Retain {
                    key: "banner".into(),
                    asset: "banner".into(),
                    scenes: Some(1),
                    evictable: false,
                })?,
                Some("vault") => output.request(CommandV1::Retain {
                    key: "map".into(),
                    asset: "map".into(),
                    scenes: None,
                    evictable: true,
                })?,
                _ => {}
            }
        }
        if left == 0 {
            output.request(CommandV1::Transition(
                state["next"].as_str().unwrap_or("north").into(),
            ))?;
        }
        Ok(output)
    }
}

export_module!("fixture-memory", state_version = 1, Memory);
