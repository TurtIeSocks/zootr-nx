//! Edits to a model file (BFRES v10): vertices edited in place, and a
//! shape's whole mesh replaced by one appended to the memory pool.
//!
//! The children: `codec` packs and unpacks the stored vertex values,
//! `names` finds shapes and reads the pool's strings, and `relocate`
//! moves the pool, blocks and relocation table when the pool grows.

use anyhow::{Context, Result, ensure};

use crate::reader::Reader;
use crate::vec3::{dot, sub};

mod anim;
mod codec;
mod names;
mod relocate;
mod shape;
mod skeleton;
mod skinned;

pub use anim::{AnimParam, bone_visibility, material_anim};
use codec::{FLOAT3, HALF2, HALF4, SNORM10X3_2, Slot, UNORM16X2};
pub use codec::{pack, unpack};
pub use names::shape_names;
pub(crate) use names::{find_magic, name_at};
use names::{shape_at, try_name_at};
pub use relocate::pointers;
use relocate::{Pool, grow_blocks, pad, put, put_floats, relocate};
pub use shape::{Shape, shapes_of};
pub use skeleton::{
    Affine, Parts, Skeleton, angles, invert, model_vertices, move_smooth_matrix, multiply,
    posed_vertices, repose, set_bone_translation, skeleton,
};
pub use skinned::{SkinnedLod, SkinnedVertex, replace_mesh_skinned, skinned_lods};

/// Where the header keeps the file's size (u32).
const FILE_SIZE: usize = 0x1c;
/// The pool's size stays a multiple of this, and each buffer in it starts
/// on a multiple of the smaller.
const POOL_ALIGN: usize = 0x1000;
const BUFFER_ALIGN: usize = 0x100;
/// A shape's name, vertex buffer header, meshes (one per level of
/// detail), bounding boxes and sphere, and how many meshes.
const SHAPE_NAME: usize = 0x08;
const SHAPE_VERTICES: usize = 0x10;
const SHAPE_MESHES: usize = 0x18;
const SHAPE_BOXES: usize = 0x38;
const SHAPE_SPHERE: usize = 0x40;
const SHAPE_MESH_COUNT: usize = 0x5b;
/// A mesh: its submeshes, its index buffer's size, where its indices
/// start in the pool, their format and count, the vertex they count from,
/// and how many submeshes.
const MESH_SIZE: usize = 0x38;
const MESH_SUBMESHES: usize = 0x00;
const MESH_BUFFER_SIZE: usize = 0x18;
const MESH_FACES: usize = 0x20;
const MESH_FORMAT: usize = 0x28;
const MESH_COUNT: usize = 0x2c;
const MESH_FIRST: usize = 0x30;
const MESH_SUBMESH_COUNT: usize = 0x34;
const U16_INDICES: u32 = 1;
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

/// `data` with each point of attribute `name` (`_p0`, or a pivot a
/// shader reads beside it) of the shape named `shape` times `by`,
/// whatever its other attributes' formats. A half-float point's fourth
/// value stays.
pub fn scale_points(data: &[u8], shape: &str, name: &str, by: f32) -> Result<Vec<u8>> {
    let r = Reader(data);
    let buffer = Buffer::find(data, shape)?;
    let position = buffer.field(data, (name, POSITION.1))?;
    let mut out = data.to_vec();
    for i in 0..buffer.count {
        let at = buffer.start + buffer.stride * i;
        let point = position.point(&r, at)?.map(|c| c * by);
        position.set_floats(&mut out[at..], &point)?;
    }
    Ok(out)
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
    let pool = Pool::read(data)?;
    let meshes = Mesh::all(data, shape_at(data, shape)?)?;
    ensure!(
        meshes.iter().all(|m| m.submeshes == 1),
        "{shape}: a mesh in several submeshes"
    );
    let m = (meshes.get(level).or(meshes.last())).with_context(|| format!("{shape}: no mesh"))?;
    let indices = m.indices(data, &pool)?;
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

/// One level of detail as written: each vertex's bytes, its position
/// (for the bounds) and the triangles.
struct RawLod {
    vertices: Vec<Vec<u8>>,
    positions: Vec<[f32; 3]>,
    indices: Vec<u16>,
}

/// `data` with the shape named `shape` drawing `lods`, one for each of
/// its levels of detail, every vertex `stride` bytes as its buffer has it.
fn replace(data: &[u8], shape: &str, lods: &[RawLod]) -> Result<Vec<u8>> {
    let r = Reader(data);
    let at = shape_at(data, shape)?;
    let meshes = Mesh::all(data, at)?;
    ensure!(
        meshes.len() == lods.len(),
        "{shape}: {} levels of detail, not {}",
        meshes.len(),
        lods.len()
    );
    let positions: Vec<[f32; 3]> = lods.iter().flat_map(|l| l.positions.clone()).collect();
    let bounds = Bounds::of(&positions).with_context(|| format!("{shape}: no vertices"))?;
    let stride = Buffer::find(data, shape)?.stride;
    ensure!(
        lods.iter()
            .flat_map(|l| &l.vertices)
            .all(|v| v.len() == stride),
        "{shape}: a vertex not {stride} bytes"
    );
    let Pool { info, start, size } = Pool::read(data)?;
    let end = start + size;

    let mut added = Vec::new();
    let mut faces = Vec::new();
    for lod in lods {
        ensure!(
            lod.vertices.len() <= 1 << 16,
            "{shape}: too many vertices for u16 indices"
        );
        ensure!(
            lod.indices
                .iter()
                .all(|&i| (i as usize) < lod.vertices.len()),
            "{shape}: an index past its vertices"
        );
        pad(&mut added, BUFFER_ALIGN);
        faces.push(size + added.len());
        added.extend(lod.indices.iter().flat_map(|i| i.to_le_bytes()));
    }
    pad(&mut added, BUFFER_ALIGN);
    let vertex_data = size + added.len();
    for lod in lods {
        for raw in &lod.vertices {
            added.extend(raw);
        }
    }
    pad(&mut added, POOL_ALIGN);
    let growth = added.len();

    let mut out = Vec::with_capacity(data.len() + growth);
    out.extend_from_slice(&data[..end]);
    out.extend(added);
    out.extend_from_slice(&data[end..]);
    put(&mut out, info + 4, size + growth)?;
    let len = out.len();
    put(&mut out, FILE_SIZE, len)?;
    relocate(&mut out, end, growth)?;
    grow_blocks(&mut out, end, growth)?;

    let v = r.ptr(at + SHAPE_VERTICES)?;
    put(&mut out, v + VERTEX_DATA, vertex_data)?;
    put(&mut out, v + VERTEX_COUNT, positions.len())?;
    put(&mut out, r.ptr(v + VERTEX_SIZES)?, positions.len() * stride)?;
    let mut first = 0;
    for ((mesh, lod), faces) in meshes.iter().zip(lods).zip(faces) {
        let count = lod.indices.len();
        put(&mut out, mesh.at + MESH_FACES, faces)?;
        put(&mut out, mesh.at + MESH_COUNT, count)?;
        put(&mut out, mesh.at + MESH_FIRST, first)?;
        put(&mut out, r.ptr(mesh.at + MESH_BUFFER_SIZE)?, 2 * count)?;
        // Its first submesh draws it all: the byte of the indices it starts
        // at, and how many. The rest are empty, after it.
        let submeshes = r.ptr(mesh.at + MESH_SUBMESHES)?;
        for j in 0..mesh.submeshes {
            let (start, count) = if j == 0 { (0, count) } else { (2 * count, 0) };
            put(&mut out, submeshes + 8 * j, start)?;
            put(&mut out, submeshes + 8 * j + 4, count)?;
        }
        first += lod.vertices.len();
    }
    let boxes = meshes.iter().map(|m| 1 + m.submeshes).sum();
    bounds.write(&mut out, data, at, boxes)?;
    Ok(out)
}

/// One mesh header of a shape, as read.
struct Mesh {
    at: usize,
    faces: usize,
    count: usize,
    first: usize,
    /// The parts its triangles are split into, each culled by a box of its
    /// own.
    submeshes: usize,
}

impl Mesh {
    /// A shape's meshes, each of u16 indices.
    fn all(data: &[u8], shape: usize) -> Result<Vec<Self>> {
        let r = Reader(data);
        let meshes = r.ptr(shape + SHAPE_MESHES)?;
        (0..r.u8(shape + SHAPE_MESH_COUNT)? as usize)
            .map(|i| {
                let at = meshes + MESH_SIZE * i;
                ensure!(
                    r.u32(at + MESH_FORMAT)? == U16_INDICES,
                    "mesh {i}: not u16 indices"
                );
                let submeshes = r.u16(at + MESH_SUBMESH_COUNT)?;
                ensure!(submeshes > 0, "mesh {i}: no submeshes");
                Ok(Self {
                    at,
                    faces: r.offset(at + MESH_FACES)?,
                    count: r.offset(at + MESH_COUNT)?,
                    first: r.offset(at + MESH_FIRST)?,
                    submeshes: submeshes.into(),
                })
            })
            .collect()
    }

    /// Its triangles, as indices counted from its first vertex.
    fn indices(&self, data: &[u8], pool: &Pool) -> Result<Vec<u16>> {
        let r = Reader(data);
        (0..self.count)
            .map(|i| r.u16(pool.start + self.faces + 2 * i))
            .collect()
    }
}

/// A box and a sphere holding every vertex of a shape.
#[derive(Debug, PartialEq)]
struct Bounds {
    centre: [f32; 3],
    extent: [f32; 3],
    radius: f32,
}

impl Bounds {
    /// `None` without a vertex to hold.
    fn of(positions: &[[f32; 3]]) -> Option<Self> {
        let first = *positions.first()?;
        let (mut lo, mut hi) = (first, first);
        for p in positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let centre: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0);
        let extent: [f32; 3] = std::array::from_fn(|k| (hi[k] - lo[k]) / 2.0);
        let radius = positions
            .iter()
            .map(|&p| {
                let out = sub(p, centre);
                dot(out, out).sqrt()
            })
            .fold(0.0, f32::max);
        Some(Self {
            centre,
            extent,
            radius,
        })
    }

    /// The `count` bounding boxes of the shape at `shape` (each of its
    /// meshes' and of their submeshes') and its sphere set to these, so the
    /// game never culls a part of it.
    fn write(&self, out: &mut [u8], data: &[u8], shape: usize, count: usize) -> Result<()> {
        let r = Reader(data);
        let boxes = r.ptr(shape + SHAPE_BOXES)?;
        let box_ = [self.centre, self.extent].concat();
        for i in 0..count {
            put_floats(out, boxes + 24 * i, &box_);
        }
        let sphere = r.ptr(shape + SHAPE_SPHERE)?;
        let [x, y, z] = self.centre;
        put_floats(out, sphere, &[x, y, z, self.radius]);
        Ok(())
    }
}

/// `data` with the shape named `shape` drawing nothing: every mesh and
/// submesh of it zero indices long. Its vertices and bones stay.
pub fn hide_shape(data: &[u8], shape: &str) -> Result<Vec<u8>> {
    let r = Reader(data);
    let at = shape_at(data, shape)?;
    let mut out = data.to_vec();
    let meshes = r.ptr(at + SHAPE_MESHES)?;
    for i in 0..r.u8(at + SHAPE_MESH_COUNT)? as usize {
        let m = meshes + MESH_SIZE * i;
        put(&mut out, m + MESH_COUNT, 0)?;
        let sub = r.ptr(m + MESH_SUBMESHES)?;
        for j in 0..r.u16(m + MESH_SUBMESH_COUNT)? as usize {
            // Its start too: the game draws neighbours as one run, from the
            // first one's start to the last one's end.
            put(&mut out, sub + 8 * j, 0)?;
            put(&mut out, sub + 8 * j + 4, 0)?;
        }
    }
    Ok(out)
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

    #[test]
    fn bounds_hold_every_vertex_and_need_one() {
        assert_eq!(Bounds::of(&[]), None);
        assert_eq!(
            Bounds::of(&[[0.0, -2.0, 1.0], [4.0, 2.0, 1.0]]),
            Some(Bounds {
                centre: [2.0, 0.0, 1.0],
                extent: [2.0, 2.0, 0.0],
                radius: 8f32.sqrt(),
            })
        );
    }

    /// Where [`split`] keeps its shape's submeshes (three of the first
    /// level's, two of the second's), boxes and sphere.
    const SPLIT_SUBMESHES: usize = 0x260;
    const SPLIT_BOXES: usize = 0x2b0;
    const SPLIT_SPHERE: usize = 0x358;

    /// A model of one shape, `S`, of one triangle at two levels of detail,
    /// each split into submeshes the game culls apart, its texture
    /// coordinates in halves.
    fn split() -> Vec<u8> {
        let mut d = vec![0u8; 0x510];
        let ptr = |d: &mut [u8], at: usize, to: usize| {
            d[at..at + 8].copy_from_slice(&(to as u64).to_le_bytes());
        };
        let (shape, vertex, attributes, meshes) = (0xd0, 0x130, 0x190, 0x1f0);
        let (sizes, strides, index_sizes, names) = (0x1d0, 0x1e0, 0x290, 0x370);
        let (pool, table) = (0x400, 0x500);
        for (at, value) in [
            (0x18, table),
            (FILE_SIZE, 0x510),
            (0xc4, table - pool),
            (sizes, 3 * 24),
            (strides, 24),
            (vertex + VERTEX_COUNT, 3),
            (table + 4, table),
        ] {
            put(&mut d, at, value).unwrap();
        }
        for (at, to) in [
            (0xb0, 0xc0),
            (0xc8, pool),
            (shape + SHAPE_NAME, names),
            (shape + SHAPE_VERTICES, vertex),
            (shape + SHAPE_MESHES, meshes),
            (shape + SHAPE_BOXES, SPLIT_BOXES),
            (shape + SHAPE_SPHERE, SPLIT_SPHERE),
            (vertex + VERTEX_ATTRIBUTES, attributes),
            (vertex + VERTEX_SIZES, sizes),
            (vertex + VERTEX_STRIDES, strides),
        ] {
            ptr(&mut d, at, to);
        }
        d[shape..shape + 4].copy_from_slice(b"FSHP");
        d[table..table + 4].copy_from_slice(b"_RLT");
        d[shape + SHAPE_MESH_COUNT] = 2;
        d[vertex + VERTEX_ATTRIBUTE_COUNT] = 4;
        d[vertex + VERTEX_BUFFER_COUNT] = 1;
        for (i, name) in ["S", "_p0", "_u0", "_n0", "_t0"].iter().enumerate() {
            let at = names + 8 * i;
            d[at] = name.len() as u8;
            d[at + 2..at + 2 + name.len()].copy_from_slice(name.as_bytes());
        }
        let formats = [
            (FLOAT3, 0),
            (HALF2, 12),
            (SNORM10X3_2, 16),
            (SNORM10X3_2, 20),
        ];
        for (i, (format, offset)) in formats.into_iter().enumerate() {
            let at = attributes + ATTRIBUTE_SIZE * i;
            ptr(&mut d, at, names + 8 * (i + 1));
            put(&mut d, at + 8, format as usize).unwrap();
            d[at + 12] = offset;
        }
        for (i, (submeshes, count)) in [(SPLIT_SUBMESHES, 3), (SPLIT_SUBMESHES + 24, 2)]
            .into_iter()
            .enumerate()
        {
            let at = meshes + MESH_SIZE * i;
            ptr(&mut d, at + MESH_SUBMESHES, submeshes);
            ptr(&mut d, at + MESH_BUFFER_SIZE, index_sizes + 16 * i);
            put(&mut d, at + MESH_FACES, 0x60).unwrap();
            put(&mut d, at + MESH_FORMAT, U16_INDICES as usize).unwrap();
            put(&mut d, at + MESH_COUNT, 3).unwrap();
            d[at + MESH_SUBMESH_COUNT] = count;
            put(&mut d, submeshes + 4, 3).unwrap();
        }
        d[pool + 0x60..][..6].copy_from_slice(&[0, 0, 1, 0, 2, 0]);
        d
    }

    /// A new mesh goes to its level's first submesh, the rest left empty
    /// after it, and every box holds it all: no part is culled on its own.
    #[test]
    fn a_shape_in_several_parts_draws_a_new_mesh_as_one() {
        let data = split();
        let lod = |far: f32, triangles: usize| {
            let corner = |x: f32, y: f32| Vertex {
                position: [x, y, 0.0],
                // Past one: a texture repeated, which halves can hold.
                uv: [x, 1.5],
                normal: 7,
                tangent: 9,
            };
            Lod {
                vertices: vec![corner(0.0, 0.0), corner(far, 0.0), corner(0.0, far)],
                indices: [0, 1, 2].repeat(triangles),
            }
        };
        let new = [lod(4.0, 2), lod(2.0, 1)];
        assert_eq!(lods(&data, "S").unwrap().len(), 2);
        let out = replace_mesh(&data, "S", &new).unwrap();
        assert_eq!(lods(&out, "S").unwrap(), new);
        let r = Reader(&out);
        let submeshes: Vec<_> = (0..5)
            .map(|i| SPLIT_SUBMESHES + 8 * i)
            .map(|at| (r.u32(at).unwrap(), r.u32(at + 4).unwrap()))
            .collect();
        // Each starts at a byte of the indices, and counts indices.
        assert_eq!(submeshes, [(0, 6), (12, 0), (12, 0), (0, 3), (6, 0)]);
        let floats = |at: usize, n: usize| -> Vec<f32> {
            (0..n).map(|i| r.f32(at + 4 * i).unwrap()).collect()
        };
        // A box for each mesh and each of its submeshes.
        for i in 0..7 {
            let held = floats(SPLIT_BOXES + 24 * i, 6);
            assert_eq!(held, [2.0, 2.0, 0.0, 2.0, 2.0, 0.0], "box {i}");
        }
        assert_eq!(floats(SPLIT_SPHERE, 4), [2.0, 2.0, 0.0, 8f32.sqrt()]);
    }

    #[test]
    fn a_shape_in_several_parts_gives_derive_no_triangles() {
        let data = split();
        assert_eq!(positions(&data, "S").unwrap().len(), 3);
        assert!(triangles(&data, "S").is_err());
    }

    #[test]
    fn a_mesh_with_no_submesh_is_refused() {
        let mut data = split();
        data[0x1f0 + MESH_SUBMESH_COUNT] = 0;
        assert!(lods(&data, "S").is_err());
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
