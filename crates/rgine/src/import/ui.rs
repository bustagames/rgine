//! Versioned UI library and HUD conversion, isolated from the shipped runtime.
use crate::workspace::Workspace;
use anyhow::{Context, Result, ensure};
use clap::Args;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

#[derive(Args, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    /// Project-relative folder of serialized prefabs, or a converted library with --layout.
    #[arg(long)]
    source: String,
    /// Dedicated project-relative output folder. Local edits block replacement.
    #[arg(long)]
    output: String,
    /// Version of the serialized UI adapter. Currently 1.
    #[arg(long)]
    adapter_version: u32,
    /// Optional project-relative JSON screen to compose from a converted library.
    #[arg(long)]
    layout: Option<String>,
    /// Optional font metrics asset, relative to the source folder.
    #[arg(long, requires = "font_atlas")]
    font: Option<String>,
    /// Corresponding glyph atlas PNG relative to the source folder.
    #[arg(long, requires = "font")]
    font_atlas: Option<String>,
}

#[derive(Args)]
pub struct Options {
    #[command(flatten)]
    request: Request,
    #[arg(long, conflicts_with = "apply", required_unless_present = "apply")]
    plan: bool,
    #[arg(long)]
    apply: bool,
    #[arg(long, requires = "apply")]
    source_hash: Option<String>,
    #[arg(long, requires = "apply")]
    revision: Option<String>,
    #[arg(long, requires = "apply")]
    next_revision: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Apply {
    request: Request,
    source_hash: String,
    revision: String,
    next_revision: String,
}

pub fn plan(workspace: &Workspace, request: Request) -> Result<Value> {
    run(
        workspace,
        Options {
            request,
            plan: true,
            apply: false,
            source_hash: None,
            revision: None,
            next_revision: None,
        },
    )
}

pub fn apply(workspace: &Workspace, expected: Apply) -> Result<Value> {
    run(
        workspace,
        Options {
            request: expected.request,
            plan: false,
            apply: true,
            source_hash: Some(expected.source_hash),
            revision: Some(expected.revision),
            next_revision: Some(expected.next_revision),
        },
    )
}

pub fn run(workspace: &Workspace, options: Options) -> Result<Value> {
    ensure!(
        options.request.adapter_version == 1,
        "unsupported UI adapter version"
    );
    ensure!(
        options.apply
            || (options.source_hash.is_none()
                && options.revision.is_none()
                && options.next_revision.is_none()),
        "revision and source checks require --apply"
    );
    let (_dir, _lock) = workspace.write_lock()?;
    let temp = workspace.artifacts()?.join("temp");
    let tools = tempfile::tempdir_in(&temp)?;
    for (name, code) in [
        ("driver.py", include_str!("ui/driver.py")),
        ("adapter.py", include_str!("ui/adapter.py")),
        ("compose.py", include_str!("ui/compose.py")),
        ("textures.py", include_str!("ui/textures.py")),
        ("layout.py", include_str!("ui/layout.py")),
    ] {
        fs::write(tools.path().join(name), code)?;
    }
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.toolchain/python");
    let python = std::env::var_os("RGINE_IMPORT_PYTHON")
        .unwrap_or_else(|| if cfg!(windows) { "python" } else { "python3" }.into());
    let mut child = Command::new(python)
        .args(["-I", "-B"])
        .arg(tools.path().join("driver.py"))
        .arg(packages)
        .current_dir(&workspace.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("UI import requires Python 3.11+, PyYAML and Pillow")?;
    let input = serde_json::json!({
        "request":options.request, "apply":options.apply, "sourceHash":options.source_hash,
        "revision":options.revision, "nextRevision":options.next_revision
    });
    let written = child
        .stdin
        .take()
        .context("missing UI importer input")?
        .write_all(&serde_json::to_vec(&input)?);
    let result = child.wait_with_output()?;
    ensure!(
        result.status.success(),
        "UI import failed: {}",
        String::from_utf8_lossy(&result.stderr).trim()
    );
    written?;
    Ok(serde_json::from_slice(&result.stdout)?)
}
