//! What the renderer shows between two ticks.
//!
//! The simulation runs at a fixed rate. A display that refreshes more often
//! would repeat each image, and one that is slightly off would skip some. The
//! eye follows a moving view and sees both as a second, trailing edge.
use crate::{
    CAMERA_FAR, Crowd, CrowdFigure, Entity, Input, Lens, Scene, SceneView, ShownCamera, Snapshot,
    Viewport,
};
use glam::{Quat, Vec3};

/// A longer way in one tick is a jump to another place. Do not sweep over it.
const JUMP: f32 = 2.;
/// A larger change of a crowd's clock in one tick is a jump.
const CLOCK_JUMP: f64 = 4.;

pub(crate) struct Motion {
    /// The tick before the current one, while the scene plays on.
    last: Option<Snapshot>,
    moves: bool,
    pub moment: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            last: None,
            moves: false,
            moment: 1.,
        }
    }
}

impl Motion {
    /// Show the current tick only, until the next one.
    pub fn stop(&mut self) {
        self.last = None;
        self.moves = false;
    }

    pub fn follow(&mut self, last: Snapshot, now: &Snapshot, crowds: bool, input: &Input) {
        if last.scene != now.scene || now.tick != last.tick + 1 || input.saved.is_some() {
            return self.stop();
        }
        self.moves = last.view() != now.view()
            || last.cameras != now.cameras
            || last.fitted_cameras != now.fitted_cameras
            || last.poses != now.poses
            || last.rotations != now.rotations
            || last.crowd_figures != now.crowd_figures
            || crowds;
        self.last = Some(last);
    }

    pub fn moves(&self) -> bool {
        self.moves
    }

    fn last(&self) -> Option<&Snapshot> {
        self.last.as_ref().filter(|_| self.moment < 1.)
    }

    pub fn camera(
        &self,
        now: &Snapshot,
        scene: &Scene,
        camera: &SceneView,
        viewport: Viewport,
    ) -> ShownCamera {
        let at = |frame: &Snapshot| {
            let (eye, direction) = frame.camera_view(camera);
            let fitted = frame.fitted_cameras.get(&camera.id);
            ShownCamera {
                eye,
                direction,
                lens: frame.camera_lens(scene, camera, viewport),
                far: fitted.map_or(CAMERA_FAR, |fitted| CAMERA_FAR.max(fitted.reach * 2.)),
            }
        };
        let shown = at(now);
        let Some(from) = self.last().map(at) else {
            return shown;
        };
        // A cut can also turn around on the spot.
        if from.eye.distance_squared(shown.eye) > JUMP * JUMP
            || from.direction.dot(shown.direction) <= 0.
        {
            return shown;
        }
        let lens = match (from.lens, shown.lens) {
            (Lens::Orthographic(from), Lens::Orthographic(to)) => {
                Lens::Orthographic(from + (to - from) * self.moment)
            }
            (_, lens) => lens,
        };
        ShownCamera {
            eye: from.eye.lerp(shown.eye, self.moment),
            direction: from
                .direction
                .lerp(shown.direction, self.moment)
                .normalize(),
            lens,
            far: shown.far,
        }
    }

    pub fn actor(&self, now: &Snapshot, entity: &Entity) -> ([f32; 3], f32) {
        let (position, yaw) = now.actor_pose(entity);
        let Some(last) = self.last() else {
            return (position, yaw);
        };
        let (from, facing) = last.actor_pose(entity);
        if from == position && facing == yaw {
            return (position, yaw);
        }
        let (from, to) = (Vec3::from(from), Vec3::from(position));
        // An actor that just appeared was somewhere else before.
        if from.distance_squared(to) > JUMP * JUMP || !last.entity_active(&entity.id) {
            return (position, yaw);
        }
        // Turn the short way.
        let turn = (yaw - facing + 180.).rem_euclid(360.) - 180.;
        (
            from.lerp(to, self.moment).to_array(),
            facing + turn * self.moment,
        )
    }

    /// The rotation blends whenever the position does.
    pub fn rotation(&self, now: &Snapshot, entity: &Entity) -> Quat {
        let turned = now.actor_rotation(entity);
        let Some(last) = self.last() else {
            return turned;
        };
        let before = last.actor_rotation(entity);
        let [from, to] = [last, now].map(|frame| Vec3::from(frame.actor_pose(entity).0));
        if before == turned
            || from.distance_squared(to) > JUMP * JUMP
            || !last.entity_active(&entity.id)
        {
            return turned;
        }
        // This takes the short way, because both signs are the same rotation.
        before.lerp(turned, self.moment)
    }

    pub fn crowd(&self, now: &Snapshot, id: &str, crowd: &Crowd) -> (u32, f64) {
        let (count, tick) = now.crowd(id, crowd);
        let Some((_, from)) = self.last().map(|last| last.crowd(id, crowd)) else {
            return (count, tick);
        };
        if (tick - from).abs() > CLOCK_JUMP {
            return (count, tick);
        }
        (count, from + (tick - from) * f64::from(self.moment))
    }

    pub fn figure(&self, now: &Snapshot, id: &str, index: usize) -> Option<CrowdFigure> {
        let to = *now.crowd_figures.get(id)?.get(index)?;
        let last = self.last().and_then(|last| last.crowd_figures.get(id));
        let Some(from) = last.and_then(|figures| figures.get(index)) else {
            return Some(to);
        };
        let (start, end) = (Vec3::from(from.position), Vec3::from(to.position));
        if start.distance_squared(end) > JUMP * JUMP {
            return Some(to);
        }
        // Turn and step the short way.
        let turn = (to.yaw - from.yaw + 180.).rem_euclid(360.) - 180.;
        let step = (to.cycle - from.cycle + 0.5).rem_euclid(1.) - 0.5;
        Some(CrowdFigure {
            position: start.lerp(end, self.moment).to_array(),
            yaw: from.yaw + turn * self.moment,
            cycle: from.cycle + step * self.moment,
        })
    }
}

#[cfg(all(test, feature = "game-modules"))]
mod tests {
    use crate::LinkedModule;
    use crate::{Input, Project, Session};
    use anyhow::Result;
    use rgine_module_api::{
        CommandV1, CrowdFigureV1, GameModuleV1, ModuleErrorV1, ModuleV1, PhaseV1, PoseV1, StateV1,
        TickInputV1, TickOutputV1, json,
    };

    struct MotionGame;
    impl GameModuleV1 for MotionGame {
        fn update(
            &self,
            input: TickInputV1,
            state: StateV1,
        ) -> Result<TickOutputV1, ModuleErrorV1> {
            if input.scene == "yard" || input.scene == "lane" {
                let mut state = state.into_value();
                if input.phase == PhaseV1::Enter && input.scene == "lane" {
                    state = json!({"entered":0});
                }
                if input.action("next") {
                    let destination = if input.scene == "yard" {
                        "lane"
                    } else {
                        "yard"
                    };
                    let mut output = TickOutputV1::state(state);
                    output.request(CommandV1::Transition(destination.into()))?;
                    return Ok(output);
                }
                if input.scene == "lane"
                    && input.phase == PhaseV1::Step
                    && let Some(physics) = &input.physics
                {
                    for event in physics["events"].as_array().into_iter().flatten() {
                        if event["kind"] == "sensor_entered" {
                            state["entered"] = json!(state["entered"].as_u64().unwrap_or(0) + 1);
                        }
                    }
                    let mut output = TickOutputV1::state(state.clone());
                    output.request(CommandV1::SceneState(state))?;
                    output.request(CommandV1::Physics(
                        std::iter::once((
                            "actor".into(),
                            rgine_module_api::PhysicsCommandV1 {
                                op: rgine_module_api::PhysicsOpV1::Move,
                                vector: vec![0.125, 0.0],
                            },
                        ))
                        .collect(),
                    ))?;
                    return Ok(output);
                }
                let mut output = TickOutputV1::state(state.clone());
                output.request(CommandV1::SceneState(state))?;
                return Ok(output);
            }
            if input.scene == "hall" || input.action("next") || input.action("back") {
                let mut output = TickOutputV1::state(state.into_value());
                if input.action("next") {
                    output.request(CommandV1::Transition("hall".into()))?;
                } else if input.action("back") {
                    output.request(CommandV1::Transition("room".into()))?;
                }
                return Ok(output);
            }
            let mode = input
                .data
                .as_ref()
                .and_then(|data| data.get("mode"))
                .and_then(|value| value.as_str())
                .or_else(|| state.get("mode").and_then(|value| value.as_str()))
                .unwrap_or("still");
            let at = state.number("at").unwrap_or(0.);
            if input.phase == PhaseV1::Enter {
                return Ok(TickOutputV1::state(json!({"mode":mode,"at":0.0})));
            }
            if input.action("leave") {
                let mut output = TickOutputV1::state(json!({"mode":mode,"at":at}));
                output.request(CommandV1::Transition("other".into()))?;
                return Ok(output);
            }
            if mode == "still" {
                return Ok(TickOutputV1::state(json!({"mode":mode,"at":at})));
            }
            if let Some(rest) = mode.strip_prefix("crowd") {
                let mut output = TickOutputV1::state(json!({"mode":mode,"at":at + 1.}));
                let x = if rest == " lost" { f32::NAN } else { at as f32 };
                let figure = CrowdFigureV1 {
                    position: [x, 0., 0.],
                    yaw: 350. + at as f32 * 20.,
                    cycle: 0.9 + at as f32 * 0.2,
                };
                output.request(CommandV1::CrowdFigures {
                    crowd: if rest == " unknown" {
                        "nobody"
                    } else {
                        "people"
                    }
                    .into(),
                    figures: vec![figure; if rest == " many" { 4 } else { 3 }],
                })?;
                return Ok(output);
            }
            if mode == "turn" {
                let mut output = TickOutputV1::state(json!({"mode":mode,"at":at}));
                let yaw = if input.tick == 1 { 350. } else { 10. };
                output.request(CommandV1::Pose {
                    entity: "actor".into(),
                    pose: PoseV1 {
                        position: [0., 0., -5.],
                        yaw,
                    },
                })?;
                if input.tick > 1 {
                    // A quarter turn around X, with the sign that is farther away.
                    let half = std::f64::consts::FRAC_1_SQRT_2;
                    output.request(CommandV1::Rotations(
                        [("actor".to_owned(), [-half, 0., 0., -half])].into(),
                    ))?;
                }
                return Ok(output);
            }
            if mode == "stretch" {
                let mut output = TickOutputV1::state(json!({"mode":mode,"at":at}));
                output.request(CommandV1::Rotations(
                    [("actor".to_owned(), [1., 0., 0., 1.])].into(),
                ))?;
                return Ok(output);
            }
            let at = at + if input.action("jump") { 50. } else { 0.5 };
            let yaw = 350. + at * 40.;
            let mut output = TickOutputV1::state(json!({"mode":mode,"at":at}));
            output.request(CommandV1::Camera([at, 1., 0., yaw, 0.]))?;
            output.request(CommandV1::Pose {
                entity: "actor".into(),
                pose: PoseV1 {
                    position: [at, 0., -5.],
                    yaw,
                },
            })?;
            Ok(output)
        }
    }

    static MOTION: ModuleV1 = ModuleV1 {
        id: "motion",
        state_version: 1,
        create: || Box::new(MotionGame),
    };
    static LINKED: [LinkedModule; 1] = [LinkedModule {
        module: &MOTION,
        source: "test",
    }];
    #[unsafe(no_mangle)]
    fn rgine_game_modules() -> &'static [LinkedModule] {
        &LINKED
    }

    fn game(mode: &str) -> Result<Session> {
        let manifest = r#"version = 1
name = "Motion"
description = "Moments between two ticks"
entry = "room"
actions = ["jump", "leave"]
[scenes]
room = "room.json"
other = "other.json"
[assets.mark]
path = "mark.rgm"
[[modules]]
id = "motion"
interface = "v1"
state_version = 1
scenes = ["room", "other"]
capabilities = ["presentation"]
"#;
        let room = json!({"version":1,"id":"room","gameplay":"motion",
            "data":{"mode":mode},"required":["mark"],
            "crowds":{"people":{"count":3,"members":[{"asset":"mark"}]}},"entities":[
                {"id":"actor","position":[0,0,-5],"movable":true,
                 "components":{"asset":"mark"}}]})
        .to_string();
        let other = json!({"version":1,"id":"other","gameplay":"motion",
            "data":{"mode":"still"}})
        .to_string();
        let mut mesh = b"RGM1".to_vec();
        for [x, y] in [[0., 0.], [1., 0.], [0., 1_f32]] {
            for value in [x, y, 0., 1., 1., 1.] {
                mesh.extend(value.to_le_bytes());
            }
        }
        let project = Project::read(|path| {
            Ok(match path {
                "game.toml" => manifest.as_bytes().to_vec(),
                "room.json" => room.as_bytes().to_vec(),
                "other.json" => other.as_bytes().to_vec(),
                "mark.rgm" => mesh.clone(),
                _ => unreachable!("unexpected source {path}"),
            })
        })?;
        Session::start(project, 1)
    }

    fn shown(game: &Session) -> (f32, f32, f32) {
        let scene = &game.project.scenes[&game.frame.scene];
        let eye = game
            .shown_camera(scene.main_view(), game.frame.viewport)
            .eye;
        let ([x, ..], yaw) = game.shown_actor(&scene.entities[0]);
        (eye.x, x, yaw.rem_euclid(360.))
    }

    fn act(action: &str) -> Input {
        Input {
            actions: vec![action.into()],
            ..Default::default()
        }
    }

    #[test]
    fn camera_and_actors_share_each_moment_between_two_ticks() -> Result<()> {
        let mut game = game("walk")?;
        game.step(&Input::default())?;
        game.step(&Input::default())?;
        let committed = game.shared_state();
        assert!(game.in_motion());
        assert_eq!(shown(&game), (1., 1., 30.));
        for (moment, x, yaw) in [(0., 0.5, 10.), (0.5, 0.75, 20.), (1., 1., 30.)] {
            game.show_between(moment);
            let (eye, actor, turned) = shown(&game);
            assert_eq!((eye, actor), (x, x));
            assert!((turned - yaw).abs() < 1e-3, "{turned} at {moment}");
        }
        assert_eq!(game.shared_state(), committed);
        Ok(())
    }

    #[test]
    fn actors_turn_the_short_way() -> Result<()> {
        let mut game = game("turn")?;
        game.step(&Input::default())?;
        game.step(&Input::default())?;
        game.show_between(0.5);
        let turned = shown(&game).2;
        assert!(turned.min(360. - turned) < 1e-3, "{turned}");
        let scene = &game.project.scenes["room"];
        let (_, angle) = game.shown_rotation(&scene.entities[0]).to_axis_angle();
        assert!((angle.to_degrees() - 45.).abs() < 1e-3, "{angle}");
        Ok(())
    }

    #[test]
    fn a_rotation_has_a_length_of_one() -> Result<()> {
        let mut game = game("stretch")?;
        let error = format!("{:#}", game.step(&Input::default()).unwrap_err());
        assert!(error.contains("invalid rotation for actor"), "{error}");
        Ok(())
    }

    #[test]
    fn placed_figures_move_and_turn_between_two_ticks() -> Result<()> {
        let mut game = game("crowd")?;
        let crowd = game.project.scenes["room"].crowds["people"].clone();
        // Without paths, nobody walks on their own.
        assert_eq!(game.shown_crowd("people", &crowd).0, 0);
        game.step(&Input::default())?;
        game.step(&Input::default())?;
        assert_eq!(game.frame.crowd_figures["people"].len(), 3);
        game.show_between(0.5);
        let figure = game.shown_figure("people", 2).unwrap();
        assert_eq!(figure.position, [0.5, 0., 0.]);
        let pose = figure.pose(&crowd, 2);
        // Halfway from 350 to 10 degrees, and from 0.9 to 0.1 of the cycle.
        assert!(pose.facing[0].abs() < 1e-5 && pose.facing[1] < -0.999);
        assert!(pose.cycle.min(1. - pose.cycle) < 1e-5, "{}", pose.cycle);
        assert!(game.shown_figure("people", 3).is_none());
        Ok(())
    }

    #[test]
    fn wrong_figures_are_rejected() -> Result<()> {
        for (mode, problem) in [
            ("crowd many", "exceed its count"),
            ("crowd unknown", "unknown crowd nobody"),
            ("crowd lost", "no finite pose"),
        ] {
            let mut game = game(mode)?;
            let error = game.step(&Input::default()).unwrap_err();
            assert!(format!("{error:#}").contains(problem), "{error:#}");
        }
        Ok(())
    }

    #[test]
    fn jumps_new_scenes_and_reloads_do_not_sweep() -> Result<()> {
        let mut game = game("walk")?;
        game.step(&Input::default())?;
        game.show_between(0.);
        game.step(&act("jump"))?;
        assert_eq!(shown(&game).0, 50.5);
        game.step(&Input::default())?;
        assert_eq!(shown(&game).0, 50.5);
        assert!(game.in_motion());
        assert!(game.step(&act("unknown")).is_err());
        assert_eq!(shown(&game).0, 51.);
        game.step(&Input::default())?;
        game.step(&act("leave"))?;
        assert!(!game.in_motion());
        Ok(())
    }

    #[test]
    fn a_still_scene_is_not_in_motion() -> Result<()> {
        let mut game = game("still")?;
        game.step(&Input::default())?;
        game.step(&Input::default())?;
        assert!(!game.in_motion());
        Ok(())
    }
}
