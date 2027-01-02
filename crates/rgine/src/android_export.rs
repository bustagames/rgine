use crate::{cook, export, icons, jobs::Progress, signing, workspace::Workspace};
use anyhow::{Context, Result, bail, ensure};
use rgine_runtime::{CookTarget, Orientation, Project};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

pub struct AndroidBuild<'a> {
    pub host: &'a Path,
    pub output: &'a Path,
    pub development: bool,
    pub app_bundle: bool,
    pub profile_name: Option<&'a str>,
}

fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn android_manifest(
    name: &str,
    id: &str,
    version: &str,
    build_number: u32,
    target_sdk: u32,
    orientation: Orientation,
) -> String {
    // The player applies the orientation of later scenes.
    let orientation = match orientation {
        Orientation::Dynamic => "",
        Orientation::Landscape => " android:screenOrientation=\"sensorLandscape\"",
        Orientation::Portrait => " android:screenOrientation=\"portrait\"",
    };
    // Large screens ignore the orientation of apps outside the game category
    // from target SDK 36. The player handles every listed change without a restart.
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{id}" android:versionCode="{build_number}" android:versionName="{version}">
<uses-sdk android:minSdkVersion="26" android:targetSdkVersion="{target_sdk}"/>
<application android:label="{}" android:icon="@mipmap/icon" android:theme="@style/Game" android:appCategory="game" android:hasCode="false" android:extractNativeLibs="true"><activity android:name="android.app.NativeActivity" android:exported="true"{orientation} android:configChanges="orientation|screenSize|smallestScreenSize|screenLayout|keyboard|keyboardHidden|navigation|uiMode"><meta-data android:name="android.app.lib_name" android:value="rgine_render"/><intent-filter><action android:name="android.intent.action.MAIN"/><category android:name="android.intent.category.LAUNCHER"/></intent-filter></activity></application></manifest>
"#,
        xml(name)
    )
}

/// The window has no title or status bar and covers the display cutout. The
/// player hides the navigation bar and reports the safe area to the game.
fn write_themes(resources: &Path) -> Result<()> {
    for (folder, cutout) in [
        ("values", None),
        ("values-v28", Some("shortEdges")),
        ("values-v30", Some("always")),
    ] {
        let cutout = cutout.map_or_else(String::new, |mode| {
            format!("<item name=\"android:windowLayoutInDisplayCutoutMode\">{mode}</item>\n")
        });
        let folder = resources.join(folder);
        fs::create_dir_all(&folder)?;
        fs::write(
            folder.join("styles.xml"),
            format!(
                r#"<?xml version="1.0" encoding="utf-8"?>
<resources><style name="Game" parent="@android:style/Theme.DeviceDefault.NoActionBar">
<item name="android:windowFullscreen">true</item>
<item name="android:windowBackground">@android:color/black</item>
{cutout}</style></resources>
"#
            ),
        )?;
    }
    Ok(())
}

/// Launchers on every supported version use the adaptive icon. The flat image is
/// for tools that read an icon from the package.
fn write_icons(resources: &Path, project: &Project) -> Result<()> {
    let images = resources.join("mipmap-xxxhdpi");
    fs::create_dir_all(&images)?;
    fs::write(images.join("icon.png"), icons::png(project, 192)?)?;
    let layers = icons::layers(project)?;
    fs::write(
        images.join("icon_foreground.png"),
        icons::encode(&layers.foreground)?,
    )?;
    let background = if let Some(background) = &layers.background {
        fs::write(
            images.join("icon_background.png"),
            icons::encode(background)?,
        )?;
        "@mipmap/icon_background"
    } else {
        "@android:color/transparent"
    };
    let adaptive = resources.join("mipmap-anydpi-v26");
    fs::create_dir_all(&adaptive)?;
    fs::write(
        adaptive.join("icon.xml"),
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android"><background android:drawable="{background}"/><foreground android:drawable="@mipmap/icon_foreground"/></adaptive-icon>
"#
        ),
    )?;
    Ok(())
}

fn tool_dir(root: &Path, section: &str, name: &str) -> Result<PathBuf> {
    let directory = root.join(section);
    let mut versions = fs::read_dir(&directory)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| sdk_tool(path, name).is_file())
        .collect::<Vec<_>>();
    versions.sort_by_key(|path| {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|part| part.parse::<u32>().ok())
            .collect::<Vec<_>>()
    });
    versions
        .pop()
        .with_context(|| format!("missing Android SDK {section}/{name}"))
}

fn sdk_tool(directory: &Path, name: &str) -> PathBuf {
    if cfg!(windows) {
        for extension in ["exe", "bat"] {
            let path = directory.join(format!("{name}.{extension}"));
            if path.is_file() {
                return path;
            }
        }
    }
    directory.join(name)
}

fn run(command: &mut Command) -> Result<()> {
    let output = command.output()?;
    if !output.status.success() {
        bail!(
            "Android packaging command failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(())
}

const STORE_PASSWORD: &str = "RGINE_ANDROID_STORE_PASSWORD";
const KEY_PASSWORD: &str = "RGINE_ANDROID_KEY_PASSWORD";

struct ReleaseKey {
    keystore: PathBuf,
    alias: std::ffi::OsString,
    key_password: &'static str,
}

impl ReleaseKey {
    fn read(workspace: &Workspace) -> Result<Self> {
        let keystore = signing::external_file(workspace, "RGINE_ANDROID_KEYSTORE")?;
        let alias = env::var_os("RGINE_ANDROID_KEY_ALIAS")
            .filter(|alias| !alias.is_empty())
            .context("set RGINE_ANDROID_KEY_ALIAS")?;
        ensure!(
            env::var_os(STORE_PASSWORD).is_some(),
            "set {STORE_PASSWORD} in the signing environment"
        );
        Ok(Self {
            keystore,
            alias,
            key_password: if env::var_os(KEY_PASSWORD).is_some() {
                KEY_PASSWORD
            } else {
                STORE_PASSWORD
            },
        })
    }

    fn sign_apk(&self, tools: &Path, apk: &Path) -> Result<()> {
        signing::run(
            Command::new(sdk_tool(tools, "apksigner"))
                .arg("sign")
                .arg("--ks")
                .arg(&self.keystore)
                .arg("--ks-key-alias")
                .arg(&self.alias)
                .arg("--ks-pass")
                .arg(format!("env:{STORE_PASSWORD}"))
                .arg("--key-pass")
                .arg(format!("env:{}", self.key_password))
                .arg(apk),
            "sign the Android release APK",
        )?;
        run(Command::new(sdk_tool(tools, "apksigner"))
            .arg("verify")
            .arg(apk))
    }

    fn sign_bundle(&self, bundle: &Path) -> Result<()> {
        signing::run(
            Command::new(signing::tool("jarsigner"))
                .arg("-keystore")
                .arg(&self.keystore)
                .arg("-storepass:env")
                .arg(STORE_PASSWORD)
                .arg("-keypass:env")
                .arg(self.key_password)
                .arg(bundle)
                .arg(&self.alias),
            "sign the Android App Bundle",
        )?;
        run(Command::new(signing::tool("jarsigner"))
            .arg("-verify")
            .arg(bundle))
    }
}

fn build_app_bundle(
    tools: &Path,
    platform: &Path,
    root: &Path,
    key: &ReleaseKey,
    packed: bool,
) -> Result<()> {
    let bundletool = PathBuf::from(
        env::var_os("RGINE_ANDROID_BUNDLETOOL")
            .context("set RGINE_ANDROID_BUNDLETOOL to bundletool.jar")?,
    );
    ensure!(bundletool.is_file(), "bundletool.jar is unavailable");
    let compiled = root.join("compiled.zip");
    let proto = root.join("proto.apk");
    let module = root.join("base.zip");
    let bundle = root.join("Game.aab");
    run(Command::new(sdk_tool(tools, "aapt2"))
        .args(["compile", "--dir"])
        .arg(root.join("res"))
        .arg("-o")
        .arg(&compiled))?;
    run(Command::new(sdk_tool(tools, "aapt2"))
        .args(["link", "--proto-format"])
        .arg("--manifest")
        .arg(root.join("AndroidManifest.xml"))
        .arg("-I")
        .arg(platform.join("android.jar"))
        .arg("-A")
        .arg(root.join("assets"))
        .arg("-o")
        .arg(&proto)
        .arg(&compiled))?;
    let python = if cfg!(windows) { "python" } else { "python3" };
    run(Command::new(python)
        .args([
            "-I",
            "-B",
            "-c",
            include_str!("../../../tools/android-bundle-module.py"),
        ])
        .arg(&proto)
        .arg(root)
        .arg(&module))?;
    let mut command = Command::new(signing::tool("java"));
    command
        .arg("-jar")
        .arg(&bundletool)
        .arg("build-bundle")
        .arg(format!("--modules={}", module.display()))
        .arg(format!("--output={}", bundle.display()));
    let config = root.join("bundle-config.json");
    if packed {
        fs::write(
            &config,
            r#"{"compression":{"uncompressedGlob":["assets/rgine/*.rgpack"]}}"#,
        )?;
        command.arg(format!("--config={}", config.display()));
    }
    run(&mut command)?;
    key.sign_bundle(&bundle)?;
    for intermediate in [compiled, proto, module] {
        fs::remove_file(intermediate)?;
    }
    if packed {
        fs::remove_file(config)?;
    }
    Ok(())
}

impl AndroidBuild<'_> {
    pub fn run(
        &self,
        workspace: &Workspace,
        project: &Project,
        engine: &Value,
        progress: &Progress,
    ) -> Result<Value> {
        ensure!(
            !export::entry_exists(self.output)?,
            "choose an unused build output path"
        );
        ensure!(
            !self.app_bundle || !self.development,
            "an Android App Bundle requires a release build"
        );
        let release_key = (!self.development
            && (self.app_bundle || env::var_os("RGINE_ANDROID_KEYSTORE").is_some()))
        .then(|| ReleaseKey::read(workspace))
        .transpose()?;
        let debug_key = self
            .development
            .then(|| {
                if env::var_os("RGINE_ANDROID_DEBUG_KEYSTORE").is_some() {
                    signing::external_file(workspace, "RGINE_ANDROID_DEBUG_KEYSTORE")
                } else {
                    Ok(self
                        .host
                        .join(project.web_features())
                        .join("debug.keystore"))
                }
            })
            .transpose()?;
        let sdk = PathBuf::from(
            env::var_os("ANDROID_HOME")
                .or_else(|| env::var_os("ANDROID_SDK_ROOT"))
                .context("set ANDROID_HOME to the Android SDK")?,
        );
        let tools = tool_dir(
            &sdk,
            "build-tools",
            if self.app_bundle { "aapt2" } else { "aapt" },
        )?;
        let profile_settings = project.manifest.distribution.clone().unwrap_or_default();
        let target_sdk = profile_settings
            .android_target_sdk
            .unwrap_or(if self.app_bundle { 35 } else { 34 });
        let exact = sdk.join("platforms").join(format!("android-{target_sdk}"));
        let platform = if exact.join("android.jar").is_file() {
            exact
        } else {
            let latest = tool_dir(&sdk, "platforms", "android.jar")?;
            ensure!(
                latest
                    .file_name()
                    .and_then(|name| name.to_str())
                    .and_then(|name| name.strip_prefix("android-"))
                    .and_then(|name| name.split('-').next())
                    .and_then(|version| version.parse::<u32>().ok())
                    .is_some_and(|version| version >= target_sdk),
                "install Android SDK platform {target_sdk} or newer"
            );
            latest
        };
        let features = project.web_features();
        let host = self.host.join(features);
        let library = host.join("librgine_render.so");
        ensure!(
            library.is_file(),
            "missing Android player, run tools/build-android {}",
            project.web_features()
        );
        ensure!(
            debug_key.as_ref().is_none_or(|path| path.is_file()),
            "missing Android development key, run tools/build-android"
        );
        let bundle = cook::run_with_progress(workspace, project, CookTarget::Android, progress)?;
        let profile = if self.development {
            "development"
        } else {
            "release"
        };
        let signature = match (debug_key.as_ref(), release_key.as_ref()) {
            (Some(_), _) => "debug",
            (_, Some(_)) => "release",
            _ => "unsigned",
        };
        let (target, entrypoint) = if self.app_bundle {
            ("android-bundle", "Game.aab")
        } else {
            ("android", "Game.apk")
        };
        let flat = self.output.extension() == Path::new(entrypoint).extension();
        let parent = self
            .output
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let staging = tempfile::tempdir_in(parent)?;
        let assets = staging.path().join("assets/rgine");
        fs::create_dir_all(&assets)?;
        write_icons(&staging.path().join("res"), project)?;
        let stage = crate::asset_packs::NativeStage {
            resources: &assets,
            output: self.output,
            target,
            development: self.development,
            progress,
        };
        let (files, packs, downloads) =
            stage.run(project, &bundle.manifest, &bundle.stream, bundle.sources)?;
        let packed = !packs.is_empty();
        fs::copy(host.join("NOTICES.txt"), assets.join("NOTICES.txt"))?;
        fs::copy(host.join("NOTICES.txt"), staging.path().join("NOTICES.txt"))?;
        let identity = bundle
            .manifest
            .save_id
            .as_deref()
            .unwrap_or(&bundle.manifest.name);
        let id = profile_settings
            .android_application_id
            .clone()
            .unwrap_or_else(|| {
                format!(
                    "org.rgine.game.p{}",
                    &blake3::hash(identity.as_bytes()).to_hex()[..16]
                )
            });
        let app_version = profile_settings.application_version();
        let build_number = profile_settings.application_build_number();
        let mut index = json!({"bundleFormat":rgine_runtime::formats::PACKAGE_FORMAT,
            "target":target,"targetArch":"aarch64","revision":project.revision,
            "name":bundle.manifest.name,"files":files,"grids":bundle.stream["grids"],
            "materialGrids":bundle.stream["materialGrids"],"buildProfile":profile,"signature":signature,
            "applicationId":id,"applicationVersion":app_version,"buildNumber":build_number,
            "minimumSdk":26,"targetSdk":target_sdk,"engine":export::artifact_engine(engine),
            "reportEmail":bundle.manifest.report_email});
        crate::asset_packs::add_index(&mut index, packs, Some(&downloads.index));
        if let Some(name) = self.profile_name {
            index["buildProfileName"] = json!(name);
        }
        crate::modules::describe(project, &mut index);
        let manifest = android_manifest(
            &bundle.manifest.name,
            &id,
            app_version,
            build_number,
            target_sdk,
            project.orientation(&project.manifest.entry),
        );
        write_themes(&staging.path().join("res"))?;
        let manifest_file = staging.path().join("AndroidManifest.xml");
        fs::write(&manifest_file, manifest)?;
        let lib_path = staging.path().join("lib/arm64-v8a/librgine_render.so");
        fs::create_dir_all(lib_path.parent().unwrap())?;
        fs::copy(library, &lib_path)?;
        if !self.development {
            export::verify_host_contents(
                &host,
                &[lib_path.clone(), assets.join("NOTICES.txt")],
                engine,
                features,
            )?;
        }
        export::seal_identity(&mut index, &lib_path)?;
        fs::write(assets.join("project.json"), serde_json::to_vec(&index)?)?;
        let size = export::package_size(&export::list_files(staging.path())?)?;
        let limit = project
            .manifest
            .budgets
            .get(&CookTarget::Android)
            .and_then(|b| b.max_uncompressed_bytes);
        if let Some(limit) = limit {
            ensure!(
                size <= limit,
                "Android export size budget exceeded: package needs {size} bytes, limit is {limit}"
            );
        }
        let artifact = staging.path().join(entrypoint);
        if self.app_bundle {
            let key = release_key
                .as_ref()
                .context("an App Bundle requires a release key")?;
            build_app_bundle(&tools, &platform, staging.path(), key, packed)?;
        } else {
            let unaligned = staging.path().join("unaligned.apk");
            run(Command::new(sdk_tool(&tools, "aapt"))
                .args(["package", "-f", "-M"])
                .arg(&manifest_file)
                .args(["-0", "rgpack"])
                .arg("-I")
                .arg(platform.join("android.jar"))
                .arg("-S")
                .arg(staging.path().join("res"))
                .arg("-A")
                .arg(staging.path().join("assets"))
                .arg("-F")
                .arg(&unaligned))?;
            run(Command::new(sdk_tool(&tools, "aapt"))
                .current_dir(staging.path())
                .args(["add", "unaligned.apk", "lib/arm64-v8a/librgine_render.so"]))?;
            // The system extracts the compressed player, so it needs no page alignment.
            run(Command::new(sdk_tool(&tools, "zipalign"))
                .args(["-f", "4"])
                .arg(&unaligned)
                .arg(&artifact))?;
            fs::remove_file(unaligned)?;
            if let Some(key) = debug_key {
                run(Command::new(sdk_tool(&tools, "apksigner"))
                    .args(["sign", "--ks"])
                    .arg(key)
                    .args([
                        "--ks-key-alias",
                        "androiddebugkey",
                        "--ks-pass",
                        "pass:android",
                        "--key-pass",
                        "pass:android",
                    ])
                    .arg(&artifact))?;
                run(Command::new(sdk_tool(&tools, "apksigner"))
                    .arg("verify")
                    .arg(&artifact))?;
            } else if let Some(key) = release_key {
                key.sign_apk(&tools, &artifact)?;
            }
        }
        fs::remove_file(&manifest_file)?;
        fs::remove_dir_all(staging.path().join("assets"))?;
        fs::remove_dir_all(staging.path().join("lib"))?;
        fs::remove_dir_all(staging.path().join("res"))?;
        let entries = export::list_files(staging.path())?;
        progress.publish(&index)?;
        ensure!(
            !export::entry_exists(self.output)?,
            "choose an unused build output path"
        );
        let entrypoint = if flat {
            // The signed artifact already contains the notices. An APK's
            // separate incremental-install signature is optional.
            fs::rename(&artifact, self.output)?;
            self.output.file_name().unwrap().to_string_lossy()
        } else {
            fs::rename(staging.path(), self.output)?;
            entrypoint.into()
        };
        let mut report = json!({"target":target,"targetArch":"aarch64","revision":project.revision,
            "path":self.output,"buildId":index["buildId"],"entrypoint":entrypoint,"buildProfile":profile,"signature":signature,
            "applicationId":id,"applicationVersion":app_version,"buildNumber":build_number,
            "minimumSdk":26,"targetSdk":target_sdk,
            "packageFiles":entries.len(),"uncompressedBytes":size,"engine":engine,"cook":bundle.report});
        if let Some(limit) = limit {
            report["maxUncompressedBytes"] = json!(limit);
        }
        if let Some(name) = self.profile_name {
            report["buildProfileName"] = json!(name);
        }
        downloads.publish(&mut report)?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::{android_manifest, write_themes};
    use rgine_runtime::Orientation;
    use std::fs;

    #[test]
    fn manifest_locks_only_the_declared_orientation() {
        let manifest = |orientation| {
            android_manifest("A & B", "org.example.game", "1.2.3", 7, 35, orientation)
        };
        let free = manifest(Orientation::Dynamic);
        assert!(!free.contains("screenOrientation"));
        assert!(free.contains("android:label=\"A &amp; B\""));
        assert!(free.contains("android:theme=\"@style/Game\""));
        assert!(
            manifest(Orientation::Landscape)
                .contains("android:screenOrientation=\"sensorLandscape\"")
        );
        assert!(manifest(Orientation::Portrait).contains("android:screenOrientation=\"portrait\""));
    }

    #[test]
    fn themes_cover_the_cutout_where_android_supports_it() {
        let root = tempfile::tempdir().unwrap();
        write_themes(root.path()).unwrap();
        for (folder, mode) in [
            ("values", None),
            ("values-v28", Some(">shortEdges<")),
            ("values-v30", Some(">always<")),
        ] {
            let theme = fs::read_to_string(root.path().join(folder).join("styles.xml")).unwrap();
            assert!(theme.contains("android:windowFullscreen\">true"));
            assert_eq!(
                theme.contains("windowLayoutInDisplayCutoutMode"),
                mode.is_some()
            );
            assert!(mode.is_none_or(|mode| theme.contains(mode)));
        }
    }
}
