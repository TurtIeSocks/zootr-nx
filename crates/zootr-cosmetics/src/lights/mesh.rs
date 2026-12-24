//! What a string of lights is made of: bulbs, wire, and the Triforce that
//! tops a tree.

use std::f32::consts::TAU;

use anyhow::{Result, ensure};
use ounce_formats::vec3::{add, cross, dist, dot, normalized, scale, sub};
use ounce_formats::{Lod, Vertex, pack};

type V = [f32; 3];

/// How far apart a string's bulbs hang, in meters.
const APART: f32 = 0.33;

/// The colors a bulb comes in, in the order they hang. Each is a column of
/// the painted palette's upper half.
pub(super) const COLORS: usize = 4;

/// Where on the painted palette the wire's color is, which doesn't glow.
const DARK: [f32; 2] = swatch(0, true);

/// Where on the painted palette a color is.
const fn swatch(column: usize, lower: bool) -> [f32; 2] {
    let row = if lower { 0.75 } else { 0.25 };
    [(column as f32 + 0.5) / COLORS as f32, row]
}

/// Where the bulbs of a wire along `path` hang: the first half a step in.
pub(super) fn bulbs(path: &[V]) -> Vec<V> {
    let (mut hung, mut next) = (Vec::new(), APART / 2.0);
    for w in path.windows(2) {
        let long = dist(w[0], w[1]);
        while next <= long {
            hung.push(add(w[0], scale(sub(w[1], w[0]), next / long)));
            next += APART;
        }
        next -= long;
    }
    hung
}

/// A direction square to `d`.
fn square(d: V) -> V {
    let up = if d[1].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    normalized(cross(d, up))
}

/// A mesh being drawn.
pub(super) struct Mesh {
    lod: Lod,
    /// The fourth value of the host's normals.
    w: f32,
}

impl Mesh {
    pub fn new(w: f32) -> Self {
        let lod = Lod {
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        Self { lod, w }
    }

    /// The mesh drawn. A model counts a shape's vertices in 16 bits.
    pub fn done(self) -> Result<Lod> {
        let n = self.lod.vertices.len();
        ensure!(n <= 1 << 16, "{n} vertices in one shape");
        Ok(self.lod)
    }

    /// A bulb hanging from `at`, in color `color` of [`COLORS`], or out and
    /// as dark as its wire.
    pub fn bulb(&mut self, at: V, color: Option<usize>) {
        const SIDES: u32 = 6;
        // How far down each ring is, and how wide.
        const RINGS: [(f32, f32); 5] = [
            (0.0, 0.018),
            (-0.03, 0.045),
            (-0.075, 0.05),
            (-0.12, 0.028),
            (-0.145, 0.004),
        ];
        let uv = color.map_or(DARK, |c| swatch(c, false));
        let first = self.lod.vertices.len();
        for (ring, (down, wide)) in (0u8..).zip(RINGS) {
            for side in 0..SIDES {
                let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
                let normal = [cos, 0.6 - 0.4 * f32::from(ring), sin];
                self.point(add(at, [cos * wide, down, sin * wide]), normal, uv);
            }
        }
        for ring in 0..RINGS.len() - 1 {
            self.tube(first + ring * SIDES as usize, SIDES as usize);
        }
    }

    /// A wire along `path`.
    pub fn wire(&mut self, path: &[V]) {
        const SIDES: u32 = 3;
        const THICK: f32 = 0.013;
        for w in path.windows(2) {
            let along = normalized(sub(w[1], w[0]));
            let a = square(along);
            let b = cross(along, a);
            let first = self.lod.vertices.len();
            for end in w {
                for side in 0..SIDES {
                    let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
                    let out = add(scale(a, cos), scale(b, sin));
                    self.point(add(*end, scale(out, THICK)), out, DARK);
                }
            }
            self.tube(first, SIDES as usize);
        }
    }

    /// The Triforce about `at`, `height` tall and facing along x both ways:
    /// three beveled triangles round an open one.
    pub fn triforce(&mut self, at: V, height: f32) {
        let tall = height / 2.0;
        let half = tall / 3f32.sqrt();
        // How far its face and its rim stand off the middle.
        let (face, rim) = (tall * 0.2, tall * 0.1);
        for (y, z) in [(0.0, 0.0), (-tall, -half), (-tall, half)] {
            let corners = [[y + tall, z], [y, z - half], [y, z + half]];
            let mid = [y + tall / 3.0, z];
            let edges = [(0, 1), (1, 2), (2, 0)];
            for side in [-1.0, 1.0] {
                let out = [side, 0.0, 0.0];
                let low = corners.map(|c| [side * rim, c[0], c[1]]);
                // The face is the outline, 0.62 of its size.
                let top = corners.map(|c| {
                    let near = |i: usize| mid[i] + (c[i] - mid[i]) * 0.62;
                    [side * face, near(0), near(1)]
                });
                self.facet(at, top, out, 0);
                for ((a, b), shade) in edges.into_iter().zip([1, 2, 2]) {
                    self.facet(at, [low[a], low[b], top[a]], out, shade);
                    self.facet(at, [low[b], top[b], top[a]], out, shade);
                }
            }
            for (a, b) in edges.map(|(a, b)| (corners[a], corners[b])) {
                let out = [0, 1].map(|i| (a[i] + b[i]) / 2.0 - mid[i]);
                let out = [0.0, out[0], out[1]];
                let on = |side: f32, c: [f32; 2]| [side * rim, c[0], c[1]];
                self.facet(at, [on(-1.0, a), on(1.0, a), on(1.0, b)], out, 1);
                self.facet(at, [on(-1.0, a), on(1.0, b), on(-1.0, b)], out, 1);
            }
        }
    }

    fn point(&mut self, position: V, normal: V, uv: [f32; 2]) {
        let [x, y, z] = normalized(normal);
        let [tx, ty, tz] = square([x, y, z]);
        self.lod.vertices.push(Vertex {
            position,
            uv,
            normal: pack([x, y, z, self.w]),
            tangent: pack([tx, ty, tz, 1.0]),
        });
    }

    /// Joins two rings of `sides` points, the first ring's from `first`.
    fn tube(&mut self, first: usize, sides: usize) {
        for side in 0..sides {
            let (a, b) = (first + side, first + (side + 1) % sides);
            self.join([a, b, a + sides]);
            self.join([b, b + sides, a + sides]);
        }
    }

    /// A flat triangle about `at`, seen from the side `out` points to, in
    /// gold `shade`: 0 is bright, 2 is deep.
    fn facet(&mut self, at: V, [a, b, c]: [V; 3], out: V, shade: usize) {
        let normal = cross(sub(b, a), sub(c, a));
        let (corners, normal) = match dot(normal, out) > 0.0 {
            true => ([a, b, c], normal),
            false => ([a, c, b], scale(normal, -1.0)),
        };
        let first = self.lod.vertices.len();
        for corner in corners {
            self.point(add(at, corner), normal, swatch(shade + 1, true));
        }
        self.join([first, first + 1, first + 2]);
    }

    /// A triangle of three points. [`Mesh::done`] refuses one too far along
    /// to count.
    fn join(&mut self, corners: [usize; 3]) {
        self.lod.indices.extend(corners.map(|i| i as u16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks that every triangle of `lod` faces the way its corners'
    /// normals do, so the game draws it from outside.
    #[track_caller]
    fn faces_out(lod: &Lod) {
        assert!(!lod.indices.is_empty());
        for t in lod.indices.as_chunks::<3>().0 {
            let v = t.map(|i| &lod.vertices[usize::from(i)]);
            let [a, b, c] = v.map(|v| v.position);
            let face = cross(sub(b, a), sub(c, a));
            for v in v {
                let [x, y, z, _] = ounce_formats::unpack(v.normal);
                assert!(dot(face, [x, y, z]) >= 0.0, "{a:?} {b:?} {c:?}");
            }
        }
    }

    #[test]
    fn bulbs_hang_a_third_of_a_meter_apart_round_a_corner() {
        let hung = bulbs(&[[0.0; 3], [1.0, 0.0, 0.0], [1.0, 0.0, 2.0]]);
        assert_eq!(hung.len(), 9);
        assert_eq!(hung[0], [APART / 2.0, 0.0, 0.0]);
        // Along the wire, 0.165 + 3 * 0.33 is 0.155 past the corner.
        let past = hung[3];
        assert!(dist(past, [1.0, 0.0, 0.155]) < 1e-4, "{past:?}");
    }

    #[test]
    fn a_bulb_hangs_under_its_wire_in_one_color() {
        let mut mesh = Mesh::new(0.0);
        mesh.bulb([5.0, 10.0, 5.0], Some(2));
        let lod = mesh.done().unwrap();
        faces_out(&lod);
        let (lo, hi) = lod.bounds();
        assert!(hi[1] == 10.0 && lo[1] > 9.8, "{lo:?}..{hi:?}");
        assert!(lod.vertices.iter().all(|v| v.uv == [0.625, 0.25]));
    }

    #[test]
    fn a_bulb_thats_out_is_as_dark_as_its_wire() {
        let (mut bulb, mut wire) = (Mesh::new(0.0), Mesh::new(0.0));
        bulb.bulb([0.0; 3], None);
        wire.wire(&[[0.0; 3], [0.0, 3.0, 0.0]]);
        let dark = wire.done().unwrap().vertices[0].uv;
        assert!(bulb.done().unwrap().vertices.iter().all(|v| v.uv == dark));
    }

    #[test]
    fn a_wire_runs_its_whole_path() {
        let mut mesh = Mesh::new(0.0);
        mesh.wire(&[[0.0; 3], [0.0, 3.0, 0.0], [0.0, 3.0, 2.0]]);
        let lod = mesh.done().unwrap();
        faces_out(&lod);
        let (lo, hi) = lod.bounds();
        assert!((hi[1] - lo[1] - 3.0).abs() < 0.03 && (hi[2] - lo[2] - 2.0).abs() < 0.03);
    }

    #[test]
    fn the_triforce_is_three_triangles_round_an_open_one() {
        let mut mesh = Mesh::new(0.0);
        mesh.triforce([0.0; 3], 2.0);
        let lod = mesh.done().unwrap();
        faces_out(&lod);
        let (lo, hi) = lod.bounds();
        assert_eq!((lo[1], hi[1]), (-1.0, 1.0));
        // As wide as it's tall for a triangle with equal sides.
        assert!((hi[2] - lo[2] - 4.0 / 3f32.sqrt()).abs() < 1e-3);
        let tris = lod.indices.as_chunks::<3>().0;
        let inside = |p: [f32; 2]| {
            tris.iter().any(|t| {
                let [a, b, c] = t.map(|i| lod.vertices[usize::from(i)].position);
                let side =
                    |a: V, b: V| (b[2] - a[2]) * (p[0] - a[1]) - (b[1] - a[1]) * (p[1] - a[2]);
                let s = [side(a, b), side(b, c), side(c, a)];
                s.iter().all(|s| *s > 1e-6) || s.iter().all(|s| *s < -1e-6)
            })
        };
        // [up, across]: the open one in the middle, the three round it.
        assert!(!inside([-0.3, 0.01]));
        for solid in [[0.4, 0.01], [-0.7, -0.58], [-0.7, 0.58]] {
            assert!(inside(solid), "{solid:?}");
        }
    }
}
