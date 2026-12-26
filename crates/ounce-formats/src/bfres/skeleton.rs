//! A model's skeleton (FSKL) in its bind pose, and its shapes' vertices
//! moved into the model's space with it.
//!
//! A shape weighed by two or more bones keeps its vertices in the model's
//! space already. One weighed by one keeps them in a bone's: the shape's
//! own bone with no weights (skin 0), or with one (skin 1) the bone its
//! `_i0` names through the skeleton's matrix-to-bone list. A bone's place
//! is its parent's, then its translation, rotation and scale.

use anyhow::{Context, Result, ensure};

use super::names::{find_magic, name_at};
use super::relocate::put_floats;
use super::shape::shape_named;
use super::{attribute, skin_of};
use crate::fska::Base;
use crate::reader::Reader;

/// The skeleton header: its flags (the rotation mode in `ROTATION_MODE`),
/// its bones' name table, its bones, matrix-to-bone list and each smooth
/// matrix's inverse bind (3 rows of 4 floats), and its bone, smooth and
/// rigid matrix counts (u16s).
pub(super) const FLAGS: usize = 0x04;
pub(super) const NAMES: usize = 0x08;
pub(super) const BONES: usize = 0x10;
const MATRIX_BONES: usize = 0x18;
const INVERSE_BINDS: usize = 0x20;
pub(super) const BONE_COUNT: usize = 0x38;
const SMOOTH_COUNT: usize = 0x3a;
const RIGID_COUNT: usize = 0x3c;
pub(super) const ROTATION_MODE: u32 = 0x7000;
pub(super) const EULER_XYZ: u32 = 0x1000;
const SCALE_MODE: u32 = 0x300;
/// Maya's scaling: a bone flagged [`COMPENSATES`] doesn't take its
/// parent's scale.
const SCALE_MAYA: u32 = 0x200;
/// A bone: its name (a pool string pointer), its parent (u16, none at 0xffff), then its scale (3 floats),
/// rotation (4: a quaternion, or Euler XYZ angles and a 1) and
/// translation (3).
pub(super) const BONE_SIZE: usize = 0x58;
pub(super) const BONE_NAME: usize = 0x00;
pub(super) const BONE_PARENT: usize = 0x22;
/// Its smooth matrix (u16, none at `NO_MATRIX`).
const BONE_SMOOTH: usize = 0x24;
const BONE_FLAGS: usize = 0x2c;
const COMPENSATES: u32 = 1 << 23;
const NO_MATRIX: u16 = 0xffff;
pub(super) const BONE_SCALE: usize = 0x30;
pub(super) const BONE_ROTATION: usize = 0x3c;
pub(super) const BONE_TRANSLATION: usize = 0x4c;
const NO_PARENT: u16 = 0xffff;

/// An affine transform, three rows of a 4x4 matrix acting on columns.
pub type Affine = [[f32; 4]; 3];

const IDENTITY: Affine = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

/// A model's skeleton in its bind pose.
#[derive(Debug, Clone, PartialEq)]
pub struct Skeleton {
    /// Each bone's place in the model.
    pub bones: Vec<Affine>,
    /// Each bone's name, in the same order.
    pub names: Vec<String>,
    /// Each bone's parent, `None` for a root.
    pub parents: Vec<Option<usize>>,
    /// The bone each skinning matrix stands for, smooth ones first.
    pub matrices: Vec<usize>,
    /// How many of `matrices` are smooth: the ones a vertex weighed by two
    /// or more bones names.
    pub smooth: usize,
    /// Each smooth matrix's inverse bind: its bone's place in the bind pose,
    /// undone.
    pub inverse_binds: Vec<Affine>,
    /// Each bone's place under its parent, in parts.
    pub parts: Vec<Parts>,
    /// Whether each bone undoes its parent's scale (segment scale
    /// compensation): it takes the parent's place but not its size.
    pub compensates: Vec<bool>,
}

/// A bone's place under its parent: scaled, then turned, then moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    pub scale: [f32; 3],
    pub turn: [[f32; 3]; 3],
    pub translate: [f32; 3],
}

impl Parts {
    fn affine(&self) -> Affine {
        std::array::from_fn(|row| {
            let mut out = [0.0; 4];
            for (col, value) in out.iter_mut().take(3).enumerate() {
                *value = self.turn[row][col] * self.scale[col];
            }
            out[3] = self.translate[row];
            out
        })
    }
}

impl Skeleton {
    /// The bone named `name`.
    pub fn bone(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    /// Each bone's place under its parent with a clip's first frame on
    /// it: `moved` gives what the clip sets of a bone, by name, and a part
    /// it leaves alone keeps the bind's.
    pub fn posed_parts(&self, moved: impl Fn(&str) -> Option<Base>) -> Vec<Parts> {
        (self.parts.iter().zip(&self.names))
            .map(|(rest, name)| {
                let base = moved(name).unwrap_or_default();
                Parts {
                    scale: base.scale.unwrap_or(rest.scale),
                    turn: base
                        .rotate
                        .map_or(rest.turn, |[x, y, z, _]| euler_xyz([x, y, z])),
                    translate: base.translate.unwrap_or(rest.translate),
                }
            })
            .collect()
    }

    /// Each bone's place in the model with a clip's first frame on it, as
    /// [`Self::posed_parts`] reads the clip.
    pub fn posed(&self, moved: impl Fn(&str) -> Option<Base>) -> Vec<Affine> {
        self.placed(&self.posed_parts(moved))
    }

    /// Each bone's place in the model, resting at `parts` under its parent.
    pub fn placed(&self, all: &[Parts]) -> Vec<Affine> {
        let mut world: Vec<Affine> = Vec::with_capacity(all.len());
        for (i, parts) in all.iter().enumerate() {
            let local = parts.affine();
            world.push(match self.parents[i] {
                // Maya's joint: moved within the parent, scale and all,
                // then the parent's scale undone before its own turn and
                // scale.
                Some(p) if self.compensates[i] => {
                    let [x, y, z] = all[p].scale.map(|c| 1.0 / c);
                    let [tx, ty, tz] = parts.translate;
                    let moved = [
                        [1.0, 0.0, 0.0, tx],
                        [0.0, 1.0, 0.0, ty],
                        [0.0, 0.0, 1.0, tz],
                    ];
                    let undo = [[x, 0.0, 0.0, 0.0], [0.0, y, 0.0, 0.0], [0.0, 0.0, z, 0.0]];
                    let own = Parts {
                        translate: [0.0; 3],
                        ..*parts
                    };
                    let within = multiply(&multiply(&world[p], &moved), &undo);
                    multiply(&within, &own.affine())
                }
                Some(p) => multiply(&world[p], &local),
                None => local,
            });
        }
        world
    }
}

/// Where the skeleton of the one model in `data` is.
pub(super) fn skeleton_at(data: &[u8]) -> Result<usize> {
    let mut found = find_magic(data, b"FSKL", RIGID_COUNT + 2, 8);
    let at = found.next().context("no skeleton")?;
    ensure!(found.next().is_none(), "more than one skeleton");
    Ok(at)
}

/// The skeleton of the one model in `data`.
pub fn skeleton(data: &[u8]) -> Result<Skeleton> {
    read(data, skeleton_at(data)?)
}

pub(super) fn read(data: &[u8], at: usize) -> Result<Skeleton> {
    let r = Reader(data);
    let euler = r.u32(at + FLAGS)? & ROTATION_MODE == EULER_XYZ;
    let maya = r.u32(at + FLAGS)? & SCALE_MODE == SCALE_MAYA;
    let first = r.ptr(at + BONES)?;
    let mut names = Vec::new();
    let mut parents = Vec::new();
    let mut parts = Vec::new();
    let mut compensates = Vec::new();
    for i in 0..r.u16(at + BONE_COUNT)? as usize {
        let b = first + BONE_SIZE * i;
        let name = name_at(data, b + BONE_NAME).context("a bone without a name")?;
        names.push(String::from_utf8_lossy(name).into_owned());
        let floats = |at: usize, n: usize| -> Result<Vec<f32>> {
            (0..n).map(|k| r.f32(at + 4 * k)).collect()
        };
        let (s, q, t) = (
            floats(b + BONE_SCALE, 3)?,
            floats(b + BONE_ROTATION, 4)?,
            floats(b + BONE_TRANSLATION, 3)?,
        );
        parts.push(Parts {
            scale: [s[0], s[1], s[2]],
            turn: match euler {
                true => euler_xyz([q[0], q[1], q[2]]),
                false => quaternion([q[0], q[1], q[2], q[3]]),
            },
            translate: [t[0], t[1], t[2]],
        });
        compensates.push(maya && r.u32(b + BONE_FLAGS)? & COMPENSATES != 0);
        let parent = match r.u16(b + BONE_PARENT)? {
            NO_PARENT => None,
            p => Some(p as usize),
        };
        ensure!(parent.is_none_or(|p| p < i), "a bone before its parent");
        parents.push(parent);
    }
    let list = r.ptr(at + MATRIX_BONES)?;
    let smooth = r.u16(at + SMOOTH_COUNT)? as usize;
    let count = smooth + r.u16(at + RIGID_COUNT)? as usize;
    let matrices: Vec<usize> = (0..count)
        .map(|i| Ok(r.u16(list + 2 * i)? as usize))
        .collect::<Result<_>>()?;
    ensure!(
        matrices.iter().all(|&m| m < names.len()),
        "a matrix for a bone past the skeleton"
    );
    for (b, name) in names.iter().enumerate() {
        let field = r.u16(first + BONE_SIZE * b + BONE_SMOOTH)?;
        let listed = matrices[..smooth].iter().position(|&m| m == b);
        ensure!(
            listed.map_or(field == NO_MATRIX, |m| m == field as usize),
            "bone {name}: smooth matrix {field}, the list says {listed:?}"
        );
    }
    let binds = r.ptr(at + INVERSE_BINDS)?;
    let inverse_binds = (0..smooth)
        .map(|i| {
            let row = |k: usize| -> Result<[f32; 4]> {
                let at = binds + 48 * i + 16 * k;
                Ok([r.f32(at)?, r.f32(at + 4)?, r.f32(at + 8)?, r.f32(at + 12)?])
            };
            Ok([row(0)?, row(1)?, row(2)?])
        })
        .collect::<Result<_>>()?;
    let mut skeleton = Skeleton {
        bones: Vec::new(),
        names,
        parents,
        matrices,
        smooth,
        inverse_binds,
        parts,
        compensates,
    };
    skeleton.bones = skeleton.placed(&skeleton.parts);
    Ok(skeleton)
}

/// `data` with smooth matrix `slot` standing for the bone named `bone`,
/// bound where the bone is now, in place of the bone it stood for, which
/// is left with none: for a bone with only a rigid matrix (an eyeball)
/// that a shape weighed by two or more bones needs. Nothing drawn may
/// weigh the bone `slot` stood for.
pub fn move_smooth_matrix(data: &[u8], slot: usize, bone: &str) -> Result<Vec<u8>> {
    let r = Reader(data);
    let at = skeleton_at(data)?;
    let s = read(data, at)?;
    ensure!(slot < s.smooth, "no smooth matrix {slot}");
    let b = s.bone(bone).with_context(|| format!("no bone {bone}"))?;
    ensure!(
        !s.matrices[..s.smooth].contains(&b),
        "{bone} has a smooth matrix"
    );
    let first = r.ptr(at + BONES)?;
    let mut out = data.to_vec();
    let mut put16 = |at: usize, v: u16| out[at..at + 2].copy_from_slice(&v.to_le_bytes());
    put16(
        first + BONE_SIZE * s.matrices[slot] + BONE_SMOOTH,
        NO_MATRIX,
    );
    put16(first + BONE_SIZE * b + BONE_SMOOTH, slot as u16);
    put16(r.ptr(at + MATRIX_BONES)? + 2 * slot, b as u16);
    let bind = r.ptr(at + INVERSE_BINDS)? + 48 * slot;
    put_floats(&mut out, bind, invert(&s.bones[b])?.as_flattened());
    Ok(out)
}

/// `data` with the bone named `bone` resting at `translate` under its
/// parent. A smooth matrix's inverse bind would still hold the old rest,
/// so a bone moves only when neither it nor one under it has one.
pub fn set_bone_translation(data: &[u8], bone: &str, translate: [f32; 3]) -> Result<Vec<u8>> {
    let r = Reader(data);
    let at = skeleton_at(data)?;
    let s = read(data, at)?;
    let b = s.bone(bone).with_context(|| format!("no bone {bone}"))?;
    let up = |m| std::iter::successors(Some(m), |&i| s.parents.get(i).copied().flatten());
    ensure!(
        !s.matrices[..s.smooth]
            .iter()
            .any(|&m| up(m).any(|i| i == b)),
        "{bone}, or a bone under it, has a smooth matrix"
    );
    let place = r.ptr(at + BONES)? + BONE_SIZE * b + BONE_TRANSLATION;
    let mut out = data.to_vec();
    put_floats(&mut out, place, &translate);
    Ok(out)
}

/// `data` with each bone resting at `rest` under its parent, one part a
/// bone in order, and each inverse bind's translation `by` times as far:
/// the bind of a model whose positions are `by` times as big
/// ([`super::scale_points`]). The binds keep the old rest's turns, so
/// a skin follows its bones into the new rest.
pub fn repose(data: &[u8], rest: &[Parts], by: f32) -> Result<Vec<u8>> {
    let r = Reader(data);
    let at = skeleton_at(data)?;
    let s = read(data, at)?;
    ensure!(
        rest.len() == s.names.len(),
        "{} parts for {} bones",
        rest.len(),
        s.names.len()
    );
    let euler = r.u32(at + FLAGS)? & ROTATION_MODE == EULER_XYZ;
    let first = r.ptr(at + BONES)?;
    let mut out = data.to_vec();
    let mut put = |at, values: &[f32]| put_floats(&mut out, at, values);
    for (b, part) in rest.iter().enumerate() {
        let bone = first + BONE_SIZE * b;
        let turn = match euler {
            true => {
                let [x, y, z] = angles(&part.turn);
                [x, y, z, 1.0]
            }
            false => rotation(&part.turn),
        };
        put(bone + BONE_SCALE, &part.scale);
        put(bone + BONE_ROTATION, &turn);
        put(bone + BONE_TRANSLATION, &part.translate);
    }
    let binds = r.ptr(at + INVERSE_BINDS)?;
    for (i, bind) in s.inverse_binds.iter().enumerate() {
        for (row, values) in bind.iter().enumerate() {
            put(binds + 48 * i + 16 * row + 12, &[values[3] * by]);
        }
    }
    Ok(out)
}

/// Each vertex of the shape named `shape`, in the model's space, with
/// its normal turned the same way.
pub fn model_vertices(
    data: &[u8],
    skeleton: &Skeleton,
    shape: &str,
) -> Result<Vec<([f32; 3], [f32; 3])>> {
    let positions = attribute(data, shape, "_p0")?;
    let normals = attribute(data, shape, "_n0")?;
    let each = carriers(data, skeleton, shape, positions.len(), None)?;
    Ok((positions.iter().zip(&normals).zip(each))
        .map(|((p, n), bone)| {
            let (p, n) = ([p[0], p[1], p[2]], [n[0], n[1], n[2]]);
            match bone {
                Some(m) => (apply(&m, p, 1.0), apply(&m, n, 0.0)),
                None => (p, n),
            }
        })
        .collect())
}

/// Each vertex of the shape named `shape`, in the model's space, with
/// the skeleton placed as `pose` places it (each bone's place in the
/// model, as [`Skeleton::posed`] gives it): a smooth vertex follows its
/// bones by its weights.
pub fn posed_vertices(
    data: &[u8],
    skeleton: &Skeleton,
    shape: &str,
    pose: &[Affine],
) -> Result<Vec<[f32; 3]>> {
    posed(data, skeleton, shape, pose, "_p0", 1.0)
}

/// Each vertex's normal, turned as [`posed_vertices`] moves it.
pub fn posed_normals(
    data: &[u8],
    skeleton: &Skeleton,
    shape: &str,
    pose: &[Affine],
) -> Result<Vec<[f32; 3]>> {
    posed(data, skeleton, shape, pose, "_n0", 0.0)
}

/// Each vertex's `name` attribute under `pose`: a point moved with its
/// bones (`w` 1), or a direction turned with them (`w` 0).
fn posed(
    data: &[u8],
    skeleton: &Skeleton,
    shape: &str,
    pose: &[Affine],
    name: &str,
    w: f32,
) -> Result<Vec<[f32; 3]>> {
    let values = attribute(data, shape, name)?;
    let each = carriers(data, skeleton, shape, values.len(), Some(pose))?;
    Ok((values.iter().zip(each))
        .map(|(v, m)| {
            let v = [v[0], v[1], v[2]];
            m.map_or(v, |m| apply(&m, v, w))
        })
        .collect())
}

/// What carries each of `shape`'s `count` vertices into the model's space:
/// its bone's place, under `pose` or else the bind. A smooth vertex's
/// blends its bones' moves from the bind by its weights, and is `None` in
/// the bind, where its position is the model's already.
fn carriers(
    data: &[u8],
    skeleton: &Skeleton,
    shape: &str,
    count: usize,
    pose: Option<&[Affine]>,
) -> Result<Vec<Option<Affine>>> {
    let info = shape_named(data, shape)?;
    let places = pose.unwrap_or(&skeleton.bones);
    let bone_of = |m: usize| -> Result<Affine> {
        let bone = *skeleton.matrices.get(m).context("a matrix past the list")?;
        places
            .get(bone)
            .copied()
            .context("a bone past the skeleton")
    };
    match info.skin {
        0 => {
            let bone = places.get(info.bone).context("a bone past the skeleton")?;
            Ok(vec![Some(*bone); count])
        }
        // The first index names each vertex's matrix.
        1 => (skin_of(data, shape, "_i0")?.0.into_iter())
            .map(|[m, ..]| bone_of(m as usize).map(Some))
            .collect(),
        _ if pose.is_none() => Ok(vec![None; count]),
        _ => {
            let moves = (0..skeleton.smooth)
                .map(|m| {
                    let bind = skeleton
                        .inverse_binds
                        .get(m)
                        .context("a matrix with no bind")?;
                    Ok(multiply(&bone_of(m)?, bind))
                })
                .collect::<Result<Vec<Affine>>>()?;
            // Each vertex's first `skin` bones and weights, four to an
            // attribute: `_i0` and `_w0`, then `_i1` and `_w1`. Values past
            // `skin` are padding.
            let skin = usize::from(info.skin);
            let sets = skin.div_ceil(4);
            let read = |name: &str| -> Result<Vec<(Vec<[u32; 4]>, u32)>> {
                (0..sets)
                    .map(|k| skin_of(data, shape, &format!("{name}{k}")))
                    .collect()
            };
            let (indices, weighed) = (read("_i")?, read("_w")?);
            (0..count)
                .map(|v| {
                    let mut out = [[0.0; 4]; 3];
                    for k in 0..skin {
                        let (set, byte) = (k / 4, k % 4);
                        let (weights, whole) = &weighed[set];
                        let w = weights[v][byte] as f32 / *whole as f32;
                        if w == 0.0 {
                            continue;
                        }
                        let m = indices[set].0[v][byte] as usize;
                        let moved = moves.get(m).context("a smooth matrix past the list")?;
                        for (o, row) in out.iter_mut().zip(moved) {
                            for (c, x) in o.iter_mut().zip(row) {
                                *c += x * w;
                            }
                        }
                    }
                    Ok(Some(out))
                })
                .collect()
        }
    }
}

/// `m` applied to `v`, moved by its translation when `w` is 1.
pub fn apply(m: &Affine, v: [f32; 3], w: f32) -> [f32; 3] {
    std::array::from_fn(|row| {
        m[row][0] * v[0] + m[row][1] * v[1] + m[row][2] * v[2] + m[row][3] * w
    })
}

/// `a` after `b`.
pub fn multiply(a: &Affine, b: &Affine) -> Affine {
    std::array::from_fn(|row| {
        std::array::from_fn(|col| {
            let turn: f32 = (0..3).map(|k| a[row][k] * b[k][col]).sum();
            turn + if col == 3 { a[row][3] } else { 0.0 }
        })
    })
}

/// The transform undoing `m`, a turn and scale then a move.
pub fn invert(m: &Affine) -> Result<Affine> {
    let a = |r: usize, c: usize| m[r][c] as f64;
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1))
        - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0))
        + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    ensure!(det.abs() > 1e-12, "a bone scaled to nothing");
    let cof = |r: usize, c: usize| {
        let (r0, r1) = ([1, 0, 0][r], [2, 2, 1][r]);
        let (c0, c1) = ([1, 0, 0][c], [2, 2, 1][c]);
        let minor = a(r0, c0) * a(r1, c1) - a(r0, c1) * a(r1, c0);
        if (r + c).is_multiple_of(2) {
            minor
        } else {
            -minor
        }
    };
    let mut out = IDENTITY;
    for (r, row) in out.iter_mut().enumerate() {
        for (c, value) in row.iter_mut().take(3).enumerate() {
            *value = (cof(c, r) / det) as f32;
        }
    }
    let t = [m[0][3], m[1][3], m[2][3]];
    let moved = apply(&out, t, 0.0);
    for (row, out) in out.iter_mut().enumerate() {
        out[3] = -moved[row];
    }
    Ok(out)
}

/// The rotation turning about X, then Y, then Z.
fn euler_xyz([x, y, z]: [f32; 3]) -> [[f32; 3]; 3] {
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    [
        [cy * cz, sx * sy * cz - cx * sz, cx * sy * cz + sx * sz],
        [cy * sz, sx * sy * sz + cx * cz, cx * sy * sz - sx * cz],
        [-sy, sx * cy, cx * cy],
    ]
}

/// The rotation of the unit quaternion `x, y, z, w`.
fn quaternion([x, y, z, w]: [f32; 4]) -> [[f32; 3]; 3] {
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

/// The Euler angles whose turns about X, then Y, then Z make `turn`.
pub fn angles(turn: &[[f32; 3]; 3]) -> [f32; 3] {
    let y = (-turn[2][0]).clamp(-1.0, 1.0).asin();
    // Straight up or down, X and Z turn about one axis: Z takes it all.
    if turn[2][0].abs() > 0.9999 {
        return [0.0, y, (-turn[0][1]).atan2(turn[1][1])];
    }
    [
        turn[2][1].atan2(turn[2][2]),
        y,
        turn[1][0].atan2(turn[0][0]),
    ]
}

/// The unit quaternion `x, y, z, w` of rotation `turn`.
fn rotation(m: &[[f32; 3]; 3]) -> [f32; 4] {
    let trace = m[0][0] + m[1][1] + m[2][2];
    if trace > 0.0 {
        let s = 2.0 * (trace + 1.0).sqrt();
        return [
            (m[2][1] - m[1][2]) / s,
            (m[0][2] - m[2][0]) / s,
            (m[1][0] - m[0][1]) / s,
            s / 4.0,
        ];
    }
    let big = (0..3)
        .max_by(|&a, &b| m[a][a].total_cmp(&m[b][b]))
        .unwrap_or(0);
    let (j, k) = ((big + 1) % 3, (big + 2) % 3);
    let s = 2.0 * (1.0 + m[big][big] - m[j][j] - m[k][k]).sqrt();
    let mut q = [0.0; 4];
    q[big] = s / 4.0;
    q[j] = (m[j][big] + m[big][j]) / s;
    q[k] = (m[k][big] + m[big][k]) / s;
    q[3] = (m[k][j] - m[j][k]) / s;
    q
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5)
    }

    #[test]
    fn euler_xyz_turns_about_x_first() {
        let half = std::f32::consts::FRAC_PI_2;
        // A quarter turn about X takes Y to Z; then about Z, Z stays.
        let r = euler_xyz([half, 0.0, half]);
        let m = [
            [r[0][0], r[0][1], r[0][2], 0.0],
            [r[1][0], r[1][1], r[1][2], 0.0],
            [r[2][0], r[2][1], r[2][2], 0.0],
        ];
        assert!(close(apply(&m, [0.0, 1.0, 0.0], 0.0), [0.0, 0.0, 1.0]));
        // And X goes to Y, by the turn about Z alone.
        assert!(close(apply(&m, [1.0, 0.0, 0.0], 0.0), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_quaternion_and_its_euler_angles_agree() {
        let (a, s) = (0.3f32, (0.3f32 / 2.0).sin());
        let q = quaternion([0.0, s, 0.0, (a / 2.0).cos()]);
        let e = euler_xyz([0.0, a, 0.0]);
        for row in 0..3 {
            assert!(close(q[row], e[row]));
        }
    }

    #[test]
    fn invert_undoes_a_turn_scale_and_move() {
        let r = euler_xyz([0.3, -1.1, 0.7]);
        let mut m = IDENTITY;
        for row in 0..3 {
            for col in 0..3 {
                m[row][col] = r[row][col] * [2.0, 0.5, 1.5][col];
            }
            m[row][3] = [1.0, -2.0, 3.0][row];
        }
        let back = multiply(&invert(&m).unwrap(), &m);
        for row in 0..3 {
            assert!(close(
                [back[row][0], back[row][1], back[row][2]],
                IDENTITY[row][..3].try_into().unwrap()
            ));
            assert!(back[row][3].abs() < 1e-5);
        }
    }

    /// A skeleton of a root bone and a tip under it, which has the one
    /// smooth matrix.
    fn smooth_tip() -> Vec<u8> {
        let mut data = vec![0; 0x140];
        data[..4].copy_from_slice(b"FSKL");
        let mut put = |at: usize, v: &[u8]| data[at..at + v.len()].copy_from_slice(v);
        let (bones, list, binds, pool) = (0x40, 0xf0, 0x100, 0x130);
        for (field, at) in [(BONES, bones), (MATRIX_BONES, list), (INVERSE_BINDS, binds)] {
            put(field, &(at as u64).to_le_bytes());
        }
        put(BONE_COUNT, &2u16.to_le_bytes());
        put(SMOOTH_COUNT, &1u16.to_le_bytes());
        put(list, &1u16.to_le_bytes());
        for (i, (name, parent, smooth)) in [("root", NO_PARENT, NO_MATRIX), ("tip", 0, 0)]
            .into_iter()
            .enumerate()
        {
            let (bone, text) = (bones + BONE_SIZE * i, pool + 8 * i);
            put(text, &(name.len() as u16).to_le_bytes());
            put(text + 2, name.as_bytes());
            put(bone + BONE_NAME, &(text as u64).to_le_bytes());
            put(bone + BONE_PARENT, &parent.to_le_bytes());
            put(bone + BONE_SMOOTH, &smooth.to_le_bytes());
        }
        data
    }

    #[test]
    fn a_bone_over_a_smooth_one_stays_put() {
        let data = smooth_tip();
        for name in ["tip", "root"] {
            let err = set_bone_translation(&data, name, [1.0; 3]).unwrap_err();
            assert!(err.to_string().contains("smooth matrix"), "{err}");
        }
    }

    #[test]
    fn a_child_bone_sits_on_its_parent() {
        let mut parent = IDENTITY;
        parent[0][3] = 2.0;
        let mut child = IDENTITY;
        child[1][3] = 3.0;
        let both = multiply(&parent, &child);
        assert!(close(apply(&both, [0.0; 3], 1.0), [2.0, 3.0, 0.0]));
    }
    #[test]
    fn angles_and_a_rotation_give_back_their_turn() {
        for e in [
            [0.3, -1.1, 0.7],
            [2.9, 0.2, -2.5],
            [0.0, 0.0, 0.0],
            [-0.4, 1.4, 3.0],
        ] {
            let turn = euler_xyz(e);
            let again = euler_xyz(angles(&turn));
            let q = quaternion(rotation(&turn));
            for row in 0..3 {
                assert!(close(again[row], turn[row]), "{e:?}");
                assert!(close(q[row], turn[row]), "{e:?}");
            }
        }
    }
}
