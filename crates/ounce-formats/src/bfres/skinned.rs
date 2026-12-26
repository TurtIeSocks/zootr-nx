//! A shape's mesh with its skin: each vertex's bones and weights, read and
//! written whatever formats the shape stores them in.
//!
//! Positions are in the model's space both ways. A shape weighed by one
//! bone or none keeps its vertices in that bone's space, so reading moves
//! them out of it and writing moves them back (see [`super::skeleton`]).

use anyhow::{Context, Result, ensure};

use super::codec::{FLOAT2, HALF2, SNORM16X2, Slot, UNORM16X2};
use super::mesh::{Mesh, RawLod, replace};
use super::shape::shape_named;
use super::skeleton::{Skeleton, apply, invert, skeleton};
use super::{Buffer, NORMAL, POSITION, TANGENT, UV, levels, shape_at};
use crate::reader::Reader;

/// One vertex of a shape with its skin: where it is in the model, its
/// texture coordinates, its normal and tangent as stored (10:10:10:2, see
/// [`super::unpack`]), and each of its skin slots as a bone (by name) and
/// a weight, 0 to 1. A shape without UVs, a normal or a tangent reads 0
/// for it, and writing one there leaves it out.
#[derive(Clone, Debug, PartialEq)]
pub struct SkinnedVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub normal: u32,
    pub tangent: u32,
    pub skin: Vec<(String, f32)>,
}

/// One level of detail of a shape with its skin, and its triangles as
/// indices into its vertices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkinnedLod {
    pub vertices: Vec<SkinnedVertex>,
    pub indices: Vec<u16>,
}

/// The levels of detail of the shape named `shape`, finest first, each
/// vertex with every skin slot the shape stores (unused ones weigh 0).
pub fn skinned_lods(data: &[u8], shape: &str) -> Result<Vec<SkinnedLod>> {
    let r = Reader(data);
    let s = Skinned::find(data, shape)?;
    let levels = levels(data, shape, |i| s.read(&r, i))?;
    Ok((levels.into_iter())
        .map(|(vertices, indices)| SkinnedLod { vertices, indices })
        .collect())
}

/// `data` with the shape named `shape` drawing `lods` instead, one for
/// each of its levels of detail. Attributes a [`SkinnedVertex`] doesn't
/// carry (colours, a second UV set) are those of the shape's own vertex
/// nearest it, its UVs and then its normal breaking a tie.
pub fn replace_mesh_skinned(data: &[u8], shape: &str, lods: &[SkinnedLod]) -> Result<Vec<u8>> {
    let r = Reader(data);
    let s = Skinned::find(data, shape)?;
    let finest = levels(data, shape, |i| s.read(&r, i))?.into_iter().next();
    let (own, _) = finest.with_context(|| format!("{shape}: no level of detail"))?;
    let nearest = Nearest::of(&own);
    let first = Mesh::all(data, shape_at(data, shape)?)?
        .first()
        .map_or(0, |m| m.first);
    let template = |v: &SkinnedVertex| {
        let i = first + nearest.to(v).unwrap_or(0);
        &data[s.start + s.stride * i..][..s.stride]
    };
    let raw = (lods.iter().enumerate())
        .map(|(i, lod)| {
            let mut positions = Vec::with_capacity(lod.vertices.len());
            let vertices = (lod.vertices.iter().enumerate())
                .map(|(j, v)| {
                    let (raw, stored) = s
                        .write(template(v), v)
                        .with_context(|| format!("{shape}: level {i}, vertex {j}"))?;
                    positions.push(stored);
                    Ok(raw)
                })
                .collect::<Result<_>>()?;
            Ok(RawLod {
                vertices,
                positions,
                indices: lod.indices.clone(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    replace(data, shape, &raw)
}

/// A shape's own vertices in order of their x, so the one nearest a point
/// is found from its neighbours alone.
struct Nearest<'a> {
    own: &'a [SkinnedVertex],
    normals: Vec<[f32; 4]>,
    by_x: Vec<usize>,
}

impl<'a> Nearest<'a> {
    fn of(own: &'a [SkinnedVertex]) -> Self {
        let mut by_x: Vec<usize> = (0..own.len()).collect();
        by_x.sort_by(|&a, &b| own[a].position[0].total_cmp(&own[b].position[0]));
        Self {
            own,
            normals: own.iter().map(|o| super::unpack(o.normal)).collect(),
            by_x,
        }
    }

    /// Which vertex is nearest `v`: its UVs, then its normal, then coming
    /// first break a tie.
    fn to(&self, v: &SkinnedVertex) -> Option<usize> {
        let gap =
            |a: &[f32], b: &[f32]| -> f32 { a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum() };
        let normal = super::unpack(v.normal);
        let under = |i: &usize| self.own[*i].position[0] < v.position[0];
        let (under, over) = self.by_x.split_at(self.by_x.partition_point(under));
        let sides: [&mut dyn Iterator<Item = &usize>; 2] =
            [&mut over.iter(), &mut under.iter().rev()];
        let mut best: Option<(f32, f32, f32, usize)> = None;
        for side in sides {
            for &i in side {
                let o = &self.own[i];
                let past = |off: f32| best.is_some_and(|b| off > b.0);
                // The rest of this side is further still, by its x alone.
                if past(gap(&o.position[..1], &v.position[..1])) {
                    break;
                }
                let off = gap(&o.position, &v.position);
                if past(off) {
                    continue;
                }
                let this = (off, gap(&o.uv, &v.uv), gap(&self.normals[i], &normal), i);
                if best.is_none_or(|b| this < b) {
                    best = Some(this);
                }
            }
        }
        best.map(|b| b.3)
    }
}

/// Where a shape keeps each attribute a [`SkinnedVertex`] carries, its
/// skin, and the skeleton its bones name.
pub(super) struct Skinned {
    shape: String,
    pub(super) start: usize,
    pub(super) stride: usize,
    position: Slot,
    uv: Option<Slot>,
    normal: Option<usize>,
    tangent: Option<usize>,
    /// `_i0` then `_i1`, and `_w0` then `_w1`, where the shape has them.
    indices: Vec<Slot>,
    weights: Vec<Slot>,
    /// How many bones weigh each vertex, and the bone a shape weighed by
    /// none hangs from.
    skin: usize,
    bone: usize,
    skeleton: Skeleton,
}

impl Skinned {
    pub(super) fn find(data: &[u8], shape: &str) -> Result<Self> {
        let info = shape_named(data, shape)?;
        let buffer = Buffer::find(data, shape)?;
        let slots = |names: [&str; 2]| -> Result<Vec<Slot>> {
            (names.iter())
                .filter_map(|name| buffer.slot(data, name).transpose())
                .collect()
        };
        let skeleton = skeleton(data)?;
        ensure!(
            info.bone < skeleton.names.len(),
            "{shape}: hung on bone {}, past the skeleton",
            info.bone
        );
        Ok(Self {
            shape: shape.to_owned(),
            start: buffer.start,
            stride: buffer.stride,
            position: buffer.field(data, POSITION)?,
            uv: buffer.maybe(data, (UV.0, &[UNORM16X2, SNORM16X2, HALF2, FLOAT2]))?,
            normal: buffer.maybe(data, NORMAL)?.map(|s| s.offset),
            tangent: buffer.maybe(data, TANGENT)?.map(|s| s.offset),
            indices: slots(["_i0", "_i1"])?,
            weights: slots(["_w0", "_w1"])?,
            skin: info.skin as usize,
            bone: info.bone,
            skeleton,
        })
    }

    /// How many skin slots each vertex has: as many as the shape's skin
    /// count, up to what its index attributes hold.
    fn slots(&self) -> Result<usize> {
        Ok(self.skin.min(held(&self.indices)?))
    }

    /// The name of the bone the matrix at `m` stands for.
    fn bone_of(&self, m: u32) -> Result<String> {
        let bone = (self.skeleton.matrices.get(m as usize))
            .with_context(|| format!("{}: matrix {m} past the list", self.shape))?;
        Ok(self.skeleton.names[*bone].clone())
    }

    /// The bone named `name`.
    fn bone_named(&self, name: &str) -> Result<usize> {
        (self.skeleton.bone(name)).with_context(|| format!("no bone {name} in the skeleton"))
    }

    /// The matrix standing for `bone`: a smooth one for a shape weighed by
    /// two or more bones, else a rigid one (or any, failing that).
    fn matrix_of(&self, bone: usize) -> Result<u32> {
        let (smooth, rigid) = self.skeleton.matrices.split_at(self.skeleton.smooth);
        let found = match self.skin {
            0 | 1 => (rigid
                .iter()
                .position(|&b| b == bone)
                .map(|i| i + smooth.len()))
            .or_else(|| smooth.iter().position(|&b| b == bone)),
            _ => smooth.iter().position(|&b| b == bone),
        };
        let name = self.skeleton.names.get(bone).map_or("?", |n| n.as_str());
        let m =
            found.with_context(|| format!("{}: bone {name} has no skinning matrix", self.shape))?;
        Ok(m as u32)
    }

    /// The bone a vertex weighed by one bone or none sits in, by its skin.
    fn rigid_bone(&self, skin: &[(String, f32)]) -> Result<usize> {
        if self.skin == 0 {
            return Ok(self.bone);
        }
        let mut weighed = skin.iter().filter(|(_, w)| *w > 0.0);
        let (bone, _) = weighed.next().context("no bone weighs it")?;
        ensure!(
            weighed.next().is_none(),
            "two bones weigh a vertex of a one-bone shape"
        );
        self.bone_named(bone)
    }

    pub(super) fn read(&self, r: &Reader, i: usize) -> Result<SkinnedVertex> {
        let at = self.start + self.stride * i;
        let mut ids = Vec::new();
        for s in &self.indices {
            ids.extend(&s.ints(r, at)?[..s.count()?]);
        }
        let mut weights = Vec::new();
        for s in &self.weights {
            let whole = s.whole()? as f32;
            let ints = s.ints(r, at)?;
            weights.extend(ints[..s.count()?].iter().map(|&w| w as f32 / whole));
        }
        let skin: Vec<(String, f32)> = match self.skin {
            0 => vec![(self.skeleton.names[self.bone].clone(), 1.0)],
            1 => vec![(self.bone_of(*ids.first().context("no _i0")?)?, 1.0)],
            _ => (0..self.slots()?)
                .map(|k| {
                    Ok((
                        self.bone_of(ids[k])?,
                        weights.get(k).copied().unwrap_or(0.0),
                    ))
                })
                .collect::<Result<_>>()?,
        };
        let mut position = self.position.point(r, at)?;
        if self.skin < 2 {
            position = apply(&self.skeleton.bones[self.rigid_bone(&skin)?], position, 1.0);
        }
        let [u, v, ..] = self.uv.map_or(Ok([0.0; 4]), |uv| uv.floats(r, at))?;
        Ok(SkinnedVertex {
            position,
            uv: [u, v],
            normal: self.normal.map_or(Ok(0), |o| r.u32(at + o))?,
            tangent: self.tangent.map_or(Ok(0), |o| r.u32(at + o))?,
            skin,
        })
    }

    /// `v` written over `template`, and its position as stored.
    fn write(&self, template: &[u8], v: &SkinnedVertex) -> Result<(Vec<u8>, [f32; 3])> {
        let mut raw = template.to_vec();
        let mut position = v.position;
        if self.skin < 2 {
            let bone = self.rigid_bone(&v.skin)?;
            position = apply(&invert(&self.skeleton.bones[bone])?, position, 1.0);
            if self.skin == 1 {
                let mut ids = vec![self.matrix_of(bone)?];
                ids.resize(self.indices[0].count()?, 0);
                self.indices[0].set_ints(&mut raw, &ids)?;
            }
        } else {
            self.write_skin(&mut raw, &v.skin)?;
        }
        self.position.set_floats(&mut raw, &position)?;
        if let Some(uv) = self.uv {
            uv.set_floats(&mut raw, &v.uv)?;
        }
        for (at, packed) in [(self.normal, v.normal), (self.tangent, v.tangent)] {
            if let Some(at) = at {
                raw[at..at + 4].copy_from_slice(&packed.to_le_bytes());
            }
        }
        Ok((raw, position))
    }

    /// A vertex of a shape weighed by two or more bones: its slots in
    /// order, the rest bone 0's at weight 0. More bones than the shape
    /// holds keep only the heaviest (see [`heaviest`]).
    fn write_skin(&self, raw: &mut [u8], skin: &[(String, f32)]) -> Result<()> {
        let skin = heaviest(skin, self.slots()?);
        let mut ids = skin
            .iter()
            .map(|(b, _)| self.matrix_of(self.bone_named(b)?))
            .collect::<Result<Vec<_>>>()?;
        let max = self.weights.first().context("no _w0")?.whole()?;
        let mut weights = quantize(&skin.iter().map(|(_, w)| *w).collect::<Vec<_>>(), max);
        ids.resize(held(&self.indices)?, 0);
        weights.resize(held(&self.weights)?, 0);
        let (mut i, mut w) = (&ids[..], &weights[..]);
        for s in &self.indices {
            let n = s.count()?;
            s.set_ints(raw, &i[..n])?;
            i = &i[n..];
        }
        for s in &self.weights {
            let n = s.count()?;
            s.set_ints(raw, &w[..n])?;
            w = &w[n..];
        }
        Ok(())
    }
}

/// How many values `slots` hold together.
fn held(slots: &[Slot]) -> Result<usize> {
    slots.iter().map(|s| s.count()).sum()
}

/// The `slots` heaviest of `skin`, scaled to weigh what all of it did.
fn heaviest(skin: &[(String, f32)], slots: usize) -> Vec<(String, f32)> {
    if skin.len() <= slots {
        return skin.to_vec();
    }
    let mut kept = skin.to_vec();
    kept.sort_by(|a, b| b.1.total_cmp(&a.1));
    kept.truncate(slots);
    let (all, left): (f32, f32) = (
        skin.iter().map(|s| s.1).sum(),
        kept.iter().map(|s| s.1).sum(),
    );
    if left > 0.0 {
        kept.iter_mut().for_each(|s| s.1 *= all / left);
    }
    kept
}

/// `weights` (0 to 1) as integers out of `max`, each rounded, then the
/// largest moved so they sum to what the weights do, rounded.
fn quantize(weights: &[f32], max: u32) -> Vec<u32> {
    let scale = max as f64;
    let mut out: Vec<u32> = (weights.iter())
        .map(|&w| (w as f64 * scale).round().clamp(0.0, scale) as u32)
        .collect();
    let want = (weights.iter().map(|&w| w as f64).sum::<f64>() * scale).round() as i64;
    let have: i64 = out.iter().map(|&w| w as i64).sum();
    if let Some(top) = (0..out.len()).max_by_key(|&k| out[k]) {
        out[top] = (out[top] as i64 + want - have).clamp(0, max as i64) as u32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantized_weights_keep_their_sum() {
        assert_eq!(quantize(&[1.0 / 3.0; 3], 255), vec![85, 85, 85]);
        // 0.5 + 0.25 + 0.25 rounds 128 + 64 + 64 = 256; the largest gives one back.
        assert_eq!(quantize(&[0.5, 0.25, 0.25], 255), vec![127, 64, 64]);
        // Stored weights come back as they were.
        let stored = [200.0 / 255.0, 40.0 / 255.0, 15.0 / 255.0];
        assert_eq!(quantize(&stored, 255), vec![200, 40, 15]);
    }

    #[test]
    fn the_nearest_vertex_breaks_a_tie_by_its_uvs_then_its_place() {
        let at = |x: f32, y: f32, u: f32| SkinnedVertex {
            position: [x, y, 0.0],
            uv: [u, 0.0],
            normal: 0,
            tangent: 0,
            skin: vec![],
        };
        let own = [
            at(5.0, 0.0, 0.0),
            at(1.0, 0.0, 0.5),
            at(1.0, 0.0, 0.1),
            at(1.0, 0.0, 0.1),
            // Nearer by its x than the ones at 1, but further off.
            at(0.1, 9.0, 0.0),
        ];
        let nearest = Nearest::of(&own);
        assert_eq!(nearest.to(&at(1.0, 0.0, 0.0)), Some(2));
        assert_eq!(nearest.to(&at(0.0, 0.0, 0.6)), Some(1));
        assert_eq!(nearest.to(&at(9.0, 0.0, 0.0)), Some(0));
        assert_eq!(nearest.to(&at(0.0, 8.0, 0.0)), Some(4));
        assert_eq!(Nearest::of(&[]).to(&own[0]), None);
    }

    #[test]
    fn a_skin_past_the_slots_keeps_its_heaviest() {
        let skin: Vec<(String, f32)> = [("a", 0.1), ("b", 0.4), ("c", 0.2), ("d", 0.3)]
            .map(|(n, w)| (n.to_owned(), w))
            .to_vec();
        assert_eq!(heaviest(&skin, 4), skin);
        let kept = heaviest(&skin, 2);
        let names: Vec<&str> = kept.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(names, ["b", "d"]);
        assert!((kept[0].1 - 0.4 / 0.7).abs() < 1e-6 && (kept[1].1 - 0.3 / 0.7).abs() < 1e-6);
    }
}
