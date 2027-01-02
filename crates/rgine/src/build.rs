use crate::{
    android_export::AndroidBuild,
    desktop_export::{DesktopBuild, DesktopTarget},
    export::WebBuild,
    jobs::Progress,
    modules, toolchain,
    workspace::{Workspace, atomic_write},
};
use anyhow::{Context, Result, ensure};
use rgine_runtime::{BuildMode, BuildOptions, ExportTarget, Project};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use toml_edit::{DocumentMut, value};

pub(crate) const PENDING_EXPORT_TARGETS: [ExportTarget; 0] = [];

pub fn parse_target(value: &str) -> std::result::Result<ExportTarget, String> {
    if value == "web" {
        return Ok(ExportTarget::WebStatic);
    }
    serde_json::from_value(json!(value)).map_err(|error| error.to_string())
}

pub(crate) struct Selection<'a> {
    pub name: Option<&'a str>,
    pub target: ExportTarget,
    pub mode: BuildMode,
    pub options: BuildOptions,
    /// Where to keep the symbols of this export. Releases always keep them.
    pub symbols: Option<PathBuf>,
}

fn desktop(target: ExportTarget) -> Option<DesktopTarget> {
    match target {
        ExportTarget::Macos => Some(DesktopTarget::Macos),
        ExportTarget::Linux => Some(DesktopTarget::Linux),
        ExportTarget::Windows => Some(DesktopTarget::Windows),
        ExportTarget::Ios => Some(DesktopTarget::Ios),
        ExportTarget::IosDevice => Some(DesktopTarget::IosDevice),
        ExportTarget::WebStatic
        | ExportTarget::ItchHtml5Zip
        | ExportTarget::Android
        | ExportTarget::AndroidBundle => None,
    }
}

impl<'a> Selection<'a> {
    pub fn named(
        project: &Project,
        name: &'a str,
        target: Option<ExportTarget>,
    ) -> Result<Vec<Self>> {
        let profile = project
            .manifest
            .build_profiles
            .get(name)
            .with_context(|| format!("unknown build profile {name}"))?;
        let targets = if let Some(target) = target.as_ref() {
            ensure!(
                profile.targets.contains(target),
                "target {target:?} is not in build profile {name}"
            );
            std::slice::from_ref(target)
        } else {
            &profile.targets
        };
        for target in targets {
            project.check_tier(target.cook_target())?;
        }
        Ok(targets
            .iter()
            .map(|&target| Self {
                name: Some(name),
                target,
                mode: profile.mode,
                options: profile.options.get(&target).copied().unwrap_or_default(),
                symbols: None,
            })
            .collect())
    }

    fn platform(&self) -> &'static str {
        match self.target {
            ExportTarget::WebStatic | ExportTarget::ItchHtml5Zip => "web",
            ExportTarget::Macos => "macos",
            ExportTarget::Linux => "linux",
            ExportTarget::Windows => "windows",
            ExportTarget::Android | ExportTarget::AndroidBundle => "android",
            ExportTarget::Ios | ExportTarget::IosDevice => "ios",
        }
    }

    fn filename(&self, project: &Project) -> String {
        let distribution = project.manifest.distribution.clone().unwrap_or_default();
        let name = project
            .manifest
            .save_id
            .as_deref()
            .unwrap_or(&project.manifest.name);
        let slug = name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-")
            .to_ascii_lowercase();
        let mut slug = slug.trim_matches('-');
        slug = &slug[..slug.len().min(96)];
        let slug = if slug.is_empty() { "game" } else { slug };
        let suffix = match self.target {
            ExportTarget::ItchHtml5Zip => ".zip",
            ExportTarget::Macos | ExportTarget::Ios => ".app",
            ExportTarget::IosDevice => ".ipa",
            ExportTarget::Android => ".apk",
            ExportTarget::AndroidBundle => ".aab",
            _ => "",
        };
        format!(
            "{slug}-{}-build{}{suffix}",
            distribution.application_version(),
            distribution.application_build_number()
        )
    }

    fn export(
        &self,
        workspace: &Workspace,
        project: &Project,
        engine: &Value,
        host_override: Option<&Path>,
        output: &Path,
        progress: &Progress,
    ) -> Result<Value> {
        ensure!(
            !self.options.harden,
            "script hardening was retired with Rhai; use --encrypt-assets for web media"
        );
        project.check_tier(self.target.cook_target())?;
        rgine_render::ui_html::check_project(project)?;
        let release = self.mode == BuildMode::Release;
        let host = host_override.map_or_else(|| self.host(workspace, engine), Path::to_owned);
        let modules = modules::provenance(workspace, project, release)?;
        modules::check_player(workspace, project, &host.join(project.web_features()))?;
        let folder = self
            .symbols
            .clone()
            .or_else(|| release.then(|| workspace.0.join("symbols")));
        let Some(folder) = folder else {
            let mut report = self.package(workspace, project, engine, &host, output, progress)?;
            if let Some(modules) = modules {
                report["nativeModules"] = modules;
            }
            return Ok(report);
        };
        ensure!(
            !folder.starts_with(output),
            "keep the symbols outside the package"
        );
        let file = self.player_symbols(project, &host);
        ensure!(
            file.is_file() || !release,
            "the player has no symbols, build it again with tools/build-{}",
            match self.target {
                ExportTarget::WebStatic | ExportTarget::ItchHtml5Zip => "web",
                ExportTarget::Android | ExportTarget::AndroidBundle => "android",
                target => desktop(target).map_or("web", DesktopTarget::name),
            }
        );
        let mut report = self.package(workspace, project, engine, &host, output, progress)?;
        if let Some(modules) = modules {
            report["nativeModules"] = modules;
        }
        if self.symbols.is_none() {
            workspace.ignore_symbols(project)?;
        }
        let symbols = crate::symbols::write(
            project,
            &folder,
            &report,
            file.is_file().then_some(file.as_path()),
        )?;
        report["symbols"] = json!(symbols);
        Ok(report)
    }

    /// The folder where the build scripts leave the player of this target.
    fn host(&self, workspace: &Workspace, engine: &Value) -> PathBuf {
        let name = match (self.target, desktop(self.target)) {
            (_, Some(target)) => target.name(),
            (target, _) if target.is_android() => "android",
            _ if self.options.inspector => "web-inspector",
            _ => "web",
        };
        modules::players(workspace, engine).join(format!("{name}-host"))
    }

    /// Debug data that the player build scripts write beside the player.
    fn player_symbols(&self, project: &Project, host: &Path) -> PathBuf {
        let name = match (self.target, desktop(self.target)) {
            (_, Some(target)) => target.symbols(),
            (target, _) if target.is_android() => "librgine_render.so",
            _ => "rgine_render_bg.wasm",
        };
        host.join(project.web_features()).join("symbols").join(name)
    }

    fn package(
        &self,
        workspace: &Workspace,
        project: &Project,
        engine: &Value,
        host: &Path,
        output: &Path,
        progress: &Progress,
    ) -> Result<Value> {
        if self.target == ExportTarget::Ios {
            ensure!(
                self.mode == BuildMode::Development,
                "iOS export supports development builds for the iOS Simulator"
            );
            ensure!(
                cfg!(target_os = "macos"),
                "iOS Simulator packaging requires macOS with Xcode"
            );
        }
        let development = self.mode == BuildMode::Development;
        ensure!(
            !self.options.inspector || (self.target.is_web() && development),
            "scene inspector requires a development build for web"
        );
        if let Some(target) = desktop(self.target) {
            ensure!(
                !self.options.encrypt_assets,
                "asset encryption currently requires a web target"
            );
            return DesktopBuild {
                target,
                host,
                output,
                development,
                profile_name: self.name,
            }
            .run(workspace, project, engine, progress);
        }
        if self.target.is_android() {
            ensure!(
                !self.options.encrypt_assets,
                "asset encryption currently requires a web target"
            );
            return AndroidBuild {
                host,
                output,
                development,
                app_bundle: self.target == ExportTarget::AndroidBundle,
                profile_name: self.name,
            }
            .run(workspace, project, engine, progress);
        }
        WebBuild {
            host,
            output,
            development,
            itch: self.target == ExportTarget::ItchHtml5Zip,
            encrypt_assets: self.options.encrypt_assets,
            inspector: self.options.inspector,
            version_label: self.options.version_label,
            profile_name: self.name,
        }
        .run(workspace, project, engine.clone(), progress)
    }
}

pub(crate) fn build_directory(workspace: &Workspace, project: &Project) -> PathBuf {
    workspace.0.join(
        project
            .manifest
            .distribution
            .as_ref()
            .map_or("builds", |d| d.build_directory()),
    )
}

fn bump_project(project: &Project) -> Result<Project> {
    let distribution = project.manifest.distribution.clone().unwrap_or_default();
    let (series, patch) = distribution.application_version().rsplit_once('.').unwrap();
    let patch = patch
        .parse::<u16>()?
        .checked_add(1)
        .context("patch version limit reached")?;
    let number = i64::from(distribution.application_build_number()) + 1;
    let mut manifest: DocumentMut = std::str::from_utf8(&project.sources["game.toml"])?.parse()?;
    manifest["distribution"]["version"] = value(format!("{series}.{patch}"));
    manifest["distribution"]["build_number"] = value(number);
    let manifest: Arc<[u8]> = manifest.to_string().into_bytes().into();
    Project::read_cached(Some(project), |path| {
        if path == "game.toml" {
            return Ok(manifest.clone());
        }
        project
            .sources
            .get(path)
            .cloned()
            .with_context(|| format!("missing source {path}"))
    })
}

pub(crate) struct PublishOptions<'a> {
    pub host: Option<&'a Path>,
    pub output: Option<&'a Path>,
    pub keep_version: bool,
}

/// Build into private siblings so package failures leave the last build and
/// version intact. Advance the version once, even for multi-target profiles.
pub(crate) fn publish(
    workspace: &Workspace,
    source: &Project,
    builds: &[Selection<'_>],
    engine: &Value,
    options: PublishOptions<'_>,
    progress: &Progress,
) -> Result<Vec<Value>> {
    let PublishOptions {
        host,
        output,
        keep_version,
    } = options;
    let bump = !keep_version
        && source
            .manifest
            .distribution
            .as_ref()
            .and_then(|d| d.auto_increment)
            != Some(false);
    let versioned = bump.then(|| bump_project(source)).transpose()?;
    let project = versioned.as_ref().unwrap_or(source);
    let root = build_directory(workspace, project);
    if output.is_none() && root == workspace.0.join("builds") {
        workspace.ignore_builds(project)?;
    }
    let mut reports = Vec::new();
    let mut staging = Vec::new();
    let mut moves = Vec::new();
    for build in builds {
        let path = output
            .map(Path::to_owned)
            .unwrap_or_else(|| root.join(build.platform()).join(build.filename(project)));
        ensure!(
            !crate::export::entry_exists(&path)?,
            "choose an unused build output path, {} exists",
            path.display()
        );
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        if output.is_none() {
            // The configured build directory is inside the game, including on
            // projects with symlinks in their working tree.
            for ancestor in parent.ancestors().take_while(|p| *p != workspace.0) {
                ensure!(
                    !ancestor.is_symlink(),
                    "build directory cannot contain a symlink"
                );
            }
        }
        fs::create_dir_all(parent)?;
        let temporary = tempfile::Builder::new()
            .prefix(".rgine-export-")
            .tempdir_in(parent)?;
        let staged = temporary
            .path()
            .join(path.file_name().context("choose a build output path")?);
        ensure!(
            build
                .symbols
                .as_ref()
                .is_none_or(|folder| !folder.starts_with(&path)),
            "keep the symbols outside the package"
        );
        let host = host.filter(|_| build.name.is_none() || build.target.is_web());
        let mut report = build.export(workspace, project, engine, host, &staged, progress)?;
        if let Some(folder) = report["downloads"]["folder"].as_str() {
            moves.push((temporary.path().join(folder), parent.join(folder)));
        }
        moves.push((staged, path.clone()));
        report["path"] = json!(path);
        report["sourceRevision"] = json!(source.revision);
        reports.push((path, report));
        staging.push(temporary);
    }
    let (journal, _lock) = workspace.write_lock()?;
    ensure!(
        !journal.join("pending.json").try_exists()?,
        "interrupted edit, retry apply or run rgine recover"
    );
    let manifest = workspace.edit_path("game.toml")?;
    if bump {
        ensure!(
            fs::read(&manifest)?.as_slice() == source.sources["game.toml"].as_ref(),
            "game.toml changed while the build was running, rerun the build"
        );
    }
    for (_, destination) in &moves {
        ensure!(
            !crate::export::entry_exists(destination)?,
            "choose an unused build output path, {} exists",
            destination.display()
        );
    }
    let mut published = 0;
    let commit = (|| -> Result<()> {
        for (staged, path) in &moves {
            fs::rename(staged, path)?;
            published += 1;
        }
        if let Some(next) = versioned {
            atomic_write(&manifest, &next.sources["game.toml"])?;
        }
        Ok(())
    })();
    if let Err(error) = commit {
        for (staged, path) in moves[..published].iter().rev() {
            fs::rename(path, staged).context("could not roll back build publication")?;
        }
        return Err(error);
    }
    Ok(reports
        .into_iter()
        .map(|(path, mut report)| {
            report["warnings"] = json!(Vec::from_iter(workspace.export_warning(&path)));
            report
        })
        .collect())
}

pub fn run_profile(
    workspace: &Workspace,
    name: &str,
    target: Option<ExportTarget>,
    web_host_override: Option<&Path>,
    allow_override: bool,
    keep_version: bool,
) -> Result<Value> {
    let project = workspace.load()?;
    let builds = Selection::named(&project, name, target)?;
    let engine = toolchain::verify_project(
        &workspace.0,
        allow_override,
        builds[0].mode == BuildMode::Release,
    )?;
    let artifacts = publish(
        workspace,
        &project,
        &builds,
        &engine,
        PublishOptions {
            host: web_host_override,
            output: None,
            keep_version,
        },
        &Progress::default(),
    )?;
    Ok(json!({"profile":name, "revision":artifacts[0]["revision"],
        "path":build_directory(workspace, &project), "artifacts":artifacts}))
}
