//! The Triforce piece on an enemy's own model: a square of its albedo no
//! triangle draws from, the piece's mesh drawing from there, and a bone
//! that keeps it upright.

use anyhow::{Context, Result};
use ounce_formats::{
    SkinnedLod, materials, move_smooth_matrix, replace_mesh_skinned, shapes_of, skeleton,
    skinned_lods,
};

use super::look::{Gold, Look};
use crate::hunt::model::{RELIEF_UVS, prism};

/// A square of a texture: its middle and half its side, as fractions.
pub(super) type Patch = ([f32; 2], f32);

/// All of a texture.
pub(super) const WHOLE: Patch = ([0.5; 2], 0.5);

/// The finest level of each shape of `model` colored by `albedo`.
fn drawn(model: &[u8], albedo: &str) -> Result<Vec<SkinnedLod>> {
    let mats = materials(model)?;
    let mut out = Vec::new();
    for s in shapes_of(model)? {
        if mats[s.material].textures.iter().any(|t| t == albedo) {
            out.push(skinned_lods(model, &s.name)?.remove(0));
        }
    }
    Ok(out)
}

/// `each` texel of a texture `SIDE` square that a triangle of `lod` takes,
/// and a little past its edges.
fn texels(lod: &SkinnedLod, mut each: impl FnMut(usize, usize)) {
    for t in lod.indices.chunks(3) {
        let p = [0, 1, 2].map(|k| {
            let v = &lod.vertices[t[k] as usize];
            v.uv.map(|c| c * SIDE as f32 - 0.5)
        });
        let area = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        let whole = area(p[0], p[1], p[2]);
        if whole.abs() < 1e-6 {
            continue;
        }
        let span = |k: usize| {
            let lo = p.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
            let hi = p.iter().map(|p| p[k]).fold(f32::MIN, f32::max);
            (lo - 1.0).floor() as i32..=(hi + 1.0).ceil() as i32
        };
        for y in span(1) {
            for x in span(0) {
                let q = [x as f32, y as f32];
                let shares = [
                    area(q, p[1], p[2]) / whole,
                    area(p[0], q, p[2]) / whole,
                    area(p[0], p[1], q) / whole,
                ];
                if shares.iter().all(|b| *b >= -0.05) {
                    let wrap = |a: i32| a.rem_euclid(SIDE as i32) as usize;
                    each(wrap(x), wrap(y));
                }
            }
        }
    }
}

/// How finely a texture's room is looked for.
const SIDE: usize = 128;

/// The biggest square of `albedo` no triangle of `model` draws from.
pub(super) fn spare(model: &[u8], albedo: &str) -> Result<Patch> {
    let mut used = vec![false; SIDE * SIDE];
    for lod in drawn(model, albedo)? {
        texels(&lod, |x, y| used[y * SIDE + x] = true);
    }
    // Each texel's biggest free square ending there.
    let mut square = vec![0usize; SIDE * SIDE];
    let mut best = (0, 0, 0);
    for i in (0..SIDE * SIDE).filter(|i| !used[*i]) {
        let (x, y) = (i % SIDE, i / SIDE);
        square[i] = 1 + match x == 0 || y == 0 {
            true => 0,
            false => [1, SIDE, SIDE + 1]
                .map(|back| square[i - back])
                .into_iter()
                .min()
                .unwrap_or(0),
        };
        best = best.max((square[i], x, y));
    }
    let (side, x, y) = best;
    let half = side as f32 / 2.0 / SIDE as f32;
    Ok(([x, y].map(|k| (k + 1) as f32 / SIDE as f32 - half), half))
}

/// How much of the patch the piece draws from: the rest is a border its
/// smaller levels blur into.
const INNER: f32 = 0.9;

/// The part of the relief the piece shows: its low corner and its size.
fn crop() -> [(f32, f32); 2] {
    [0, 1].map(|k| {
        let all = RELIEF_UVS.map(|uv| uv[k]);
        let low = all.into_iter().fold(f32::MAX, f32::min);
        (low, all.into_iter().fold(f32::MIN, f32::max) - low)
    })
}

/// Where in the relief a point of `patch` shows, both as fractions, if it's
/// in the patch.
pub(super) fn relief_at((mid, half): Patch, at: [f32; 2]) -> Option<[f32; 2]> {
    let off = [0, 1].map(|k| (at[k] - mid[k]) / half);
    let crop = crop();
    off.iter().all(|o| o.abs() <= 1.0).then(|| {
        [0, 1].map(|k| crop[k].0 + ((off[k] / INNER).clamp(-1.0, 1.0) + 1.0) / 2.0 * crop[k].1)
    })
}

/// The hunt's piece as `look` has it, drawn from `patch`.
fn piece(look: &Look, (mid, half): Patch) -> SkinnedLod {
    let skin = [(look.bone.get().to_owned(), 1.0)];
    let mut lod = prism(look.height, look.foot + look.height / 2.0, 0.0, &skin);
    let crop = crop();
    for v in &mut lod.vertices {
        v.uv =
            [0, 1].map(|k| mid[k] + ((v.uv[k] - crop[k].0) / crop[k].1 * 2.0 - 1.0) * half * INNER);
    }
    lod
}

/// `model` with `hanger`'s matrix in place of the least of its bones': one
/// with none under it, whose vertices go to its parent, or to a bone beside it
/// when that has no matrix. The piece hangs from `hanger`, which has none of
/// its own on most models.
fn hung(model: &[u8], hanger: &str) -> Result<Vec<u8>> {
    let bones = skeleton(model)?;
    let smooth = &bones.matrices[..bones.smooth];
    if bones.matrices.iter().any(|&b| bones.names[b] == hanger) {
        return Ok(model.to_vec());
    }
    let mut shapes = Vec::new();
    for s in shapes_of(model)?.iter().filter(|s| s.skin > 1) {
        shapes.push((s.name.clone(), skinned_lods(model, &s.name)?));
    }
    let weight = |bone: &str| -> f32 {
        let all = shapes.iter().flat_map(|(_, lods)| &lods[0].vertices);
        (all.flat_map(|v| &v.skin).filter(|b| b.0 == bone))
            .map(|b| b.1)
            .sum()
    };
    let leaf = |bone: usize| !smooth.iter().any(|&b| bones.parents[b] == Some(bone));
    let nearest = |bone: usize| {
        let parent = bones.parents[bone]?;
        let beside = |b: &&usize| **b != bone && bones.parents[**b] == Some(parent);
        smooth
            .contains(&parent)
            .then_some(parent)
            .or_else(|| smooth.iter().find(beside).copied())
    };
    let (slot, from, to) = (smooth.iter().enumerate())
        .filter(|(_, bone)| leaf(**bone))
        .filter_map(|(slot, &bone)| Some((slot, &bones.names[bone], &bones.names[nearest(bone)?])))
        .min_by(|a, b| weight(a.1).total_cmp(&weight(b.1)))
        .context("no bone to spare")?;
    let mut out = model.to_vec();
    for (name, mut lods) in shapes {
        let mut moved = false;
        for v in lods.iter_mut().flat_map(|l| &mut l.vertices) {
            for bone in v.skin.iter_mut().filter(|b| b.0 == *from) {
                bone.0.clone_from(to);
                moved = true;
            }
        }
        if moved {
            out = replace_mesh_skinned(&out, &name, &lods)?;
        }
    }
    move_smooth_matrix(&out, slot, hanger)
}

/// `model` with the piece added to its shape `host` as `look` has it, drawn
/// from `patch`, or in the shape's place where the look is a ball's.
pub(super) fn with_piece(model: &[u8], host: &str, look: &Look, patch: Patch) -> Result<Vec<u8>> {
    let model = hung(model, look.bone.get())?;
    let extra = piece(look, patch);
    let mut lods = skinned_lods(&model, host)?;
    for lod in &mut lods {
        if look.gold == Gold::Ball {
            lod.vertices.clear();
            lod.indices.clear();
        }
        let from = u16::try_from(lod.vertices.len()).context("too many vertices")?;
        lod.vertices.extend(extra.vertices.iter().cloned());
        lod.indices.extend(extra.indices.iter().map(|i| i + from));
    }
    replace_mesh_skinned(&model, host, &lods)
}
