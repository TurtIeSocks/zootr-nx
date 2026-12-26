//! The painter of an albedo's texels: washes in a color that keep the
//! grain, and pictures laid on where a model shows them.

use std::ops::Range;

use ounce_formats::Texture;

use super::{Color, bilinear, luma};

/// The mark's color.
pub const GOLD: Color = [255, 200, 60];

/// A sign's mark: gold is too near its bare wood to tell the two apart.
pub(crate) const VIOLET: Color = [190, 90, 255];

/// A texel's brightness lifted and squeezed before it takes the gold, so a
/// dark texel still reads gold and the grain stays.
const LIFT: (f32, f32) = (0.42, 0.72);

/// An albedo being painted: its first level, and which texels changed.
pub struct Canvas {
    pub texture: Texture,
    painted: Vec<bool>,
}

impl Canvas {
    pub fn new(texture: Texture) -> Self {
        let painted = vec![false; texture.width * texture.height];
        Self { texture, painted }
    }

    fn at(&self, x: usize, y: usize) -> usize {
        y * self.texture.width + x
    }

    /// Whether texel (`x`, `y`) changed.
    pub fn is_painted(&self, x: usize, y: usize) -> bool {
        self.painted[self.at(x, y)]
    }

    /// Texel (`x`, `y`) a `share` of the way (0 to 1) toward `color`.
    fn blend(&mut self, x: usize, y: usize, color: [f32; 3], share: f32) {
        if share <= 0.0 {
            return;
        }
        let at = self.at(x, y);
        let px = &mut self.texture.rgba[4 * at..4 * at + 3];
        for (c, to) in px.iter_mut().zip(color) {
            *c = (*c as f32 + (to - *c as f32) * share.min(1.0)).round() as u8;
        }
        self.painted[at] = true;
    }

    /// Texel (`x`, `y`)'s brightness, 0 to 255.
    pub(crate) fn luma(&self, x: usize, y: usize) -> u32 {
        let at = self.at(x, y);
        luma(&self.texture.rgba[4 * at..4 * at + 4])
    }

    /// The rows between `top` and `bottom` (as fractions of the height) in
    /// brightened gold, fading in and out over `feather`.
    pub(crate) fn band(&mut self, top: f32, bottom: f32, feather: f32) {
        self.patch((f32::NEG_INFINITY, top), (f32::INFINITY, bottom), feather);
    }

    /// The whole texture in brightened `color`.
    pub(crate) fn tint(&mut self, color: Color) {
        self.wash(color, |_, _| 1.0);
    }

    /// The rectangle from (`left`, `top`) to (`right`, `bottom`), fractions
    /// of the texture, in brightened gold, fading in and out over
    /// `feather`.
    pub(crate) fn patch(
        &mut self,
        (left, top): (f32, f32),
        (right, bottom): (f32, f32),
        feather: f32,
    ) {
        let inside = |at: f32, from: f32, to: f32| {
            ((at - from) / feather + 0.5).min((to - at) / feather + 0.5)
        };
        self.wash(GOLD, |u, v| {
            inside(v, top, bottom).min(inside(u, left, right))
        });
    }

    /// Each texel lifted toward `color` by the share `cover` gives at its
    /// centre (u, v, fractions of the texture), keeping its grain.
    pub fn wash(&mut self, color: Color, cover: impl Fn(f32, f32) -> f32) {
        let (width, height) = (self.texture.width as f32, self.texture.height as f32);
        for y in 0..self.texture.height {
            let v = (y as f32 + 0.5) / height;
            for x in 0..self.texture.width {
                let share = cover((x as f32 + 0.5) / width, v).clamp(0.0, 1.0);
                self.blend(x, y, lifted(color, self.luma(x, y)), share);
            }
        }
    }

    /// `icon` laid on in its own colors, by its alpha, placed as
    /// [`Canvas::stamp`] places a mark, painting only the texels whose v
    /// falls in `rows`.
    pub fn decal(
        &mut self,
        icon: &Texture,
        at: (f32, f32),
        height: f32,
        stretch: f32,
        rows: Range<f32>,
    ) {
        let aspect = icon.width as f32 / icon.height as f32;
        let place = Place {
            rows,
            ..Place::new(aspect, at, height, stretch, Upright::AsIs)
        };
        self.ink(&place, |_, _, _, across, down| {
            let inside = (0.0..1.0).contains(&across) && (0.0..1.0).contains(&down);
            let [r, g, b, a] = sample(icon, across, down);
            ([r, g, b], if inside { a / 255.0 } else { 0.0 })
        });
    }

    /// Each texel inside `place` blended toward the color `paint` gives
    /// it, by the share it gives, from where the texel falls across and
    /// down the placed box (0 to 1, top down as the model shows it).
    pub(crate) fn ink(
        &mut self,
        place: &Place,
        paint: impl Fn(&Self, usize, usize, f32, f32) -> ([f32; 3], f32),
    ) {
        let (w, h) = (self.texture.width as f32, self.texture.height as f32);
        let (tall, wide) = (
            place.height * h,
            place.height * place.aspect * place.stretch * w,
        );
        let (left, top) = (place.at.0 * w - wide / 2.0, place.at.1 * h - tall / 2.0);
        let xs = left.floor().max(0.0) as usize..((left + wide).ceil() as usize).min(w as usize);
        // Rows whose centres fall inside the box and inside `place.rows`.
        let first = |v: f32| (v - 0.5).ceil().max(0.0) as usize;
        let ys = first(top.max(place.rows.start * h))
            ..first((top + tall).min(place.rows.end * h)).min(h as usize);
        for y in ys {
            for x in xs.clone() {
                let down = (y as f32 + 0.5 - top) / tall;
                let down = match place.upright {
                    Upright::AsIs => down,
                    Upright::Flipped => 1.0 - down,
                };
                let (color, share) = paint(self, x, y, (x as f32 + 0.5 - left) / wide, down);
                self.blend(x, y, color, share);
            }
        }
    }
}

/// Where a shape goes on a texture: centred at `at` and `height` tall
/// (fractions of the texture), as wide as its `aspect` makes it on the
/// model at `stretch`, metres per v over metres per u, which way up, and
/// the rows (v, fractions) it may paint.
pub(crate) struct Place {
    aspect: f32,
    at: (f32, f32),
    height: f32,
    stretch: f32,
    upright: Upright,
    rows: Range<f32>,
}

impl Place {
    pub(crate) fn new(
        aspect: f32,
        at: (f32, f32),
        height: f32,
        stretch: f32,
        upright: Upright,
    ) -> Self {
        Self {
            aspect,
            at,
            height,
            stretch,
            upright,
            rows: 0.0..1.0,
        }
    }
}

/// `texture`'s RGBA at (`u`, `v`), fractions of it, bilinear between
/// texels, its edges held past it.
pub fn sample(texture: &Texture, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (texture.width, texture.height);
    let (fx, fy) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
    bilinear(fx, fy, |i, j| {
        let x = (i.max(0) as usize).min(w - 1);
        let y = (j.max(0) as usize).min(h - 1);
        std::array::from_fn(|c| f32::from(texture.rgba[4 * (y * w + x) + c]))
    })
}

/// Which way up a model shows its texture: image rows running down it
/// (`AsIs`) or up it (`Flipped`).
#[derive(Clone, Copy)]
pub(crate) enum Upright {
    AsIs,
    Flipped,
}

/// How lit a texel of brightness `luma` (0 to 255) is, 0 to 1, once
/// lifted and squeezed.
pub(crate) fn lit(luma: u32) -> f32 {
    (LIFT.0 + LIFT.1 * luma as f32 / 255.0).min(1.0)
}

/// The `color` a texel of brightness `luma` (0 to 255) becomes.
fn lifted(color: Color, luma: u32) -> [f32; 3] {
    color.map(|c| c as f32 * lit(luma))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifted_gold_keeps_the_grain() {
        let (dark, light) = (lifted(GOLD, 40), lifted(GOLD, 200));
        assert!(dark[0] < light[0] && dark[1] < light[1]);
        // A dark texel still reads gold, not brown.
        assert!(dark[0] > 120.0, "{dark:?}");
        assert!(lifted(GOLD, 255)[0] <= 255.0);
    }

    #[test]
    fn a_band_fades_in_and_paints_only_its_rows() {
        let texture = Texture {
            name: String::new(),
            width: 4,
            height: 100,
            rgba: vec![100; 4 * 4 * 100],
        };
        let mut canvas = Canvas::new(texture);
        canvas.band(0.2, 0.5, 0.04);
        let painted_row = |y: usize| canvas.painted[y * 4];
        assert!(!painted_row(10) && painted_row(35) && !painted_row(70));
        let red = |y: usize| canvas.texture.rgba[4 * y * 4];
        // Gold is redder than the grey it covers, fully in the middle.
        assert!(red(35) > red(19) && red(19) >= 100);
    }

    #[test]
    fn a_patch_paints_only_its_rectangle() {
        let texture = Texture {
            name: String::new(),
            width: 100,
            height: 100,
            rgba: vec![100; 4 * 100 * 100],
        };
        let mut canvas = Canvas::new(texture);
        canvas.patch((0.2, 0.4), (0.3, 0.8), 0.02);
        let painted = |x: usize, y: usize| canvas.painted[y * 100 + x];
        assert!(painted(25, 60));
        assert!(!painted(10, 60) && !painted(40, 60), "outside it across");
        assert!(!painted(25, 30) && !painted(25, 90), "outside it down");
    }
}
