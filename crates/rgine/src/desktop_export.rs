use crate::{cook, export, icons, jobs::Progress, signing, workspace::Workspace};
use anyhow::{Context, Result, ensure};
use rgine_runtime::{CookTarget, Orientation, Project};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DesktopTarget {
    Macos,
    Ios,
    IosDevice,
    Linux,
    Windows,
}

impl DesktopTarget {
    pub fn name(self) -> &'static str {
        match self {
            Self::Macos => "macos",
            Self::Ios => "ios",
            Self::IosDevice => "ios-device",
            Self::Linux => "linux",
            Self::Windows => "windows",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Macos => "macOS",
            Self::Ios => "iOS Simulator",
            Self::IosDevice => "iOS",
            Self::Linux => "Linux",
            Self::Windows => "Windows",
        }
    }

    pub fn symbols(self) -> &'static str {
        match self {
            Self::Windows => "rgine_player.pdb",
            Self::Macos | Self::Linux | Self::Ios | Self::IosDevice => "rgine-player",
        }
    }

    fn executable(self) -> &'static str {
        if self == Self::Windows {
            "rgine-player.exe"
        } else {
            "rgine-player"
        }
    }

    fn layout(self, root: &Path, output: &Path) -> (PathBuf, PathBuf, Option<PathBuf>) {
        match self {
            Self::Macos | Self::Ios | Self::IosDevice => {
                let app = if self == Self::IosDevice {
                    root.join("Payload/Game.app")
                } else if output.extension().is_some_and(|ext| ext == "app") {
                    root.to_owned()
                } else {
                    root.join("Game.app")
                };
                if self.is_ios() {
                    return (
                        app.join(self.executable()),
                        app.clone(),
                        Some(app.join("Info.plist")),
                    );
                }
                let contents = app.join("Contents");
                (
                    contents.join("MacOS/rgine-player"),
                    contents.join("Resources"),
                    Some(contents.join("Info.plist")),
                )
            }
            Self::Linux | Self::Windows => (
                root.join("bin").join(self.executable()),
                root.join("share/rgine"),
                None,
            ),
        }
    }

    fn cook_target(self) -> CookTarget {
        match self {
            Self::Macos => CookTarget::Macos,
            Self::Ios | Self::IosDevice => CookTarget::Ios,
            Self::Linux => CookTarget::Linux,
            Self::Windows => CookTarget::Windows,
        }
    }

    fn is_ios(self) -> bool {
        matches!(self, Self::Ios | Self::IosDevice)
    }

    fn bundle_id(self, name: &str, save_id: Option<&str>, ios_id: Option<&str>) -> String {
        if self.is_ios()
            && let Some(id) = ios_id
        {
            return id.to_owned();
        }
        let hash = blake3::hash(save_id.unwrap_or(name).as_bytes()).to_hex();
        if self.is_ios() {
            format!("org.rgine.game.p{}", &hash[..16])
        } else {
            format!("org.rgine.game.{hash}")
        }
    }
}

pub struct DesktopBuild<'a> {
    pub target: DesktopTarget,
    pub host: &'a Path,
    pub output: &'a Path,
    pub development: bool,
    pub profile_name: Option<&'a str>,
}

impl DesktopBuild<'_> {
    pub fn run(
        &self,
        workspace: &Workspace,
        project: &Project,
        engine: &Value,
        progress: &Progress,
    ) -> Result<Value> {
        let Self {
            target,
            host,
            output,
            development,
            profile_name,
        } = *self;
        ensure!(
            !export::entry_exists(output)?,
            "choose an unused build output path"
        );
        ensure!(
            !target.is_ios() || cfg!(target_os = "macos"),
            "iOS packaging requires macOS with Xcode"
        );
        let distribution = project.manifest.distribution.clone().unwrap_or_default();
        ensure!(
            target != DesktopTarget::IosDevice || distribution.ios_bundle_id.is_some(),
            "device exports need distribution.ios_bundle_id to match the provisioning profile"
        );
        let app_version = distribution.application_version();
        let build_number = distribution.application_build_number();
        let mac_identity =
            (!development && target == DesktopTarget::Macos && cfg!(target_os = "macos"))
                .then(|| std::env::var_os("RGINE_MACOS_SIGNING_IDENTITY"))
                .flatten()
                .filter(|value| !value.is_empty());
        let signature = match target {
            DesktopTarget::IosDevice => Some("provisioned"),
            DesktopTarget::Macos if mac_identity.is_some() => Some("developer-id"),
            DesktopTarget::Macos if cfg!(target_os = "macos") => Some("adhoc"),
            DesktopTarget::Macos => Some("unsigned"),
            _ => None,
        };
        let features = project.web_features();
        let host = host.join(features);
        let parent = output
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let bundle = cook::run_with_progress(workspace, project, target.cook_target(), progress)?;
        fs::create_dir_all(parent)?;
        let staging = tempfile::tempdir_in(parent)?;
        let (program, resources, plist) = target.layout(staging.path(), output);
        fs::create_dir_all(program.parent().unwrap())?;
        fs::create_dir_all(&resources)?;
        let notices = resources.join("NOTICES.txt");
        fs::copy(host.join(target.executable()), &program).with_context(|| {
            format!(
                "missing native player, run tools/build-{} {features}",
                target.name()
            )
        })?;
        fs::copy(host.join("NOTICES.txt"), &notices)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
        }
        if !development {
            export::verify_host_contents(&host, &[program.clone(), notices], engine, features)?;
        }
        let ios = if target.is_ios() {
            Some(ios_player_info(
                &program,
                target == DesktopTarget::IosDevice,
            )?)
        } else {
            None
        };
        let architecture = match target {
            DesktopTarget::Macos => None,
            DesktopTarget::Ios | DesktopTarget::IosDevice => ios.as_ref().map(|(arch, _)| *arch),
            DesktopTarget::Linux => Some(linux_architecture(&program)?),
            DesktopTarget::Windows => Some(windows_architecture(&program)?),
        };
        let bundle_id = target.bundle_id(
            &bundle.manifest.name,
            bundle.manifest.save_id.as_deref(),
            distribution.ios_bundle_id.as_deref(),
        );
        if let Some(plist) = plist {
            fs::write(
                plist,
                info_plist(
                    &bundle.manifest.name,
                    &bundle_id,
                    app_version,
                    build_number,
                    ios.as_ref().map(|(_, minimum)| minimum.as_str()),
                    target == DesktopTarget::IosDevice,
                    &project
                        .scenes
                        .keys()
                        .map(|scene| project.orientation(scene))
                        .collect::<Vec<_>>(),
                ),
            )?;
        }
        fs::write(resources.join("icon.png"), icons::png(project, 256)?)?;
        match target {
            DesktopTarget::Macos => {
                fs::write(resources.join("AppIcon.icns"), icons::icns(project)?)?;
            }
            DesktopTarget::Ios | DesktopTarget::IosDevice => {
                for (name, size) in [
                    ("AppIcon60x60@2x.png", 120),
                    ("AppIcon60x60@3x.png", 180),
                    ("AppIcon76x76.png", 76),
                    ("AppIcon76x76@2x.png", 152),
                    ("AppIcon83.5x83.5@2x.png", 167),
                ] {
                    fs::write(resources.join(name), icons::png(project, size)?)?;
                }
            }
            DesktopTarget::Windows => {
                fs::write(staging.path().join("Game.ico"), icons::ico(project)?)?;
            }
            DesktopTarget::Linux => {}
        }
        let stage = crate::asset_packs::NativeStage {
            resources: &resources,
            output,
            target: target.name(),
            development,
            progress,
        };
        let (files, packs, downloads) =
            stage.run(project, &bundle.manifest, &bundle.stream, bundle.sources)?;
        let profile = if development {
            "development"
        } else {
            "release"
        };
        let mut index = json!({"bundleFormat":rgine_runtime::formats::PACKAGE_FORMAT,
        "target":target.name(),"targetArch":architecture,"revision":project.revision,
        "name":bundle.manifest.name,"files":files,"grids":bundle.stream["grids"],
        "materialGrids":bundle.stream["materialGrids"],"buildProfile":profile,
        "applicationVersion":app_version,"buildNumber":build_number,
        "reportEmail":bundle.manifest.report_email,
        "engine":export::artifact_engine(engine)});
        crate::asset_packs::add_index(&mut index, packs, Some(&downloads.index));
        if target.is_ios() || target == DesktopTarget::Macos {
            index["applicationId"] = json!(bundle_id);
        }
        if let Some(signature) = signature {
            index["signature"] = json!(signature);
        }
        if let Some((_, minimum)) = &ios {
            index["platform"] = json!(if target == DesktopTarget::IosDevice {
                "ios-device"
            } else {
                "ios-simulator"
            });
            index["minimumOsVersion"] = json!(minimum);
        }
        if let Some(name) = profile_name {
            index["buildProfileName"] = json!(name);
        }
        crate::modules::describe(project, &mut index);
        export::seal_identity(&mut index, &program)?;
        fs::write(resources.join("project.json"), serde_json::to_vec(&index)?)?;
        if target == DesktopTarget::Macos && cfg!(target_os = "macos") {
            sign_macos_bundle(&resources, mac_identity.as_deref())?;
        }
        if target == DesktopTarget::IosDevice {
            #[cfg(target_os = "macos")]
            signing::ios(workspace, &resources, &bundle_id)?;
        }
        let entries = export::list_files(staging.path())?;
        let size = export::package_size(&entries)?;
        let limit = project
            .manifest
            .budgets
            .get(&target.cook_target())
            .and_then(|budget| budget.max_uncompressed_bytes);
        if let Some(limit) = limit {
            ensure!(
                size <= limit,
                "{} export size budget exceeded: package needs {size} bytes, limit is {limit}",
                target.label()
            );
        }
        let mut entry = if target == DesktopTarget::IosDevice {
            let payload = staging.path().join("Payload");
            signing::run(
                Command::new("ditto")
                    .args(["-c", "-k", "--keepParent"])
                    .arg(&payload)
                    .arg(staging.path().join("Game.ipa")),
                "archive the provisioned iOS app",
            )?;
            fs::remove_dir_all(payload)?;
            "Game.ipa".to_owned()
        } else {
            program
                .strip_prefix(staging.path())?
                .to_string_lossy()
                .replace('\\', "/")
        };
        progress.publish(&index)?;
        ensure!(
            !export::entry_exists(output)?,
            "choose an unused build output path"
        );
        if target == DesktopTarget::IosDevice && output.extension().is_some_and(|ext| ext == "ipa")
        {
            fs::rename(staging.path().join(&entry), output)?;
            entry = output.file_name().unwrap().to_string_lossy().into_owned();
        } else {
            fs::rename(staging.path(), output)?;
        }
        let mut report = json!({"target":target.name(),"targetArch":architecture,"revision":project.revision,"path":output,
        "buildId":index["buildId"],
        "entrypoint":entry,"buildProfile":profile,"packageFiles":entries.len(),
        "applicationVersion":app_version,"buildNumber":build_number,
        "uncompressedBytes":size,"engine":engine,"cook":bundle.report});
        for field in ["signature", "applicationId", "platform", "minimumOsVersion"] {
            if let Some(value) = index.get(field) {
                report[field] = value.clone();
            }
        }
        if let Some(limit) = limit {
            report["maxUncompressedBytes"] = json!(limit);
        }
        if let Some(name) = profile_name {
            report["buildProfileName"] = json!(name);
        }
        downloads.publish(&mut report)?;
        Ok(report)
    }
}

fn sign_macos_bundle(resources: &Path, identity: Option<&std::ffi::OsStr>) -> Result<()> {
    let app = resources
        .parent()
        .and_then(Path::parent)
        .context("macOS bundle has no application root")?;
    let mut command = Command::new("codesign");
    command.args(["--force", "--sign"]);
    if let Some(identity) = identity {
        command
            .arg(identity)
            .args(["--options", "runtime", "--timestamp"]);
    } else {
        command.args(["-", "--timestamp=none"]);
    }
    signing::run(command.arg(app), "sign the macOS app")?;
    signing::run(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app),
        "verify the macOS app signature",
    )?;
    Ok(())
}

fn windows_architecture(path: &Path) -> Result<&'static str> {
    let mut file = fs::File::open(path)?;
    let mut dos = [0; 64];
    file.read_exact(&mut dos)
        .context("read Windows executable header")?;
    ensure!(
        &dos[..2] == b"MZ",
        "Windows runtime must be a PE executable"
    );
    let offset = u64::from(u32::from_le_bytes(dos[60..64].try_into()?));
    ensure!(
        offset >= dos.len() as u64 && offset + 26 <= file.metadata()?.len(),
        "invalid PE header offset"
    );
    file.seek(SeekFrom::Start(offset))?;
    let mut pe = [0; 26];
    file.read_exact(&mut pe).context("read Windows PE header")?;
    let optional_size = u64::from(u16::from_le_bytes([pe[20], pe[21]]));
    let flags = u16::from_le_bytes([pe[22], pe[23]]);
    ensure!(
        &pe[..4] == b"PE\0\0"
            && flags & 0x2002 == 0x0002
            && optional_size >= 112
            && offset + 24 + optional_size <= file.metadata()?.len()
            && pe[24..26] == [0x0b, 0x02],
        "Windows runtime must be a 64-bit PE executable"
    );
    match [pe[4], pe[5]] {
        [0x64, 0x86] => Ok("x86_64"),
        [0x64, 0xaa] => Ok("aarch64"),
        _ => anyhow::bail!("unsupported Windows PE architecture"),
    }
}

fn linux_architecture(path: &Path) -> Result<&'static str> {
    let mut header = [0; 24];
    fs::File::open(path)?
        .read_exact(&mut header)
        .context("read Linux ELF executable header")?;
    ensure!(
        &header[..7] == b"\x7fELF\x02\x01\x01" && matches!([header[16], header[17]], [2 | 3, 0]),
        "Linux runtime must be a 64-bit little-endian ELF executable"
    );
    match [header[18], header[19]] {
        [62, 0] => Ok("x86_64"),
        [183, 0] => Ok("aarch64"),
        _ => anyhow::bail!("unsupported Linux ELF architecture"),
    }
}

fn ios_player_info(path: &Path, device: bool) -> Result<(&'static str, String)> {
    let mut header = [0; 16];
    fs::File::open(path)?
        .read_exact(&mut header)
        .context("read iOS player Mach-O header")?;
    ensure!(
        header[..4] == [0xcf, 0xfa, 0xed, 0xfe] && header[12..16] == [2, 0, 0, 0],
        "iOS runtime must be a 64-bit Mach-O executable"
    );
    let architecture = match header[4..8] {
        [12, 0, 0, 1] => "aarch64",
        [7, 0, 0, 1] if !device => "x86_64",
        _ => anyhow::bail!("unsupported iOS Mach-O architecture"),
    };
    let build = std::process::Command::new("xcrun")
        .args(["vtool", "-show-build"])
        .arg(path)
        .output()
        .context("inspect iOS player with Xcode vtool")?;
    ensure!(
        build.status.success(),
        "Xcode vtool could not inspect the iOS player: {}",
        String::from_utf8_lossy(&build.stderr).trim()
    );
    let build = std::str::from_utf8(&build.stdout)?;
    let expected = if device {
        "platform IOS"
    } else {
        "platform IOSSIMULATOR"
    };
    ensure!(
        build.lines().any(|line| line.trim() == expected),
        "iOS export requires an executable linked for {}",
        if device {
            "iOS devices"
        } else {
            "the iOS Simulator"
        }
    );
    let minimum = build
        .lines()
        .find_map(|line| line.trim().strip_prefix("minos "))
        .filter(|version| {
            version.contains('.') && version.split('.').all(|part| part.parse::<u16>().is_ok())
        })
        .context("iOS executable has no valid minimum OS version")?;
    Ok((architecture, minimum.to_owned()))
}

fn info_plist(
    name: &str,
    bundle_id: &str,
    version: &str,
    build_number: u32,
    ios_minimum: Option<&str>,
    device: bool,
    orientations: &[Orientation],
) -> String {
    let display = name
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let platform = if let Some(minimum) = ios_minimum {
        let (supported, sdk) = if device {
            ("iPhoneOS", "iphoneos")
        } else {
            ("iPhoneSimulator", "iphonesimulator")
        };
        let portrait = "<string>UIInterfaceOrientationPortrait</string>\n";
        let landscape = "<string>UIInterfaceOrientationLandscapeLeft</string>\n\
            <string>UIInterfaceOrientationLandscapeRight</string>\n";
        // The package lists what any scene needs. The player narrows it.
        let uses = |wanted| {
            orientations
                .iter()
                .any(|used| [Orientation::Dynamic, wanted].contains(used))
        };
        let orientations_list = [
            (Orientation::Portrait, portrait),
            (Orientation::Landscape, landscape),
        ]
        .into_iter()
        .filter_map(|(wanted, names)| uses(wanted).then_some(names))
        .collect::<String>();
        // An iPad app that shares the screen has to support every orientation.
        let full_screen = if orientations
            .iter()
            .any(|used| *used != Orientation::Dynamic)
        {
            "\n<key>UIRequiresFullScreen</key><true/>"
        } else {
            ""
        };
        format!(
            r#"<key>CFBundleSupportedPlatforms</key><array><string>{supported}</string></array>
<key>DTPlatformName</key><string>{sdk}</string>
<key>MinimumOSVersion</key><string>{minimum}</string>
<key>LSRequiresIPhoneOS</key><true/>
<key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
<key>UILaunchScreen</key><dict/>
<key>UISupportedInterfaceOrientations</key><array>
{orientations_list}</array>{full_screen}
<key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict>
<key>CFBundleIconFiles</key><array><string>AppIcon60x60</string><string>AppIcon76x76</string><string>AppIcon83.5x83.5</string></array>
</dict></dict>"#
        )
    } else {
        "<key>NSHighResolutionCapable</key><true/>\n<key>CFBundleIconFile</key><string>AppIcon.icns</string>".to_owned()
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>rgine-player</string>
<key>CFBundleName</key><string>{display}</string>
<key>CFBundleIdentifier</key><string>{bundle_id}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>{build_number}</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
{platform}
</dict></plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::info_plist;
    use rgine_runtime::Orientation;

    #[test]
    fn ios_packages_list_the_orientations_of_every_scene() {
        let plist = |orientations: &[Orientation]| {
            info_plist(
                "Game",
                "org.example.game",
                "1.0.0",
                1,
                Some("15.0"),
                true,
                orientations,
            )
        };
        use Orientation::{Dynamic, Landscape, Portrait};
        for (orientations, portrait, landscape, full_screen) in [
            (&[Dynamic][..], true, true, false),
            (&[Landscape], false, true, true),
            (&[Portrait], true, false, true),
            (&[Landscape, Portrait], true, true, true),
            (&[Landscape, Dynamic], true, true, true),
        ] {
            let plist = plist(orientations);
            assert_eq!(plist.contains("UIInterfaceOrientationPortrait<"), portrait);
            for side in ["Left", "Right"] {
                let name = format!("UIInterfaceOrientationLandscape{side}<");
                assert_eq!(plist.contains(&name), landscape);
            }
            assert_eq!(plist.contains("UIRequiresFullScreen"), full_screen);
        }
    }
}
