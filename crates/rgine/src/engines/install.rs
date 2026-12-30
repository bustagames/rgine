//! Official versions of the engine, one folder per number in the Rgine data folder.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use super::{installed, is_engine};
use crate::toolchain::{git_text, release, version_number};

/// Earlier versions read only commits in `rgine.lock`.
const FIRST: [u64; 3] = [0, 5, 9];

pub fn run(version: &str, file: &Path) -> Result<Value> {
    let repository = env!("RGINE_BUILD_REPOSITORY");
    ensure!(
        !repository.is_empty(),
        "this rgine program does not know the engine repository, because it was built outside Git"
    );
    let engine = download(version, repository, file)?;
    let cli = build(&engine, version)?;
    installed::update(file, |installed| {
        installed.add_engine(&engine);
        Ok(())
    })?;
    Ok(json!({
        "version":version,
        "commit":git_text(&engine, &["rev-parse", "HEAD"])?,
        "path":engine,
        "cli":cli,
        "next":format!("Run `{} --project GAME link` to use this version in a game", cli.display()),
    }))
}

/// The folder of the version, with the exact source of its release tag.
fn download(version: &str, repository: &str, file: &Path) -> Result<PathBuf> {
    let number = version_number(version)
        .with_context(|| format!("{version} is not a version number such as 1.2.3"))?;
    ensure!(
        number >= FIRST,
        "games can name an engine by its version from {}.{}.{} on. For {version}, check out its commit and use the instructions of that version",
        FIRST[0],
        FIRST[1],
        FIRST[2]
    );
    let data = file.parent().and_then(Path::parent);
    let folder = data.context("installed engines folder")?.join("engines");
    fs::create_dir_all(&folder)?;
    let folder = folder.canonicalize()?;
    let engine = folder.join(version);
    if !engine.exists() {
        // An interrupted download never looks like an installed version.
        let partial = tempfile::Builder::new()
            .prefix(".download-")
            .tempdir_in(&folder)?;
        let source = partial.path().join("engine");
        let tag = format!("v{version}");
        // Use a relative destination so Git does not have to parse the verbatim
        // Windows path returned by canonicalize().
        let status = Command::new("git")
            .current_dir(partial.path())
            .args(["-c", "advice.detachedHead=false", "clone", "--quiet"])
            .args(["--depth", "1", "--branch", &tag, "--", repository])
            .arg("engine")
            .stdout(Stdio::null())
            .status()
            .context("Git is required to download the engine")?;
        ensure!(
            status.success(),
            "could not download version {version} from {repository}. It needs a release tag named {tag}"
        );
        check(&source, version)?;
        // The commit is kept by the repository, so `rgine engines` can remove this copy.
        let kept = format!("refs/remotes/origin/{tag}");
        git_text(&source, &["update-ref", &kept, "HEAD"])?;
        fs::rename(&source, &engine).with_context(|| engine.display().to_string())?;
    }
    check(&engine, version)?;
    Ok(engine)
}

fn check(engine: &Path, version: &str) -> Result<()> {
    ensure!(
        is_engine(engine) && engine.join(".git").exists(),
        "{} is not an engine",
        engine.display()
    );
    let commit = git_text(engine, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    let status = git_text(
        engine,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    )?;
    ensure!(
        status.is_empty() && release(engine, &commit).as_deref() == Some(version),
        "{} does not have the unchanged source of version {version}",
        engine.display()
    );
    Ok(())
}

/// Build in the final folder, because the program remembers where its source is.
fn build(engine: &Path, version: &str) -> Result<PathBuf> {
    let cargo = if cfg!(windows) {
        PathBuf::from("cargo")
    } else {
        engine.join("tools/cargo")
    };
    let status = Command::new(cargo)
        .current_dir(engine)
        .args(["build", "--release", "--locked", "-p", "rgine"])
        .args(["--target-dir", "target"])
        // The report of this command is the only output on stdout.
        .stdout(Stdio::null())
        .status()
        .context("Rust is required to build the engine")?;
    ensure!(
        status.success(),
        "version {version} did not compile. Its source is in {}. Run the command again after fixing the problem above",
        engine.display()
    );
    let name = format!("rgine{}", std::env::consts::EXE_SUFFIX);
    let cli = engine.join("target/release").join(name);
    let output = Command::new(&cli).arg("--version").output()?;
    let found = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    ensure!(
        output.status.success() && found == format!("rgine {version}"),
        "the built program reports `{found}` instead of version {version}"
    );
    Ok(cli)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn git(directory: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(["-c", "user.name=Rgine Test"])
            .args(["-c", "user.email=rgine-test@example.invalid"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn a_version_downloads_only_from_its_own_tag() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("source repository");
        fs::create_dir_all(source.join("crates/rgine")).unwrap();
        fs::write(source.join("crates/rgine/Cargo.toml"), "").unwrap();
        fs::write(
            source.join("Cargo.toml"),
            "[workspace.package]\nversion = \"1.2.3\"\n",
        )
        .unwrap();
        git(&source, &["init", "-q"]);
        git(&source, &["add", "."]);
        git(&source, &["commit", "-qm", "version"]);
        // Annotated and plain tags both work.
        git(&source, &["tag", "-a", "v1.2.3", "-m", "version"]);
        git(&source, &["tag", "v1.2.4"]);
        git(&source, &["commit", "-qm", "later", "--allow-empty"]);

        let file = temp.path().join("data/tools/engines.json");
        let repository = source.to_str().unwrap();
        #[cfg(windows)]
        let repository = &repository.replace('\\', "/");
        let get = |version: &str| download(version, repository, &file);
        let engine = get("1.2.3").unwrap();
        assert!(engine.ends_with("data/engines/1.2.3"));
        assert_eq!(get("1.2.3").unwrap(), engine);

        let error = |version: &str| format!("{:#}", get(version).unwrap_err());
        assert!(error("1.2.4").contains("unchanged source"));
        assert!(error("1.2.5").contains("release tag named v1.2.5"));
        assert!(error("0.5.8").contains("from 0.5.9 on"));
        assert!(error("v1.2.3").contains("not a version number"));
        let folder = engine.parent().unwrap();
        assert_eq!(fs::read_dir(folder).unwrap().count(), 1);

        // A changed copy is no longer the official version.
        fs::write(engine.join("Cargo.toml"), "[workspace]\n").unwrap();
        assert!(error("1.2.3").contains("unchanged source"));
    }
}
