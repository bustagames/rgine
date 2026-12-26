mod cloudstep;

use rgine_module_api::{
    GameModuleV1, ModuleErrorV1, StateV1, TickInputV1, TickOutputV1, export_module,
};

#[derive(Default)]
struct Sample;

impl GameModuleV1 for Sample {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        gallery_sample_common::update(input, state, cloudstep::update, false)
    }
}

export_module!("gallery-cloudstep", state_version = 1, Sample);
