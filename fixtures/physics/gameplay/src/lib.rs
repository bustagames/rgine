use rgine_module_api::{
    CommandV1, GameModuleV1, LifecycleV1, Map, ModuleErrorV1, PhaseV1, PhysicsCommandV1,
    PhysicsOpV1, StateV1, TickInputV1, TickOutputV1, Value, export_module, json,
};

#[derive(Default)]
struct Physics;

fn events(sim: &Value) -> Vec<&Value> {
    sim["events"]
        .as_array()
        .map(|events| events.iter().collect())
        .unwrap_or_default()
}

fn includes(event: &Value, id: &str) -> bool {
    event["bodies"]
        .as_array()
        .is_some_and(|bodies| bodies.iter().any(|body| body == id))
}

fn output(state: Value, commands: Vec<CommandV1>) -> Result<TickOutputV1, ModuleErrorV1> {
    let mut out = TickOutputV1::state(state.clone());
    out.request(CommandV1::SceneState(state))?;
    for command in commands {
        out.request(command)?;
    }
    Ok(out)
}

impl GameModuleV1 for Physics {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = state.into_value();
        let sim = input.physics.as_deref().unwrap_or(&Value::Null);
        if input.scene == "drop" {
            if input.phase == PhaseV1::Enter {
                state["landed"] = json!(false);
            }
            for hit in events(sim) {
                if hit["kind"] == "contact_started" && includes(hit, "floor") {
                    state["landed"] =
                        json!(sim["bodies"]["ball"]["position"][1].as_f64().unwrap_or(1.0) < 0.6);
                }
            }
            return output(state, vec![]);
        }
        if input.phase == PhaseV1::Enter {
            state = json!({"entries":0,"restored":null});
        }
        if let Some(saved) = input.saved_checkpoint.as_deref() {
            if saved["version"] != 1 || saved["physics"].is_null() {
                return Err(ModuleErrorV1::new("save", "Invalid physics fixture save"));
            }
            state["entries"] = saved["entries"].clone();
            state["restored"] = saved["physics"]["tick"].clone();
            return output(
                state,
                vec![CommandV1::RestorePhysics(saved["physics"].clone())],
            );
        }
        if let Some(speed) = input.data.as_ref().and_then(|data| data["speed"].as_f64()) {
            state["speed"] = json!(speed);
        }
        if input.phase != PhaseV1::Step
            || input.lifecycle == Some(LifecycleV1::Suspend)
            || input.physics.is_none()
        {
            return output(state, vec![]);
        }
        for hit in events(sim) {
            if hit["kind"] == "sensor_entered" && includes(hit, "zone") {
                state["entries"] = json!(state["entries"].as_u64().unwrap_or(0) + 1);
            }
            if hit["kind"] == "sensor_exited" && state["entries"] == 1 {
                return output(state, vec![CommandV1::Transition("drop".into())]);
            }
        }
        let mut commands = Map::from([(
            "actor".into(),
            PhysicsCommandV1 {
                op: PhysicsOpV1::Move,
                vector: vec![state["speed"].as_f64().unwrap_or(0.25), 0.0],
            },
        )]);
        if input.action("invalid") {
            commands.insert(
                "zone".into(),
                PhysicsCommandV1 {
                    op: PhysicsOpV1::Impulse,
                    vector: vec![1.0, 0.0],
                },
            );
        }
        let mut requests = vec![CommandV1::Physics(commands)];
        if input.action("save") {
            requests.push(CommandV1::SavePhysics);
            requests.push(CommandV1::CheckpointData(
                json!({"version":1,"entries":state["entries"]}),
            ));
        }
        output(state, requests)
    }
}

export_module!("fixture-physics", state_version = 1, Physics);
