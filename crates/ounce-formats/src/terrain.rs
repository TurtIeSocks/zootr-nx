//! A terrain's height files. A terrain is a square of ground whose heights
//! come as a quadtree of tiles, `NAME/LLIIIIIIII.hght`: `10` is the root
//! over the whole of it, `0N` a tile of level N, its square `size / 2^N`
//! wide and placed by its Morton index `I`. A finer tile replaces the
//! coarser ones under it. `NAME.tscb` gives the terrain's size and its top.
//!
//! A `.mate` beside each, named alike, says what each point's ground looks
//! like, which layers of the game's ground texture lie there, and where
//! there's none: Link falls through a hole, at whatever height it's written.

use std::ops::Range;

use anyhow::{Context, Result, bail, ensure};

use crate::reader::Reader;
use crate::zs::compress;

/// Samples along a tile's side: 256 cells, the last sample its far edge.
pub const SAMPLES: usize = 257;
/// The heights' block-linear layout: 64-byte GOBs 8 rows tall, 16 GOBs to
/// a block.
const GOB_ROWS: usize = 8;
const BLOCK_GOBS: usize = 16;

/// One tile's heights, row by row along +z, each along +x, as fractions of
/// the terrain's top. 0.0 is a hole. A `.mate` marks more ([`holes`]).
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
/// terrain spans its header's size times 2^scale, `0` to `3`) and the
/// second the level. The scale is a fitted reading: it's the one that lays
/// the ground on the maps' navmeshes.
pub fn tile_key(file: &str) -> Option<(u32, u32, u32)> {
    key(file.strip_suffix(".hght")?)
}

/// [`tile_key`] of a tile's `.mate`.
pub fn mate_key(file: &str) -> Option<(u32, u32, u32)> {
    key(file.strip_suffix(".mate")?)
}

fn key(stem: &str) -> Option<(u32, u32, u32)> {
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
    let compact = |v: u32| (0..16).fold(0, |acc, b| acc | (((v >> (2 * b)) & 1) << b));
    (compact(i), compact(i >> 1))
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

/// A tile file's header: `TARB`, then the size of the zstd frame after it.
const HEADER: usize = 20;
const FRAME_SIZE: Range<usize> = 16..HEADER;

/// A `TARB` file's data, and where its samples are: two blobs in one
/// range, named by a self-relative offset and a size.
fn unpacked(file: &[u8]) -> Result<(Vec<u8>, Range<usize>)> {
    ensure!(file.starts_with(b"TARB"), "not a TARB file");
    let data = zstd::decode_all(file.get(HEADER..).context("a short TARB file")?)?;
    let r = Reader(&data);
    let start = 0x2c + r.offset(0x2c)?;
    let samples = start..start + r.offset(0x30)?;
    ensure!(samples.end <= data.len(), "samples past the tile");
    Ok((data, samples))
}

/// `data` as a `TARB` file with `like`'s header.
fn packed(like: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    let frame = compress(data)?;
    let mut file = like[..HEADER].to_vec();
    file[FRAME_SIZE].copy_from_slice(&u32::try_from(frame.len())?.to_le_bytes());
    file.extend(frame);
    Ok(file)
}

/// The bit over a point's first layer, set where there's no ground.
const HOLE: u8 = 128;
/// No layer: the second and third of a point that has fewer.
const NO_LAYER: u8 = 127;
/// Where a point's 4 bytes name a layer. Its third is how the first two
/// blend.
const LAYERS: [usize; 3] = [0, 1, 3];

/// A `.mate` file with each layer its ground names as `to` gives it, or
/// None when that changes nothing. A point's first byte has a bit over its
/// layer, set for a hole, which stays.
pub fn relayer(file: &[u8], to: impl Fn(u8) -> u8) -> Result<Option<Vec<u8>>> {
    // Asked once a byte, since a tile names layers 200,000 times.
    let to: [u8; 256] = std::array::from_fn(|byte| {
        let (hole, layer) = (byte as u8 & HOLE, byte as u8 & !HOLE);
        if layer == NO_LAYER {
            byte as u8
        } else {
            hole | to(layer)
        }
    });
    relaid(file, &to)
}

/// [`relayer`], with what each byte that names a layer turns into.
fn relaid(file: &[u8], to: &[u8; 256]) -> Result<Option<Vec<u8>>> {
    let (mut data, samples) = unpacked(file)?;
    // The first of the two blobs, each half the samples, is the layers.
    let layers = samples.start..samples.start + samples.len() / 2;
    let mut moved = false;
    for point in data[layers].as_chunks_mut::<4>().0 {
        for at in LAYERS {
            let new = to[usize::from(point[at])];
            moved |= new != point[at];
            point[at] = new;
        }
    }
    moved.then(|| packed(file, &data)).transpose()
}

/// A `.hght` file's heights, block-linear in its samples.
pub fn heights(file: &[u8]) -> Result<Vec<f32>> {
    points(file, f32::from_le_bytes)
}

/// Which points of a `.mate` file are holes, as [`heights`] orders them.
pub fn holes(file: &[u8]) -> Result<Vec<bool>> {
    points(file, |point| point[0] & HOLE != 0)
}

/// What `read` makes of each point of a tile file's first blob, row by row.
fn points<T>(file: &[u8], read: impl Fn([u8; 4]) -> T) -> Result<Vec<T>> {
    let (data, samples) = unpacked(file)?;
    let blob = data[samples].as_chunks::<4>().0;
    let gobs_x = (SAMPLES * 4).div_ceil(64);
    let at = |i: usize| swizzled(i % SAMPLES * 4, i / SAMPLES, gobs_x) / 4;
    (0..SAMPLES * SAMPLES)
        .map(|i| {
            let point = blob.get(at(i)).context("a point past the tile")?;
            Ok(read(*point))
        })
        .collect()
}

/// A terrain's size and top height, from its `.tscb` header.
pub fn header(tscb: &[u8]) -> Result<(f32, f32)> {
    if !tscb.starts_with(b"TSCB") {
        bail!("not a TSCB file");
    }
    let r = Reader(tscb);
    Ok((r.f32(0x10)?, r.f32(0x14)?))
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
        assert_eq!(mate_key("0100000001.mate"), Some((0, 1, 1)));
        assert_eq!(mate_key("0100000001.hght"), None);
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

    /// A tile's ground, and past it a blob no layer is in: its points as
    /// `points`, then `rest`.
    fn ground(points: &[[u8; 4]], rest: &[u8]) -> Vec<u8> {
        let mut data = vec![0; 0x34];
        data[0x2c..0x30].copy_from_slice(&8u32.to_le_bytes());
        data[0x30..0x34].copy_from_slice(&(8 * points.len() as u32).to_le_bytes());
        data.extend(points.as_flattened());
        data.extend(rest);
        let mut file = b"TARB".to_vec();
        file.extend([7; 12]);
        file.extend([0; 4]);
        packed(&file, &data).unwrap()
    }

    #[test]
    fn a_points_layers_move_and_its_blend_hole_and_empty_layers_stay() {
        let file = ground(
            &[[3, 127, 3, 127], [3 | 128, 5, 9, 3], [3, 255, 0, 255]],
            &[3; 12],
        );
        let moved = relayer(&file, |layer| match layer {
            127 => panic!("an empty layer was asked for"),
            3 => 73,
            other => other,
        });
        let moved = moved.unwrap().expect("a layer moved");
        let (data, _) = unpacked(&moved).unwrap();
        let want = [[73, 127, 3, 127], [73 | 128, 5, 9, 73], [73, 255, 0, 255]];
        assert_eq!(data[0x34..][..12], *want.as_flattened());
        assert_eq!(data[0x40..], [3; 12], "the second blob");
        assert_eq!(moved[..16], file[..16], "the header");
        let size = u32::from_le_bytes(moved[16..20].try_into().unwrap());
        assert_eq!(size as usize, moved.len() - 20);
    }

    #[test]
    fn a_hole_is_where_its_point_is() {
        let across = (SAMPLES * 4).div_ceil(64);
        let mut points = vec![[3, 127, 0, 127]; 0x66000 / 4];
        points[swizzled(3 * 4, 5, across) / 4][0] |= HOLE;
        let holes = holes(&ground(&points, &vec![HOLE; 0x66000])).unwrap();
        assert_eq!(holes.len(), SAMPLES * SAMPLES);
        let found: Vec<_> = (0..holes.len()).filter(|i| holes[*i]).collect();
        assert_eq!(found, [5 * SAMPLES + 3]);
    }

    #[test]
    fn a_tile_with_nothing_to_move_isnt_written() {
        let file = ground(&[[3, 127, 0, 127]], &[3; 4]);
        assert_eq!(relayer(&file, |layer| layer).unwrap(), None);
        assert_eq!(relayer(&file, |_| 3).unwrap(), None);
    }

    #[test]
    fn another_kind_of_file_is_refused() {
        assert!(relayer(b"TSCB", |l| l).is_err());
        assert!(heights(b"TSCB").is_err());
        assert!(header(b"TARB").is_err());
    }
}
