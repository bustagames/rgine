mod batch;
pub(crate) mod ignore;
mod transaction;
use anyhow::{Context, Result, ensure};
pub use batch::{Batch, BatchCommit, Change, uses_layout, validate_import_scene_id};
use rgine_runtime::Project;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub fn schemas() -> Value {
    let mut schemas = rgine_runtime::schemas();
    schemas["physicsCommands"] = json!(schemars::schema_for!(
        rgine_runtime::physics_scene::Commands
    ));
    schemas["physicsCheckpoint"] = rgine_runtime::physics_checkpoint_schema();
    schemas["batch"] = json!(schemars::schema_for!(Batch));
    schemas["batchCommit"] = json!(schemars::schema_for!(BatchCommit));
    schemas["uiImport"] = json!(schemars::schema_for!(crate::import::ui::Request));
    schemas
}

pub struct Workspace(pub PathBuf);

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub scene: String,
    pub pointer: String,
    pub value: Value,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Commit {
    pub edit: Edit,
    pub revision: String,
    pub operation: String,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrefabEdit {
    pub prefab: String,
    pub pointer: String,
    pub value: Value,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrefabCommit {
    pub edit: PrefabEdit,
    pub revision: String,
    pub operation: String,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceEdit {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceRead {
    pub path: String,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceCommit {
    pub edit: SourceEdit,
    pub revision: String,
    pub operation: String,
}

impl Workspace {
    pub fn open(root: &Path) -> Result<Self> {
        Ok(Self(root.canonicalize().context("project directory")?))
    }

    pub(crate) fn source(&self, path: &str) -> Result<PathBuf> {
        let file = self.0.join(path).canonicalize()?;
        ensure!(
            file.starts_with(&self.0) && file.is_file(),
            "source outside project: {path}"
        );
        Ok(file)
    }

    pub fn load(&self) -> Result<Project> {
        self.snapshot(|| self.read_project(None))
    }

    pub fn artifacts(&self) -> Result<PathBuf> {
        let path = self.0.join(".rgine");
        if !path.exists() {
            fs::create_dir_all(&path)?;
        }
        ensure!(
            path.canonicalize()? == path && path.is_dir(),
            "invalid .rgine directory"
        );
        for name in [
            "cache",
            "builds",
            "captures",
            "logs",
            "profiles",
            "temp",
            "transactions",
        ] {
            let child = path.join(name);
            fs::create_dir_all(&child)?;
            ensure!(
                child.canonicalize()? == child && child.is_dir(),
                "invalid .rgine/{name} directory"
            );
        }
        ignore::add_workspace_rule(&self.0)?;
        Ok(path)
    }

    fn editable_source(&self, project: &Project, path: &str) -> Result<std::sync::Arc<[u8]>> {
        if path.ends_with(".rs")
            && crate::modules::watched(self, project)?
                .iter()
                .any(|name| name == path)
        {
            return Ok(fs::read(self.source(path)?)?.into());
        }
        let used_by_game = project
            .manifest
            .assets
            .iter()
            .any(|(id, asset)| asset.path == path && id.starts_with("ui-"))
            || project
                .manifest
                .materials
                .values()
                .flat_map(|material| material.shaders(project.manifest.tier))
                .any(|(_, shader)| shader == path);
        ensure!(
            used_by_game,
            "source path is not an editable Rust source, material shader or UI asset"
        );
        ensure!(
            path.ends_with(".html") || path.ends_with(".wgsl"),
            "only WGSL shaders and HTML UI assets can be edited through this tool"
        );
        project
            .sources
            .get(path)
            .cloned()
            .context("source path is not registered in the project")
    }

    pub fn read_source(&self, request: SourceRead) -> Result<Value> {
        self.snapshot(|| {
            let project = self.read_project(None)?;
            let bytes = self.editable_source(&project, &request.path)?;
            ensure!(bytes.len() <= 1_048_576, "source exceeds 1 MiB");
            let content = std::str::from_utf8(&bytes).context("source must be UTF-8")?;
            Ok(json!({
            "path":request.path,
            "content":content,
            "bytes":bytes.len(),
            "hash":blake3::hash(&bytes).to_hex().to_string(),
            "revision":project.revision
            }))
        })
    }

    fn plan_one(&self, change: Change) -> Result<Value> {
        Ok(self
            .candidate(
                &self.load()?,
                &Batch {
                    changes: vec![change],
                },
                true,
                &Default::default(),
            )?
            .report)
    }

    pub fn plan(&self, edit: Edit) -> Result<Value> {
        self.plan_one(Change::SceneField(edit))
    }

    pub fn plan_prefab(&self, edit: PrefabEdit) -> Result<Value> {
        self.plan_one(Change::PrefabField(edit))
    }

    pub fn plan_source(&self, edit: SourceEdit) -> Result<Value> {
        self.plan_one(Change::Source(edit))
    }

    pub fn apply(&self, request: Commit) -> Result<Value> {
        self.commit(
            json!(request),
            &request.operation,
            &request.revision,
            None,
            Batch {
                changes: vec![Change::SceneField(request.edit)],
            },
        )
    }

    pub fn apply_prefab(&self, request: PrefabCommit) -> Result<Value> {
        self.commit(
            json!(request),
            &request.operation,
            &request.revision,
            None,
            Batch {
                changes: vec![Change::PrefabField(request.edit)],
            },
        )
    }

    pub fn apply_source(&self, request: SourceCommit) -> Result<Value> {
        self.commit(
            json!(request),
            &request.operation,
            &request.revision,
            None,
            Batch {
                changes: vec![Change::Source(request.edit)],
            },
        )
    }
}

/// An operation ID for commands that run once. A fixed ID would return the old
/// receipt when the same edit is repeated after the project was restored.
pub fn new_operation() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("cli-{}-{}", now.as_nanos(), std::process::id())
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    persist(path, bytes, false)
}

pub(crate) fn atomic_create(path: &Path, bytes: &[u8]) -> Result<()> {
    persist(path, bytes, true)
}

fn persist(path: &Path, bytes: &[u8], new: bool) -> Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    if new {
        tmp.persist_noclobber(path)?;
        return Ok(());
    }
    // Windows refuses to replace a file while another program reads or replaces it.
    // Virus scanners and a second command on the same project both do for a moment.
    let mut retries = if cfg!(windows) { 100 } else { 0 };
    while let Err(failed) = tmp.persist(path) {
        if retries == 0 || !is_busy(&failed.error) {
            return Err(failed.into());
        }
        retries -= 1;
        tmp = failed.file;
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Ok(())
}

/// Access denied or a sharing violation, which Windows reports for a file in use.
fn is_busy(error: &std::io::Error) -> bool {
    matches!(error.raw_os_error(), Some(5 | 32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_replace_and_read_one_file_at_once() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("test.log");
        atomic_write(&path, b"0000").unwrap();
        std::thread::scope(|scope| {
            for digit in b'1'..=b'4' {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..50 {
                        atomic_write(path, &[digit; 4]).unwrap();
                        if let Ok(bytes) = fs::read(path) {
                            assert_eq!(bytes, [bytes[0]; 4]);
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn generated_workspace_is_ignored_and_has_library_style_directories() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(
            temp.path().join(".gitignore"),
            "# keep this rule\n/build/\n",
        )
        .unwrap();
        let workspace = Workspace::open(temp.path()).unwrap();
        let artifacts = workspace.artifacts().unwrap();
        for directory in [
            "cache",
            "builds",
            "captures",
            "logs",
            "profiles",
            "temp",
            "transactions",
        ] {
            assert!(artifacts.join(directory).is_dir());
        }
        let ignore = fs::read_to_string(temp.path().join(".gitignore")).unwrap();
        assert!(ignore.contains("# keep this rule\n/build/\n"));
        assert_eq!(ignore.matches("/.rgine/").count(), 1);
        workspace.artifacts().unwrap();
        let ignore = fs::read_to_string(temp.path().join(".gitignore")).unwrap();
        assert_eq!(ignore.matches("/.rgine/").count(), 1);
    }
}
