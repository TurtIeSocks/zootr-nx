//! A shape's meshes, one a level of detail: replacing them, and drawing
//! none of them.

use anyhow::{Context, Result, ensure};

use super::names::shape_at;
use super::relocate::{Pool, grow_blocks, pad, put, put_floats, relocate};
use super::{
    Buffer, SHAPE_BOXES, SHAPE_MESH_COUNT, SHAPE_MESHES, SHAPE_SPHERE, SHAPE_VERTICES,
    VERTEX_COUNT, VERTEX_DATA, VERTEX_SIZES,
};
use crate::reader::Reader;
use crate::vec3::{dot, sub};

/// Where the header keeps the file's size (u32).
pub(super) const FILE_SIZE: usize = 0x1c;
/// The pool's size stays a multiple of this, and each buffer in it starts
/// on a multiple of the smaller.
pub(super) const POOL_ALIGN: usize = 0x1000;
pub(super) const BUFFER_ALIGN: usize = 0x100;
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

/// One level of detail as written: each vertex's bytes, its position
/// (for the bounds) and the triangles.
pub(super) struct RawLod {
    pub(super) vertices: Vec<Vec<u8>>,
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) indices: Vec<u16>,
}

/// `data` with the shape named `shape` drawing `lods`, one for each of
/// its levels of detail, every vertex `stride` bytes as its buffer has it.
pub(super) fn replace(data: &[u8], shape: &str, lods: &[RawLod]) -> Result<Vec<u8>> {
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
    relocate(&mut out, end, growth.try_into()?)?;
    grow_blocks(&mut out, end, growth.try_into()?)?;

    let v = r.ptr(at + SHAPE_VERTICES)?;
    put(&mut out, v + VERTEX_DATA, vertex_data)?;
    put(&mut out, v + VERTEX_COUNT, positions.len())?;
    put(&mut out, r.ptr(v + VERTEX_SIZES)?, positions.len() * stride)?;
    let mut first = 0;
    for ((mesh, lod), faces) in meshes.iter().zip(lods).zip(faces) {
        mesh.draw(&mut out, faces, lod.indices.len(), first)?;
        first += lod.vertices.len();
    }
    bounds.write(&mut out, at, &meshes)?;
    Ok(out)
}

/// The box and sphere of the shape of `data` named `shape`, and of each of
/// its levels of detail, set to hold every one of `points`: the game
/// draws the shape while they're in view.
pub fn bound_shape(data: &mut [u8], shape: &str, points: &[[f32; 3]]) -> Result<()> {
    let at = shape_at(data, shape)?;
    let bounds = Bounds::of(points).with_context(|| format!("{shape}: no point to hold"))?;
    let meshes = Mesh::all(data, at)?;
    bounds.write(data, at, &meshes)
}

/// One mesh header of a shape, as read.
pub(super) struct Mesh {
    pub(super) at: usize,
    pub(super) faces: usize,
    pub(super) count: usize,
    pub(super) first: usize,
    /// The parts its triangles are split into, each culled by a box of its
    /// own.
    pub(super) submeshes: usize,
}

impl Mesh {
    /// A shape's meshes, each of u16 indices.
    pub(super) fn all(data: &[u8], shape: usize) -> Result<Vec<Self>> {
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

    /// Makes it draw `count` indices from `faces` in the pool, counted from
    /// the vertex `first`. Its headers are where they were in the file it
    /// was read from: before the pool.
    pub(super) fn draw(
        &self,
        out: &mut [u8],
        faces: usize,
        count: usize,
        first: usize,
    ) -> Result<()> {
        put(out, self.at + MESH_FACES, faces)?;
        put(out, self.at + MESH_COUNT, count)?;
        put(out, self.at + MESH_FIRST, first)?;
        let size = Reader(out).ptr(self.at + MESH_BUFFER_SIZE)?;
        put(out, size, 2 * count)?;
        // Its first submesh draws it all: the byte of the indices it starts
        // at, and how many. The rest are empty, after it.
        let submeshes = Reader(out).ptr(self.at + MESH_SUBMESHES)?;
        for j in 0..self.submeshes {
            let (start, count) = if j == 0 { (0, count) } else { (2 * count, 0) };
            put(out, submeshes + 8 * j, start)?;
            put(out, submeshes + 8 * j + 4, count)?;
        }
        Ok(())
    }

    /// Its triangles, as indices counted from its first vertex.
    pub(super) fn indices(&self, data: &[u8], pool: &Pool) -> Result<Vec<u16>> {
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

    /// The bounding boxes of the shape at `shape` (each of its `meshes`' and
    /// of their submeshes') and its sphere set to these, so the game never
    /// culls a part of it.
    fn write(&self, out: &mut [u8], shape: usize, meshes: &[Mesh]) -> Result<()> {
        let r = Reader(out);
        let (boxes, sphere) = (r.ptr(shape + SHAPE_BOXES)?, r.ptr(shape + SHAPE_SPHERE)?);
        let box_ = [self.centre, self.extent].concat();
        for i in 0..meshes.iter().map(|m| 1 + m.submeshes).sum() {
            put_floats(out, boxes + 24 * i, &box_);
        }
        let [x, y, z] = self.centre;
        put_floats(out, sphere, &[x, y, z, self.radius]);
        Ok(())
    }
}

/// Makes the shape of `data` named `shape` draw nothing: every mesh and
/// submesh of it zero indices long. Its vertices and bones stay.
pub fn hide_shape(data: &mut [u8], shape: &str) -> Result<()> {
    let at = shape_at(data, shape)?;
    let meshes = Reader(data).ptr(at + SHAPE_MESHES)?;
    for i in 0..Reader(data).u8(at + SHAPE_MESH_COUNT)? as usize {
        let m = meshes + MESH_SIZE * i;
        put(data, m + MESH_COUNT, 0)?;
        let sub = Reader(data).ptr(m + MESH_SUBMESHES)?;
        for j in 0..Reader(data).u16(m + MESH_SUBMESH_COUNT)? as usize {
            // Its start too: the game draws neighbours as one run, from the
            // first one's start to the last one's end.
            put(data, sub + 8 * j, 0)?;
            put(data, sub + 8 * j + 4, 0)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::codec::{FLOAT3, HALF2, SNORM10X3_2};
    use super::super::{
        ATTRIBUTE_SIZE, Lod, SHAPE_NAME, VERTEX_ATTRIBUTE_COUNT, VERTEX_ATTRIBUTES,
        VERTEX_BUFFER_COUNT, VERTEX_STRIDES, Vertex, lods, positions, replace_mesh, scale_points,
        triangles,
    };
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

    /// One triangle `far` wide and high, drawn `times` over.
    fn triangle(far: f32, times: usize) -> Lod {
        let corner = |x: f32, y: f32| Vertex {
            position: [x, y, 0.0],
            // Past one: a texture repeated, which halves can hold.
            uv: [x, 1.5],
            normal: 7,
            tangent: 9,
        };
        Lod {
            vertices: vec![corner(0.0, 0.0), corner(far, 0.0), corner(0.0, far)],
            indices: [0, 1, 2].repeat(times),
        }
    }

    /// [`split`]'s submeshes: the byte of the indices each starts at, and
    /// how many it draws.
    fn submeshes(data: &[u8]) -> Vec<(u32, u32)> {
        let r = Reader(data);
        (0..5)
            .map(|i| SPLIT_SUBMESHES + 8 * i)
            .map(|at| (r.u32(at).unwrap(), r.u32(at + 4).unwrap()))
            .collect()
    }

    #[test]
    fn a_hidden_shape_draws_nothing_and_keeps_its_vertices() {
        let new = [triangle(4.0, 2), triangle(2.0, 1)];
        let mut data = replace_mesh(&split(), "S", &new).unwrap();
        let before = positions(&data, "S").unwrap();
        hide_shape(&mut data, "S").unwrap();
        assert_eq!(submeshes(&data), [(0, 0); 5]);
        let r = Reader(&data);
        let counts = [0, 1].map(|i| r.u32(0x1f0 + MESH_SIZE * i + MESH_COUNT).unwrap());
        assert_eq!(counts, [0, 0]);
        assert_eq!(positions(&data, "S").unwrap(), before);
    }

    #[test]
    fn scaled_points_leave_the_rest_of_each_vertex() {
        let mut new = [4.0, 2.0].map(|far| triangle(far, 1));
        let mut data = replace_mesh(&split(), "S", &new).unwrap();
        scale_points(&mut data, "S", "_p0", 0.5).unwrap();
        for vertex in new.iter_mut().flat_map(|l| &mut l.vertices) {
            vertex.position = vertex.position.map(|c| c / 2.0);
        }
        assert_eq!(lods(&data, "S").unwrap(), new);
    }

    /// A new mesh goes to its level's first submesh, the rest left empty
    /// after it, and every box holds it all: no part is culled on its own.
    #[test]
    fn a_shape_in_several_parts_draws_a_new_mesh_as_one() {
        let data = split();
        let new = [triangle(4.0, 2), triangle(2.0, 1)];
        assert_eq!(lods(&data, "S").unwrap().len(), 2);
        let out = replace_mesh(&data, "S", &new).unwrap();
        assert_eq!(lods(&out, "S").unwrap(), new);
        let r = Reader(&out);
        let parts = submeshes(&out);
        assert_eq!(parts, [(0, 6), (12, 0), (12, 0), (0, 3), (6, 0)]);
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
}
