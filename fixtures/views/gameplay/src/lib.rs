use rgine_module_api::{
    CommandV1, GameModuleV1, Map, ModuleErrorV1, PhaseV1, PoseV1, StateV1, TickInputV1,
    TickOutputV1, Value, export_module, json,
};

#[derive(Default)]
struct Views;

fn real(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

impl GameModuleV1 for Views {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = state.into_value();
        if state.get("x").is_none() {
            state["x"] = json!(0.0);
            state["z"] = json!(2.0);
            state["yaw"] = json!(0.0);
            state["walk"] = json!(0);
        }
        if input.phase != PhaseV1::Step {
            let data = input.data.as_deref().unwrap_or(&Value::Null);
            state["title"] = data["title"].clone();
            state["other"] = data["other"].clone();
        }
        let mut output = TickOutputV1::state(state.clone());
        if input.action("jump") {
            let other = state["other"].as_str().unwrap_or("two-views").to_owned();
            output.request(CommandV1::SceneState(state))?;
            output.request(CommandV1::Transition(other))?;
            return Ok(output);
        }
        let dx = f64::from(input.controls.movement[0]);
        let dz = -f64::from(input.controls.movement[1]);
        if dx != 0.0 || dz != 0.0 {
            state["x"] = json!((real(&state["x"]) + dx * 0.0625).clamp(-3.8, 3.8));
            state["z"] = json!((real(&state["z"]) + dz * 0.0625).clamp(-3.8, 3.8));
            state["yaw"] = json!(if dx.abs() > dz.abs() {
                if dx > 0.0 { 90.0 } else { -90.0 }
            } else if dz > 0.0 {
                180.0
            } else {
                0.0
            });
            state["walk"] = json!(state["walk"].as_i64().unwrap_or(0) + 1);
        }
        let x = real(&state["x"]);
        let z = real(&state["z"]);
        let yaw = real(&state["yaw"]);
        let eye = [x * 0.5, 4.2, 7.5 + z * 0.4, 0.0, -26.0];
        output = TickOutputV1::state(state.clone());
        output.request(CommandV1::SceneState(state.clone()))?;
        if state["other"] != "two-views" {
            output.request(CommandV1::Camera(eye))?;
            output.request(CommandV1::Pose {
                entity: "hero".into(),
                pose: PoseV1 {
                    position: [x, 0.03, z],
                    yaw,
                },
            })?;
        } else {
            let up = -eye[1];
            let back = z - eye[2];
            let depth = -0.4384 * up - 0.8988 * back;
            let scale = 1.2071 * f64::from(input.viewport[1]) / depth;
            let sx = (f64::from(input.viewport[0]) / 2.0 + (x - eye[0]) * scale).round() as i32;
            let sy = (f64::from(input.viewport[1]) / 2.0 - (0.8988 * up - 0.4384 * back) * scale)
                .round() as i32;
            let mut cameras = Map::new();
            cameras.insert("backdrop".into(), eye);
            output.request(CommandV1::Cameras(cameras))?;
            let walk = state["walk"].as_i64().unwrap_or(0);
            output.request(CommandV1::Sprites(vec![[
                (walk / 9 % 2 * 16) as i32,
                448,
                16,
                16,
                sx - 8,
                sy - 15,
            ]]))?;
        }
        Ok(output)
    }
}

export_module!("fixture-views", state_version = 1, Views);
