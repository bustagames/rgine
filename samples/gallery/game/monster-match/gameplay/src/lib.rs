//! Monster Match: swap two neighbours to line up three monsters.
mod board;
mod draw;
mod game;

use game::Game;
use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, StateV1, TickInputV1, TickOutputV1, Value,
    export_module, json,
};

#[derive(Default)]
struct Sample;

impl GameModuleV1 for Sample {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut random = input.random.clone();
        let mut game = Game::load(state.as_value());
        if input.phase == PhaseV1::Enter {
            let saves = input
                .scene_state
                .as_ref()
                .and_then(|value| value.get("saves"))
                .cloned()
                .unwrap_or_else(|| json!({}));
            let data = input.data.as_deref().unwrap_or(&Value::Null);
            game = Game::open(saves, data["levels"].clone(), &mut random);
        } else if input.phase == PhaseV1::Reload
            && let Some(data) = &input.data
        {
            game.levels = data["levels"].clone();
        }

        if input.action("Escape") {
            let mut output = TickOutputV1::state(json!({}));
            output.request(CommandV1::SceneState(json!({"saves": game.saves})))?;
            output.request(CommandV1::Transition("menu".into()))?;
            return Ok(output);
        }

        let layout = draw::Layout::new(input.viewport, input.viewport_insets);
        if input.phase == PhaseV1::Step {
            game.step(&input, &layout, &mut random);
        }
        let mut output = TickOutputV1::state(game.save());
        output.request(CommandV1::SceneState(game.hud()))?;
        output.request(CommandV1::DrawSprites(draw::sprites(&game, &layout)))?;
        if let Some(sound) = game.sound.take() {
            output.request(CommandV1::Sound(sound))?;
        }
        if game.record {
            output.request(CommandV1::CheckpointData(
                json!({"version": 1, "games": game.saves}),
            ))?;
        }
        Ok(output)
    }
}

export_module!("gallery-monster-match", state_version = 1, Sample);
