use rgine_module_api::{
    CommandV1, GameModuleV1, LifecycleV1, Map, MaterialParamV1, ModuleErrorV1, PhaseV1, PoseV1,
    StateV1, TickInputV1, TickOutputV1, Value, export_module, json,
};

mod wildlife;

#[derive(Default)]
struct Meadow;

impl GameModuleV1 for Meadow {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let saves = if input.phase == PhaseV1::Enter {
            input
                .scene_state
                .as_ref()
                .and_then(|scene| scene.get("saves"))
                .cloned()
                .or_else(|| state.get("saves").cloned())
        } else {
            state.get("saves").cloned()
        }
        .unwrap_or_else(|| json!({}));
        if input.action("Escape") {
            let mut output = TickOutputV1::state(json!({"saves":saves}));
            output.request(CommandV1::SceneState(json!({"saves":saves})))?;
            output.request(CommandV1::Transition("menu".into()))?;
            return Ok(output);
        }

        let mut visited = state
            .get("visited")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut notice = state
            .get("notice")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if input.phase == PhaseV1::Enter {
            visited = false;
            notice = "Follow the meadow path to the waterfall overlook".into();
        } else if input.phase == PhaseV1::Reload {
            notice = "The afternoon light settles over the water".into();
        }
        let here = input.view_origin.map(f64::from);
        let mut distance = state.number("distance").unwrap_or(0.);
        let mut step = false;
        if input.phase != PhaseV1::Step || state.get("last").is_none() {
            distance = 0.;
        } else if let Some(last) = state.get("last").and_then(Value::as_array) {
            let x = last.first().and_then(Value::as_f64).unwrap_or(here[0]);
            let z = last.get(2).and_then(Value::as_f64).unwrap_or(here[2]);
            let dx = here[0] - x;
            let dz = here[2] - z;
            distance += (dx * dx + dz * dz).sqrt();
            if distance >= 1.12 {
                distance -= 1.12;
                step = true;
            }
        }
        let at_overlook = input.target.as_deref() == Some("overlook");
        if at_overlook && !visited {
            visited = true;
            notice = "Water moves through the whole valley".into();
        }

        let fresh = input.phase != PhaseV1::Step
            || state.get("wildlife").is_none()
            || input.lifecycle == Some(LifecycleV1::Resume);
        let old = state
            .get("wildlife")
            .filter(|_| input.phase == PhaseV1::Step);
        let mut life = wildlife::Wildlife::load(old);
        let scene = life.advance(input.tick, here, step, fresh, &mut input.random.clone());

        let shown = json!({"saves":saves,"visited":visited,"notice":notice,
            "distance":distance,"last":here,"atOverlook":at_overlook});
        let mut kept = shown.clone();
        kept["wildlife"] = life.save();
        let mut output = TickOutputV1::state(kept);
        output.request(CommandV1::SceneState(shown))?;
        // A hidden page plays nothing, and resuming starts the sounds again.
        if input.phase == PhaseV1::Step && input.lifecycle != Some(LifecycleV1::Suspend) {
            match scene.sound {
                Some(wildlife::Cue::Step) => {
                    output.request(CommandV1::Sound("grass-step".into()))?
                }
                Some(wildlife::Cue::At(asset, position)) => {
                    output.request(CommandV1::SpatialSound {
                        asset: asset.into(),
                        position,
                    })?;
                }
                None => {}
            }
        }
        for (entity, index) in scene.frames {
            output.request(CommandV1::Frame { entity, index })?;
        }
        let mut poses = scene.poses;
        if input.scene == "meadow-pilot" {
            let half_cycle = (input.tick % 120) as f64 / 60.;
            let pulse = 1. - (half_cycle - 1.).abs();
            poses.insert(
                "pilot-signal".into(),
                PoseV1 {
                    position: [0., 0.42 + 0.18 * pulse, 1.1],
                    yaw: (input.tick % 240) as f64 * 1.5,
                },
            );
            output.request(CommandV1::MaterialParams {
                entity: "pilot-signal".into(),
                params: Map::from([("pulse".into(), MaterialParamV1::Number(pulse as f32))]),
            })?;
        }
        output.request(CommandV1::Poses(poses))?;
        Ok(output)
    }
}

export_module!("gallery-meadow", state_version = 1, Meadow);

#[cfg(test)]
mod tests {
    use super::*;
    use rgine_module_api::{ControlsV1, RandomV1};
    use std::sync::Arc;

    fn input(phase: PhaseV1) -> TickInputV1 {
        TickInputV1 {
            tick: 0,
            seed: 0,
            phase,
            scene: "meadow".into(),
            viewport: [1280, 720],
            viewport_insets: [0; 4],
            view_origin: [0., 1., 0.],
            view_direction: [0., 0., -1.],
            target: None,
            target_properties: None,
            calendar: 0,
            lifecycle: None,
            touch: false,
            pointers: vec![],
            services: vec![],
            fired_timers: vec![],
            ready_asset_batches: vec![],
            data: None,
            controls: ControlsV1::default(),
            players: vec![],
            player_status: vec![],
            sources: vec![],
            locale: "en".into(),
            local_player: 0,
            view_state: None,
            entities: Arc::from([]),
            saved: false,
            saved_checkpoint: None,
            parameters: Map::new(),
            physics: None,
            animations: None,
            modules: Arc::new(Map::new()),
            scene_state: Some(json!({"saves":{"sunwake":{"version":2}}})),
            poses: None,
            random: RandomV1::new(0),
        }
    }

    #[test]
    fn walk_arrive_and_return() {
        let game = Meadow;
        let (entered, commands) = game
            .update(input(PhaseV1::Enter), StateV1::default())
            .unwrap()
            .into_parts();
        assert_eq!(entered.get("visited"), Some(&json!(false)));
        assert_eq!(
            entered.get("saves"),
            Some(&json!({"sunwake":{"version":2}}))
        );
        assert!(
            commands
                .iter()
                .any(|command| matches!(command, CommandV1::SceneState(_)))
        );

        // Water is heard without pressing anything. Later ticks add the footstep.
        let mut state = entered;
        let mut heard = Vec::new();
        for tick in 1..12 {
            let mut moved = input(PhaseV1::Step);
            moved.tick = tick;
            moved.view_origin = [1.2, 1., 0.];
            let (next, commands) = game.update(moved, state).unwrap().into_parts();
            state = next;
            heard.extend(commands.into_iter().filter(|command| {
                matches!(
                    command,
                    CommandV1::Sound(_) | CommandV1::SpatialSound { .. }
                )
            }));
        }
        assert!(heard.contains(&CommandV1::Sound("grass-step".into())));
        assert!(heard.iter().any(|command| {
            matches!(command, CommandV1::SpatialSound { asset, .. } if asset == "falls-loop")
        }));

        let mut waiting = state.clone().into_value();
        waiting["wildlife"]["queue"] = json!([[1, 0, 0, 0]]);
        let waiting = StateV1::new(waiting);
        for (lifecycle, sounds) in [(None, 1), (Some(LifecycleV1::Suspend), 0)] {
            let mut hidden = input(PhaseV1::Step);
            hidden.tick = 12;
            hidden.lifecycle = lifecycle;
            let (_, commands) = game.update(hidden, waiting.clone()).unwrap().into_parts();
            let played = commands
                .iter()
                .filter(|command| matches!(command, CommandV1::SpatialSound { .. }))
                .count();
            assert_eq!(played, sounds);
        }

        let mut arrive = input(PhaseV1::Step);
        arrive.target = Some("overlook".into());
        let (arrived, _) = game.update(arrive, state).unwrap().into_parts();
        assert_eq!(arrived.get("visited"), Some(&json!(true)));

        let mut leave = input(PhaseV1::Step);
        leave.controls.actions.push("Escape".into());
        let (_, commands) = game.update(leave, arrived).unwrap().into_parts();
        assert!(commands.contains(&CommandV1::Transition("menu".into())));
    }
}
