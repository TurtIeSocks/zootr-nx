//! Kokiri's Feather's model and paint: the feather on Link's cap, in its
//! own colors. Its mesh is taken off his model, cut to what its texture
//! covers (the item's material cuts nothing out) and stood upright.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{SkinnedLod, SkinnedVertex, Texture, skinned_lods, unpack};

use super::sheet::{HEIGHT, Point, Sheet, Stand, Vec3, unit};
use crate::paint::sample;

/// Where the outline runs: half covered.
const EDGE: f32 = 127.5;
/// The texels a side at which a triangle on the outline is cut along it,
/// not split further.
const FINE: f32 = 5.0;
/// The icon's samples a side of each pixel, and the share of its canvas
/// the feather spans.
const SAMPLES: usize = 4;
const SPAN: f32 = 0.94;

/// The feather `shape` of Link's model `body`, drawn by `texture`, upright.
pub(super) fn sheet(body: &[u8], shape: &str, texture: &Texture) -> Result<Sheet> {
    let lods = skinned_lods(body, shape)?;
    let worn = lods.first().context("no feather on the cap")?;
    let stand = Stand::of(worn)?;
    let mut sheet = cut(worn, texture);
    let points = &mut sheet.points;
    for p in points.iter_mut() {
        let [x, y, z, w] = p.tangent;
        let [x, y, z] = unit(stand.upright([x, y, z]));
        p.position = stand.stood(p.position);
        p.normal = unit(stand.upright(p.normal));
        p.tangent = [x, y, z, w];
    }
    // Its quill reaches below the vane: base to tip, it's `HEIGHT` tall.
    let ys = points.iter().map(|p| p.position[1]);
    let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
    let scale = HEIGHT / (hi - lo).max(1e-6);
    for p in points {
        let [x, y, z] = p.position;
        p.position = [x, y - lo, z].map(|c| c * scale);
    }
    Ok(sheet)
}

/// The triangles of `worn` less what `texture` leaves clear.
fn cut(worn: &SkinnedLod, texture: &Texture) -> Sheet {
    let mut cut = Cut {
        texture,
        sheet: Sheet::default(),
        seen: HashMap::new(),
    };
    for tri in worn.indices.as_chunks::<3>().0 {
        cut.triangle(tri.map(|i| point(&worn.vertices[i as usize])));
    }
    cut.sheet
}

fn point(v: &SkinnedVertex) -> Point {
    let [x, y, z, _] = unpack(v.normal);
    Point {
        position: v.position,
        uv: v.uv,
        normal: [x, y, z],
        tangent: unpack(v.tangent),
    }
}

struct Cut<'a> {
    texture: &'a Texture,
    sheet: Sheet,
    /// Each point's index, by the bits of its place and UV.
    seen: HashMap<[u32; 5], usize>,
}

impl Cut<'_> {
    /// Adds `t` if it's covered, drops it if it's clear, and on the outline
    /// splits it in four, the smallest cut along it.
    fn triangle(&mut self, t: [Point; 3]) {
        let (w, h) = (self.texture.width as f32, self.texture.height as f32);
        let texels = t.map(|p| [p.uv[0] * w, p.uv[1] * h]);
        match covered(self.texture, texels) {
            Some(false) => {}
            Some(true) => self.add(&t),
            None if longest(texels) > FINE => {
                let [a, b, c] = t;
                let [ab, bc, ca] = [between(a, b, 0.5), between(b, c, 0.5), between(c, a, 0.5)];
                for t in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
                    self.triangle(t);
                }
            }
            None => {
                let cover = t.map(|p| sample(self.texture, p.uv[0], p.uv[1])[3]);
                let mut ring = vec![];
                for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                    if cover[i] >= EDGE {
                        ring.push(t[i]);
                    }
                    if (cover[i] >= EDGE) != (cover[j] >= EDGE) {
                        let at = (EDGE - cover[i]) / (cover[j] - cover[i]);
                        ring.push(between(t[i], t[j], at));
                    }
                }
                self.add(&ring);
            }
        }
    }

    /// Adds the convex `ring` as a fan.
    fn add(&mut self, ring: &[Point]) {
        let ids: Vec<usize> = (ring.iter())
            .map(|p| {
                let ([x, y, z], [u, v]) = (p.position, p.uv);
                *(self.seen.entry([x, y, z, u, v].map(f32::to_bits))).or_insert_with(|| {
                    self.sheet.points.push(*p);
                    self.sheet.points.len() - 1
                })
            })
            .collect();
        for k in 2..ids.len() {
            self.sheet.tris.push([ids[0], ids[k - 1], ids[k]]);
        }
    }
}

/// The point `t` of the way from `a` to `b`.
fn between(a: Point, b: Point, t: f32) -> Point {
    fn mix<const N: usize>(a: [f32; N], b: [f32; N], t: f32) -> [f32; N] {
        std::array::from_fn(|k| a[k] * (1.0 - t) + b[k] * t)
    }
    let [x, y, z, _] = mix(a.tangent, b.tangent, t);
    let [x, y, z] = unit([x, y, z]);
    Point {
        position: mix(a.position, b.position, t),
        uv: mix(a.uv, b.uv, t),
        normal: unit(mix(a.normal, b.normal, t)),
        tangent: [x, y, z, a.tangent[3]],
    }
}

/// The longest side of the triangle `t`, in texels.
fn longest(t: [[f32; 2]; 3]) -> f32 {
    let side = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    side(t[0], t[1]).max(side(t[1], t[2])).max(side(t[2], t[0]))
}

/// Whether every texel the triangle `t` touches is covered, or `None` where
/// some are and some aren't.
fn covered(texture: &Texture, t: [[f32; 2]; 3]) -> Option<bool> {
    let (w, h) = (texture.width, texture.height);
    let range = |k: usize, n: usize| {
        let lo = t.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
        let hi = t.iter().map(|p| p[k]).fold(f32::MIN, f32::max);
        let texel = |c: f32| (c.floor().max(0.0) as usize).min(n - 1);
        texel(lo - 0.5)..=texel(hi + 0.5)
    };
    // A texel's middle this far outside a side still touches the triangle.
    let area = edge(t[0], t[1], t[2]);
    let touches = |p: [f32; 2]| {
        (0..3).all(|i| {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let far = (a[0] - b[0]).hypot(a[1] - b[1]);
            edge(a, b, p) * area.signum() >= -far
        })
    };
    let (mut some, mut all) = (false, true);
    for y in range(1, h) {
        for x in range(0, w) {
            if touches([x as f32 + 0.5, y as f32 + 0.5]) {
                let on = texture.rgba[4 * (y * w + x) + 3] >= 128;
                (some, all) = (some || on, all && on);
            }
        }
    }
    (some == all).then_some(all)
}

/// Twice the area of the triangle `a`, `b`, `p`, its sign the way it winds.
fn edge(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// The cap feather's `texture` as an albedo of `width` by `height` texels,
/// the same UVs. A clear texel takes the mean of the covered ones, so no
/// rim shows where the mesh's edge samples it.
pub(super) fn albedo(texture: &Texture, width: usize, height: usize) -> Vec<u8> {
    let full = filled(texture);
    let texel = |i: usize| {
        let u = ((i % width) as f32 + 0.5) / width as f32;
        let v = ((i / width) as f32 + 0.5) / height as f32;
        sample(&full, u, v).map(|c| c.round().clamp(0.0, 255.0) as u8)
    };
    (0..width * height).flat_map(texel).collect()
}

/// `texture` with its clear texels the mean of its covered ones, and every
/// texel opaque.
fn filled(texture: &Texture) -> Texture {
    let covered = || texture.rgba.chunks(4).filter(|px| px[3] >= 128);
    let count = covered().count().max(1) as u32;
    let mean: [u8; 3] =
        std::array::from_fn(|k| (covered().map(|px| px[k] as u32).sum::<u32>() / count) as u8);
    let mut full = texture.clone();
    for px in full.rgba.chunks_mut(4) {
        if px[3] < 128 {
            px[..3].copy_from_slice(&mean);
        }
        px[3] = 255;
    }
    full
}

/// The feather `sheet`, drawn by `texture`, on `icon`'s canvas, tip to the
/// top right as Roc's leans; transparent elsewhere.
pub(super) fn icon(sheet: &Sheet, texture: &Texture, icon: &mut Texture) {
    let full = filled(texture);
    let (w, h) = (icon.width * SAMPLES, icon.height * SAMPLES);
    // Leaning, in metres, down the canvas as its rows run.
    let lean = |[x, y, _]: Vec3| [x + y, x - y].map(|c| c * std::f32::consts::FRAC_1_SQRT_2);
    let span = |k: usize| {
        let at = sheet.points.iter().map(|p| lean(p.position)[k]);
        at.fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(c), h.max(c)))
    };
    let (across, down) = (span(0), span(1));
    let size = (across.1 - across.0).max(down.1 - down.0).max(1e-6);
    let scale = w.min(h) as f32 * SPAN / size;
    let onto = |p: Vec3| {
        let [x, y] = lean(p);
        let x = w as f32 / 2.0 + (x - (across.0 + across.1) / 2.0) * scale;
        let y = h as f32 / 2.0 + (y - (down.0 + down.1) / 2.0) * scale;
        ([x, y], p[2])
    };
    // Each sample's depth and UV, the nearest face's.
    let mut drawn: Vec<Option<(f32, [f32; 2])>> = vec![None; w * h];
    for tri in &sheet.tris {
        let at = tri.map(|i| onto(sheet.points[i].position));
        let [a, b, c] = at.map(|(p, _)| p);
        let area = edge(a, b, c);
        if area.abs() < 1e-6 {
            continue;
        }
        let span = |k: usize, n: usize| {
            let lo = a[k].min(b[k]).min(c[k]).floor().max(0.0) as usize;
            let hi = a[k].max(b[k]).max(c[k]).ceil().max(0.0) as usize;
            lo.min(n)..hi.min(n)
        };
        for y in span(1, h) {
            for x in span(0, w) {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let share = [edge(b, c, p), edge(c, a, p), edge(a, b, p)].map(|e| e / area);
                if share.iter().any(|s| *s < 0.0) {
                    continue;
                }
                let z: f32 = (0..3).map(|k| share[k] * at[k].1).sum();
                let spot = &mut drawn[y * w + x];
                if spot.is_none_or(|(near, _)| z > near) {
                    let uv = [0, 1].map(|i| {
                        let of = |k: usize| share[k] * sheet.points[tri[k]].uv[i];
                        (0..3).map(of).sum()
                    });
                    *spot = Some((z, uv));
                }
            }
        }
    }
    let width = icon.width;
    for (i, px) in icon.rgba.chunks_mut(4).enumerate() {
        let (x, y) = (i % width * SAMPLES, i / width * SAMPLES);
        let spots = (0..SAMPLES * SAMPLES)
            .filter_map(|k| drawn[(y + k / SAMPLES) * w + x + k % SAMPLES])
            .map(|(_, [u, v])| sample(&full, u, v));
        let (mut sum, mut n) = ([0.0; 3], 0);
        for texel in spots {
            (0..3).for_each(|k| sum[k] += texel[k]);
            n += 1;
        }
        let [r, g, b] = sum.map(|c| (c / n.max(1) as f32).round() as u8);
        let alpha = 255 * n / (SAMPLES * SAMPLES);
        px.copy_from_slice(&[r, g, b, alpha as u8]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square texture of `n` texels, its left half covered.
    fn half(n: usize) -> Texture {
        Texture {
            name: String::new(),
            width: n,
            height: n,
            rgba: (0..n * n)
                .flat_map(|i| [200, 100, 50, if i % n < n / 2 { 255 } else { 0 }])
                .collect(),
        }
    }

    #[test]
    fn a_mesh_keeps_only_what_its_texture_covers() {
        let at = |u: f32, v: f32| SkinnedVertex {
            position: [u, v, 0.0],
            uv: [u, v],
            normal: 0,
            tangent: 0,
            skin: vec![],
        };
        let square = SkinnedLod {
            vertices: vec![at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let cut = cut(&square, &half(32));
        let area = |t: &[usize; 3]| {
            let [a, b, c] = t.map(|i| cut.points[i].uv);
            edge(a, b, c) / 2.0
        };
        let whole: f32 = cut.tris.iter().map(area).sum();
        assert!((whole - 0.5).abs() < 0.02, "{whole} of it kept");
        let right = cut.points.iter().map(|p| p.uv[0]).fold(0.0, f32::max);
        assert!((right - 0.5).abs() < 0.03, "kept up to {right}");
        assert!(cut.tris.iter().all(|t| area(t) >= 0.0), "a turned triangle");
    }

    #[test]
    fn a_clear_texel_takes_the_covered_ones_color() {
        let mut t = half(4);
        t.rgba[4 * 3..4 * 4].copy_from_slice(&[0, 0, 0, 0]);
        assert_eq!(filled(&t).rgba[4 * 3..4 * 4], [200, 100, 50, 255]);
        assert_eq!(albedo(&t, 2, 2).len(), 16);
    }
}
