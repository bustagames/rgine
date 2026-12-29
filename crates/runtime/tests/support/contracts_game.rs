//! Rust gameplay for the small in-memory contract projects.
use rgine_module_api::*;
use rgine_runtime::LinkedModule;

#[path = "../../../../fixtures/animation/gameplay/src/lib.rs"]
mod animation;
#[path = "../../../../fixtures/contracts/gameplay/src/lib.rs"]
mod contracts;
#[path = "../../../../fixtures/physics/gameplay/src/lib.rs"]
mod physics;
#[path = "../../../../fixtures/players/gameplay/src/lib.rs"]
mod players;

#[derive(Default)]
struct Probe;

fn movement_probe(input: &TickInputV1) -> Value {
    let players: Vec<_> = input
        .players
        .iter()
        .zip(&input.player_status)
        .map(|(player, status)| {
            json!({"actions":player.actions,"movement":player.movement,
            "released":player.released,"status":status})
        })
        .collect();
    let pointers: Vec<_> = input
        .pointers
        .iter()
        .map(|pointer| {
            let phase = match pointer.phase {
                PointerPhaseV1::Down => "down",
                PointerPhaseV1::Move => "move",
                PointerPhaseV1::Up => "up",
                PointerPhaseV1::Cancel => "cancel",
            };
            json!({"id":pointer.id,"phase":phase})
        })
        .collect();
    let sources: Vec<_> = input
        .sources
        .iter()
        .map(|source| json!({"action":source.action,"device":source.device,"player":source.player}))
        .collect();
    json!({"all":input.controls.actions,"held":input.controls.held,
        "released":input.controls.released,"move":input.controls.movement,
        "steer":input.controls.axes.get("steer").map(|axis| axis[0]),
        "sources":sources,"players":players,"pointers":pointers})
}

fn retain(key: &str, asset: &str) -> CommandV1 {
    CommandV1::Retain {
        key: key.into(),
        asset: asset.into(),
        scenes: None,
        evictable: false,
    }
}

impl GameModuleV1 for Probe {
    fn update(&self, input: TickInputV1, saved: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = saved.into_value();
        let mut commands = Vec::new();
        if let Some(data) = &input.data {
            if let Some(mode) = data.get("probe") {
                state["probe"] = mode.clone();
            }
            if let Some(cameras) = data.get("poses") {
                state["poses"] = cameras.clone();
            }
            for key in ["fit", "volume", "rect"] {
                if let Some(value) = data.get(key) {
                    state[key] = value.clone();
                }
            }
            if let Some(ids) = data["highlight"].as_array() {
                commands.push(CommandV1::Highlight(
                    ids.iter()
                        .filter_map(|id| id.as_str().map(str::to_owned))
                        .collect(),
                ));
            }
            match data["invalid_draw"].as_str() {
                Some("camera") => commands.push(CommandV1::Camera([0., 1., 2., 0., 90.])),
                Some("pose") => commands.push(CommandV1::Pose {
                    entity: "cat".into(),
                    pose: PoseV1 {
                        position: [0.; 3],
                        yaw: 90.,
                    },
                }),
                Some("sprite") => commands.push(CommandV1::Sprites(vec![[0, 0, 1, 1, 0, 0]])),
                _ => {}
            }
        }
        match input.scene.as_str() {
            "full" | "grid" => {
                if input.phase == PhaseV1::Enter {
                    state["entered"] = json!(input.viewport);
                }
                for pointer in &input.pointers {
                    state["at"] = json!([pointer.x, pointer.y]);
                    state["sprite"] = json!(pointer.sprite);
                    state["ray"] = json!(pointer.ray.map(|ray| [ray.origin, ray.direction]));
                }
                if input.scene == "grid"
                    && let Some(camera) = state["fit"].as_str()
                {
                    let read = |key: &str| serde_json::from_value(state[key].clone()).ok();
                    commands.push(CommandV1::FitCamera {
                        camera: camera.into(),
                        fit: CameraFitV1 {
                            volume: read("volume"),
                            rect: serde_json::from_value(state["rect"].clone()).ok(),
                        },
                    });
                }
                if input.action("swap") {
                    commands.push(CommandV1::Transition("grid".into()));
                } else if input.phase == PhaseV1::Step
                    && input.tick > 1
                    && let Some(poses) = state["poses"].as_object()
                {
                    let camera = poses
                        .iter()
                        .filter_map(|(id, pose)| {
                            serde_json::from_value(pose.clone())
                                .ok()
                                .map(|pose| (id.clone(), pose))
                        })
                        .collect();
                    commands.push(CommandV1::Cameras(camera));
                }
            }
            "hall" if input.action("go") => commands.push(CommandV1::Transition("room".into())),
            "a" | "b" => {
                if input.action("load") {
                    let assets = if state["probe"] == "media" {
                        vec!["tile", "legacy", "uv"]
                    } else {
                        vec!["optional"]
                    };
                    commands.push(CommandV1::Stream(
                        assets.into_iter().map(str::to_owned).collect(),
                    ));
                }
                if input.action("drop") {
                    commands.push(CommandV1::Stream(Vec::new()));
                }
                if input.action("keep") {
                    commands.push(retain("music", "optional"));
                    commands.push(retain("extra", "shared"));
                }
                if input.action("broken") {
                    commands.push(CommandV1::Release("music".into()));
                    commands.push(CommandV1::Stream(vec!["broken".into()]));
                }
                if input.action("both") {
                    commands.push(CommandV1::Release("music".into()));
                    commands.push(retain("music", "base"));
                }
                if input.action("bad") {
                    commands.push(retain("leak", "destination"));
                }
                if input.action("clear") {
                    commands.push(CommandV1::Release("music".into()));
                    commands.push(CommandV1::Release("extra".into()));
                }
                if input.action("next") {
                    commands.push(CommandV1::Transition(
                        if input.scene == "a" { "b" } else { "a" }.into(),
                    ));
                }
            }
            "room" if state["probe"] == "players" => {
                state = movement_probe(&input);
                state["probe"] = json!("players");
            }
            "room" if state["probe"] == "parameters" => {
                let seen = state["seen"].as_u64().unwrap_or(0);
                state = json!({"probe":"parameters", "level":state["level"],
                    "seen":seen + input.parameters.len() as u64});
                if let Some(level) = input.parameters.get("level") {
                    state["level"] = json!(level);
                }
            }
            "room" if state["probe"] == "view" || state["probe"] == "fail-view" => {
                state["n"] = json!(input.tick);
                if state["probe"] == "fail-view" && input.tick == 2 {
                    return Err(ModuleErrorV1::new("view", "view computation failed"));
                }
                commands.push(CommandV1::ViewState(
                    json!({"seen":99,"viewport":input.viewport,
                    "locale":input.locale,"local_player":input.local_player}),
                ));
            }
            "services" => {
                if input.phase == PhaseV1::Enter {
                    state = json!({"credits":0,"adClaims":0});
                }
                if input.action("service_request") || input.action("review_request") {
                    let capability = if input.action("service_request") {
                        "rewarded_ads"
                    } else {
                        "review_prompts"
                    };
                    commands.push(CommandV1::Service(ServiceRequestV1 {
                        capability: capability.into(),
                        attempt: "reward-1".into(),
                    }));
                }
                if input
                    .services
                    .iter()
                    .any(|result| result.status == "confirmed")
                {
                    state["credits"] = json!(40);
                    state["adClaims"] = json!(1);
                    commands.push(CommandV1::CheckpointData(
                        json!({"games":{"market":{"credits":40}}}),
                    ));
                }
                if input.action("upgrade") {
                    commands.push(CommandV1::Sound("missing".into()));
                }
            }
            _ => {}
        }
        let mut output = TickOutputV1::state(state.clone());
        output.request(CommandV1::SceneState(state))?;
        for command in commands {
            output.request(command)?;
        }
        Ok(output)
    }
}

export_module!("contract-test", state_version = 1, Probe);

static LINKED: [LinkedModule; 5] = [
    LinkedModule {
        module: &MODULE,
        source: "test",
    },
    LinkedModule {
        module: &animation::MODULE,
        source: "test",
    },
    LinkedModule {
        module: &contracts::MODULE,
        source: "test",
    },
    LinkedModule {
        module: &physics::MODULE,
        source: "test",
    },
    LinkedModule {
        module: &players::MODULE,
        source: "test",
    },
];

#[unsafe(no_mangle)]
fn rgine_game_modules() -> &'static [LinkedModule] {
    &LINKED
}
