use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, PoseV1, StateV1, TickInputV1, TickOutputV1,
    export_module, json,
};

#[derive(Default)]
struct Lod;

impl GameModuleV1 for Lod {
    fn update(&self, input: TickInputV1, _state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let z = [0.0, 8.0, 24.0][input.tick as usize % 3];
        let state = json!({"eyeZ": z});
        let mut output = TickOutputV1::state(state.clone());
        output.request(CommandV1::SceneState(state))?;
        output.request(CommandV1::Camera([0.0, 0.0, z, 0.0, 0.0]))?;
        output.request(CommandV1::Pose {
            entity: "near".into(),
            pose: PoseV1 {
                position: [-1.0, 0.0, -4.0],
                yaw: 0.0,
            },
        })?;
        Ok(output)
    }
}

export_module!("fixture-lod", state_version = 1, Lod);
