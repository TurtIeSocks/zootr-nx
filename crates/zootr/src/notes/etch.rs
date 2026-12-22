//! A song's icon etched into its note's glass: sunk into a copy of the
//! glass's normal map at each of the glyph's heads. The map keeps X in
//! its color and Y in its alpha, 128 being level.

use ounce_formats::Texture;

use super::glyph::Etch;

/// How steep the icon's sunk edges slope.
const RELIEF: f32 = 2.0;

/// How much of the glass's facets a note keeps: all of them scattered the
/// light until nothing showed through, none looked like plastic.
const FACETS: f32 = 0.2;

/// `normals` with its facets at [`FACETS`] of their slope.
pub fn soften(normals: &mut Texture) {
    for v in &mut normals.rgba {
        *v = (128.0 + (*v as f32 - 128.0) * FACETS).round() as u8;
    }
}

/// `normals` with `icon` sunk at each of `etches`: level where the icon
/// covers, so the glass's facets give way to it, its edges sloping in.
pub fn etch(normals: &mut Texture, icon: &Texture, etches: &[Etch]) {
    let (w, h) = (normals.width, normals.height);
    for e in etches {
        for (x, y) in texels(w, h, e) {
            let cover = |dx: f32, dy: f32| coverage(icon, e, w, h, x as f32 + dx, y as f32 + dy);
            let under = cover(0.0, 0.0);
            let slope = [
                (cover(1.0, 0.0) - cover(-1.0, 0.0)) * RELIEF,
                (cover(0.0, 1.0) - cover(0.0, -1.0)) * RELIEF,
            ];
            let at = 4 * (y * w + x);
            let was = [normals.rgba[at], normals.rgba[at + 3]].map(|v| (v as f32 - 128.0) / 127.0);
            let [nx, ny] = [0, 1].map(|k| was[k] * (1.0 - under) + slope[k]);
            let level = |n: f32| (128.0 + 127.0 * n.clamp(-1.0, 1.0)).round() as u8;
            let (xv, yv) = (level(nx), level(ny));
            normals.rgba[at..at + 4].copy_from_slice(&[xv, xv, xv, yv]);
        }
    }
}

/// Whether texel `x`, `y` of a `w` by `h` map lies under an etch: the
/// texels [`etch`] writes.
pub fn under(w: usize, h: usize, x: usize, y: usize, etches: &[Etch]) -> bool {
    etches.iter().any(|e| {
        let [u, v] = [(x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32];
        (u - e.centre[0]).abs() <= e.half[0] && (v - e.centre[1]).abs() <= e.half[1]
    })
}

/// Every texel under `e`.
fn texels(w: usize, h: usize, e: &Etch) -> impl Iterator<Item = (usize, usize)> {
    let span = |k: usize, size: usize| {
        let lo = ((e.centre[k] - e.half[k]) * size as f32).floor().max(0.0) as usize;
        let hi = ((e.centre[k] + e.half[k]) * size as f32).ceil() as usize;
        lo..hi.min(size)
    };
    let rows = span(1, h);
    let etch = [*e];
    rows.flat_map(move |y| span(0, w).map(move |x| (x, y)))
        .filter(move |&(x, y)| under(w, h, x, y, &etch))
}

/// How much of texel `x`, `y` of a `w` by `h` map the icon covers, from 0
/// to 1: its alpha, sampled between its texels and softened over its
/// neighbours, which smooths the icon's grain into a clean edge.
fn coverage(icon: &Texture, e: &Etch, w: usize, h: usize, x: f32, y: f32) -> f32 {
    let at = |k: usize, p: f32, size: usize| {
        let t = ((p + 0.5) / size as f32 - e.centre[k]) / (2.0 * e.half[k]) + 0.5;
        t * [icon.width, icon.height][k] as f32 - 0.5
    };
    let (u, v) = (at(0, x, w), at(1, y, h));
    let mut sum = 0.0;
    for dv in [-1.0, 0.0, 1.0] {
        for du in [-1.0, 0.0, 1.0] {
            sum += alpha(icon, u + du, v + dv);
        }
    }
    sum / 9.0
}

/// The icon's alpha at `u`, `v`, between its texels: 0 off its edge.
fn alpha(icon: &Texture, u: f32, v: f32) -> f32 {
    let texel = |i: i64, j: i64| -> f32 {
        let inside = (0..icon.width as i64).contains(&i) && (0..icon.height as i64).contains(&j);
        match inside {
            true => icon.rgba[4 * (j as usize * icon.width + i as usize) + 3] as f32 / 255.0,
            false => 0.0,
        }
    };
    let (i, j) = (u.floor() as i64, v.floor() as i64);
    let (fu, fv) = (u - u.floor(), v - v.floor());
    let top = texel(i, j) * (1.0 - fu) + texel(i + 1, j) * fu;
    let bottom = texel(i, j + 1) * (1.0 - fu) + texel(i + 1, j + 1) * fu;
    top * (1.0 - fv) + bottom * fv
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texture(w: usize, h: usize, px: [u8; 4]) -> Texture {
        Texture {
            name: String::new(),
            width: w,
            height: h,
            rgba: px.repeat(w * h),
        }
    }

    /// A 16 by 16 icon, its middle 8 by 8 solid.
    fn icon() -> Texture {
        let mut t = texture(16, 16, [255, 255, 255, 0]);
        for y in 4..12 {
            for x in 4..12 {
                t.rgba[4 * (y * 16 + x) + 3] = 255;
            }
        }
        t
    }

    /// An etch over the middle half of a 64 by 64 map.
    const MIDDLE: Etch = Etch {
        centre: [0.5, 0.5],
        half: [0.25, 0.25],
    };

    #[test]
    fn the_icon_levels_its_middle_slopes_its_edges_and_leaves_the_rest() {
        let tilted = [180, 180, 180, 90];
        let mut t = texture(64, 64, tilted);
        etch(&mut t, &icon(), &[MIDDLE]);
        let at = |x: usize, y: usize| &t.rgba[4 * (y * 64 + x)..4 * (y * 64 + x) + 4];
        assert_eq!(at(32, 32), [128, 128, 128, 128], "level under the icon");
        assert!(at(24, 32)[0] > 128 + 20, "its left edge slopes in, X up");
        assert!(at(32, 24)[3] > 128 + 20, "its top edge slopes in, Y up");
        assert_eq!(at(2, 2), tilted, "off the etch");
        assert_eq!(at(18, 18), tilted, "on the etch, off the icon");
    }

    #[test]
    fn soften_lays_each_facet_nearer_level() {
        let mut t = texture(2, 2, [228, 228, 228, 28]);
        soften(&mut t);
        assert_eq!(t.rgba[..4], [148, 148, 148, 108]);
    }

    #[test]
    fn under_holds_the_texels_etch_writes() {
        assert!(under(64, 64, 32, 32, &[MIDDLE]));
        assert!(under(64, 64, 16, 47, &[MIDDLE]));
        assert!(!under(64, 64, 15, 32, &[MIDDLE]));
        assert!(!under(64, 64, 32, 48, &[MIDDLE]));
    }
}
