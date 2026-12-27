//! Roc's Feather's model and paint: Kaepora Gaebora's feather, cut to its
//! outline, bent like a real one and stood in the Stone of Agony's model,
//! in Ship's colors, cyan at the tip to violet at the shaft.

use anyhow::{Context, Result};
use ounce_formats::Texture;

use super::outline::trace;
use super::sheet::{HEIGHT, Point, Sheet, Vec3, unit};
use crate::paint::{Color, bilinear, luma};

/// Ship's Roc's Feather, at its tip and at its shaft.
const TIP: Color = [44, 187, 200];
const SHAFT: Color = [101, 34, 255];
/// How far back the vane's edges curl from the shaft, and the tip bows
/// back from the base, as shares of the feather's height.
const ARCH: f32 = 0.05;
const BOW: f32 = 0.12;

/// The feather of `feather` (its texture), bent.
pub(super) fn sheet(feather: &Texture) -> Result<Sheet> {
    // Texels to metres: the feather's length the item's height, centred
    // across.
    let outline = trace(feather);
    let (lo, hi) = extent(feather).context("no feather")?;
    let (w, h) = (feather.width as f32, feather.height as f32);
    let metre = HEIGHT / ((hi[1] - lo[1]) * h);
    let mid = (lo[0] + hi[0]) / 2.0;
    let half = (hi[0] - lo[0]) * w * metre / 2.0;
    let points: Vec<Point> = (outline.uvs.iter())
        .map(|&uv| {
            let b = Bent::at((uv[0] - mid) * w * metre, (hi[1] - uv[1]) * h * metre, half);
            let [x, y, z] = b.tangent;
            Point {
                position: b.position,
                uv,
                normal: b.normal,
                tangent: [x, y, z, 1.0],
            }
        })
        .collect();
    let tris = (outline.tris.into_iter())
        .map(|[i, j, k]| {
            let [a, b, c] = [i, j, k].map(|i| points[i].position);
            let z = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if z >= 0.0 { [i, j, k] } else { [i, k, j] }
        })
        .collect();
    Ok(Sheet { points, tris })
}

/// A point of the feather bent: its vane curling back to each side of the
/// shaft, its tip bowing back, and its front's normal and tangent there.
struct Bent {
    position: Vec3,
    normal: Vec3,
    tangent: Vec3,
}

impl Bent {
    /// The point `x` across the shaft and `y` up from the base, on a
    /// feather `half` wide to each side.
    fn at(x: f32, y: f32, half: f32) -> Self {
        let across = x / half.max(1e-6);
        let up = y / HEIGHT;
        let z = -ARCH * HEIGHT * across * across - BOW * HEIGHT * up * up;
        // The slopes of z across and up give the surface's normal.
        let dx = -2.0 * ARCH * HEIGHT * across / half.max(1e-6);
        let dy = -2.0 * BOW * up;
        Self {
            position: [x, y, z],
            normal: unit([-dx, -dy, 1.0]),
            tangent: unit([1.0, 0.0, dx]),
        }
    }
}

/// The UV box of the feather's covered texels, or `None` for a clear
/// texture.
fn extent(feather: &Texture) -> Option<([f32; 2], [f32; 2])> {
    let (w, h) = (feather.width, feather.height);
    let covered = (0..w * h).filter(|&i| feather.rgba[4 * i + 3] >= 128);
    let (mut lo, mut hi) = ([usize::MAX; 2], [0; 2]);
    for i in covered {
        let (x, y) = (i % w, i / w);
        (lo[0], lo[1]) = (lo[0].min(x), lo[1].min(y));
        (hi[0], hi[1]) = (hi[0].max(x + 1), hi[1].max(y + 1));
    }
    (lo[0] < hi[0]).then(|| {
        let uv = |p: [usize; 2]| [p[0] as f32 / w as f32, p[1] as f32 / h as f32];
        (uv(lo), uv(hi))
    })
}

/// The feather texture `feather` as an albedo of `width` by `height`
/// texels, the same UVs: each texel the feather's brightness in its color
/// along the feather ([`shade`]).
pub(super) fn albedo(feather: &Texture, width: usize, height: usize) -> Vec<u8> {
    let mean = mean_luma(feather);
    let along = along(feather);
    let mut rgba = vec![0; width * height * 4];
    for (i, px) in rgba.chunks_mut(4).enumerate() {
        let (u, v) = (
            (i % width) as f32 / width as f32,
            (i / width) as f32 / height as f32,
        );
        let (light, _) = shade(feather, u, v, mean);
        px.copy_from_slice(&colored(along(v), light, 255));
    }
    rgba
}

/// The feather of `feather` drawn on `icon`'s canvas, tip to the top
/// right, base to the bottom left, as Ship's icon leans; transparent
/// elsewhere.
pub(super) fn icon(feather: &Texture, icon: &mut Texture) {
    let (w, h) = (icon.width as f32, icon.height as f32);
    let mean = mean_luma(feather);
    let along = along(feather);
    let Some((lo, hi)) = extent(feather) else {
        return;
    };
    // The feather spans the diagonal, its width its box's share of its
    // length.
    let length = w.min(h) * std::f32::consts::SQRT_2 * 0.92;
    let crop = (hi[0] - lo[0]) * feather.width as f32 / ((hi[1] - lo[1]) * feather.height as f32);
    let across = length * crop;
    let width = icon.width;
    for (i, px) in icon.rgba.chunks_mut(4).enumerate() {
        let dx = (i % width) as f32 + 0.5 - w / 2.0;
        let dy = (i / width) as f32 + 0.5 - h / 2.0;
        let a = (dx - dy) / std::f32::consts::SQRT_2;
        let s = (dx + dy) / std::f32::consts::SQRT_2;
        let (t, r) = (0.5 - a / length, s / across + 0.5);
        if !(0.0..1.0).contains(&t) || !(0.0..1.0).contains(&r) {
            px.copy_from_slice(&[0; 4]);
            continue;
        }
        let (u, v) = (lo[0] + r * (hi[0] - lo[0]), lo[1] + t * (hi[1] - lo[1]));
        let (light, alpha) = shade(feather, u, v, mean);
        px.copy_from_slice(&colored(along(v), light, alpha));
    }
}

/// The light at `(u, v)` (1 the feather's full color) and its alpha:
/// its own brightness against `mean`, the feather's, but where it's clear
/// (the mesh's edge samples there), which takes the mean so no rim shows.
/// The texture's color isn't premultiplied, so partly covered texels keep
/// their own.
fn shade(feather: &Texture, u: f32, v: f32, mean: f32) -> (f32, u8) {
    let (luma, alpha) = sample(feather, u, v);
    let luma = if alpha == 0 { mean } else { luma };
    (luma / mean.max(1.0) * 0.8, alpha)
}

/// How far `v` is along the feather, 0 its tip and 1 its base.
fn along(feather: &Texture) -> impl Fn(f32) -> f32 {
    let (lo, hi) = extent(feather).map_or((0.0, 1.0), |(lo, hi)| (lo[1], hi[1]));
    move |v| (v - lo) / (hi - lo).max(1e-6)
}

/// The feather's brightness and alpha at `(u, v)`, each blended from its
/// four nearest texels so an icon drawn larger than it keeps smooth edges.
fn sample(feather: &Texture, u: f32, v: f32) -> (f32, u8) {
    let (w, h) = (feather.width, feather.height);
    let (fx, fy) = ((u * w as f32 - 0.5).max(0.0), (v * h as f32 - 0.5).max(0.0));
    let [light, alpha] = bilinear(fx, fy, |x, y| {
        let i = 4 * ((y as usize).min(h - 1) * w + (x as usize).min(w - 1));
        let px = &feather.rgba[i..i + 4];
        [luma(px) as f32, px[3] as f32]
    });
    (light, alpha.round().clamp(0.0, 255.0) as u8)
}

/// The mean brightness of the feather's covered texels.
fn mean_luma(feather: &Texture) -> f32 {
    let lit: Vec<f32> = (feather.rgba.chunks(4))
        .filter(|px| px[3] >= 128)
        .map(|px| luma(px) as f32)
        .collect();
    lit.iter().sum::<f32>() / lit.len().max(1) as f32
}

/// The color at `t` along the feather (0 the tip, 1 the shaft), at
/// `light` (1 its full color), with `alpha`.
fn colored(t: f32, light: f32, alpha: u8) -> [u8; 4] {
    let mix = |k: usize| TIP[k] as f32 + (SHAFT[k] as f32 - TIP[k] as f32) * t.clamp(0.0, 1.0);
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
    fn the_vane_curls_back_and_the_tip_bows_back() {
        let shaft = Bent::at(0.0, 0.0, 0.03);
        assert_eq!(shaft.position, [0.0, 0.0, 0.0]);
        assert_eq!(shaft.normal, [0.0, 0.0, 1.0]);
        // At the vane's edge and the tip, behind the base, the normal
        // leaning out.
        let edge = Bent::at(0.03, 0.0, 0.03);
        assert!(
            edge.position[2] < 0.0 && edge.normal[0] > 0.0,
            "{:?}",
            edge.normal
        );
        let tip = Bent::at(0.0, HEIGHT, 0.03);
        assert!(tip.position[2] < edge.position[2] && tip.normal[1] > 0.0);
    }

    #[test]
    fn the_extent_boxes_the_covered_texels() {
        let mut t = Texture {
            name: String::new(),
            width: 4,
            height: 8,
            rgba: vec![0; 4 * 32],
        };
        t.rgba[4 * (2 * 4 + 1) + 3] = 255;
        t.rgba[4 * (5 * 4 + 2) + 3] = 200;
        assert_eq!(extent(&t), Some(([0.25, 0.25], [0.75, 0.75])));
    }
}
