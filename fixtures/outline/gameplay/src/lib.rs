use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, StateV1, TickInputV1, TickOutputV1, export_module,
    json,
};

#[derive(Default)]
struct Outline;

impl GameModuleV1 for Outline {
    fn update(&self, input: TickInputV1, _state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let turn = input.tick % 4;
        let state = json!({"turn": turn});
        let mut output = TickOutputV1::state(state.clone());
        output.request(CommandV1::SceneState(state))?;
        output.request(CommandV1::Camera([0.0; 5]))?;
        let ids = match turn {
            1 => vec!["crate".into()],
            2 => vec!["panel".into()],
            3 => vec!["crate".into(), "panel".into()],
            _ => Vec::new(),
        };
        output.request(CommandV1::Highlight(ids))?;
        Ok(output)
    }
}

export_module!("fixture-outline", state_version = 1, Outline);
