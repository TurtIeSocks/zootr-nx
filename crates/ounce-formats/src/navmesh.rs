//! A map's navmesh (`Phive/NavMesh/*.bphnm`): the floor Havok's AI walks
//! on, as faces ringed by edges over a vertex list. An edge with no face
//! across it is the mesh's border: a wall, a ledge or the map's end.

use anyhow::{Context, Result, ensure};

use crate::tagfile::{Obj, Tagfile};
use crate::vec3::sub;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub start_edge: usize,
    pub edges: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub a: usize,
    pub b: usize,
    /// The face across this edge, or `None` on the mesh's border.
    pub across: Option<usize>,
}

#[derive(Debug, Default)]
pub struct NavMesh {
    pub vertices: Vec<[f32; 3]>,
    pub faces: Vec<Face>,
    pub edges: Vec<Edge>,
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// How far the mesh keeps from walls and obstacles: a spot this close
    /// to one has no face under it.
    pub erosion: f32,
}

/// What a face is to whoever walks the mesh. A face is one of these, and the
/// game's lookups name one by its place here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ground {
    Undefined,
    Beam,
    Ice,
    Fire,
    Breakable,
    Water,
    /// Lava.
    Damage,
    ForbidHorseToEnter,
    UnderPlantGrass,
    ForbidLizalfosToEnter,
    UnderHorseJumpableObj,
    ForbidDodongoToEnter,
    ForbidEnemyToEnter,
}

impl Ground {
    const ALL: [Self; 13] = [
        Self::Undefined,
        Self::Beam,
        Self::Ice,
        Self::Fire,
        Self::Breakable,
        Self::Water,
        Self::Damage,
        Self::ForbidHorseToEnter,
        Self::UnderPlantGrass,
        Self::ForbidLizalfosToEnter,
        Self::UnderHorseJumpableObj,
        Self::ForbidDodongoToEnter,
        Self::ForbidEnemyToEnter,
    ];

    /// A face's first word holds it in the top six bits.
    fn of(word: i32) -> Option<Self> {
        Self::ALL.get((word as u32 >> 26) as usize).copied()
    }
}

/// Where a point stands on the mesh: the face and the floor's height there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footing {
    pub face: usize,
    pub height: f32,
}

/// A border edge near a point, and what lies a step past it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    pub edge: usize,
    /// Flat distance from the point to the edge.
    pub distance: f32,
    /// Flat direction from the point to the edge's nearest spot, in x and z.
    pub toward: [f32; 2],
    /// The floor a step past the edge, relative to the point's floor, or
    /// `None` where no mesh lies there.
    pub beyond: Option<f32>,
}

/// A link a stitched navmesh's tile keeps to a neighbour's: a border edge
/// of one of its faces and the stretch of a border edge it meets in the
/// other tile, each side named by its tile's section id. The tiles are
/// meshed apart, so the two edges' corners rarely coincide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Connection {
    pub sections: [u32; 2],
    pub faces: [usize; 2],
    pub edges: [usize; 2],
}

const NONE: u32 = u32::MAX;
/// How far past a face's side a spot still counts as on it, as a share
/// of the sides it's measured along.
const SLACK: f32 = 1e-4;
/// A triangle whose flat area is under this share of its sides' product
/// is a sliver: too thin for its solve to be trusted.
const SLIVER: f32 = 2e-3;
/// How much wider than its corners' bounds a face's [`NavMesh::span`] is,
/// as a share of the bounds' width and depth together.
const SPAN_PAD: f32 = 2e-3;

fn index(o: Obj, name: &str) -> Result<u32> {
    o.field(name)?.u32()
}

impl NavMesh {
    /// Reads the `NavMesh` root of a Phive navmesh file.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::read(&root(&Tagfile::parse(bytes)?)?)
    }

    /// Reads a stitched navmesh's tile: its mesh, and its connections to
    /// the tiles round it.
    pub fn parse_tile(bytes: &[u8]) -> Result<(Self, Vec<Connection>)> {
        let file = Tagfile::parse(bytes)?;
        let mesh = root(&file)?;
        Ok((Self::read(&mesh)?, connections(&mesh)?))
    }

    /// What each face of a Phive navmesh file is, in the faces' order. `None`
    /// is a number past the game's list.
    pub fn grounds(bytes: &[u8]) -> Result<Vec<Option<Ground>>> {
        let file = Tagfile::parse(bytes)?;
        let mesh = root(&file)?;
        let wide = index(mesh, "faceDataStriding")?.max(1) as usize;
        let data = mesh.array("faceData")?;
        data.iter()
            .step_by(wide)
            .map(|d| Ok(Ground::of(d.i32()?)))
            .collect()
    }

    fn read(mesh: &Obj) -> Result<Self> {
        let up: [f32; 4] = mesh.field("up")?.field("up")?.floats()?;
        ensure!(
            up[..3] == [0.0, 1.0, 0.0],
            "the mesh's up is {up:?}, not +Y"
        );
        let aabb = mesh.field("aabb")?;
        let corner = |name| -> Result<[f32; 3]> {
            let [x, y, z, _] = aabb.field(name)?.floats()?;
            Ok([x, y, z])
        };
        let faces = (mesh.array("faces")?.into_iter())
            .map(|f| {
                Ok(Face {
                    start_edge: index(f, "startEdgeIndex")? as usize,
                    edges: f.field("numEdges")?.u16()? as usize,
                })
            })
            .collect::<Result<_>>()?;
        let edges = (mesh.array("edges")?.into_iter())
            .map(|e| {
                let across = index(e, "oppositeFaceIndex")?;
                Ok(Edge {
                    a: index(e, "a")? as usize,
                    b: index(e, "b")? as usize,
                    across: (across != NONE).then_some(across as usize),
                })
            })
            .collect::<Result<_>>()?;
        let vertices = (mesh.array("vertices")?.into_iter())
            .map(|v| {
                let [x, y, z, _] = v.floats()?;
                Ok([x, y, z])
            })
            .collect::<Result<_>>()?;
        Self {
            vertices,
            faces,
            edges,
            min: corner("min")?,
            max: corner("max")?,
            erosion: mesh.field("erosionRadius")?.floats::<1>()?[0],
        }
        .checked()
    }

    /// Refuses a face, edge or vertex number past the mesh's own.
    fn checked(self) -> Result<Self> {
        let (faces, edges) = (self.faces.len(), self.edges.len());
        for (i, f) in self.faces.iter().enumerate() {
            let end = f.start_edge + f.edges;
            ensure!(end <= edges, "face {i} runs past the edges");
        }
        for (i, e) in self.edges.iter().enumerate() {
            let on = e.a.max(e.b) < self.vertices.len();
            ensure!(on, "edge {i} ends past the vertices");
            let across = e.across.is_none_or(|f| f < faces);
            ensure!(across, "edge {i} has a face past the last across it");
        }
        Ok(self)
    }

    /// The edges ringing face `f`, in order.
    pub fn ring(&self, f: usize) -> &[Edge] {
        let face = self.faces[f];
        &self.edges[face.start_edge..face.start_edge + face.edges]
    }

    /// Face `f` fanned into triangles from its first corner: each one's
    /// corner `p`, its sides `u` and `w` from there (to the first corner
    /// and along the face's edge), and twice its flat area, signed. One
    /// with no area is left out.
    fn fan(&self, f: usize) -> impl Iterator<Item = ([f32; 3], [f32; 3], [f32; 3], f32)> + '_ {
        let ring = self.ring(f);
        let v = |i: usize| self.vertices[i];
        let first = ring.first().map(|e| v(e.a));
        ring.iter().skip(1).filter_map(move |e| {
            let (p, q) = (v(e.a), v(e.b));
            let (u, w) = (sub(first?, p), sub(q, p));
            let det = u[0] * w[2] - w[0] * u[2];
            (det.abs() >= 1e-9).then_some((p, u, w, det))
        })
    }

    /// The floor's height on face `f` above (x, z), when the face covers
    /// that spot. Faces are fanned into triangles from their first vertex.
    pub fn height_on(&self, f: usize, x: f32, z: f32) -> Option<f32> {
        self.fan(f).find_map(|(p, u, w, det)| {
            // Solve (x, z) - p = s * u + t * w over the triangle p, q, first.
            let (rx, rz) = (x - p[0], z - p[2]);
            let s = (rx * w[2] - w[0] * rz) / det;
            let t = (u[0] * rz - rx * u[2]) / det;
            let inside = s >= -SLACK && t >= -SLACK && s + t <= 1.0 + SLACK;
            inside.then(|| p[1] + s * u[1] + t * w[1])
        })
    }

    /// The bounds in x and z, low corner then high, outside which
    /// [`height_on`](Self::height_on) finds no floor on face `f`: its
    /// corners' bounds, a little wider. Unbounded for a face with a sliver
    /// in its fan, where that solve's sums round to anything.
    ///
    /// How much wider: a spot counts as on a triangle up to `SLACK` of
    /// its sides past it, and the solve is off by its rounding over the
    /// triangle's area. With no sliver, the two together stay under a
    /// 2000th of the bounds' size, a quarter of the `SPAN_PAD` given.
    /// The millimetre on top covers the rounding of a corner 16 km out.
    pub fn span(&self, f: usize) -> [[f32; 2]; 2] {
        let flat = |v: [f32; 3]| v[0].hypot(v[2]);
        let sliver =
            |(_, u, w, det): (_, [f32; 3], [f32; 3], f32)| det.abs() < SLIVER * flat(u) * flat(w);
        if self.fan(f).any(sliver) {
            return [[f32::MIN; 2], [f32::MAX; 2]];
        }
        let corners = (self.ring(f).iter()).flat_map(|e| [self.vertices[e.a], self.vertices[e.b]]);
        let (lo, hi) = corners.fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), v| {
            (
                [lo[0].min(v[0]), lo[1].min(v[2])],
                [hi[0].max(v[0]), hi[1].max(v[2])],
            )
        });
        let pad = SPAN_PAD * ((hi[0] - lo[0]) + (hi[1] - lo[1])) + 1e-3;
        [lo.map(|c| c - pad), hi.map(|c| c + pad)]
    }

    /// The face under `p` whose floor is nearest its height, within `reach`.
    pub fn footing(&self, p: [f32; 3], reach: f32) -> Option<Footing> {
        self.footing_among(0..self.faces.len(), p, reach)
    }

    /// [`footing`](Self::footing), looking only at the faces `among` names,
    /// for a caller that has already narrowed them down.
    pub fn footing_among(
        &self,
        among: impl IntoIterator<Item = usize>,
        p: [f32; 3],
        reach: f32,
    ) -> Option<Footing> {
        among
            .into_iter()
            .filter_map(|face| {
                let height = self.height_on(face, p[0], p[2])?;
                ((height - p[1]).abs() <= reach).then_some(Footing { face, height })
            })
            .min_by(|a, b| (a.height - p[1]).abs().total_cmp(&(b.height - p[1]).abs()))
    }

    /// Border edges within `radius` (flat) of `p` and within `reach` of its
    /// height, nearest first, each with the floor a `step` past it.
    pub fn borders(&self, p: [f32; 3], radius: f32, reach: f32, step: f32) -> Vec<Border> {
        // Every spot a step past a border lies within this of `p`, flat:
        // the faces whose span reaches no nearer have no floor there.
        let wide = radius + step;
        let under: Vec<usize> = (0..self.faces.len())
            .filter(|&f| {
                let [lo, hi] = self.span(f);
                lo[0] <= p[0] + wide
                    && hi[0] >= p[0] - wide
                    && lo[1] <= p[2] + wide
                    && hi[1] >= p[2] - wide
            })
            .collect();
        let mut out: Vec<Border> = (0..self.edges.len())
            .filter(|&i| self.edges[i].across.is_none())
            .filter_map(|i| {
                let e = self.edges[i];
                let (a, b) = (self.vertices[e.a], self.vertices[e.b]);
                let near = closest(a, b, p);
                let (dx, dz) = (near[0] - p[0], near[2] - p[2]);
                let distance = dx.hypot(dz);
                let level = (near[1] - p[1]).abs() <= reach;
                (distance <= radius && level).then(|| {
                    let toward = if distance > 1e-4 {
                        [dx / distance, dz / distance]
                    } else {
                        [0.0, 0.0]
                    };
                    let past = [near[0] + toward[0] * step, p[1], near[2] + toward[1] * step];
                    let beyond = (self.footing_among(under.iter().copied(), past, 50.0))
                        .map(|f| f.height - p[1]);
                    Border {
                        edge: i,
                        distance,
                        toward,
                        beyond,
                    }
                })
            })
            .collect();
        out.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        out
    }
}

/// A navmesh file's `NavMesh` root.
fn root(file: &Tagfile) -> Result<Obj<'_>> {
    let roots = file.roots()?;
    let (_, mesh) = (roots.into_iter())
        .find(|(name, _)| name == "NavMesh")
        .context("no NavMesh root")?;
    Ok(mesh)
}

/// The connections in a navmesh's streaming sets: none in a map's own
/// file.
fn connections(mesh: &Obj) -> Result<Vec<Connection>> {
    let mut out = vec![];
    for set in mesh.array("streamingSets")? {
        let Some(set) = set.field("streamingSet")?.deref()? else {
            continue;
        };
        let sections = [
            set.field("aSectionUid")?.u32()?,
            set.field("bSectionUid")?.u32()?,
        ];
        for c in set.array("meshConnections")? {
            let [a, b] = [c.field("aFaceEdgeIndex")?, c.field("bFaceEdgeIndex")?];
            out.push(Connection {
                sections,
                faces: [
                    index(a, "faceIndex")? as usize,
                    index(b, "faceIndex")? as usize,
                ],
                edges: [
                    index(a, "edgeIndex")? as usize,
                    index(b, "edgeIndex")? as usize,
                ],
            });
        }
    }
    Ok(out)
}

/// The point on segment a..b nearest `p`, measured flat.
pub fn closest(a: [f32; 3], b: [f32; 3], p: [f32; 3]) -> [f32; 3] {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let len = dx * dx + dz * dz;
    let t = if len > 0.0 {
        (((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [a[0] + t * dx, a[1] + t * (b[1] - a[1]), a[2] + t * dz]
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    /// A 2x2 square at height `y` from x0, as one face, edges listed `a..`.
    fn square(mesh: &mut NavMesh, x0: f32, y: f32) -> usize {
        let v = mesh.vertices.len();
        for [x, z] in [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]] {
            mesh.vertices.push([x0 + x, y, z]);
        }
        let start_edge = mesh.edges.len();
        for i in 0..4 {
            let (a, b) = (v + i, v + (i + 1) % 4);
            mesh.edges.push(Edge { a, b, across: None });
        }
        mesh.faces.push(Face {
            start_edge,
            edges: 4,
        });
        mesh.faces.len() - 1
    }

    /// The next of a seed's numbers, from 0 up to 1, the same each run: a
    /// 64-bit xorshift.
    fn roll(seed: &mut u64) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 40) as f32 / (1u64 << 24) as f32
    }

    #[test]
    fn a_number_past_the_mesh_is_refused() {
        let mesh = |start_edge, a, across| NavMesh {
            vertices: vec![[0.0; 3]; 2],
            faces: vec![Face {
                start_edge,
                edges: 1,
            }],
            edges: vec![Edge { a, b: 1, across }],
            ..NavMesh::default()
        };
        assert!(mesh(0, 0, Some(0)).checked().is_ok());
        assert!(mesh(1, 0, None).checked().is_err());
        assert!(mesh(0, 2, None).checked().is_err());
        assert!(mesh(0, 0, Some(1)).checked().is_err());
    }

    #[test]
    fn no_spot_outside_a_faces_span_is_on_it() {
        let seed = &mut 0x2545_F491_4F6C_DD1D;
        let mut mesh = NavMesh::default();
        // How many spots are on a face yet outside its corners' own bounds,
        // and how many faces are bounded at all.
        let (mut past, mut bounded) = (0, 0);
        for i in 0..3000 {
            // A face of 3 to 6 corners round a middle near or far from the
            // origin, small or wide, one in five squashed to a sliver.
            let (far, size) = ([10.0, 500.0, 8000.0][i % 3], [0.02, 1.0, 30.0][i / 3 % 3]);
            let middle = [0; 2].map(|_| (roll(seed) - 0.5) * 2.0 * far);
            let thin = if i % 5 == 0 { 1e-4 } else { 1.0 };
            let mut turns: Vec<f32> = (0..3 + i % 4).map(|_| roll(seed) * TAU).collect();
            turns.sort_by(f32::total_cmp);
            let corners: Vec<[f32; 2]> = (turns.iter())
                .map(|t| {
                    let out = size * (0.3 + 0.7 * roll(seed));
                    [middle[0] + out * t.cos(), middle[1] + out * t.sin() * thin]
                })
                .collect();
            let (v, start_edge) = (mesh.vertices.len(), mesh.edges.len());
            let n = corners.len();
            mesh.vertices
                .extend(corners.iter().map(|c| [c[0], roll(seed), c[1]]));
            mesh.edges.extend((0..n).map(|k| Edge {
                a: v + k,
                b: v + (k + 1) % n,
                across: None,
            }));
            mesh.faces.push(Face {
                start_edge,
                edges: n,
            });
            let [lo, hi] = mesh.span(i);
            bounded += usize::from(lo[0] > f32::MIN);
            let within = |x: f32, lo: f32, hi: f32| x >= lo && x <= hi;
            let own = |k: usize| {
                let of = corners.iter().map(|c| c[k]);
                (
                    of.clone().fold(f32::MAX, f32::min),
                    of.fold(f32::MIN, f32::max),
                )
            };
            for j in 0..300 {
                let (a, b) = (corners[j % n], corners[(j + 1) % n]);
                // Along an edge or just off it, round the face, or far away.
                let hair = (roll(seed) - 0.5) * 8e-4 * size;
                let along = [0.0, 1.0, roll(seed)][j % 3];
                let [x, z] = match j % 4 {
                    0 | 1 => [0, 1].map(|k| a[k] + (b[k] - a[k]) * along + hair * roll(seed)),
                    2 => middle.map(|c| c + (roll(seed) - 0.5) * 3.0 * size),
                    _ => middle.map(|c| c + (roll(seed) - 0.5) * 2.0 * far),
                };
                if mesh.height_on(i, x, z).is_none() {
                    continue;
                }
                assert!(
                    within(x, lo[0], hi[0]) && within(z, lo[1], hi[1]),
                    "face {i} holds ({x}, {z}) outside {lo:?} to {hi:?}: {corners:?}"
                );
                let (xs, zs) = (own(0), own(1));
                past += usize::from(!within(x, xs.0, xs.1) || !within(z, zs.0, zs.1));
            }
        }
        // The case is real: spots a hair past a face's corners are on it,
        // and most faces are bounded.
        assert!(past > 100, "only {past} spots past their face's corners");
        assert!(bounded > 2000, "only {bounded} faces bounded");
    }

    #[test]
    fn a_point_stands_on_the_floor_nearest_its_height() {
        let mut mesh = NavMesh::default();
        square(&mut mesh, 0.0, 0.0);
        square(&mut mesh, 0.0, 5.0);
        assert_eq!(mesh.height_on(0, 1.5, 0.5), Some(0.0));
        assert_eq!(mesh.height_on(0, 3.0, 0.5), None);
        let on = |y| mesh.footing([1.0, y, 1.0], 3.0).map(|f| f.face);
        assert_eq!((on(0.4), on(4.0), on(10.0)), (Some(0), Some(1), None));
    }

    #[test]
    fn heights_follow_a_sloped_face() {
        let mut mesh = NavMesh::default();
        square(&mut mesh, 0.0, 0.0);
        mesh.vertices[1][1] = 2.0;
        mesh.vertices[2][1] = 2.0;
        let h = mesh.height_on(0, 1.0, 1.0).unwrap();
        assert!((h - 1.0).abs() < 1e-5, "{h}");
    }

    #[test]
    fn borders_say_what_lies_past_them() {
        let mut mesh = NavMesh::default();
        square(&mut mesh, 0.0, 0.0);
        square(&mut mesh, 2.0, -1.5);
        // Within 1.0 of the floor's height, so the step's lower edge is out.
        let borders = mesh.borders([1.5, 0.0, 1.0], 0.9, 1.0, 0.5);
        assert_eq!(borders.len(), 1, "{borders:?}");
        let east = borders[0];
        assert!((east.distance - 0.5).abs() < 1e-5);
        assert_eq!(east.toward, [1.0, 0.0]);
        assert_eq!(east.beyond, Some(-1.5));
        let west = mesh.borders([0.5, 0.0, 1.0], 0.9, 1.0, 0.5)[0];
        assert_eq!((west.toward, west.beyond), ([-1.0, 0.0], None));
    }
}
