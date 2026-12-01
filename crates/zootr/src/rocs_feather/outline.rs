//! The feather's outline as a mesh. The item's material draws every texel
//! it covers (no cutout), so the mesh itself is cut to the feather: traced
//! from the quill texture's brightness by marching squares.

use std::collections::HashMap;

use ounce_formats::Texture;

use super::model::CUT;
use crate::colors::paint::luma;

/// Where the outline runs: halfway through the cut.
const EDGE: f32 = (CUT.0 + CUT.1) / 2.0;

/// A traced feather: its vertices as UVs of the quill texture, and the
/// triangles between them.
pub(super) struct Outline {
    pub uvs: Vec<[f32; 2]>,
    pub tris: Vec<[usize; 3]>,
}

/// The largest feather within the UV box `lo..hi` of `quill`, its holes
/// filled.
pub(super) fn trace(quill: &Texture, lo: [f32; 2], hi: [f32; 2]) -> Outline {
    let (w, h) = (quill.width, quill.height);
    let texel = |t: f32, n: usize| ((t * n as f32 - 0.5).round().max(0.0) as usize).min(n - 1);
    let (x0, y0) = (texel(lo[0], w), texel(lo[1], h));
    let (cw, ch) = (texel(hi[0], w) - x0 + 1, texel(hi[1], h) - y0 + 1);
    let mut light: Vec<f32> = (0..cw * ch)
        .map(|i| {
            let k = 4 * ((y0 + i / cw) * w + x0 + i % cw);
            luma(&quill.rgba[k..k + 4]) as f32
        })
        .collect();
    blur(&mut light, cw, ch);
    solid(&mut light, cw, ch);

    let mut out = Outline {
        uvs: vec![],
        tris: vec![],
    };
    let mut seen: HashMap<(usize, usize, u8), usize> = HashMap::new();
    let at = |x: usize, y: usize| light[y * cw + x];
    for y in 0..ch - 1 {
        for x in 0..cw - 1 {
            // The cell's corners in turn, and between each and the next.
            let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let mut ring = vec![];
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                if at(a.0, a.1) >= EDGE {
                    ring.push(((a.0, a.1, 2), [a.0 as f32, a.1 as f32]));
                }
                if (at(a.0, a.1) >= EDGE) != (at(b.0, b.1) >= EDGE) {
                    // Keyed and placed from the edge's first end, so both
                    // cells beside it share the vertex.
                    let (a, b) = if a <= b { (a, b) } else { (b, a) };
                    let (la, lb) = (at(a.0, a.1), at(b.0, b.1));
                    let t = (EDGE - la) / (lb - la);
                    let along = u8::from(a.0 == b.0);
                    let p = [
                        a.0 as f32 + t * (b.0 as f32 - a.0 as f32),
                        a.1 as f32 + t * (b.1 as f32 - a.1 as f32),
                    ];
                    ring.push(((a.0, a.1, along), p));
                }
            }
            // Its points all lie on the cell's edge in order, so the ring is
            // convex and a fan covers it.
            let ids: Vec<usize> = (ring.into_iter())
                .map(|(key, p)| {
                    *seen.entry(key).or_insert_with(|| {
                        out.uvs.push([
                            (x0 as f32 + p[0] + 0.5) / w as f32,
                            (y0 as f32 + p[1] + 0.5) / h as f32,
                        ]);
                        out.uvs.len() - 1
                    })
                })
                .collect();
            for k in 2..ids.len() {
                out.tris.push([ids[0], ids[k - 1], ids[k]]);
            }
        }
    }
    out
}

/// Softens `light` (`cw` by `ch`) by a binomial blur across and down, so
/// the outline follows the feather's shape rather than its texels' steps.
fn blur(light: &mut [f32], cw: usize, ch: usize) {
    const TAPS: [f32; 5] = [1.0, 4.0, 6.0, 4.0, 1.0];
    let pass = |light: &[f32], step: usize, len: usize, at: &dyn Fn(usize) -> usize| -> Vec<f32> {
        (0..light.len())
            .map(|i| {
                let k = at(i) as isize;
                let sum: f32 = (TAPS.iter().enumerate())
                    .map(|(t, w)| {
                        let j = (k + t as isize - 2).clamp(0, len as isize - 1) as usize;
                        w * light[(i as isize + (j as isize - k) * step as isize) as usize]
                    })
                    .sum();
                sum / 16.0
            })
            .collect()
    };
    let across = pass(light, 1, cw, &|i| i % cw);
    let down = pass(&across, cw, ch, &|i| i / cw);
    light.copy_from_slice(&down);
}

/// Makes `light` (`cw` by `ch`) one solid feather: dark at the border so
/// the outline closes, lit in its holes (the vanes' dark grooves), and
/// dark at every lit patch but the largest (specks, the other feather).
fn solid(light: &mut [f32], cw: usize, ch: usize) {
    let border =
        |i: usize| i.is_multiple_of(cw) || i / cw == 0 || i % cw == cw - 1 || i / cw == ch - 1;
    for (i, l) in light.iter_mut().enumerate() {
        if border(i) {
            *l = 0.0;
        }
    }
    let dark: Vec<bool> = light.iter().map(|&l| l < EDGE).collect();
    let outside = flood(&dark, cw, (0..dark.len()).filter(|&i| border(i)));
    for (i, l) in light.iter_mut().enumerate() {
        if dark[i] && !outside[i] {
            *l = CUT.1;
        }
    }
    let lit: Vec<bool> = light.iter().map(|&l| l >= EDGE).collect();
    let mut kept = vec![false; lit.len()];
    let mut done = vec![false; lit.len()];
    for i in 0..lit.len() {
        if lit[i] && !done[i] {
            let patch = flood(&lit, cw, [i]);
            let n = patch.iter().filter(|&&p| p).count();
            for (d, &p) in done.iter_mut().zip(&patch) {
                *d |= p;
            }
            if n > kept.iter().filter(|&&k| k).count() {
                kept = patch;
            }
        }
    }
    for (l, (&on, &keep)) in light.iter_mut().zip(lit.iter().zip(&kept)) {
        if on && !keep {
            *l = 0.0;
        }
    }
}

/// The cells of `open` (a grid `cw` wide) reached from `from` through
/// edge-sharing open cells.
fn flood(open: &[bool], cw: usize, from: impl IntoIterator<Item = usize>) -> Vec<bool> {
    let mut reached = vec![false; open.len()];
    let mut todo: Vec<usize> = from.into_iter().filter(|&i| open[i]).collect();
    while let Some(i) = todo.pop() {
        if reached[i] {
            continue;
        }
        reached[i] = true;
        let (x, y) = (i % cw, i / cw);
        let near = [
            (x > 0).then(|| i - 1),
            (x + 1 < cw).then(|| i + 1),
            (y > 0).then(|| i - cw),
            (i + cw < open.len()).then(|| i + cw),
        ];
        todo.extend(
            near.into_iter()
                .flatten()
                .filter(|&j| open[j] && !reached[j]),
        );
    }
    reached
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square texture of `n` texels, dark but where `lit` says.
    fn texture(n: usize, lit: impl Fn(usize, usize) -> bool) -> Texture {
        let rgba = (0..n * n)
            .flat_map(|i| {
                let c = if lit(i % n, i / n) { 120 } else { 0 };
                [c, c, c, 255]
            })
            .collect();
        Texture {
            name: String::new(),
            width: n,
            height: n,
            rgba,
        }
    }

    fn area(o: &Outline) -> f32 {
        (o.tris.iter())
            .map(|t| {
                let [a, b, c] = t.map(|i| o.uvs[i]);
                ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
            })
            .sum()
    }

    #[test]
    fn the_outline_covers_the_lit_patch_and_nothing_else() {
        // A lit 10 by 10 block, a hole in it and a speck away from it.
        let t = texture(32, |x, y| {
            let block = (8..18).contains(&x) && (8..18).contains(&y) && (x, y) != (12, 12);
            block || (x, y) == (25, 25)
        });
        let o = trace(&t, [0.0, 0.0], [1.0, 1.0]);
        // The whole block, its hole filled, and the blur's spread around it
        // at most a texel; the speck gone.
        let side = |n: f32| (n / 32.0f32).powi(2);
        assert!((side(10.0)..side(12.0)).contains(&area(&o)), "{}", area(&o));
        assert!(
            o.uvs.iter().all(|uv| uv[0] < 0.6 && uv[1] < 0.6),
            "the speck kept"
        );
    }
}
