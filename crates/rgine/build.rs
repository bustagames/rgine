use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn git(root: &Path, args: &[&str]) -> Option<Output> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    output.status.success().then_some(output)
}

fn git_text(root: &Path, args: &[&str]) -> Option<String> {
    Some(
        String::from_utf8(git(root, args)?.stdout)
            .ok()?
            .trim()
            .to_owned(),
    )
}

fn safe_repository(repository: &str) -> Option<String> {
    if let Some((scheme, remainder)) = repository.split_once("://") {
        if !matches!(scheme, "https" | "http" | "ssh")
            || remainder.contains('@')
            || remainder.contains(['?', '#'])
        {
            return None;
        }
        let (authority, path) = remainder.split_once('/')?;
        if authority.is_empty() || path.is_empty() {
            return None;
        }
        return Some(repository.trim_end_matches('/').to_owned());
    }

    let remote = repository
        .split_once('@')
        .map_or(repository, |(_, remote)| remote);
    let (host, path) = remote.split_once(':')?;
    if host.is_empty() || path.is_empty() || path.contains(['?', '#']) {
        return None;
    }
    Some(format!("ssh://{host}/{path}"))
}

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory"));
    let root = manifest.ancestors().nth(2).unwrap_or(&manifest);
    // Invalidate binaries built before Git initialization or the first commit.
    if root.join(".git").exists() {
        track_git_metadata(root);
    } else {
        println!("cargo:rerun-if-changed={}", root.join(".git").display());
    }
    note_build(root);
    let identity = git_text(root, &["rev-parse", "--show-toplevel"]).and_then(|root_text| {
        let root = PathBuf::from(root_text);
        let repository = safe_repository(&git_text(&root, &["remote", "get-url", "origin"])?)?;
        let commit = git_text(&root, &["rev-parse", "--verify", "HEAD^{commit}"])?;
        if !(matches!(commit.len(), 40 | 64) && commit.bytes().all(|byte| byte.is_ascii_hexdigit()))
        {
            return None;
        }

        let dirty_hash = dirty_hash(&root);
        Some((repository, commit, dirty_hash))
    });

    let (repository, commit, dirty_hash) = identity.unwrap_or_default();
    // Only the clean source of a release tag is an official version, with a plain number.
    // Every other build names its commit, so that working trees stay distinguishable.
    let mut version = env::var("CARGO_PKG_VERSION").expect("package version");
    let tag = format!("refs/tags/v{version}^{{commit}}");
    let official = dirty_hash.is_empty()
        && git_text(root, &["rev-parse", "--verify", "--quiet", &tag])
            .is_some_and(|tagged| tagged == commit);
    if !official && let Some(short) = commit.get(..7) {
        version.push_str(&format!("+{short}"));
        if !dirty_hash.is_empty() {
            version.push_str(".dirty");
        }
    }
    println!("cargo:rustc-env=RGINE_VERSION={version}");
    println!("cargo:rustc-env=RGINE_BUILD_REPOSITORY={repository}");
    println!("cargo:rustc-env=RGINE_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=RGINE_BUILD_DIRTY_HASH={dirty_hash}");
}

/// Leave the path of this checkout for `rgine engines`, which adds it to the installed
/// engines file. A small file costs the build nothing and needs no lock.
fn note_build(root: &Path) {
    let Some(folder) = builds_folder() else {
        return;
    };
    let path = root.as_os_str().to_string_lossy();
    let hash = blake3::hash(path.as_bytes()).to_hex();
    // The list is a convenience, so it must never fail a build.
    let _ = fs::create_dir_all(&folder)
        .and_then(|()| fs::write(folder.join(format!("cli-{}.txt", &hash[..16])), &*path));
}

/// `tools/builds` in the Rgine data folder, as in `src/engines/installed.rs`.
fn builds_folder() -> Option<PathBuf> {
    let variable = |name| env::var_os(name).filter(|value| !value.is_empty());
    let data = if cfg!(windows) {
        PathBuf::from(variable("LOCALAPPDATA")?).join("Rgine")
    } else if cfg!(target_os = "macos") {
        PathBuf::from(variable("HOME")?).join("Library/Application Support/Rgine")
    } else if let Some(data) = variable("XDG_DATA_HOME") {
        PathBuf::from(data).join("rgine")
    } else {
        PathBuf::from(variable("HOME")?).join(".local/share/rgine")
    };
    Some(data.join("tools/builds"))
}

fn track_git_metadata(root: &Path) {
    if let Some(files) = git(root, &["ls-files", "-z"]) {
        for relative in files
            .stdout
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
        {
            if let Ok(relative) = std::str::from_utf8(relative) {
                println!("cargo:rerun-if-changed={}", root.join(relative).display());
            }
        }
    }
    if let Some(files) = git(root, &["ls-files", "--others", "--exclude-standard", "-z"]) {
        for relative in files
            .stdout
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
        {
            if let Ok(relative) = std::str::from_utf8(relative) {
                println!("cargo:rerun-if-changed={}", root.join(relative).display());
            }
        }
    }
    // The folder changes when a release tag arrives.
    for key in ["HEAD", "index", "config", "packed-refs", "refs/tags"] {
        if let Some(path) = git_text(
            root,
            &["rev-parse", "--path-format=absolute", "--git-path", key],
        ) && (!matches!(key, "packed-refs" | "refs/tags") || Path::new(&path).exists())
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    if let Some(reference) = git_text(root, &["symbolic-ref", "-q", "HEAD"])
        && let Some(path) = git_text(
            root,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                &reference,
            ],
        )
    {
        println!("cargo:rerun-if-changed={path}");
    }
}

fn dirty_hash(root: &Path) -> String {
    let Some(status) = git(root, &["status", "--porcelain=v1", "--untracked-files=all"]) else {
        return String::new();
    };
    if status.stdout.is_empty() {
        return String::new();
    }

    let diff = git(root, &["diff", "--binary", "--submodule=diff", "HEAD"])
        .map_or_else(Vec::new, |output| output.stdout);
    let untracked = git(root, &["ls-files", "--others", "--exclude-standard", "-z"])
        .map_or_else(Vec::new, |output| output.stdout);
    let mut paths = untracked
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(<[u8]>::to_vec)
        .collect::<Vec<_>>();
    paths.sort();

    let mut hash = blake3::Hasher::new();
    hash.update(&status.stdout);
    hash.update(&diff);
    for path in paths {
        let Ok(path_text) = std::str::from_utf8(&path) else {
            hash.update(&path);
            continue;
        };
        let full_path = root.join(path_text);
        hash.update(&path);
        hash.update(&[0]);
        if let Ok(metadata) = fs::symlink_metadata(&full_path) {
            if metadata.file_type().is_symlink() {
                if let Ok(target) = fs::read_link(&full_path) {
                    hash.update(target.to_string_lossy().as_bytes());
                }
            } else if metadata.is_file()
                && let Ok(content) = fs::read(&full_path)
            {
                hash.update(&content);
            }
        }
    }
    hash.finalize().to_hex().to_string()
}
