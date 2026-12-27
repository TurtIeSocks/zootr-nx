//! A feather as a sheet: standing upright, tip up, its front to +z, its
//! base at the origin and [`HEIGHT`] tall. Each stage draws itself as one
//! (`kokiris`, `rocs`), and here it's stood in the item's model or on
//! Link's cap.

use anyhow::{Context, Result, ensure};
use ounce_formats::{
    SkinnedLod, SkinnedVertex, hide_shape, pack, replace_mesh_skinned, skinned_lods, unpack,
};

use super::look::{FRAME, STONE};

/// The feather's height in the model, in m: the Silver Scale stands about
/// 0.23. At 0.3 the get window's camera cut its tip off.
pub(super) const HEIGHT: f32 = 0.2;
/// How far the feather's base sits below the frame's, in m. On the frame's
/// base it floated a head above Link's raised hands.
const SINK: f32 = 0.04;

pub(super) type Vec3 = [f32; 3];

/// A point of a sheet, its normal and tangent its front's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Point {
    pub position: Vec3,
    pub uv: [f32; 2],
    pub normal: Vec3,
    /// The tangent, then its handedness.
    pub tangent: [f32; 4],
}

/// A feather's points and the triangles between them, each wound to face
/// the front.
#[derive(Default)]
pub(super) struct Sheet {
    pub points: Vec<Point>,
    pub tris: Vec<[usize; 3]>,
}

impl Sheet {
    /// Both faces of it as a level of detail: `place` gives a point's
    /// place, normal, tangent and skin, `normal_w` its normal's fourth
    /// component.
    fn both_faces(
        &self,
        normal_w: f32,
        place: impl Fn(&Point) -> (Vec3, Vec3, Vec3, Vec<(String, f32)>),
    ) -> Result<SkinnedLod> {
        let n = self.points.len();
        ensure!(n > 0 && 2 * n <= 1 << 16, "a feather of {n} points");
        let mut lod = SkinnedLod::default();
        for side in [1.0f32, -1.0] {
            lod.vertices.extend(self.points.iter().map(|p| {
                let (position, normal, tangent, skin) = place(p);
                let [x, y, z] = normal.map(|c| side * c);
                let [tx, ty, tz] = tangent.map(|c| side * c);
                SkinnedVertex {
                    position,
                    uv: p.uv,
                    normal: pack([x, y, z, normal_w]),
                    tangent: pack([tx, ty, tz, p.tangent[3]]),
                    skin,
                }
            }));
        }
        for &[a, b, c] in &self.tris {
            lod.indices.extend([a, b, c].map(|i| i as u16));
            lod.indices.extend([a, c, b].map(|i| (n + i) as u16));
        }
        Ok(lod)
    }

    /// The Stone of Agony's model `host` with the feather in its frame's
    /// place and its stone hidden. The frame's material reads the albedo;
    /// the stone's is a green crystal its parameters color, which would
    /// show the feather green. It draws every texel, so a sheet is cut to
    /// the feather's outline.
    pub(super) fn in_stone(&self, host: &[u8]) -> Result<Vec<u8>> {
        let own = skinned_lods(host, FRAME)?;
        let first = own.first().and_then(|l| l.vertices.first());
        let first = first.context("no frame")?;
        // Its base just under the frame's (the get pose lifts the item by
        // the stone's hull, which is far smaller).
        let frame = own[0].vertices.iter().map(|v| v.position[1]);
        let base = frame.fold(f32::MAX, f32::min) - SINK;
        let lod = self.both_faces(unpack(first.normal)[3], |p| {
            let [x, y, z] = p.position;
            let [tx, ty, tz, _] = p.tangent;
            ([x, y + base, z], p.normal, [tx, ty, tz], first.skin.clone())
        })?;
        let mut data = replace_mesh_skinned(host, FRAME, &vec![lod; own.len()])?;
        hide_shape(&mut data, STONE)?;
        Ok(data)
    }

    /// Link's model `body` with the feather in place of `shape`, his cap's
    /// own: as long, the way it leans, and moving as it does.
    pub(super) fn on_cap(&self, body: &[u8], shape: &str) -> Result<Vec<u8>> {
        let own = skinned_lods(body, shape)?;
        let worn = own.first().context("no feather on the cap")?;
        let stand = Stand::of(worn)?;
        let normal_w = unpack(worn.vertices[0].normal)[3];
        let lod = self.both_faces(normal_w, |p| {
            let position = stand.place(p.position);
            let apart = |v: &&SkinnedVertex| {
                let d: Vec3 = std::array::from_fn(|k| v.position[k] - position[k]);
                dot(d, d)
            };
            let near = (worn.vertices.iter()).min_by(|a, b| apart(a).total_cmp(&apart(b)));
            let [x, y, z, _] = p.tangent;
            let skin = near.map(|v| v.skin.clone()).unwrap_or_default();
            (position, stand.turn(p.normal), stand.turn([x, y, z]), skin)
        })?;
        replace_mesh_skinned(body, shape, &vec![lod; own.len()])
    }
}

/// How the feather on Link's cap stands: which way its width, its length
/// and its front run in his model, and where its base is.
pub(super) struct Stand {
    /// Its width, its length and its front, a turn.
    axes: [Vec3; 3],
    /// Its base's middle.
    base: Vec3,
    /// Its length over [`HEIGHT`].
    scale: f32,
}

/// Where the vane ends in the cap feather's texture: past it are its loose
/// barbs and its quill, which lie another way.
const VANE: f32 = 0.42;

impl Stand {
    /// How `worn`, the cap's feather, stands: its vane is close to flat and
    /// its texture's rows run from tip to base, so the plane its UVs lie on
    /// gives the way it runs.
    pub(super) fn of(worn: &SkinnedLod) -> Result<Self> {
        let vane = || worn.vertices.iter().filter(|v| v.uv[0] < VANE);
        ensure!(vane().count() > 3, "no vane");
        // Least squares: each coordinate as `a + b * u + c * v`.
        let mut m = [[0.0f64; 3]; 3];
        let mut to = [[0.0f64; 3]; 3];
        for v in vane() {
            let row = [1.0, v.uv[0] as f64, v.uv[1] as f64];
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] += row[i] * row[j];
                    to[i][j] += row[i] * v.position[j] as f64;
                }
            }
        }
        let [_, u, v] = solve(m, to).context("a vane with no width")?;
        let up = unit(v.map(|c| -c as f32));
        let along = dot(u.map(|c| c as f32), up);
        let across = unit(std::array::from_fn(|k| u[k] as f32 - along * up[k]));
        let axes = [across, up, cross(across, up)];
        let span = |axis: Vec3| {
            let at = vane().map(|v| dot(v.position, axis));
            at.fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(x), h.max(x)))
        };
        let [(l, r), (lo, hi), (b, f)] = axes.map(span);
        let mid = [(l + r) / 2.0, lo, (b + f) / 2.0];
        let base = std::array::from_fn(|k| (0..3).map(|a| mid[a] * axes[a][k]).sum());
        let scale = (hi - lo) / HEIGHT;
        Ok(Self { axes, base, scale })
    }

    /// A sheet's direction `v` in Link's model.
    fn turn(&self, v: Vec3) -> Vec3 {
        std::array::from_fn(|k| (0..3).map(|a| v[a] * self.axes[a][k]).sum())
    }

    /// A sheet's point `p` in Link's model.
    fn place(&self, p: Vec3) -> Vec3 {
        let turned = self.turn(p);
        std::array::from_fn(|k| self.base[k] + self.scale * turned[k])
    }

    /// The direction `v` of Link's model on the sheet.
    pub(super) fn upright(&self, v: Vec3) -> Vec3 {
        self.axes.map(|axis| dot(v, axis))
    }

    /// The point `p` of Link's model on the sheet.
    pub(super) fn stood(&self, p: Vec3) -> Vec3 {
        let off = std::array::from_fn(|k| p[k] - self.base[k]);
        self.upright(off).map(|c| c / self.scale)
    }
}

/// `m x = to` for each column of `to`, or `None` with no one answer.
fn solve(mut m: [[f64; 3]; 3], mut to: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    for i in 0..3 {
        let pivot = (i..3).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs()))?;
        m.swap(i, pivot);
        to.swap(i, pivot);
        if m[i][i].abs() < 1e-9 {
            return None;
        }
        for j in (0..3).filter(|&j| j != i) {
            let by = m[j][i] / m[i][i];
            let (row, answer) = (m[i], to[i]);
            for k in 0..3 {
                m[j][k] -= by * row[k];
                to[j][k] -= by * answer[k];
            }
        }
    }
    Some(std::array::from_fn(|i| to[i].map(|c| c / m[i][i])))
}

pub(super) fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(super) fn unit(v: Vec3) -> Vec3 {
    let n = dot(v, v).sqrt().max(1e-9);
    v.map(|c| c / n)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat feather 0.1 long lying along x, its tip at +x, its width
    /// along z and its base at (1, 2, 3).
    fn lying() -> SkinnedLod {
        let corners = [[0.0, 0.0], [0.4, 0.0], [0.0, 1.0], [0.4, 1.0]];
        let vertices = corners.map(|[u, v]: [f32; 2]| SkinnedVertex {
            position: [1.0 + 0.1 * (1.0 - v), 2.0, 3.0 + 0.1 * (u - 0.2)],
            uv: [u, v],
            normal: 0,
            tangent: 0,
            skin: vec![],
        });
        SkinnedLod {
            vertices: vertices.into(),
            indices: vec![],
        }
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
    }

    #[test]
    fn a_sheet_stands_where_the_cap_s_feather_does_and_back() {
        let stand = Stand::of(&lying()).unwrap();
        assert!(near(stand.place([0.0; 3]), [1.0, 2.0, 3.0]));
        assert!(near(stand.place([0.0, HEIGHT, 0.0]), [1.1, 2.0, 3.0]));
        for p in [[0.01, 0.05, 0.002], [-0.02, 0.2, 0.0]] {
            assert!(near(stand.stood(stand.place(p)), p));
        }
        // A turn, not a mirror: its front is its width by its length.
        let [x, y, z] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|v| stand.turn(v));
        assert!(near(cross(x, y), z));
    }
}
