//! The feather's outline as a mesh. The item's material draws every texel
//! it covers (no cutout), so the mesh itself is cut to the feather: traced
//! from the texture's alpha by marching squares.

use std::collections::HashMap;

use ounce_formats::Texture;

/// Where the outline runs: half covered.
const EDGE: f32 = 127.5;
/// Texels a side of each traced cell: the alpha averaged over each block,
/// which keeps the mesh under 16-bit indices and the splits in the vane.
const STEP: usize = 2;
/// Patches smaller than this many cells are specks, not feather.
const SPECK: usize = 6;

/// A traced feather: its vertices as UVs of the texture, and the
/// triangles between them.
pub(super) struct Outline {
    pub uvs: Vec<[f32; 2]>,
    pub tris: Vec<[usize; 3]>,
}

/// The feather in `texture`, its specks dropped.
pub(super) fn trace(texture: &Texture) -> Outline {
    let (w, h) = (texture.width, texture.height);
    let (cw, ch) = (w / STEP, h / STEP);
    let mut cover: Vec<f32> = (0..cw * ch)
        .map(|i| {
            let (x, y) = (i % cw * STEP, i / cw * STEP);
            let block = (0..STEP * STEP).map(|k| {
                let p = (y + k / STEP) * w + x + k % STEP;
                texture.rgba[4 * p + 3] as f32
            });
            block.sum::<f32>() / (STEP * STEP) as f32
        })
        .collect();
    clean(&mut cover, cw, ch);

    let mut out = Outline {
        uvs: vec![],
        tris: vec![],
    };
    let mut seen: HashMap<(usize, usize, u8), usize> = HashMap::new();
    let at = |x: usize, y: usize| cover[y * cw + x];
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
                        // A cell's value stands for its block's middle.
                        let mid = STEP as f32 / 2.0;
                        out.uvs.push([
                            (p[0] * STEP as f32 + mid) / w as f32,
                            (p[1] * STEP as f32 + mid) / h as f32,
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

/// Clears `cover` (`cw` by `ch`) at its border, so the outline closes;
/// clears every covered patch smaller than [`SPECK`] cells (specks), and
/// covers every clear one (pinholes along the barbs).
fn clean(cover: &mut [f32], cw: usize, ch: usize) {
    for (i, c) in cover.iter_mut().enumerate() {
        let (x, y) = (i % cw, i / cw);
        if x == 0 || y == 0 || x == cw - 1 || y == ch - 1 {
            *c = 0.0;
        }
    }
    for (covered, to) in [(true, 0.0), (false, 255.0)] {
        let open: Vec<bool> = cover.iter().map(|&c| (c >= EDGE) == covered).collect();
        let mut done = vec![false; open.len()];
        for i in 0..open.len() {
            if open[i] && !done[i] {
                let patch = flood(&open, cw, i);
                for &j in &patch {
                    done[j] = true;
                }
                if patch.len() < SPECK {
                    for &j in &patch {
                        cover[j] = to;
                    }
                }
            }
        }
    }
}

/// The cells of `open` (a grid `cw` wide) reached from `from` through
/// edge-sharing open cells.
fn flood(open: &[bool], cw: usize, from: usize) -> Vec<usize> {
    let mut reached = vec![false; open.len()];
    let (mut todo, mut patch) = (vec![from], vec![]);
    while let Some(i) = todo.pop() {
        if reached[i] {
            continue;
        }
        reached[i] = true;
        patch.push(i);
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
    patch
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square texture of `n` texels, clear but where `on` says.
    fn texture(n: usize, on: impl Fn(usize, usize) -> bool) -> Texture {
        let rgba = (0..n * n)
            .flat_map(|i| [9, 9, 9, if on(i % n, i / n) { 255 } else { 0 }])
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
    fn the_outline_covers_the_feather_and_drops_specks() {
        // A 24 by 24 block with an 8 by 8 hole and a pinhole in it, and a
        // speck apart.
        let t = texture(64, |x, y| {
            let block = (16..40).contains(&x) && (16..40).contains(&y);
            let hole = (20..28).contains(&x) && (20..28).contains(&y);
            let pin = (32..34).contains(&x) && (32..34).contains(&y);
            (block && !hole && !pin) || ((50..52).contains(&x) && (50..52).contains(&y))
        });
        let o = trace(&t);
        // The block less its hole, the pinhole covered, give or take a cell
        // around each edge.
        let side = |n: f32| (n / 64.0f32).powi(2);
        let want = side(24.0) - side(8.0);
        assert!(
            (area(&o) - want).abs() < side(24.0) * 0.2,
            "{} for {want}",
            area(&o)
        );
        assert!(o.uvs.iter().all(|uv| uv[0] < 0.7), "the speck kept");
        // The hole stays open: no triangle's middle lies in it.
        let inside = |p: [f32; 2]| (0.34..0.4).contains(&p[0]) && (0.34..0.4).contains(&p[1]);
        let mids = o.tris.iter().map(|t| {
            let [a, b, c] = t.map(|i| o.uvs[i]);
            [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0]
        });
        assert_eq!(mids.filter(|&m| inside(m)).count(), 0, "the hole filled");
    }
}
