//! Edits to a model file (BFRES v10): vertices edited in place, and a
//! shape's whole mesh replaced by one appended to the memory pool.
//!
//! The children: `codec` packs and unpacks the stored vertex values,
//! `cut` keeps a part of a model, `grow` adds bones, `lone` keeps one clip of
//! an animation archive, `mesh` writes the new meshes, `names` finds shapes
//! and reads the pool's strings, and `relocate` moves the pool, blocks and
//! relocation table when the pool grows or shrinks.

use anyhow::{Context, Result, ensure};

use crate::reader::Reader;

mod anim;
mod codec;
mod cut;
mod grow;
mod lone;
mod mesh;
mod names;
mod paint;
mod relocate;
mod shape;
mod skeleton;
mod skinned;

pub use anim::{AnimParam, bone_visibility, material_anim, set_material_anim};
use codec::{FLOAT3, HALF2, HALF4, SNORM10X3_2, Slot, UNORM16X2};
pub use codec::{pack, unpack};
pub use cut::cut;
pub(crate) use grow::name_slots;
pub use grow::{NewBone, add_bones};
pub use lone::lone_clip;
use mesh::{Mesh, RawLod, replace};
pub use mesh::{bound_shape, hide_shape};
pub use names::shape_names;
pub(crate) use names::{find_magic, name_at};
use names::{shape_at, try_name_at};
pub use paint::{Paint, paint};
use relocate::Pool;
pub use relocate::pointers;
pub(crate) use relocate::put_floats;
pub use shape::{Shape, shapes_of};
pub use skeleton::{
    Affine, Parts, Skeleton, angles, apply, invert, model_vertices, move_smooth_matrix, multiply,
    posed_normals, posed_vertices, repose, set_bone_translation, skeleton,
};
pub use skinned::{SkinnedLod, SkinnedVertex, replace_mesh_skinned, skinned_lods};

/// A shape's name, vertex buffer header, meshes (one per level of
/// detail), bounding boxes and sphere, and how many meshes.
const SHAPE_NAME: usize = 0x08;
const SHAPE_VERTICES: usize = 0x10;
const SHAPE_MESHES: usize = 0x18;
const SHAPE_BOXES: usize = 0x38;
const SHAPE_SPHERE: usize = 0x40;
const SHAPE_MESH_COUNT: usize = 0x5b;
/// A vertex buffer header's attributes, their strides, where its data
/// starts in the pool, how many attributes and buffers, and vertices.
const VERTEX_ATTRIBUTES: usize = 0x08;
const VERTEX_SIZES: usize = 0x30;
const VERTEX_STRIDES: usize = 0x38;
const VERTEX_DATA: usize = 0x48;
const VERTEX_ATTRIBUTE_COUNT: usize = 0x4c;
const VERTEX_BUFFER_COUNT: usize = 0x4d;
const VERTEX_COUNT: usize = 0x50;
/// An attribute record's size.
const ATTRIBUTE_SIZE: usize = 16;
/// The attributes edited, by name and the formats each is read in. A
/// normal and a tangent are kept as stored.
const POSITION: (&str, &[u32]) = ("_p0", &[HALF4, FLOAT3]);
const UV: (&str, &[u32]) = ("_u0", &[UNORM16X2, HALF2]);
const NORMAL: (&str, &[u32]) = ("_n0", &[SNORM10X3_2]);
const TANGENT: (&str, &[u32]) = ("_t0", &[SNORM10X3_2]);

/// One vertex of a shape: where it is, its texture coordinates, and its
/// normal and tangent as stored (10:10:10:2, see [`unpack`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub normal: u32,
    pub tangent: u32,
}

/// The vertices of the shape named `shape`, in its buffer's order.
pub fn vertices(data: &[u8], shape: &str) -> Result<Vec<Vertex>> {
    let layout = Layout::find(data, shape)?;
    (0..layout.count).map(|i| layout.read(data, i)).collect()
}

/// The positions of the shape named `shape`, whatever its other
/// attributes' formats.
pub fn positions(data: &[u8], shape: &str) -> Result<Vec<[f32; 3]>> {
    let r = Reader(data);
    let buffer = Buffer::find(data, shape)?;
    let position = buffer.field(data, POSITION)?;
    (0..buffer.count)
        .map(|i| position.point(&r, buffer.start + buffer.stride * i))
        .collect()
}

/// Scales each point of attribute `name` (`_p0`, or a pivot a shader reads
/// beside it) of the shape of `data` named `shape` by `by`, whatever its
/// other attributes' formats. A half-float point's fourth value stays.
pub fn scale_points(data: &mut [u8], shape: &str, name: &str, by: f32) -> Result<()> {
    let buffer = Buffer::find(data, shape)?;
    let position = buffer.field(data, (name, POSITION.1))?;
    for i in 0..buffer.count {
        let at = buffer.start + buffer.stride * i;
        let point = position.point(&Reader(data), at)?.map(|c| c * by);
        position.set_floats(&mut data[at..], &point)?;
    }
    Ok(())
}

/// One attribute record of a vertex buffer header, at its offset. Its
/// fields are read on demand, so a search reads only the records up to
/// its match.
#[derive(Clone, Copy)]
struct AttrRecord(usize);

impl AttrRecord {
    /// Its name, `None` when its pointer leads to no pool string.
    fn name(self, data: &[u8]) -> Result<Option<&[u8]>> {
        try_name_at(data, self.0)
    }

    /// Where it sits in each vertex, and its format.
    fn slot(self, data: &[u8]) -> Result<Slot> {
        let r = Reader(data);
        Ok(Slot {
            format: r.u32(self.0 + 8)?,
            offset: r.u16(self.0 + 12)? as usize,
        })
    }

    /// Which buffer holds it.
    fn buffer(self, data: &[u8]) -> Result<usize> {
        Ok(Reader(data).u16(self.0 + 14)? as usize)
    }
}

/// Every attribute record of the vertex buffer header at `v`.
fn attr_records(data: &[u8], v: usize) -> Result<impl Iterator<Item = AttrRecord>> {
    let r = Reader(data);
    let attributes = r.ptr(v + VERTEX_ATTRIBUTES)?;
    let count = r.u8(v + VERTEX_ATTRIBUTE_COUNT)? as usize;
    Ok((0..count).map(move |i| AttrRecord(attributes + ATTRIBUTE_SIZE * i)))
}

/// Every vertex's value of attribute `name` (`_p0`, `_u0`, `_n0`) in the
/// shape named `shape`, whichever of its buffers holds it, as up to four
/// floats (missing ones 0). Reads the formats the game's models use for
/// them: floats, halves, 16-bit unorms and snorms, 10:10:10:2 snorms and
/// 8-bit unorms.
pub fn attribute(data: &[u8], shape: &str, name: &str) -> Result<Vec<[f32; 4]>> {
    let r = Reader(data);
    let at = shape_at(data, shape)?;
    let pool = Pool::read(data)?;
    let v = r.ptr(at + SHAPE_VERTICES)?;
    let count = r.offset(v + VERTEX_COUNT)?;
    // An unreadable name reads as no name here, so the error lists the rest.
    let named = |a: AttrRecord| name_at(data, a.0).unwrap_or_default();
    let all: Vec<_> = attr_records(data, v)?.collect();
    let found = all.iter().find(|&&a| named(a) == name.as_bytes());
    let a = *found.with_context(|| {
        let names: Vec<_> = (all.iter())
            .map(|&a| String::from_utf8_lossy(named(a)))
            .collect();
        format!("{shape}: no {name}, only {}", names.join(" "))
    })?;
    let (slot, buffer) = (a.slot(data)?, a.buffer(data)?);
    // Each buffer follows the one before it in the pool, aligned.
    let (sizes, strides) = (r.ptr(v + VERTEX_SIZES)?, r.ptr(v + VERTEX_STRIDES)?);
    let mut start = pool.start + r.offset(v + VERTEX_DATA)?;
    for k in 0..buffer {
        start = (start + r.offset(sizes + 16 * k)?).next_multiple_of(8);
    }
    let stride = r.offset(strides + 16 * buffer)?;
    (0..count)
        .map(|i| slot.floats(&r, start + stride * i))
        .collect::<Result<_>>()
        .with_context(|| format!("{shape}: {name}"))
}

/// The finest level of detail's triangles of the shape named `shape`, as
/// indices into its vertices.
pub fn triangles(data: &[u8], shape: &str) -> Result<Vec<usize>> {
    level_triangles(data, shape, 0)
}

/// The triangles of the shape named `shape` at its level of detail
/// `level`, 0 the finest, or at its coarsest when it has no such level.
/// Refused for a shape in several submeshes: derive outlines such a lava or
/// water by its box, and reading them here moves what it derives.
pub fn level_triangles(data: &[u8], shape: &str, level: usize) -> Result<Vec<usize>> {
    let meshes = Mesh::all(data, shape_at(data, shape)?)?;
    ensure!(
        meshes.iter().all(|m| m.submeshes == 1),
        "{shape}: a mesh in several submeshes"
    );
    corners(data, shape, &meshes, level)
}

/// [`level_triangles`], of a shape in several submeshes too: what's drawn,
/// for a caller derive takes nothing from.
pub fn drawn_triangles(data: &[u8], shape: &str, level: usize) -> Result<Vec<usize>> {
    corners(
        data,
        shape,
        &Mesh::all(data, shape_at(data, shape)?)?,
        level,
    )
}

/// The triangles of `shape`'s mesh at `level` among `meshes`, or its
/// coarsest's.
fn corners(data: &[u8], shape: &str, meshes: &[Mesh], level: usize) -> Result<Vec<usize>> {
    let m = (meshes.get(level).or(meshes.last())).with_context(|| format!("{shape}: no mesh"))?;
    let indices = m.indices(data, &Pool::read(data)?)?;
    Ok(indices.iter().map(|&i| m.first + i as usize).collect())
}

/// One attribute of a shape's vertices: its name (`_p0`, `_u1`, `_i0`),
/// format, where it sits in each vertex, and whether its bytes differ
/// between vertices.
#[derive(Clone, Debug, PartialEq)]
pub struct Attribute {
    pub name: String,
    pub format: u32,
    pub offset: usize,
    pub varies: bool,
}

/// The attributes of the shape named `shape`, in its buffer's order.
pub fn attributes(data: &[u8], shape: &str) -> Result<Vec<Attribute>> {
    let buffer = Buffer::find(data, shape)?;
    let mut found: Vec<Attribute> = (buffer.slots(data)?.into_iter())
        .map(|(name, slot)| Attribute {
            name: String::from_utf8_lossy(name).into(),
            format: slot.format,
            offset: slot.offset,
            varies: false,
        })
        .collect();
    let ends: Vec<usize> = (found.iter().skip(1).map(|a| a.offset))
        .chain([buffer.stride])
        .collect();
    let vertex = |i: usize| &data[buffer.start + buffer.stride * i..][..buffer.stride];
    for (a, end) in found.iter_mut().zip(ends) {
        let bytes = |i| &vertex(i)[a.offset..end];
        a.varies = (1..buffer.count).any(|i| bytes(i) != bytes(0));
    }
    Ok(found)
}

/// Each vertex's bone, its `_i0` bytes read little-endian, in its
/// buffer's order: a rigid shape's parts each follow one.
pub fn bones(data: &[u8], shape: &str) -> Result<Vec<u32>> {
    Ok(raw_of(data, shape, "_i0")?
        .into_iter()
        .map(u32::from_le_bytes)
        .collect())
}

/// Each vertex's skin weights, its `_w0` bytes, in its buffer's order: the
/// share of each bone `_i0` names, out of 255.
pub fn weights(data: &[u8], shape: &str) -> Result<Vec<[u8; 4]>> {
    raw_of(data, shape, "_w0")
}

/// Each vertex's skin attribute `name` (`_i0`, `_w1`): up to four bytes
/// or 16-bit values, as its format holds, the rest 0, and the largest one
/// can be (a weight's whole).
pub(super) fn skin_of(data: &[u8], shape: &str, name: &str) -> Result<(Vec<[u32; 4]>, u32)> {
    let buffer = Buffer::find(data, shape)?;
    let slot = (buffer.slot(data, name)?).with_context(|| format!("{shape}: no {name}"))?;
    let r = Reader(data);
    let each = (0..buffer.count)
        .map(|i| slot.ints(&r, buffer.start + buffer.stride * i))
        .collect::<Result<_>>();
    let named = || format!("{shape}: {name}");
    Ok((each.with_context(named)?, slot.whole().with_context(named)?))
}

/// Each vertex's first four bytes of attribute `name`, fewer where the
/// next attribute starts sooner, the rest 0.
pub(super) fn raw_of(data: &[u8], shape: &str, name: &str) -> Result<Vec<[u8; 4]>> {
    let buffer = Buffer::find(data, shape)?;
    let found = buffer.slots(data)?;
    let at = (found.iter())
        .position(|(n, _)| *n == name.as_bytes())
        .with_context(|| format!("{shape}: no {name}"))?;
    let start = found[at].1.offset;
    let end = (found.get(at + 1))
        .map_or(buffer.stride, |(_, slot)| slot.offset)
        .min(start + 4);
    Ok((0..buffer.count)
        .map(|i| {
            let mut out = [0; 4];
            let from = buffer.start + buffer.stride * i + start;
            out[..end - start].copy_from_slice(&data[from..from + end - start]);
            out
        })
        .collect())
}

/// One level of detail of a shape: its vertices, and its triangles as
/// indices into them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lod {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

impl Lod {
    /// The lowest and the highest corner of its vertices.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        crate::vec3::bounds(self.vertices.iter().map(|v| v.position))
    }
}

/// The levels of detail of the shape named `shape`, finest first.
pub fn lods(data: &[u8], shape: &str) -> Result<Vec<Lod>> {
    let layout = Layout::find(data, shape)?;
    let levels = levels(data, shape, |i| layout.read(data, i))?;
    Ok((levels.into_iter())
        .map(|(vertices, indices)| Lod { vertices, indices })
        .collect())
}

/// Each level of detail of the shape named `shape`, finest first: the
/// vertices its triangles take, each as `read` reads it by its place in
/// the buffer, and those triangles as indices into them.
fn levels<V>(
    data: &[u8],
    shape: &str,
    read: impl Fn(usize) -> Result<V>,
) -> Result<Vec<(Vec<V>, Vec<u16>)>> {
    let pool = Pool::read(data)?;
    (Mesh::all(data, shape_at(data, shape)?)?.iter())
        .map(|m| {
            let indices = m.indices(data, &pool)?;
            let count = indices.iter().max().map_or(0, |&i| i as usize + 1);
            let vertices = (m.first..m.first + count).map(&read);
            Ok((vertices.collect::<Result<_>>()?, indices))
        })
        .collect()
}

/// `data` with the shape named `shape` drawing `lods` instead, one for
/// each of its levels of detail. The new buffers are appended to the
/// memory pool, so the header keeps its offsets; what follows the pool
/// moves down, and every pointer to it with it. A new vertex's attributes
/// beyond [`Vertex`]'s (its bone) are the shape's, which every vertex
/// must share.
pub fn replace_mesh(data: &[u8], shape: &str, lods: &[Lod]) -> Result<Vec<u8>> {
    let layout = Layout::find(data, shape)?;
    let template = layout.template(data)?;
    replace(data, shape, &layout.raw(lods, |_, _| Ok(template.clone()))?)
}

/// [`replace_mesh`] for a shape whose vertices don't all share their other
/// attributes (several parts, each on its own bone): new vertex `j` of
/// level `i` takes every attribute beyond [`Vertex`]'s from the shape's
/// vertex `like[i][j]`, counted through its whole buffer.
pub fn replace_mesh_like(
    data: &[u8],
    shape: &str,
    lods: &[Lod],
    like: &[Vec<usize>],
) -> Result<Vec<u8>> {
    let layout = Layout::find(data, shape)?;
    ensure!(
        like.len() == lods.len()
            && like
                .iter()
                .zip(lods)
                .all(|(l, lod)| l.len() == lod.vertices.len()),
        "{shape}: a like for each new vertex"
    );
    let raw = layout.raw(lods, |i, j| {
        let k = like[i][j];
        ensure!(k < layout.count, "{shape}: no vertex {k}");
        Ok(data[layout.start + layout.stride * k..][..layout.stride].to_vec())
    })?;
    replace(data, shape, &raw)
}

/// Where a shape's vertices are, and how to find each attribute.
struct Buffer<'a> {
    shape: &'a str,
    start: usize,
    stride: usize,
    count: usize,
    /// The vertex buffer header.
    vertex: usize,
}

impl<'a> Buffer<'a> {
    fn find(data: &[u8], shape: &'a str) -> Result<Self> {
        let r = Reader(data);
        let at = shape_at(data, shape)?;
        let pool = Pool::read(data)?;
        let v = r.ptr(at + SHAPE_VERTICES)?;
        ensure!(
            r.u8(v + VERTEX_BUFFER_COUNT)? == 1,
            "{shape}: not one vertex buffer"
        );
        let buffer = Self {
            shape,
            start: pool.start + r.offset(v + VERTEX_DATA)?,
            stride: r.offset(r.ptr(v + VERTEX_STRIDES)?)?,
            count: r.offset(v + VERTEX_COUNT)?,
            vertex: v,
        };
        ensure!(
            buffer.start + buffer.stride * buffer.count <= (pool.start + pool.size).min(data.len()),
            "{shape}: vertices past the pool"
        );
        for a in attr_records(data, v)? {
            let slot = a.slot(data)?;
            ensure!(
                slot.offset + slot.width() <= buffer.stride,
                "{shape}: an attribute at {} past its vertex",
                slot.offset
            );
        }
        Ok(buffer)
    }

    /// Every attribute by name, in the order they sit in a vertex.
    fn slots<'d>(&self, data: &'d [u8]) -> Result<Vec<(&'d [u8], Slot)>> {
        let mut found = attr_records(data, self.vertex)?
            .map(|a| {
                let name = a.name(data)?.context("an attribute with no name")?;
                Ok((name, a.slot(data)?))
            })
            .collect::<Result<Vec<_>>>()?;
        found.sort_by_key(|(_, slot)| slot.offset);
        Ok(found)
    }

    /// Attribute `name`, where the shape has it.
    fn slot(&self, data: &[u8], name: &str) -> Result<Option<Slot>> {
        for a in attr_records(data, self.vertex)? {
            if a.name(data)? == Some(name.as_bytes()) {
                return a.slot(data).map(Some);
            }
        }
        Ok(None)
    }

    /// Attribute `name`, where the shape has it, in one of `formats`.
    fn maybe(&self, data: &[u8], (name, formats): (&str, &[u32])) -> Result<Option<Slot>> {
        let found = self.slot(data, name)?;
        if let Some(Slot { format, .. }) = found {
            ensure!(
                formats.contains(&format),
                "{}: {name} in format {format:#x}",
                self.shape
            );
        }
        Ok(found)
    }

    /// [`Self::maybe`], an error where the shape has no such attribute.
    fn field(&self, data: &[u8], attribute: (&str, &[u32])) -> Result<Slot> {
        (self.maybe(data, attribute)?)
            .with_context(|| format!("{}: no {}", self.shape, attribute.0))
    }
}

/// Where a shape's vertices and each edited attribute are.
struct Layout {
    start: usize,
    stride: usize,
    count: usize,
    position: Slot,
    uv: Slot,
    normal: usize,
    tangent: usize,
}

impl Layout {
    fn find(data: &[u8], shape: &str) -> Result<Self> {
        let buffer = Buffer::find(data, shape)?;
        Ok(Self {
            start: buffer.start,
            stride: buffer.stride,
            count: buffer.count,
            position: buffer.field(data, POSITION)?,
            uv: buffer.field(data, UV)?,
            normal: buffer.field(data, NORMAL)?.offset,
            tangent: buffer.field(data, TANGENT)?.offset,
        })
    }

    fn read(&self, data: &[u8], i: usize) -> Result<Vertex> {
        let r = Reader(data);
        let at = self.start + self.stride * i;
        let [u, v, ..] = self.uv.floats(&r, at)?;
        Ok(Vertex {
            position: self.position.point(&r, at)?,
            uv: [u, v],
            normal: r.u32(at + self.normal)?,
            tangent: r.u32(at + self.tangent)?,
        })
    }

    /// The bytes every vertex shares outside the edited attributes, as one
    /// vertex: what a new vertex starts from.
    fn template(&self, data: &[u8]) -> Result<Vec<u8>> {
        let edited = [
            (
                self.position.offset,
                if self.position.format == FLOAT3 {
                    12
                } else {
                    6
                },
            ),
            (self.uv.offset, 4),
            (self.normal, 4),
            (self.tangent, 4),
        ];
        let shared = |raw: &[u8]| -> Vec<u8> {
            let mut raw = raw.to_vec();
            for (offset, len) in edited {
                raw[offset..offset + len].fill(0);
            }
            raw
        };
        let vertex =
            |i: usize| data.get(self.start + self.stride * i..self.start + self.stride * (i + 1));
        let first = vertex(0).context("no vertices")?;
        let want = shared(first);
        for i in 1..self.count {
            ensure!(
                shared(vertex(i).context("past the end")?) == want,
                "vertex {i} differs from the first outside the edited attributes"
            );
        }
        Ok(first.to_vec())
    }

    /// `lods` as written: new vertex `j` of level `i` starts from
    /// `rest(i, j)`, its edited attributes then written over it.
    fn raw(
        &self,
        lods: &[Lod],
        rest: impl Fn(usize, usize) -> Result<Vec<u8>>,
    ) -> Result<Vec<RawLod>> {
        (lods.iter().enumerate())
            .map(|(i, lod)| {
                let vertices = (lod.vertices.iter().enumerate())
                    .map(|(j, v)| {
                        let mut raw = rest(i, j)?;
                        self.write(&mut raw, v)?;
                        Ok(raw)
                    })
                    .collect::<Result<_>>()?;
                Ok(RawLod {
                    vertices,
                    positions: lod.vertices.iter().map(|v| v.position).collect(),
                    indices: lod.indices.clone(),
                })
            })
            .collect()
    }

    /// `v`'s edited attributes written over those of the vertex `raw`.
    fn write(&self, raw: &mut [u8], v: &Vertex) -> Result<()> {
        self.position.set_floats(raw, &v.position)?;
        self.uv.set_floats(raw, &v.uv)?;
        for (at, packed) in [(self.normal, v.normal), (self.tangent, v.tangent)] {
            raw[at..at + 4].copy_from_slice(&packed.to_le_bytes());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model of one shape `s` hung on bone `bone`, its one bone and
    /// rigid matrix `matrix`, and two vertices of 16 bytes holding `_p0` at
    /// `offset`, in a pool of `pool` bytes.
    fn model(offset: u16, bone: u16, matrix: u16, pool: u32) -> Vec<u8> {
        let mut data = vec![0; 0x240];
        let mut put = |at: usize, v: &[u8]| data[at..at + v.len()].copy_from_slice(v);
        let (shape, name, attribute, stride) = (0x10, 0xc0, 0x110, 0xd0);
        let (info, vertex, skeleton, bones, list) = (0x100u64, 0x120, 0x180, 0x1c0, 0x218);
        put(shape, b"FSHP");
        put(shape + SHAPE_NAME, &(name as u64).to_le_bytes());
        put(shape + SHAPE_VERTICES, &(vertex as u64).to_le_bytes());
        put(shape + 0x54, &bone.to_le_bytes());
        put(name, b"\x01\0s");
        put(0xc8, b"\x03\0_p0");
        put(stride, &16u32.to_le_bytes());
        put(0xb0, &info.to_le_bytes());
        put(info as usize + 4, &pool.to_le_bytes());
        put(info as usize + 8, &0x220u64.to_le_bytes());
        put(attribute, &0xc8u64.to_le_bytes());
        put(attribute + 8, &FLOAT3.to_le_bytes());
        put(attribute + 12, &offset.to_le_bytes());
        put(
            vertex + VERTEX_ATTRIBUTES,
            &(attribute as u64).to_le_bytes(),
        );
        put(vertex + VERTEX_STRIDES, &(stride as u64).to_le_bytes());
        put(vertex + VERTEX_ATTRIBUTE_COUNT, &[1, 1]);
        put(vertex + VERTEX_COUNT, &2u32.to_le_bytes());
        // The skeleton: its bones and matrix list, and one of each.
        put(skeleton, b"FSKL");
        put(skeleton + 0x10, &(bones as u64).to_le_bytes());
        put(skeleton + 0x18, &(list as u64).to_le_bytes());
        put(skeleton + 0x38, &1u16.to_le_bytes());
        put(skeleton + 0x3c, &1u16.to_le_bytes());
        put(bones, &(name as u64).to_le_bytes());
        put(bones + 0x22, &[0xff; 4]);
        put(list, &matrix.to_le_bytes());
        data
    }

    #[test]
    fn refuses_what_a_model_points_past() {
        let good = model(4, 0, 0, 0x20);
        assert_eq!(attributes(&good, "s").unwrap()[0].offset, 4);
        assert!(skinned_lods(&good, "s").unwrap().is_empty());
        // `_p0` runs past the vertex.
        assert!(attributes(&model(8, 0, 0, 0x20), "s").is_err());
        assert!(attributes(&model(20, 0, 0, 0x20), "s").is_err());
        // The pool runs past the file.
        assert!(Pool::read(&model(4, 0, 0, 0x40)).is_err());
        // The shape hangs from a bone the skeleton lacks, and a matrix
        // stands for one.
        assert!(skinned_lods(&model(4, 9, 0, 0x20), "s").is_err());
        assert!(skeleton(&model(4, 0, 9, 0x20)).is_err());
    }

    /// A name pointer past the file, on the shape and on the bone.
    #[test]
    fn a_name_past_the_end_is_no_empty_name() {
        let mut data = model(4, 0, 0, 0x20);
        data[0x10 + SHAPE_NAME..][..8].copy_from_slice(&0xffffu64.to_le_bytes());
        assert_eq!(shapes_of(&data).unwrap(), []);
        assert_eq!(shape_names(&data), [""; 0]);
        data[0x1c0..][..8].copy_from_slice(&0xffffu64.to_le_bytes());
        assert!(skeleton(&data).is_err());
    }

    #[test]
    fn an_attribute_search_reads_records_up_to_its_match() {
        // A vertex buffer header at 0 with two records, the second past
        // the end: the first, `_p0`, is found; any other name hits the
        // unreadable second and says so.
        let mut data = vec![0; 0x70];
        data[VERTEX_ATTRIBUTES..][..8].copy_from_slice(&0x60u64.to_le_bytes());
        data[VERTEX_ATTRIBUTE_COUNT] = 2;
        data[0x58..0x5d].copy_from_slice(b"\x03\0_p0");
        data[0x60..0x68].copy_from_slice(&0x58u64.to_le_bytes());
        data[0x68..0x6c].copy_from_slice(&FLOAT3.to_le_bytes());
        data[0x6c] = 4;
        let buffer = Buffer {
            shape: "s",
            start: 0,
            stride: 0,
            count: 0,
            vertex: 0,
        };
        assert_eq!(buffer.field(&data, ("_p0", &[FLOAT3])).unwrap().offset, 4);
        let err = buffer.field(&data, ("_n0", &[FLOAT3])).unwrap_err();
        assert!(err.to_string().contains("past the end"), "{err}");
    }
}
