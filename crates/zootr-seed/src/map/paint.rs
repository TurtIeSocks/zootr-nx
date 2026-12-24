//! What the pause map paints a floor as: ground, water, poison water or
//! lava, read from each picture's colours. The dump keeps no material
//! layer beside a floor's art (`_Back` is its silhouette, `_Alpha` its
//! rooms), but the remake paints every map in one style, so the paint
//! itself says it (derive from rooms spec, step 3).

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use ounce_formats::Texture;
use ounce_romfs::Romfs;

use super::art::{self, Area, Floor};
use super::pins::Floors;
use super::rooms;
use crate::known::MapName;

/// A surface as the map paints it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Paint {
    Ground,
    Water,
    Poison,
    Lava,
}

/// How far round a texel its neighbours vote, in texels: the paint is
/// brushed, so one texel says little. About 0.6 m on a dungeon floor.
const VOTE: usize = 2;
/// The farther ring asked when none of the near ones has a say: a texel
/// deep in an outline.
const VOTE_FAR: usize = 4;

/// A texel's alpha from which it counts as painted: the glows round the
/// art fade out below it.
const OPAQUE: u8 = 200;

/// The paint one texel shows, `None` for an outline, unpainted canvas or a
/// colour no surface uses. Measured over the Well's lower floor, the
/// crater, Dodongo's Cavern, five temples, the Ice Cavern, Jabu-Jabu and
/// four areas (the spec's table).
pub fn classify(rgba: [u8; 4]) -> Option<Paint> {
    if rgba[3] < OPAQUE {
        return None;
    }
    let [r, g, b] = [rgba[0], rgba[1], rgba[2]].map(|c| f32::from(c) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (s, v) = (if max > 0.0 { (max - min) / max } else { 0.0 }, max);
    let h = hue(r, g, b, max, max - min);
    match () {
        _ if (58.0..=135.0).contains(&h) && s < 0.35 => Some(Paint::Water),
        _ if (80.0..=140.0).contains(&h) && s >= 0.45 => Some(Paint::Poison),
        _ if (5.0..=48.0).contains(&h) && s >= 0.75 && v >= 0.75 => Some(Paint::Lava),
        _ if (20.0..=55.0).contains(&h) && (0.25..0.75).contains(&s) && v >= 0.5 => {
            Some(Paint::Ground)
        }
        _ => None,
    }
}

/// The hue of `r`, `g`, `b` (0 to 1), in degrees.
fn hue(r: f32, g: f32, b: f32, max: f32, spread: f32) -> f32 {
    if spread == 0.0 {
        return 0.0;
    }
    let h = if max == r {
        (g - b) / spread
    } else if max == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    (h * 60.0).rem_euclid(360.0)
}

/// One picture's paint, read over the ground it spans.
pub struct Painting {
    picture: Texture,
    /// `[left, top, width, depth]` in m, the pictures' own.
    frame: [f32; 4],
}

impl Painting {
    pub fn new(picture: Texture, frame: [f32; 4]) -> Self {
        Self { picture, frame }
    }

    /// The paint at `x`, `z` in m: the one most texels round it show,
    /// outlines left out. `None` off the picture, or where nothing round
    /// it is painted as a surface.
    pub fn at(&self, x: f32, z: f32) -> Option<Paint> {
        let (px, py) = self.texel(x, z)?;
        self.vote(px, py, VOTE)
            .or_else(|| self.vote(px, py, VOTE_FAR))
    }

    /// Whether the picture paints anything at `x`, `z` in m, an outline
    /// included, within a few texels: floor it leaves bare is floor the
    /// map doesn't show.
    pub fn painted(&self, x: f32, z: f32) -> bool {
        let Some((px, py)) = self.texel(x, z) else {
            return false;
        };
        let t = &self.picture;
        let ys = py.saturating_sub(VOTE)..(py + VOTE + 1).min(t.height);
        ys.flat_map(|y| {
            (px.saturating_sub(VOTE)..(px + VOTE + 1).min(t.width)).map(move |x| (x, y))
        })
        .any(|(x, y)| t.rgba[(y * t.width + x) * 4 + 3] >= OPAQUE)
    }

    /// The texel at `x`, `z` in m, none off the picture.
    fn texel(&self, x: f32, z: f32) -> Option<(usize, usize)> {
        let t = &self.picture;
        let px = (x - self.frame[0]) / self.frame[2] * t.width as f32;
        let py = (z - self.frame[1]) / self.frame[3] * t.height as f32;
        let inside = px >= 0.0 && py >= 0.0 && px < t.width as f32 && py < t.height as f32;
        inside.then_some((px as usize, py as usize))
    }

    /// The paint most texels within `reach` of `px`, `py` show.
    fn vote(&self, px: usize, py: usize, reach: usize) -> Option<Paint> {
        let t = &self.picture;
        let mut votes: BTreeMap<Paint, usize> = BTreeMap::new();
        for y in py.saturating_sub(reach)..(py + reach + 1).min(t.height) {
            for x in px.saturating_sub(reach)..(px + reach + 1).min(t.width) {
                let i = (y * t.width + x) * 4;
                let texel = [t.rgba[i], t.rgba[i + 1], t.rgba[i + 2], t.rgba[i + 3]];
                if let Some(p) = classify(texel) {
                    *votes.entry(p).or_default() += 1;
                }
            }
        }
        votes.into_iter().max_by_key(|&(_, n)| n).map(|(p, _)| p)
    }
}

/// A map's paintings: an area's one picture for its age, or a dungeon's
/// floors', a point's floor by its height.
pub enum Paintings {
    Area(Painting),
    Dungeon {
        floors: BTreeMap<String, Painting>,
        heights: Floors,
    },
}

impl Paintings {
    /// A dungeon's, by its rooms' lookup: each floor's art over its frame.
    pub fn dungeon(romfs: &Romfs, game: &Path, lookup: &rooms::Lookup) -> Result<Option<Self>> {
        let Some(frame) = lookup.area.frame else {
            return Ok(None);
        };
        let mut floors = BTreeMap::new();
        for f in &lookup.floors {
            if let Some(t) = main(romfs, game, f)? {
                floors.insert(f.label.clone(), Painting::new(t, frame));
            }
        }
        Ok(Some(Self::Dungeon {
            floors,
            heights: lookup.heights.clone(),
        }))
    }

    /// An area's: its picture for `map`'s age, or none for a map the
    /// pause map has no art of.
    pub fn area(romfs: &Romfs, game: &Path, map: &MapName) -> Result<Option<Self>> {
        let areas = art::areas(romfs, game)?;
        let Some((area, age)) = of_map(&areas, map) else {
            return Ok(None);
        };
        let (Some(frame), false) = (area.frame, area.plan) else {
            return Ok(None);
        };
        let picture = art::picture(romfs, game, &area.pictures[age])?;
        Ok(picture.map(|t| Self::Area(Painting::new(t, frame))))
    }

    /// Whether the map paints the floor at `p`: always, on a dungeon floor
    /// with no art of its own.
    pub fn painted(&self, p: [f32; 3]) -> bool {
        match self {
            Self::Area(painting) => painting.painted(p[0], p[2]),
            Self::Dungeon { floors, heights } => {
                (floors.get(&heights.at(p[1]))).is_none_or(|f| f.painted(p[0], p[2]))
            }
        }
    }

    /// The paint under `p`, on the floor its height stands on.
    pub fn at(&self, p: [f32; 3]) -> Option<Paint> {
        match self {
            Self::Area(painting) => painting.at(p[0], p[2]),
            Self::Dungeon { floors, heights } => floors.get(&heights.at(p[1]))?.at(p[0], p[2]),
        }
    }
}

/// The area whose map for an age is `map`, and that age.
fn of_map<'a>(areas: &'a [Area], map: &MapName) -> Option<(&'a Area, usize)> {
    areas.iter().find_map(|a| {
        let age = a
            .maps
            .iter()
            .position(|m| m.as_deref() == Some(map.get()))?;
        Some((a, age))
    })
}

/// A floor's painted art: its first variant's `_Main`.
fn main(romfs: &Romfs, game: &Path, floor: &Floor) -> Result<Option<Texture>> {
    match floor.layers.iter().find(|l| l.ends_with("_Main")) {
        Some(name) => art::picture(romfs, game, name),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_paint_reads_as_its_surface() {
        // Sampled from the Well's lower floor and the crater.
        assert_eq!(classify([240, 208, 112, 255]), Some(Paint::Ground));
        assert_eq!(classify([172, 185, 140, 255]), Some(Paint::Water));
        assert_eq!(classify([60, 140, 50, 255]), Some(Paint::Poison));
        assert_eq!(classify([218, 158, 22, 255]), Some(Paint::Lava));
        assert_eq!(classify([213, 114, 24, 255]), Some(Paint::Lava));
    }

    #[test]
    fn an_outline_or_bare_canvas_has_no_say() {
        assert_eq!(classify([115, 44, 11, 255]), None, "the dark brown outline");
        assert_eq!(classify([255, 255, 255, 0]), None, "unpainted");
    }

    #[test]
    fn a_texel_takes_the_paint_round_it() {
        let ground = [240, 208, 112, 255];
        let outline = [115, 44, 11, 255];
        let mut rgba = vec![];
        for i in 0..25 {
            rgba.extend(if i == 12 { outline } else { ground });
        }
        let picture = Texture {
            name: "FakePicture".into(),
            width: 5,
            height: 5,
            rgba,
        };
        let p = Painting::new(picture, [0.0, 0.0, 5.0, 5.0]);
        assert_eq!(
            p.at(2.5, 2.5),
            Some(Paint::Ground),
            "an outline texel among ground"
        );
        assert_eq!(p.at(9.0, 2.5), None, "off the picture");
        assert!(p.painted(2.5, 2.5));
        assert!(!p.painted(9.0, 2.5), "off the picture is bare");
    }

    #[test]
    fn bare_canvas_is_unpainted() {
        let picture = Texture {
            name: "FakePicture".into(),
            width: 20,
            height: 1,
            rgba: (0..20)
                .flat_map(|i| [240, 208, 112, if i < 5 { 255 } else { 0 }])
                .collect(),
        };
        let p = Painting::new(picture, [0.0, 0.0, 20.0, 1.0]);
        assert!(p.painted(6.5, 0.5), "within a few texels of paint");
        assert!(!p.painted(15.5, 0.5));
    }
}
