//! A terrain's height files. A terrain is a square of ground whose heights
//! come as a quadtree of tiles, `NAME/LLIIIIIIII.hght`: `10` is the root
//! over the whole of it, `0N` a tile of level N, its square `size / 2^N`
//! wide and placed by its Morton index `I`. A finer tile replaces the
//! coarser ones under it. `NAME.tscb` gives the terrain's size and its top.

use anyhow::{Context, Result, bail, ensure};

/// Samples along a tile's side: 256 cells, the last sample its far edge.
pub const SAMPLES: usize = 257;
/// The heights' block-linear layout: 64-byte GOBs 8 rows tall, 16 GOBs to
/// a block.
const GOB_ROWS: usize = 8;
const BLOCK_GOBS: usize = 16;

/// One tile's heights, row by row along +z, each along +x, as fractions of
/// the terrain's top. 0.0 is a hole.
#[derive(Clone, Debug)]
pub struct Tile {
    pub level: u32,
    pub x: u32,
    pub z: u32,
    pub heights: Vec<f32>,
}

impl Tile {
    /// The height at `col` and `row`.
    pub fn at(&self, col: usize, row: usize) -> f32 {
        self.heights[row * SAMPLES + col]
    }
}

/// The scale, level and Morton index a height file's name gives. `10` is
/// every terrain's root; otherwise the first digit is the scale (the
/// terrain spans its header's size times 2^scale: `0` the dungeons, `1`
/// Kokiri Forest, `2` the valley and its neighbours, `3` Hyrule Field)
/// and the second the level. The scale is a fitted reading: it's the one
/// that lays the ground on those maps' navmeshes.
pub fn tile_key(file: &str) -> Option<(u32, u32, u32)> {
    let stem = file.strip_suffix(".hght")?;
    let (head, index) = (
        stem.get(..2)?,
        u32::from_str_radix(stem.get(2..)?, 16).ok()?,
    );
    match head.as_bytes() {
        b"10" => Some((0, 0, index)),
        [s @ b'0'..=b'3', n @ b'1'..=b'9'] => {
            Some((u32::from(s - b'0'), u32::from(n - b'0'), index))
        }
        _ => None,
    }
}

/// The column and row of Morton index `i`, x on the low bit.
pub fn morton(i: u32) -> (u32, u32) {
    let spread = |v: u32| (0..16).fold(0, |acc, b| acc | (((v >> (2 * b)) & 1) << b));
    (spread(i), spread(i >> 1))
}

/// The byte offset of `(x_bytes, row)` in a block-linear surface whose rows
/// are `gobs_x` GOBs wide.
fn swizzled(x_bytes: usize, row: usize, gobs_x: usize) -> usize {
    let rows_per_block = GOB_ROWS * BLOCK_GOBS;
    let block = row / rows_per_block;
    let gob_in_block = (row % rows_per_block) / GOB_ROWS;
    let (xi, yi) = (x_bytes % 64, row % GOB_ROWS);
    let gob = (block * gobs_x + x_bytes / 64) * BLOCK_GOBS + gob_in_block;
    // Inside a GOB, 16-byte runs two rows tall, their bits interleaved
    // from y up: found by matching neighbours, not the textbook GOB.
    let unit = ((yi / 2) % 2) | (((xi / 16) % 2) << 1) | ((yi / 4) << 2) | ((xi / 32) << 3);
    gob * 512 + unit * 32 + (yi % 2) * 16 + xi % 16
}

/// A `.hght` file's heights: a `TARB` header, then a zstd frame holding
/// two blobs, each named by a self-relative offset and a size. The second
/// is the heights, block-linear.
pub fn heights(file: &[u8]) -> Result<Vec<f32>> {
    ensure!(file.starts_with(b"TARB"), "not a TARB file");
    let data = zstd::decode_all(file.get(20..).context("a short TARB file")?)?;
    let word = |at: usize| -> Result<usize> {
        let b = data.get(at..at + 4).context("a short height file")?;
        Ok(u32::from_le_bytes(b.try_into()?) as usize)
    };
    let (start, len) = (0x2c + word(0x2c)?, word(0x30)?);
    let blob = data
        .get(start..start + len)
        .context("heights past the file")?;
    let gobs_x = (SAMPLES * 4).div_ceil(64);
    let mut out = Vec::with_capacity(SAMPLES * SAMPLES);
    for row in 0..SAMPLES {
        for col in 0..SAMPLES {
            let at = swizzled(col * 4, row, gobs_x);
            let b = blob.get(at..at + 4).context("a sample past the heights")?;
            out.push(f32::from_le_bytes(b.try_into()?));
        }
    }
    Ok(out)
}

/// A terrain's size and top height, from its `.tscb` header.
pub fn header(tscb: &[u8]) -> Result<(f32, f32)> {
    if !tscb.starts_with(b"TSCB") {
        bail!("not a TSCB file");
    }
    let f = |at: usize| -> Result<f32> {
        let b = tscb.get(at..at + 4).context("a short TSCB file")?;
        Ok(f32::from_le_bytes(b.try_into()?))
    };
    Ok((f(0x10)?, f(0x14)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_height_file_name_gives_its_level_and_place() {
        assert_eq!(tile_key("1000000000.hght"), Some((0, 0, 0)));
        assert_eq!(tile_key("020000000C.hght"), Some((0, 2, 12)));
        assert_eq!(tile_key("2100000003.hght"), Some((2, 1, 3)));
        assert_eq!(tile_key("3700003093.hght"), Some((3, 7, 0x3093)));
        assert_eq!(tile_key("4100000003.hght"), None);
        assert_eq!(tile_key("0100000001.mate"), None);
        // Index 12 at level 2 is x 2, z 2: x takes the low bit.
        assert_eq!(morton(12), (2, 2));
        assert_eq!(morton(1), (1, 0));
        assert_eq!(morton(2), (0, 1));
    }

    #[test]
    fn every_sample_has_its_own_place_in_the_file() {
        let across = (SAMPLES * 4).div_ceil(64);
        let mut at: Vec<_> = (0..SAMPLES * SAMPLES)
            .map(|i| swizzled(i % SAMPLES * 4, i / SAMPLES, across))
            .collect();
        at.sort_unstable();
        at.dedup();
        assert_eq!(at.len(), SAMPLES * SAMPLES);
        assert!(at.iter().all(|at| at % 4 == 0));
    }

    #[test]
    fn another_kind_of_file_is_refused() {
        assert!(heights(b"TSCB").is_err());
        assert!(header(b"TARB").is_err());
    }
}
