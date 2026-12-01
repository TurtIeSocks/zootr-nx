//! Hyrule Field's navmesh, which ships as a grid of tiles instead of one
//! file: `Phive/StitchedNavMesh/<map>/X<i>_Z<j>`, 16 by 16 of them for
//! each of the field's maps (Lake Hylia and Lon Lon Ranch among them).
//! Each tile's corners are in its own frame across x and z, round the
//! tile's middle, and in the map's for height. Tiles are meshed apart, so
//! their faces seldom share corners at a seam: each tile names the faces
//! it meets in its neighbours instead.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::{Connection, Face, NavMesh, Romfs};

const DIR: &str = "Phive/StitchedNavMesh/";
/// A tile's side, in m.
const SIDE: f32 = 250.0;
/// Tiles along each side of the grid, whose middle is the map's origin.
const GRID: u32 = 16;

/// One tile of a stitched navmesh.
pub struct Tile {
    /// Its column along x and row along z.
    pub at: [u32; 2],
    pub mesh: NavMesh,
    pub links: Vec<Connection>,
}

impl Tile {
    /// The id its neighbours' connections name it by.
    fn section(&self) -> u32 {
        self.at[0] * GRID + self.at[1]
    }

    /// Where its frame's origin lies in the map, in x and z.
    fn origin(&self) -> [f32; 2] {
        self.at.map(|i| (i as f32 + 0.5 - GRID as f32 / 2.0) * SIDE)
    }

    /// Whether it holds no floor: a tile off the field is one flat square
    /// at height 0, its corners the tile's.
    fn bare(&self) -> bool {
        let corner = |c: f32| c.abs() > SIDE / 2.0 - 1.0;
        (self.mesh.vertices.iter()).all(|v| corner(v[0]) && corner(v[2]))
    }
}

/// `map`'s tiles, none for a map with a navmesh of its own.
pub fn tiles(romfs: &Romfs, game: &Path, map: &str) -> Result<Vec<Tile>> {
    let mut out = vec![];
    crate::game::each(game, &format!("{DIR}{map}/"), |path, data| {
        let at = place(&path).with_context(|| format!("no tile in {path}"))?;
        let bytes = romfs.dicts().decompress(&path, &data)?;
        let (mesh, links) = NavMesh::parse_tile(&bytes).with_context(|| path.clone())?;
        out.push(Tile { at, mesh, links });
        Ok(())
    })?;
    Ok(out)
}

/// The column and row a tile's file name gives: `X7_Z8.` is 7, 8.
fn place(path: &str) -> Option<[u32; 2]> {
    let name = path.rsplit('/').next()?;
    let (x, rest) = name.strip_prefix('X')?.split_once("_Z")?;
    let z = rest.split('.').next()?;
    Some([x.parse().ok()?, z.parse().ok()?])
}

/// `tiles` as one mesh in the map's frame, bare tiles left out, each face
/// at a seam facing the face its tile's connections name across it. An
/// edge meeting several faces faces the one it shares the most of.
pub fn stitched(tiles: &[Tile]) -> NavMesh {
    let mut out = NavMesh::default();
    // Each kept tile's first face and first edge in `out`, by section.
    let mut first: HashMap<u32, [usize; 2]> = HashMap::new();
    for tile in tiles.iter().filter(|t| !t.bare()) {
        let [dx, dz] = tile.origin();
        let (v0, f0, e0) = (out.vertices.len(), out.faces.len(), out.edges.len());
        first.insert(tile.section(), [f0, e0]);
        let m = &tile.mesh;
        out.vertices
            .extend((m.vertices.iter()).map(|&[x, y, z]| [x + dx, y, z + dz]));
        out.faces.extend(m.faces.iter().map(|f| Face {
            start_edge: f.start_edge + e0,
            edges: f.edges,
        }));
        out.edges
            .extend(m.edges.iter().map(|e| ounce_formats::Edge {
                a: e.a + v0,
                b: e.b + v0,
                across: e.across.map(|f| f + f0),
            }));
        out.erosion = m.erosion;
    }
    let mut best: HashMap<usize, (f32, usize)> = HashMap::new();
    for c in tiles.iter().flat_map(|t| &t.links) {
        let (Some(a), Some(b)) = (first.get(&c.sections[0]), first.get(&c.sections[1])) else {
            continue;
        };
        let [fa, fb] = [a[0] + c.faces[0], b[0] + c.faces[1]];
        let [ea, eb] = [a[1] + c.edges[0], b[1] + c.edges[1]];
        let shared = overlap(&out, ea, eb);
        for (edge, face) in [(ea, fb), (eb, fa)] {
            let slot = best.entry(edge).or_insert((shared, face));
            if shared > slot.0 {
                *slot = (shared, face);
            }
        }
    }
    for (edge, (_, face)) in best {
        out.edges[edge].across = Some(face);
    }
    if let Some(&v) = out.vertices.first() {
        let (lo, hi) = (out.vertices.iter()).fold((v, v), |(lo, hi), v| {
            (
                std::array::from_fn(|i| lo[i].min(v[i])),
                std::array::from_fn(|i| hi[i].max(v[i])),
            )
        });
        (out.min, out.max) = (lo, hi);
    }
    out
}

/// How long a stretch, measured flat along edge `a`, edge `b` shares
/// with it.
fn overlap(mesh: &NavMesh, a: usize, b: usize) -> f32 {
    let v = |i: usize| mesh.vertices[i];
    let (p, q) = (v(mesh.edges[a].a), v(mesh.edges[a].b));
    let len = (q[0] - p[0]).hypot(q[2] - p[2]);
    let [ux, uz] = super::flat_unit([q[0] - p[0], q[2] - p[2]]);
    let t = |r: [f32; 3]| (r[0] - p[0]) * ux + (r[2] - p[2]) * uz;
    let (s, e) = (t(v(mesh.edges[b].a)), t(v(mesh.edges[b].b)));
    (len.min(s.max(e)) - s.min(e).max(0.0)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture;

    #[test]
    fn a_tile_is_placed_by_its_file_name() {
        assert_eq!(place("Dir/X7_Z12.bphnm.zs"), Some([7, 12]));
        assert_eq!(place("Dir/X7.bphnm.zs"), None);
    }

    /// A tile at `at` whose mesh is `rings`, each ring in the tile's frame.
    fn tile(at: [u32; 2], rings: &[Vec<[f32; 3]>], links: Vec<Connection>) -> Tile {
        Tile {
            at,
            mesh: fixture::mesh(rings),
            links,
        }
    }

    #[test]
    fn tiles_meet_across_the_seam_their_connections_name() {
        // Two tiles side by side along x, a strip of floor each at the seam
        // (x 125 in the first, -125 in the second), meshed apart: the
        // second's seam edge is split in two.
        let left = tile(
            [7, 8],
            &[fixture::quad(115.0, 0.0, 125.0, 10.0, 1.0)],
            vec![
                Connection {
                    sections: [7 * GRID + 8, 8 * GRID + 8],
                    faces: [0, 0],
                    edges: [1, 3],
                },
                Connection {
                    sections: [7 * GRID + 8, 8 * GRID + 8],
                    faces: [0, 1],
                    edges: [1, 7],
                },
            ],
        );
        let right = tile(
            [8, 8],
            &[
                fixture::quad(-125.0, 0.0, -115.0, 3.0, 1.1),
                fixture::quad(-125.0, 3.0, -115.0, 10.0, 1.1),
            ],
            vec![],
        );
        let bare = tile(
            [9, 8],
            &[fixture::quad(-125.0, -125.0, 125.0, 125.0, 0.0)],
            vec![],
        );
        let mesh = stitched(&[left, right, bare]);
        assert_eq!(mesh.faces.len(), 3, "the bare tile is left out");
        // The tiles' frames sit 250 m apart, the grid's middle at 0.
        assert_eq!(mesh.vertices[1], [0.0, 1.0, 125.0]);
        assert_eq!(mesh.vertices[4], [0.0, 1.1, 125.0]);
        let bounds = ([-10.0, 1.0, 125.0], [10.0, 1.1, 135.0]);
        assert_eq!((mesh.min, mesh.max), bounds);
        // The left face meets both right faces and faces the one it
        // shares more of; each right face faces it.
        let across = |e: usize| mesh.edges[e].across;
        assert_eq!(across(1), Some(2));
        assert_eq!((across(7), across(11)), (Some(0), Some(0)));
    }

    /// The child's Hyrule Field, stitched: Link walks most of it as one
    /// piece, and the arrival points its exits land on stand on it. Two
    /// stand within 3 m but not 1 m: the one in the river, a metre over
    /// its bed, and the market's, on the drawbridge the mesh leaves out.
    #[test]
    fn the_child_field_is_one_walk_its_arrivals_stand_on() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let map = crate::known::map::HYRULE_FIELD_CHILD.get();
        let level = crate::nav::Level::of(&romfs, game, map).unwrap();
        let faces = level.mesh.faces.len();
        assert!(faces > 50_000, "{faces} faces");
        let graph = level.graph();
        let mut sets = crate::nav::disjoint::DisjointSet::new(graph.arcs.len());
        for (f, arcs) in graph.arcs.iter().enumerate() {
            for a in arcs {
                sets.union(f, a.to);
            }
        }
        let mut sizes: HashMap<usize, usize> = HashMap::new();
        for root in sets.roots() {
            *sizes.entry(root).or_default() += 1;
        }
        let biggest = sizes.values().max().copied().unwrap_or(0);
        assert!(biggest * 10 > faces * 7, "{biggest} of {faces} faces");
        let spots = crate::dev::spots(&romfs, map).unwrap();
        let places = crate::dev::places(&romfs).unwrap();
        let arrivals: Vec<&String> = (places.iter())
            .filter(|p| p.map == map)
            .map(|p| &p.spot)
            .collect();
        let off: Vec<&&String> = (arrivals.iter())
            .filter(|s| level.mesh.footing(spots[s.as_str()], 1.0).is_none())
            .collect();
        let near = |a: &&String| graph.nearest_floor(spots[a.as_str()], 3.0, |_| true);
        let far: Vec<&&String> = arrivals.iter().filter(|a| near(a).is_none()).collect();
        assert!(arrivals.len() >= 9, "{arrivals:?}");
        assert!(far.is_empty(), "over 3 m from the mesh: {far:?}");
        assert!(off.len() <= 2, "over 1 m from a face: {off:?}");
    }
}
