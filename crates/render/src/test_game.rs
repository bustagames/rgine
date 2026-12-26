//! One linked Rust game for engine-owned rendering probes.
use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, ModuleV1, ParticleBurstV1, StateV1, TickInputV1,
    TickOutputV1, json,
};
use rgine_runtime::LinkedModule;

#[path = "../../../fixtures/materials/gameplay/src/lib.rs"]
mod material_fixture;

struct RenderTest;

impl GameModuleV1 for RenderTest {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut previous = state.into_value();
        if let Some(data) = &input.data {
            previous["data"] = (**data).clone();
        }
        let mut output = TickOutputV1::state(previous.clone());
        let data = &previous["data"];
        match data["probe"].as_str() {
            Some("hud-image") => {
                output.request(CommandV1::SceneState(json!({"half":0.5,
                    "words":[{"text":"MM","color":"#00ff00"},{"text":"MM","color":"#0000ff"}]})))?;
            }
            Some("hidden-light") => {
                output.request(CommandV1::SceneState(json!({"hidden":{"lamp":true}})))?;
            }
            Some("outline") => {
                output.request(CommandV1::Camera([0.; 5]))?;
                let ids = data["highlight"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| id.as_str().map(str::to_owned))
                    .collect();
                output.request(CommandV1::Highlight(ids))?;
            }
            Some("visibility") => {
                let was_shown = previous["shown"].as_bool().unwrap_or(true);
                let shown = if input.action("toggle") {
                    !was_shown
                } else {
                    was_shown
                };
                let mut next = previous.clone();
                next["shown"] = json!(shown);
                output = TickOutputV1::state(next);
                output.request(CommandV1::Active {
                    entity: "crate".into(),
                    active: shown,
                })?;
            }
            Some("camera-composition") => {
                if let Some(destination) = ["a", "b"].into_iter().find(|id| input.action(id)) {
                    output.request(CommandV1::Transition(destination.into()))?;
                } else {
                    output.request(CommandV1::Sprites(vec![[0, 0, 8, 8, 4, 4]]))?;
                }
            }
            Some("sprite-light") => {
                output.request(CommandV1::Sprites(vec![[0, 0, 16, 16, 110, 0]]))?;
                output.request(CommandV1::TilemapOffset(if input.action("scroll") {
                    [40, 0]
                } else {
                    [0, 0]
                }))?;
            }
            Some("particles") => {
                output.request(CommandV1::Sprites(vec![[0, 0, 8, 8, 8, 8]]))?;
                if input.action("burst") {
                    output.request(CommandV1::EmitParticles(vec![
                        ParticleBurstV1 {
                            emitter: "lit".into(),
                            position: [8., 8.],
                            count: 1,
                        },
                        ParticleBurstV1 {
                            emitter: "unlit".into(),
                            position: [14.5, 8.],
                            count: 1,
                        },
                    ]))?;
                }
            }
            _ => {}
        }
        Ok(output)
    }
}

static MODULE: ModuleV1 = ModuleV1 {
    id: "render-test",
    state_version: 1,
    create: || Box::new(RenderTest),
};
static LINKED: [LinkedModule; 2] = [
    LinkedModule {
        module: &MODULE,
        source: "test",
    },
    LinkedModule {
        module: &material_fixture::MODULE,
        source: "test",
    },
];

#[unsafe(no_mangle)]
fn rgine_game_modules() -> &'static [LinkedModule] {
    &LINKED
}
