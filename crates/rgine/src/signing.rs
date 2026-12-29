//! Machine-local signing inputs. Never serialize credentials or tool output.
use crate::workspace::Workspace;
use anyhow::{Context, Result, ensure};
use std::{env, path::PathBuf, process::Command};

pub fn external_file(workspace: &Workspace, variable: &str) -> Result<PathBuf> {
    let configured =
        PathBuf::from(env::var_os(variable).with_context(|| format!("set {variable}"))?);
    ensure!(
        configured.is_absolute(),
        "{variable} must be an absolute path"
    );
    let path = configured
        .canonicalize()
        .with_context(|| format!("{variable} is unavailable"))?;
    let engine = crate::toolchain::source_checkout_default()
        .canonicalize()
        .ok();
    ensure!(
        path.is_file()
            && !path.starts_with(&workspace.0)
            && !engine.as_ref().is_some_and(|root| path.starts_with(root)),
        "{variable} must name a file outside the game and engine checkouts"
    );
    Ok(path)
}

pub fn run(command: &mut Command, action: &str) -> Result<Vec<u8>> {
    let output = command.output().with_context(|| action.to_owned())?;
    ensure!(
        output.status.success(),
        "{action} failed ({})",
        output.status
    );
    Ok(output.stdout)
}

pub fn tool(name: &str) -> PathBuf {
    let filename = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    env::var_os("JAVA_HOME").map_or_else(
        || PathBuf::from(&filename),
        |root| PathBuf::from(root).join("bin").join(&filename),
    )
}

#[cfg(target_os = "macos")]
pub fn ios(workspace: &Workspace, app: &std::path::Path, bundle_id: &str) -> Result<()> {
    use std::fs;
    let profile = external_file(workspace, "RGINE_IOS_PROVISIONING_PROFILE")?;
    let identity = env::var_os("RGINE_IOS_SIGNING_IDENTITY")
        .filter(|value| !value.is_empty())
        .context("set RGINE_IOS_SIGNING_IDENTITY to a signing identity in Keychain")?;
    let directory = tempfile::tempdir_in(workspace.artifacts()?.join("temp"))?;
    let decoded = directory.path().join("profile.plist");
    fs::write(
        &decoded,
        run(
            Command::new("security")
                .args(["cms", "-D", "-i"])
                .arg(&profile),
            "decode the Apple provisioning profile",
        )?,
    )?;
    let extract = |key: &str| -> Result<String> {
        let output = run(
            Command::new("plutil")
                .args(["-extract", key, "raw", "-o", "-"])
                .arg(&decoded),
            "read provisioning entitlements",
        )?;
        Ok(std::str::from_utf8(&output)?.trim().to_owned())
    };
    let app_id = extract("Entitlements.application-identifier")?;
    let (prefix, allowed) = app_id
        .split_once('.')
        .context("invalid profile application identifier")?;
    let team = extract("TeamIdentifier.0")?;
    let valid_team =
        |value: &str| !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphanumeric());
    ensure!(
        valid_team(prefix) && valid_team(&team),
        "invalid profile team identifier"
    );
    ensure!(
        allowed == bundle_id
            || allowed == "*"
            || allowed.strip_suffix(".*").is_some_and(|namespace| {
                bundle_id
                    .strip_prefix(namespace)
                    .is_some_and(|suffix| suffix.starts_with('.'))
            }),
        "the provisioning profile does not permit the configured bundle ID"
    );
    let debug = if extract("Entitlements.get-task-allow").is_ok_and(|value| value == "true") {
        "<true/>"
    } else {
        "<false/>"
    };
    let entitlements = directory.path().join("entitlements.plist");
    fs::write(
        &entitlements,
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\n\
         <key>application-identifier</key><string>{prefix}.{bundle_id}</string>\n\
         <key>com.apple.developer.team-identifier</key><string>{team}</string>\n\
         <key>get-task-allow</key>{debug}\n</dict></plist>\n"
        ),
    )?;
    fs::copy(profile, app.join("embedded.mobileprovision"))?;
    run(
        Command::new("codesign")
            .args(["--force", "--timestamp=none", "--sign"])
            .arg(identity)
            .arg("--entitlements")
            .arg(entitlements)
            .arg(app),
        "sign the iOS app with the configured Keychain identity",
    )?;
    run(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app),
        "verify the iOS app signature",
    )?;
    Ok(())
}
