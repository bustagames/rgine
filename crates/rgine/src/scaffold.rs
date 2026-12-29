//! Commands that start a project and add or move its files.
use crate::workspace::{Batch, Change, Workspace, atomic_create, ignore::add_new_project_rules};
use anyhow::{Context, Result, ensure};
use clap::{Args, Subcommand};
use rgine_runtime::{Components, Project};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

const SCENE: &str = r#"{
  "version": 1,
  "id": "main",
  "gameplay": "main",
  "data": {"prefix": "Pressed"},
  "ambient": [0.03, 0.05, 0.09],
  "entities": []
}
"#;

const GAME_CARGO: &str = r#"[package]
name = "gameplay"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
rgine-module-api = "1"
"#;

const GAME_RUST: &str = r#"use rgine_module_api::{CommandV1, GameModuleV1, ModuleErrorV1, StateV1,
    TickInputV1, TickOutputV1, export_module, json};

#[derive(Default)]
struct Main;

impl GameModuleV1 for Main {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let presses = state.whole("presses").unwrap_or(0)
            + u64::from(input.action("start"));
        let prefix = input.data.as_ref().and_then(|data| data.get("prefix"))
            .and_then(|value| value.as_str())
            .or_else(|| state.get("prefix").and_then(|value| value.as_str()))
            .unwrap_or("Pressed");
        let next = json!({"presses": presses, "prefix":prefix,
            "label": format!("{prefix} {presses} times")});
        let mut output = TickOutputV1::state(next.clone());
        output.request(CommandV1::SceneState(next))?;
        Ok(output)
    }
}

export_module!("main", state_version = 1, Main);
"#;

const HUD: &str = r#"<style>
.label{position:absolute;left:24px;top:24px;width:320px;height:32px;color:#ffffff;font-size:20px}
.start{position:absolute;left:24px;top:72px;width:120px;height:44px;background:#2d6cdf;color:#ffffff;font-size:18px}
</style>
<div data-safe-area>
  <p class="label" data-bind="label"></p>
  <button class="start" data-action="start">Press</button>
</div>
"#;

const REPLAY: &str = r#"{
  "seed": 1,
  "steps": [
    {"expect": {"/state/presses": 0}},
    {"input": {"actions": ["start"]}, "expect": {"/state/presses": 1}}
  ]
}
"#;

#[derive(Args)]
pub struct New {
    /// Folder of the new project. It can exist, for example as an empty Git repository.
    folder: PathBuf,
    #[command(flatten)]
    project: NewProject,
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewProject {
    /// Defaults to the folder's name.
    #[arg(long)]
    name: Option<String>,
}

/// Write a small working project in the recommended layout.
pub fn new(options: New) -> Result<Value> {
    let folder = std::path::absolute(options.folder)?;
    let name = project_name(&folder, options.project)?;
    fs::create_dir_all(&folder)?;
    initialize(&Workspace::open(&folder)?, name)
}

pub fn new_in_workspace(workspace: &Workspace, options: NewProject) -> Result<Value> {
    let name = project_name(&workspace.0, options)?;
    initialize(workspace, name)
}

fn project_name(folder: &Path, options: NewProject) -> Result<String> {
    let name = match options.name {
        Some(name) => name,
        None => folder
            .file_name()
            .and_then(|name| name.to_str())
            .context("pass --name for this folder")?
            .to_owned(),
    };
    ensure!(!name.trim().is_empty(), "the project needs a name");
    Ok(name)
}

fn initialize(workspace: &Workspace, name: String) -> Result<Value> {
    let folder = &workspace.0;
    let manifest = format!(
        r#"version = 1
name = {}
description = "Describe the game for the people and agents who work on it."
entry = "main"
actions = ["start"]

[scenes]
main = "game/scenes/main.json"

[assets]
ui-main = {{ path = "game/ui/main.html" }}

[tests]
start = "game/tests/start.json"

[build_profiles.playtest]
mode = "development"
targets = ["web-static", "itch-html5-zip"]

[[modules]]
id = "main"
crate = "game/gameplay"
interface = "v1"
state_version = 1
scenes = ["main"]
"#,
        toml_edit::Value::from(name.as_str())
    );
    let files = [
        ("game/scenes/main.json", SCENE),
        ("game/gameplay/Cargo.toml", GAME_CARGO),
        ("game/gameplay/src/lib.rs", GAME_RUST),
        ("game/ui/main.html", HUD),
        ("game/tests/start.json", REPLAY),
        // Publish the manifest last so readers never see an incomplete project.
        ("game.toml", manifest.as_str()),
    ];
    Project::read(|path| {
        let file = files.iter().find(|(name, _)| *name == path);
        Ok(file.context("missing template file")?.1.into())
    })?;
    let (_transactions, _lock) = workspace.write_lock()?;
    let mut missing = Vec::new();
    for (name, content) in files {
        let path = workspace.edit_path(name)?;
        match fs::symlink_metadata(&path) {
            Ok(_) => ensure!(
                name != "game.toml" && fs::read(&path)? == content.as_bytes(),
                "{} already exists",
                path.display()
            ),
            Err(error) if error.kind() == ErrorKind::NotFound => missing.push((name, content)),
            Err(error) => return Err(error).with_context(|| path.display().to_string()),
        }
    }
    add_new_project_rules(folder)?;
    for (name, content) in missing {
        let path = workspace.edit_path(name)?;
        fs::create_dir_all(path.parent().expect("file inside the project"))?;
        atomic_create(&workspace.edit_path(name)?, content.as_bytes())
            .with_context(|| path.display().to_string())?;
    }
    let project = workspace.read_project(None)?;
    Ok(json!({
        "project":folder, "name":name, "revision":project.revision,
        "files":files.map(|(path, _)| path),
        "next":["rgine --project PROJECT modules build", "rgine --project PROJECT test --scenario start",
            "rgine --project PROJECT modules build --target web", "rgine --project PROJECT preview",
            "rgine --project PROJECT build --profile playtest"]
    }))
}

#[derive(Args)]
pub struct Create {
    #[command(subcommand)]
    kind: Kind,
    /// Show the changes without writing them.
    #[arg(long, global = true)]
    plan: bool,
}

#[derive(Subcommand)]
enum Kind {
    /// Create a scene owned by a Rust gameplay module.
    Scene {
        id: String,
        /// Defaults to game/scenes/ID.json, or to the root in a project without game/.
        #[arg(long)]
        path: Option<String>,
        /// A registered module ID. Defaults to the entry scene's owner.
        #[arg(long)]
        gameplay: Option<String>,
    },
    /// Create an empty prefab.
    Prefab {
        id: String,
        /// Defaults to game/prefabs/ID.json, or to the root in a project without game/.
        #[arg(long)]
        path: Option<String>,
    },
    /// Create the HUD of a scene.
    Hud {
        scene: String,
        /// Defaults to game/ui/SCENE.html, or to the root in a project without game/.
        #[arg(long)]
        path: Option<String>,
    },
}

pub fn create(workspace: &Workspace, options: Create) -> Result<Value> {
    let change = match options.kind {
        Kind::Scene { id, path, gameplay } => Change::CreateScene {
            scene: id,
            path,
            gameplay,
        },
        Kind::Prefab { id, path } => Change::CreatePrefab {
            prefab: id,
            path,
            components: Components::default(),
        },
        Kind::Hud { scene, path } => Change::CreateHud {
            scene,
            path,
            content: None,
        },
    };
    run(workspace, change, options.plan)
}

#[derive(Args)]
pub struct Move {
    /// Registered path relative to the project.
    from: String,
    /// New path, or a folder that ends with a slash.
    to: String,
    /// Show the changes without writing them.
    #[arg(long)]
    plan: bool,
}

pub fn move_file(workspace: &Workspace, options: Move) -> Result<Value> {
    let Move { from, mut to, plan } = options;
    if to.ends_with('/') {
        let name = Path::new(&from).file_name().and_then(|name| name.to_str());
        to.push_str(name.context("expected a file to move")?);
    }
    run(workspace, Change::MoveFile { from, to }, plan)
}

fn run(workspace: &Workspace, change: Change, plan: bool) -> Result<Value> {
    workspace.run_batch(
        Batch {
            changes: vec![change],
        },
        plan,
    )
}
