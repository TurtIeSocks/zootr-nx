//! Recoloring texels: a band of hues moved to a color, or each texel
//! tinted by its brightness. The one copy of each, for Colors and every
//! feature that paints a model (medallions, key tints, tunics, bags).

mod canvas;
mod look;

pub use canvas::{Canvas, GOLD, sample};
pub(crate) use canvas::{Place, Upright, VIOLET, lit};
pub(crate) use look::{Corner, Host, Look, Shine};

pub type Color = [u8; 3];

/// Hues from one to another, in turns. A band whose first hue is past its
/// last wraps through red: `(0.92, 0.06)` is the reds either side of 0.
pub type Hues = (f32, f32);

/// Below this a texel is too grey to count as its hue (a chain, a seam).
const BAND_SATURATION: f32 = 0.25;

/// A square texture cut into numbered pieces: each box, its left, top, right
/// and bottom in pixels of [`CUT_SIDE`], with the piece it's in. The first box
/// a texel is in says, and one in none is piece 0.
pub type Cut = &'static [([u16; 4], u8)];

/// The side a [`Cut`]'s boxes are measured on, whatever the texture's own.
const CUT_SIDE: f32 = 512.0;

/// Which piece of `cut` the texel at `[x, y]`, shares of the sides, is in.
fn piece(cut: Cut, at: [f32; 2]) -> u8 {
    let [x, y] = at.map(|v| v * CUT_SIDE);
    let holds = |&&([left, top, right, bottom], _): &&([u16; 4], u8)| {
        (f32::from(left)..f32::from(right)).contains(&x)
            && (f32::from(top)..f32::from(bottom)).contains(&y)
    };
    cut.iter().find(holds).map_or(0, |(_, piece)| *piece)
}

/// The texels of a texture a paint takes. A band of hues is one, and an
/// icon narrows it: a picture of the whole item, lit, has the part's hue
/// in other places too (the blade reflects the hilt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    hues: Hues,
    /// Past the first, up to the second.
    saturation: (f32, f32),
    /// From the first to the second, as shares of the height, from the top.
    rows: (f32, f32),
    /// The piece of a cut texture it's in.
    piece: Option<(Cut, u8)>,
    /// Whether it leaves out the clear texels around a picture.
    drawn: bool,
}

impl Part {
    pub const ALL: Part = Part {
        hues: (0.0, 1.0),
        saturation: (-1.0, 1.0),
        rows: (0.0, 1.0),
        piece: None,
        drawn: false,
    };

    /// The colored texels in a band of hues.
    pub const fn hues(hues: Hues) -> Part {
        Part {
            hues,
            ..Part::ALL.over(BAND_SATURATION)
        }
    }

    /// Only those more saturated than `floor`.
    pub const fn over(mut self, floor: f32) -> Part {
        self.saturation.0 = floor;
        self
    }

    /// Only those no more saturated than `top`: the greys.
    pub const fn under(mut self, top: f32) -> Part {
        self.saturation.1 = top;
        self
    }

    /// Only those between two heights, shares of the whole from the top.
    pub const fn rows(self, from: f32, to: f32) -> Part {
        Part {
            rows: (from, to),
            ..self
        }
    }

    /// Only those in piece `piece` of a texture cut by `cut`.
    pub const fn piece(self, cut: Cut, piece: u8) -> Part {
        Part {
            piece: Some((cut, piece)),
            ..self
        }
    }

    /// Only those that show.
    pub const fn drawn(self) -> Part {
        Part {
            drawn: true,
            ..self
        }
    }

    /// Whether no texel is in both, by saturation or by piece alone.
    pub fn apart(&self, other: &Part) -> bool {
        let pieces = self.piece.zip(other.piece);
        pieces.is_some_and(|((cut, mine), (theirs, other))| cut == theirs && mine != other)
            || self.saturation.1 <= other.saturation.0
            || other.saturation.1 <= self.saturation.0
    }

    /// The hue, saturation and value of texel `px`, `at` those shares of
    /// the width and the height, when it's one of these. A wrapping band's
    /// hues past red come back above 1, so a band's hues average and
    /// subtract without the seam.
    pub fn take(&self, px: &[u8], at: [f32; 2]) -> Option<(f32, f32, f32)> {
        let (h, s, v) = hsv([px[0], px[1], px[2]]);
        let (lo, hi) = self.hues;
        let h = match lo <= hi {
            true => (lo..=hi).contains(&h).then_some(h),
            false if h >= lo => Some(h),
            false => (h <= hi).then_some(h + 1.0),
        }?;
        let here = s > self.saturation.0
            && s <= self.saturation.1
            && (self.rows.0..=self.rows.1).contains(&at[1])
            && self.piece.is_none_or(|(cut, n)| piece(cut, at) == n)
            && !(self.drawn && px[3] == 0);
        here.then_some((h, s, v))
    }

    /// Each of `rgba`'s texels that is one of these.
    pub fn texels(self, rgba: &[u8]) -> impl Iterator<Item = &[u8]> {
        let texels = places(rgba.len()).zip(rgba.chunks(4));
        texels.filter_map(move |(at, px)| self.take(px, at).map(|_| px))
    }
}

impl From<Hues> for Part {
    fn from(hues: Hues) -> Part {
        Part::hues(hues)
    }
}

/// How far across and down its texture each texel of `len` bytes is, 0 to 1.
/// Texels go row by row, so a texel's place in the file is its height, to
/// within a row. How far across holds for a square texture, the only kind
/// [`Part::piece`] cuts.
pub fn places(len: usize) -> impl Iterator<Item = [f32; 2]> {
    let n = len / 4;
    let side = n.isqrt().max(1);
    (0..n).map(move |i| [(i % side) as f32 / side as f32, i as f32 / n as f32])
}

/// A part and the hue, saturation and value its texels move to.
pub struct Band {
    pub part: Part,
    pub to: (f32, f32, f32),
}

/// A texel's hue, saturation and value, when it's colored and its hue is
/// in `hues` ([`Part::take`]).
pub fn in_band(px: &[u8], hues: Hues) -> Option<(f32, f32, f32)> {
    Part::hues(hues).take(px, [0.0; 2])
}

/// The average hue, saturation and value of `rgba`'s texels in `part`. A
/// wrapping band's hue may come back above 1.
pub fn mean(rgba: &[u8], part: impl Into<Part>) -> Option<(f32, f32, f32)> {
    let part = part.into();
    let texels = places(rgba.len()).zip(rgba.chunks(4));
    let taken = texels.filter_map(|(at, px)| part.take(px, at));
    let (n, h, s, v) = taken.fold((0, 0.0, 0.0, 0.0), |(n, h, s, v), t| {
        (n + 1, h + t.0, s + t.1, v + t.2)
    });
    let count = n as f32;
    (n > 0).then(|| (h / count, s / count, v / count))
}

/// Each band's texels moved to its color: hue shifted, saturation and
/// value scaled by the band's own average to the color's, so the band
/// keeps its grain. Texels of no band, and greys, keep theirs. Every band
/// reads the texels as they were, so one band's new color never falls
/// into the next.
pub fn shift(rgba: &mut [u8], bands: &[Band]) {
    let from: Vec<_> = bands.iter().map(|b| mean(rgba, b.part)).collect();
    for (at, px) in places(rgba.len()).zip(rgba.chunks_mut(4)) {
        let moved = bands.iter().zip(&from).find_map(|(band, from)| {
            let (h, s, v) = band.part.take(px, at)?;
            let ((fh, fs, fv), (th, ts, tv)) = ((*from)?, band.to);
            Some(rgb(
                h - fh + th,
                (s * ts / fs).min(1.0),
                (v * tv / fv).min(1.0),
            ))
        });
        if let Some(c) = moved {
            px[..3].copy_from_slice(&c);
        }
    }
}

/// Each texel of `from` in `hues` drawn over `rgba`'s, the two one size.
pub fn copy(rgba: &mut [u8], from: &[u8], hues: Hues) {
    for (px, src) in rgba.chunks_mut(4).zip(from.chunks(4)) {
        if in_band(src, hues).is_some() {
            px.copy_from_slice(src);
        }
    }
}

/// Each texel in `color`, scaled by its brightness, so a colored
/// albedo (the boss key's gold) takes the color as cleanly as a grey one.
pub fn tint(rgba: &mut [u8], color: Color) {
    rgba.chunks_mut(4).for_each(|px| tint_texel(px, color));
}

/// [`tint`] on the texels that are in `part` in `was`, `rgba` before any
/// other paint: a texel another part turned grey isn't tinted too.
pub fn tint_part(rgba: &mut [u8], was: &[u8], part: Part, color: Color) {
    let texels = rgba.chunks_mut(4).zip(was.chunks(4));
    for (at, (px, was)) in places(was.len()).zip(texels) {
        if part.take(was, at).is_some() {
            tint_texel(px, color);
        }
    }
}

/// [`tint_part`] with no ceiling at the texel's own brightness: texels of
/// brightness `mean` turn `color` itself, the lighter ones lighter.
pub fn dye_part(rgba: &mut [u8], was: &[u8], part: Part, color: Color, mean: u32) {
    let texels = rgba.chunks_mut(4).zip(was.chunks(4));
    for (at, (px, was)) in places(was.len()).zip(texels) {
        if part.take(was, at).is_some() {
            let luma = luma(px);
            for (c, dye) in px.iter_mut().zip(color) {
                *c = (luma * dye as u32 / mean.max(1)).min(255) as u8;
            }
        }
    }
}

fn tint_texel(px: &mut [u8], color: Color) {
    let luma = luma(px);
    for (c, tint) in px.iter_mut().zip(color) {
        *c = ((luma * tint as u32 + 127) / 255) as u8;
    }
}

/// A metal map with no metal left (its red channel is how metal each
/// texel is), so a painted albedo shows instead of the shine.
pub fn matte(rgba: &mut [u8]) {
    rgba.chunks_mut(4).for_each(|px| px[0] = 0);
}

/// What `texel` gives at (`x`, `y`), in texels from the middle of the first,
/// bilinear between the four around it. `texel` says what lies past an edge.
pub(crate) fn bilinear<const N: usize>(
    x: f32,
    y: f32,
    texel: impl Fn(i64, i64) -> [f32; N],
) -> [f32; N] {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let (i, j) = (x0 as i64, y0 as i64);
    let [a, b] = [texel(i, j), texel(i + 1, j)];
    let [c, d] = [texel(i, j + 1), texel(i + 1, j + 1)];
    std::array::from_fn(|k| {
        let top = a[k] * (1.0 - tx) + b[k] * tx;
        let bottom = c[k] * (1.0 - tx) + d[k] * tx;
        top * (1.0 - ty) + bottom * ty
    })
}

/// A texel's brightness: Rec. 709 luma, weights out of 256.
pub fn luma(px: &[u8]) -> u32 {
    (px[0] as u32 * 54 + px[1] as u32 * 183 + px[2] as u32 * 19 + 128) / 256
}

/// The cells of a grid `w` by `h` that `on` takes, reached from `start`
/// through shared edges: none if it doesn't take `start`.
pub(crate) fn flood(w: usize, h: usize, start: usize, on: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut seen = vec![false; w * h];
    let (mut todo, mut found) = (vec![start], vec![]);
    while let Some(i) = todo.pop() {
        if seen[i] || !on(i) {
            continue;
        }
        seen[i] = true;
        found.push(i);
        let (x, y) = (i % w, i / w);
        todo.extend((x > 0).then(|| i - 1));
        todo.extend((x + 1 < w).then(|| i + 1));
        todo.extend((y > 0).then(|| i - w));
        todo.extend((y + 1 < h).then(|| i + w));
    }
    found
}

/// Hue in turns, saturation and value, each 0 to 1.
pub fn hsv([r, g, b]: Color) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let hue = match d {
        0.0 => 0.0,
        _ if max == r => ((g - b) / d).rem_euclid(6.0),
        _ if max == g => (b - r) / d + 2.0,
        _ => (r - g) / d + 4.0,
    } / 6.0;
    let s = if max == 0.0 { 0.0 } else { d / max };
    (hue, s, max)
}

/// [`hsv`] back to a color. The hue may be any number of turns.
pub fn rgb(hue: f32, s: f32, v: f32) -> Color {
    let h = hue.rem_euclid(1.0) * 6.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r, g, b].map(|ch| ((ch + m) * 255.0).round() as u8)
}

fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    match c <= 0.04045 {
        true => c / 12.92,
        false => ((c + 0.055) / 1.055).powf(2.4),
    }
}

fn gamma(c: f32) -> f32 {
    match c <= 0.003_130_8 {
        true => 12.92 * c,
        false => 1.055 * c.powf(1.0 / 2.4) - 0.055,
    }
}

/// A color in linear light, each channel 0 to 1, as shaders read one.
pub fn to_linear(c: Color) -> [f32; 3] {
    c.map(linear)
}

/// A linear color as sRGB, each channel clamped to 0 to 1 first.
pub fn from_linear(c: [f32; 3]) -> Color {
    c.map(|v| (gamma(v.clamp(0.0, 1.0)) * 255.0).round() as u8)
}

/// The albedo's kind, the last part of its texture's name.
pub(crate) const ALBEDO: &str = "Alb";

/// The metal map's kind. Its red channel is how metal each texel is.
pub(crate) const METAL: &str = "Mtl";

/// The roughness map's kind. Its red channel is how rough each texel is.
pub(crate) const ROUGH: &str = "Rgh";

/// The ambient occlusion map's kind.
pub(crate) const OCCLUSION: &str = "AO";

/// The normal map's kind.
pub(crate) const NORMAL: &str = "Nrm";

/// A glow map's kind, after any prefix (`2_Emc`).
pub(crate) const GLOW: &str = "Emc";

/// The texel a flat map of `kind` holds: full ambient light, no
/// metal, and for the rest the median of each channel of `rgba`, the map
/// it replaces. A normal map's median is flat in whatever channels its
/// format keeps x and y (ASTC ones: RGB and alpha), and a mid grey made
/// skin glow in daylight.
pub fn flat(kind: &str, rgba: &[u8]) -> [u8; 4] {
    match kind {
        OCCLUSION => [255, 255, 255, 255],
        METAL => [0, 0, 0, 255],
        _ => std::array::from_fn(|c| {
            let mut channel: Vec<u8> = rgba.iter().skip(c).step_by(4).copied().collect();
            let mid = channel.len() / 2;
            channel.select_nth_unstable(mid).1.to_owned()
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_and_back_keeps_a_color() {
        for c in [[170, 120, 255], [255, 70, 40], [90, 230, 90], [10, 10, 10]] {
            let (h, s, v) = hsv(c);
            let back = rgb(h, s, v);
            assert!(back.iter().zip(c).all(|(a, b)| a.abs_diff(b) <= 1), "{c:?}");
        }
    }

    #[test]
    fn a_band_moves_to_its_color_and_keeps_its_grain() {
        // Two tans, a grey and a red.
        let mut rgba = [
            [200, 120, 40, 9],
            [150, 90, 30, 9],
            [128, 128, 128, 9],
            [220, 30, 30, 9],
        ]
        .concat();
        let before = rgba.clone();
        let tan = (20.0 / 360.0, 40.0 / 360.0);
        let navy = (0.67, 0.6, 0.35);
        shift(
            &mut rgba,
            &[Band {
                part: tan.into(),
                to: navy,
            }],
        );
        let (h, s, v) = mean(&rgba, (0.6, 0.75)).unwrap();
        assert!(
            (h - navy.0).abs() < 0.01 && (s - navy.1).abs() < 0.01 && (v - navy.2).abs() < 0.01
        );
        let (light, dark) = (
            hsv([rgba[0], rgba[1], rgba[2]]),
            hsv([rgba[4], rgba[5], rgba[6]]),
        );
        assert!(light.2 > dark.2, "the lighter tan stays the lighter");
        assert_eq!(rgba[8..], before[8..], "the grey and the red keep theirs");
        assert!(rgba.chunks(4).all(|px| px[3] == 9));
    }

    #[test]
    fn a_band_through_red_takes_both_sides_and_averages_across_the_seam() {
        // A crimson just under 1 and a scarlet just over 0, and a gold.
        let mut rgba = [[220, 20, 60, 255], [220, 40, 20, 255], [220, 180, 40, 255]].concat();
        let reds = (0.9, 0.05);
        let (h, _, _) = mean(&rgba, reds).unwrap();
        assert!(
            (0.98..1.02).contains(&h),
            "the reds' middle is red, not cyan: {h}"
        );
        let green = hsv([40, 200, 40]);
        shift(
            &mut rgba,
            &[Band {
                part: reds.into(),
                to: green,
            }],
        );
        for px in rgba[..8].chunks(4) {
            let (h, ..) = hsv([px[0], px[1], px[2]]);
            assert!((h - green.0).abs() < 0.05, "both reds turned green: {h}");
        }
        assert_eq!(rgba[8..11], [220, 180, 40], "the gold is out of the band");
    }

    #[test]
    fn a_part_takes_only_its_rows() {
        let brown = [90, 60, 40, 255];
        let mut rgba = [brown; 4].concat();
        let hilt = Part::hues((0.02, 0.14)).rows(0.5, 1.0);
        let to = hsv([40, 60, 200]);
        shift(&mut rgba, &[Band { part: hilt, to }]);
        assert_eq!(rgba[..8], [brown; 2].concat(), "the blade keeps its brown");
        assert!(rgba[8..].chunks(4).all(|px| px[2] > px[0]), "{rgba:?}");
    }

    #[test]
    fn a_part_can_take_a_green_too_pale_for_a_band() {
        let shine = [100, 120, 100, 255];
        let green = (0.2, 0.5);
        assert!(mean(&shine, green).is_none());
        assert!(mean(&shine, Part::hues(green).over(0.1)).is_some());
    }

    #[test]
    fn a_drawn_part_averages_only_what_shows() {
        let rgba = [[100, 50, 50, 255], [255, 255, 255, 0]].concat();
        let shown: Vec<_> = Part::ALL.drawn().texels(&rgba).collect();
        assert_eq!(shown, [&[100, 50, 50, 255]]);
        assert_eq!(Part::ALL.texels(&rgba).count(), 2);
    }

    #[test]
    fn a_grey_part_tints_the_metal_and_not_the_glove_or_a_part_turned_grey() {
        let (metal, glove, gem) = ([128, 128, 128, 255], [90, 60, 40, 255], [200, 20, 40, 255]);
        let was = [metal, glove, gem].concat();
        let mut rgba = [metal, glove, [90, 90, 90, 255]].concat();
        let greys = Part::ALL.under(0.2);
        tint_part(&mut rgba, &was, greys, [60, 220, 60]);
        assert_eq!(rgba[..4], [30, 110, 30, 255]);
        assert_eq!(rgba[4..], [glove, [90, 90, 90, 255]].concat());
        assert!(greys.apart(&Part::hues((0.9, 0.05)).over(0.6)));
        assert!(!Part::ALL.apart(&greys));
    }

    #[test]
    fn a_piece_is_its_boxes_and_the_first_box_wins() {
        const CUT: Cut = &[([0, 0, 256, 256], 2), ([0, 0, 512, 256], 1)];
        let [kept, top, rest] = [2, 1, 0];
        let rgba = [[10, 10, 10, 255], [20, 20, 20, 255], [30; 4], [40; 4]].concat();
        let first = |n| {
            Part::ALL
                .piece(CUT, n)
                .texels(&rgba)
                .map(|px| px[0])
                .collect::<Vec<_>>()
        };
        assert_eq!(
            [first(kept), first(top), first(rest)],
            [vec![10], vec![20], vec![30, 40]]
        );
        let [one, other] = [1, 0].map(|n| Part::ALL.piece(CUT, n));
        assert!(one.apart(&other) && !one.apart(&one) && !one.apart(&Part::ALL));
    }

    #[test]
    fn a_dye_lifts_a_dark_part_to_a_light_color() {
        let was = [40, 40, 40, 255, 50, 50, 50, 255, 60, 60, 60, 255];
        let mut rgba = was;
        dye_part(&mut rgba, &was, Part::ALL, [240, 100, 0], 50);
        assert_eq!(rgba, [192, 80, 0, 255, 240, 100, 0, 255, 255, 120, 0, 255]);
    }

    #[test]
    fn a_copy_draws_only_the_band() {
        let mut rgba = [[200, 120, 40, 255], [200, 120, 40, 255]].concat();
        let from = [[220, 30, 30, 200], [128, 128, 128, 255]].concat();
        copy(&mut rgba, &from, (0.0, 12.0 / 360.0));
        assert_eq!(rgba, [[220, 30, 30, 200], [200, 120, 40, 255]].concat());
    }

    #[test]
    fn a_grey_texel_takes_the_color_scaled_by_its_grey() {
        let mut rgba = [255, 255, 255, 255, 128, 128, 128, 200];
        tint(&mut rgba, [60, 220, 60]);
        assert_eq!(rgba, [60, 220, 60, 255, 30, 110, 30, 200]);
    }

    #[test]
    fn a_gold_texel_takes_the_color_by_its_brightness_not_its_hue() {
        let mut rgba = [255, 200, 100, 255];
        tint(&mut rgba, [60, 220, 60]);
        assert_eq!(rgba, [48, 176, 48, 255]);
    }
}
