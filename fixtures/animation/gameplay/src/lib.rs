use rgine_module_api::{
    ClipPlayV1, CommandV1, GameModuleV1, ModuleErrorV1, StateV1, TickInputV1, TickOutputV1,
    export_module,
};

#[derive(Default)]
struct Animation;

impl GameModuleV1 for Animation {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = state.into_value();
        if let Some(clip) = input
            .data
            .as_ref()
            .and_then(|data| data["wave_clip"].as_str())
        {
            state["wave_clip"] = rgine_module_api::json!(clip);
        }
        let clip = if input.action("lean") {
            Some("lean")
        } else if input.action("wave") {
            Some(state["wave_clip"].as_str().unwrap_or("default"))
        } else {
            None
        };
        let mut output = TickOutputV1::state(state.clone());
        if let Some(clip) = clip {
            output.request(CommandV1::Animation {
                entity: "flag".into(),
                play: ClipPlayV1 {
                    clip: clip.into(),
                    blend_ticks: 10,
                    start_tick: 0,
                    restart: false,
                },
            })?;
        }
        Ok(output)
    }
}

export_module!("fixture-animation", state_version = 1, Animation);
