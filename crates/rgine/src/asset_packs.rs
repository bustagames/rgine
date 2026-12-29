//! Stage cooked bytes for every exporter, with the same digest namespace for
//! loose files and byte ranges. The cooker and its cache keep individual blobs.
use crate::jobs::Progress;
use anyhow::{Context, Result, ensure};
use rgine_runtime::{
    AssetBundles, DOWNLOAD_DICTIONARY_BYTES, Download, DownloadHeader, DownloadPayload, Downloads,
    MAX_COMPRESSED_PACK_PAYLOAD_BYTES, PackCompression, PackFile, PackIndex, Sources, choose_split,
    parallel_map,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

struct Blob<'a> {
    group: Option<&'a str>,
    /// The first path that added it. Files of one folder stay together in a
    /// pack, so a browser can fetch a scene in few requests.
    path: String,
    digest: String,
    bytes: Arc<[u8]>,
}

pub struct PackWriter<'a> {
    settings: Option<&'a AssetBundles>,
    blobs: BTreeMap<String, Blob<'a>>,
}

impl<'a> PackWriter<'a> {
    pub fn new(settings: Option<&'a AssetBundles>) -> Self {
        Self {
            settings,
            blobs: BTreeMap::new(),
        }
    }

    pub fn add(&mut self, path: &str, digest: String, bytes: Arc<[u8]>) {
        let group = self.settings.and_then(|settings| settings.group(path));
        match self.blobs.entry(digest) {
            Entry::Vacant(entry) => {
                let digest = entry.key().clone();
                entry.insert(Blob {
                    group: group.filter(|_| !bytes.is_empty()),
                    path: path.into(),
                    digest,
                    bytes,
                });
            }
            Entry::Occupied(mut entry) => {
                let blob = entry.get_mut();
                if blob.group != group && !blob.bytes.is_empty() {
                    // A digest gets one physical copy even when its logical
                    // paths belong to different named bundles.
                    blob.group = self
                        .settings
                        .and_then(|settings| settings.shared.as_deref());
                }
            }
        }
    }

    /// Write the packs and loose files, and return the bytes that they take.
    pub fn write(
        self,
        root: &Path,
        compression: PackCompression,
        progress: &Progress,
    ) -> Result<(PackIndex, usize)> {
        let mut bytes_written = 0;
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for blob in self.blobs.into_values() {
            if let Some(group) = blob.group {
                groups.entry(group).or_default().push(blob);
            } else {
                bytes_written += blob.bytes.len();
                fs::write(root.join(&blob.digest), &blob.bytes)?;
            }
        }
        let total = groups.values().map(|blobs| blobs.len() as u64).sum();
        let mut done = 0;
        let mut index = PackIndex::new();
        for (group, mut blobs) in groups {
            blobs.sort_by(|left, right| left.path.cmp(&right.path));
            let encoded = parallel_map(blobs.len(), |at| {
                progress.step("compress", done, total)?;
                compression.encode(&blobs[at].bytes)
            })?;
            done += blobs.len() as u64;
            let mut pack = PackFile::new(root, group)?;
            for (blob, encoded) in blobs.iter().zip(&encoded) {
                let body = encoded.as_ref().map(|(_, body)| body.len());
                bytes_written += body.unwrap_or(blob.bytes.len());
                pack.add(blob.digest.clone(), &blob.bytes, encoded.as_ref())?;
            }
            pack.finish(&mut index)?;
        }
        Ok((index, bytes_written))
    }
}

/// Packs that players download apart from the game. They wait in a folder of
/// their own until the game's package is published.
pub struct StagedDownloads {
    pub index: Downloads,
    folder: Option<tempfile::TempDir>,
    output: PathBuf,
}

/// `Game` gets its downloads in `Game-downloads` beside it.
fn downloads_output(output: &Path) -> Result<PathBuf> {
    let mut name = output
        .file_name()
        .context("choose a build output path")?
        .to_owned();
    name.push("-downloads");
    Ok(output.with_file_name(name))
}

impl StagedDownloads {
    /// Move the folder in place. Call this after the package has its own.
    pub fn publish(self, report: &mut Value) -> Result<()> {
        let Some(folder) = self.folder else {
            return Ok(());
        };
        ensure!(
            !crate::export::entry_exists(&self.output)?,
            "choose an unused build output path"
        );
        fs::rename(folder.path(), &self.output)?;
        let packs = self.index.packs.iter().map(|(name, pack)| {
            json!({"name":name,"file":pack.file,"bytes":pack.bytes,"contentBytes":pack.content_bytes})
        });
        report["downloads"] = json!({
            // Named builds move the folder once more, so give no full path.
            "folder":self.output.file_name().unwrap().to_string_lossy(),
            "packs":packs.collect::<Vec<_>>()
        });
        Ok(())
    }
}

/// One stream over all payloads finds what they have in common. That makes the
/// smallest file. The player turns it into an ordinary pack when it installs it.
fn write_download(
    folder: &Path,
    header: &mut DownloadHeader,
    mut blobs: Vec<Blob>,
    preset: u32,
    progress: &Progress,
) -> Result<Download> {
    // Similar files compress best next to each other.
    blobs.sort_by(|left, right| {
        let kind = |blob: &Blob| {
            Path::new(&blob.path)
                .extension()
                .map(|kind| kind.to_owned())
        };
        (kind(left), &left.path).cmp(&(kind(right), &right.path))
    });
    for blob in &blobs {
        ensure!(
            blob.bytes.len() <= MAX_COMPRESSED_PACK_PAYLOAD_BYTES,
            "{} is too large for a download pack, the limit is {MAX_COMPRESSED_PACK_PAYLOAD_BYTES} bytes",
            blob.path
        );
    }
    let split = parallel_map(blobs.len(), |at| choose_split(&blobs[at].bytes))?;
    header.payloads = blobs
        .iter()
        .zip(&split)
        .map(|(blob, split)| DownloadPayload {
            digest: blob.digest.clone(),
            length: blob.bytes.len() as u64,
            pcm16: split.is_some(),
        })
        .collect();
    let content_bytes = header.payloads.iter().map(|payload| payload.length).sum();
    let partial = folder.join(format!("{}.part", header.name));
    let mut file = BufWriter::new(File::create(&partial)?);
    header.write(&mut file)?;
    let mut options = lzma_rust2::LzmaOptions::with_preset(preset);
    options.dict_size = DOWNLOAD_DICTIONARY_BYTES;
    // Most bytes belong to meshes, whose values are four bytes long.
    (options.lc, options.lp) = (0, 2);
    let mut stream = lzma_rust2::Lzma2Writer::new(
        file,
        lzma_rust2::Lzma2Options {
            lzma_options: options,
            chunk_size: None,
        },
    );
    let mut done = 0;
    for (blob, split) in blobs.iter().zip(&split) {
        for part in split.as_deref().unwrap_or(&blob.bytes).chunks(1 << 20) {
            progress.step("compress", done, content_bytes)?;
            stream.write_all(part)?;
            done += part.len() as u64;
        }
    }
    let file = stream.finish()?;
    file.into_inner()?.sync_all()?;
    let mut hash = blake3::Hasher::new();
    std::io::copy(&mut File::open(&partial)?, &mut hash)?;
    let file = format!("{}-{}.rgdl", header.name, hash.finalize().to_hex());
    let bytes = fs::metadata(&partial)?.len();
    fs::rename(partial, folder.join(&file))?;
    Ok(Download {
        file,
        bytes,
        content_bytes,
        payloads: header.payloads.iter().map(|p| p.digest.clone()).collect(),
    })
}

pub struct NativeStage<'a> {
    pub resources: &'a Path,
    pub output: &'a Path,
    pub target: &'a str,
    pub development: bool,
    pub progress: &'a Progress,
}

impl NativeStage<'_> {
    pub fn run(
        &self,
        project: &rgine_runtime::Project,
        manifest: &rgine_runtime::Manifest,
        stream: &Value,
        sources: Sources,
    ) -> Result<(BTreeMap<String, String>, PackIndex, StagedDownloads)> {
        let settings = project.manifest.asset_bundles.as_ref();
        let total = sources.len() as u64;
        let mut files = BTreeMap::new();
        let mut packs = PackWriter::new(settings);
        for (path, bytes) in sources {
            self.progress.step("stage", files.len() as u64, total)?;
            let hash = blake3::hash(&bytes).to_hex().to_string();
            packs.add(&path, hash.clone(), bytes);
            files.insert(path, hash);
        }

        let mut apart = BTreeMap::<&str, Vec<Blob>>::new();
        if let Some(settings) = settings {
            let bootstrap: BTreeSet<String> = serde_json::from_value(stream["bootstrap"].clone())?;
            for (path, digest) in &files {
                let Some(group) = packs.blobs.get(digest).and_then(|blob| blob.group) else {
                    continue;
                };
                ensure!(
                    !settings.download.contains(group) || !bootstrap.contains(path),
                    "the game needs {path} to start, so it cannot be in the download pack {group}"
                );
            }
            let digests: Vec<_> = packs.blobs.keys().cloned().collect();
            for digest in digests {
                let group = packs.blobs[&digest].group;
                if let Some(group) = group.filter(|group| settings.download.contains(*group)) {
                    let blob = packs.blobs.remove(&digest).unwrap();
                    apart.entry(group).or_default().push(blob);
                }
            }
        }
        let mut downloads = StagedDownloads {
            index: Downloads {
                game: manifest.save_id.clone().unwrap_or(manifest.name.clone()),
                packs: BTreeMap::new(),
            },
            folder: None,
            output: downloads_output(self.output)?,
        };
        if !apart.is_empty() {
            ensure!(
                !crate::export::entry_exists(&downloads.output)?,
                "choose an unused build output path, {} exists",
                downloads.output.display()
            );
            let parent = downloads
                .output
                .parent()
                .filter(|p| !p.as_os_str().is_empty());
            let folder = tempfile::tempdir_in(parent.unwrap_or(Path::new(".")))?;
            let apart: Vec<_> = apart
                .into_iter()
                .map(|(group, blobs)| (group, Mutex::new(blobs)))
                .collect();
            // The project itself cannot go to other threads.
            let revision = &project.revision;
            let written = parallel_map(apart.len(), |at| {
                let (group, blobs) = &apart[at];
                let blobs = std::mem::take(&mut *blobs.lock().unwrap());
                let digests: BTreeSet<_> = blobs.iter().map(|blob| &blob.digest).collect();
                let mut header = DownloadHeader {
                    name: (*group).into(),
                    game: downloads.index.game.clone(),
                    target: self.target.into(),
                    revision: revision.clone(),
                    files: files
                        .iter()
                        .filter(|(_, digest)| digests.contains(digest))
                        .map(|(path, digest)| (path.clone(), digest.clone()))
                        .collect(),
                    payloads: Vec::new(),
                };
                let preset = if self.development { 1 } else { 9 };
                write_download(folder.path(), &mut header, blobs, preset, self.progress)
            })?;
            for ((group, _), pack) in apart.iter().zip(written) {
                downloads.index.packs.insert((*group).into(), pack);
            }
            downloads.folder = Some(folder);
        }
        let compression = if self.development {
            PackCompression::Quick
        } else {
            PackCompression::Small
        };
        let (index, _) = packs.write(self.resources, compression, self.progress)?;
        Ok((files, index, downloads))
    }
}

pub fn add_index(index: &mut Value, packs: PackIndex, downloads: Option<&Downloads>) {
    let downloads = downloads.filter(|downloads| !downloads.packs.is_empty());
    if !packs.is_empty() || downloads.is_some() {
        index["bundleFormat"] = json!(rgine_runtime::formats::PACKED_PACKAGE_FORMAT);
        index["packs"] = json!(packs);
    }
    if let Some(downloads) = downloads {
        index["downloads"] = json!(downloads);
    }
}
