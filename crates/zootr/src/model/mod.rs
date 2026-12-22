//! A model of the game's as glTF, for editing outside it: its skeleton in
//! bind pose, each shape a skinned mesh, and each material's albedo.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::{Affine, SkinnedVertex};
use ounce_romfs::Romfs;
use serde_json::{Value, json};

use crate::colors::model::is_albedo;

mod import;
pub(crate) use import::flat;
pub use import::{Imported, Map, import};

/// What [`export`] wrote.
#[derive(Debug, PartialEq)]
pub struct Exported {
    pub joints: usize,
    pub meshes: usize,
    pub images: usize,
    /// Albedos the materials name with no texture file of that name.
    pub missing: Vec<String>,
}

/// A model's path in the romfs: `MODEL` as given when it names a folder,
/// else the model of that name (`Fake_Model` →
/// `Model/Fake_Model.Fake_Model.bfres.zs`).
pub fn path(model: &str) -> String {
    if model.contains('/') {
        model.to_owned()
    } else {
        model_path(model)
    }
}

/// The model named `name` in its own model project.
pub fn model_path(name: &str) -> String {
    model_file(name, name)
}

/// Model `fmdb`'s file in model project `project`.
pub fn model_file(project: &str, fmdb: &str) -> String {
    format!("Model/{project}.{fmdb}.bfres.zs")
}

/// Texture `kind` of the model named `name`.
pub fn texture_path(name: &str, kind: &str) -> String {
    format!("Tex/Mt_{name}_{kind}.bntx.zs")
}

/// The model at `model` (see [`path`]) in the dump at `dump`, written to
/// `out` as glTF JSON, with its buffer beside it (`out` as `.bin`) and each
/// albedo as a PNG named for its texture. A shape is its finest level of
/// detail.
pub fn export(romfs: &Romfs, dump: &Path, model: &str, out: &Path) -> Result<Exported> {
    let rel = path(model);
    let data = read_all(romfs, dump, std::slice::from_ref(&rel))?
        .remove(&rel)
        .with_context(|| format!("no {rel} in the dump"))?;
    let tex = |name: &str| format!("Tex/{name}.bntx.zs");
    let albedos: Vec<String> = (ounce_formats::materials(&data)?.iter())
        .filter_map(|m| m.textures.iter().find(|t| is_albedo(t)))
        .map(|t| plain(t).map(tex))
        .collect::<Result<_>>()?;
    let found = read_all(romfs, dump, &albedos)?;
    let dir = out.parent().unwrap_or(Path::new("."));
    let bin_name = out.with_extension("bin");
    let bin_name = bin_name
        .file_name()
        .context("no file name")?
        .to_string_lossy();
    let (doc, bin, images) = gltf(&data, &bin_name, |albedo| {
        let file = found.get(&tex(albedo))?;
        Some(ounce_formats::top_level(file).and_then(|t| crate::sprites::png(&t)))
    })?;
    std::fs::write(dir.join(&*bin_name), bin)?;
    for (name, png) in &images {
        std::fs::write(dir.join(format!("{name}.png")), png)?;
    }
    std::fs::write(out, serde_json::to_vec_pretty(&doc)?)?;
    let mut missing: Vec<String> = (albedos.into_iter())
        .filter(|a| !found.contains_key(a))
        .collect();
    missing.dedup();
    let count = |key: &str| doc[key].as_array().map_or(0, Vec::len);
    Ok(Exported {
        joints: count("nodes") - count("meshes"),
        meshes: count("meshes"),
        images: images.len(),
        missing,
    })
}

/// `name`, refused unless it's one plain file name: each albedo's PNG is
/// written beside the glTF under its texture's name, which comes from the
/// model.
fn plain(name: &str) -> Result<&str> {
    let bad = name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']);
    anyhow::ensure!(!bad, "a texture named {name:?}: not a plain file name");
    Ok(name)
}

/// Each of `rels` the dump has, decompressed: from the extracted cache
/// where it holds the file, the rest in one walk of the dump itself.
fn read_all(romfs: &Romfs, dump: &Path, rels: &[String]) -> Result<HashMap<String, Vec<u8>>> {
    let mut found: HashMap<String, Vec<u8>> = (rels.iter())
        .filter_map(|r| Some((r.clone(), romfs.read(r).ok()?)))
        .collect();
    let rest: Vec<&String> = rels.iter().filter(|r| !found.contains_key(*r)).collect();
    if !rest.is_empty() {
        crate::game::each_where(
            dump,
            |p| rest.iter().any(|r| *r == p),
            |rel, raw| {
                let data = romfs.dicts().decompress(&rel, &raw)?;
                found.insert(rel, data);
                Ok(())
            },
        )?;
    }
    Ok(found)
}

type Png = Result<Vec<u8>>;
/// A glTF: its JSON, its buffer, and each image by name.
type Gltf = (Value, Vec<u8>, Vec<(String, Vec<u8>)>);

/// The glTF of the model `data`, its buffer named `bin_name` in the JSON,
/// with each albedo `albedo` could encode.
fn gltf(data: &[u8], bin_name: &str, albedo: impl Fn(&str) -> Option<Png>) -> Result<Gltf> {
    let skeleton = ounce_formats::skeleton(data)?;
    let shapes = ounce_formats::shapes_of(data)?;
    let materials = ounce_formats::materials(data)?;
    let mut bin = Bin::default();

    let mut nodes: Vec<Value> = Vec::new();
    for (i, name) in skeleton.names.iter().enumerate() {
        let local = match skeleton.parents[i] {
            Some(p) => ounce_formats::multiply(
                &ounce_formats::invert(&skeleton.bones[p])?,
                &skeleton.bones[i],
            ),
            None => skeleton.bones[i],
        };
        let children: Vec<usize> = (0..skeleton.names.len())
            .filter(|&c| skeleton.parents[c] == Some(i))
            .collect();
        let mut node = json!({ "name": name, "matrix": column_major(&local) });
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        nodes.push(node);
    }
    let inverse: Vec<f32> = (skeleton.bones.iter())
        .map(|b| Ok(column_major(&ounce_formats::invert(b)?)))
        .collect::<Result<Vec<_>>>()?
        .concat();
    let inverse = bin.push(&floats(&inverse), FLOAT, skeleton.bones.len(), "MAT4", None);

    let mut images: Vec<(String, Vec<u8>)> = Vec::new();
    let mut gltf_materials: Vec<Value> = Vec::new();
    let mut material_of: HashMap<usize, usize> = HashMap::new();
    let mut meshes = Vec::new();
    for shape in &shapes {
        let lods = ounce_formats::skinned_lods(data, &shape.name)?;
        let lod = lods
            .first()
            .with_context(|| format!("{}: no mesh", shape.name))?;
        let material = match material_of.get(&shape.material) {
            Some(&m) => m,
            None => {
                let m = (materials.get(shape.material)).context("a material past the list")?;
                let mut entry = json!({ "name": m.name });
                let found = m.textures.iter().find(|t| is_albedo(t));
                if let Some((name, png)) = found.and_then(|t| Some((t, albedo(t)?))) {
                    let index = match images.iter().position(|(n, _)| n == name) {
                        Some(i) => i,
                        None => {
                            images.push((name.clone(), png?));
                            images.len() - 1
                        }
                    };
                    entry["pbrMetallicRoughness"] =
                        json!({ "baseColorTexture": { "index": index } });
                }
                gltf_materials.push(entry);
                material_of.insert(shape.material, gltf_materials.len() - 1);
                gltf_materials.len() - 1
            }
        };
        let attributes = mesh_attributes(&mut bin, &skeleton.names, &lod.vertices)?;
        let indices = (lod.indices.iter())
            .flat_map(|i| i.to_le_bytes())
            .collect::<Vec<_>>();
        let indices = bin.push(&indices, UNSIGNED_SHORT, lod.indices.len(), "SCALAR", None);
        meshes.push(json!({
            "name": shape.name,
            "primitives": [{ "attributes": attributes, "indices": indices, "material": material }],
        }));
        nodes.push(json!({ "name": shape.name, "mesh": meshes.len() - 1, "skin": 0 }));
    }

    let roots = (0..skeleton.names.len()).filter(|&i| skeleton.parents[i].is_none());
    let scene: Vec<usize> = roots.chain(skeleton.names.len()..nodes.len()).collect();
    let mut doc = json!({
        "asset": { "version": "2.0", "generator": "zootr model export" },
        "scene": 0,
        "scenes": [{ "nodes": scene }],
        "nodes": nodes,
        "skins": [{ "joints": (0..skeleton.names.len()).collect::<Vec<_>>(), "inverseBindMatrices": inverse }],
        "meshes": meshes,
        "materials": gltf_materials,
        "buffers": [{ "uri": bin_name, "byteLength": bin.bytes.len() }],
        "bufferViews": bin.views,
        "accessors": bin.accessors,
    });
    if !images.is_empty() {
        let uris: Vec<Value> = (images.iter())
            .map(|(n, _)| json!({ "uri": format!("{n}.png") }))
            .collect();
        let textures: Vec<Value> = (0..images.len()).map(|i| json!({ "source": i })).collect();
        doc["images"] = json!(uris);
        doc["textures"] = json!(textures);
    }
    Ok((doc, bin.bytes, images))
}

/// A mesh's vertex attributes, each pushed to `bin`: positions, normals,
/// tangents, UVs, and each vertex's bones (by index in `names`, which are
/// the skin's joints in order) and weights, four or eight slots.
fn mesh_attributes(bin: &mut Bin, names: &[String], vertices: &[SkinnedVertex]) -> Result<Value> {
    let n = vertices.len();
    let positions: Vec<f32> = vertices.iter().flat_map(|v| v.position).collect();
    let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in vertices {
        for k in 0..3 {
            min[k] = min[k].min(v.position[k]);
            max[k] = max[k].max(v.position[k]);
        }
    }
    let position = bin.push(&floats(&positions), FLOAT, n, "VEC3", Some((&min, &max)));
    let unit = |p: u32| {
        let [x, y, z, w] = ounce_formats::unpack(p);
        let len = (x * x + y * y + z * z).sqrt().max(1e-6);
        [x / len, y / len, z / len, if w < 0.0 { -1.0 } else { 1.0 }]
    };
    let normals: Vec<f32> = vertices
        .iter()
        .flat_map(|v| unit(v.normal)[..3].to_vec())
        .collect();
    let tangents: Vec<f32> = vertices.iter().flat_map(|v| unit(v.tangent)).collect();
    let uvs: Vec<f32> = vertices.iter().flat_map(|v| v.uv).collect();
    let mut attributes = json!({
        "POSITION": position,
        "NORMAL": bin.push(&floats(&normals), FLOAT, n, "VEC3", None),
        "TANGENT": bin.push(&floats(&tangents), FLOAT, n, "VEC4", None),
        "TEXCOORD_0": bin.push(&floats(&uvs), FLOAT, n, "VEC2", None),
    });
    let slots = vertices
        .iter()
        .map(|v| v.skin.len())
        .max()
        .unwrap_or(1)
        .div_ceil(4)
        * 4;
    let mut joints = Vec::with_capacity(n * slots);
    let mut weights = Vec::with_capacity(n * slots);
    for v in vertices {
        let total: f32 = v.skin.iter().map(|(_, w)| w).sum::<f32>().max(1e-6);
        for k in 0..slots {
            let (joint, weight) = match v.skin.get(k) {
                Some((bone, w)) => {
                    let j = (names.iter().position(|n| n == bone))
                        .with_context(|| format!("no bone {bone}"))?;
                    (j as u16, w / total)
                }
                None => (0, 0.0),
            };
            joints.push(joint);
            weights.push(weight);
        }
    }
    for set in 0..slots / 4 {
        let pick = |k: usize| k % slots / 4 == set;
        let j: Vec<u8> = (joints.iter().enumerate())
            .filter(|(k, _)| pick(*k))
            .flat_map(|(_, j)| j.to_le_bytes())
            .collect();
        let w: Vec<f32> = (weights.iter().enumerate())
            .filter(|(k, _)| pick(*k))
            .map(|(_, w)| *w)
            .collect();
        attributes[format!("JOINTS_{set}")] = json!(bin.push(&j, UNSIGNED_SHORT, n, "VEC4", None));
        attributes[format!("WEIGHTS_{set}")] = json!(bin.push(&floats(&w), FLOAT, n, "VEC4", None));
    }
    Ok(attributes)
}

const UNSIGNED_SHORT: u32 = 5123;
const FLOAT: u32 = 5126;

/// The buffer as it fills: its bytes, and a view and accessor for each
/// array pushed to it.
#[derive(Default)]
struct Bin {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Bin {
    /// `bytes` as `count` elements of `kind`, each of `component` type,
    /// and the new accessor's index. `bounds` is the min and max a
    /// position accessor must carry.
    fn push(
        &mut self,
        bytes: &[u8],
        component: u32,
        count: usize,
        kind: &str,
        bounds: Option<(&[f32; 3], &[f32; 3])>,
    ) -> usize {
        while !self.bytes.len().is_multiple_of(4) {
            self.bytes.push(0);
        }
        self.views.push(
            json!({ "buffer": 0, "byteOffset": self.bytes.len(), "byteLength": bytes.len() }),
        );
        self.bytes.extend_from_slice(bytes);
        let mut accessor = json!({
            "bufferView": self.views.len() - 1,
            "componentType": component,
            "count": count,
            "type": kind,
        });
        if let Some((min, max)) = bounds {
            accessor["min"] = json!(min);
            accessor["max"] = json!(max);
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }
}

fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|f| f.to_le_bytes()).collect()
}

/// `m` as glTF's 4×4 column-major list.
fn column_major(m: &Affine) -> Vec<f32> {
    (0..4)
        .flat_map(|c| [m[0][c], m[1][c], m[2][c], if c == 3 { 1.0 } else { 0.0 }])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colors::files::{ADULT, CHILD};

    #[test]
    fn a_name_alone_is_a_model_of_that_name() {
        assert_eq!(path("Fake_Model"), "Model/Fake_Model.Fake_Model.bfres.zs");
        assert_eq!(path("Model/Fake.bfres.zs"), "Model/Fake.bfres.zs");
    }

    #[test]
    fn a_texture_name_stays_a_plain_file_name() {
        assert!(plain("Fake_Tile_Alb").is_ok());
        for bad in ["", ".", "..", "../Fake_Alb", "/tmp/Fake_Alb", "Fake\\Alb"] {
            assert!(plain(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn column_major_lists_the_move_last() {
        let m = [
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0, 2.0],
            [0.0, 0.0, 1.0, 3.0],
        ];
        assert_eq!(&column_major(&m)[12..], &[1.0, 2.0, 3.0, 1.0]);
    }

    /// Each smooth matrix's inverse bind is its bone's bind place undone, as
    /// the skeleton reads it. Moving one to a bone with only a rigid matrix
    /// binds it there, and leaves the bone it stood for with none.
    #[test]
    fn a_smooth_matrix_moves_to_a_bone_with_only_a_rigid_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let data = romfs.read(ADULT).unwrap();
        let s = ounce_formats::skeleton(&data).unwrap();
        let unbound = |b: usize| ounce_formats::invert(&s.bones[b]).unwrap();
        let close = |a: &Affine, b: &Affine| {
            (a.iter().flatten().zip(b.iter().flatten())).all(|(x, y)| (x - y).abs() < 1e-4)
        };
        for (i, bind) in s.inverse_binds.iter().enumerate() {
            assert!(close(bind, &unbound(s.matrices[i])), "matrix {i}");
        }
        let (smooth, rigid) = s.matrices.split_at(s.smooth);
        let only_rigid = *rigid.iter().find(|b| !smooth.contains(b)).unwrap();
        let out = ounce_formats::move_smooth_matrix(&data, 0, &s.names[only_rigid]).unwrap();
        let after = ounce_formats::skeleton(&out).unwrap();
        assert_eq!(after.matrices[0], only_rigid);
        assert!(close(&after.inverse_binds[0], &unbound(only_rigid)));
        assert!(!after.matrices[..after.smooth].contains(&s.matrices[0]));
        assert_eq!(after.matrices[1..], s.matrices[1..]);
    }

    /// Every shape of Link's, read with its skin and written back, reads
    /// the same: every value a skinned vertex carries, positions to float
    /// precision (a shape on one bone moves them out of its space and back).
    #[test]
    fn links_shapes_write_back_as_they_read() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for link in [ADULT, CHILD] {
            let data = romfs.read(link).unwrap();
            for shape in ounce_formats::shapes_of(&data).unwrap() {
                let name = &shape.name;
                let before = ounce_formats::skinned_lods(&data, name).unwrap();
                let out = ounce_formats::replace_mesh_skinned(&data, name, &before).unwrap();
                let after = ounce_formats::skinned_lods(&out, name).unwrap();
                assert_eq!(before.len(), after.len(), "{link} {name}");
                for (b, a) in before.iter().zip(&after) {
                    assert_eq!(b.indices, a.indices, "{link} {name}");
                    assert_eq!(b.vertices.len(), a.vertices.len(), "{link} {name}");
                    for (vb, va) in b.vertices.iter().zip(&a.vertices) {
                        let moved = (0..3).map(|k| (vb.position[k] - va.position[k]).abs());
                        assert!(moved.fold(0.0, f32::max) < 1e-5, "{link} {name}");
                        let same = SkinnedVertex {
                            position: va.position,
                            ..vb.clone()
                        };
                        assert_eq!(&same, va, "{link} {name}");
                    }
                }
            }
        }
    }

    /// A vertex's heaviest bone sits near it: the skin's indices count
    /// through the skeleton's skinning matrices, as `skinned_lods` reads
    /// them. Read as raw bone numbers instead, a hand would hang from a
    /// foot.
    #[test]
    fn links_skin_names_bones_beside_their_vertices() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let data = romfs.read(ADULT).unwrap();
        let skeleton = ounce_formats::skeleton(&data).unwrap();
        let smooth = ounce_formats::shapes_of(&data)
            .unwrap()
            .into_iter()
            .filter(|s| s.skin > 1);
        for shape in smooth {
            let lods = ounce_formats::skinned_lods(&data, &shape.name).unwrap();
            let vertices = &lods[0].vertices;
            let far = vertices
                .iter()
                .map(|v| {
                    let (bone, _) = (v.skin.iter()).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                    let b = skeleton.bones[skeleton.bone(bone).unwrap()];
                    (0..3)
                        .map(|k| (b[k][3] - v.position[k]).powi(2))
                        .sum::<f32>()
                        .sqrt()
                })
                .sum::<f32>()
                / vertices.len() as f32;
            assert!(
                far < 0.2,
                "{}: heaviest bones {far} away on average",
                shape.name
            );
        }
    }

    #[test]
    fn link_exports_a_joint_per_bone_and_a_mesh_per_shape() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let data = romfs.read(ADULT).unwrap();
        let (doc, bin, _) = gltf(&data, "Fake.bin", |_| None).unwrap();
        let skeleton = ounce_formats::skeleton(&data).unwrap();
        let shapes = ounce_formats::shapes_of(&data).unwrap();
        assert_eq!(
            doc["skins"][0]["joints"].as_array().unwrap().len(),
            skeleton.names.len()
        );
        assert_eq!(doc["meshes"].as_array().unwrap().len(), shapes.len());
        assert_eq!(doc["buffers"][0]["byteLength"], bin.len());
        // The first shape's positions are its model-space vertices.
        let accessor = &doc["accessors"][doc["meshes"][0]["primitives"][0]["attributes"]["POSITION"]
            .as_u64()
            .unwrap() as usize];
        let view = &doc["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
        let at = view["byteOffset"].as_u64().unwrap() as usize;
        let first =
            [0, 1, 2].map(|k| f32::from_le_bytes(bin[at + 4 * k..][..4].try_into().unwrap()));
        let lods = ounce_formats::skinned_lods(&data, &shapes[0].name).unwrap();
        assert_eq!(first, lods[0].vertices[0].position);
    }
}
