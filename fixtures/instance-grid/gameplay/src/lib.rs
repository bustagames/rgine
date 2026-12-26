use rgine_module_api::{
    CommandV1, GameModuleV1, LifecycleV1, Map, ModuleErrorV1, PhaseV1, PoseV1, PresentationCueV1,
    StateV1, TickInputV1, TickOutputV1, export_module, json, math,
};

#[derive(Default)]
struct Field;

impl GameModuleV1 for Field {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = if input.phase == PhaseV1::Enter {
            json!({"tick":0, "instanceCount":256, "frozen":false,
                "hideFirstRow":false, "hidden":{}})
        } else {
            state.into_value()
        };
        let mut pulse = false;
        if input.phase == PhaseV1::Step && input.lifecycle != Some(LifecycleV1::Suspend) {
            if input.action("freeze") {
                state["frozen"] = json!(state["frozen"] != true);
            }
            if input.action("hide_row") {
                state["hideFirstRow"] = json!(state["hideFirstRow"] != true);
            }
            if state["frozen"] != true {
                let tick = state["tick"].as_u64().unwrap_or(0) + 1;
                state["tick"] = json!(tick);
                pulse = tick % 15 == 1;
            }
        }
        let tick = state["tick"].as_u64().unwrap_or(0);
        let mut poses = Map::new();
        for i in 0..256 {
            let column = i % 16;
            let row = i / 16;
            let x = column as f64 * 1.1 - 8.25;
            let z = -4.0 - row as f64 * 1.1;
            let bob = math::sin(tick as f64 * 0.035 + i as f64 * 0.13) * 0.12;
            let yaw = ((tick * 2 + i * 17) % 360) as f64;
            let id = format!("instance-{i}");
            if i < 16 {
                state["hidden"][&id] = json!(state["hideFirstRow"] == true);
            }
            poses.insert(
                id,
                PoseV1 {
                    position: [x, bob, z],
                    yaw,
                },
            );
        }
        let mut output = TickOutputV1::state(state.clone());
        output.request(CommandV1::SceneState(state))?;
        output.request(CommandV1::Poses(poses))?;
        if pulse {
            output.request(CommandV1::Present(vec![PresentationCueV1 {
                text: "Field pulse".into(),
                ticks: 30,
            }]))?;
        }
        Ok(output)
    }
}

export_module!("fixture-instance-grid", state_version = 1, Field);
