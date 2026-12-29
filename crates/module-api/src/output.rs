use crate::{MAX_COMMANDS, Map, ModuleErrorV1, PoseV1, StateV1};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct TileEditV1 {
    pub layer: String,
    pub cell: [i32; 2],
    pub tile: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CrowdControlV1 {
    pub count: Option<u32>,
    pub tick: Option<f64>,
}

/// One figure of a crowd that the module moves itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CrowdFigureV1 {
    pub position: [f32; 3],
    /// Rotation around Y in degrees, as in [`PoseV1`].
    pub yaw: f32,
    /// How far the figure is through its mesh frames, from 0 to 1.
    pub cycle: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceRequestV1 {
    pub capability: String,
    pub attempt: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipPlayV1 {
    pub clip: String,
    pub blend_ticks: u32,
    pub start_tick: u32,
    pub restart: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresentationCueV1 {
    pub text: String,
    pub ticks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysicsOpV1 {
    Move,
    Velocity,
    Impulse,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhysicsCommandV1 {
    pub op: PhysicsOpV1,
    pub vector: Vec<f64>,
}

/// One burst from an emitter declared by the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleBurstV1 {
    pub emitter: String,
    pub position: [f32; 2],
    pub count: usize,
}

/// Scalar or two-to-four-component material parameter.
#[derive(Clone, Debug, PartialEq)]
pub enum MaterialParamV1 {
    Number(f32),
    Vector(Vec<f32>),
}

/// The part of the world or the sprites that a camera keeps in its HUD area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraFitV1 {
    /// Center and size of a box in the world.
    pub volume: Option<[[f32; 3]; 2]>,
    /// Left, top, width and height in the coordinates of the sprites.
    pub rect: Option<[f32; 4]>,
}

/// A rectangle with an optional alternate atlas and drawing transforms.
#[derive(Clone, Debug, PartialEq)]
pub struct StyledSpriteV1 {
    pub rect: [i32; 6],
    pub atlas: Option<String>,
    pub rotation: f32,
    pub pivot: Option<[f32; 2]>,
    pub scale: [f32; 2],
    pub flip: [bool; 2],
    pub tint: [f32; 3],
    pub opacity: f32,
}

impl StyledSpriteV1 {
    pub fn new(rect: [i32; 6]) -> Self {
        Self {
            rect,
            atlas: None,
            rotation: 0.,
            pivot: None,
            scale: [1.; 2],
            flip: [false; 2],
            tint: [1.; 3],
            opacity: 1.,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpriteV1 {
    Rect([i32; 6]),
    Styled(StyledSpriteV1),
}

/// A request that the engine checks and applies after the whole tick succeeds.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum CommandV1 {
    /// Project the owner's state to the scene HUD and inspector.
    SceneState(Value),
    /// Project per-screen presentation state without changing shared gameplay.
    ViewState(Value),
    /// Enter another declared scene after this tick.
    Transition(String),
    /// Save the game with the state that this tick commits. Needs `checkpoint`.
    Checkpoint,
    /// Save scene-owned data together with module states. Only the scene owner
    /// may request it, and it needs `checkpoint`.
    CheckpointData(Value),
    /// Place a movable entity for this tick. Needs `presentation`.
    Pose { entity: String, pose: PoseV1 },
    /// Place the main camera: position, then yaw and pitch in degrees. Needs
    /// `presentation`.
    Camera([f64; 5]),
    /// Play a sound asset or an audio cue. Needs `presentation`.
    Sound(String),
    /// Select a mesh frame for an entity. Needs `presentation`.
    Frame { entity: String, index: u32 },
    /// Enable or disable a scene entity. Needs `presentation`.
    Active { entity: String, active: bool },
    /// Draw rectangles from the scene's default sprite atlas. Needs `presentation`.
    Sprites(Vec<[i32; 6]>),
    /// Draw plain and styled sprites in the given order.
    DrawSprites(Vec<SpriteV1>),
    /// Scroll sprites in logical pixels.
    SpriteCamera([i32; 2]),
    /// Move the scene tilemap in logical pixels. Needs `presentation`.
    TilemapOffset([i32; 2]),
    /// Replace edited tiles of the scene tilemap. Needs `presentation`.
    Tiles(Vec<TileEditV1>),
    /// Drive named crowds with deterministic counts and clocks. Needs `presentation`.
    Crowds(Map<String, CrowdControlV1>),
    /// Place every figure of a crowd for this tick, instead of walking it along
    /// its paths. A figure keeps its look and its motion between ticks by its
    /// place in the list. Needs `presentation`.
    CrowdFigures {
        crowd: String,
        figures: Vec<CrowdFigureV1>,
    },
    /// Set the poses of secondary cameras. Needs `presentation`.
    Cameras(Map<String, [f64; 5]>),
    /// Change what a camera shows in its HUD area, for this tick. The camera needs a
    /// `fit` in its scene. Needs `presentation`.
    FitCamera { camera: String, fit: CameraFitV1 },
    /// Select a skeleton clip for one entity. Needs `presentation`.
    Animation { entity: String, play: ClipPlayV1 },
    /// Outline scene entities in the listed order. Needs `presentation`.
    Highlight(Vec<String>),
    /// Hold a declared asset beyond this scene. Needs `presentation`.
    Retain {
        key: String,
        asset: String,
        scenes: Option<u32>,
        evictable: bool,
    },
    /// Release a named retention lease. Needs `presentation`.
    Release(String),
    /// Replace the current scene's explicitly streamed assets.
    Stream(Vec<String>),
    /// Fire once after a positive number of simulation ticks. Replaces a
    /// pending timer with the same ID in this module. Needs `timers`.
    ScheduleTimer { id: String, ticks: u32 },
    /// Cancel this module's pending timer by ID. Needs `timers`.
    CancelTimer(String),
    /// Join a batch of scene assets at a future simulation tick. Assets stay
    /// resident until the batch is cancelled or the scene ends. Needs `asset-waits`.
    WaitForAssets {
        id: String,
        ticks: u32,
        assets: Vec<String>,
    },
    /// Cancel this module's pending or resident asset batch. Needs `asset-waits`.
    CancelAssetBatch(String),
    /// Set many movable poses in one bounded request. Needs `presentation`.
    Poses(Map<String, PoseV1>),
    /// Turn movable meshes in any direction, for this tick. Each value is a
    /// quaternion as x, y, z and w of length 1. It turns the mesh around its
    /// origin before the yaw of its pose does. Needs `presentation`.
    Rotations(Map<String, [f64; 4]>),
    /// Show temporary text without saving it. Needs `presentation`.
    Present(Vec<PresentationCueV1>),
    /// Play a positioned sound asset. Needs `presentation`.
    SpatialSound { asset: String, position: [f64; 3] },
    /// Emit scene particles. Needs `presentation`.
    EmitParticles(Vec<ParticleBurstV1>),
    /// Set one entity's material overrides for this frame. Needs `presentation`.
    MaterialParams {
        entity: String,
        params: Map<String, MaterialParamV1>,
    },
    /// Write a bounded development log entry after its step, scene entry or
    /// reload commits. Release players drop it.
    Log(String),
    /// Apply a batch of declared physics body commands. Needs `physics`.
    Physics(Map<String, PhysicsCommandV1>),
    /// Save the physics journal with a checkpoint. Needs `physics` and `checkpoint`.
    SavePhysics,
    /// Restore physics from a saved journal. Needs `physics`.
    RestorePhysics(Value),
    /// Ask an optional platform service to start an attempt. Needs `services`.
    Service(ServiceRequestV1),
}

/// The result of one update. Nothing in it takes effect if any participant of
/// the tick fails.
#[derive(Clone, Debug, PartialEq)]
pub struct TickOutputV1 {
    state: StateV1,
    commands: Vec<CommandV1>,
}

impl TickOutputV1 {
    pub fn state(value: Value) -> Self {
        StateV1::new(value).into()
    }

    /// Add a request. A tick accepts up to 256 of them from one module.
    pub fn request(&mut self, command: CommandV1) -> Result<(), ModuleErrorV1> {
        if self.commands.len() == MAX_COMMANDS {
            return Err(ModuleErrorV1::new(
                "too-many-commands",
                format!("a tick accepts {MAX_COMMANDS} commands from one module"),
            ));
        }
        self.commands.push(command);
        Ok(())
    }

    pub fn request_checkpoint(&mut self) -> Result<(), ModuleErrorV1> {
        self.request(CommandV1::Checkpoint)
    }

    pub fn into_parts(self) -> (StateV1, Vec<CommandV1>) {
        (self.state, self.commands)
    }
}

impl From<StateV1> for TickOutputV1 {
    fn from(state: StateV1) -> Self {
        Self {
            state,
            commands: Vec::new(),
        }
    }
}
