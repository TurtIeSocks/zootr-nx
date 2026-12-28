//! A ground's triangles, each point held once: small enough to keep a whole
//! area's, to draw it and to look a spot up in it.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::ops::Range;
use std::sync::OnceLock;

use ounce_formats::par_map;
use ounce_formats::vec3::bounds;
use zootr_game::world::Presence;

use crate::nav::floors::Tri;
use crate::nav::mesh::{Wall, height_in};
use crate::nav::terrain;

/// How wide a cell of the look-up is, in m.
const CELL: f32 = 0.5;

/// What a piece of ground is.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Kind {
    Terrain,
    /// A placed piece Link sees.
    Placed,
    /// He bumps into it and doesn't see it.
    Unseen,
}

/// One collision mesh, placed, of one kind of floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// The mesh's name, like `<piece>__Physical`.
    pub name: String,
    pub kind: Kind,
    /// Link stands on it where it faces up.
    pub ridable: bool,
    /// `None` when it's always there.
    pub presence: Option<Presence>,
    /// The placement it's of, by its hash.
    pub placed: Option<u64>,
    /// Its triangles, in the mesh's.
    pub triangles: Range<usize>,
}

impl Piece {
    /// Whether it's a standing tree, whose top hides the ground from above.
    /// A fallen one or a stump is ground, and so is the Deku Tree.
    pub fn is_tree(&self) -> bool {
        (self.name.split('_')).any(|part| matches!(part, "Tree" | "OuterTree"))
    }
}

/// Pieces of ground and their triangles, piece after piece.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub points: Vec<[f32; 3]>,
    /// Each triangle's corners, in `points`.
    pub corners: Vec<[u32; 3]>,
    pub pieces: Vec<Piece>,
    cells: OnceLock<Cells>,
}

impl Mesh {
    /// The mesh of `walls`, the triangles `keeps` says stay: the seen ones,
    /// then those `unseen`. Pieces of one kind and one flag come together.
    pub fn of(seen: &[&Wall], unseen: &[&Wall], keeps: impl Fn(&Tri) -> bool + Sync) -> Self {
        let kind = |w: &Wall| match w.name.ends_with(terrain::SUFFIX) {
            true => Kind::Terrain,
            false => Kind::Placed,
        };
        let mut walls: Vec<(Kind, &Wall)> = (seen.iter().map(|w| (kind(w), *w)))
            .chain(unseen.iter().map(|w| (Kind::Unseen, *w)))
            .collect();
        walls.sort_by(|(a, v), (b, w)| (a, &v.presence).cmp(&(b, &w.presence)));
        let shared = par_map(&walls, |(_, w)| share(&w.triangles, &keeps));
        let mut out = Self::default();
        for ((kind, w), (points, corners)) in walls.into_iter().zip(shared) {
            if corners.is_empty() {
                continue;
            }
            let (base, from) = (out.points.len() as u32, out.corners.len());
            out.points.extend(points);
            out.corners
                .extend(corners.iter().map(|t| t.map(|i| base + i)));
            out.pieces.push(Piece {
                name: w.name.clone(),
                kind,
                ridable: w.ridable,
                presence: w.presence.clone(),
                placed: w.placed,
                triangles: from..out.corners.len(),
            });
        }
        out
    }

    pub fn from_parts(points: Vec<[f32; 3]>, corners: Vec<[u32; 3]>, pieces: Vec<Piece>) -> Self {
        Self {
            points,
            corners,
            pieces,
            cells: OnceLock::new(),
        }
    }

    pub fn triangle(&self, i: usize) -> Tri {
        self.corners[i].map(|p| self.points[p as usize])
    }

    /// Every triangle over or under (x, z), whichever way it faces, with its
    /// height there and its piece.
    pub fn column(&self, x: f32, z: f32) -> Vec<(f32, usize, &Piece)> {
        (self.cells().at(x, z).iter())
            .filter_map(|&i| {
                let i = i as usize;
                let y = height_in(&self.triangle(i), x, z)?;
                Some((y, i, self.piece(i)))
            })
            .collect()
    }

    /// The triangles that may lie over the ground from `lo` to `hi` (x, z),
    /// each once.
    pub fn around(&self, lo: [f32; 2], hi: [f32; 2]) -> Vec<usize> {
        let cells = self.cells();
        let ([ax, az], [bx, bz]) = (cells.cell(lo[0], lo[1]), cells.cell(hi[0], hi[1]));
        let mut found: Vec<usize> = (az..=bz)
            .flat_map(|z| (ax..=bx).flat_map(move |x| cells.of_cell([x, z])))
            .map(|&i| i as usize)
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The piece triangle `i` is of.
    pub fn piece(&self, i: usize) -> &Piece {
        &self.pieces[self.pieces.partition_point(|p| p.triangles.end <= i)]
    }

    fn cells(&self) -> &Cells {
        self.cells.get_or_init(|| Cells::of(self))
    }
}

/// Those of `triangles` that `keeps` says stay, by their points, each once.
fn share(triangles: &[Tri], keeps: impl Fn(&Tri) -> bool) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut points = vec![];
    let mut found: HashMap<[u32; 3], u32, BuildHasherDefault<Quick>> = HashMap::default();
    let kept = triangles.iter().filter(|t| keeps(t));
    let corners = kept
        .map(|t| {
            t.map(|p| {
                *found.entry(p.map(f32::to_bits)).or_insert_with(|| {
                    points.push(p);
                    points.len() as u32 - 1
                })
            })
        })
        .collect();
    (points, corners)
}

/// A quick hash of a point: millions are looked up, and nobody picks them
/// to collide.
#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes.chunks(4) {
            let n = b.iter().fold(0, |n, &b| n << 8 | u64::from(b));
            self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
}

/// Which triangles lie over each cell of a grid.
#[derive(Clone, Debug)]
struct Cells {
    lo: [f32; 2],
    /// Cells across and down.
    size: [usize; 2],
    /// Where each cell's triangles start in `ids`, and where the last ends.
    starts: Vec<u32>,
    ids: Vec<u32>,
}

impl Cells {
    fn of(mesh: &Mesh) -> Self {
        let (lo, hi) = match mesh.points.is_empty() {
            true => ([0.0; 3], [0.0; 3]),
            false => bounds(mesh.points.iter().copied()),
        };
        let size = [0, 2].map(|k| ((hi[k] - lo[k]) / CELL) as usize + 1);
        let lo = [lo[0], lo[2]];
        let mut cells = Self {
            lo,
            size,
            starts: vec![0; size[0] * size[1] + 1],
            ids: vec![],
        };
        let over = |cells: &Self, i: usize| {
            let (a, b) = bounds(mesh.triangle(i));
            let ([ax, az], [bx, bz]) = (cells.cell(a[0], a[2]), cells.cell(b[0], b[2]));
            (az..=bz).flat_map(move |z| (ax..=bx).map(move |x| z * size[0] + x))
        };
        // Counted, then laid out, so each cell's are in one run.
        for i in 0..mesh.corners.len() {
            for at in over(&cells, i) {
                cells.starts[at + 1] += 1;
            }
        }
        for at in 1..cells.starts.len() {
            cells.starts[at] += cells.starts[at - 1];
        }
        let mut next = cells.starts.clone();
        cells.ids = vec![0; next[next.len() - 1] as usize];
        for i in 0..mesh.corners.len() {
            for at in over(&cells, i) {
                cells.ids[next[at] as usize] = i as u32;
                next[at] += 1;
            }
        }
        cells
    }

    /// The cell (x, z) falls in, the nearest where it's past the edge.
    fn cell(&self, x: f32, z: f32) -> [usize; 2] {
        let on = |v: f32, k: usize| (((v - self.lo[k]) / CELL) as usize).min(self.size[k] - 1);
        [on(x, 0), on(z, 1)]
    }

    fn at(&self, x: f32, z: f32) -> &[u32] {
        self.of_cell(self.cell(x, z))
    }

    fn of_cell(&self, [x, z]: [usize; 2]) -> &[u32] {
        let at = z * self.size[0] + x;
        &self.ids[self.starts[at] as usize..self.starts[at + 1] as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_standing_tree_is_one_and_what_fell_is_ground() {
        let tree = |name: &str| {
            let name = name.into();
            let piece = Piece {
                name,
                kind: Kind::Placed,
                ridable: true,
                presence: None,
                placed: None,
                triangles: 0..0,
            };
            piece.is_tree()
        };
        assert!(tree("Land_FakeField_Tree_A_01__Physical"));
        assert!(tree("Land_FakeWood_OuterTree_A_01__Physical"));
        assert!(!tree("Land_FakeField_FallenTree_A_01__Physical"));
        assert!(!tree("Land_FakeField_TreeStump_A_01__Physical"));
        assert!(!tree("InsideTheFakeTree_01__Terrain"));
    }
}
