use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, StateV1, TickInputV1, TickOutputV1, export_module,
};

#[derive(Default)]
struct Materials;

impl GameModuleV1 for Materials {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut output = TickOutputV1::state(state.into_value());
        if input.action("dive") {
            output.request(CommandV1::Transition("inside".into()))?;
        } else if input.action("rise") {
            output.request(CommandV1::Transition("outside".into()))?;
        }
        Ok(output)
    }
}

export_module!("fixture-materials", state_version = 1, Materials);
