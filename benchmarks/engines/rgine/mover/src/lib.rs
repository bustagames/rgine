//! Gameplay and camera for the shared benchmark workloads.
use rgine_module_api::{
    CommandV1, GameModuleV1, Map, ModuleErrorV1, PoseV1, StateV1, TickInputV1, TickOutputV1,
    export_module, json, math,
};

#[derive(Default)]
struct Mover;

impl GameModuleV1 for Mover {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let workload = input.data.as_ref().and_then(|data| data["workload"].as_str())
            .or_else(|| state.get("workload").and_then(|value| value.as_str())).unwrap_or("empty");
        let mut output = TickOutputV1::state(json!({"workload":workload}));
        output.request(CommandV1::Camera([0., 30., 45., 0., -(30.0_f64 / 45.).atan().to_degrees()]))?;
        // The ground is not movable.
        let count = input.entities.len() - 1;
        let columns = (count as f64).sqrt().ceil() as usize;
        let half = columns.saturating_sub(1) as f64 * 0.55;
        let mut poses = Map::new();
        if matches!(workload, "moving" | "native" | "physics") {
            for index in 0..count {
                let id = format!("m{index}");
                let pose = if workload == "physics" {
                    let Some(position) = input.physics.as_ref().and_then(|world| world["bodies"][&id]["position"].as_array()) else {
                        continue;
                    };
                    PoseV1 { position: std::array::from_fn(|axis| position[axis].as_f64().unwrap_or_default()), yaw:0. }
                } else {
                    let (column, row) = ((index % columns) as f64, (index / columns) as f64);
                    let bob = math::sin(input.tick as f64 * 0.035 + index as f64 * 0.13) * 0.12;
                    PoseV1 { position:[column * 1.1 - half, bob, half - row * 1.1],
                        yaw:((input.tick as usize * 2 + index * 17) % 360) as f64 }
                };
                poses.insert(id, pose);
            }
        }
        if !poses.is_empty() {
            output.request(CommandV1::Poses(poses))?;
        }
        Ok(output)
    }
}

export_module!("mover", state_version = 1, Mover);
