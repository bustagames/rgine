//! Offline cooking only. Cache metadata stays out of the player and shipped packages.
mod ktx2;
pub(crate) mod media;
use crate::jobs::Progress;

use crate::workspace::{Workspace, atomic_write};
use anyhow::{Context, Result, ensure};
use rgine_runtime::{
    CookProfile, CookTarget, Image, Manifest, Project, Sources, dependencies,
    formats::COOK_INDEX_FORMAT,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::Arc,
};

// Include only the conversion code and pinned codec versions. Moving the project,
// touching an unrelated scene, or rebuilding the CLI must not invalidate variants.
fn importer() -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"rgine-cook-v1");
    h.update(include_bytes!("cook/media.rs"));
    h.update(include_bytes!("../../runtime/src/assets.rs"));
    h.update(include_bytes!("../../../Cargo.lock"));
    h.finalize().to_hex().to_string()
}

fn texture_variant(
    cache: &Path,
    importer: &str,
    fallback: &[u8],
) -> Result<(String, String, usize, bool)> {
    let mut key = blake3::Hasher::new();
    key.update(importer.as_bytes());
    key.update(include_bytes!("cook/ktx2.rs"));
    key.update(blake3::hash(fallback).as_bytes());
    let key = key.finalize().to_hex().to_string();
    let (bytes, hit) = if let Some(cached) = lookup(cache, &key) {
        (cached, true)
    } else {
        let bytes = ktx2::encode(&Image::decode(fallback)?);
        store(cache, &key, &bytes)?;
        (bytes.into(), false)
    };
    Ok((key, digest(&bytes), bytes.len(), hit))
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub target: CookTarget,
    #[serde(default)]
    pub compare_cache: bool,
}

pub struct Bundle {
    pub stream: Value,
    pub manifest: Manifest,
    pub sources: Sources,
    pub report: Value,
    pub sprite_textures: BTreeMap<String, String>,
}

pub fn parse_target(value: &str) -> Result<CookTarget, String> {
    serde_json::from_value(json!(value)).map_err(|err| err.to_string())
}

enum Transform {
    Texture,
    Audio,
    Copy,
}
impl Transform {
    fn select(path: &str, p: CookProfile) -> Self {
        if path.ends_with(".png") && (p.png_max_edge.is_some() || p.png_compression.is_some()) {
            Self::Texture
        } else if path.ends_with(".wav")
            && (p.wav_max_hz.is_some() || p.wav_mono || p.wav_bits.is_some())
        {
            Self::Audio
        } else {
            Self::Copy
        }
    }
    fn settings(&self, p: CookProfile) -> Value {
        match self {
            Self::Texture => {
                json!({"type":"png","maxEdge":p.png_max_edge,"compression":p.png_compression})
            }
            Self::Audio => {
                json!({"type":"wav","maxHz":p.wav_max_hz,"mono":p.wav_mono,"bits":p.wav_bits})
            }
            Self::Copy => json!({"type":"copy"}),
        }
    }
}

fn digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

// Keep raw, content-addressed blobs separate from lookup records. The blob is
// durable before its key becomes visible. A damaged or missing pair is a miss.
pub(crate) fn lookup(cache: &Path, key: &str) -> Option<Arc<[u8]>> {
    let index = cache.join(format!("{key}.key"));
    let metadata = index.symlink_metadata().ok()?;
    if !metadata.is_file() || metadata.len() != 64 {
        return None;
    }
    let entry = fs::read(index).ok()?;
    if entry.len() != 64 {
        return None;
    }
    let (hash, check) = entry.split_at(32);
    if blake3::hash(&[key.as_bytes(), hash].concat()).as_bytes() != check {
        return None;
    }
    let hash = blake3::Hash::from_bytes(hash.try_into().ok()?);
    let path = cache.join(format!("{}.blob", hash.to_hex()));
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    (blake3::hash(&bytes) == hash).then(|| bytes.into())
}

pub(crate) fn store_blob(cache: &Path, bytes: &[u8]) -> Result<String> {
    let hash = digest(bytes);
    store_once(&cache.join(format!("{hash}.blob")), bytes)?;
    Ok(hash)
}

/// Write a file named after its content, unless an earlier or a parallel cook did.
fn store_once(path: &Path, bytes: &[u8]) -> Result<()> {
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() == bytes.len() as u64)
        || !fs::read(path).is_ok_and(|existing| existing == bytes)
    {
        atomic_write(path, bytes)?;
    }
    Ok(())
}

pub(crate) fn store(cache: &Path, key: &str, bytes: &[u8]) -> Result<()> {
    let hash = blake3::Hash::from_hex(store_blob(cache, bytes)?)?;
    let check = blake3::hash(&[key.as_bytes(), hash.as_bytes()].concat());
    let record = [hash.as_bytes().as_slice(), check.as_bytes().as_slice()].concat();
    atomic_write(&cache.join(format!("{key}.key")), &record)
}

/// Give the player only the shaders that this game's scenes draw with.
pub(crate) fn pack_shaders(project: &Project, manifest: &mut Manifest, sources: &mut Sources) {
    let names: BTreeSet<_> = project
        .scenes
        .values()
        .flat_map(rgine_render::shaders::needed)
        .collect();
    let shaders = names.into_iter().map(|name| {
        let source = rgine_render::shaders::embedded(name).expect("tools contain every shader");
        (name, source)
    });
    Project::pack_shaders(manifest, sources, shaders);
}

/// The icons in the texts of a browser's HUD, with their images inside.
pub(crate) fn page_icons(project: &Project) -> Result<Value> {
    let icons = project.manifest.icons.iter().map(|(name, icon)| {
        let image = project.sources.get(&icon.path);
        let image = image.with_context(|| format!("icons.{name} needs a path"))?;
        let mut entry = serde_json::to_value(icon)?;
        entry["src"] = json!(format!("data:image/png;base64,{}", base64(image)));
        entry.as_object_mut().unwrap().remove("path");
        Ok((name.clone(), entry))
    });
    Ok(Value::Object(icons.collect::<Result<_>>()?))
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let byte = |at: usize| u32::from(part.get(at).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for at in 0..4 {
            let letter = LETTERS[(bits >> (18 - 6 * at)) as usize & 63];
            output.push(if at <= part.len() { letter.into() } else { '=' });
        }
    }
    output
}

/// Give a native player the glyphs of this game's texts and the fonts that they
/// need besides its own.
/// Browsers bring their own fonts.
fn pack_fonts(
    project: &Project,
    target: CookTarget,
    manifest: &mut Manifest,
    sources: &mut Sources,
) -> Result<Value> {
    let fonts = match target {
        CookTarget::Web => BTreeMap::new(),
        _ => rgine_render::fonts::packs(project, sources, true)?,
    };
    let sizes = fonts.iter().map(|(name, bytes)| (name, bytes.len()));
    let report = json!(sizes.collect::<BTreeMap<_, _>>());
    Project::pack_fonts(manifest, sources, fonts);
    Ok(report)
}

pub fn run(workspace: &Workspace, project: &Project, target: CookTarget) -> Result<Bundle> {
    run_with_progress(workspace, project, target, &Progress::default())
}

pub fn run_with_progress(
    workspace: &Workspace,
    project: &Project,
    target: CookTarget,
    progress: &Progress,
) -> Result<Bundle> {
    let cache = workspace.artifacts()?.join("cache");
    let mut bundle = run_in_cache(project, target, progress, &cache)?;
    if let Some(models) = crate::model_import::report(project, &cache)? {
        bundle.report["models"] = models;
    }
    Ok(bundle)
}

/// Compare the same source revision on an empty and then populated variant cache.
pub fn compare_cache(
    workspace: &Workspace,
    project: &Project,
    target: CookTarget,
    progress: &Progress,
) -> Result<Value> {
    let temp = tempfile::Builder::new()
        .prefix("cook-compare-")
        .tempdir_in(workspace.artifacts()?.join("temp"))?;
    let mut reports = Vec::with_capacity(2);
    for phase in ["clean-cook", "incremental-cook"] {
        progress.step(phase, 0, 0)?;
        let mut report = run_in_cache(project, target, progress, temp.path())?.report;
        // The index is removed with this disposable cache.
        report
            .as_object_mut()
            .expect("cook report object")
            .remove("index");
        reports.push(report);
    }
    let [clean, incremental] = reports.as_slice() else {
        unreachable!()
    };
    ensure!(
        clean["bundle"] == incremental["bundle"],
        "clean and incremental cooks produced different indexes: {} and {}",
        clean["bundle"],
        incremental["bundle"]
    );
    Ok(
        json!({"kind":"cook-comparison","revision":project.revision,"target":target,"bundle":clean["bundle"],
        "identical":true,"clean":clean,"incremental":incremental}),
    )
}

fn run_in_cache(
    project: &Project,
    target: CookTarget,
    progress: &Progress,
    cache: &Path,
) -> Result<Bundle> {
    let started = std::time::Instant::now();
    progress.step("cook", 0, 0)?;
    project.check_modules(target)?;
    project.check_tier(target)?;
    let (mut manifest, mut sources) = project.cook(target)?;
    let default_profile = project
        .manifest
        .cook
        .get(&target)
        .copied()
        .unwrap_or_default();
    let overrides: BTreeMap<_, _> = project
        .manifest
        .assets
        .values()
        .filter_map(|asset| Some((asset.path.as_str(), *asset.cook.get(&target)?)))
        .collect();
    let profile_for = |path: &str| overrides.get(path).copied().unwrap_or(default_profile);
    let version = importer();
    // Multiple IDs (e.g. UI layouts) can refer to one file. Union their dependency graphs.
    let mut inputs = BTreeMap::<String, BTreeSet<String>>::new();
    for (id, asset) in &manifest.assets {
        inputs
            .entry(asset.path.clone())
            .or_default()
            .extend(dependencies(&manifest.assets, id)?);
    }
    let mut hits = 0;
    let mut misses = 0;
    let mut source_bytes = 0u64;
    let mut asset_bytes = 0u64;
    let mut variants = BTreeMap::new();
    let mut texture_variants = BTreeMap::new();
    let mut texture_hits = 0;
    let mut texture_bytes = 0u64;
    let total = inputs.len() as u64;
    let prepared = started.elapsed();
    let transforming = std::time::Instant::now();
    for (path, ids) in inputs {
        progress.step("cook", variants.len() as u64, total)?;
        let profile = profile_for(&path);
        let transform = Transform::select(&path, profile);
        let settings = transform.settings(profile);
        let mut graph = BTreeMap::new();
        for id in ids {
            let asset = &manifest.assets[&id];
            let input_profile = profile_for(&asset.path);
            graph.insert(
                id,
                (
                    &asset.dependencies,
                    project.source_hash(&asset.path).to_hex().to_string(),
                    Transform::select(&asset.path, input_profile).settings(input_profile),
                    asset
                        .path
                        .ends_with(".png")
                        .then_some(input_profile.texture_format),
                ),
            );
        }
        let source = project.source_hash(&path).to_hex().to_string();
        let key = digest(&serde_json::to_vec(&(
            &version, target, &source, &settings, graph,
        ))?);
        let input = &project.sources[&path];
        let bytes: Arc<[u8]> = if matches!(transform, Transform::Copy) {
            input.clone()
        } else if let Some(cached) = lookup(cache, &key) {
            hits += 1;
            cached
        } else {
            misses += 1;
            let output = match transform {
                Transform::Texture => media::texture(input, profile),
                Transform::Audio => media::audio(input, profile),
                Transform::Copy => unreachable!(),
            }
            .with_context(|| format!("cook {target:?} asset {path}"))?;
            store(cache, &key, &output)?;
            output.into()
        };
        if matches!(transform, Transform::Texture) {
            for (id, grid) in project
                .scenes
                .values()
                .flat_map(|scene| scene.sprite_sheets())
            {
                if manifest.assets[id].path == path
                    && profile
                        .png_max_edge
                        .is_some_and(|limit| grid.iter().any(|n| *n > limit))
                {
                    manifest.assets.get_mut(id).unwrap().sprite_grid = Some(grid);
                }
            }
        }
        source_bytes += input.len() as u64;
        asset_bytes += bytes.len() as u64;
        let output_hash = if matches!(transform, Transform::Copy) {
            source.clone()
        } else {
            digest(&bytes)
        };
        variants.insert(
            path.clone(),
            json!({"key":key,"source":source,"inputBytes":input.len(),
            "output":output_hash,"outputBytes":bytes.len(),"settings":settings}),
        );
        if path.ends_with(".png") && profile.texture_format.is_some() {
            let (key, hash, size, hit) = texture_variant(cache, &version, &bytes)
                .with_context(|| format!("cook {target:?} KTX2 texture {path}"))?;
            texture_hits += usize::from(hit);
            texture_bytes += size as u64;
            texture_variants.insert(path.clone(), hash.clone());
            let variant = variants.get_mut(&path).unwrap();
            variant["fallback"] = json!(output_hash);
            variant["texture"] =
                json!({"container":"ktx2","format":"bc3-srgb","key":key,"hash":hash,"bytes":size});
        }
        sources.insert(path, bytes);
    }
    pack_shaders(project, &mut manifest, &mut sources);
    let fonts = pack_fonts(project, target, &mut manifest, &mut sources)?;
    sources.insert(
        "game.toml".into(),
        toml::to_string(&manifest)?.into_bytes().into(),
    );
    let transformed = transforming.elapsed();
    let indexing = std::time::Instant::now();
    // Re-open exactly what a player will receive, including resized atlas metadata.
    let cooked = Project::read_cached(Some(project), |path| {
        sources.get(path).cloned().context("missing cooked file")
    })?;
    let mut files = BTreeMap::new();
    let mut portable_files = BTreeMap::new();
    for (path, bytes) in &cooked.sources {
        progress.step("index", files.len() as u64, cooked.sources.len() as u64)?;
        let hash = if variants
            .get(path)
            .is_some_and(|entry| entry["settings"]["type"] != "copy")
        {
            cooked.source_hash(path).to_hex().to_string()
        } else {
            store_blob(cache, bytes)?
        };
        if let Some(texture) = texture_variants.get(path) {
            portable_files.insert(path, hash);
            files.insert(path, texture.clone());
        } else {
            files.insert(path, hash);
        }
    }
    let stream = cooked.stream_plan()?;
    let sprite_textures = cooked
        .scenes
        .values()
        .filter_map(|scene| {
            let path = &manifest.assets.get(scene.atlas.as_ref()?)?.path;
            Some((path.clone(), texture_variants.get(path)?.clone()))
        })
        .collect();
    let mut index = json!({"version":COOK_INDEX_FORMAT,"importer":version,"target":target,"files":files,"grids":stream["grids"],"materialGrids":stream["materialGrids"],"variants":variants});
    if !portable_files.is_empty() {
        index["portableFiles"] = json!(portable_files);
    }
    let data = serde_json::to_vec(&index)?;
    let bundle = digest(&data);
    let location = cache.join(format!("{bundle}.json"));
    store_once(&location, &data)?;
    ensure!(
        cooked.manifest.cook.is_empty()
            && cooked
                .manifest
                .assets
                .values()
                .all(|asset| asset.cook.is_empty()),
        "build settings leaked into runtime manifest"
    );
    let mut report = json!({"target":target,"revision":project.revision,"profile":default_profile,"memoryLimits":manifest.memory_limits(target),
        "bootstrapBytes":stream["bootstrapBytes"],"bootstrapFiles":stream["bootstrapFiles"],
        "bundle":bundle,"index":location,"files":files.len(),"assets":variants.len(),
        "sourceAssetBytes":source_bytes,"cookedAssetBytes":asset_bytes,
        "hits":hits,"misses":misses,"copied":variants.len()-hits-misses});
    let ms = |duration: std::time::Duration| duration.as_secs_f64() * 1000.;
    report["timingsMs"] = json!({"prepare":ms(prepared),"variants":ms(transformed),
        "index":ms(indexing.elapsed()),"total":ms(started.elapsed())});
    let asset_profiles: BTreeMap<_, _> = overrides
        .into_iter()
        .filter(|(path, _)| variants.contains_key(*path))
        .collect();
    if !asset_profiles.is_empty() {
        report["assetProfiles"] = json!(asset_profiles);
    }
    if !texture_variants.is_empty() {
        report["textureVariants"] = json!({"count":texture_variants.len(),"hits":texture_hits,
            "misses":texture_variants.len()-texture_hits,"bytes":texture_bytes});
    }
    if fonts.as_object().is_some_and(|fonts| !fonts.is_empty()) {
        report["fonts"] = fonts;
    }
    Ok(Bundle {
        stream,
        manifest,
        sources: cooked.sources,
        report,
        sprite_textures,
    })
}

pub fn test(
    workspace: &Workspace,
    scenario: &str,
    seed: Option<u32>,
    target: Option<CookTarget>,
) -> Result<Value> {
    test_project(
        workspace,
        workspace.load()?,
        scenario,
        seed,
        target,
        &Progress::default(),
    )
}

/// Replay a scenario and keep its readable log under `.rgine/logs`.
pub fn test_project(
    workspace: &Workspace,
    project: Project,
    scenario: &str,
    seed: Option<u32>,
    target: Option<CookTarget>,
    progress: &Progress,
) -> Result<Value> {
    let result = run_test(workspace, project, scenario, seed, target, progress);
    let text = match &result {
        Ok(report) => log_lines(&report["log"]),
        Err(error) => format!("ERROR {error:#}\n"),
    };
    let logs = workspace.artifacts()?.join("logs");
    atomic_write(
        &logs.join("test.log"),
        format!("{scenario}\n{text}").as_bytes(),
    )?;
    result
}

/// Render the records of a replay report one per line.
pub fn log_lines(records: &Value) -> String {
    let mut text = String::new();
    for record in records.as_array().into_iter().flatten() {
        let field = |name: &str| record[name].as_str().unwrap_or_default();
        text += &format!(
            "{} [{} tick {}] {}: {}",
            field("level").to_uppercase(),
            field("scene"),
            record["tick"],
            field("source"),
            field("message")
        );
        if record["count"] != 1 {
            text += &format!(" (x{})", record["count"]);
        }
        text.push('\n');
    }
    text
}

fn run_test(
    workspace: &Workspace,
    project: Project,
    scenario: &str,
    seed: Option<u32>,
    target: Option<CookTarget>,
    progress: &Progress,
) -> Result<Value> {
    use std::sync::Mutex;
    let mut hud = rgine_render::ui_html::HudStateCheck::default();
    let observe = move |game: &rgine_runtime::Session| hud.check(game);
    let tick = |done, total| progress.step("replay", done, total);
    let route = project
        .tests
        .get(scenario)
        .with_context(|| format!("unknown scenario {scenario}"))?
        .clone();
    let Some(target) = target else {
        return rgine_runtime::replay_with_progress(project, scenario, &route, seed, tick, observe);
    };
    let report = run_with_progress(workspace, &project, target, progress)?.report;
    drop(project);
    let path = Path::new(report["index"].as_str().context("missing cook index")?);
    let data = fs::read(path)?;
    ensure!(
        digest(&data) == report["bundle"],
        "invalid cook index digest"
    );
    let index: Value = serde_json::from_slice(&data)?;
    ensure!(
        index["version"] == COOK_INDEX_FORMAT,
        "unsupported cook index version {}, regenerate the cook cache with the pinned engine",
        index["version"]
    );
    let index = serde_json::from_value(index)?;
    let cache = path.parent().context("missing cache directory")?.to_owned();
    let reads = Arc::new(Mutex::new((0u64, 0u64)));
    let counters = reads.clone();
    let player =
        rgine_runtime::BundlePlayer::open(&index, seed.unwrap_or(route.seed), move |key| {
            let file = cache.join(format!("{}.blob", key.to_hex()));
            ensure!(
                file.symlink_metadata()?.is_file(),
                "expected a regular cooked blob"
            );
            let data = fs::read(file)?;
            let mut totals = counters.lock().unwrap();
            totals.0 += 1;
            totals.1 += data.len() as u64;
            Ok(data.into())
        })?;
    let mut output = player.replay(scenario, &route, tick, observe)?;
    output["cook"] = report;
    let (count, bytes) = *reads.lock().unwrap();
    output["bundleReads"] = json!({"count":count,"bytes":bytes});
    Ok(output)
}
