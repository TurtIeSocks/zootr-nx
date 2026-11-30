//! A shape's mesh with its skin: each vertex's bones and weights, read and
//! written whatever formats the shape stores them in.
//!
//! Positions are in the model's space both ways. A shape weighed by one
//! bone or none keeps its vertices in that bone's space, so reading moves
//! them out of it and writing moves them back (see [`super::skeleton`]).

use anyhow::{Context, Result, bail, ensure};

use super::codec::{half_at, snorm_at, to_half, unorm_at};
use super::shape::shapes_of;
use super::skeleton::{Skeleton, apply, invert, skeleton};
use super::{
    Buffer, FLOAT2, FLOAT3, HALF2, HALF4, Mesh, Pool, RawLod, SNORM10X3_2, SNORM16X2, UNORM16X2,
    attributes, replace, shape_at,
};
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
    let pool = Pool::read(data)?;
    let meshes = Mesh::all(data, shape_at(data, shape)?)?;
    meshes
        .iter()
        .map(|m| {
            let indices = (0..m.count)
                .map(|i| r.u16(pool.start + m.faces + 2 * i))
                .collect::<Result<Vec<u16>>>()?;
            let count = indices.iter().max().map_or(0, |&i| i as usize + 1);
            let vertices = (m.first..m.first + count)
                .map(|i| s.read(&r, i))
                .collect::<Result<_>>()?;
            Ok(SkinnedLod { vertices, indices })
        })
        .collect()
}

/// `data` with the shape named `shape` drawing `lods` instead, one for
/// each of its levels of detail. Attributes a [`SkinnedVertex`] doesn't
/// carry (colours, a second UV set) are those of the shape's own vertex
/// nearest it, its UVs and then its normal breaking a tie.
pub fn replace_mesh_skinned(data: &[u8], shape: &str, lods: &[SkinnedLod]) -> Result<Vec<u8>> {
    let s = Skinned::find(data, shape)?;
    let own = &skinned_lods(data, shape)?[0].vertices;
    let first = Mesh::all(data, shape_at(data, shape)?)?
        .first()
        .map_or(0, |m| m.first);
    let template = |v: &SkinnedVertex| {
        let gap = |o: &SkinnedVertex| {
            let d =
                |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>();
            let n = |w: &SkinnedVertex| super::unpack(w.normal);
            (
                d(&o.position, &v.position),
                d(&o.uv, &v.uv),
                d(&n(o), &n(v)),
            )
        };
        let i = (0..own.len())
            .min_by(|&a, &b| {
                gap(&own[a])
                    .partial_cmp(&gap(&own[b]))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map_or(0, |i| first + i);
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

/// One attribute of a vertex: where it sits and its format.
#[derive(Clone, Copy, Debug)]
struct Slot {
    offset: usize,
    format: u32,
}

impl Slot {
    /// Its components and each one's bytes.
    fn shape(self) -> Result<(usize, usize)> {
        Ok(match self.format >> 8 {
            0x02 => (1, 1),
            0x09 => (2, 1),
            0x0b => (4, 1),
            0x0a => (1, 2),
            0x12 => (2, 2),
            0x15 => (4, 2),
            other => bail!("a skin attribute in layout {other:#x}"),
        })
    }

    /// Its components as unsigned integers.
    fn read(self, r: &Reader, at: usize) -> Result<Vec<u32>> {
        let (n, width) = self.shape()?;
        (0..n)
            .map(|k| {
                let at = at + self.offset + width * k;
                Ok(match width {
                    1 => r.u8(at)? as u32,
                    _ => r.u16(at)? as u32,
                })
            })
            .collect()
    }

    /// `values` written over its components in `raw`.
    fn write(self, raw: &mut [u8], values: &[u32]) -> Result<()> {
        let (n, width) = self.shape()?;
        ensure!(
            values.len() == n,
            "{} values for {n} components",
            values.len()
        );
        for (k, &v) in values.iter().enumerate() {
            let at = self.offset + width * k;
            match width {
                1 => raw[at] = u8::try_from(v).context("past a byte")?,
                _ => raw[at..at + 2].copy_from_slice(&u16::try_from(v)?.to_le_bytes()),
            }
        }
        Ok(())
    }

    /// The largest value a component holds.
    fn max(self) -> Result<u32> {
        Ok(if self.shape()?.1 == 1 { 0xff } else { 0xffff })
    }
}

/// Where a shape keeps each attribute a [`SkinnedVertex`] carries, its
/// skin, and the skeleton its bones name.
struct Skinned {
    shape: String,
    start: usize,
    stride: usize,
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
    fn find(data: &[u8], shape: &str) -> Result<Self> {
        let info = (shapes_of(data)?.into_iter())
            .find(|s| s.name == shape)
            .with_context(|| format!("no shape {shape}"))?;
        let found = attributes(data, shape)?;
        let slot = |name: &str| {
            found.iter().find(|a| a.name == name).map(|a| Slot {
                offset: a.offset,
                format: a.format,
            })
        };
        // `name` where the shape has it, in one of `formats`.
        let maybe = |name: &str, formats: &[u32]| -> Result<Option<Slot>> {
            let Some(s) = slot(name) else { return Ok(None) };
            ensure!(
                formats.contains(&s.format),
                "{shape}: {name} in format {:#x}",
                s.format
            );
            Ok(Some(s))
        };
        let buffer = Buffer::find(data, shape)?;
        Ok(Self {
            shape: shape.to_owned(),
            start: buffer.start,
            stride: buffer.stride,
            position: maybe("_p0", &[FLOAT3, HALF4])?
                .with_context(|| format!("{shape}: no _p0"))?,
            uv: maybe("_u0", &[UNORM16X2, SNORM16X2, HALF2, FLOAT2])?,
            normal: maybe("_n0", &[SNORM10X3_2])?.map(|s| s.offset),
            tangent: maybe("_t0", &[SNORM10X3_2])?.map(|s| s.offset),
            indices: ["_i0", "_i1"].into_iter().filter_map(slot).collect(),
            weights: ["_w0", "_w1"].into_iter().filter_map(slot).collect(),
            skin: info.skin as usize,
            bone: info.bone,
            skeleton: skeleton(data)?,
        })
    }

    /// How many skin slots each vertex has: as many as the shape's skin
    /// count, up to what its index attributes hold.
    fn slots(&self) -> Result<usize> {
        let held: usize = (self.indices.iter())
            .map(|s| s.shape().map(|(n, _)| n))
            .sum::<Result<_>>()?;
        Ok(self.skin.min(held))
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

    fn read(&self, r: &Reader, i: usize) -> Result<SkinnedVertex> {
        let at = self.start + self.stride * i;
        let mut ids = Vec::new();
        for s in &self.indices {
            ids.extend(s.read(r, at)?);
        }
        let mut weights = Vec::new();
        for s in &self.weights {
            let max = s.max()? as f32;
            weights.extend(s.read(r, at)?.into_iter().map(|w| w as f32 / max));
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
        let mut position = self.read_position(r, at)?;
        if self.skin < 2 {
            position = apply(&self.skeleton.bones[self.rigid_bone(&skin)?], position, 1.0);
        }
        Ok(SkinnedVertex {
            position,
            uv: self.read_uv(r, at)?,
            normal: self.normal.map_or(Ok(0), |o| r.u32(at + o))?,
            tangent: self.tangent.map_or(Ok(0), |o| r.u32(at + o))?,
            skin,
        })
    }

    fn read_position(&self, r: &Reader, at: usize) -> Result<[f32; 3]> {
        let at = at + self.position.offset;
        Ok(match self.position.format {
            FLOAT3 => [r.f32(at)?, r.f32(at + 4)?, r.f32(at + 8)?],
            _ => [half_at(r, at)?, half_at(r, at + 2)?, half_at(r, at + 4)?],
        })
    }

    fn read_uv(&self, r: &Reader, at: usize) -> Result<[f32; 2]> {
        let Some(uv) = self.uv else {
            return Ok([0.0; 2]);
        };
        let at = at + uv.offset;
        Ok(match uv.format {
            FLOAT2 => [r.f32(at)?, r.f32(at + 4)?],
            HALF2 => [half_at(r, at)?, half_at(r, at + 2)?],
            SNORM16X2 => [snorm_at(r, at)?, snorm_at(r, at + 2)?],
            _ => [unorm_at(r, at)?, unorm_at(r, at + 2)?],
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
                ids.resize(self.indices[0].shape()?.0, 0);
                self.indices[0].write(&mut raw, &ids)?;
            }
        } else {
            self.write_skin(&mut raw, &v.skin)?;
        }
        let set = |raw: &mut Vec<u8>, at: usize, bytes: &[u8]| {
            raw[at..at + bytes.len()].copy_from_slice(bytes)
        };
        let p = self.position.offset;
        match self.position.format {
            FLOAT3 => {
                for (k, f) in position.iter().enumerate() {
                    set(&mut raw, p + 4 * k, &f.to_le_bytes());
                }
            }
            _ => {
                for (k, f) in position.iter().enumerate() {
                    set(&mut raw, p + 2 * k, &to_half(*f)?.to_le_bytes());
                }
            }
        }
        if let Some(uv) = self.uv {
            for (k, f) in v.uv.iter().enumerate() {
                let u = uv.offset;
                match uv.format {
                    FLOAT2 => set(&mut raw, u + 4 * k, &f.to_le_bytes()),
                    HALF2 => set(&mut raw, u + 2 * k, &to_half(*f)?.to_le_bytes()),
                    SNORM16X2 => set(
                        &mut raw,
                        u + 2 * k,
                        &((f.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes(),
                    ),
                    _ => set(
                        &mut raw,
                        u + 2 * k,
                        &((f.clamp(0.0, 1.0) * 65535.0).round() as u16).to_le_bytes(),
                    ),
                }
            }
        }
        if let Some(at) = self.normal {
            set(&mut raw, at, &v.normal.to_le_bytes());
        }
        if let Some(at) = self.tangent {
            set(&mut raw, at, &v.tangent.to_le_bytes());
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
        let max = self.weights.first().context("no _w0")?.max()?;
        let mut weights = quantize(&skin.iter().map(|(_, w)| *w).collect::<Vec<_>>(), max);
        let held =
            |s: &[Slot]| -> Result<usize> { s.iter().map(|s| s.shape().map(|(n, _)| n)).sum() };
        ids.resize(held(&self.indices)?, 0);
        weights.resize(held(&self.weights)?, 0);
        let (mut i, mut w) = (&ids[..], &weights[..]);
        for s in &self.indices {
            let n = s.shape()?.0;
            s.write(raw, &i[..n])?;
            i = &i[n..];
        }
        for s in &self.weights {
            let n = s.shape()?.0;
            s.write(raw, &w[..n])?;
            w = &w[n..];
        }
        Ok(())
    }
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

    #[test]
    fn slots_know_their_components() {
        let slot = |format| Slot { offset: 0, format }.shape().unwrap();
        assert_eq!(slot(0xb03), (4, 1));
        assert_eq!(slot(0x1503), (4, 2));
        assert_eq!(slot(0x203), (1, 1));
        let mut raw = vec![0u8; 10];
        let s = Slot {
            offset: 2,
            format: 0x1503,
        };
        s.write(&mut raw, &[1, 2, 300, 4]).unwrap();
        assert_eq!(s.read(&Reader(&raw), 0).unwrap(), vec![1, 2, 300, 4]);
    }
}
