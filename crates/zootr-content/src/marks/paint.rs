//! The marks painted on a breakable's albedo: a gold band, gold Triforces
//! cut from a texture in the dump.

use anyhow::{Result, ensure};
use ounce_formats::{Texture, top_level};
use ounce_romfs::Romfs;

use crate::known::texture;
use crate::paint::{Canvas, GOLD, Place, Upright, bilinear, lit, luma};

/// How light a texel of the graveyard's Triforce has to be to count as a
/// triangle and not the stone around it.
const LIGHT: u32 = 185;

impl Canvas {
    /// `mark` stamped in gold, centred at (`u`, `v`) and `height` tall
    /// (fractions of the texture), `width` as wide as `height` makes it
    /// on the model at `stretch`, metres per v over metres per u. It's
    /// turned upside down in the image when the model shows the image so.
    pub(crate) fn stamp(
        &mut self,
        mark: &Mark,
        at: (f32, f32),
        height: f32,
        stretch: f32,
        upright: Upright,
    ) {
        let place = Place::new(mark.aspect(), at, height, stretch, upright);
        self.ink(&place, |canvas, x, y, across, down| {
            // The stone's grain shows through the gold, a little.
            let grain = 0.8 + 0.2 * lit(canvas.luma(x, y));
            (GOLD.map(|c| c as f32 * grain), mark.sample(across, down))
        });
    }
}

/// A shape to stamp: how much of each texel it covers, 0 to 1, apex up.
pub(crate) struct Mark {
    width: usize,
    height: usize,
    cover: Vec<f32>,
}

impl Mark {
    /// The Triforce, cut by brightness from the graveyard's mark, which
    /// points right, and turned apex up.
    pub(super) fn triforce(romfs: &Romfs) -> Result<Self> {
        let name = texture::TRI_FORCE_MARK_GRAVEYARD_ASSETS_A_ALB;
        let source = top_level(&romfs.read(&crate::textures::path(name))?)?;
        Self::cut(&source)
    }

    fn cut(source: &Texture) -> Result<Self> {
        let (w, h) = (source.width, source.height);
        let light = |x: usize, y: usize| luma(&source.rgba[4 * (y * w + x)..][..4]) > LIGHT;
        // Turned a quarter left: (x, y) here is (w - 1 - y, x) there.
        let (side, across) = (w, h);
        let turned = |x: usize, y: usize| light(side - 1 - y, x);
        let (mut x0, mut y0, mut x1, mut y1) = (across, side, 0, 0);
        for y in 0..side {
            for x in 0..across {
                if turned(x, y) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        ensure!(x1 > x0 && y1 > y0, "no light triangles in the Triforce");
        let (width, height) = (x1 - x0 + 1, y1 - y0 + 1);
        let cover = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| turned(x0 + x, y0 + y) as u8 as f32)
            .collect();
        Ok(Self {
            width,
            height,
            cover,
        })
    }

    /// Width over height.
    fn aspect(&self) -> f32 {
        self.width as f32 / self.height as f32
    }

    /// How much the mark covers at (`x`, `y`), fractions of its size,
    /// bilinear between texels. Nothing outside it.
    fn sample(&self, x: f32, y: f32) -> f32 {
        if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y) {
            return 0.0;
        }
        let (fx, fy) = (x * self.width as f32 - 0.5, y * self.height as f32 - 0.5);
        let [cover] = bilinear(fx, fy, |i, j| {
            let x = (i.max(0) as usize).min(self.width - 1);
            let y = (j.max(0) as usize).min(self.height - 1);
            [self.cover[y * self.width + x]]
        });
        cover
    }

    /// How many texels it covers.
    #[cfg(test)]
    fn covered(&self) -> usize {
        self.cover.iter().filter(|&&c| c > 0.5).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_triforce_is_three_triangles_apex_up() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mark = Mark::triforce(&romfs).unwrap();
        // Three triangles fill three quarters of the big one: about 3/8 of
        // its box.
        let share = mark.covered() as f32 / (mark.width * mark.height) as f32;
        assert!((0.3..0.45).contains(&share), "{share}");
        // Apex up: the top row is narrow, the bottom row wide.
        let row = |y: f32| {
            (0..20)
                .filter(|&x| mark.sample(x as f32 / 20.0, y) > 0.5)
                .count()
        };
        assert!(
            row(0.05) <= 4 && row(0.95) >= 16,
            "{} {}",
            row(0.05),
            row(0.95)
        );
        // The hole in the middle.
        assert!(mark.sample(0.5, 0.6) < 0.5);
        // About as wide as an equilateral triangle is.
        assert!((1.05..1.3).contains(&mark.aspect()), "{}", mark.aspect());
    }
}
