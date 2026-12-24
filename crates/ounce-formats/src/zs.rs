//! zstd with the game's dictionaries.
//!
//! `Pack/ZsDic.pack.zs` is a plain zstd frame holding a SARC of four
//! dictionaries. Which one a file uses follows from its name.

use anyhow::{Context, Result, anyhow};
use roead::sarc::Sarc;
use zstd::dict::DecoderDictionary;

/// zstd level for files we write. The game only needs a valid frame with
/// the right dictionary, so the level trades generation time for mod size.
/// Level 10 spent about 1 s of a 5 s seed for 2 MB less mod.
const LEVEL: i32 = 3;

/// RSDB tables and the table of heap sizes ship as plain frames too.
const NO_DICT: &[&str] = &[
    "ZsDic.pack.zs",
    ".rsizetable.zs",
    ".rstbl.byml.zs",
    ".HeapDef.byml.zs",
];

/// The dictionary ID a zstd frame was written with, 0 for none.
pub fn frame_dict_id(frame: &[u8]) -> u32 {
    zstd::zstd_safe::get_dict_id_from_frame(frame).map_or(0, |id| id.get())
}

/// The romfs file the dictionaries are in.
pub const PACK: &str = "Pack/ZsDic.pack.zs";

pub struct Dicts {
    zs: Dict,
    bcett: Dict,
    pack: Dict,
    bkprb: Dict,
}

/// One dictionary: its bytes, which each compression loads, and the same
/// made ready once for every decompression, which then skips copying it
/// and building its tables for each file.
struct Dict {
    bytes: Vec<u8>,
    decoder: DecoderDictionary<'static>,
}

/// The most bytes a zstd frame's header takes: enough of a file to learn
/// its decompressed size.
pub const FRAME_START: u64 = 18;

impl Dicts {
    /// The dictionaries in `raw`, the file at [`PACK`].
    pub fn parse(raw: &[u8]) -> Result<Self> {
        let sarc = Sarc::new(zstd::decode_all(raw)?)?;
        let get = |name: &str| {
            let bytes = (sarc.get_data(name))
                .ok_or_else(|| anyhow!("{name} missing from ZsDic.pack.zs"))?;
            Ok::<_, anyhow::Error>(Dict {
                bytes: bytes.to_vec(),
                decoder: DecoderDictionary::copy(bytes),
            })
        };
        Ok(Self {
            zs: get("zs.zsdic")?,
            bcett: get("bcett.byml.zsdic")?,
            pack: get("pack.zsdic")?,
            bkprb: get("bkprb.zsdic")?,
        })
    }

    /// How a romfs file name is stored.
    fn for_name(&self, name: &str) -> Codec<'_> {
        if !name.ends_with(".zs") {
            return Codec::Plain;
        }
        // Read before the dictionaries are loaded, so shipped without one.
        // A dictionary frame here hangs the game on boot.
        if NO_DICT.iter().any(|s| name.ends_with(s)) {
            return Codec::Zstd(None);
        }
        let dict = if name.ends_with(".bcett.byml.zs") {
            &self.bcett
        } else if name.ends_with(".pack.zs") {
            &self.pack
        } else if name.ends_with(".bkprb.zs") {
            &self.bkprb
        } else {
            &self.zs
        };
        Codec::Zstd(Some(dict))
    }

    /// Decompress `data` if `name` says it is zstd; otherwise return it as is.
    pub fn decompress(&self, name: &str, data: &[u8]) -> Result<Vec<u8>> {
        let Codec::Zstd(dict) = self.for_name(name) else {
            return Ok(data.to_vec());
        };
        let size = content_size(name, data)?;
        let mut d = match dict {
            Some(dict) => zstd::bulk::Decompressor::with_prepared_dictionary(&dict.decoder)?,
            None => zstd::bulk::Decompressor::new()?,
        };
        // The size is the file's own word: one past memory is an error.
        let mut out = Vec::new();
        out.try_reserve_exact(size)
            .with_context(|| format!("{name} says it holds {size} bytes"))?;
        d.decompress_to_buffer(data, &mut out)
            .with_context(|| format!("decompressing {name}"))?;
        Ok(out)
    }

    /// How many bytes a file of `len`, stored as `name` says, would
    /// [`Self::decompress`] to, from its first [`FRAME_START`] bytes alone.
    pub fn size(&self, name: &str, len: usize, start: &[u8]) -> Result<usize> {
        match self.for_name(name) {
            Codec::Plain => Ok(len),
            Codec::Zstd(_) => content_size(name, start),
        }
    }

    /// Compress `data` the way the game expects for `name`. Bulk compression
    /// records the content size in the frame header, as the originals do.
    pub fn compress(&self, name: &str, data: &[u8]) -> Result<Vec<u8>> {
        let Codec::Zstd(dict) = self.for_name(name) else {
            return Ok(data.to_vec());
        };
        compress_with(dict.map_or(&[], |d| &d.bytes), data)
    }
}

/// How a romfs file is stored: as is, or zstd, with a dictionary or none.
enum Codec<'a> {
    Plain,
    Zstd(Option<&'a Dict>),
}

/// `data` in a zstd frame with no dictionary.
pub(crate) fn compress(data: &[u8]) -> Result<Vec<u8>> {
    compress_with(&[], data)
}

/// The decompressed size the zstd frame starting `data` gives for `name`.
fn content_size(name: &str, data: &[u8]) -> Result<usize> {
    let size = zstd::zstd_safe::get_frame_content_size(data)
        .map_err(|e| anyhow!("{name}: bad zstd frame header: {e:?}"))?
        .ok_or_else(|| anyhow!("{name}: zstd frame has no content size"))?;
    Ok(size as usize)
}

/// zstd treats a source that starts exactly where its dictionary's copy ends
/// as a continuation of it, which codes it slightly differently. That's down
/// to where the allocator put the two, so the same file came out as different
/// bytes from one run to the next. Compressing from inside a larger buffer
/// puts the source's start inside an allocation that isn't the dictionary's.
fn compress_with(dict: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    const GUARD: usize = 64;
    let mut padded = vec![0; GUARD];
    padded.extend_from_slice(data);
    let mut c = zstd::bulk::Compressor::with_dictionary(LEVEL, dict)?;
    Ok(c.compress(&padded[GUARD..])?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use roead::{Endian, sarc::SarcWriter};

    /// A frame that says it holds more than memory does is an error.
    #[test]
    fn a_size_past_all_memory_is_refused() {
        let mut pack = SarcWriter::new(Endian::Little);
        for name in ["zs", "bcett.byml", "pack", "bkprb"] {
            pack.add_file(format!("{name}.zsdic"), vec![1u8; 64]);
        }
        let dicts = Dicts::parse(&compress(&pack.to_binary()).unwrap()).unwrap();
        // A single-segment frame of one empty block, its size in 8 bytes.
        let mut frame = vec![0x28, 0xb5, 0x2f, 0xfd, 0xe0];
        frame.extend((1u64 << 62).to_le_bytes());
        frame.extend([1, 0, 0]);
        assert!(dicts.decompress("Fake.rstbl.byml.zs", &frame).is_err());
    }

    /// The same bytes compress to the same frame wherever they and the
    /// dictionary land in memory.
    #[test]
    fn compress_ignores_memory_layout() {
        let word = |i: usize| format!("Event{}_{:x}", i % 97, i * 2654435761 % 4099);
        let dict: Vec<u8> = (0..16384)
            .flat_map(|i| word(i).into_bytes())
            .take(131072)
            .collect();
        let data: Vec<u8> = (0..60000)
            .flat_map(|i| word(i * 3 + 1).into_bytes())
            .take(198536)
            .collect();
        let mut keep: Vec<Vec<u8>> = Vec::new();
        let sizes: std::collections::BTreeSet<usize> = (0..600)
            .map(|i| {
                if i % 2 == 0 {
                    keep.push(vec![1; 131072]);
                }
                if i % 5 == 0 && !keep.is_empty() {
                    keep.remove(0);
                }
                if i % 7 == 0 {
                    keep.push(vec![2; 131072 + 16384 * (i % 3)]);
                }
                let copy = data.clone();
                let out = compress_with(&dict, &copy).unwrap();
                if i % 3 == 0 {
                    keep.pop();
                }
                out.len()
            })
            .collect();
        assert_eq!(sizes.len(), 1, "{sizes:?}");
    }
}
