//! How well a map picture's frame fits its map: whether the map's
//! placements inside the frame land on the picture's drawn part, and
//! cover it. The tests hold every picture to it.

use ounce_formats::Texture;

/// Picture pixels per mask cell.
const CELL: usize = 8;
/// Alpha above which a pixel counts as drawn.
const DRAWN: u8 = 32;
/// How far around a placement, in cells, counts as covered.
const REACH: isize = 2;

/// A picture's drawn cells, coarse.
pub struct Mask {
    pub width: usize,
    pub height: usize,
    drawn: Vec<bool>,
}

impl Mask {
    pub fn of(t: &Texture) -> Self {
        let (width, height) = (t.width.div_ceil(CELL), t.height.div_ceil(CELL));
        let mut drawn = vec![false; width * height];
        for y in 0..t.height {
            for x in 0..t.width {
                if t.rgba[(y * t.width + x) * 4 + 3] > DRAWN {
                    drawn[(y / CELL) * width + x / CELL] = true;
                }
            }
        }
        Self {
            width,
            height,
            drawn,
        }
    }

    fn cell(&self, uv: [f32; 2]) -> Option<usize> {
        let (x, y) = (uv[0] * self.width as f32, uv[1] * self.height as f32);
        let inside =
            (0.0..self.width as f32).contains(&x) && (0.0..self.height as f32).contains(&y);
        inside.then(|| y as usize * self.width + x as usize)
    }

    /// How well `uvs` (each 0 to 1 across the picture) fit it: of those
    /// inside the picture, the share landing on drawn cells, times the
    /// share of drawn cells near one.
    pub fn score(&self, uvs: &[[f32; 2]]) -> f32 {
        let total = self.drawn.iter().filter(|d| **d).count();
        let cells: Vec<usize> = uvs.iter().filter_map(|&uv| self.cell(uv)).collect();
        if cells.is_empty() || total == 0 {
            return 0.0;
        }
        let mut near = vec![false; self.drawn.len()];
        let mut on = 0;
        for &c in &cells {
            on += usize::from(self.drawn[c]);
            let (cx, cy) = ((c % self.width) as isize, (c / self.width) as isize);
            for dy in -REACH..=REACH {
                for dx in -REACH..=REACH {
                    let (x, y) = (cx + dx, cy + dy);
                    if (0..self.width as isize).contains(&x)
                        && (0..self.height as isize).contains(&y)
                    {
                        near[y as usize * self.width + x as usize] = true;
                    }
                }
            }
        }
        let covered = (self.drawn.iter().zip(&near))
            .filter(|(d, n)| **d && **n)
            .count();
        (on as f32 / cells.len() as f32) * (covered as f32 / total as f32)
    }
}

/// Where ground point `(x, z)` lands in `frame` (`[left, top, width,
/// depth]`), 0 to 1 across.
pub fn uv(frame: [f32; 4], x: f32, z: f32) -> [f32; 2] {
    [(x - frame[0]) / frame[2], (z - frame[1]) / frame[3]]
}

/// The picture a menu area is checked against for one age: an area's own,
/// or a dungeon's whole-map picture (`_All`, or its first state's).
pub fn check_picture(area: &super::art::Area, age: usize) -> Vec<String> {
    let name = &area.pictures[age];
    match name.ends_with("_00") || name.ends_with("_01") {
        true => vec![name.clone()],
        false => vec![format!("{name}_All"), format!("{name}_State00_All")],
    }
}
