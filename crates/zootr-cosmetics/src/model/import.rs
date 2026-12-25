//! A glTF's meshes back into a model of the game's, by a map file: each
//! mapped mesh replaces a shape, its textures become new files, and the
//! shader maps it lacks point at flat ones. The output is a folder in
//! romfs layout.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::SkinnedLod;
use ounce_romfs::Romfs;
use serde::Deserialize;

use super::scene::Scene;
use super::{path, plain, read_all};
use crate::colors::marked_kind;
use crate::paint::flat;
use crate::textures;

/// The map file: which glTF mesh replaces which shape, the textures that
/// come with them, and the shader maps they lack.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    #[serde(default)]
    pub mesh: Vec<MeshMap>,
    #[serde(default)]
    pub texture: Vec<TextureMap>,
    #[serde(default)]
    pub neutral: Neutral,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeshMap {
    pub gltf: String,
    pub shape: String,
}

/// An image (PNG or DDS, beside the map) drawn as a new texture named
/// `as`, which the model then samples in place of `replaces`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextureMap {
    pub image: PathBuf,
    pub replaces: String,
    #[serde(rename = "as")]
    pub to: String,
}

/// The kinds of shader map (`Rgh`, `AO`) each mapped shape's material
/// samples flat instead of its own.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Neutral {
    #[serde(default)]
    pub maps: Vec<String>,
}

/// What [`import`] wrote.
#[derive(Debug, PartialEq)]
pub struct Imported {
    pub meshes: usize,
    pub hidden: usize,
    pub textures: usize,
    pub neutral: usize,
    /// Every file written, by its romfs path.
    pub files: Vec<String>,
}

/// The mark a flat map's name takes, so it reads as made here, and the
/// one it takes where its letter is already an `n`.
const NEUTRAL_MARK: u8 = b'N';
const NEUTRAL_SPARE: u8 = b'M';

/// A flat map's name: `name` marked, apart from it in any case.
fn neutral_name(name: &str) -> Result<String> {
    marked_kind(name, NEUTRAL_MARK).or_else(|_| marked_kind(name, NEUTRAL_SPARE))
}

/// `data` with a smooth matrix for each bone a mesh on a shape weighed by
/// two or more bones names that has only a rigid one (an eyeball): each
/// moved from the lowest smooth matrix no mesh weighs. Every shape left
/// drawn is a mesh here, so nothing drawn weighs those.
fn smooth_for_every_skin<'a>(
    mut data: Vec<u8>,
    skins: impl Iterator<Item = (u8, &'a SkinnedLod)> + Clone,
) -> Result<Vec<u8>> {
    let s = ounce_formats::skeleton(&data)?;
    let weighed = |many: bool| -> BTreeSet<&str> {
        (skins.clone().filter(|&(skin, _)| !many || skin > 1))
            .flat_map(|(_, lod)| lod.vertices.iter().flat_map(|v| &v.skin))
            .filter(|(_, w)| *w > 0.0)
            .map(|(bone, _)| bone.as_str())
            .collect()
    };
    let smooth = &s.matrices[..s.smooth];
    let needed = (weighed(true).into_iter())
        .filter(|name| s.bone(name).is_some_and(|b| !smooth.contains(&b)));
    let all = weighed(false);
    let mut free = (0..s.smooth).filter(|&i| !all.contains(s.names[smooth[i]].as_str()));
    for bone in needed {
        let slot = free.next().context("no smooth matrix left to move")?;
        data = ounce_formats::move_smooth_matrix(&data, slot, bone)?;
    }
    Ok(data)
}

/// The model `base` (see [`path`]) with the meshes of the glTF at `gltf`
/// in place of its shapes, as the map at `map` says, written to `out` in
/// romfs layout with the textures it needs. Every shape the map doesn't
/// name is hidden.
pub fn import(romfs: &Romfs, base: &str, gltf: &Path, map: &Path, out: &Path) -> Result<Imported> {
    let text =
        std::fs::read_to_string(map).with_context(|| format!("reading {}", map.display()))?;
    let map_file: Map =
        toml::from_str(&text).with_context(|| format!("reading {}", map.display()))?;
    let beside = map.parent().unwrap_or(Path::new("."));
    // Each name becomes a file name under `out`.
    for t in &map_file.texture {
        plain(&t.replaces)?;
        plain(&t.to)?;
    }
    let rel = path(base);
    let mut data = read_all(romfs, std::slice::from_ref(&rel))?
        .remove(&rel)
        .with_context(|| format!("no {rel} in the dump"))?;
    let scene = Scene::open(gltf)?;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();

    once("shape", map_file.mesh.iter().map(|m| &*m.shape))?;
    once("new texture", map_file.texture.iter().map(|t| &*t.to))?;
    let shapes = ounce_formats::shapes_of(&data)?;
    let mut built = Vec::new();
    for m in &map_file.mesh {
        let shape = (shapes.iter().find(|s| s.name == m.shape))
            .with_context(|| format!("no shape {} in {rel}", m.shape))?;
        let existing = ounce_formats::skinned_lods(&data, &shape.name)?;
        let normal_w = existing
            .first()
            .and_then(|l| l.vertices.first())
            .map_or(0.0, |v| ounce_formats::unpack(v.normal)[3]);
        let mut lod = scene
            .mesh(&m.gltf, normal_w)
            .with_context(|| format!("glTF mesh {}", m.gltf))?;
        if shape.skin > 0 && lod.vertices.iter().any(|v| v.skin.is_empty()) {
            bail!(
                "glTF mesh {} has no skin, and shape {} needs one",
                m.gltf,
                m.shape
            );
        }
        if shape.skin == 1 {
            // A shape on one bone: each vertex hangs from its heaviest.
            for v in &mut lod.vertices {
                let top = v.skin.iter().max_by(|a, b| a.1.total_cmp(&b.1)).cloned();
                v.skin = top.map(|(bone, _)| vec![(bone, 1.0)]).unwrap_or_default();
            }
        }
        built.push((m, shape, vec![lod; existing.len()]));
    }
    let skins = built.iter().map(|(_, shape, lods)| (shape.skin, &lods[0]));
    data = smooth_for_every_skin(data, skins)?;
    for (m, shape, lods) in &built {
        data = ounce_formats::replace_mesh_skinned(&data, &shape.name, lods)
            .with_context(|| format!("glTF mesh {} on shape {}", m.gltf, m.shape))?;
    }
    let mapped: Vec<&str> = map_file.mesh.iter().map(|m| m.shape.as_str()).collect();
    let hidden: Vec<&str> = (shapes.iter())
        .map(|s| s.name.as_str())
        .filter(|s| !mapped.contains(s))
        .collect();
    for shape in &hidden {
        ounce_formats::hide_shape(&mut data, shape)?;
    }

    let wanted: Vec<String> = (map_file.texture.iter().map(|t| textures::path(&t.replaces)))
        .chain(
            neutral_sources(&data, &mapped, &map_file.neutral.maps)?
                .iter()
                .map(|n| textures::path(n)),
        )
        .collect();
    let templates = read_all(romfs, &wanted)?;
    let template = |name: &str| {
        (templates.get(&textures::path(name)))
            .with_context(|| format!("no texture file for {name}"))
    };

    for t in &map_file.texture {
        ensure!(
            t.to.len() == t.replaces.len(),
            "texture {}: `as` must be as long as {} ({} letters)",
            t.to,
            t.replaces,
            t.replaces.len()
        );
        let source = beside.join(&t.image);
        let (w, h, rgba) = image(&source).with_context(|| format!("image {}", source.display()))?;
        let file = template(&t.replaces)?;
        let top = ounce_formats::top_level(file)?;
        ensure!(
            (w, h) == (top.width, top.height),
            "image {} is {w}×{h}, {} is {}×{}: resize it to that",
            t.image.display(),
            t.replaces,
            top.width,
            top.height
        );
        let drawn = ounce_formats::redraw(file, &rgba, |_, _| false)?;
        files.insert(
            textures::path(&t.to),
            ounce_formats::rename(&drawn, &t.replaces, &t.to)?,
        );
        data = ounce_formats::rename(&data, &t.replaces, &t.to)?;
    }

    let neutral = neutral_sources(&data, &mapped, &map_file.neutral.maps)?;
    for name in &neutral {
        let file = template(name)?;
        let top = ounce_formats::top_level(file)?;
        let flat = flat(kind_of(name), &top.rgba).repeat(top.width * top.height);
        let drawn = ounce_formats::redraw(file, &flat, |_, _| false)?;
        let to = neutral_name(name)?;
        files.insert(
            textures::path(&to),
            ounce_formats::rename(&drawn, name, &to)?,
        );
        data = ounce_formats::rename(&data, name, &to)?;
    }

    files.insert(rel, data);
    for (rel, contents) in &files {
        let at = out.join(rel);
        std::fs::create_dir_all(at.parent().context("no parent")?)?;
        std::fs::write(&at, romfs.dicts().compress(rel, contents)?)
            .with_context(|| format!("writing {}", at.display()))?;
    }
    Ok(Imported {
        meshes: map_file.mesh.len(),
        hidden: hidden.len(),
        textures: map_file.texture.len(),
        neutral: neutral.len(),
        files: files.into_keys().collect(),
    })
}

/// Each texture of a kind in `kinds` (by its name's last part: `_Rgh`)
/// that a material of a shape in `shapes` samples, once each.
fn neutral_sources(data: &[u8], shapes: &[&str], kinds: &[String]) -> Result<Vec<String>> {
    if kinds.is_empty() {
        return Ok(Vec::new());
    }
    let materials = ounce_formats::materials(data)?;
    let mut out: Vec<String> = Vec::new();
    for shape in ounce_formats::shapes_of(data)? {
        if !shapes.contains(&shape.name.as_str()) {
            continue;
        }
        let material = materials
            .get(shape.material)
            .context("a material past the list")?;
        for t in &material.textures {
            let kind = t.rsplit_once('_').map(|(_, k)| k);
            if kind.is_some_and(|k| kinds.iter().any(|w| w == k)) && !out.contains(t) {
                out.push(t.clone());
            }
        }
    }
    Ok(out)
}

/// A texture name's kind, its last part (`_Rgh`).
fn kind_of(name: &str) -> &str {
    name.rsplit_once('_').map_or("", |(_, k)| k)
}

/// An image file's width, height and texels as RGBA8: a PNG, or a DDS by
/// its extension.
fn image(path: &Path) -> Result<(usize, usize, Vec<u8>)> {
    let bytes = std::fs::read(path)?;
    let dds = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dds"));
    if dds {
        return ounce_formats::dds_rgba(&bytes);
    }
    let mut reader = crate::vision::reader8(&bytes)?;
    let (buf, info) = crate::vision::frame8(&mut reader)?;
    let samples = info.color_type.samples();
    let (w, h) = (info.width as usize, info.height as usize);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let p = &buf[y * info.line_size + x * samples..][..samples];
            rgba.extend_from_slice(&match samples {
                1 => [p[0], p[0], p[0], 255],
                2 => [p[0], p[0], p[0], p[1]],
                3 => [p[0], p[1], p[2], 255],
                _ => [p[0], p[1], p[2], p[3]],
            });
        }
    }
    Ok((w, h, rgba))
}

/// Refuses a map that names one `kind` twice: only the last would show.
fn once<'a>(kind: &str, names: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = HashSet::new();
    for name in names {
        ensure!(seen.insert(name), "the map gives the {kind} {name} twice");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::actor;
    use ounce_formats::SkinnedVertex;
    use serde_json::{Value, json};

    /// A folder of its own for one test, emptied.
    fn scratch(name: &str) -> scratch::Scratch {
        let dir = scratch::dir(&format!("zootr-import-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A model of few and small shapes, on one bone and on several.
    fn base() -> String {
        path(actor::ENEMY_GUAY.get())
    }

    /// The Guay exported into `dir` as `Fake.gltf`, its JSON passed through
    /// `edit` first, and its model.
    fn exported(romfs: &Romfs, dir: &Path, edit: impl FnOnce(&mut Value)) -> Vec<u8> {
        let data = romfs.read(&base()).unwrap();
        let (mut doc, bin, _) = super::super::gltf(&data, "Fake.bin", |_| None).unwrap();
        edit(&mut doc);
        std::fs::write(dir.join("Fake.bin"), bin).unwrap();
        std::fs::write(dir.join("Fake.gltf"), serde_json::to_vec(&doc).unwrap()).unwrap();
        data
    }

    /// [`import`] of `dir`'s glTF onto the Guay by the map `map`, into
    /// `dir/out`.
    fn run(romfs: &Romfs, dir: &Path, map: &str) -> Result<Imported> {
        std::fs::write(dir.join("map.toml"), map).unwrap();
        let (gltf, map, out) = (dir.join("Fake.gltf"), dir.join("map.toml"), dir.join("out"));
        import(romfs, &base(), &gltf, &map, &out)
    }

    /// The model [`run`] wrote into `dir`.
    fn made(romfs: &Romfs, dir: &Path) -> Vec<u8> {
        let raw = std::fs::read(dir.join("out").join(base())).unwrap();
        romfs.dicts().decompress(&base(), &raw).unwrap()
    }

    /// A map putting each of `pairs` (glTF mesh, shape) in place.
    fn meshes(pairs: &[(&str, &str)]) -> String {
        (pairs.iter())
            .map(|(g, s)| format!("[[mesh]]\ngltf = \"{g}\"\nshape = \"{s}\"\n"))
            .collect()
    }

    /// A model exported and imported back, every shape onto itself, reads as
    /// it did: each shape's finest level, to what glTF's floats and the
    /// stored integers keep.
    #[test]
    fn a_model_imports_back_as_it_exported() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch("identity");
        let data = exported(&romfs, &dir, |_| {});
        let shapes = ounce_formats::shapes_of(&data).unwrap();
        let names: Vec<(&str, &str)> = shapes.iter().map(|s| (&*s.name, &*s.name)).collect();
        let done = run(&romfs, &dir, &meshes(&names)).unwrap();
        assert_eq!((done.meshes, done.hidden), (shapes.len(), 0));
        let out = made(&romfs, &dir);
        let near = |a: f32, b: f32, by: f32| (a - b).abs() <= by;
        for shape in &shapes {
            let name = &shape.name;
            let before = &ounce_formats::skinned_lods(&data, name).unwrap()[0];
            let after = ounce_formats::skinned_lods(&out, name).unwrap();
            assert!(
                after.iter().all(|l| l == &after[0]),
                "{name}: levels differ"
            );
            assert_eq!(before.indices, after[0].indices, "{name}");
            for (b, a) in before.vertices.iter().zip(&after[0].vertices) {
                assert!(
                    (0..3).all(|k| near(b.position[k], a.position[k], 1e-4)),
                    "{name}"
                );
                assert!((0..2).all(|k| near(b.uv[k], a.uv[k], 1e-4)), "{name}");
                for (sb, sa) in [(b.normal, a.normal), (b.tangent, a.tangent)] {
                    let (ub, ua) = (ounce_formats::unpack(sb), ounce_formats::unpack(sa));
                    assert!(
                        (0..3).all(|k| near(ub[k], ua[k], 3.0 / 511.0)),
                        "{name}: {ub:?} {ua:?}"
                    );
                }
                let weighed = |v: &SkinnedVertex| -> Vec<(String, f32)> {
                    let mut s: Vec<_> = v.skin.iter().filter(|s| s.1 > 0.0).cloned().collect();
                    s.sort_by(|x, y| x.0.cmp(&y.0));
                    s
                };
                let (wb, wa) = (weighed(b), weighed(a));
                assert_eq!(wb.len(), wa.len(), "{name}: {wb:?} {wa:?}");
                for (x, y) in wb.iter().zip(&wa) {
                    assert!(
                        x.0 == y.0 && near(x.1, y.1, 2.0 / 255.0),
                        "{name}: {wb:?} {wa:?}"
                    );
                }
            }
            // What the glTF doesn't carry, like vertex colours, comes back too,
            // but for twins: vertices alike but for colour can swap theirs.
            for a in ounce_formats::attributes(&data, name).unwrap() {
                if !a.name.starts_with("_c") {
                    continue;
                }
                let colors = |d: &[u8]| ounce_formats::attribute(d, name, &a.name).unwrap();
                let n = before.vertices.len();
                let (x, y) = (colors(&data), colors(&out));
                let alike = |p: &SkinnedVertex, q: &SkinnedVertex| {
                    (p.position, p.uv, p.normal) == (q.position, q.uv, q.normal)
                };
                let vs = &before.vertices;
                for i in (0..n).filter(|&i| x[i] != y[i]) {
                    assert!(
                        (0..n).any(|j| j != i && alike(&vs[i], &vs[j]) && x[j] == y[i]),
                        "{name}: {} of vertex {i}",
                        a.name
                    );
                }
            }
        }
    }

    #[test]
    fn a_shape_or_a_texture_given_twice_is_refused() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch("twice");
        let data = exported(&romfs, &dir, |_| {});
        let first = ounce_formats::shapes_of(&data).unwrap()[0].name.clone();
        let mesh = meshes(&[(&first, &first)]);
        let twice = run(&romfs, &dir, &mesh.repeat(2)).unwrap_err();
        assert!(twice.to_string().contains(&first), "{twice:#}");
        let texture =
            "[[texture]]\nimage = \"new.png\"\nreplaces = \"Fake_Alb\"\nas = \"Fake_New\"\n";
        let twice = run(&romfs, &dir, &format!("{mesh}{}", texture.repeat(2))).unwrap_err();
        assert!(twice.to_string().contains("Fake_New"), "{twice:#}");
    }

    #[test]
    fn a_shape_the_map_leaves_out_is_hidden() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch("hidden");
        let data = exported(&romfs, &dir, |_| {});
        let shapes = ounce_formats::shapes_of(&data).unwrap();
        let first = &*shapes[0].name;
        let done = run(&romfs, &dir, &meshes(&[(first, first)])).unwrap();
        assert_eq!(done.hidden, shapes.len() - 1);
        let out = made(&romfs, &dir);
        assert!(
            ounce_formats::triangles(&out, &shapes[1].name)
                .unwrap()
                .is_empty()
        );
        assert!(!ounce_formats::triangles(&out, first).unwrap().is_empty());
    }

    /// A texture drawn from an image lands as a new file under its new
    /// name, and the model samples it; a neutral kind gets a flat copy.
    #[test]
    fn a_texture_and_a_flat_map_land_as_new_files() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch("textures");
        let data = exported(&romfs, &dir, |_| {});
        let shapes = ounce_formats::shapes_of(&data).unwrap();
        let materials = ounce_formats::materials(&data).unwrap();
        // A shape whose albedo and roughness maps both have files.
        let (shape, albedo, size) = (shapes.iter())
            .find_map(|s| {
                let t = &materials[s.material].textures;
                let albedo = t.iter().find(|t| crate::colors::model::is_albedo(t))?;
                t.iter().find(|t| t.ends_with("_Rgh"))?;
                let file = romfs.read(&textures::path(albedo)).ok()?;
                let top = ounce_formats::top_level(&file).ok()?;
                Some((s.name.clone(), albedo.clone(), (top.width, top.height)))
            })
            .unwrap();
        let to = crate::colors::marked(&albedo, b'Q').unwrap();
        let texture = ounce_formats::Texture {
            name: String::new(),
            width: size.0,
            height: size.1,
            rgba: [200, 30, 90, 255].repeat(size.0 * size.1),
        };
        std::fs::write(dir.join("new.png"), crate::pictures::png(&texture).unwrap()).unwrap();
        let map = format!(
            "{}[[texture]]\nimage = \"new.png\"\nreplaces = \"{albedo}\"\nas = \"{to}\"\n[neutral]\nmaps = [\"Rgh\"]\n",
            meshes(&[(&shape, &shape)])
        );
        let done = run(&romfs, &dir, &map).unwrap();
        assert!(done.neutral >= 1);
        assert!(
            done.files.contains(&textures::path(&to)),
            "{:?}",
            done.files
        );
        let drawn = std::fs::read(dir.join("out").join(textures::path(&to))).unwrap();
        let drawn = romfs.dicts().decompress("Tex/x.bntx.zs", &drawn).unwrap();
        let top = ounce_formats::top_level(&drawn).unwrap();
        assert_eq!(top.name, to);
        let out = made(&romfs, &dir);
        let after = ounce_formats::materials(&out).unwrap();
        let material = &after[shapes.iter().find(|s| s.name == shape).unwrap().material];
        assert!(material.textures.contains(&to));
        assert!(
            material
                .textures
                .iter()
                .any(|t| t.ends_with(&format!("{}_Rgh", NEUTRAL_MARK as char))),
            "{:?}",
            material.textures
        );
    }

    /// Each refusal names what it's about.
    #[test]
    fn a_bad_map_or_gltf_is_refused_by_name() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch("refused");
        let data = exported(&romfs, &dir, |_| {});
        let shapes = ounce_formats::shapes_of(&data).unwrap();
        let (skinned, rigid_free) = (
            &*shapes.iter().find(|s| s.skin > 1).unwrap().name,
            &*shapes[0].name,
        );
        let error = |map: &str| format!("{:#}", run(&romfs, &dir, map).unwrap_err());
        assert!(error(&meshes(&[("Fake_Mesh", rigid_free)])).contains("no mesh Fake_Mesh"));
        assert!(error(&meshes(&[(rigid_free, "Fake_Shape")])).contains("no shape Fake_Shape"));

        // A texture's new name of another length, and an image of another size.
        let albedo = (ounce_formats::materials(&data).unwrap().iter())
            .flat_map(|m| m.textures.clone())
            .find(|t| crate::colors::model::is_albedo(t) && romfs.read(&textures::path(t)).is_ok())
            .unwrap();
        let tiny = ounce_formats::Texture {
            name: String::new(),
            width: 2,
            height: 2,
            rgba: vec![0; 16],
        };
        std::fs::write(dir.join("tiny.png"), crate::pictures::png(&tiny).unwrap()).unwrap();
        let texture = |to: &str| {
            format!("[[texture]]\nimage = \"tiny.png\"\nreplaces = \"{albedo}\"\nas = \"{to}\"\n")
        };
        assert!(error(&texture("Fake")).contains("must be as long"));
        let outside = format!("../{}", &albedo[3..]);
        assert!(error(&texture(&outside)).contains("not a plain file name"));
        let same_length = crate::colors::marked(&albedo, b'Q').unwrap();
        assert!(error(&texture(&same_length)).contains("resize it to"));

        // Bones the skeleton doesn't have.
        exported(&romfs, &dir, |doc| {
            for joint in doc["skins"][0]["joints"].clone().as_array().unwrap() {
                let j = joint.as_u64().unwrap() as usize;
                doc["nodes"][j]["name"] = json!(format!("Fake_Bone{j}"));
            }
        });
        let refused = error(&meshes(&[(skinned, skinned)]));
        assert!(
            refused.contains("no bone Fake_Bone") && refused.contains(skinned),
            "{refused}"
        );
    }

    #[test]
    fn a_map_reads_its_meshes_textures_and_neutral_maps() {
        let map: Map = toml::from_str(
            r#"
            [[mesh]]
            gltf = "Mesh_9"
            shape = "Fake_Shape"

            [[texture]]
            image = "000.dds"
            replaces = "Fake_Tile_Alb"
            as = "Fake_Tile_Blb"

            [neutral]
            maps = ["Rgh", "AO"]
            "#,
        )
        .unwrap();
        assert_eq!(map.mesh[0].shape, "Fake_Shape");
        assert_eq!(map.texture[0].to, "Fake_Tile_Blb");
        assert_eq!(map.neutral.maps, ["Rgh", "AO"]);
        assert!(toml::from_str::<Map>("[[mesh]]\ngltf = \"a\"\nshape = \"b\"\nextra = 1").is_err());
    }

    #[test]
    fn a_flat_map_is_marked_apart_from_its_name_in_any_case() {
        assert_eq!(neutral_name("Fake_Adult_Rgh").unwrap(), "Fake_AdulN_Rgh");
        assert_eq!(neutral_name("Fake_Goron_Rgh").unwrap(), "Fake_GoroM_Rgh");
    }

    #[test]
    fn flat_maps_keep_their_neutrals_or_the_replaced_maps_median() {
        let map = [[10, 200, 0, 255], [20, 220, 0, 255], [250, 0, 0, 255]].concat();
        // A normal map keeping x in RGB and y in alpha, as the game's ASTC
        // ones do: a flat normal there is 127 in all four.
        let normals = [
            [127, 127, 127, 127],
            [127, 127, 127, 127],
            [90, 90, 90, 200],
        ]
        .concat();
        assert_eq!(flat(kind_of("Fake_Body_Nrm"), &normals), [127; 4]);
        assert_eq!(flat(kind_of("Fake_Body_AO"), &map), [255; 4]);
        assert_eq!(flat(kind_of("Fake_Body_Mtl"), &map), [0, 0, 0, 255]);
        assert_eq!(flat(kind_of("Fake_Body_Rgh"), &map), [20, 200, 0, 255]);
    }
}
