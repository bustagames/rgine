//! Packs that a player downloads after the game. The file is one compressed
//! stream, as small as it can be, and is no good for loading a single asset.
//! Installing it checks every payload and writes an ordinary pack.
//!
//! Layout: `RGDL`, `u32` format, `u32` header length, the JSON header, and a
//! LZMA2 stream of the payloads in the order of the header. LZMA2 makes smaller
//! files than Zstandard and decodes several times slower, which only an
//! installation has to wait for.
use crate::{
    MAX_COMPRESSED_PACK_PAYLOAD_BYTES, PackCompression, PackFile, PackIndex, PackSlice,
    asset_packs::valid_group, join_samples, parallel_map,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufReader, Read, Write},
    path::{Path, PathBuf},
};

const MAGIC: &[u8; 4] = b"RGDL";
const FORMAT: u32 = 1;
const EXTENSION: &str = "rgdl";
const MAX_HEADER_BYTES: u32 = 16_000_000;
/// A decoder needs this much memory, also on a phone.
pub const DOWNLOAD_DICTIONARY_BYTES: u32 = 32 << 20;
const INSTALL_BATCH_BYTES: usize = 32_000_000;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DownloadPayload {
    pub digest: String,
    pub length: u64,
    /// The stream holds the output of [`crate::split_samples`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pcm16: bool,
}

/// Later versions may add fields, so unknown ones are not an error.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DownloadHeader {
    pub name: String,
    /// The save ID of the game, or its name.
    pub game: String,
    pub target: String,
    /// The game revision that exported the pack.
    pub revision: String,
    /// Digests by project path.
    pub files: BTreeMap<String, String>,
    pub payloads: Vec<DownloadPayload>,
}

impl DownloadHeader {
    pub fn write(&self, mut file: impl Write) -> Result<()> {
        let header = serde_json::to_vec(self)?;
        let length = u32::try_from(header.len())?;
        ensure!(
            length <= MAX_HEADER_BYTES,
            "download pack has too many files"
        );
        file.write_all(MAGIC)?;
        file.write_all(&FORMAT.to_le_bytes())?;
        file.write_all(&length.to_le_bytes())?;
        file.write_all(&header)?;
        Ok(())
    }

    pub fn read(mut file: impl Read) -> Result<Self> {
        let mut start = [0; 12];
        file.read_exact(&mut start)
            .context("truncated download pack")?;
        ensure!(&start[..4] == MAGIC, "not a download pack");
        let format = u32::from_le_bytes(start[4..8].try_into()?);
        ensure!(
            format == FORMAT,
            "unsupported download pack format {format}, this player reads {FORMAT}"
        );
        let length = u32::from_le_bytes(start[8..].try_into()?);
        ensure!(length <= MAX_HEADER_BYTES, "invalid download pack header");
        let mut header = vec![0; length as usize];
        file.read_exact(&mut header)
            .context("truncated download pack")?;
        let header: Self = serde_json::from_slice(&header)?;
        ensure!(valid_group(&header.name), "invalid download pack name");
        Ok(header)
    }
}

/// One pack that a game offers for download, as its package lists it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub file: String,
    pub bytes: u64,
    /// Bytes of the content after installing, before compression.
    pub content_bytes: u64,
    pub payloads: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Downloads {
    pub game: String,
    pub packs: BTreeMap<String, Download>,
}

#[derive(Deserialize, Serialize)]
struct Installed {
    packs: PackIndex,
}

/// Install a downloaded pack into `folder`, and replace an older one of the
/// same name. Nothing changes unless the whole file is good.
pub fn install_download(source: &Path, folder: &Path, game: &str) -> Result<String> {
    let mut file = BufReader::new(File::open(source)?);
    let header = DownloadHeader::read(&mut file)?;
    ensure!(
        header.game == game,
        "download pack {} belongs to another game",
        header.name
    );
    fs::create_dir_all(folder)?;
    let mut stream = lzma_rust2::Lzma2Reader::new(file, DOWNLOAD_DICTIONARY_BYTES, None);
    let mut pack = PackFile::new(folder, &header.name)?;
    let mut rest = header.payloads.as_slice();
    while !rest.is_empty() {
        let mut batch = Vec::new();
        let mut size = 0;
        while let Some((payload, next)) = rest.split_first() {
            let length = usize::try_from(payload.length)?;
            ensure!(
                length <= MAX_COMPRESSED_PACK_PAYLOAD_BYTES,
                "invalid download pack payload length"
            );
            if size > 0 && size + length > INSTALL_BATCH_BYTES {
                break;
            }
            // Memory grows with what arrives and not with what the header says.
            let mut bytes = Vec::new();
            (&mut stream)
                .take(payload.length)
                .read_to_end(&mut bytes)
                .context("damaged download pack")?;
            ensure!(bytes.len() == length, "truncated download pack");
            size += length;
            batch.push((payload, bytes));
            rest = next;
        }
        let ready = parallel_map(batch.len(), |index| {
            let (payload, bytes) = &batch[index];
            let joined = payload.pcm16.then(|| join_samples(bytes)).transpose()?;
            let bytes = joined.as_ref().unwrap_or(bytes);
            ensure!(
                blake3::hash(bytes).to_hex().as_str() == payload.digest,
                "download pack content digest mismatch"
            );
            let encoded = PackCompression::Quick.encode(bytes)?;
            Ok((joined, encoded))
        })?;
        for ((payload, bytes), (joined, encoded)) in batch.iter().zip(&ready) {
            let bytes = joined.as_ref().unwrap_or(bytes);
            pack.add(payload.digest.clone(), bytes, encoded.as_ref())?;
        }
    }
    ensure!(
        stream.read(&mut [0]).context("damaged download pack")? == 0,
        "download pack has more content than its header"
    );
    let mut packs = PackIndex::new();
    let current = pack.finish(&mut packs)?;
    let index = folder.join(format!("{}.json", header.name));
    let partial = index.with_extension("part");
    let mut file = File::create(&partial)?;
    file.write_all(&serde_json::to_vec(&Installed { packs })?)?;
    file.sync_all()?;
    drop(file);
    fs::rename(partial, index)?;
    // The new index is in place, so an older pack has no readers.
    for entry in fs::read_dir(folder)?.flatten() {
        let name = entry.file_name();
        let older = name
            .to_str()
            .and_then(|name| name.strip_suffix(".rgpack")?.rsplit_once('-'))
            .is_some_and(|(group, _)| group == header.name);
        if older && name != current.as_str() {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(header.name)
}

/// Finds the payloads of a native game in its package and installed downloads.
#[derive(Debug, Default)]
pub struct PackedFiles {
    packs: PackIndex,
    downloads: Downloads,
    folder: PathBuf,
    installed: PackIndex,
}

impl PackedFiles {
    /// Install each `.rgdl` file that waits in the game's download folder under
    /// `data_dir`, then read what is installed. A bad file must not keep the
    /// game from starting, so its error is returned beside the result.
    pub fn open(
        packs: PackIndex,
        downloads: Downloads,
        data_dir: &Path,
    ) -> (Self, Vec<anyhow::Error>) {
        let mut files = Self {
            folder: Self::folder(data_dir, &downloads.game),
            packs,
            downloads,
            installed: PackIndex::new(),
        };
        let mut errors = Vec::new();
        if files.downloads.packs.is_empty() {
            return (files, errors);
        }
        let list = |extension: &str| {
            let mut paths: Vec<_> = fs::read_dir(&files.folder)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|found| found == extension))
                .collect();
            paths.sort();
            paths
        };
        for path in list(EXTENSION) {
            let result = install_download(&path, &files.folder, &files.downloads.game);
            let after = match result {
                Ok(_) => fs::remove_file(&path),
                Err(error) => {
                    errors.push(error.context(format!("install {}", path.display())));
                    fs::rename(&path, path.with_extension("rejected"))
                }
            };
            if let Err(error) = after {
                errors.push(error.into());
            }
        }
        let mut installed = PackIndex::new();
        for path in list("json") {
            let read = || -> Result<Installed> { Ok(serde_json::from_slice(&fs::read(&path)?)?) };
            match read() {
                Ok(index) => installed.extend(index.packs),
                Err(error) => errors.push(error.context(format!("read {}", path.display()))),
            }
        }
        files.installed = installed;
        (files, errors)
    }

    /// Where downloads of one game wait and where they are installed.
    pub fn folder(data_dir: &Path, game: &str) -> PathBuf {
        let game = blake3::hash(game.as_bytes()).to_hex();
        data_dir.join("downloads").join(&game[..16])
    }

    /// Read a payload. `package` reads it from the game's own files, given its
    /// place in a pack there. The caller still checks the digest.
    pub fn read(
        &self,
        digest: &str,
        package: impl FnOnce(Option<&PackSlice>) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        if let Some(slice) = self.packs.get(digest) {
            return package(Some(slice));
        }
        let mut downloads = self.downloads.packs.iter();
        let Some((name, _)) =
            downloads.find(|(_, pack)| pack.payloads.iter().any(|payload| payload == digest))
        else {
            return package(None);
        };
        self.installed
            .get(digest)
            .with_context(|| format!("download pack {name} is not installed or is outdated"))?
            .read_file(&self.folder)
            .with_context(|| format!("read download pack {name}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pack_codec::wav, split_samples};

    fn header(name: &str, contents: &[Vec<u8>]) -> DownloadHeader {
        DownloadHeader {
            name: name.into(),
            game: "game".into(),
            target: "linux".into(),
            revision: "1".into(),
            files: BTreeMap::new(),
            payloads: contents
                .iter()
                .map(|bytes| DownloadPayload {
                    digest: blake3::hash(bytes).to_hex().to_string(),
                    length: bytes.len() as u64,
                    pcm16: split_samples(bytes).is_some(),
                })
                .collect(),
        }
    }

    fn write(path: &Path, header: &DownloadHeader, contents: &[Vec<u8>]) -> Result<()> {
        let mut file = Vec::new();
        header.write(&mut file)?;
        let body = contents
            .iter()
            .flat_map(|bytes| split_samples(bytes).unwrap_or_else(|| bytes.clone()))
            .collect::<Vec<_>>();
        let mut stream = lzma_rust2::Lzma2Writer::new(file, Default::default());
        stream.write_all(&body)?;
        let file = stream.finish()?;
        fs::create_dir_all(path.parent().unwrap())?;
        Ok(fs::write(path, file)?)
    }

    fn downloads(header: &DownloadHeader) -> Downloads {
        let pack = Download {
            file: "winter.rgdl".into(),
            bytes: 1,
            content_bytes: 1,
            payloads: header.payloads.iter().map(|p| p.digest.clone()).collect(),
        };
        Downloads {
            game: "game".into(),
            packs: BTreeMap::from([("winter".into(), pack)]),
        }
    }

    #[test]
    fn a_waiting_download_installs_once_and_an_update_replaces_it() -> Result<()> {
        let data = tempfile::tempdir()?;
        let folder = PackedFiles::folder(data.path(), "game");
        let no_package = |_: Option<&PackSlice>| anyhow::bail!("not in the package");
        let mut contents = vec![b"mesh".repeat(900), wav(2, 16, &[1; 4000]), Vec::new()];
        for update in 0..2 {
            contents[0].push(update);
            let header = header("winter", &contents);
            let digest = &header.payloads[0].digest;
            // The game starts without it, and says which pack it needs.
            let open = || PackedFiles::open(PackIndex::new(), downloads(&header), data.path());
            let (files, errors) = open();
            assert!(errors.is_empty());
            let error = files.read(digest, no_package).unwrap_err();
            assert!(error.to_string().contains("winter"), "{error:#}");
            assert!(files.read("other", no_package).is_err());
            write(&folder.join("any name.rgdl"), &header, &contents)?;
            for _ in 0..2 {
                let (files, errors) = open();
                assert!(errors.is_empty(), "{errors:?}");
                for (payload, bytes) in header.payloads.iter().zip(&contents) {
                    assert_eq!(&files.read(&payload.digest, no_package)?, bytes);
                }
            }
            // One pack and its index remain.
            assert_eq!(fs::read_dir(&folder)?.count(), 2);
        }
        Ok(())
    }

    #[test]
    fn a_bad_download_leaves_the_installed_pack_alone() -> Result<()> {
        let data = tempfile::tempdir()?;
        let folder = PackedFiles::folder(data.path(), "game");
        let contents = vec![b"mesh".repeat(900), b"text".repeat(500)];
        let good = header("winter", &contents);
        let waiting = folder.join("winter.rgdl");
        write(&waiting, &good, &contents)?;
        assert_eq!(install_download(&waiting, &folder, "game")?, "winter");
        let bytes = fs::read(&waiting)?;

        let mut other_game = good.clone();
        other_game.game = "other".into();
        let mut wrong_digest = good.clone();
        wrong_digest.payloads[1].digest = "0".repeat(64);
        let mut too_long = good.clone();
        too_long.payloads[1].length = 1 << 40;
        let mut outside = good.clone();
        outside.name = "../winter".into();
        let mut shorter = good.clone();
        shorter.payloads.pop();
        let mut cases = vec![
            bytes[..bytes.len() - 9].to_vec(),
            bytes[..10].to_vec(),
            b"PK\x03\x04 something else".to_vec(),
        ];
        for header in [other_game, wrong_digest, too_long, outside, shorter] {
            write(&waiting, &header, &contents)?;
            cases.push(fs::read(&waiting)?);
        }
        for (case, bytes) in cases.into_iter().enumerate() {
            fs::write(&waiting, bytes)?;
            let (files, errors) =
                PackedFiles::open(PackIndex::new(), downloads(&good), data.path());
            assert_eq!(errors.len(), 1, "case {case}");
            assert!(!waiting.exists());
            let unfinished = |entry: fs::DirEntry| entry.path().extension().unwrap() == "part";
            assert!(!fs::read_dir(&folder)?.flatten().any(unfinished));
            for (payload, bytes) in good.payloads.iter().zip(&contents) {
                let read = files.read(&payload.digest, |_| anyhow::bail!("package"))?;
                assert_eq!(&read, bytes);
            }
        }
        Ok(())
    }
}
