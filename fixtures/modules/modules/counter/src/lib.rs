use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, StateV1, TickInputV1, TickOutputV1, export_module,
    json,
};

#[derive(Default)]
struct Counter;

impl GameModuleV1 for Counter {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let before = state.whole("count").unwrap_or(0);
        let count = before + u64::from(input.action("increment"));
        let mut output = TickOutputV1::state(json!({"count": count}));
        let shown = before;
        let restored = input.saved || input.scene_state.as_ref()
            .and_then(|state| state.get("restored"))
            .and_then(|value| value.as_bool()).unwrap_or(false);
        output.request(CommandV1::SceneState(json!({"count":shown,"restored":restored})))?;
        if input.action("travel") {
            output.request(CommandV1::Transition("lab".into()))?;
        }
        if input.action("save") {
            output.request_checkpoint()?;
        }
        Ok(output)
    }
}

export_module!("counter", state_version = 1, Counter);
