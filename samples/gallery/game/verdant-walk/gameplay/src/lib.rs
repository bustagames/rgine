use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, StateV1, TickInputV1, TickOutputV1, Value,
    export_module, json,
};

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
        let prompt = if at_overlook {
            "E · Listen to the falls"
        } else {
            ""
        };
        let sound = if at_overlook && input.action("interact") {
            visited = true;
            notice = "Water moves through the whole valley".into();
            Some("falls")
        } else if step {
            Some("grass-step")
        } else {
            None
        };
        let shown = json!({"saves":saves,"visited":visited,"notice":notice,
            "distance":distance,"last":here,"atOverlook":at_overlook,"prompt":prompt});
        let mut output = TickOutputV1::state(shown.clone());
        output.request(CommandV1::SceneState(shown))?;
        if let Some(sound) = sound {
            output.request(CommandV1::Sound(sound.into()))?;
        }
        Ok(output)
    }
}

export_module!("gallery-meadow", state_version = 1, Meadow);

#[cfg(test)]
mod tests {
    use super::*;
    use rgine_module_api::{ControlsV1, Map, RandomV1};
    use std::sync::Arc;

    fn input(phase: PhaseV1) -> TickInputV1 {
        TickInputV1 {
            tick: 0,
            phase,
            scene: "meadow".into(),
            viewport: [1280, 720],
            view_origin: [0., 1., 0.],
            view_direction: [0., 0., -1.],
            target: None,
            target_properties: None,
            calendar: 0,
            lifecycle: None,
            pointers: vec![],
            services: vec![],
            data: None,
            controls: ControlsV1::default(),
            players: vec![],
            entities: Arc::from([]),
            saved: false,
            saved_checkpoint: None,
            modules: Arc::new(Map::new()),
            scene_state: Some(json!({"saves":{"sunwake":{"version":2}}})),
            poses: None,
            random: RandomV1::new(0),
        }
    }

    #[test]
    fn walk_listen_and_return() {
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

        let mut moved = input(PhaseV1::Step);
        moved.view_origin = [1.2, 1., 0.];
        let (travelled, commands) = game.update(moved, entered).unwrap().into_parts();
        assert!(commands.contains(&CommandV1::Sound("grass-step".into())));

        let mut listen = input(PhaseV1::Step);
        listen.view_origin = [1.2, 1., 0.];
        listen.target = Some("overlook".into());
        listen.controls.actions.push("interact".into());
        let (heard, commands) = game.update(listen, travelled).unwrap().into_parts();
        assert_eq!(heard.get("visited"), Some(&json!(true)));
        assert!(commands.contains(&CommandV1::Sound("falls".into())));

        let mut leave = input(PhaseV1::Step);
        leave.controls.actions.push("Escape".into());
        let (_, commands) = game.update(leave, heard).unwrap().into_parts();
        assert!(commands.contains(&CommandV1::Transition("menu".into())));
    }
}
