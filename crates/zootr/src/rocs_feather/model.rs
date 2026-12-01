//! Roc's Feather's model and paint: the Graveyard quill's card, stood up
//! and centred in the Stone of Agony's model, in Ship's colors, cyan at
//! the tip to violet at the shaft.

use anyhow::{Context, Result, ensure};
use ounce_formats::{
    SkinnedLod, SkinnedVertex, Texture, attribute, hide_shape, pack, replace_mesh_skinned,
    skinned_lods, triangles, unpack,
};

use super::look::{FRAME, QUILL, STONE};
use crate::colors::paint::{Color, luma};

/// The feather's height in the model, in m: the Silver Scale stands about
/// 0.23.
const HEIGHT: f32 = 0.3;
/// Ship's Roc's Feather, at its tip and at its shaft.
const TIP: Color = [44, 187, 200];
const SHAFT: Color = [101, 34, 255];
/// The quill's texture holds two feathers: the card draws the left one,
/// within these u.
const LEFT: (f32, f32) = (0.09, 0.35);
/// The quill texture has no alpha: its feathers are pale on black, and
/// the card is cut out by brightness. Below the first a texel is the
/// black around them, above the second all feather.
const CUT: (f32, f32) = (16.0, 40.0);

/// The Stone of Agony's model `host` with the quill of `quill` (the
/// Graveyard house's model) in its frame's place, both faces, and its
/// stone hidden. The frame's material reads the albedo; the stone's is a
/// green crystal its parameters color, which would show the quill green.
pub(super) fn mesh(quill: &[u8], host: &[u8]) -> Result<Vec<u8>> {
    // The buffer holds every level of detail: the finest, the vertices its
    // triangles use, numbered afresh.
    let all = triangles(quill, QUILL)?;
    let mut used: Vec<usize> = all.clone();
    used.sort_unstable();
    used.dedup();
    let tris: Vec<usize> = (all.iter())
        .map(|i| used.binary_search(i).unwrap_or_default())
        .collect();
    let pick = |name| -> Result<Vec<[f32; 4]>> {
        let a = attribute(quill, QUILL, name)?;
        used.iter()
            .map(|&i| a.get(i).copied().context("an index past the quill"))
            .collect()
    };
    let (positions, uvs) = (pick("_p0")?, pick("_u0")?);
    let normal = *pick("_n0")?.first().context("no quill")?;
    let own = skinned_lods(host, FRAME)?;
    let first = own.first().and_then(|l| l.vertices.first());
    let first = first.context("no frame")?;
    let normal_w = unpack(first.normal)[3];

    // Turned about the vertical so the card faces +Z, then centred across,
    // scaled to the item's height and stood on the frame's base: the get
    // pose lifts the item by the stone's hull, which is far smaller.
    let yaw = (-normal[0]).atan2(normal[2]);
    let (sin, cos) = yaw.sin_cos();
    let turned: Vec<[f32; 3]> = (positions.iter())
        .map(|p| [p[0] * cos + p[2] * sin, p[1], -p[0] * sin + p[2] * cos])
        .collect();
    let (lo, hi) = bounds(&turned);
    let scale = HEIGHT / (hi[1] - lo[1]).max(1e-6);
    let mid: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0);
    let base = (own[0].vertices.iter())
        .map(|v| v.position[1])
        .fold(f32::MAX, f32::min);
    let placed: Vec<[f32; 3]> = (turned.iter())
        .map(|p| [(p[0] - mid[0]) * scale, (p[1] - lo[1]) * scale + base, 0.0])
        .collect();

    let mut lod = SkinnedLod::default();
    for side in [1.0f32, -1.0] {
        for (p, uv) in placed.iter().zip(&uvs) {
            lod.vertices.push(SkinnedVertex {
                position: *p,
                uv: [uv[0], uv[1]],
                normal: pack([0.0, 0.0, side, normal_w]),
                tangent: pack([side, 0.0, 0.0, 1.0]),
                skin: first.skin.clone(),
            });
        }
    }
    let n = placed.len();
    ensure!(2 * n <= 1 << 16, "a quill of {n} vertices");
    for tri in tris.as_chunks::<3>().0 {
        // Each face wound to face its own way.
        let [a, b, c] = tri.map(|i| placed[i]);
        let z = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let front = if z >= 0.0 {
            *tri
        } else {
            [tri[0], tri[2], tri[1]]
        };
        lod.indices.extend(front.map(|i| i as u16));
        lod.indices
            .extend([front[0], front[2], front[1]].map(|i| (n + i) as u16));
    }
    let data = replace_mesh_skinned(host, FRAME, &vec![lod; own.len()])?;
    hide_shape(&data, STONE)
}

/// The lowest and highest corner of `points`.
fn bounds(points: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for p in points {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

/// The quill texture `quill` as an albedo of `width` by `height` texels,
/// the same UVs: each texel the quill's brightness in its color along the
/// feather. Texels off the feather (the card's edge samples them) take
/// the feather's mean brightness, so its outline shows no dark fringe.
pub(super) fn albedo(quill: &Texture, width: usize, height: usize) -> Vec<u8> {
    let mean = mean_luma(quill);
    let mut rgba = vec![0; width * height * 4];
    for (i, px) in rgba.chunks_mut(4).enumerate() {
        let (u, v) = (
            (i % width) as f32 / width as f32,
            (i / width) as f32 / height as f32,
        );
        let (luma, alpha) = sample(quill, u, v);
        let luma = if alpha < 255 { mean } else { luma };
        px.copy_from_slice(&colored(v, luma / mean.max(1.0) * 0.8, 255));
    }
    rgba
}

/// The left feather of `quill` drawn on `icon`'s canvas, tip to the top
/// right, base to the bottom left, as Ship's icon leans; transparent
/// elsewhere.
pub(super) fn icon(quill: &Texture, icon: &mut Texture) {
    let (w, h) = (icon.width as f32, icon.height as f32);
    let mean = mean_luma(quill);
    // The feather spans the diagonal, its width the crop's share of its
    // length.
    let length = w.min(h) * std::f32::consts::SQRT_2 * 0.92;
    let crop = (LEFT.1 - LEFT.0) * quill.width as f32 / quill.height as f32;
    let across = length * crop;
    let width = icon.width;
    for (i, px) in icon.rgba.chunks_mut(4).enumerate() {
        let dx = (i % width) as f32 + 0.5 - w / 2.0;
        let dy = (i / width) as f32 + 0.5 - h / 2.0;
        let along = (dx - dy) / std::f32::consts::SQRT_2;
        let side = (dx + dy) / std::f32::consts::SQRT_2;
        let v = 0.5 - along / length;
        let t = side / across + 0.5;
        if !(0.0..1.0).contains(&v) || !(0.0..1.0).contains(&t) {
            px.copy_from_slice(&[0; 4]);
            continue;
        }
        let u = LEFT.0 + t * (LEFT.1 - LEFT.0);
        // The edge's partly cut texels in the feather's mean color, so no
        // dark rim shows.
        let (luma, alpha) = sample(quill, u, v);
        let luma = if alpha < 255 { mean } else { luma };
        px.copy_from_slice(&colored(v, luma / mean.max(1.0) * 0.8, alpha));
    }
}

/// The quill's brightness at `(u, v)`, blended from its four nearest
/// texels so an icon drawn larger than it keeps smooth edges, and how
/// much of it is feather, as an alpha ([`CUT`]).
fn sample(quill: &Texture, u: f32, v: f32) -> (f32, u8) {
    let (w, h) = (quill.width, quill.height);
    let at = |x: usize, y: usize| {
        let i = 4 * (y.min(h - 1) * w + x.min(w - 1));
        luma(&quill.rgba[i..i + 4]) as f32
    };
    let (fx, fy) = ((u * w as f32 - 0.5).max(0.0), (v * h as f32 - 0.5).max(0.0));
    let (x, y) = (fx as usize, fy as usize);
    let (tx, ty) = (fx.fract(), fy.fract());
    let top = at(x, y) * (1.0 - tx) + at(x + 1, y) * tx;
    let bottom = at(x, y + 1) * (1.0 - tx) + at(x + 1, y + 1) * tx;
    let light = top * (1.0 - ty) + bottom * ty;
    (light, coverage(light))
}

/// How much of a texel of brightness `light` is feather, as an alpha.
fn coverage(light: f32) -> u8 {
    let t = (light - CUT.0) / (CUT.1 - CUT.0);
    (t.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The mean brightness of the quill's feather texels.
fn mean_luma(quill: &Texture) -> f32 {
    let lit: Vec<f32> = (quill.rgba.chunks(4))
        .map(|px| luma(px) as f32)
        .filter(|&light| light >= CUT.1)
        .collect();
    lit.iter().sum::<f32>() / lit.len().max(1) as f32
}

/// The color at `v` along the feather (0 the tip, 1 the shaft), at
/// `light` (1 its full color), with `alpha`.
fn colored(v: f32, light: f32, alpha: u8) -> [u8; 4] {
    let mix = |k: usize| TIP[k] as f32 + (SHAFT[k] as f32 - TIP[k] as f32) * v.clamp(0.0, 1.0);
    let c = |k: usize| (mix(k) * light).round().clamp(0.0, 255.0) as u8;
    [c(0), c(1), c(2), alpha]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_is_cyan_and_the_shaft_violet() {
        assert_eq!(colored(0.0, 1.0, 255), [44, 187, 200, 255]);
        assert_eq!(colored(1.0, 1.0, 9), [101, 34, 255, 9]);
    }

    #[test]
    fn black_is_cut_and_pale_is_feather() {
        assert_eq!(coverage(0.0), 0);
        assert_eq!(coverage(CUT.0), 0);
        assert_eq!(coverage(CUT.1), 255);
        assert_eq!(coverage(150.0), 255);
    }

    #[test]
    fn bounds_span_the_points() {
        let (lo, hi) = bounds(&[[1.0, -2.0, 0.0], [-1.0, 3.0, 0.5]]);
        assert_eq!((lo, hi), ([-1.0, -2.0, 0.0], [1.0, 3.0, 0.5]));
    }
}
