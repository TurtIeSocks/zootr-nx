//! Terrain: the heightfield ground a level places as a terrain actor
//! (the Deku Tree's `InsideTheDekuTree_01` to `_05`), read into walls like
//! a piece's mesh. Its collision isn't shipped: the game builds it from
//! the heights, so derive does too.
//!
//! The actor's pack holds `TerrainArc/NAME.tscb`, whose header gives the
//! terrain's size and its top height. The heights live beside it in the
//! dump as a quadtree of tiles, `TerrainArc/NAME/LLIIIIIIII.hght`: `10` is
//! the root over the whole terrain, `0N` a tile of level N, its square
//! `size / 2^N` wide and placed by its Morton index `I`. A finer tile
//! replaces the coarser ones under it (`docs/research/room-science.md`,
//! "Terrain height format"). Each tile's `.mate` beside it marks its
//! holes: a placed terrain over the scene's is mostly hole, at a height
//! that would read as a floor.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{ActorPack, Romfs};

use ounce_formats::BymlDoc;

use super::mesh::Wall;
use super::shape::place;
use crate::checks::str_field;
use crate::known::field;
use crate::standins::PARENT;
use crate::warp::{Placement, Pose};

const DIR: &str = "TerrainArc/";
/// Samples along a tile's side: 256 cells, the last sample its far edge.
const SAMPLES: usize = 257;
/// The heights' block-linear layout: 64-byte GOBs 8 rows tall, 16 GOBs to
/// a block.
const GOB_ROWS: usize = 8;
const BLOCK_GOBS: usize = 16;
/// The spacing derive samples terrain at, in m: finer tiles are read every
/// few samples so a level's triangle count stays near its root tile's.
const SPACING: f32 = 0.5;
/// Cells along a wall's side: terrain goes in square walls this size, so
/// their bounds keep a test to the few near it.
const CHUNK: usize = 16;
/// What a terrain wall's name ends with, after its actor's.
pub const SUFFIX: &str = "__Terrain";

/// One tile's heights, row by row along +z, each along +x, as fractions of
/// the terrain's top. 0.0 is a hole, and so is a sample its `.mate` marks.
#[derive(Clone, Debug)]
struct Tile {
    level: u32,
    x: u32,
    z: u32,
    heights: Vec<f32>,
}

impl Tile {
    fn at(&self, col: usize, row: usize) -> f32 {
        self.heights[row * SAMPLES + col]
    }
}

/// The scale, level and Morton index a height file's name gives. `10` is
/// every terrain's root; otherwise the first digit is the scale (the
/// terrain spans its header's size times 2^scale: `0` the dungeons, `1`
/// Kokiri Forest, `2` the valley and its neighbours, `3` Hyrule Field,
/// measured against their navmeshes) and the second the level.
fn tile_key(file: &str) -> Option<(u32, u32, u32)> {
    key_of(file.strip_suffix(".hght")?)
}

/// [`tile_key`] for the tile's `.mate`, its holes.
fn mate_key(file: &str) -> Option<(u32, u32, u32)> {
    key_of(file.strip_suffix(".mate")?)
}

fn key_of(stem: &str) -> Option<(u32, u32, u32)> {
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
fn morton(i: u32) -> (u32, u32) {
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
fn heights(file: &[u8]) -> Result<Vec<f32>> {
    samples(file, |b| Ok(f32::from_le_bytes(b.try_into()?)))
}

/// A `.mate` file's holes, laid out as [`heights`] reads its heights:
/// its second blob opens with 4 bytes a sample, the first one's top bit
/// set over a hole. Checked against the navmesh, not decoded further: on
/// the trail's placed terrain, 475 of the 500 corners it alone carries
/// lie where the bit is clear, and Link falls through where it's set.
fn holes(file: &[u8]) -> Result<Vec<bool>> {
    samples(file, |b| Ok(b[0] & 0x80 != 0))
}

/// Each sample of a `TARB` file's second blob, 4 bytes block-linear, read
/// by `read`, row by row.
fn samples<T>(file: &[u8], read: impl Fn(&[u8]) -> Result<T>) -> Result<Vec<T>> {
    ensure!(file.starts_with(b"TARB"), "not a TARB file");
    let data = zstd::decode_all(file.get(20..).context("a short TARB file")?)?;
    let word = |at: usize| -> Result<usize> {
        let b = data.get(at..at + 4).context("a short terrain file")?;
        Ok(u32::from_le_bytes(b.try_into()?) as usize)
    };
    let (start, len) = (0x2c + word(0x2c)?, word(0x30)?);
    let blob = data
        .get(start..start + len)
        .context("samples past the file")?;
    let gobs_x = (SAMPLES * 4).div_ceil(64);
    let mut out = Vec::with_capacity(SAMPLES * SAMPLES);
    for row in 0..SAMPLES {
        for col in 0..SAMPLES {
            let at = swizzled(col * 4, row, gobs_x);
            out.push(read(
                blob.get(at..at + 4).context("a sample past the blob")?,
            )?);
        }
    }
    Ok(out)
}

/// A terrain's size and top height, from its `.tscb` header.
fn header(tscb: &[u8]) -> Result<(f32, f32)> {
    if !tscb.starts_with(b"TSCB") {
        bail!("not a TSCB file");
    }
    let f = |at: usize| -> Result<f32> {
        let b = tscb.get(at..at + 4).context("a short TSCB file")?;
        Ok(f32::from_le_bytes(b.try_into()?))
    };
    Ok((f(0x10)?, f(0x14)?))
}

/// The triangles of `tiles`, in the terrain's own space (centered on its
/// actor, y up from it), where no finer tile covers them.
fn triangles(tiles: &[Tile], size: f32, top: f32) -> Vec<Vec<[[f32; 3]; 3]>> {
    let have: HashSet<(u32, u32, u32)> = tiles.iter().map(|t| (t.level, t.x, t.z)).collect();
    let deepest = tiles.iter().map(|t| t.level).max().unwrap_or(0);
    let mut chunks = Vec::new();
    for tile in tiles {
        let across = (1u32 << tile.level) as f32;
        let cell = size / across / (SAMPLES - 1) as f32;
        let mut step = 1;
        while (step * 2) as f32 * cell <= SPACING * 1.01 {
            step *= 2;
        }
        // A cell is covered when a finer tile holds its middle.
        let covered = |col: usize, row: usize| {
            let mid =
                |i: usize, t: u32| (t as f32 + (i as f32 + step as f32 / 2.0) / 256.0) / across;
            let (u, w) = (mid(col, tile.x), mid(row, tile.z));
            (tile.level + 1..=deepest).any(|l| {
                let n = (1u32 << l) as f32;
                have.contains(&(l, (u * n) as u32, (w * n) as u32))
            })
        };
        let corner = |col: usize, row: usize| {
            let h = tile.at(col, row);
            let u = (tile.x as f32 + col as f32 / 256.0) / across;
            let w = (tile.z as f32 + row as f32 / 256.0) / across;
            (h != 0.0).then_some([(u - 0.5) * size, h * top, (w - 0.5) * size])
        };
        let side = CHUNK * step;
        for row0 in (0..SAMPLES - 1).step_by(side) {
            for col0 in (0..SAMPLES - 1).step_by(side) {
                let mut chunk = Vec::new();
                for row in (row0..(row0 + side).min(SAMPLES - 1)).step_by(step) {
                    for col in (col0..(col0 + side).min(SAMPLES - 1)).step_by(step) {
                        if covered(col, row) {
                            continue;
                        }
                        let (c1, r1) = ((col + step).min(256), (row + step).min(256));
                        let corners = [corner(col, row), corner(col, r1), corner(c1, row)];
                        let far = corner(c1, r1);
                        // Wound so the up side is the one Link stands on.
                        if let ([Some(p), Some(q), Some(r)], Some(s)) = (corners, far) {
                            chunk.push([p, q, r]);
                            chunk.push([r, q, s]);
                        }
                    }
                }
                if !chunk.is_empty() {
                    chunks.push(chunk);
                }
            }
        }
    }
    chunks
}

/// The terrain scene `map`'s GameBancParam names, through its `$parent`s
/// (an adult map inherits its child map's). The overworld lays its ground
/// this way. A dungeon's floor is its placed terrain actors: the scene
/// Dodongo's Cavern, the Fire and the Spirit Temple name lies on 4 to 17%
/// of their navmesh corners where their placed terrain lies on 18 to 32%,
/// so a dungeon's scene is left out.
pub fn scene_of(romfs: &Romfs, map: &str) -> Result<Option<String>> {
    if crate::entrances::DUNGEONS
        .iter()
        .any(|d| d.node.get() == map)
    {
        return Ok(None);
    }
    let param = field::GAME_BANC_PARAM.get();
    let mut rel = Some(format!("Banc/{param}/{map}.game__banc__{param}.bgyml"));
    while let Some(at) = rel {
        if !romfs.root().join(romfs.resolve(&at).as_ref()).exists() {
            return Ok(None);
        }
        let doc = BymlDoc::parse(&romfs.read(&at)?)?;
        if let Some(scene) = str_field(&doc.root, field::TERRAIN_SCENE_NAME) {
            return Ok(Some(scene.to_owned()));
        }
        rel = str_field(&doc.root, PARENT).map(|p| {
            let p = p.strip_prefix("Work/").unwrap_or(p);
            format!("{}.bgyml", p.strip_suffix(".gyml").unwrap_or(p))
        });
    }
    Ok(None)
}

/// The terrain in `map`, as walls, from one walk of the dump: its placed
/// terrain actors, posed by their placements, and the scene its
/// GameBancParam names, where the scene's own coordinates are the map's.
pub fn walls(romfs: &Romfs, game: &Path, map: &str, placed: &[Placement]) -> Result<Vec<Wall>> {
    let scene = scene_of(romfs, map)?;
    let mut names: HashSet<&str> = placed.iter().map(|p| p.name.as_str()).collect();
    names.extend(scene.as_deref());
    fn owner<'a>(names: &HashSet<&str>, path: &'a str) -> Option<(&'a str, &'a str)> {
        let (name, file) = path.strip_prefix(DIR)?.split_once('/')?;
        let tile = tile_key(file).or(mate_key(file));
        (names.contains(name) && tile.is_some()).then_some((name, file))
    }
    let bare_tscb = scene.as_ref().map(|s| format!("{DIR}{s}.tscb"));
    let mut scene_tscb = None;
    let mut tiles: BTreeMap<String, Vec<Tile>> = BTreeMap::new();
    let mut masks: HashMap<(String, u32, u32, u32), Vec<bool>> = HashMap::new();
    let mut scales: HashMap<String, u32> = HashMap::new();
    crate::game::each_where(
        game,
        |p| owner(&names, p).is_some() || bare_tscb.as_deref() == Some(p),
        |path, data| {
            if bare_tscb.as_deref() == Some(path.as_str()) {
                scene_tscb = Some(data);
                return Ok(());
            }
            let (name, file) = owner(&names, &path).context("a kept path has an owner")?;
            if let Some((_, level, index)) = mate_key(file) {
                let (x, z) = morton(index);
                let holes = holes(&data).with_context(|| path.clone())?;
                masks.insert((name.to_owned(), level, x, z), holes);
                return Ok(());
            }
            let (scale, level, index) = tile_key(file).context("a kept path is a tile")?;
            let wide = scales.entry(name.to_owned()).or_insert(scale);
            *wide = (*wide).max(scale);
            let (x, z) = morton(index);
            let heights = heights(&data).with_context(|| path.clone())?;
            tiles.entry(name.to_owned()).or_default().push(Tile {
                level,
                x,
                z,
                heights,
            });
            Ok(())
        },
    )?;
    let mut shapes: HashMap<&str, Vec<Vec<[[f32; 3]; 3]>>> = HashMap::new();
    for (name, tiles) in &mut tiles {
        for t in tiles.iter_mut() {
            let Some(mask) = masks.get(&(name.clone(), t.level, t.x, t.z)) else {
                continue;
            };
            for (h, hole) in t.heights.iter_mut().zip(mask) {
                if *hole {
                    *h = 0.0;
                }
            }
        }
    }
    for (name, tiles) in &tiles {
        let (size, top) = if scene.as_deref() == Some(name.as_str()) {
            let tscb = scene_tscb.as_deref();
            header(tscb.with_context(|| format!("{name} has heights but no .tscb"))?)
        } else {
            let pack = ActorPack::load(romfs, name)?;
            let tscb = (pack.raw(&format!("{DIR}{name}.tscb")))
                .with_context(|| format!("{name} has heights but no .tscb"))?;
            header(tscb)
        }
        .with_context(|| name.clone())?;
        let size = size * (1u32 << scales.get(name).copied().unwrap_or(0)) as f32;
        shapes.insert(name, triangles(tiles, size, top));
    }
    let wall = |name: &str, chunk: &Vec<[[f32; 3]; 3]>, pose: Option<&Pose>| {
        let posed = chunk
            .iter()
            .map(|t| t.map(|v| pose.map_or(v, |p| place(v, p))))
            .collect();
        Wall::new(&format!("{name}{SUFFIX}"), posed)
    };
    let mut walls = Vec::new();
    for p in placed {
        for chunk in shapes.get(p.name.as_str()).into_iter().flatten() {
            walls.push(wall(&p.name, chunk, Some(&p.pose)));
        }
    }
    for scene in scene.iter() {
        for chunk in shapes.get(scene.as_str()).into_iter().flatten() {
            walls.push(wall(scene, chunk, None));
        }
    }
    Ok(walls)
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
    fn a_finer_tile_replaces_the_coarse_one_under_it() {
        let flat = |level, x, z, h| Tile {
            level,
            x,
            z,
            heights: vec![h; SAMPLES * SAMPLES],
        };
        let size = (SAMPLES - 1) as f32 * SPACING;
        let root = triangles(&[flat(0, 0, 0, 0.5)], size, 10.0);
        let both = triangles(&[flat(0, 0, 0, 0.5), flat(1, 1, 0, 0.25)], size, 10.0);
        let count = |c: &Vec<Vec<[[f32; 3]; 3]>>| c.iter().map(Vec::len).sum::<usize>();
        assert_eq!(count(&root), 256 * 256 * 2);
        // The finer tile's quarter is read every other sample: as many
        // triangles, at its own height.
        assert_eq!(count(&both), count(&root));
        let at = |y: f32| both.iter().flatten().filter(|t| t[0][1] == y).count();
        assert_eq!(at(2.5), 128 * 128 * 2);
        assert!(both.iter().flatten().all(super::super::mesh::facing_up));
    }

    /// How many of `map`'s navmesh corners stand over its terrain, and
    /// how many of those stand on it (within 0.3 m), with the terrain's
    /// wall names. `None` without the dev dump.
    fn on_terrain(map: &str) -> Option<(usize, usize, HashSet<String>)> {
        let romfs = crate::game::dev_dump()?;
        let game = Path::new(crate::game::DEV_DUMP);
        let placed = crate::warp::placements_in(&romfs, map).unwrap();
        let walls = walls(&romfs, game, map, &placed).unwrap();
        let names = walls.iter().map(|w| w.name.clone()).collect();
        let mesh = super::super::load(&romfs, game, map).unwrap();
        let (mut over, mut on) = (0, 0);
        for v in &mesh.vertices {
            let floors: Vec<f32> = walls.iter().flat_map(|w| w.floors_at(v[0], v[2])).collect();
            if !floors.is_empty() {
                over += 1;
                on += usize::from(floors.iter().any(|h| (h - v[1]).abs() < 0.3));
            }
        }
        Some((over, on, names))
    }

    /// A `.mate`'s hole bit is read from the sample's first byte, at the
    /// sample's place in the block-linear blob the heights use.
    #[test]
    fn a_mate_marks_a_hole_by_its_top_bit() {
        let gobs_x = (SAMPLES * 4).div_ceil(64);
        let mut blob = vec![0x23u8; 0x66000];
        blob[swizzled(3 * 4, 5, gobs_x)] = 0xa3;
        // The header's two blobs: none, then this one, 0x34 on.
        let mut data = vec![0u8; 0x34];
        data[0x2c..0x30].copy_from_slice(&8u32.to_le_bytes());
        data[0x30..0x34].copy_from_slice(&(blob.len() as u32).to_le_bytes());
        data.extend(blob);
        let mut file = b"TARB".to_vec();
        file.resize(20, 0);
        file.extend(zstd::encode_all(&data[..], 1).unwrap());
        let holes = holes(&file).unwrap();
        assert_eq!(holes.len(), SAMPLES * SAMPLES);
        assert!(holes[5 * SAMPLES + 3]);
        assert_eq!(holes.iter().filter(|h| **h).count(), 1);
    }

    /// The trail's placed terrain lies at y 120 over the ground before
    /// Dodongo's Cavern, 10 m lower, and is a hole there: Link stepping
    /// off the trail at that spot fell to y 111 (playtest 2026-12-18).
    #[test]
    fn a_placed_terrain_is_a_hole_where_link_falls_through() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let map = crate::known::map::DEATH_MOUNTAIN_TRAIL_ADULT.get();
        let placed = crate::warp::placements_in(&romfs, map).unwrap();
        let walls = walls(&romfs, game, map, &placed).unwrap();
        let floors: Vec<f32> = walls
            .iter()
            .flat_map(|w| w.floors_at(-40.5, -2.1))
            .collect();
        assert!(floors.iter().any(|h| (h - 111.0).abs() < 0.5), "{floors:?}");
        assert!(floors.iter().all(|h| (h - 120.1).abs() > 1.0), "{floors:?}");
    }

    /// The Deku Tree's terrain lies under its navmesh: most of the mesh's
    /// corners over the root tile stand on it.
    #[test]
    fn deku_terrain_lies_under_its_navmesh() {
        let Some((over, on, names)) = on_terrain(crate::known::map::INSIDE_THE_DEKU_TREE.get())
        else {
            return;
        };
        assert!(names.len() >= 5, "terrain of {names:?}");
        assert!(
            over > 1000 && on * 3 > over,
            "{on} of {over} corners on terrain"
        );
    }

    /// An overworld map's terrain, named by its GameBancParam rather than
    /// placed, lies under its navmesh in both ages (the adult map takes its
    /// child map's scene through `$parent`), at its scale: Kokiri Forest's
    /// at 2, the valley's at 4, Hyrule Field's at 3, under its stitched
    /// tiles. The valley's floor is mostly placed pieces, so fewer of its
    /// corners stand on terrain; at any other scale under 2% do.
    #[test]
    fn overworld_terrain_lies_under_its_navmesh() {
        use crate::known::map::*;
        for (map, share) in [
            (KOKIRI_FOREST_CHILD, 3),
            (KOKIRI_FOREST_ADULT, 3),
            (GERUDO_VALLEY_CHILD, 10),
            (GERUDO_VALLEY_ADULT, 10),
            (HYRULE_FIELD_CHILD, 4),
            (HYRULE_FIELD_ADULT, 4),
        ] {
            let Some((over, on, names)) = on_terrain(map.get()) else {
                return;
            };
            assert!(!names.is_empty(), "{map}: no terrain");
            assert!(
                over > 1000 && on * share > over,
                "{map}: {on} of {over} corners on terrain"
            );
        }
    }
}
