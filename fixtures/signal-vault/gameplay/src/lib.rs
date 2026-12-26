use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, PoseV1, StateV1, TickInputV1, TickOutputV1,
    Value, export_module, json,
};

#[derive(Default)]
struct Vault;

fn count(value: &Value) -> u64 {
    value.as_u64().unwrap_or(0)
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

fn finish(state: Value, commands: Vec<CommandV1>) -> Result<TickOutputV1, ModuleErrorV1> {
    let mut output = TickOutputV1::state(state.clone());
    output.request(CommandV1::SceneState(state))?;
    for command in commands {
        output.request(command)?;
    }
    Ok(output)
}

impl GameModuleV1 for Vault {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = state.into_value();
        if input.scene == "vault-title" || input.scene == "vault-complete" {
            let to = if input.scene == "vault-title" && input.action("start") {
                Some("vault")
            } else if input.scene == "vault-complete"
                && (input.action("start") || input.action("restart"))
            {
                Some("vault-title")
            } else {
                None
            };
            let commands = to
                .map(|id| vec![CommandV1::Transition(id.into())])
                .unwrap_or_default();
            return finish(json!({}), commands);
        }
        if input.phase == PhaseV1::Enter {
            state = json!({"keys":[], "inventory":"0 / 2", "gateTicks":0,
                "opening":false, "focus":"", "status":"Find the pilot key, then the relay key."});
        }
        if input.phase != PhaseV1::Step {
            state["gate"] = input.data.as_deref().unwrap_or(&Value::Null)["gate"].clone();
        }
        let gate = state["gate"].clone();
        let mut commands = Vec::new();
        if input.phase == PhaseV1::Step
            && input.lifecycle != Some(rgine_module_api::LifecycleV1::Suspend)
        {
            if input.action("restart") {
                return finish(json!({}), vec![CommandV1::Transition("vault-title".into())]);
            }
            if state["opening"] == true && count(&state["gateTicks"]) < count(&gate["ticks"]) {
                state["gateTicks"] = json!(count(&state["gateTicks"]) + 1);
                if state["gateTicks"] == gate["ticks"] {
                    commands.push(CommandV1::Active {
                        entity: gate["id"].as_str().unwrap_or_default().into(),
                        active: false,
                    });
                    state["status"] = json!("Gate clear. Reach the relay.");
                }
            }
            state["focus"] = json!("");
            if let Some(target) = input.target.as_deref() {
                let label = input
                    .target_properties
                    .as_ref()
                    .and_then(|p| p.get("label"))
                    .and_then(Value::as_str);
                if let Some(label) = label {
                    state["focus"] = json!(label);
                    if input.action("interact") {
                        let mut keys = state["keys"].as_array().cloned().unwrap_or_default();
                        match target {
                            "pilot-key" => {
                                keys.push(json!(target));
                                commands.push(CommandV1::Active {
                                    entity: target.into(),
                                    active: false,
                                });
                                state["focus"] = json!("");
                                state["status"] = json!("Pilot key taken. Find the relay key.");
                            }
                            "relay-key" if keys.iter().any(|key| key == "pilot-key") => {
                                keys.push(json!(target));
                                commands.push(CommandV1::Active {
                                    entity: target.into(),
                                    active: false,
                                });
                                state["focus"] = json!("");
                                state["status"] = json!("Both keys ready. Unlock the gate.");
                            }
                            "relay-key" => state["status"] = json!("Take the pilot key first."),
                            "relay" if state["gateTicks"] == gate["ticks"] => {
                                return finish(
                                    state,
                                    vec![CommandV1::Transition("vault-complete".into())],
                                );
                            }
                            _ if target == gate["id"].as_str().unwrap_or_default()
                                && state["opening"] != true =>
                            {
                                if keys.len() == 2 {
                                    state["opening"] = json!(true);
                                    state["status"] = json!("Gate lifting.");
                                } else {
                                    state["status"] = json!("The gate requires both keys.");
                                }
                            }
                            _ => {}
                        }
                        state["inventory"] = json!(format!("{} / 2", keys.len()));
                        state["keys"] = json!(keys);
                    }
                }
            }
        }
        let center = &gate["center"];
        let lift = number(&gate["travel"]) * count(&state["gateTicks"]) as f64
            / count(&gate["ticks"]).max(1) as f64;
        commands.push(CommandV1::Pose {
            entity: gate["visual_id"].as_str().unwrap_or("gate-panel").into(),
            pose: PoseV1 {
                position: [
                    number(&center[0]),
                    number(&center[1]) + lift,
                    number(&center[2]),
                ],
                yaw: 0.0,
            },
        });
        finish(state, commands)
    }
}

export_module!("fixture-signal-vault", state_version = 1, Vault);
