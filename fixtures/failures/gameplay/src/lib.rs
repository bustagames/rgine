use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, ParticleBurstV1, PhaseV1, StateV1, TickInputV1, TickOutputV1,
    export_module, json,
};

#[derive(Default)]
struct Failures;

impl GameModuleV1 for Failures {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = if input.phase == PhaseV1::Enter {
            json!({"ticks":0, "saved":0, "stuck":false})
        } else {
            state.into_value()
        };
        if let Some(saved) = input.saved_checkpoint.as_deref() {
            if let Some(value) = saved["value"].as_u64() {
                state["saved"] = json!(value);
            }
        }
        if input.phase == PhaseV1::Step {
            if input.action("1") {
                return Err(ModuleErrorV1::new("injected", "injected failure"));
            }
            if state["stuck"] == true {
                return Err(ModuleErrorV1::new("stuck", "failure on every tick"));
            }
            if input.action("2") {
                state["stuck"] = json!(true);
            }
            if input.action("3") {
                return Err(ModuleErrorV1::new("field", "missing field tikcs"));
            }
            state["ticks"] = json!(state["ticks"].as_u64().unwrap_or(0) + 1);
        }
        let mut output = TickOutputV1::state(state.clone());
        output.request(CommandV1::SceneState(state.clone()))?;
        if input.phase == PhaseV1::Step {
            if input.action("4") {
                output.request(CommandV1::Sound("tone".into()))?;
            }
            if input.action("5") {
                output.request(CommandV1::EmitParticles(vec![ParticleBurstV1 {
                    emitter: "puff".into(), position: [40., 24.], count: 6,
                }]))?;
            }
            if input.action("6") {
                let saved = state["saved"].as_u64().unwrap_or(0) + 1;
                state["saved"] = json!(saved);
                output = TickOutputV1::state(state.clone());
                output.request(CommandV1::SceneState(state))?;
                output.request(CommandV1::CheckpointData(json!({"value":saved})))?;
            }
            if input.action("7") {
                output.request(CommandV1::Log("printed line".into()))?;
            }
        }
        Ok(output)
    }
}

export_module!("fixture-failures", state_version = 1, Failures);
