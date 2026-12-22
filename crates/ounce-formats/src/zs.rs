//! zstd with the game's dictionaries.
//!
//! `Pack/ZsDic.pack.zs` is a plain zstd frame holding a SARC of four
//! dictionaries. Which one a file uses follows from its name.

use std::io::Read;
use std::path::Path;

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
const HEADER_MAX: u64 = 18;

impl Dicts {
    pub fn load(romfs_root: &Path) -> Result<Self> {
        let path = romfs_root.join(PACK);
        let raw = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        Self::parse(&raw)
    }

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
        d.decompress(data, size)
            .with_context(|| format!("decompressing {name}"))
    }

    /// How many bytes the file at `path`, stored as `name` says, would
    /// [`Self::decompress`] to, read from its first bytes alone.
    pub fn size_at(&self, name: &str, path: &Path) -> Result<usize> {
        let reading = || format!("reading {}", path.display());
        let file = std::fs::File::open(path).with_context(reading)?;
        if let Codec::Plain = self.for_name(name) {
            return Ok(file.metadata().with_context(reading)?.len() as usize);
        }
        let mut head = Vec::new();
        (file.take(HEADER_MAX).read_to_end(&mut head)).with_context(reading)?;
        content_size(name, &head)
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
