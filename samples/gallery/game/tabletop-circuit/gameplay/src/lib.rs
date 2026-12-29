//! Tabletop Circuit: slot cars with one button each, for up to four people.
pub mod car;
pub mod game;
mod state;
pub mod tracks;

use game::{Game, Wishes};
use rgine_module_api::{
    CommandV1, GameModuleV1, LifecycleV1, ModuleErrorV1, PhaseV1, StateV1, TickInputV1,
    TickOutputV1, export_module, json,
};
use state::Field;

#[derive(Default)]
struct Sample;

impl GameModuleV1 for Sample {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut random = input.random.clone();
        let mut game = Game::read(state.as_value());
        let mut wishes = Wishes::default();
        if input.phase == PhaseV1::Enter {
            // Records of the other games pass through untouched.
            let shared = input.scene_state.as_ref().and_then(|v| v.get("saves"));
            let saves = shared.cloned().unwrap_or_else(|| json!({}));
            game.open(&input.scene, saves);
        } else if input.phase == PhaseV1::Step && input.lifecycle != Some(LifecycleV1::Suspend) {
            game.step(&input, &mut random, &mut wishes);
        }
        let leaves = wishes.go.is_some();
        let mut hud = json!({"saves":game.saves});
        let mut picture = Vec::new();
        if !leaves {
            hud = game.hud();
            let mut drawn = TickOutputV1::state(json!({}));
            game.draw(&input, &mut drawn)?;
            picture = drawn.into_parts().1;
        }
        let mut output = TickOutputV1::state(game.write());
        output.request(CommandV1::SceneState(hud))?;
        for command in picture {
            output.request(command)?;
        }
        if let Some(sound) = wishes.loudest() {
            output.request(CommandV1::Sound(sound.into()))?;
        }
        if wishes.save {
            output.request(CommandV1::CheckpointData(
                json!({"version":1, "games":game.saves}),
            ))?;
        }
        if let Some(scene) = wishes.go {
            output.request(CommandV1::Transition(scene))?;
        }
        Ok(output)
    }
}

export_module!("gallery-tabletop-circuit", state_version = 1, Sample);
