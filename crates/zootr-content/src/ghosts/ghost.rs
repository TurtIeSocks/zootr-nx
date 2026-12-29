//! A person's face as a Poe's ghost: the head cut from their own model
//! ([`super::face`]) drawn by the Poe's spirit, whose shader glows through
//! it. The spirit draws one mesh with one material, so the face's shapes
//! become one mesh, and the pictures they were colored by become one
//! picture, each in a cell of its own. The spirit's own face is dark in two
//! maps, where it glows and where light reaches: there the person's is
//! drawn, by how light each texel of it was.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::vec3::{bounds, cross, length, normalized, sub};
use ounce_formats::{
    SkinnedLod, SkinnedVertex, Texture, attribute, materials, pack, posed_normals, posed_vertices,
    redraw, rename, rename_keeping, rename_whole, replace_mesh_skinned, set_param, shapes_of,
    skeleton, skinned_lods, top_level, triangles, unpack,
};
use ounce_romfs::{ModBuilder, Romfs};

use crate::foreign::glowing;
use crate::known::{ItemName, field, item};
use crate::paint::{Color, flat, sample};
use crate::paths::model_path;
use crate::small::{SIZE, SOUL, Small};
use crate::textures;

/// The spirit, and the material it draws with.
const HOST: &ItemName = item::OBJ_SPIRIT_POE;

/// What each ghost's name starts with, as long as the spirit's with four
/// digits.
const GHOST: &str = "Npc_Rando_";

/// The maps that draw the face, the darkest and lightest each goes, and how
/// many texels a side share one light. The glow carries the detail, so where
/// light reaches is drawn coarse: a fraction of the file.
const DRAWN: [(&str, [f32; 2], usize); 3] = [
    ("Alb", [40.0, 110.0], 1),
    ("Emm", [40.0, 255.0], 1),
    ("AO", [30.0, 255.0], 4),
];
/// The maps every ghost shares, flat: the spirit's fit its own mesh.
const FLAT: [&str; 2] = ["Nrm", "Rgh"];

/// The point the spirit's glow comes from, in the model's space, by its
/// name's hash.
const GLOWS_FROM: u64 = 0xd3e8_3f1e_e98e_d582;

/// How far into its cell a picture starts, in texels.
const EDGE: f32 = 3.0;

/// Below this a picture's texel is cut out: between a lash's hairs.
const SEEN: f32 = 100.0;

/// How often a triangle partly cut out is split in four, to keep the seen
/// ones.
const SPLITS: u32 = 1;

#[derive(Clone, Copy)]
pub(super) struct Corner {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Where it is in the picture that cuts it out.
    cut: [f32; 2],
}

/// One material's part of a face: its triangles and its picture.
pub(super) struct Part {
    /// Whether it's the face's skin.
    skin: bool,
    pub tris: Vec<[Corner; 3]>,
    pub picture: Texture,
    lo: [f32; 2],
    hi: [f32; 2],
}

impl Part {
    fn weight(&self) -> f32 {
        let area = |t: &[Corner; 3]| length(cross(sub(t[1].at, t[0].at), sub(t[2].at, t[0].at)));
        self.tris.iter().map(area).sum::<f32>().sqrt()
    }
}

/// `picture` at `uv`, repeated past its edges.
pub(super) fn texel(picture: &Texture, uv: [f32; 2]) -> [f32; 4] {
    sample(picture, uv[0].rem_euclid(1.0), uv[1].rem_euclid(1.0))
}

/// How much of `picture` is there at `uv`. A clear BC1 texel is decoded as
/// solid black, which no feather or hair is.
fn seen(picture: &Texture, uv: [f32; 2]) -> f32 {
    match texel(picture, uv) {
        [0.0, 0.0, 0.0, _] => 0.0,
        [.., alpha] => alpha,
    }
}

/// `a` and `b`'s middle.
fn between(a: &Corner, b: &Corner) -> Corner {
    let normal = [0, 1, 2].map(|k| a.normal[k] + b.normal[k]);
    Corner {
        at: [0, 1, 2].map(|k| (a.at[k] + b.at[k]) / 2.0),
        normal: normalized(normal),
        uv: [0, 1].map(|k| (a.uv[k] + b.uv[k]) / 2.0),
        cut: [0, 1].map(|k| (a.cut[k] + b.cut[k]) / 2.0),
    }
}

impl Part {
    /// Adds what of `tri` `picture` doesn't cut out, split up to `splits`
    /// times where it cuts some.
    fn add_seen(&mut self, tri: [Corner; 3], picture: &Texture, splits: u32) {
        let [a, b, c] = &tri;
        let [ab, bc, ca] = [between(a, b), between(b, c), between(c, a)];
        let quarters = [[*a, ab, ca], [ab, *b, bc], [ca, bc, *c], [ab, bc, ca]];
        let middle =
            |t: &[Corner; 3]| [0, 1].map(|k| t.iter().map(|c| c.cut[k]).sum::<f32>() / 3.0);
        let alphas = quarters.map(|q| seen(picture, middle(&q)));
        let kept = alphas.iter().filter(|a| **a >= SEEN).count();
        if kept == quarters.len() {
            self.tris.push(tri);
        } else if splits > 0 {
            quarters
                .into_iter()
                .for_each(|q| self.add_seen(q, picture, splits - 1));
        } else if alphas.iter().sum::<f32>() / 4.0 >= SEEN {
            self.tris.push(tri);
        }
    }
}

/// A cell of the one picture: its corner and size, in texels.
type Cell = [f32; 4];

/// `cell` split among `weights`, largest first, each as near square as
/// halving the longer side makes it.
fn cells(weights: &[f32], cell: Cell) -> Vec<Cell> {
    if weights.len() < 2 {
        return vec![cell; weights.len()];
    }
    let all: f32 = weights.iter().sum();
    let mut first = weights[0];
    let mut cut = 1;
    while cut + 1 < weights.len() && first + weights[cut] / 2.0 < all / 2.0 {
        first += weights[cut];
        cut += 1;
    }
    let [x, y, w, h] = cell;
    let share = first / all;
    let (a, b) = match w >= h {
        true => {
            let at = (w * share).round();
            ([x, y, at, h], [x + at, y, w - at, h])
        }
        false => {
            let at = (h * share).round();
            ([x, y, w, at], [x, y + at, w, h - at])
        }
    };
    let mut out = cells(&weights[..cut], a);
    out.extend(cells(&weights[cut..], b));
    out
}

/// The sampler a face is painted through, and the one a Shabom's swirls are:
/// a bubble has no paint, only its shine.
const PAINT: &str = "_a0";
const SHINE: &str = "_ec0";

/// Reads the pictures a face is colored by, each by its file's path.
pub(super) type Pictures<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>>;

/// `face`'s parts, its see-through ones (the glass of an eye, its shadow)
/// left out.
fn parts(pictures: Pictures, face: &[u8]) -> Result<Vec<Part>> {
    let painted = materials(face)?
        .iter()
        .any(|m| m.samplers.iter().any(|s| s == PAINT));
    parts_by(pictures, face, if painted { PAINT } else { SHINE })
}

/// `face`'s parts that `sampler` colors.
fn parts_by(pictures: Pictures, face: &[u8], sampler: &str) -> Result<Vec<Part>> {
    let skel = skeleton(face)?;
    let world = skel.placed(&skel.parts);
    let mats = materials(face)?;
    let mut out = Vec::new();
    for shape in shapes_of(face)? {
        let tris = triangles(face, &shape.name)?;
        let mat = mats.get(shape.material).context("no material")?;
        if tris.is_empty() || mat.see_through {
            continue;
        }
        let named = |sampler: &str| {
            let i = mat.samplers.iter().position(|s| s == sampler)?;
            Some(&mat.textures[i])
        };
        let read = |name: &String| top_level(&pictures(&textures::path(name)).ok()?).ok();
        let Some(cut) = named(sampler).and_then(read) else {
            continue;
        };
        // Kaepora's feathers are cut by one picture and marked by another,
        // laid over the whole of his face.
        let over = named("_a1").filter(|n| Some(*n) != named(sampler));
        let over = over.zip(attribute(face, &shape.name, "_u1").ok());
        let over = over.and_then(|(n, uvs)| Some((read(n)?, uvs)));
        let at = posed_vertices(face, &skel, &shape.name, &world)?;
        let normals = posed_normals(face, &skel, &shape.name, &world)?;
        let lods = skinned_lods(face, &shape.name)?;
        let uvs = &lods.first().context("no level")?.vertices;
        let mut part = Part {
            skin: mat.name.contains("Face"),
            tris: Vec::new(),
            picture: over.as_ref().map_or(&cut, |o| &o.0).clone(),
            lo: [f32::MAX; 2],
            hi: [f32::MIN; 2],
        };
        for t in tris.as_chunks::<3>().0 {
            let tri = t.map(|i| Corner {
                at: at[i],
                normal: normalized(normals[i]),
                uv: (over.as_ref()).map_or(uvs[i].uv, |(_, over)| [over[i][0], over[i][1]]),
                cut: uvs[i].uv,
            });
            match mat.cut_out {
                true => part.add_seen(tri, &cut, SPLITS),
                false => part.tris.push(tri),
            }
        }
        for c in part.tris.iter().flatten() {
            for k in 0..2 {
                part.lo[k] = part.lo[k].min(c.uv[k]);
                part.hi[k] = part.hi[k].max(c.uv[k]);
            }
        }
        if !part.tris.is_empty() {
            out.push(part);
        }
    }
    ensure!(!out.is_empty(), "nothing drawn");
    out.sort_by(|a, b| b.weight().total_cmp(&a.weight()));
    Ok(out)
}

/// `parts` as one mesh on `like`'s skin, each part's UVs in its cell.
fn mesh(parts: &[Part], cells: &[Cell], size: f32, like: &SkinnedVertex) -> Result<SkinnedLod> {
    let mut lod = SkinnedLod::default();
    let mut seen = HashMap::new();
    let mut corners = Vec::new();
    for (part, cell) in parts.iter().zip(cells) {
        for tri in &part.tris {
            for c in tri {
                let uv = std::array::from_fn(|k| {
                    let span = (part.hi[k] - part.lo[k]).max(1e-4);
                    (cell[k] + EDGE + (c.uv[k] - part.lo[k]) / span * (cell[k + 2] - 2.0 * EDGE))
                        / size
                });
                corners.push((*c, uv));
            }
        }
    }
    let w = unpack(like.normal)[3];
    for (Corner { at, normal: n, .. }, uv) in corners {
        let bits = |v: [f32; 3]| v.map(f32::to_bits);
        let key = (bits(at), bits(n), uv.map(f32::to_bits));
        let i = *seen.entry(key).or_insert_with(|| {
            let side = if n[1].abs() < 0.9 {
                [0.0, 1.0, 0.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let t = normalized(cross(side, n));
            lod.vertices.push(SkinnedVertex {
                position: at,
                uv,
                normal: pack([n[0], n[1], n[2], w]),
                tangent: pack([t[0], t[1], t[2], 1.0]),
                skin: like.skin.clone(),
            });
            lod.vertices.len() - 1
        });
        lod.indices
            .push(u16::try_from(i).context("too many vertices")?);
    }
    Ok(lod)
}

/// Moves and sizes `parts` to stand on the origin at a pickup's size: what
/// was cut out of them could have been their lowest or longest.
fn stand(parts: &mut [Part]) {
    let corners = || parts.iter().flat_map(|p| p.tris.iter().flatten());
    let (lo, hi) = bounds(corners().map(|c| c.at));
    let by = SIZE / (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
    let foot = [(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0];
    for c in parts.iter_mut().flat_map(|p| p.tris.iter_mut().flatten()) {
        c.at = sub(c.at, foot).map(|v| v * by);
    }
}

/// How high the middle of the face's skin is, or of all of it where none of
/// it is named so.
fn middle(parts: &[Part]) -> f32 {
    let named = parts.iter().any(|p| p.skin);
    let points = (parts.iter().filter(|p| p.skin || !named)).flat_map(|p| p.tris.iter().flatten());
    let (lo, hi) = bounds(points.map(|c| c.at));
    (lo[1] + hi[1]) / 2.0
}

/// How light each texel of the one picture is, 0 to 1, `size` a side.
fn light(parts: &[Part], cells: &[Cell], size: usize) -> Vec<f32> {
    let mut out = vec![0.0; size * size];
    for (part, cell) in parts.iter().zip(cells) {
        let mut own = Vec::new();
        for y in cell[1] as usize..(cell[1] + cell[3]) as usize {
            for x in cell[0] as usize..(cell[0] + cell[2]) as usize {
                let uv = std::array::from_fn(|k| {
                    let along = [x, y][k] as f32 + 0.5 - cell[k] - EDGE;
                    part.lo[k] + along / (cell[k + 2] - 2.0 * EDGE) * (part.hi[k] - part.lo[k])
                });
                let [r, g, b, _] = texel(&part.picture, uv);
                let luma = (r * 0.3 + g * 0.59 + b * 0.11) / 255.0;
                out[y * size + x] = luma;
                own.push(luma);
            }
        }
    }
    let mut sorted = out.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |share: f32| sorted[((sorted.len() - 1) as f32 * share) as usize];
    let (dark, bright) = (at(0.04), at(0.96));
    let span = (bright - dark).max(0.05);
    out.iter()
        .map(|l| ((l - dark) / span).clamp(0.0, 1.0))
        .collect()
}

/// A file we make: its path, its data, and the dump's file it's made from.
pub(super) type Made = (String, Vec<u8>, String);

/// A ghost's files.
pub(super) struct Ghost {
    pub name: String,
    pub files: Vec<Made>,
}

impl Ghost {
    pub fn write(self, builder: &mut ModBuilder) -> Result<String> {
        for (path, data, like) in &self.files {
            builder.add(path, data, like)?;
        }
        Ok(self.name)
    }
}

/// Person `n`'s ghost's name.
pub(super) fn name(n: usize) -> String {
    format!("{GHOST}{n:04}")
}

/// The `kind` map of the spirit or ghost named `of`.
fn map(of: &str, kind: &str) -> String {
    format!("{}_{of}_{kind}", field::MT_BODY)
}

/// The spirit's own `kind` map: its path, its file and its first level.
fn host_map(romfs: &Romfs, kind: &str) -> Result<(String, Vec<u8>, Texture)> {
    let path = textures::path(&map(HOST, kind));
    let data = romfs.read(&path)?;
    let top = top_level(&data)?;
    Ok((path, data, top))
}

/// The maps of its own that person `n`'s ghost draws with, by path.
#[cfg(any(test, feature = "fixture"))]
pub(super) fn own_maps(n: usize) -> impl Iterator<Item = String> {
    let name = name(n);
    DRAWN
        .map(|(kind, ..)| textures::path(&map(&name, kind)))
        .into_iter()
}

/// Writes the maps every ghost draws with.
pub(super) fn write_shared(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let shared = name(0);
    for kind in FLAT {
        let (path, data, top) = host_map(romfs, kind)?;
        let texels = flat(kind, &top.rgba).repeat(top.width * top.height);
        let data = redraw(&rename(&data, HOST, &shared)?, &texels, |_, _| false)?;
        builder.add(&textures::path(&map(&shared, kind)), &data, &path)?;
    }
    Ok(())
}

/// `light`, `size` a side, each square of `by` texels at its average.
fn coarse(light: &[f32], size: usize, by: usize) -> Vec<f32> {
    let mut sums = vec![0.0; size * size];
    let square = |i: usize| i / size / by * size + i % size / by;
    for (i, l) in light.iter().enumerate() {
        sums[square(i)] += l / (by * by) as f32;
    }
    (0..light.len()).map(|i| sums[square(i)]).collect()
}

/// A vertex of the spirit's `levels`, whole on the bone that moves it most.
fn skinned_as(levels: &[SkinnedLod]) -> Result<SkinnedVertex> {
    let first = levels.first().and_then(|l| l.vertices.first());
    let mut like = first.context("no vertex")?.clone();
    let heaviest = like.skin.iter().max_by(|a, b| a.1.total_cmp(&b.1));
    like.skin = vec![(heaviest.context("no skin")?.0.clone(), 1.0)];
    Ok(like)
}

/// `face`'s parts as its ghost stands, the largest first.
pub(super) fn standing(pictures: Pictures, face: &Small) -> Result<Vec<Part>> {
    let mut parts = parts(pictures, &face.data).with_context(|| face.name.clone())?;
    stand(&mut parts);
    Ok(parts)
}

/// `face`, person `n`'s, as a ghost glowing in `color`.
pub(super) fn ghost(romfs: &Romfs, n: usize, face: &Small, color: Color) -> Result<Ghost> {
    let like = model_path(HOST);
    let (name, shared) = (name(n), name(0));
    let parts = standing(&|path| romfs.read(path), face)?;
    let size = host_map(romfs, DRAWN[0].0)?.2.width;
    let cells = laid(&parts, size);

    let model = romfs.read(&like)?;
    let shapes = shapes_of(&model)?;
    let shape = &shapes.first().context("no shape")?.name;
    let levels = skinned_lods(&model, shape)?;
    let lod = mesh(&parts, &cells, size as f32, &skinned_as(&levels)?)?;
    let model = replace_mesh_skinned(&model, shape, &vec![lod; levels.len()])?;
    let model = glowing(&model, color)?;
    let mut model = set_param(&model, GLOWS_FROM, [0.0, middle(&parts), 0.0, 0.0])?;
    for kind in FLAT {
        model = rename_whole(&model, &map(HOST, kind), &map(&shared, kind))?;
    }
    let skl = field::SKL_ROOT.get();
    model = rename_whole(&model, skl, &skl.replace(field::ROOT.get(), SOUL))?;
    let model = rename_keeping(&model, HOST, &name, &[&map(HOST, "Gn0")])?;

    let mut files = vec![(model_path(&name), model, like)];
    files.extend(maps(romfs, &name, &light(&parts, &cells, size), size)?);
    Ok(Ghost { name, files })
}

/// Each of `parts`' cell in a picture `size` a side.
fn laid(parts: &[Part], size: usize) -> Vec<Cell> {
    let weights: Vec<f32> = parts.iter().map(Part::weight).collect();
    cells(&weights, [0.0, 0.0, size as f32, size as f32])
}

/// Person `n`'s ghost's own maps, with `face` colored by `pictures`.
pub(super) fn repainted(
    romfs: &Romfs,
    n: usize,
    face: &Small,
    pictures: Pictures,
) -> Result<Vec<Made>> {
    let parts = standing(pictures, face)?;
    let size = host_map(romfs, DRAWN[0].0)?.2.width;
    maps(
        romfs,
        &name(n),
        &light(&parts, &laid(&parts, size), size),
        size,
    )
}

/// The maps of the ghost named `name`, by how light its picture is.
fn maps(romfs: &Romfs, name: &str, light: &[f32], size: usize) -> Result<Vec<Made>> {
    let mut files = vec![];
    for (kind, [dark, bright], by) in DRAWN {
        let (path, data, _) = host_map(romfs, kind)?;
        let rgba: Vec<u8> = (coarse(light, size, by).iter())
            .flat_map(|l| {
                let v = (dark + l * (bright - dark)) as u8;
                [v, v, v, 255]
            })
            .collect();
        let data = redraw(&rename(&data, HOST, name)?, &rgba, |_, _| false)?;
        files.push((textures::path(&map(name, kind)), data, path));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::ours::name;
    use crate::living::soul_of;

    /// Kaepora's feathers are cards whose own picture is solid black around
    /// each, and his markings are in another.
    #[test]
    fn a_face_shows_nothing_cut_out_of_it() {
        let Some(romfs) = dev_dump() else { return };
        for soul in [name::SOUL_KAEPORA, name::SOUL_BUSINESS_SCRUBS] {
            let face = super::super::face::face(&romfs, soul_of(soul).unwrap()).unwrap();
            let (mut black, mut all) = (0, 0);
            for part in parts(&|path| romfs.read(path), &face.data).unwrap() {
                for tri in &part.tris {
                    let uv = [0, 1].map(|k| tri.iter().map(|c| c.uv[k]).sum::<f32>() / 3.0);
                    all += 1;
                    black += usize::from(seen(&part.picture, uv) == 0.0);
                }
            }
            assert!(black * 20 < all, "{soul}: {black} of {all} are black");
        }
    }

    /// A Shabom is a bubble: nothing of it is painted.
    #[test]
    fn a_bubble_shows_its_shine() {
        let Some(romfs) = dev_dump() else { return };
        let face = super::super::face::face(&romfs, soul_of(name::SOUL_SHABOM).unwrap()).unwrap();
        assert!(
            !parts(&|path| romfs.read(path), &face.data)
                .unwrap()
                .is_empty()
        );
    }
}
