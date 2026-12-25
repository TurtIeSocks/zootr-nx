//! A glTF file read back: as much of the format as a mesh, its skin and its
//! node take. Materials, animations and morph targets are left unread.

use std::collections::HashMap;
use std::iter::successors;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{SkinnedLod, SkinnedVertex};
use percent_encoding::percent_decode_str;
use serde::Deserialize;

use super::{FLOAT, UNSIGNED_SHORT};

const UNSIGNED_BYTE: u32 = 5121;
const UNSIGNED_INT: u32 = 5125;

/// What a primitive's `mode` counts through, and the one read here.
const MODES: [&str; 7] = [
    "points",
    "lines",
    "a line loop",
    "a line strip",
    "triangles",
    "a triangle strip",
    "a triangle fan",
];
const TRIANGLES: usize = 4;

/// The most vertices a shape's indices reach.
const MOST_VERTICES: usize = 1 << 16;

/// A glTF's JSON.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Doc {
    extensions_required: Vec<String>,
    buffers: Vec<Buffer>,
    buffer_views: Vec<View>,
    accessors: Vec<Accessor>,
    meshes: Vec<Mesh>,
    nodes: Vec<Node>,
    skins: Vec<Skin>,
}

#[derive(Deserialize)]
struct Buffer {
    /// None for a GLB's own binary chunk.
    uri: Option<String>,
}

/// A stretch of a buffer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    buffer: usize,
    #[serde(default)]
    byte_offset: usize,
    byte_length: usize,
    /// From one element's start to the next's, when they aren't packed.
    byte_stride: Option<usize>,
}

/// An array of numbers or vectors in a view.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accessor {
    #[serde(flatten)]
    at: Option<At>,
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    kind: String,
    sparse: Option<Sparse>,
}

/// Where an array starts: `byte_offset` into a view.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct At {
    buffer_view: usize,
    #[serde(default)]
    byte_offset: usize,
}

/// Elements that take the place of some of an accessor's own.
#[derive(Deserialize)]
struct Sparse {
    count: usize,
    indices: SparseIndices,
    values: At,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SparseIndices {
    #[serde(flatten)]
    at: At,
    component_type: u32,
}

#[derive(Deserialize)]
struct Mesh {
    name: Option<String>,
    primitives: Vec<Primitive>,
}

/// One draw of a mesh: each attribute's accessor by its name, and its
/// indices'.
#[derive(Deserialize)]
struct Primitive {
    attributes: HashMap<String, usize>,
    indices: Option<usize>,
    mode: Option<usize>,
}

/// A node, placed by a matrix or by the three beside it.
#[derive(Deserialize)]
struct Node {
    name: Option<String>,
    mesh: Option<usize>,
    skin: Option<usize>,
    #[serde(default)]
    children: Vec<usize>,
    matrix: Option<[f32; 16]>,
    translation: Option<[f32; 3]>,
    rotation: Option<[f32; 4]>,
    scale: Option<[f32; 3]>,
}

impl Node {
    /// Whether it leaves its mesh where the vertices put it.
    fn still(&self) -> bool {
        let near =
            |at: &[f32], rest: &[f32]| at.iter().zip(rest).all(|(a, b)| (a - b).abs() < 1e-5);
        let identity: [f32; 16] = std::array::from_fn(|i| f32::from(i % 5 == 0));
        self.matrix.is_none_or(|m| near(&m, &identity))
            && self.translation.is_none_or(|t| near(&t, &[0.0; 3]))
            // The fourth is 1 or -1 when the first three are 0.
            && self.rotation.is_none_or(|r| near(&r[..3], &[0.0; 3]))
            && self.scale.is_none_or(|s| near(&s, &[1.0; 3]))
    }
}

#[derive(Deserialize)]
struct Skin {
    joints: Vec<usize>,
}

/// A glTF file and its buffers.
pub(super) struct Scene {
    doc: Doc,
    buffers: Vec<Vec<u8>>,
}

impl Scene {
    /// The .gltf or .glb at `file`, with the buffers it names beside it.
    pub(super) fn open(file: &Path) -> Result<Self> {
        let reading = |at: &Path| format!("reading {}", at.display());
        let bytes = std::fs::read(file).with_context(|| reading(file))?;
        let (json, own) = parts(&bytes).with_context(|| reading(file))?;
        let doc: Doc = serde_json::from_slice(json).with_context(|| reading(file))?;
        if let Some(extension) = doc.extensions_required.first() {
            bail!(
                "{} needs the extension {extension}, which isn't read here: export it without",
                file.display()
            );
        }
        let beside = file.parent().unwrap_or(Path::new("."));
        let buffers = (doc.buffers.iter())
            .map(|b| match b.uri.as_deref() {
                None => Ok(own.context("no binary chunk")?.to_vec()),
                Some(uri) if uri.starts_with("data:") => {
                    bail!("an embedded buffer: export the glTF with its .bin beside it")
                }
                Some(uri) => {
                    // Written as a URL is: `my%20mesh.bin`.
                    let at = beside.join(&*percent_decode_str(uri).decode_utf8()?);
                    std::fs::read(&at).with_context(|| reading(&at))
                }
            })
            .collect::<Result<_>>()?;
        Ok(Self { doc, buffers })
    }

    /// The mesh named `name` as one level of detail: every triangle
    /// primitive of it in one list, each vertex's skin named by its
    /// joints' nodes. Normals take `normal_w` as the shape's do.
    pub(super) fn mesh(&self, name: &str, normal_w: f32) -> Result<SkinnedLod> {
        let index = (self.doc.meshes.iter())
            .position(|m| m.name.as_deref() == Some(name))
            .with_context(|| format!("no mesh {name} in the glTF"))?;
        let nodes = &self.doc.nodes;
        let holders = || (0..nodes.len()).filter(|&n| nodes[n].mesh == Some(index));
        let skin = holders().find_map(|n| nodes[n].skin);
        // A skin places its own vertices. Without one the node's transform
        // and its parents' would, and they aren't applied here.
        ensure!(
            skin.is_some() || holders().all(|n| self.still(n)),
            "its node, or one above it, is moved, turned or scaled: apply its \
             transform and export again"
        );
        let joints = skin.map_or(Ok(Vec::new()), |s| self.joints(s))?;
        let mut lod = SkinnedLod::default();
        for primitive in &self.doc.meshes[index].primitives {
            self.add(primitive, &joints, normal_w, &mut lod)?;
        }
        ensure!(!lod.vertices.is_empty(), "no vertices");
        Ok(lod)
    }

    /// Whether node `n` and every node above it are [`Node::still`].
    fn still(&self, n: usize) -> bool {
        let nodes = &self.doc.nodes;
        let above = |&n: &usize| nodes.iter().position(|p| p.children.contains(&n));
        (successors(Some(n), above).take(nodes.len())).all(|n| nodes[n].still())
    }

    /// The names of skin `s`'s joints, in its order.
    fn joints(&self, s: usize) -> Result<Vec<String>> {
        let name = |&j: &usize| {
            let node = nth(&self.doc.nodes, j, "node")?;
            Ok((node.name.clone()).unwrap_or_else(|| format!("node {j}")))
        };
        (nth(&self.doc.skins, s, "skin")?.joints.iter())
            .map(name)
            .collect()
    }

    /// `primitive`'s vertices and triangles, after those `lod` has.
    fn add(
        &self,
        primitive: &Primitive,
        joints: &[String],
        normal_w: f32,
        lod: &mut SkinnedLod,
    ) -> Result<()> {
        let mode = primitive.mode.unwrap_or(TRIANGLES);
        ensure!(
            mode == TRIANGLES,
            "a primitive of {}, not triangles",
            MODES.get(mode).unwrap_or(&"an unknown mode")
        );
        let attribute = |name: &str| primitive.attributes.get(name).copied();
        let positions = self.floats::<3>(attribute("POSITION").context("no positions")?)?;
        let n = positions.len();
        let first = lod.vertices.len();
        ensure!(first + n <= MOST_VERTICES, "more than 65,536 vertices");
        let normals = attribute("NORMAL").context("no normals: export the glTF with them")?;
        let normals = self.floats::<3>(normals)?;
        let tangents = match attribute("TANGENT") {
            Some(t) => self.floats::<4>(t)?,
            None => normals.iter().map(|&normal| across(normal)).collect(),
        };
        let uvs = attribute("TEXCOORD_0").context("no UVs: unwrap the mesh and export it again")?;
        let uvs = self.fractions::<2>(uvs)?;
        ensure!(
            attribute("JOINTS_2").is_none(),
            "more than 8 bones weigh a vertex"
        );
        let same = |len: usize| -> Result<()> {
            ensure!(len == n, "attributes of different lengths");
            Ok(())
        };
        [normals.len(), tangents.len(), uvs.len()]
            .into_iter()
            .try_for_each(same)?;
        let mut skins = vec![Vec::new(); n];
        for (js, ws) in [("JOINTS_0", "WEIGHTS_0"), ("JOINTS_1", "WEIGHTS_1")] {
            let (Some(js), Some(ws)) = (attribute(js), attribute(ws)) else {
                continue;
            };
            let (js, ws) = (self.whole::<4>(js)?, self.fractions::<4>(ws)?);
            [js.len(), ws.len()].into_iter().try_for_each(same)?;
            for ((skin, js), ws) in skins.iter_mut().zip(js).zip(ws) {
                for (j, w) in js.into_iter().zip(ws).filter(|&(_, w)| w > 0.0) {
                    let bone = (joints.get(j as usize))
                        .with_context(|| format!("joint {j} past the skin"))?;
                    skin.push((bone.clone(), w));
                }
            }
        }
        for (i, skin) in skins.into_iter().enumerate() {
            let ([nx, ny, nz], [tx, ty, tz, side]) = (normals[i], tangents[i]);
            let sign = if side < 0.0 { -1.0 } else { 1.0 };
            lod.vertices.push(SkinnedVertex {
                position: positions[i],
                uv: uvs[i],
                normal: ounce_formats::pack([nx, ny, nz, normal_w]),
                tangent: ounce_formats::pack([tx, ty, tz, sign]),
                skin,
            });
        }
        let indices = match primitive.indices {
            Some(i) => self.whole::<1>(i)?.into_iter().map(|[i]| i).collect(),
            None => (0..n as u32).collect::<Vec<_>>(),
        };
        for i in indices {
            ensure!((i as usize) < n, "an index past the vertices");
            lod.indices.push((first + i as usize) as u16);
        }
        Ok(())
    }

    /// Accessor `i`'s elements, of `N` floats each.
    fn floats<const N: usize>(&self, i: usize) -> Result<Vec<[f32; N]>> {
        let (component, bytes) = self.packed::<N>(i)?;
        ensure!(component == FLOAT, "accessor {i} holds no floats");
        let all: Vec<f32> = (bytes.as_chunks().0.iter())
            .map(|&b| f32::from_le_bytes(b))
            .collect();
        Ok(all.as_chunks().0.to_vec())
    }

    /// Accessor `i`'s elements, of `N` whole numbers each.
    fn whole<const N: usize>(&self, i: usize) -> Result<Vec<[u32; N]>> {
        let (component, bytes) = self.packed::<N>(i)?;
        ensure!(component != FLOAT, "accessor {i} holds no whole numbers");
        let all: Vec<u32> = bytes.chunks_exact(width(component)?).map(little).collect();
        Ok(all.as_chunks().0.to_vec())
    }

    /// Accessor `i`'s elements, of `N` floats each. One of whole numbers
    /// has them stand for 0 to 1, over all its type holds.
    fn fractions<const N: usize>(&self, i: usize) -> Result<Vec<[f32; N]>> {
        let most = match nth(&self.doc.accessors, i, "accessor")?.component_type {
            UNSIGNED_BYTE => f32::from(u8::MAX),
            UNSIGNED_SHORT => f32::from(u16::MAX),
            _ => return self.floats(i),
        };
        let whole = self.whole(i)?;
        Ok((whole.into_iter().map(|e| e.map(|v| v as f32 / most))).collect())
    }

    /// Accessor `i`'s component type and its elements' bytes with nothing
    /// between them, its sparse ones in place.
    fn packed<const N: usize>(&self, i: usize) -> Result<(u32, Vec<u8>)> {
        let accessor = nth(&self.doc.accessors, i, "accessor")?;
        let kind = ["SCALAR", "VEC2", "VEC3", "VEC4"][N - 1];
        ensure!(
            accessor.kind == kind,
            "accessor {i} holds {}, not {kind}",
            accessor.kind
        );
        let size = N * width(accessor.component_type)?;
        let mut packed = match (&accessor.at, &accessor.sparse) {
            (Some(at), _) => self.rows(at, accessor.count, size)?.concat(),
            // Zeros but for its sparse ones: its count is all that sizes it.
            (None, Some(_)) if accessor.count <= MOST_VERTICES => vec![0; accessor.count * size],
            (None, _) => bail!("accessor {i} has no data"),
        };
        if let Some(sparse) = &accessor.sparse {
            let indices = &sparse.indices;
            let indices = self.rows(&indices.at, sparse.count, width(indices.component_type)?)?;
            let values = self.rows(&sparse.values, sparse.count, size)?;
            let mut elements: Vec<&mut [u8]> = packed.chunks_exact_mut(size).collect();
            for (index, value) in indices.into_iter().map(little).zip(values) {
                (elements.get_mut(index as usize))
                    .context("a sparse index past its accessor")?
                    .copy_from_slice(value);
            }
        }
        Ok((accessor.component_type, packed))
    }

    /// `count` elements of `size` bytes each, from `at` on.
    fn rows(&self, at: &At, count: usize, size: usize) -> Result<Vec<&[u8]>> {
        let view = nth(&self.doc.buffer_views, at.buffer_view, "buffer view")?;
        let rows: Vec<&[u8]> = (nth(&self.buffers, view.buffer, "buffer")?)
            .get(view.byte_offset..)
            .and_then(|b| b.get(..view.byte_length)?.get(at.byte_offset..))
            .with_context(|| format!("buffer view {} ends past its buffer", at.buffer_view))?
            .chunks(view.byte_stride.unwrap_or(size).max(1))
            .map_while(|row| row.get(..size))
            .take(count)
            .collect();
        ensure!(
            rows.len() == count,
            "buffer view {} holds {} of {count} elements",
            at.buffer_view,
            rows.len()
        );
        Ok(rows)
    }
}

/// `items[i]`, or an error that calls it `what`.
fn nth<'a, T>(items: &'a [T], i: usize, what: &str) -> Result<&'a T> {
    items.get(i).with_context(|| format!("no {what} {i}"))
}

/// The bytes a number of a component type takes.
fn width(component: u32) -> Result<usize> {
    Ok(match component {
        UNSIGNED_BYTE => 1,
        UNSIGNED_SHORT => 2,
        UNSIGNED_INT | FLOAT => 4,
        other => bail!("components of type {other} aren't read here"),
    })
}

/// A little-endian number of up to four bytes.
fn little(bytes: &[u8]) -> u32 {
    (bytes.iter().rev()).fold(0, |n, &b| n << 8 | u32::from(b))
}

/// A glTF file's JSON, and the binary chunk a GLB can carry with it.
fn parts(file: &[u8]) -> Result<(&[u8], Option<&[u8]>)> {
    let Some(glb) = file.strip_prefix(b"glTF") else {
        return Ok((file, None));
    };
    let (version, rest) = word(glb)?;
    ensure!(version == 2, "a GLB of version {version}, not 2");
    let (_, rest) = word(rest)?;
    let (json, rest) = chunk(rest, b"JSON")?;
    let own = match rest {
        [] => None,
        rest => Some(chunk(rest, b"BIN\0")?.0),
    };
    Ok((json, own))
}

/// A GLB's chunk of `kind` at the start of `bytes`, and what follows it.
fn chunk<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> Result<(&'a [u8], &'a [u8])> {
    let (len, rest) = word(bytes)?;
    let name = kind.escape_ascii();
    let rest = (rest.strip_prefix(kind)).with_context(|| format!("no {name} chunk"))?;
    (rest.split_at_checked(len as usize)).with_context(|| format!("the {name} chunk is cut short"))
}

fn word(bytes: &[u8]) -> Result<(u32, &[u8])> {
    let (word, rest) = bytes.split_first_chunk().context("the GLB is cut short")?;
    Ok((u32::from_le_bytes(*word), rest))
}

/// A tangent across `normal`, for a mesh that carries none.
fn across(normal: [f32; 3]) -> [f32; 4] {
    let [x, y, z] = normal;
    // Crossed with whichever axis the normal leans from least.
    let (tx, ty, tz) = if y.abs() < 0.9 {
        (z, 0.0, -x)
    } else {
        (0.0, -z, y)
    };
    let len = (tx * tx + ty * ty + tz * tz).sqrt().max(1e-6);
    [tx / len, ty / len, tz / len, 1.0]
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::super::{Bin, floats};
    use super::*;

    const UP: [f32; 9] = [0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0];
    const CORNERS: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

    /// A glTF of one mesh, `Fake_Mesh`: a triangle on the ground, each
    /// corner with a UV. Its arrays are accessors 0 to 2, in views 0 to 2.
    fn triangle() -> (Value, Bin) {
        let mut bin = Bin::default();
        let attributes = json!({
            "POSITION": bin.push(&floats(&CORNERS), FLOAT, 3, "VEC3", None),
            "NORMAL": bin.push(&floats(&UP), FLOAT, 3, "VEC3", None),
            "TEXCOORD_0": bin.push(&floats(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0]), FLOAT, 3, "VEC2", None),
        });
        let doc = json!({
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "name": "Fake_Mesh", "primitives": [{ "attributes": attributes }] }],
        });
        (doc, bin)
    }

    /// `doc`'s mesh, its arrays in `bin`.
    fn read(mut doc: Value, bin: Bin) -> Result<SkinnedLod> {
        doc["bufferViews"] = json!(bin.views);
        doc["accessors"] = json!(bin.accessors);
        let doc = serde_json::from_value(doc)?;
        let buffers = vec![bin.bytes];
        Scene { doc, buffers }.mesh("Fake_Mesh", 0.0)
    }

    /// What [`triangle`] is refused with once `edit` has changed it.
    fn refusal(edit: impl FnOnce(&mut Value, &mut Bin)) -> String {
        let (mut doc, mut bin) = triangle();
        edit(&mut doc, &mut bin);
        format!("{:#}", read(doc, bin).unwrap_err())
    }

    fn attributes(doc: &mut Value) -> &mut Value {
        &mut doc["meshes"][0]["primitives"][0]["attributes"]
    }

    fn positions(lod: &SkinnedLod) -> Vec<f32> {
        lod.vertices.iter().flat_map(|v| v.position).collect()
    }

    #[test]
    fn a_mesh_with_the_least_it_needs_is_read() {
        let (doc, bin) = triangle();
        let lod = read(doc, bin).unwrap();
        assert_eq!(positions(&lod), CORNERS);
        assert_eq!(lod.vertices[1].uv, [1.0, 0.0]);
        let normal = ounce_formats::unpack(lod.vertices[0].normal);
        assert_eq!(normal, [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(lod.indices, [0, 1, 2]);
    }

    /// Bytes and shorts as UVs and weights stand for 0 to 1, and each
    /// primitive's indices count from its own first vertex.
    #[test]
    fn whole_numbers_are_read_at_each_width() {
        let (mut doc, mut bin) = triangle();
        let shorts: Vec<u8> = ([0, 65535, 13107, 0, 0, 0u16].iter())
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let uvs = bin.push(&shorts, UNSIGNED_SHORT, 3, "VEC2", None);
        let joints = bin.push(&[1, 0, 0, 0].repeat(3), UNSIGNED_BYTE, 3, "VEC4", None);
        let weights = bin.push(&[204, 51, 0, 0].repeat(3), UNSIGNED_BYTE, 3, "VEC4", None);
        let indices = bin.push(&[2, 1, 0], UNSIGNED_BYTE, 3, "SCALAR", None);
        let wide: Vec<u8> = [1u32, 2, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let wide = bin.push(&wide, UNSIGNED_INT, 3, "SCALAR", None);
        attributes(&mut doc)["TEXCOORD_0"] = json!(uvs);
        attributes(&mut doc)["JOINTS_0"] = json!(joints);
        attributes(&mut doc)["WEIGHTS_0"] = json!(weights);
        let mut second = doc["meshes"][0]["primitives"][0].clone();
        doc["meshes"][0]["primitives"][0]["indices"] = json!(indices);
        second["indices"] = json!(wide);
        (doc["meshes"][0]["primitives"].as_array_mut().unwrap()).push(second);
        doc["nodes"] = json!([{ "mesh": 0, "skin": 0 }, { "name": "Fake_Bone" }]);
        doc["skins"] = json!([{ "joints": [0, 1] }]);
        let lod = read(doc, bin).unwrap();
        assert_eq!(lod.vertices[0].uv, [0.0, 1.0]);
        assert_eq!(lod.vertices[1].uv, [0.2, 0.0]);
        let skin = [("Fake_Bone".to_owned(), 0.8), ("node 0".to_owned(), 0.2)];
        assert_eq!(lod.vertices[2].skin, skin);
        assert_eq!(lod.indices, [2, 1, 0, 4, 5, 3]);
    }

    /// Positions and normals by turns in one view, as many exporters lay
    /// them out.
    #[test]
    fn arrays_that_share_a_view_are_told_apart() {
        let (doc, mut bin) = triangle();
        let rows: Vec<f32> = (CORNERS.as_chunks::<3>().0.iter())
            .zip(UP.as_chunks::<3>().0)
            .flat_map(|(p, n)| [*p, *n].concat())
            .collect();
        bin.push(&floats(&rows), FLOAT, 3, "VEC3", None);
        bin.views[3]["byteStride"] = json!(24);
        for (accessor, offset) in [(0, 0), (1, 12)] {
            bin.accessors[accessor]["bufferView"] = json!(3);
            bin.accessors[accessor]["byteOffset"] = json!(offset);
        }
        let (plain, packed) = triangle();
        assert_eq!(read(doc, bin).unwrap(), read(plain, packed).unwrap());
    }

    #[test]
    fn sparse_elements_take_the_place_of_the_arrays_own_or_of_zeros() {
        for own in [true, false] {
            let (doc, mut bin) = triangle();
            bin.push(&[2], UNSIGNED_BYTE, 1, "SCALAR", None);
            bin.push(&floats(&[7.0, 8.0, 9.0]), FLOAT, 1, "VEC3", None);
            bin.accessors[0]["sparse"] = json!({
                "count": 1,
                "indices": { "bufferView": 3, "componentType": UNSIGNED_BYTE },
                "values": { "bufferView": 4 },
            });
            if !own {
                bin.accessors[0]
                    .as_object_mut()
                    .unwrap()
                    .remove("bufferView");
            }
            let second = if own { 1.0 } else { 0.0 };
            let expected = [0.0, 0.0, 0.0, second, 0.0, 0.0, 7.0, 8.0, 9.0];
            assert_eq!(positions(&read(doc, bin).unwrap()), expected);
        }
    }

    /// A mesh its node moves, with no skin to place it, would import out of
    /// place.
    #[test]
    fn a_mesh_moved_by_its_node_or_one_above_is_refused() {
        let mut shifted = [0.0; 16];
        (0..4).for_each(|i| shifted[5 * i] = 1.0);
        shifted[13] = 1.0;
        for moved in [
            json!({ "matrix": shifted }),
            json!({ "translation": [0.0, 1.0, 0.0] }),
            json!({ "rotation": [0.0, 1.0, 0.0, 0.0] }),
            json!({ "scale": [1.0, 2.0, 1.0] }),
        ] {
            let mut own = moved.clone();
            own["mesh"] = json!(0);
            let mut above = moved;
            above["children"] = json!([0]);
            for nodes in [json!([own]), json!([{ "mesh": 0 }, above])] {
                let refused = refusal(|doc, _| doc["nodes"] = nodes);
                assert!(refused.contains("apply its transform"), "{refused}");
            }
        }
        let (mut doc, bin) = triangle();
        doc["nodes"][0]["rotation"] = json!([0.0, 0.0, 0.0, -1.0]);
        doc["nodes"][0]["scale"] = json!([1.0, 1.0, 1.0]);
        read(doc, bin).unwrap();
    }

    #[test]
    fn a_mesh_that_cant_be_read_says_why() {
        let says = |said: &str, edit: &dyn Fn(&mut Value, &mut Bin)| {
            let refused = refusal(edit);
            assert!(refused.contains(said), "{refused}, not {said}");
        };
        for (attribute, said) in [("NORMAL", "no normals"), ("TEXCOORD_0", "no UVs")] {
            says(said, &|doc, _| {
                _ = attributes(doc).as_object_mut().unwrap().remove(attribute);
            });
        }
        says("more than 8 bones", &|doc, _| {
            attributes(doc)["JOINTS_2"] = json!(0);
        });
        says("joint 9 past the skin", &|doc, bin| {
            let joints = bin.push(&[9; 12], UNSIGNED_BYTE, 3, "VEC4", None);
            attributes(doc)["JOINTS_0"] = json!(joints);
            attributes(doc)["WEIGHTS_0"] = json!(joints);
        });
        says("more than 65,536 vertices", &|doc, bin| {
            let many = bin.push(&[0; 12 * 65_537], FLOAT, 65_537, "VEC3", None);
            attributes(doc)["POSITION"] = json!(many);
        });
        says("a primitive of lines", &|doc, _| {
            doc["meshes"][0]["primitives"][0]["mode"] = json!(1);
        });
        says("an index past the vertices", &|doc, bin| {
            let past = bin.push(&[0, 1, 3], UNSIGNED_BYTE, 3, "SCALAR", None);
            doc["meshes"][0]["primitives"][0]["indices"] = json!(past);
        });
        says("attributes of different lengths", &|_, bin| {
            bin.accessors[2]["count"] = json!(2);
        });
    }

    /// Numbers no exporter writes, each an error and none a crash.
    #[test]
    fn a_broken_file_is_refused() {
        let far = json!(u64::MAX);
        for (said, list, i, key, value) in [
            ("no buffer view 9", "accessors", 0, "bufferView", json!(9)),
            ("holds 3 of", "accessors", 0, "count", far.clone()),
            (
                "ends past its buffer",
                "accessors",
                0,
                "byteOffset",
                far.clone(),
            ),
            (
                "holds VEC2, not VEC3",
                "accessors",
                0,
                "type",
                json!("VEC2"),
            ),
            ("type 5120", "accessors", 0, "componentType", json!(5120)),
            (
                "holds no floats",
                "accessors",
                0,
                "componentType",
                json!(UNSIGNED_INT),
            ),
            ("no buffer 1", "views", 0, "buffer", json!(1)),
            (
                "ends past its buffer",
                "views",
                0,
                "byteLength",
                far.clone(),
            ),
            ("ends past its buffer", "views", 0, "byteOffset", far),
            ("holds 0 of 3", "views", 0, "byteStride", json!(0)),
        ] {
            let refused = refusal(|_, bin| {
                let list = if list == "views" {
                    &mut bin.views
                } else {
                    &mut bin.accessors
                };
                list[i][key] = value;
            });
            assert!(refused.contains(said), "{refused}, not {said}");
        }
        // Sparse with no array of its own: only its count says how long it is.
        let refused = refusal(|_, bin| {
            let at = json!({ "bufferView": 0, "componentType": UNSIGNED_BYTE });
            bin.accessors[0] = json!({
                "componentType": FLOAT, "count": u64::MAX, "type": "VEC3",
                "sparse": { "count": 1, "indices": at, "values": at },
            });
        });
        assert!(refused.contains("accessor 0 has no data"), "{refused}");
    }

    /// A GLB of `chunks`, each a name and its bytes.
    fn glb(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut glb = [&b"glTF"[..], &2u32.to_le_bytes(), &0u32.to_le_bytes()].concat();
        for (name, bytes) in chunks {
            glb.extend((bytes.len() as u32).to_le_bytes());
            glb.extend([&name[..], bytes].concat());
        }
        glb
    }

    #[test]
    fn a_glb_is_its_json_and_its_own_buffer() {
        let whole = glb(&[(b"JSON", b"{ }"), (b"BIN\0", b"Fake")]);
        assert_eq!(parts(&whole).unwrap(), (&b"{ }"[..], Some(&b"Fake"[..])));
        let bare = glb(&[(b"JSON", b"{ }")]);
        assert_eq!(parts(&bare).unwrap(), (&b"{ }"[..], None));
        assert_eq!(parts(b"{ }").unwrap(), (&b"{ }"[..], None));
        for cut in (4..whole.len()).filter(|&cut| cut != bare.len()) {
            assert!(parts(&whole[..cut]).is_err(), "{cut}");
        }
        let error = parts(&glb(&[(b"BIN\0", b"Fake")])).unwrap_err();
        assert_eq!(error.to_string(), "no JSON chunk");
        let mut first = whole;
        first[4] = 1;
        let error = parts(&first).unwrap_err();
        assert_eq!(error.to_string(), "a GLB of version 1, not 2");
    }

    /// A buffer is named as a URL is, a space as `%20`. One inside the JSON,
    /// a missing one and an extension the mesh may need are refused.
    #[test]
    fn a_file_opens_with_the_buffer_beside_it() {
        let dir = scratch::dir("zootr-scene");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("My Fake.bin"), b"Fake").unwrap();
        let open = |doc: Value| {
            std::fs::write(dir.join("Fake.gltf"), doc.to_string()).unwrap();
            Scene::open(&dir.join("Fake.gltf"))
        };
        let buffer = |uri: Value| json!({ "buffers": [uri] });
        let scene = open(buffer(json!({ "uri": "My%20Fake.bin" }))).unwrap();
        assert_eq!(scene.buffers, [b"Fake"]);
        for (doc, said) in [
            (
                buffer(json!({ "uri": "data:;base64,AA==" })),
                "an embedded buffer",
            ),
            (buffer(json!({})), "no binary chunk"),
            (buffer(json!({ "uri": "None.bin" })), "None.bin"),
            (
                json!({ "extensionsRequired": ["FAKE_packed"] }),
                "FAKE_packed",
            ),
        ] {
            let refused = format!("{:#}", open(doc).err().unwrap());
            assert!(refused.contains(said), "{refused}, not {said}");
        }
    }

    #[test]
    fn a_tangent_across_lies_flat_to_its_normal() {
        for n in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]] {
            let t = across(n);
            let dot: f32 = (0..3).map(|k| n[k] * t[k]).sum();
            let len: f32 = (0..3).map(|k| t[k] * t[k]).sum::<f32>().sqrt();
            assert!(dot.abs() < 1e-6 && (len - 1.0).abs() < 1e-6, "{n:?} {t:?}");
        }
    }
}
