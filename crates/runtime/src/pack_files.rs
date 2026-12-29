//! Packs of cooked payloads that native players and tools read by byte range.
use crate::{PackEncoding, asset_packs::valid_group};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

pub type PackIndex = BTreeMap<String, PackSlice>;

/// The byte range of a content-addressed payload inside a packed file.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PackSlice {
    pub file: String,
    pub offset: u64,
    pub length: u64,
    pub size: u64,
    /// Each payload is compressed on its own, so that it can load on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<PackEncoding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decoded_length: Option<u64>,
}

impl PackSlice {
    pub fn filename(&self) -> Result<&str> {
        let (name, digest) = self
            .file
            .strip_suffix(".rgpack")
            .and_then(|stem| stem.rsplit_once('-'))
            .context("invalid asset pack filename")?;
        ensure!(
            valid_group(name)
                && digest.len() == 64
                && digest
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
            "invalid asset pack filename"
        );
        Ok(&self.file)
    }

    pub fn read(&self, mut source: impl Read + Seek, size: u64) -> Result<Vec<u8>> {
        ensure!(
            self.size == size
                && self
                    .offset
                    .checked_add(self.length)
                    .is_some_and(|end| end <= size),
            "invalid asset pack byte range"
        );
        let size = usize::try_from(self.length)?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(size)?;
        bytes.resize(size, 0);
        source.seek(SeekFrom::Start(self.offset))?;
        source.read_exact(&mut bytes)?;
        match (self.encoding, self.decoded_length) {
            (None, None) => Ok(bytes),
            (Some(encoding), Some(length)) => encoding.decode(&bytes, usize::try_from(length)?),
            _ => anyhow::bail!("incomplete asset pack encoding"),
        }
    }

    pub fn read_file(&self, root: &Path) -> Result<Vec<u8>> {
        let path = root.join(self.filename()?);
        let metadata = path.symlink_metadata()?;
        ensure!(metadata.is_file(), "expected a regular asset pack");
        self.read(File::open(path)?, metadata.len())
    }
}

/// Writes one pack. Its name holds the digest of its content.
pub struct PackFile<'a> {
    root: &'a Path,
    group: &'a str,
    partial: PathBuf,
    file: File,
    hasher: blake3::Hasher,
    offset: u64,
    entries: Vec<(String, PackSlice)>,
}

impl<'a> PackFile<'a> {
    pub fn new(root: &'a Path, group: &'a str) -> Result<Self> {
        ensure!(valid_group(group), "invalid asset bundle name {group:?}");
        let partial = root.join(format!("{group}-{}.part", std::process::id()));
        Ok(Self {
            root,
            group,
            file: File::create(&partial)?,
            partial,
            hasher: blake3::Hasher::new(),
            offset: 0,
            entries: Vec::new(),
        })
    }

    /// Append a payload, given with its result from [`PackCompression::encode`].
    pub fn add(
        &mut self,
        digest: String,
        bytes: &[u8],
        encoded: Option<&(PackEncoding, Vec<u8>)>,
    ) -> Result<()> {
        let body = encoded.map_or(bytes, |(_, body)| body);
        self.file.write_all(body)?;
        self.hasher.update(body);
        let slice = PackSlice {
            file: String::new(),
            offset: self.offset,
            length: body.len() as u64,
            size: 0,
            encoding: encoded.map(|(encoding, _)| *encoding),
            decoded_length: encoded.map(|_| bytes.len() as u64),
        };
        self.offset += slice.length;
        self.entries.push((digest, slice));
        Ok(())
    }

    /// Put the pack in place and return its name.
    pub fn finish(mut self, index: &mut PackIndex) -> Result<String> {
        let name = format!("{}-{}.rgpack", self.group, self.hasher.finalize().to_hex());
        self.file.sync_all()?;
        std::fs::rename(&self.partial, self.root.join(&name))?;
        for (digest, mut slice) in std::mem::take(&mut self.entries) {
            slice.file.clone_from(&name);
            slice.size = self.offset;
            index.insert(digest, slice);
        }
        Ok(name)
    }
}

impl Drop for PackFile<'_> {
    fn drop(&mut self) {
        // A finished pack has another name by now.
        let _ = std::fs::remove_file(&self.partial);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PackCompression;

    #[test]
    fn a_pack_returns_stored_and_compressed_payloads() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut index = PackIndex::new();
        let mut pack = PackFile::new(root.path(), "stage")?;
        let long = vec![42; 4096];
        pack.add("stored".into(), b"abc", None)?;
        pack.add(
            "packed".into(),
            &long,
            PackCompression::Small.encode(&long)?.as_ref(),
        )?;
        let name = pack.finish(&mut index)?;
        assert!(name.starts_with("stage-"));
        assert_eq!(index["stored"].read_file(root.path())?, b"abc");
        assert_eq!(index["packed"].read_file(root.path())?, long);
        // The index survives JSON, and a changed one is an error.
        let text = serde_json::to_string(&index)?;
        let index: PackIndex = serde_json::from_str(&text)?;
        assert_eq!(index["packed"].read_file(root.path())?, long);
        let mut slice = index["packed"].clone();
        slice.decoded_length = Some(4095);
        assert!(slice.read_file(root.path()).is_err());
        slice.decoded_length = None;
        assert!(slice.read_file(root.path()).is_err());
        assert!(PackFile::new(root.path(), "../stage").is_err());
        Ok(())
    }
}
