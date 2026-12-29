//! Legacy scene result types retained while engine commands move to Rust modules.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fmt, rc::Rc};

/// JSON scene state exposed to snapshots, saves and presentation.
#[derive(Clone)]
pub struct SceneState(Rc<Value>);

impl From<Value> for SceneState {
    fn from(value: Value) -> Self {
        Self(Rc::new(value))
    }
}
impl std::ops::Deref for SceneState {
    type Target = Value;
    fn deref(&self) -> &Value {
        &self.0
    }
}
impl fmt::Debug for SceneState {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(out)
    }
}
impl PartialEq for SceneState {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl Serialize for SceneState {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for SceneState {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Value::deserialize(deserializer).map(Self::from)
    }
}

/// Whether serialized JSON fits within a byte limit.
pub(crate) fn json_fits(value: &Value, limit: usize) -> bool {
    struct Room(usize);
    impl std::io::Write for Room {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 = self
                .0
                .checked_sub(bytes.len())
                .ok_or(std::io::ErrorKind::WriteZero)?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer(Room(limit), value).is_ok()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changes {
    #[cfg(any(feature = "physics-2d", feature = "physics-3d"))]
    #[serde(default)]
    pub physics: crate::physics_scene::Commands,
    #[cfg(any(feature = "physics-2d", feature = "physics-3d"))]
    #[serde(default)]
    pub save_physics: bool,
    #[cfg(any(feature = "physics-2d", feature = "physics-3d"))]
    pub(crate) restore_physics: Option<Value>,
    pub state: SceneState,
    pub stream: Option<Vec<String>>,
    #[serde(default)]
    pub retain: std::collections::BTreeMap<String, Retained>,
    #[serde(default)]
    pub release: Vec<String>,
    #[serde(default)]
    pub sprites: Vec<crate::Sprite>,
    #[serde(default, deserialize_with = "crate::sprite::camera")]
    pub sprite_camera: Option<[i32; 2]>,
    #[serde(default)]
    pub tiles: Vec<crate::TileEdit>,
    pub tilemap_offset: Option<[i32; 2]>,
    #[serde(default)]
    pub emit_particles: Vec<crate::ParticleBurst>,
    #[serde(default)]
    pub material_params: std::collections::BTreeMap<String, crate::MaterialOverrides>,
    #[serde(default)]
    pub poses: std::collections::BTreeMap<String, [f64; 4]>,
    /// Quaternions by entity ID. They turn a mesh before the yaw of its pose.
    #[serde(default)]
    pub rotations: std::collections::BTreeMap<String, [f64; 4]>,
    /// Mesh frames by entity ID. Entities left out show their `asset`.
    #[serde(default)]
    pub frames: std::collections::BTreeMap<String, u32>,
    #[serde(default)]
    pub crowds: std::collections::BTreeMap<String, crate::CrowdControl>,
    /// Figures that a module placed, by crowd ID.
    #[serde(skip)]
    pub crowd_figures: std::collections::BTreeMap<String, crate::CrowdFigures>,
    /// Clip selections by entity ID. Entities left out keep their clip.
    #[serde(default)]
    pub animations: std::collections::BTreeMap<String, crate::ClipPlay>,
    #[serde(default)]
    pub active: std::collections::BTreeMap<String, bool>,
    pub camera: Option<[f64; 5]>,
    /// Poses of the other cameras by ID.
    #[serde(default)]
    pub cameras: std::collections::BTreeMap<String, [f64; 5]>,
    /// What fitted cameras show in their area, by camera ID.
    #[serde(default)]
    pub camera_fits: std::collections::BTreeMap<String, crate::FitTarget>,
    /// Entity IDs outlined this tick, with the look of the scene's `outline`.
    #[serde(default)]
    pub highlight: Vec<String>,
    pub checkpoint: Option<Value>,
    pub scene: Option<String>,
    pub sound: Option<String>,
    pub spatial_sound: Option<Value>,
    #[serde(default)]
    pub services: Vec<crate::ServiceRequest>,
    #[serde(default)]
    pub(crate) present: Vec<crate::presentation_pool::PresentationCue>,
    /// The state of the `view` function, if it ran.
    #[serde(skip)]
    pub view_state: Option<SceneState>,
    /// What the native modules of the tick return.
    #[serde(skip)]
    pub(crate) modules: crate::modules::ModuleTick,
}

/// An asset ID, or a map that also says when the asset may go.
#[derive(Deserialize)]
#[serde(try_from = "Value")]
pub struct Retained {
    pub asset: String,
    pub until: crate::Retention,
}

impl TryFrom<Value> for Retained {
    type Error = String;

    fn try_from(value: Value) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            asset: String,
            scenes: Option<u32>,
            #[serde(default)]
            evictable: bool,
        }
        if let Value::String(asset) = value {
            return Ok(Self {
                asset,
                until: crate::Retention::default(),
            });
        }
        let Fields {
            asset,
            scenes,
            evictable,
        } = serde_json::from_value(value).map_err(|error| format!("retain: {error}"))?;
        if scenes == Some(0) {
            return Err("retain: scenes must be at least 1".into());
        }
        let until = crate::Retention { scenes, evictable };
        Ok(Self { asset, until })
    }
}
