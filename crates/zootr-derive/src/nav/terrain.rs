//! Terrain: the heightfield ground a level places as a terrain actor
//! (the Deku Tree's `InsideTheDekuTree_01` to `_05`), read into walls like
//! a piece's mesh. Its collision isn't shipped: the game builds it from
//! the heights, so derive does too.
//!
//! The actor's pack holds `TerrainArc/NAME.tscb`, whose header gives the
//! terrain's size and its top height. The heights live beside it in the
//! dump as a quadtree of tiles (`ounce_formats::terrain`).

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_romfs::{ActorPack, Romfs};

use ounce_formats::BymlDoc;
use ounce_formats::terrain::{SAMPLES, Tile, header, heights, holes, mate_key, morton, tile_key};

use super::mesh::Wall;
use super::shape::place;
use zootr_game::actors::PARENT;
use zootr_game::checks::str_field;
use zootr_game::known::{MapName, field};
use zootr_game::placed::{Placement, Pose};

const DIR: &str = "TerrainArc/";
/// The spacing derive samples terrain at, in m: finer tiles are read every
/// few samples so a level's triangle count stays near its root tile's.
const SPACING: f32 = 0.5;
/// Cells along a wall's side: terrain goes in square walls this size, so
/// their bounds keep a test to the few near it.
const CHUNK: usize = 16;
/// What a terrain wall's name ends with, after its actor's.
pub const SUFFIX: &str = "__Terrain";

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
pub fn scene_of(romfs: &Romfs, map: &MapName) -> Result<Option<String>> {
    if zootr_ids::dungeon::Dungeon::from_name(map).is_some() {
        return Ok(None);
    }
    let param = field::GAME_BANC_PARAM.get();
    let mut rel = Some(format!("Banc/{param}/{map}.game__banc__{param}.bgyml"));
    while let Some(at) = rel {
        if !romfs.has(&at) {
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

/// Makes a hole of each point of `tile` that `holes` marks, those of the
/// tile `up` levels over it.
fn pierce(tile: &mut Tile, up: u32, holes: &[bool]) {
    let cells = SAMPLES - 1;
    let over = |t: u32, i: usize| {
        let from = (t as usize % (1 << up)) * cells;
        (from + i + (1 << up) / 2) >> up
    };
    for (i, height) in tile.heights.iter_mut().enumerate() {
        let (col, row) = (over(tile.x, i % SAMPLES), over(tile.z, i / SAMPLES));
        if holes[row * SAMPLES + col] {
            *height = 0.0;
        }
    }
}

/// The terrain in `map`, as walls, from one walk of the dump: its placed
/// terrain actors, posed by their placements, and the scene its
/// GameBancParam names, where the scene's own coordinates are the map's.
/// `cut` leaves out what the game marks a hole: derive reads the ground
/// with them filled.
pub fn walls(romfs: &Romfs, map: &MapName, placed: &[Placement], cut: bool) -> Result<Vec<Wall>> {
    let scene = scene_of(romfs, map)?;
    let mut names: HashSet<&str> = placed.iter().map(|p| p.name.as_str()).collect();
    names.extend(scene.as_deref());
    let owner = |path: &str| {
        let (name, file) = path.strip_prefix(DIR)?.split_once('/')?;
        let read = tile_key(file).or(mate_key(file).filter(|_| cut)).is_some();
        (names.contains(name) && read).then(|| (name.to_owned(), file.to_owned()))
    };
    let bare_tscb = scene.as_ref().map(|s| format!("{DIR}{s}.tscb"));
    let mut scene_tscb = None;
    let mut tiles: BTreeMap<String, Vec<Tile>> = BTreeMap::new();
    let mut gone: HashMap<(String, u32, u32, u32), Vec<bool>> = HashMap::new();
    let mut scales: HashMap<String, u32> = HashMap::new();
    romfs.each_where(
        |p| owner(p).is_some() || bare_tscb.as_deref() == Some(p),
        |path, data| {
            if bare_tscb.as_deref() == Some(path.as_str()) {
                scene_tscb = Some(data);
                return Ok(());
            }
            let (name, file) = owner(&path).context("a kept path has an owner")?;
            if let Some((_, level, index)) = mate_key(&file) {
                let (x, z) = morton(index);
                let holes = holes(&data).with_context(|| path.clone())?;
                gone.insert((name, level, x, z), holes);
                return Ok(());
            }
            let (scale, level, index) = tile_key(&file).context("a kept path is a tile")?;
            let wide = scales.entry(name.clone()).or_insert(scale);
            *wide = (*wide).max(scale);
            let (x, z) = morton(index);
            let heights = heights(&data).with_context(|| path.clone())?;
            tiles.entry(name).or_default().push(Tile {
                level,
                x,
                z,
                heights,
            });
            Ok(())
        },
    )?;
    for (name, tiles) in &mut tiles {
        for tile in tiles {
            // The finest tiles have no `.mate`: the one over them says.
            let over = (0..=tile.level).find_map(|up| {
                let at = (tile.level - up, tile.x >> up, tile.z >> up);
                Some((up, gone.get(&(name.clone(), at.0, at.1, at.2))?))
            });
            if let Some((up, holes)) = over {
                pierce(tile, up, holes);
            }
        }
    }
    let mut shapes: HashMap<&str, Vec<Vec<[[f32; 3]; 3]>>> = HashMap::new();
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
            walls.push(Wall {
                presence: p.presence.clone(),
                placed: p.hash,
                ..wall(&p.name, chunk, Some(&p.pose))
            });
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
    use zootr_game::placed::Map;

    /// The lower right quarter of the tile over it, whose hole is at its own
    /// column 10 and row 3 from there.
    #[test]
    fn a_tile_with_no_holes_of_its_own_takes_those_over_it() {
        let mut holes = vec![false; SAMPLES * SAMPLES];
        holes[(128 + 3) * SAMPLES + 128 + 10] = true;
        let mut tile = Tile {
            level: 1,
            x: 1,
            z: 1,
            heights: vec![0.5; SAMPLES * SAMPLES],
        };
        pierce(&mut tile, 1, &holes);
        let gone: Vec<_> = (0..tile.heights.len())
            .filter(|i| tile.heights[*i] == 0.0)
            .map(|i| (i % SAMPLES, i / SAMPLES))
            .collect();
        assert_eq!(gone, [(19, 5), (20, 5), (19, 6), (20, 6)]);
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

    /// The game's own spot for [`SUNK`] is under the ground. A dealt one
    /// stands on it, with the two it shares the spot with.
    #[test]
    fn the_sunk_sign_stands_on_the_ground_once_dealt() {
        use zootr_edits::signs::{self, SUNK};
        use zootr_game::checks::{TRANSLATE, actors, load_banc, vec3};
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let found = signs::find(&romfs).unwrap();
        let sign = found.iter().find(|s| SUNK == s.hash).unwrap();
        let mut doc = load_banc(&romfs, &sign.file).unwrap();
        let spots = |doc: &ounce_formats::BymlDoc| -> Vec<_> {
            let actors = actors(&doc.root).unwrap().iter();
            actors.filter_map(|a| vec3(a, TRANSLATE)).collect()
        };
        let before = spots(&doc);
        signs::place(&mut doc.root, &HashMap::from([(sign.hash, sign)])).unwrap();
        let after = spots(&doc);
        let moved: Vec<_> = (before.iter().zip(&after))
            .filter(|(a, b)| a != b)
            .collect();
        assert_eq!(moved.len(), 3);
        let map = zootr_game::known::map::HYRULE_FIELD_ADULT;
        let walls = walls(&romfs, map, &[], false).unwrap();
        for ([x, sunk, z], [_, y, _]) in moved {
            let floors = walls.iter().flat_map(|w| w.floors_at(*x, *z));
            let ground = floors.fold(f32::MIN, f32::max);
            assert!(ground - sunk > 2.0, "{ground} over {sunk}");
            assert!((ground - y).abs() < 0.1, "{ground} against {y}");
        }
    }

    /// How many of `map`'s navmesh corners stand over its terrain, and
    /// how many of those stand on it (within 0.3 m), with the terrain's
    /// wall names. `None` without the dev dump.
    fn on_terrain(map: &MapName) -> Option<(usize, usize, HashSet<String>)> {
        let romfs = zootr_game::game::dev_dump()?;
        let placed = Map::open(&romfs, map).unwrap().placements();
        let walls = walls(&romfs, map, &placed, false).unwrap();
        let names = walls.iter().map(|w| w.name.clone()).collect();
        let mesh = super::super::load(&romfs, map).unwrap();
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

    /// The Deku Tree's terrain lies under its navmesh: most of the mesh's
    /// corners over the root tile stand on it.
    #[test]
    fn deku_terrain_lies_under_its_navmesh() {
        let Some((over, on, names)) = on_terrain(zootr_game::known::map::INSIDE_THE_DEKU_TREE)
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
        use zootr_game::known::map::{
            GERUDO_VALLEY_ADULT, GERUDO_VALLEY_CHILD, HYRULE_FIELD_ADULT, HYRULE_FIELD_CHILD,
            KOKIRI_FOREST_ADULT, KOKIRI_FOREST_CHILD,
        };
        for (map, share) in [
            (KOKIRI_FOREST_CHILD, 3),
            (KOKIRI_FOREST_ADULT, 3),
            (GERUDO_VALLEY_CHILD, 10),
            (GERUDO_VALLEY_ADULT, 10),
            (HYRULE_FIELD_CHILD, 4),
            (HYRULE_FIELD_ADULT, 4),
        ] {
            let Some((over, on, names)) = on_terrain(map) else {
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
