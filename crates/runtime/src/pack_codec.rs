//! Lossless compression of the payloads in asset packs. A payload stays as it
//! is when compression would not pay for the time to undo it.
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// No payload may claim to decode to more than this.
pub const MAX_COMPRESSED_PACK_PAYLOAD_BYTES: usize = 200_000_000;

#[derive(Clone, Copy, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackEncoding {
    /// A zlib stream, which browsers decode themselves.
    Zlib,
    /// 16-bit WAV samples that [`split_samples`] rearranged. web/stream.js
    /// has its own copy of [`join_samples`].
    ZlibPcm16,
    Zstd,
    ZstdPcm16,
}

/// How hard the exporter works on each payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackCompression {
    /// For browsers.
    Web,
    /// Development builds and installed downloads.
    Quick,
    /// Release builds. Slower to export, and as quick to load.
    Small,
}

/// The 16-bit samples in a WAV file and its channel count. This reads nothing
/// after the start of the samples, so both directions find the same range.
fn samples(bytes: &[u8]) -> Option<(Range<usize>, usize)> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut at = 12usize;
    let mut channels = None;
    loop {
        let size = u32::from_le_bytes(bytes.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        let body = at + 8;
        match bytes.get(at..at + 4)? {
            b"fmt " => {
                let format = bytes.get(body..body + 16)?;
                let count = u16::from_le_bytes([format[2], format[3]]);
                let bits = u16::from_le_bytes([format[14], format[15]]);
                channels = (matches!(count, 1 | 2) && bits == 16).then_some(usize::from(count));
            }
            b"data" => {
                let channels = channels?;
                let frame = channels * 2;
                let length = size.min(bytes.len() - body) / frame * frame;
                return Some((body..body + length, channels));
            }
            _ => {}
        }
        at = body.checked_add(size)?.checked_add(size % 2)?;
    }
}

/// Replace each sample with its distance from the line through the two before
/// it, and keep the low bytes apart from the mostly empty high bytes.
pub fn split_samples(bytes: &[u8]) -> Option<Vec<u8>> {
    let (range, channels) = samples(bytes)?;
    let source = &bytes[range.clone()];
    let mut split = bytes.to_vec();
    let count = source.len() / 2 / channels;
    let planes = &mut split[range];
    for channel in 0..channels {
        let (low, high) = planes[channel * count * 2..][..count * 2].split_at_mut(count);
        let (mut last, mut before) = (0i16, 0i16);
        for (index, frame) in source.chunks_exact(channels * 2).enumerate() {
            let sample = i16::from_le_bytes([frame[channel * 2], frame[channel * 2 + 1]]);
            let line = last.wrapping_mul(2).wrapping_sub(before);
            let residual = sample.wrapping_sub(line);
            let folded = ((residual << 1) ^ (residual >> 15)) as u16;
            [low[index], high[index]] = folded.to_le_bytes();
            (before, last) = (last, sample);
        }
    }
    Some(split)
}

/// Undo [`split_samples`].
pub fn join_samples(split: &[u8]) -> Result<Vec<u8>> {
    let (range, channels) = samples(split).context("expected 16-bit WAV samples")?;
    let planes = &split[range.clone()];
    let mut bytes = split.to_vec();
    let count = planes.len() / 2 / channels;
    let target = &mut bytes[range];
    for channel in 0..channels {
        let (low, high) = planes[channel * count * 2..][..count * 2].split_at(count);
        let (mut last, mut before) = (0i16, 0i16);
        let frames = target.chunks_exact_mut(channels * 2);
        for ((frame, low), high) in frames.zip(low).zip(high) {
            let folded = u16::from_le_bytes([*low, *high]);
            let residual = ((folded >> 1) as i16) ^ -((folded & 1) as i16);
            let line = last.wrapping_mul(2).wrapping_sub(before);
            let sample = residual.wrapping_add(line);
            frame[channel * 2..channel * 2 + 2].copy_from_slice(&sample.to_le_bytes());
            (before, last) = (last, sample);
        }
    }
    Ok(bytes)
}

/// Whether [`split_samples`] helps this payload. Repeated generated sounds can
/// be smaller without it. A quick pass is enough to tell.
pub fn choose_split(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    let Some(split) = split_samples(bytes) else {
        return Ok(None);
    };
    let plain = zstd::bulk::compress(bytes, 1)?.len();
    Ok((zstd::bulk::compress(&split, 1)?.len() < plain).then_some(split))
}

impl PackCompression {
    /// The compressed payload, or `None` to store it as it is.
    pub fn encode(self, bytes: &[u8]) -> Result<Option<(PackEncoding, Vec<u8>)>> {
        if bytes.len() > MAX_COMPRESSED_PACK_PAYLOAD_BYTES {
            return Ok(None);
        }
        let split = choose_split(bytes)?;
        let source = split.as_deref().unwrap_or(bytes);
        let body = match self {
            Self::Web => {
                use std::io::Write;
                let mut stream =
                    flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
                stream.write_all(source)?;
                stream.finish()?
            }
            Self::Quick => zstd::bulk::compress(source, 3)?,
            Self::Small => zstd::bulk::compress(source, 19)?,
        };
        let encoding = match (self, split.is_some()) {
            (Self::Web, false) => PackEncoding::Zlib,
            (Self::Web, true) => PackEncoding::ZlibPcm16,
            (_, false) => PackEncoding::Zstd,
            (_, true) => PackEncoding::ZstdPcm16,
        };
        // PNG files are compressed already and save almost nothing.
        Ok((body.len() + bytes.len() / 16 < bytes.len()).then_some((encoding, body)))
    }
}

impl PackEncoding {
    pub fn decode(self, bytes: &[u8], length: usize) -> Result<Vec<u8>> {
        ensure!(
            length > bytes.len() && length <= MAX_COMPRESSED_PACK_PAYLOAD_BYTES,
            "invalid decoded asset pack length"
        );
        let decoded = match self {
            Self::Zlib | Self::ZlibPcm16 => {
                use std::io::Read;
                let mut decoded = Vec::new();
                flate2::read::ZlibDecoder::new(bytes)
                    .take(length as u64 + 1)
                    .read_to_end(&mut decoded)
                    .context("invalid compressed pack payload")?;
                decoded
            }
            Self::Zstd | Self::ZstdPcm16 => {
                zstd::bulk::decompress(bytes, length).context("invalid compressed pack payload")?
            }
        };
        ensure!(decoded.len() == length, "wrong decoded asset pack length");
        if matches!(self, Self::ZlibPcm16 | Self::ZstdPcm16) {
            return join_samples(&decoded);
        }
        Ok(decoded)
    }
}

#[cfg(test)]
pub(crate) fn wav(channels: u16, bits: u16, data: &[u8]) -> Vec<u8> {
    let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0".to_vec();
    wav.extend(channels.to_le_bytes());
    wav.extend([0; 10]);
    wav.extend(bits.to_le_bytes());
    // An odd chunk before the samples has a padding byte.
    wav.extend(b"note\x03\0\0\0abc\0data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frames: usize) -> Vec<u8> {
        (0..frames)
            .flat_map(|i| {
                let left = ((i as f32 * 0.03).sin() * 30000.) as i16 + (i * 7919 % 61) as i16;
                let right = if i % 97 == 0 { i16::MIN } else { i16::MAX };
                [left.to_le_bytes(), right.to_le_bytes()].concat()
            })
            .collect()
    }

    #[test]
    fn samples_survive_the_split() -> Result<()> {
        for channels in [1, 2] {
            for extra in 0..5 {
                let mut file = wav(channels, 16, &tone(500));
                // A tail chunk, and lengths that do not fill a frame.
                file.extend(vec![9; extra]);
                let split = split_samples(&file).unwrap();
                assert_ne!(split, file);
                assert_eq!(join_samples(&split)?, file);
            }
            // The header promises more samples than the file has.
            let mut file = wav(channels, 16, &tone(50));
            file.pop();
            assert_eq!(join_samples(&split_samples(&file).unwrap())?, file);
        }
        for other in [
            wav(2, 8, &tone(9)),
            wav(3, 16, &tone(9)),
            b"RIFF".to_vec(),
            Vec::new(),
        ] {
            assert!(split_samples(&other).is_none());
        }
        Ok(())
    }

    #[test]
    fn every_encoding_restores_its_payload() -> Result<()> {
        let sound = wav(2, 16, &tone(20_000));
        let text = b"position normal tangent ".repeat(500);
        for (compression, sound_encoding, text_encoding) in [
            (
                PackCompression::Web,
                PackEncoding::ZlibPcm16,
                PackEncoding::Zlib,
            ),
            (
                PackCompression::Quick,
                PackEncoding::ZstdPcm16,
                PackEncoding::Zstd,
            ),
            (
                PackCompression::Small,
                PackEncoding::ZstdPcm16,
                PackEncoding::Zstd,
            ),
        ] {
            for (bytes, expected) in [(&sound, sound_encoding), (&text, text_encoding)] {
                let (encoding, body) = compression.encode(bytes)?.unwrap();
                assert_eq!(encoding, expected);
                assert_eq!(&encoding.decode(&body, bytes.len())?, bytes);
                for length in [bytes.len() - 1, bytes.len() + 1, usize::MAX] {
                    assert!(encoding.decode(&body, length).is_err());
                }
                assert!(
                    encoding
                        .decode(&body[..body.len() / 2], bytes.len())
                        .is_err()
                );
            }
            // Saving a few bytes is not worth a decode.
            let digests: Vec<u8> = (0..64u8)
                .flat_map(|i| *blake3::hash(&[i]).as_bytes())
                .collect();
            assert!(compression.encode(&digests)?.is_none());
        }
        Ok(())
    }
}
