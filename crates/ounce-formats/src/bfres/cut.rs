//! A model cut down to the part that hangs on some of its bones, and its
//! memory pool to what's left.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};

use super::mesh::{BUFFER_ALIGN, FILE_SIZE, Mesh, POOL_ALIGN};
use super::relocate::{Pool, grow_blocks, pad, part, put, relocate};
use super::skinned::Skinned;
use super::{SHAPE_VERTICES, VERTEX_COUNT, VERTEX_DATA, VERTEX_SIZES, shape_at, shape_names};
use crate::reader::Reader;

/// One level of detail as cut: the vertices left, by their place in the
/// shape's buffer, and its triangles as indices into them.
#[derive(Default)]
struct Left {
    vertices: Vec<usize>,
    indices: Vec<u16>,
}

/// `data` drawing only the triangles whose three vertices `keep` takes,
/// each by its skin (a bone and its weight for each slot). Its finest
/// levels of detail go too, down to the first with `most` vertices or
/// fewer: the ones finer draw that one. The memory pool holds nothing
/// else, so the file is as small as what it draws.
pub fn cut(data: &[u8], most: usize, keep: impl Fn(&[(String, f32)]) -> bool) -> Result<Vec<u8>> {
    let names = shape_names(data);
    ensure!(
        names.iter().collect::<BTreeSet<_>>().len() == names.len(),
        "two shapes of one name"
    );
    let pool = Pool::read(data)?;
    let shapes = (names.iter())
        .map(|name| left(data, &pool, name, &keep).with_context(|| name.clone()))
        .collect::<Result<Vec<_>>>()?;
    let finest = finest(&shapes, most);

    let mut out = data.to_vec();
    // Every shape's indices, then every one's vertices.
    let (mut indices, mut vertices) = (Vec::new(), Vec::new());
    let mut starts = Vec::new();
    let mut buffers = BTreeSet::new();
    let r = Reader(data);
    for (name, levels) in names.iter().zip(&shapes) {
        let at = shape_at(data, name)?;
        let v = r.ptr(at + SHAPE_VERTICES)?;
        ensure!(buffers.insert(v), "{name}: another shape's vertices");
        let own = finest.min(levels.len() - 1);
        let faces = (levels[own..].iter())
            .map(|level| {
                pad(&mut indices, BUFFER_ALIGN);
                let at = indices.len();
                indices.extend(level.indices.iter().flat_map(|i| i.to_le_bytes()));
                at
            })
            .collect::<Vec<_>>();
        pad(&mut vertices, BUFFER_ALIGN);
        starts.push((v + VERTEX_DATA, vertices.len()));
        let shape = Skinned::find(data, name)?;
        let mut firsts = Vec::new();
        let mut count = 0;
        for level in &levels[own..] {
            firsts.push(count);
            count += level.vertices.len();
            for &i in &level.vertices {
                vertices.extend(&data[shape.start + shape.stride * i..][..shape.stride]);
            }
        }
        // A shape with nothing left keeps one vertex: no buffer is empty.
        if count == 0 {
            vertices.extend(&data[shape.start..][..shape.stride]);
            count = 1;
        }
        put(&mut out, v + VERTEX_COUNT, count)?;
        put(&mut out, r.ptr(v + VERTEX_SIZES)?, count * shape.stride)?;
        for (l, mesh) in Mesh::all(data, at)?.iter().enumerate() {
            let l = l.saturating_sub(own);
            mesh.draw(&mut out, faces[l], levels[own + l].indices.len(), firsts[l])?;
        }
    }
    pad(&mut indices, BUFFER_ALIGN);
    for (at, start) in starts {
        put(&mut out, at, indices.len() + start)?;
    }
    part(&mut out, &pool, indices.len())?;
    indices.extend(vertices);
    repool(out, &pool, indices)
}

/// What `keep` takes of each level of detail of the shape named `name`.
fn left(
    data: &[u8],
    pool: &Pool,
    name: &str,
    keep: impl Fn(&[(String, f32)]) -> bool,
) -> Result<Vec<Left>> {
    let r = Reader(data);
    let shape = Skinned::find(data, name)?;
    let meshes = Mesh::all(data, shape_at(data, name)?)?;
    ensure!(!meshes.is_empty(), "no level of detail");
    (meshes.iter())
        .map(|mesh| {
            let indices = mesh.indices(data, pool)?;
            let mut takes = BTreeMap::new();
            for &i in &indices {
                if let std::collections::btree_map::Entry::Vacant(e) = takes.entry(i) {
                    e.insert(keep(&shape.read(&r, mesh.first + i as usize)?.skin));
                }
            }
            let mut left = Left::default();
            let mut placed = BTreeMap::new();
            for triangle in indices.as_chunks::<3>().0 {
                if !triangle.iter().all(|i| takes[i]) {
                    continue;
                }
                for &i in triangle {
                    let next = placed.len() as u16;
                    left.indices.push(*placed.entry(i).or_insert_with(|| {
                        left.vertices.push(mesh.first + i as usize);
                        next
                    }));
                }
            }
            Ok(left)
        })
        .collect()
}

/// The first level of detail with `most` vertices or fewer over all of
/// `shapes`, else the last. A shape with fewer levels draws its last there.
fn finest(shapes: &[Vec<Left>], most: usize) -> usize {
    let levels = shapes.iter().map(Vec::len).max().unwrap_or(1);
    let count = |l: usize| -> usize {
        (shapes.iter())
            .map(|s| s[l.min(s.len() - 1)].vertices.len())
            .sum()
    };
    (0..levels)
        .find(|&l| count(l) <= most)
        .unwrap_or(levels - 1)
}

/// `out` with `kept` for its whole memory pool, no longer than the one it
/// has. What follows the pool moves up, and every pointer to it with it.
fn repool(mut out: Vec<u8>, pool: &Pool, mut kept: Vec<u8>) -> Result<Vec<u8>> {
    // Whole pages go, so what follows stays as aligned as it was.
    let gone = (pool.size.checked_sub(kept.len())).context("the cut is longer than the model")?
        / POOL_ALIGN
        * POOL_ALIGN;
    let size = pool.size - gone;
    kept.resize(size, 0);
    let end = pool.start + pool.size;
    out.splice(pool.start..end, kept);
    put(&mut out, pool.info + 4, size)?;
    let len = out.len();
    put(&mut out, FILE_SIZE, len)?;
    let growth = -isize::try_from(gone)?;
    relocate(&mut out, end, growth)?;
    grow_blocks(&mut out, end, growth)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_draws_its_finest_level_within_the_most() {
        let level = |n: usize| Left {
            vertices: vec![0; n],
            indices: Vec::new(),
        };
        let shapes = [vec![level(90), level(40), level(10)], vec![level(20)]];
        for (most, finest_one) in [(110, 0), (109, 1), (60, 1), (30, 2), (5, 2)] {
            assert_eq!(finest(&shapes, most), finest_one, "{most}");
        }
    }
}
