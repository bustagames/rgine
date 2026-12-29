//! Native modules of a game: their declaration, and their part of a tick.
use crate::{
    CookTarget, Defect, Manifest, Project, Snapshot, controls::Controls, scene_state::Changes,
};
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(feature = "game-modules")]
mod asset_waits;
#[cfg(feature = "game-modules")]
mod timers;
#[cfg(feature = "game-modules")]
pub(crate) use asset_waits::{ASSET_WAITS_OWNER, AssetBatches};
#[cfg(feature = "game-modules")]
pub(crate) use timers::Timers;

/// Requests and observations that a module can ask for in `capabilities`.
pub const MODULE_CAPABILITIES: [&str; 9] = [
    "asset-waits",
    "checkpoint",
    "module-states",
    "poses",
    "physics",
    "presentation",
    "scene-state",
    "services",
    "timers",
];
use crate::formats::MODULE_INTERFACE as INTERFACE;
const MAX_MODULES: usize = 32;
/// Part of a checkpoint that belongs to the engine in games with modules.
const SAVED: &str = "modules";
const REBUILD: &str = "Run `rgine modules build`, then start the command again";

pub(crate) struct ModuleEvents<'a> {
    pub input: &'a crate::Input,
    pub services: &'a [crate::ServiceResult],
    pub physics: Option<Value>,
    #[cfg(feature = "game-modules")]
    pub animations: Option<Value>,
}

/// A Rust crate of the game that takes part in the ticks of some scenes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NativeModule {
    /// The stable ID that the crate exports. Saves refer to it.
    pub id: String,
    /// Folder of the crate, relative to the project. Packages leave it out.
    #[serde(rename = "crate", default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Interface version. This engine provides `v1`.
    pub interface: String,
    /// Schema version of the module's saved state, starting at 1.
    pub state_version: u32,
    /// Scenes that run the module.
    pub scenes: BTreeSet<String>,
    /// What the module may read and request beyond its own state.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub capabilities: BTreeSet<String>,
}

impl Manifest {
    pub(crate) fn validate_modules(&self) -> Result<()> {
        ensure!(
            self.modules.len() <= MAX_MODULES,
            "game.toml: more than {MAX_MODULES} modules"
        );
        let mut ids = BTreeSet::new();
        for module in &self.modules {
            let id = &module.id;
            ensure!(crate::project::valid_id(id), "invalid module ID {id:?}");
            ensure!(ids.insert(id), "duplicate module {id}");
            ensure!(
                module.interface == INTERFACE,
                "module {id} uses interface {}, this engine provides {INTERFACE}",
                module.interface
            );
            ensure!(
                module.state_version > 0,
                "module {id}: state_version starts at 1"
            );
            ensure!(!module.scenes.is_empty(), "module {id} names no scene");
            for scene in &module.scenes {
                ensure!(
                    self.scenes.contains_key(scene),
                    "module {id} names the unknown scene {scene}"
                );
            }
        }
        Ok(())
    }

    /// The modules of a scene. They run in the order of `game.toml`, unless the
    /// scene sets its own.
    pub(crate) fn scene_modules(&self, scene: &str, order: &[String]) -> Result<Vec<usize>> {
        let mut used: Vec<_> = (0..self.modules.len())
            .filter(|&index| self.modules[index].scenes.contains(scene))
            .collect();
        if !order.is_empty() {
            let place = |index: &usize| order.iter().position(|id| *id == self.modules[*index].id);
            ensure!(
                order.len() == used.len() && used.iter().all(|index| place(index).is_some()),
                "{scene}: module_order must name each module of the scene once"
            );
            used.sort_by_key(place);
        }
        Ok(used)
    }
}

impl Project {
    /// Every module runs on every target of the game. A target that lacks a
    /// capability fails the build.
    pub fn check_modules(&self, target: CookTarget) -> Result<()> {
        // All targets provide the same capabilities in version 1.
        for module in &self.manifest.modules {
            for capability in &module.capabilities {
                if !MODULE_CAPABILITIES.contains(&capability.as_str()) {
                    let target = json!(target);
                    return Err(failure(format!(
                        "module {} needs the capability {capability}, which the target {} does not provide. Available: {}",
                        module.id,
                        target.as_str().unwrap_or_default(),
                        MODULE_CAPABILITIES.join(", ")
                    )));
                }
            }
        }
        Ok(())
    }

    /// The module set for reports and replays.
    pub fn module_set(&self) -> Vec<Value> {
        let modules = self.manifest.modules.iter();
        modules
            .map(|module| {
                let mut entry = json!({"id":module.id, "interface":module.interface,
                    "stateVersion":module.state_version});
                if let Some(source) = self.module_sources.get(&module.id) {
                    entry["source"] = json!(source);
                }
                entry
            })
            .collect()
    }
}

fn failure(message: String) -> anyhow::Error {
    Defect::new(Defect::MODULE, message).into()
}

/// The scene-owned portion of a save, without module records.
pub(crate) fn scene_part(manifest: &Manifest, saved: &Value) -> Value {
    let mut saved = saved.clone();
    if !manifest.modules.is_empty()
        && let Some(fields) = saved.as_object_mut()
    {
        fields.remove(SAVED);
    }
    saved
}

/// The results of all modules in one tick. The session commits them together
/// with engine changes, or drops them.
#[derive(Default)]
pub(crate) struct ModuleTick {
    pub states: BTreeMap<String, Value>,
    pub digest: Option<String>,
    #[cfg(feature = "game-modules")]
    pub timers: Timers,
    #[cfg(feature = "game-modules")]
    pub asset_batches: AssetBatches,
    #[cfg(feature = "game-modules")]
    tick: u64,
    pub logs: Vec<(String, String)>,
    checkpoint: bool,
    checkpoint_data: Option<Value>,
    poses: BTreeMap<String, [f64; 4]>,
    rotations: BTreeMap<String, [f64; 4]>,
    frames: BTreeMap<String, u32>,
    active: BTreeMap<String, bool>,
    sprites: Option<Vec<crate::Sprite>>,
    sprite_camera: Option<[i32; 2]>,
    tilemap_offset: Option<[i32; 2]>,
    tiles: Option<Vec<crate::TileEdit>>,
    crowds: Option<BTreeMap<String, crate::CrowdControl>>,
    crowd_figures: BTreeMap<String, crate::CrowdFigures>,
    cameras: Option<BTreeMap<String, [f64; 5]>>,
    camera_fits: BTreeMap<String, crate::FitTarget>,
    animations: BTreeMap<String, crate::ClipPlay>,
    highlight: Option<Vec<String>>,
    retain: BTreeMap<String, crate::scene_state::Retained>,
    release: Vec<String>,
    stream: Option<Vec<String>>,
    present: Option<Vec<crate::presentation_pool::PresentationCue>>,
    spatial_sound: Option<Value>,
    emit_particles: Option<Vec<crate::ParticleBurst>>,
    material_params: BTreeMap<String, crate::MaterialOverrides>,
    physics: Option<Value>,
    save_physics: bool,
    restore_physics: Option<Value>,
    service: Option<crate::ServiceRequest>,
    camera: Option<[f64; 5]>,
    sound: Option<String>,
    scene_state: Option<Value>,
    view_state: Option<Value>,
    transition: Option<String>,
}

impl ModuleTick {
    /// Join module requests with the pending engine changes.
    pub fn merge(
        &mut self,
        project: &Project,
        frame: &Snapshot,
        changes: &mut Changes,
        has_view: bool,
    ) -> Result<()> {
        #[cfg(feature = "game-modules")]
        if !self.asset_batches.same_requests(&frame.asset_batches) {
            self.asset_batches.validate(&project.scenes[&frame.scene])?;
        }
        if let Some(state) = self.scene_state.take() {
            changes.state = state.into();
        }
        if let Some(state) = self.view_state.take() {
            ensure!(
                changes.view_state.is_none(),
                "two participants set view state in one tick"
            );
            changes.view_state = Some(state.into());
        }
        if let Some(scene) = self.transition.take() {
            ensure!(
                changes.scene.is_none(),
                "two participants changed scenes in one tick"
            );
            changes.scene = Some(scene);
        }
        // A scene that ends in this tick has no more presentation.
        if changes.scene.is_none() {
            let conflict = |what: &str| failure(format!("two participants set {what} in one tick"));
            for (id, pose) in std::mem::take(&mut self.poses) {
                if changes.poses.insert(id.clone(), pose).is_some() {
                    return Err(conflict(&format!("the pose of {id}")));
                }
            }
            for (id, turn) in std::mem::take(&mut self.rotations) {
                if changes.rotations.insert(id.clone(), turn).is_some() {
                    return Err(conflict(&format!("the rotation of {id}")));
                }
            }
            for (id, params) in std::mem::take(&mut self.material_params) {
                if changes.material_params.insert(id.clone(), params).is_some() {
                    return Err(conflict(&format!("the material parameters of {id}")));
                }
            }
            for (id, frame) in std::mem::take(&mut self.frames) {
                if changes.frames.insert(id.clone(), frame).is_some() {
                    return Err(conflict(&format!("the frame of {id}")));
                }
            }
            for (id, active) in std::mem::take(&mut self.active) {
                if changes.active.insert(id.clone(), active).is_some() {
                    return Err(conflict(&format!("the activation of {id}")));
                }
            }
            if let Some(sprites) = self.sprites.take() {
                ensure!(
                    changes.sprites.is_empty(),
                    "two participants set sprites in one tick"
                );
                changes.sprites = sprites;
            }
            changes.sprite_camera = changes.sprite_camera.or(self.sprite_camera);
            if let Some(offset) = self.tilemap_offset.take() {
                ensure!(
                    changes.tilemap_offset.is_none(),
                    "two participants set the tilemap offset in one tick"
                );
                changes.tilemap_offset = Some(offset);
            }
            if let Some(tiles) = self.tiles.take() {
                ensure!(
                    changes.tiles.is_empty(),
                    "two participants edited tiles in one tick"
                );
                changes.tiles = tiles;
            }
            if let Some(crowds) = self.crowds.take() {
                for (id, control) in crowds {
                    ensure!(
                        changes.crowds.insert(id.clone(), control).is_none(),
                        "two participants drove crowd {id} in one tick"
                    );
                }
            }
            for (id, figures) in std::mem::take(&mut self.crowd_figures) {
                if changes.crowd_figures.insert(id.clone(), figures).is_some() {
                    return Err(conflict(&format!("the figures of crowd {id}")));
                }
            }
            if let Some(cameras) = self.cameras.take() {
                for (id, pose) in cameras {
                    ensure!(
                        changes.cameras.insert(id.clone(), pose).is_none(),
                        "two participants set camera {id} in one tick"
                    );
                }
            }
            for (id, target) in std::mem::take(&mut self.camera_fits) {
                ensure!(
                    changes.camera_fits.insert(id.clone(), target).is_none(),
                    "two participants fitted camera {id} in one tick"
                );
            }
            for (id, play) in std::mem::take(&mut self.animations) {
                ensure!(
                    changes.animations.insert(id.clone(), play).is_none(),
                    "two participants selected the animation of {id} in one tick"
                );
            }
            if let Some(highlight) = self.highlight.take() {
                ensure!(
                    changes.highlight.is_empty(),
                    "two participants set highlights in one tick"
                );
                changes.highlight = highlight;
            }
            for (key, retained) in std::mem::take(&mut self.retain) {
                ensure!(
                    changes.retain.insert(key.clone(), retained).is_none(),
                    "two participants retained {key} in one tick"
                );
            }
            changes.release.extend(std::mem::take(&mut self.release));
            changes.stream = changes.stream.take().or(self.stream.take());
            if let Some(cues) = self.present.take() {
                changes.present.extend(cues);
            }
            if let Some(sound) = self.spatial_sound.take() {
                ensure!(
                    changes.spatial_sound.is_none(),
                    "two participants set spatial sound in one tick"
                );
                changes.spatial_sound = Some(sound);
            }
            if let Some(bursts) = self.emit_particles.take() {
                ensure!(
                    changes.emit_particles.is_empty(),
                    "two participants emitted particles in one tick"
                );
                changes.emit_particles = bursts;
            }
            #[cfg(any(feature = "physics-2d", feature = "physics-3d"))]
            {
                if let Some(physics) = self.physics.take() {
                    ensure!(
                        changes.physics.is_empty(),
                        "two participants changed physics in one tick"
                    );
                    changes.physics = serde_json::from_value(physics)?;
                }
                changes.save_physics |= self.save_physics;
                if let Some(physics) = self.restore_physics.take() {
                    ensure!(
                        changes.restore_physics.is_none(),
                        "two participants restored physics in one tick"
                    );
                    changes.restore_physics = Some(physics);
                }
            }
            #[cfg(not(any(feature = "physics-2d", feature = "physics-3d")))]
            ensure!(
                self.physics.is_none() && !self.save_physics && self.restore_physics.is_none(),
                "physics is unavailable in this player"
            );
            if self.camera.is_some() || self.sound.is_some() {
                if has_view {
                    return Err(failure(
                        "a module set the camera or a sound. In a scene with a view function, only view can do that, because it differs between players".into(),
                    ));
                }
                if self.camera.is_some() && changes.camera.is_some() {
                    return Err(conflict("the camera"));
                }
                if self.sound.is_some() && changes.sound.is_some() {
                    return Err(conflict("a sound"));
                }
                changes.camera = changes.camera.or(self.camera);
                changes.sound = changes.sound.take().or(self.sound.take());
            }
        }
        if let Some(service) = self.service.take() {
            ensure!(
                changes.services.is_empty(),
                "two participants requested a service in one tick"
            );
            changes.services.push(service);
        }
        if project.manifest.modules.is_empty() || !(self.checkpoint || changes.checkpoint.is_some())
        {
            return Ok(());
        }
        let scene = self
            .checkpoint_data
            .take()
            .or_else(|| changes.checkpoint.take());
        let mut payload = scene
            .or_else(|| frame.scene_save.clone())
            .unwrap_or_else(|| json!({}));
        let fields = payload
            .as_object_mut()
            .context("checkpoint must be an object")?;
        ensure!(
            !fields.contains_key(SAVED),
            "the checkpoint field {SAVED} belongs to the engine in a game with native modules"
        );
        let versions: BTreeMap<_, _> = project
            .manifest
            .modules
            .iter()
            .map(|module| (&module.id, module.state_version))
            .collect();
        let saved = self.states.iter().map(|(id, state)| {
            let record = json!({"interface":INTERFACE, "version":versions[id], "state":state});
            (id.clone(), record)
        });
        fields.insert(SAVED.into(), Value::Object(saved.collect()));
        changes.checkpoint = Some(payload);
        Ok(())
    }
}

/// Cost of the last call of a module.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModuleCost {
    pub time: std::time::Duration,
    pub state_bytes: usize,
    pub commands: usize,
}

#[cfg(feature = "game-modules")]
pub(crate) use linked::Modules;
#[cfg(feature = "game-modules")]
pub use linked::{LinkedModule, linked_modules};
#[cfg(not(feature = "game-modules"))]
pub(crate) use unlinked::Modules;

/// A program without game code. It opens only games that have no modules.
#[cfg(not(feature = "game-modules"))]
mod unlinked {
    use super::*;

    pub(crate) struct Modules;

    impl Modules {
        pub fn open(project: &Project) -> Result<Self> {
            project.check_modules(CookTarget::current())?;
            match project.manifest.modules.first() {
                None => Ok(Self),
                Some(module) => Err(failure(format!(
                    "this program does not contain the module {}. {REBUILD}",
                    module.id
                ))),
            }
        }

        pub fn check(&self) -> Result<()> {
            Ok(())
        }

        pub fn restore(&self, _: &Manifest, _: &Value, _: &mut Snapshot) -> Result<()> {
            Ok(())
        }

        pub fn run(
            &self,
            _: &Project,
            _: &Snapshot,
            _: &str,
            _: &Controls,
            _: Option<&Value>,
            events: ModuleEvents<'_>,
        ) -> Result<ModuleTick> {
            let _ = (events.input, events.services, events.physics);
            Ok(ModuleTick::default())
        }

        pub fn costs(&self) -> BTreeMap<String, ModuleCost> {
            BTreeMap::new()
        }
    }
}

#[cfg(feature = "game-modules")]
mod linked {
    use super::*;
    use crate::controls::ControlView;
    use rgine_module_api::{
        CommandV1, ControlsV1, GameModuleV1, LifecycleV1, ModuleErrorV1, ModuleV1, PhaseV1,
        PointerPhaseV1, PointerV1, PoseV1, RandomV1, RayV1, ServiceResultV1, StateV1, TickInputV1,
    };
    use std::{
        cell::{Cell, RefCell},
        panic::{AssertUnwindSafe, catch_unwind},
        sync::Arc,
    };

    /// A module crate that was compiled into this program.
    pub struct LinkedModule {
        pub module: &'static ModuleV1,
        /// Hash of the crate's files at that time.
        pub source: &'static str,
    }

    // The final program defines this function, so a player without its modules
    // does not link, and no start-up order can miss them.
    unsafe extern "Rust" {
        safe fn rgine_game_modules() -> &'static [LinkedModule];
    }

    pub fn linked_modules() -> &'static [LinkedModule] {
        rgine_game_modules()
    }

    /// The modules of one session, in the order of `game.toml`.
    pub(crate) struct Modules {
        instances: Vec<Box<dyn GameModuleV1>>,
        panicked: Cell<bool>,
        costs: RefCell<BTreeMap<String, ModuleCost>>,
    }

    impl Modules {
        pub fn open(project: &Project) -> Result<Self> {
            project.check_modules(CookTarget::current())?;
            let instances = project.manifest.modules.iter().map(|declared| {
                let id = &declared.id;
                let linked = linked_modules()
                    .iter()
                    .find(|linked| linked.module.id == id)
                    .ok_or_else(|| {
                        failure(format!(
                            "this program does not contain the module {id}. {REBUILD}"
                        ))
                    })?;
                if let Some(source) = project.module_sources.get(id)
                    && source != linked.source
                {
                    return Err(failure(format!(
                        "the source of module {id} changed after this program was built. {REBUILD}"
                    )));
                }
                if declared.state_version != linked.module.state_version {
                    return Err(failure(format!(
                        "game.toml declares state version {} for module {id}, but its code has version {}",
                        declared.state_version, linked.module.state_version
                    )));
                }
                Ok((linked.module.create)())
            });
            Ok(Self {
                instances: instances.collect::<Result<_>>()?,
                panicked: Cell::new(false),
                costs: RefCell::default(),
            })
        }

        /// A panic can leave the module's data half written.
        pub fn check(&self) -> Result<()> {
            if self.panicked.get() {
                let message = "the session ended when a module panicked. Restart the game";
                return Err(Defect::new(Defect::PANIC, message).into());
            }
            Ok(())
        }

        fn guard<T>(
            &self,
            id: &str,
            phase: &str,
            call: impl FnOnce() -> std::result::Result<T, ModuleErrorV1>,
        ) -> Result<T> {
            // WebAssembly cannot unwind here. Its panic stops the whole player.
            let error = match catch_unwind(AssertUnwindSafe(call)) {
                Ok(Ok(value)) => return Ok(value),
                Ok(Err(error)) => failure(format!("module {id} failed in {phase}: {error}")),
                Err(payload) => {
                    self.panicked.set(true);
                    let name = format!("module {id} panicked in {phase}");
                    let message = crate::failure::name_panic(&name).unwrap_or_else(|| {
                        let text = payload.downcast_ref::<&str>().copied();
                        let text = text.or(payload.downcast_ref::<String>().map(String::as_str));
                        format!("{name}: {}", text.unwrap_or("no message"))
                    });
                    Defect::new(Defect::PANIC, message).into()
                }
            };
            Err(error)
        }

        /// Replace the states with those of a save, before the tick that reads it.
        pub fn restore(
            &self,
            manifest: &Manifest,
            saved: &Value,
            frame: &mut Snapshot,
        ) -> Result<()> {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Record {
                interface: String,
                version: u32,
                state: Value,
            }
            if manifest.modules.is_empty() {
                return Ok(());
            }
            frame.scene_save = Some(scene_part(manifest, saved));
            let records: BTreeMap<String, Record> = saved
                .get(SAVED)
                .map(BTreeMap::deserialize)
                .transpose()
                .map_err(|error| failure(format!("invalid modules in the save: {error}")))?
                .unwrap_or_default();
            // A module without a record is new in this version of the game.
            let mut states = BTreeMap::new();
            for (id, record) in records {
                let index = manifest.modules.iter().position(|module| module.id == id);
                let index = index.ok_or_else(|| {
                    failure(format!(
                        "the save needs the module {id}, which this game does not have"
                    ))
                })?;
                let current = manifest.modules[index].state_version;
                if record.interface != INTERFACE || record.version > current {
                    return Err(failure(format!(
                        "the save has state version {} ({}) of module {id}, and this game reads up to version {current} ({INTERFACE})",
                        record.version, record.interface
                    )));
                }
                let mut state = StateV1::new(record.state);
                state = self.guard(&id, "migrate", || {
                    state.normalize()?;
                    if record.version < current {
                        state = self.instances[index].migrate(record.version, state)?;
                        state.normalize()?;
                    }
                    Ok(state)
                })?;
                states.insert(id, state.into_value());
            }
            frame.modules = states;
            frame.module_timers = Timers::default();
            frame.asset_batches = AssetBatches::default();
            Ok(())
        }

        pub fn run(
            &self,
            project: &Project,
            frame: &Snapshot,
            phase: &str,
            controls: &Controls,
            saved: Option<&Value>,
            events: ModuleEvents<'_>,
        ) -> Result<ModuleTick> {
            let raw = events.input;
            self.costs.borrow_mut().clear();
            let scene = &project.scenes[&frame.scene];
            let mut tick = ModuleTick {
                states: frame.modules.clone(),
                digest: frame.module_digest.clone(),
                timers: frame.module_timers.clone(),
                asset_batches: frame.asset_batches.clone(),
                tick: frame.tick,
                ..Default::default()
            };
            if phase == "reload" {
                tick.timers.retain_modules(|id| {
                    scene
                        .modules
                        .iter()
                        .any(|&index| project.manifest.modules[index].id == id)
                });
            }
            if scene.modules.is_empty()
                || (frame.suspended && !matches!(raw.lifecycle, Some(crate::Lifecycle::Suspend)))
            {
                return Ok(tick);
            }
            let kind = match phase {
                "enter" => PhaseV1::Enter,
                "reload" => PhaseV1::Reload,
                _ => PhaseV1::Step,
            };
            let service_results = events
                .services
                .iter()
                .map(|event| {
                    let value = serde_json::to_value(event).expect("service result serializes");
                    ServiceResultV1 {
                        capability: value["capability"].as_str().unwrap_or_default().into(),
                        attempt: event.attempt.clone(),
                        status: value["status"].as_str().unwrap_or_default().into(),
                    }
                })
                .collect();
            let input = TickInputV1 {
                tick: frame.tick,
                seed: frame.seed,
                phase: kind,
                scene: frame.scene.clone(),
                viewport: [frame.viewport.width, frame.viewport.height],
                viewport_insets: frame.viewport.insets,
                view_origin: frame.view().0.to_array(),
                view_direction: frame.view().1.to_array(),
                target: frame.target.clone(),
                target_properties: frame.target.as_ref().and_then(|id| {
                    scene
                        .entities
                        .iter()
                        .find(|entity| &entity.id == id)
                        .map(|entity| entity.components.properties.clone())
                }),
                calendar: frame.calendar,
                lifecycle: raw.lifecycle.map(|event| match event {
                    crate::Lifecycle::Suspend => LifecycleV1::Suspend,
                    crate::Lifecycle::Resume => LifecycleV1::Resume,
                }),
                touch: raw.touch,
                pointers: raw
                    .pointers
                    .iter()
                    .map(|pointer| {
                        let (ray, sprite) = frame.under(scene, [pointer.x, pointer.y]);
                        PointerV1 {
                            id: pointer.id,
                            phase: match pointer.phase {
                                crate::PointerPhase::Down => PointerPhaseV1::Down,
                                crate::PointerPhase::Move => PointerPhaseV1::Move,
                                crate::PointerPhase::Up => PointerPhaseV1::Up,
                                crate::PointerPhase::Cancel => PointerPhaseV1::Cancel,
                            },
                            x: pointer.x,
                            y: pointer.y,
                            ray: ray.map(|[origin, direction]| RayV1 {
                                origin: origin.to_array(),
                                direction: direction.to_array(),
                            }),
                            sprite,
                        }
                    })
                    .collect(),
                services: service_results,
                fired_timers: Vec::new(),
                ready_asset_batches: Vec::new(),
                data: (kind != PhaseV1::Step).then(|| scene.module_data.clone()),
                controls: view(&controls.all),
                players: controls.players.iter().map(|p| view(&p.view)).collect(),
                player_status: controls
                    .players
                    .iter()
                    .map(|p| format!("{:?}", p.status).to_lowercase())
                    .collect(),
                sources: controls
                    .sources
                    .iter()
                    .map(|source| rgine_module_api::ActionSourceV1 {
                        action: source.action.clone(),
                        device: source.device.clone(),
                        player: source.player,
                    })
                    .collect(),
                locale: frame.locale.clone(),
                local_player: frame.local_player,
                view_state: frame.view_state.as_ref().map(|state| (**state).clone()),
                entities: scene.entity_ids.clone(),
                saved: saved.is_some(),
                saved_checkpoint: saved
                    .map(|payload| Arc::new(scene_part(&project.manifest, payload))),
                parameters: raw.parameters.clone(),
                physics: events.physics.as_ref().map(|value| Arc::new(value.clone())),
                animations: events
                    .animations
                    .as_ref()
                    .map(|value| Arc::new(value.clone())),
                modules: Arc::new(BTreeMap::new()),
                scene_state: None,
                poses: None,
                random: RandomV1::new(0),
            };
            let mut digest = blake3::Hasher::new();
            digest.update(tick.digest.as_deref().unwrap_or_default().as_bytes());
            let module_states = scene
                .modules
                .iter()
                .any(|&index| {
                    project.manifest.modules[index]
                        .capabilities
                        .contains("module-states")
                })
                .then(|| Arc::new(frame.modules.clone()));
            for &index in &scene.modules {
                let declared = &project.manifest.modules[index];
                let id = &declared.id;
                let allowed = |capability: &str| declared.capabilities.contains(capability);
                let mut input = input.clone();
                input.random = RandomV1::new(seed(frame, id, kind));
                if allowed("scene-state") {
                    input.scene_state = Some(Value::clone(&frame.state));
                }
                if allowed("module-states") {
                    input.modules = module_states
                        .as_ref()
                        .expect("requested module states")
                        .clone();
                }
                if allowed("poses") {
                    input.poses = Some(poses(scene, frame));
                }
                if allowed("timers") && kind == PhaseV1::Step && !frame.suspended {
                    input.fired_timers = tick.timers.take_due(id, frame.tick);
                    if !input.fired_timers.is_empty() {
                        digest.update(&serde_json::to_vec(&json!([
                            "timers",
                            id,
                            input.fired_timers
                        ]))?);
                    }
                }
                if allowed("asset-waits") && kind == PhaseV1::Step && !frame.suspended {
                    input.ready_asset_batches = frame.asset_batches.completed(id, frame.tick);
                    if !input.ready_asset_batches.is_empty() {
                        digest.update(&serde_json::to_vec(&json!([
                            "asset-batches",
                            id,
                            input.ready_asset_batches
                        ]))?);
                    }
                }
                let state = frame.modules.get(id).cloned();
                let state = state.map(StateV1::new).unwrap_or_default();
                #[cfg(not(target_arch = "wasm32"))]
                let started = std::time::Instant::now();
                let (state, commands, state_bytes) = self.guard(id, phase, || {
                    let output = self.instances[index].update(input, state)?;
                    let (mut state, commands) = output.into_parts();
                    let bytes = state.normalize()?;
                    Ok((state.into_value(), commands, bytes))
                })?;
                self.costs.borrow_mut().insert(
                    id.clone(),
                    ModuleCost {
                        #[cfg(not(target_arch = "wasm32"))]
                        time: started.elapsed(),
                        #[cfg(target_arch = "wasm32")]
                        time: Default::default(),
                        state_bytes,
                        commands: commands.len(),
                    },
                );
                let mut record = Vec::with_capacity(commands.len());
                for command in commands {
                    record.push(
                        tick.request(id, &allowed, scene.gameplay.as_deref() == Some(id), command)
                            .map_err(|message| failure(format!("module {id}: {message}")))?,
                    );
                }
                let entry = json!([frame.tick, phase, id, state, record]);
                digest.update(&serde_json::to_vec(&entry)?);
                tick.states.insert(id.clone(), state);
            }
            tick.digest = Some(digest.finalize().to_hex().to_string());
            Ok(tick)
        }

        pub fn costs(&self) -> BTreeMap<String, ModuleCost> {
            self.costs.borrow().clone()
        }
    }

    impl ModuleTick {
        /// Take one request, or say why it is invalid. The session checks the
        /// values together with engine changes. Returns the replay record.
        fn request(
            &mut self,
            id: &str,
            allowed: &dyn Fn(&str) -> bool,
            owner: bool,
            command: CommandV1,
        ) -> std::result::Result<Value, String> {
            match &command {
                CommandV1::SceneState(_)
                | CommandV1::ViewState(_)
                | CommandV1::Transition(_)
                | CommandV1::CheckpointData(_)
                    if !owner =>
                {
                    return Err("only the scene's gameplay owner can request this".into());
                }
                CommandV1::Checkpoint | CommandV1::CheckpointData(_) if !allowed("checkpoint") => {
                    return Err("the request needs the capability checkpoint in game.toml".into());
                }
                CommandV1::Pose { .. }
                | CommandV1::Camera(_)
                | CommandV1::Sound(_)
                | CommandV1::Frame { .. }
                | CommandV1::Active { .. }
                | CommandV1::Sprites(_)
                | CommandV1::DrawSprites(_)
                | CommandV1::SpriteCamera(_)
                | CommandV1::TilemapOffset(_)
                | CommandV1::Tiles(_)
                | CommandV1::Crowds(_)
                | CommandV1::CrowdFigures { .. }
                | CommandV1::Cameras(_)
                | CommandV1::FitCamera { .. }
                | CommandV1::Animation { .. }
                | CommandV1::Highlight(_)
                | CommandV1::Retain { .. }
                | CommandV1::Release(_)
                | CommandV1::Stream(_)
                | CommandV1::Poses(_)
                | CommandV1::Rotations(_)
                | CommandV1::Present(_)
                | CommandV1::SpatialSound { .. }
                | CommandV1::EmitParticles(_)
                | CommandV1::MaterialParams { .. }
                    if !allowed("presentation") =>
                {
                    return Err("the request needs the capability presentation in game.toml".into());
                }
                CommandV1::Service(_) if !allowed("services") => {
                    return Err("the request needs the capability services in game.toml".into());
                }
                CommandV1::ScheduleTimer { .. } | CommandV1::CancelTimer(_)
                    if !allowed("timers") =>
                {
                    return Err("the request needs the capability timers in game.toml".into());
                }
                CommandV1::WaitForAssets { .. } | CommandV1::CancelAssetBatch(_)
                    if !allowed("asset-waits") =>
                {
                    return Err("the request needs the capability asset-waits in game.toml".into());
                }
                CommandV1::Physics(_) | CommandV1::SavePhysics | CommandV1::RestorePhysics(_)
                    if !allowed("physics") =>
                {
                    return Err("the request needs the capability physics in game.toml".into());
                }
                CommandV1::SavePhysics if !allowed("checkpoint") => {
                    return Err("saving physics needs checkpoint in game.toml".into());
                }
                _ => {}
            }
            let (record, repeated) = match command {
                CommandV1::SceneState(state) => {
                    if !state.is_object() || !crate::scene_state::json_fits(&state, 256 * 1024) {
                        return Err("scene state must be an object up to 256 KiB".into());
                    }
                    let repeated = self.scene_state.replace(state.clone()).is_some();
                    (json!(["scene-state", state]), repeated)
                }
                CommandV1::ViewState(state) => {
                    if !state.is_object() || !crate::scene_state::json_fits(&state, 64 * 1024) {
                        return Err("view state must be an object up to 64 KiB".into());
                    }
                    let repeated = self.view_state.replace(state.clone()).is_some();
                    (json!(["view-state", state]), repeated)
                }
                CommandV1::Transition(scene) => {
                    let repeated = self.transition.replace(scene.clone()).is_some();
                    (json!(["transition", scene]), repeated)
                }
                CommandV1::Checkpoint => {
                    self.checkpoint = true;
                    (json!(["checkpoint"]), false)
                }
                CommandV1::CheckpointData(payload) => {
                    if !payload.is_object() || !crate::scene_state::json_fits(&payload, 256 * 1024)
                    {
                        return Err("checkpoint data must be an object up to 256 KiB".into());
                    }
                    self.checkpoint = true;
                    let repeated = self.checkpoint_data.replace(payload.clone()).is_some();
                    (json!(["checkpoint-data", payload]), repeated)
                }
                CommandV1::Pose { entity, pose } => {
                    let [x, y, z] = pose.position;
                    let record = json!(["pose", entity, x, y, z, pose.yaw]);
                    let before = self.poses.insert(entity, [x, y, z, pose.yaw]);
                    (record, before.is_some())
                }
                CommandV1::Camera(camera) => (
                    json!(["camera", camera]),
                    self.camera.replace(camera).is_some(),
                ),
                CommandV1::Sound(id) => (json!(["sound", id]), self.sound.replace(id).is_some()),
                CommandV1::Frame { entity, index } => {
                    let record = json!(["frame", entity, index]);
                    let before = self.frames.insert(entity, index);
                    (record, before.is_some())
                }
                CommandV1::Active { entity, active } => {
                    let record = json!(["active", entity, active]);
                    let before = self.active.insert(entity, active);
                    (record, before.is_some())
                }
                CommandV1::Sprites(rects) => {
                    let record = json!(["sprites", rects]);
                    let before = self
                        .sprites
                        .replace(rects.into_iter().map(crate::Sprite::Rect).collect());
                    (record, before.is_some())
                }
                CommandV1::DrawSprites(sprites) => {
                    let sprites = sprites
                        .into_iter()
                        .map(|sprite| match sprite {
                            rgine_module_api::SpriteV1::Rect(rect) => crate::Sprite::Rect(rect),
                            rgine_module_api::SpriteV1::Styled(style) => {
                                crate::Sprite::Styled(crate::sprite::StyledSprite {
                                    rect: style.rect,
                                    atlas: style.atlas,
                                    rotation: style.rotation,
                                    pivot: style.pivot,
                                    scale: style.scale,
                                    flip: style.flip,
                                    tint: style.tint,
                                    opacity: style.opacity,
                                })
                            }
                        })
                        .collect::<Vec<_>>();
                    let record = json!(["sprites", sprites]);
                    (record, self.sprites.replace(sprites).is_some())
                }
                CommandV1::SpriteCamera(camera) => (
                    json!(["sprite-camera", camera]),
                    self.sprite_camera.replace(camera).is_some(),
                ),
                CommandV1::TilemapOffset(offset) => {
                    let record = json!(["tilemap-offset", offset]);
                    let before = self.tilemap_offset.replace(offset);
                    (record, before.is_some())
                }
                CommandV1::Tiles(tiles) => {
                    let record = json!([
                        "tiles",
                        tiles
                            .iter()
                            .map(|tile| json!([tile.layer, tile.cell, tile.tile]))
                            .collect::<Vec<_>>()
                    ]);
                    let tiles = tiles
                        .into_iter()
                        .map(|tile| {
                            serde_json::from_value(json!({
                                "layer":tile.layer,"cell":tile.cell,"tile":tile.tile
                            }))
                            .map_err(|error| format!("invalid tile edit: {error}"))
                        })
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    let before = self.tiles.replace(tiles);
                    (record, before.is_some())
                }
                CommandV1::Crowds(crowds) => {
                    let record = json!([
                        "crowds",
                        crowds
                            .iter()
                            .map(|(id, control)| (id.clone(), json!([control.count, control.tick])))
                            .collect::<BTreeMap<_, _>>()
                    ]);
                    let crowds = crowds
                        .into_iter()
                        .map(|(id, control)| {
                            (
                                id,
                                crate::CrowdControl {
                                    count: control.count,
                                    tick: control.tick,
                                },
                            )
                        })
                        .collect();
                    let before = self.crowds.replace(crowds);
                    (record, before.is_some())
                }
                CommandV1::CrowdFigures { crowd, figures } => {
                    if figures.len() > crate::MAX_CROWD as usize {
                        return Err(format!("a crowd has at most {} figures", crate::MAX_CROWD));
                    }
                    // Thousands of figures would make a long record of every tick.
                    let mut digest = blake3::Hasher::new();
                    for figure in &figures {
                        let [x, y, z] = figure.position;
                        for value in [x, y, z, figure.yaw, figure.cycle] {
                            digest.update(&value.to_le_bytes());
                        }
                    }
                    let record = json!([
                        "crowd-figures",
                        crowd,
                        figures.len(),
                        digest.finalize().to_hex().as_str()
                    ]);
                    let before = self.crowd_figures.insert(crowd, figures.into());
                    (record, before.is_some())
                }
                CommandV1::Cameras(cameras) => {
                    let record = json!(["cameras", cameras]);
                    let before = self.cameras.replace(cameras);
                    (record, before.is_some())
                }
                CommandV1::Animation { entity, play } => {
                    let record = json!([
                        "animation",
                        entity,
                        play.clip,
                        play.blend_ticks,
                        play.start_tick,
                        play.restart
                    ]);
                    let before = self.animations.insert(
                        entity,
                        crate::ClipPlay {
                            clip: play.clip,
                            blend_ticks: play.blend_ticks,
                            start_tick: play.start_tick,
                            restart: play.restart,
                        },
                    );
                    (record, before.is_some())
                }
                CommandV1::Highlight(ids) => {
                    let record = json!(["highlight", ids]);
                    let before = self.highlight.replace(ids);
                    (record, before.is_some())
                }
                CommandV1::Retain {
                    key,
                    asset,
                    scenes,
                    evictable,
                } => {
                    let record = json!(["retain", key, asset, scenes, evictable]);
                    let retained = serde_json::from_value(
                        json!({"asset":asset,"scenes":scenes,"evictable":evictable}),
                    )
                    .map_err(|error| format!("invalid retention: {error}"))?;
                    let before = self.retain.insert(key, retained);
                    (record, before.is_some())
                }
                CommandV1::FitCamera { camera, fit } => {
                    let target = crate::FitTarget {
                        volume: fit
                            .volume
                            .map(|[center, size]| crate::FitBox { center, size }),
                        rect: fit.rect,
                    };
                    let record = json!(["fit-camera", camera, fit.volume, fit.rect]);
                    let before = self.camera_fits.insert(camera, target);
                    (record, before.is_some())
                }
                CommandV1::Release(key) => {
                    let repeated = self.release.contains(&key);
                    self.release.push(key.clone());
                    (json!(["release", key]), repeated)
                }
                CommandV1::Stream(ids) => {
                    let record = json!(["stream", ids]);
                    (record, self.stream.replace(ids).is_some())
                }
                CommandV1::ScheduleTimer { id: timer, ticks } => {
                    let record = json!(["schedule-timer", timer, ticks]);
                    self.timers.schedule(id, timer, self.tick, ticks)?;
                    (record, false)
                }
                CommandV1::CancelTimer(timer) => {
                    self.timers.cancel(id, &timer)?;
                    (json!(["cancel-timer", timer]), false)
                }
                CommandV1::WaitForAssets {
                    id: batch,
                    ticks,
                    assets,
                } => {
                    let record = json!(["wait-for-assets", batch, ticks, assets]);
                    self.asset_batches
                        .schedule(id, batch, self.tick, ticks, assets)?;
                    (record, false)
                }
                CommandV1::CancelAssetBatch(batch) => {
                    self.asset_batches.cancel(id, &batch)?;
                    (json!(["cancel-asset-batch", batch]), false)
                }
                CommandV1::Poses(poses) => {
                    if poses.len() > 4096 {
                        return Err("one pose batch may contain at most 4096 entities".into());
                    }
                    let record = json!([
                        "poses",
                        poses
                            .iter()
                            .map(|(id, pose)| (
                                id.clone(),
                                [
                                    pose.position[0],
                                    pose.position[1],
                                    pose.position[2],
                                    pose.yaw
                                ]
                            ))
                            .collect::<BTreeMap<_, _>>()
                    ]);
                    let mut repeated = false;
                    for (entity, pose) in poses {
                        let [x, y, z] = pose.position;
                        repeated |= self.poses.insert(entity, [x, y, z, pose.yaw]).is_some();
                    }
                    (record, repeated)
                }
                CommandV1::Rotations(rotations) => {
                    if rotations.len() > 4096 {
                        return Err("one rotation batch may contain at most 4096 entities".into());
                    }
                    let record = json!(["rotations", rotations]);
                    let mut repeated = false;
                    for (entity, turn) in rotations {
                        repeated |= self.rotations.insert(entity, turn).is_some();
                    }
                    (record, repeated)
                }
                CommandV1::Present(cues) => {
                    let record = json!([
                        "present",
                        cues.iter()
                            .map(|cue| json!({"text":cue.text,"ticks":cue.ticks}))
                            .collect::<Vec<_>>()
                    ]);
                    let cues = cues
                        .into_iter()
                        .map(|cue| {
                            serde_json::from_value(json!({"text":cue.text,"ticks":cue.ticks}))
                                .map_err(|error| format!("invalid presentation cue: {error}"))
                        })
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    let before = self.present.replace(cues);
                    (record, before.is_some())
                }
                CommandV1::SpatialSound { asset, position } => {
                    let sound = json!({"asset":asset,"position":position});
                    let record = json!(["spatial-sound", sound]);
                    let before = self.spatial_sound.replace(sound);
                    (record, before.is_some())
                }
                CommandV1::EmitParticles(bursts) => {
                    let values = bursts.iter().map(|burst| json!({
                        "emitter":burst.emitter, "position":burst.position, "count":burst.count
                    })).collect::<Vec<_>>();
                    let parsed = values
                        .iter()
                        .cloned()
                        .map(serde_json::from_value)
                        .collect::<std::result::Result<Vec<_>, _>>()
                        .map_err(|error| format!("invalid particle burst: {error}"))?;
                    let repeated = self.emit_particles.replace(parsed).is_some();
                    (json!(["emit-particles", values]), repeated)
                }
                CommandV1::MaterialParams { entity, params } => {
                    use rgine_module_api::MaterialParamV1;
                    if params.len() > crate::MAX_MATERIAL_PARAMS {
                        return Err("too many material parameters".into());
                    }
                    let overrides: crate::MaterialOverrides = params
                        .into_iter()
                        .map(|(name, value)| {
                            let value = match value {
                                MaterialParamV1::Number(value) => {
                                    crate::MaterialParam::Number(value)
                                }
                                MaterialParamV1::Vector(values) => {
                                    crate::MaterialParam::Vector(values)
                                }
                            };
                            (name, value)
                        })
                        .collect();
                    let record = json!(["material-params", entity, overrides]);
                    let before = self.material_params.insert(entity, overrides);
                    (record, before.is_some())
                }
                CommandV1::Log(message) => {
                    if message.len() > 4096 {
                        return Err("a log entry exceeds 4096 bytes".into());
                    }
                    self.logs.push((id.into(), message.clone()));
                    (json!(["log", message]), false)
                }
                CommandV1::Physics(commands) => {
                    let mut map = serde_json::Map::new();
                    for (id, command) in commands {
                        let op = match command.op {
                            rgine_module_api::PhysicsOpV1::Move => "move",
                            rgine_module_api::PhysicsOpV1::Velocity => "velocity",
                            rgine_module_api::PhysicsOpV1::Impulse => "impulse",
                        };
                        map.insert(id, json!({"op":op,"vector":command.vector}));
                    }
                    let value = Value::Object(map);
                    let record = json!(["physics", value]);
                    let before = self.physics.replace(value);
                    (record, before.is_some())
                }
                CommandV1::SavePhysics => {
                    let repeated = self.save_physics;
                    self.save_physics = true;
                    (json!(["save-physics"]), repeated)
                }
                CommandV1::RestorePhysics(physics) => {
                    let record = json!(["restore-physics", physics]);
                    let before = self.restore_physics.replace(physics);
                    (record, before.is_some())
                }
                CommandV1::Service(service) => {
                    let record = json!(["service", service.capability, service.attempt]);
                    let service = serde_json::from_value(json!({
                        "capability":service.capability,"attempt":service.attempt
                    }))
                    .map_err(|error| format!("invalid service request: {error}"))?;
                    let before = self.service.replace(service);
                    (record, before.is_some())
                }
                _ => return Err("unknown request".into()),
            };
            if repeated {
                return Err(format!("{record} repeats a request of this tick"));
            }
            Ok(record)
        }
    }

    fn view(controls: &ControlView) -> ControlsV1 {
        let axes = controls.axes.iter().map(|(name, value)| {
            let value = match *value {
                crate::AxisValue::Axis(value) => [value, 0.],
                crate::AxisValue::Stick(value) => value,
            };
            (name.clone(), value)
        });
        ControlsV1 {
            actions: controls.actions.clone(),
            held: controls.held.clone(),
            released: controls.released.clone(),
            movement: controls.movement,
            look: controls.look,
            axes: axes.collect(),
        }
    }

    fn seed(frame: &Snapshot, id: &str, phase: PhaseV1) -> u64 {
        let mut hash = blake3::Hasher::new();
        hash.update(&frame.seed.to_le_bytes())
            .update(&frame.tick.to_le_bytes())
            .update(&[phase as u8])
            .update(id.as_bytes());
        let bytes = hash.finalize();
        u64::from_le_bytes(bytes.as_bytes()[..8].try_into().expect("eight bytes"))
    }

    fn poses(scene: &crate::Scene, frame: &Snapshot) -> BTreeMap<String, PoseV1> {
        let movable = scene.entities.iter().filter(|entity| entity.movable);
        movable
            .map(|entity| {
                let pose = match frame.poses.get(&entity.id) {
                    Some(&[x, y, z, yaw]) => PoseV1 {
                        position: [x, y, z],
                        yaw,
                    },
                    None => PoseV1 {
                        position: entity.position.map(f64::from),
                        yaw: 0.,
                    },
                };
                (entity.id.clone(), pose)
            })
            .collect()
    }

    #[cfg(test)]
    mod request_tests {
        use super::*;
        use rgine_module_api::{ClipPlayV1, CrowdControlV1, ServiceRequestV1, TileEditV1};

        #[test]
        fn clip_and_highlight_requests_check_capabilities_and_repetitions() {
            let mut tick = ModuleTick::default();
            let play = ClipPlayV1 {
                clip: "lean".into(),
                blend_ticks: 10,
                start_tick: 0,
                restart: false,
            };
            let none = |_name: &str| false;
            assert!(
                tick.request(
                    "probe",
                    &none,
                    true,
                    CommandV1::Animation {
                        entity: "flag".into(),
                        play: play.clone(),
                    }
                )
                .unwrap_err()
                .contains("capability presentation")
            );
            assert!(tick.animations.is_empty());
            let present = |name: &str| name == "presentation";
            tick.request(
                "probe",
                &present,
                true,
                CommandV1::Animation {
                    entity: "flag".into(),
                    play: play.clone(),
                },
            )
            .unwrap();
            assert!(
                tick.request(
                    "probe",
                    &present,
                    true,
                    CommandV1::Animation {
                        entity: "flag".into(),
                        play,
                    }
                )
                .unwrap_err()
                .contains("repeats")
            );
            tick.request(
                "probe",
                &present,
                true,
                CommandV1::Highlight(vec!["crate".into()]),
            )
            .unwrap();
            assert!(
                tick.request("probe", &present, true, CommandV1::Highlight(vec![]))
                    .unwrap_err()
                    .contains("repeats")
            );
        }

        #[test]
        fn presentation_and_service_requests_are_bounded_and_capability_checked() {
            let mut tick = ModuleTick::default();
            let present = |name: &str| name == "presentation";
            let missing = tick.request(
                "probe",
                &present,
                true,
                CommandV1::Service(ServiceRequestV1 {
                    capability: "rewarded_ads".into(),
                    attempt: "reward-7".into(),
                }),
            );
            assert!(missing.unwrap_err().contains("capability services"));
            assert_eq!(
                tick.request(
                    "probe",
                    &present,
                    true,
                    CommandV1::Frame {
                        entity: "hero".into(),
                        index: 2,
                    }
                )
                .unwrap(),
                json!(["frame", "hero", 2])
            );
            assert!(
                tick.request(
                    "probe",
                    &present,
                    true,
                    CommandV1::Frame {
                        entity: "hero".into(),
                        index: 3,
                    }
                )
                .unwrap_err()
                .contains("repeats")
            );
            tick.request(
                "probe",
                &present,
                true,
                CommandV1::Active {
                    entity: "door".into(),
                    active: false,
                },
            )
            .unwrap();
            tick.request(
                "probe",
                &present,
                true,
                CommandV1::Sprites(vec![[0, 0, 16, 16, 20, 30]]),
            )
            .unwrap();
            tick.request(
                "probe",
                &present,
                true,
                CommandV1::TilemapOffset([-20, -30]),
            )
            .unwrap();
            tick.request(
                "probe",
                &present,
                true,
                CommandV1::Tiles(vec![TileEditV1 {
                    layer: "ground".into(),
                    cell: [2, 3],
                    tile: 4,
                }]),
            )
            .unwrap();
            tick.request(
                "probe",
                &present,
                true,
                CommandV1::Crowds(BTreeMap::from([(
                    "people".into(),
                    CrowdControlV1 {
                        count: Some(2),
                        tick: Some(7.),
                    },
                )])),
            )
            .unwrap();
            tick.request(
                "probe",
                &present,
                true,
                CommandV1::Cameras(BTreeMap::from([("map".into(), [0., 10., 0., 0., -90.])])),
            )
            .unwrap();
            assert_eq!(tick.frames["hero"], 3);
            assert!(!tick.active["door"]);
            assert_eq!(
                tick.sprites.as_ref().unwrap()[0],
                crate::Sprite::Rect([0, 0, 16, 16, 20, 30])
            );
            let service = |name: &str| name == "services";
            tick.request(
                "probe",
                &service,
                true,
                CommandV1::Service(ServiceRequestV1 {
                    capability: "rewarded_ads".into(),
                    attempt: "reward-7".into(),
                }),
            )
            .unwrap();
            assert_eq!(tick.service.unwrap().attempt, "reward-7");
        }
    }
}
