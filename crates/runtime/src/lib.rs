//! Shared simulation and project data for Rgine hosts.
mod animation;
mod asset_packs;
mod assets;
#[cfg(not(target_arch = "wasm32"))]
mod audio;
mod audio_cue;
mod build_profile;
mod camera_fit;
mod controls;
mod crowd;
mod display;
#[cfg(all(feature = "asset-packs", not(target_arch = "wasm32")))]
mod download_packs;
mod failure;
mod foot_ik;
pub mod formats;
mod gamepad;
mod graphics;
mod input_map;
mod input_settings;
#[cfg(feature = "scene-inspector")]
mod inspector;
mod lights;
mod loading;
mod log;
mod material;
mod math;
mod memory;
mod modules;
mod motion;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(all(feature = "asset-packs", not(target_arch = "wasm32")))]
mod pack_codec;
#[cfg(all(feature = "asset-packs", not(target_arch = "wasm32")))]
mod pack_files;
mod particles;
mod pcm;
#[cfg(feature = "physics-2d")]
mod physics2d;
#[cfg(feature = "physics-3d")]
mod physics3d;
#[cfg(all(test, any(feature = "physics-2d", feature = "physics-3d")))]
mod physics_event_tests;
#[cfg(any(feature = "physics-2d", feature = "physics-3d"))]
mod physics_events;
#[cfg(all(
    feature = "scene-inspector",
    any(feature = "physics-2d", feature = "physics-3d")
))]
mod physics_inspector;
#[cfg(any(feature = "physics-2d", feature = "physics-3d"))]
pub mod physics_scene;
mod presentation_pool;
mod project;
#[cfg(all(not(target_arch = "wasm32"), feature = "sqlite"))]
pub mod saves;
mod scene_state;
mod services;
mod session;
mod spatial_audio;
mod sprite;
mod text_icon;
mod tier;
mod tilemap;
mod walk_grid;

pub use animation::{Clip, ClipPlay, Influence, Joint, Skeleton, Skin, Track, VertexWeights};
pub use asset_packs::AssetBundles;
pub use assets::*;
#[cfg(not(target_arch = "wasm32"))]
pub use audio::*;
pub use audio_cue::{AudioCue, SoundPlayback};
pub use build_profile::{
    BuildMode, BuildOptions, BuildProfile, Distribution, ExportTarget, Orientation,
    valid_android_id,
};
pub use camera_fit::{
    CAMERA_FAR, CAMERA_NEAR, CameraAreas, CameraFit, FitBox, FitTarget, Fitted, Lens,
    MAX_CAMERA_AREAS, ShownCamera, SpriteFit,
};
pub use controls::{ActionSource, AxisValue, PlayerInput, PlayerStatus};
pub use crowd::{
    Crowd, CrowdControl, CrowdFigure, CrowdFigures, CrowdGroups, CrowdMember, CrowdPath, CrowdPose,
    MAX_CROWD, avoid_overlaps,
};
pub use display::*;
pub use failure::{
    BuildIdentity, Defect, FailureReport, PanicRecord, Pool, error_code, install_panic_hook,
    report_email_uri, take_panic, valid_report_email,
};
pub use foot_ik::FootIk;
pub use gamepad::{Gamepad, STANDARD_BUTTONS};
pub use graphics::*;
pub use input_map::{
    ControlRow, DeviceClass, InputMapper, MappingReport, MenuStep, PREFERENCES, PlayerReport,
};
pub use input_settings::{
    Binding, Bindings, Channel, ChannelKind, Control, ControlKind, ControllerInput,
    ControllerMapping, Direction, InputSettings, Join, Layout, MAX_PLAYERS, PlayerBindings,
    RemapStyle, ResolvedBinding, Stick,
};
#[cfg(feature = "scene-inspector")]
pub use inspector::InspectorEdit;
pub use lights::{Light2d, LightSpace2d, Lighting2d, LocalLight, MAX_LOCAL_LIGHTS};
pub use loading::*;
pub use log::{Level, Log, LoggedError, Record};
pub use material::{
    Blend, CustomMaterial, MAX_MATERIAL_PARAMS, MaterialOverrides, MaterialParam, MaterialTier,
    ShaderMaterial,
};
pub use memory::{
    GPU_MATERIAL_LIGHT_BYTES, GPU_PARTICLE_RECORD_BYTES, GPU_POSE_BYTES, GPU_VERTEX_BYTES, GpuWork,
    MemoryLimits, scene_gpu_bytes,
};
#[cfg(feature = "game-modules")]
pub use modules::{LinkedModule, linked_modules};
pub use modules::{MODULE_CAPABILITIES, ModuleCost, NativeModule};
#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
pub use particles::{
    ContinuousEmission, Emitter, ParticleBurst, ParticleDraw, ParticleRevision, ParticleSpawn,
    ParticleVisual, Particles,
};
#[cfg(any(feature = "physics-2d", feature = "physics-3d"))]
pub use physics_events::{PhysicsEvent, PhysicsEventKind};
#[cfg(all(
    feature = "scene-inspector",
    any(feature = "physics-2d", feature = "physics-3d")
))]
pub use physics_inspector::InspectorBodyEdit;
#[cfg(feature = "physics-2d")]
pub use physics2d::*;
#[cfg(feature = "physics-3d")]
pub use physics3d::*;
pub use presentation_pool::*;
pub use project::*;
pub use scene_state::SceneState;
pub use services::{
    Capability, RewardProvider, RewardStatus, ServiceConfig, ServiceRequest, ServiceResult,
};
pub use session::*;
pub use spatial_audio::{SpatialSound, SpatialVoice};
pub use sprite::{Sprite, StyledSprite};
pub use text_icon::{MAX_TEXT_ICON_SIZE, TextIcon};
pub use tier::{Tier, TierRange};
pub use tilemap::{TileChunk, TileEdit, TileLayer, TilePhase, Tilemap, TilemapState};
pub use walk_grid::WalkGrid;
#[cfg(all(feature = "asset-packs", not(target_arch = "wasm32")))]
pub use {download_packs::*, pack_codec::*, pack_files::*};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

pub fn replay(project: Project, name: &str, seed: Option<u32>) -> Result<Value> {
    let scenario = project
        .tests
        .get(name)
        .with_context(|| format!("unknown scenario {name}"))?
        .clone();
    replay_scenario(project, name, &scenario, seed)
}

/// Keep the scenario outside the cooked inventory so shipping never requires test files.
pub fn replay_scenario(
    project: Project,
    name: &str,
    scenario: &Scenario,
    seed: Option<u32>,
) -> Result<Value> {
    replay_with_progress(project, name, scenario, seed, |_, _| Ok(()), |_| Ok(()))
}

/// Hosts may report progress or cancel between fixed simulation ticks, and
/// `observe` checks the entry state and every committed tick.
pub fn replay_with_progress(
    project: Project,
    name: &str,
    scenario: &Scenario,
    seed: Option<u32>,
    progress: impl FnMut(u64, u64) -> Result<()>,
    observe: impl FnMut(&Session) -> Result<()>,
) -> Result<Value> {
    let mut session = Session::start(project, seed.unwrap_or(scenario.seed))?;
    run_scenario(&mut session, name, scenario, progress, observe)
}

trait ReplayDriver {
    fn advance(&mut self, input: &Input, check: impl FnMut() -> Result<()>) -> Result<()>;
    fn current(&self) -> &Session;
    /// Report entries that the last tick dropped from a full pool.
    fn check_pools(&mut self) -> Result<()>;
}

impl ReplayDriver for Session {
    fn advance(&mut self, input: &Input, _check: impl FnMut() -> Result<()>) -> Result<()> {
        self.step(input)
    }

    fn current(&self) -> &Session {
        self
    }

    fn check_pools(&mut self) -> Result<()> {
        Session::check_pools(self)
    }
}

fn run_scenario(
    driver: &mut impl ReplayDriver,
    name: &str,
    scenario: &Scenario,
    progress: impl FnMut(u64, u64) -> Result<()>,
    observe: impl FnMut(&Session) -> Result<()>,
) -> Result<Value> {
    let result = run_steps(driver, name, scenario, progress, observe);
    let log = driver.current().log();
    let mut result = result.map_err(|error| LoggedError::attach(error, log))?;
    let modules = driver.current().project.module_set();
    if !modules.is_empty() {
        result["modules"] = json!(modules);
    }
    if log.records().len() > 0 {
        result["log"] = json!(log.records().collect::<Vec<_>>());
    }
    Ok(result)
}

fn run_steps(
    driver: &mut impl ReplayDriver,
    name: &str,
    scenario: &Scenario,
    mut progress: impl FnMut(u64, u64) -> Result<()>,
    mut observe: impl FnMut(&Session) -> Result<()>,
) -> Result<Value> {
    observe(driver.current())?;
    let total = scenario
        .steps
        .iter()
        .map(|step| u64::from(step.ticks))
        .sum();
    let mut ticks = 0;
    let mut assertions = 0;
    for (index, step) in scenario.steps.iter().enumerate() {
        progress(ticks, total)?;
        driver
            .advance(&step.input, || progress(ticks, total))
            .with_context(|| format!("step {index}"))?;
        driver
            .check_pools()
            .and_then(|()| observe(driver.current()))
            .with_context(|| format!("step {index}"))?;
        ticks += 1;
        let held = step.input.held();
        for _ in 1..step.ticks {
            if ticks % 32 == 0 {
                progress(ticks, total)?;
            }
            driver
                .advance(&held, || progress(ticks, total))
                .and_then(|()| driver.check_pools())
                .and_then(|()| observe(driver.current()))
                .with_context(|| format!("step {index}"))?;
            ticks += 1;
        }
        let session = driver.current();
        let snapshot = session.snapshot();
        for (pointer, expected) in &step.expect {
            let actual = snapshot
                .pointer(pointer)
                .with_context(|| format!("step {index}: missing {pointer}"))?;
            ensure!(
                replay_value_eq(actual, expected),
                "{name} step {index} tick {}: {pointer} expected {expected}, got {actual}",
                session.frame.tick
            );
            assertions += 1;
        }
    }
    Ok(json!({"scenario":name,"assertions":assertions,"snapshot":driver.current().snapshot()}))
}

/// Browser JSON and Rust module state can encode the same exact number as
/// either a float or an integer. Keep all other comparisons exact.
fn replay_value_eq(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) if a.is_f64() != b.is_f64() => {
            const MAX_EXACT_INTEGER: f64 = 9_007_199_254_740_991.;
            match (a.as_f64(), b.as_f64()) {
                (Some(a), Some(b)) => a.abs() <= MAX_EXACT_INTEGER && a == b,
                _ => false,
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| replay_value_eq(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter().all(|(key, value)| {
                    b.get(key)
                        .is_some_and(|expected| replay_value_eq(value, expected))
                })
        }
        _ => actual == expected,
    }
}
