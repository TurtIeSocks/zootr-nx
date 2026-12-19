//! What a map's floor is at each point: as its art paints it, else by the
//! material of what covers or carries it.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;
use zootr::known::field;
use zootr::map::paint::{Paint, Paintings};
use zootr::map::rooms::Lookup;
use zootr::shape::materials;

use super::CELL;
use crate::map::sketch::{self, room_floors};
use crate::nav::Level;
use crate::nav::floors::Grid;
use crate::nav::kinds;
use crate::nav::lava::on_lava;
use crate::nav::mesh::{Wall, facing_up, floor_normal, height_in};
use crate::nav::near::Near;
use crate::nav::water::{Water, model_shape, planes};

/// How far over or under a bog triangle floor may lie and still be on
/// it, in m.
const ON_BOG: f32 = 0.5;
/// How near a floor Link sees a face stands to stand on it, in m.
const ON_ROCK: f32 = 0.15;

/// What a stretch of floor is, as the map paints it or by the material of
/// what covers or carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    Ground,
    Water,
    PoisonWater,
    PoisonBog,
    Lava,
}

impl Surface {
    pub fn name(self) -> &'static str {
        match self {
            Surface::Ground => "ground",
            Surface::Water => "water",
            Surface::PoisonWater => "poison water",
            Surface::PoisonBog => "poison bog",
            Surface::Lava => "lava",
        }
    }
}

/// What the zone builder reads at one point: whether the map's art
/// paints it, whether a room plan draws it, whether a lens hole takes it,
/// and its surface (none in a lens hole). [`super::Floor::of`] leaves out the
/// floor the art leaves bare, outside room plans; the clean slate's
/// floor keeps it.
#[derive(Debug)]
pub struct Asked {
    pub art: Option<bool>,
    pub planned: bool,
    pub hole: bool,
    pub surface: Option<Surface>,
}

/// What the zone builder reads at `p` on `map` ([`Asked`]).
pub fn ask(romfs: &Romfs, game: &Path, map: &str, p: [f32; 3]) -> Result<Asked> {
    let rooms = Lookup::of(romfs, game, map)?;
    let level = Level::of(romfs, game, map)?.with_floors(romfs, &[])?;
    let surfaces = Surfaces::of(romfs, game, &level, rooms.as_ref())?;
    Ok(Asked {
        art: surfaces.paints.as_ref().map(|paints| paints.painted(p)),
        planned: surfaces.planned.holds(p),
        hole: on_lava(&surfaces.holes, p),
        surface: surfaces.read(p).map(|(surface, _)| surface),
    })
}

/// What says each face's surface: the level's lava, lens holes, waters
/// and bog, and which of its waters the game marks as poison. Lava and
/// bog planes carry their models' triangles, so each reaches only as far
/// as its model does, not its whole box: the crater's lava boxes span its
/// walkways.
pub(super) struct Surfaces {
    holes: Vec<Water>,
    lava: Vec<Water>,
    /// The placed pieces whose shape is bog (a height field's).
    bog: Vec<Water>,
    /// The collision triangles of bog.
    bog_walls: Vec<Wall>,
    /// The floors Link sees, in a tree: a face standing on one is on
    /// rock, even over a lava plane. Scanning every wall was most of a
    /// map's build once the room plans were gridded.
    rock: Near,
    waters: Vec<Water>,
    /// Of `waters`, which are poison.
    poison: Vec<bool>,
    /// The pause map's paint, which says the surface where it has a say.
    paints: Option<Paintings>,
    /// The room plans' floors on this map: drawn from the navmesh, off its
    /// art, so the art's bare canvas doesn't drop them.
    planned: Planned,
}

/// The faces of a map's room plans, by where they lie: a point asks the
/// faces over its cell alone. Asking each face was most of a map's build
/// (Hyrule Field's).
struct Planned {
    faces: Vec<Vec<[f32; 3]>>,
    grid: Grid,
}

impl Planned {
    fn of(faces: Vec<Vec<[f32; 3]>>) -> Self {
        let grid = Grid::of(CELL, faces.iter().map(|f| f.iter()));
        Self { faces, grid }
    }

    /// Whether a room plan's floor holds `p` ([`sketch::on_face`]).
    fn holds(&self, p: [f32; 3]) -> bool {
        (self.grid.at(p[0], p[2]).iter()).any(|&f| sketch::on_face(&self.faces[f], p))
    }
}

impl Surfaces {
    pub(super) fn of(
        romfs: &Romfs,
        game: &Path,
        level: &Level,
        rooms: Option<&Lookup>,
    ) -> Result<Self> {
        let names: BTreeSet<&str> = level.placed.iter().map(|p| p.name.as_str()).collect();
        let mut held: HashMap<&str, BTreeSet<String>> = HashMap::new();
        for name in names {
            held.insert(name, materials(romfs, name)?);
        }
        let has = |name: &str, material: &str| held.get(name).is_some_and(|m| m.contains(material));
        let shaped = |a: &str| model_shape(romfs, game, a);
        let bog = |name: &str| has(name, field::MATERIAL_POISON_BOG.get());
        Ok(Self {
            holes: level.holes.clone(),
            lava: planes(&level.placed, kinds::lava, shaped, |_| false)?,
            bog: planes(&level.placed, bog, shaped, |_| false)?,
            bog_walls: level.walls.bog.clone(),
            rock: Near::of(
                (level.walls.solid.iter())
                    .flat_map(|w| w.triangles.iter().copied())
                    .filter(|t| floor_normal(t) && facing_up(t)),
            ),
            poison: (level.waters.iter())
                .map(|w| has(&w.name, field::MATERIAL_WATER_POISON.get()))
                .collect(),
            waters: level.waters.clone(),
            paints: match rooms {
                Some(r) => Paintings::dungeon(romfs, game, r)?,
                None => Paintings::area(romfs, game, &level.map)?,
            },
            planned: Planned::of(
                (room_floors(romfs, game)?.into_iter())
                    .filter(|f| f.map == level.map)
                    .flat_map(|f| f.faces)
                    .collect(),
            ),
        })
    }

    /// The surface of floor at `p`, or none where a lens hole leaves no
    /// floor or the map's art leaves it bare (no room plan drawing it
    /// either): bog by its material (the map paints none), else as the map
    /// paints it, else by the materials ([`Surfaces::material`]).
    pub(super) fn at(&self, p: [f32; 3]) -> Option<Surface> {
        self.read(p).filter(|&(_, shown)| shown).map(|(s, _)| s)
    }

    /// [`Surfaces::at`] for floor the art leaves bare too, with whether
    /// the map shows it: none only where a lens hole leaves no floor.
    pub(super) fn read(&self, p: [f32; 3]) -> Option<(Surface, bool)> {
        if on_lava(&self.holes, p) {
            return None;
        }
        let shown = self.shown(p);
        if on_lava(&self.bog, p) || on_triangles(&self.bog_walls, p) {
            return Some((Surface::PoisonBog, shown));
        }
        let painted = self.paints.as_ref().and_then(|paints| paints.at(p));
        let surface = match painted {
            Some(Paint::Ground) => Surface::Ground,
            Some(Paint::Water) => Surface::Water,
            Some(Paint::Poison) => Surface::PoisonWater,
            // The paint's shore runs a texel or two past the rock's edge.
            Some(Paint::Lava) if self.on_rock(p) => Surface::Ground,
            Some(Paint::Lava) => Surface::Lava,
            None => self.material(p),
        };
        Some((surface, shown))
    }

    /// Whether the map shows the floor at `p`: its art paints it, a room
    /// plan draws it, or the map has no art at all.
    fn shown(&self, p: [f32; 3]) -> bool {
        let Some(paints) = &self.paints else {
            return true;
        };
        paints.painted(p) || self.planned.holds(p)
    }

    /// The surface of floor at `p` by what covers or carries it, where
    /// the map has no say: off its art, or on a paint no surface uses.
    fn material(&self, p: [f32; 3]) -> Surface {
        if on_lava(&self.lava, p) && !self.on_rock(p) {
            return Surface::Lava;
        }
        match self.waters.iter().position(|w| w.floors(p)) {
            Some(i) if self.poison[i] => Surface::PoisonWater,
            Some(_) => Surface::Water,
            None => Surface::Ground,
        }
    }

    /// Whether `p` stands on a floor Link sees, within [`ON_ROCK`]. A
    /// face over a lava pool has none there: the navmesh lays it on the
    /// lava's visible top, its floor 0.7 m under (every pool face of the
    /// Fire Temple and Gerudo Training Ground). The crater's one lava plane
    /// spans the whole crater, so its walkways stand over it on rock.
    fn on_rock(&self, [x, y, z]: [f32; 3]) -> bool {
        let (under, over) = ([x, y - ON_ROCK, z], [x, y + ON_ROCK, z]);
        (self.rock).any(under, over, |_, t| {
            height_in(t, x, z).is_some_and(|h| (h - y).abs() < ON_ROCK)
        })
    }
}

/// Whether `p` lies on one of `walls`' triangles: over it, within
/// [`ON_BOG`] of its height there.
fn on_triangles(walls: &[Wall], p: [f32; 3]) -> bool {
    let near = |w: &&Wall| {
        (w.lo[0] <= p[0] && p[0] <= w.hi[0])
            && (w.lo[2] <= p[2] && p[2] <= w.hi[2])
            && (w.lo[1] - ON_BOG <= p[1] && p[1] <= w.hi[1] + ON_BOG)
    };
    (walls.iter().filter(near))
        .flat_map(|w| &w.triangles)
        .any(|t| height_on(t, p).is_some_and(|h| (p[1] - h).abs() <= ON_BOG))
}

/// The height of triangle `t` over `p`'s x and z, or none off it.
fn height_on(t: &[[f32; 3]; 3], p: [f32; 3]) -> Option<f32> {
    let [a, b, c] = *t;
    let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if d.abs() < 1e-6 {
        return None;
    }
    let u = ((b[2] - c[2]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[2] - c[2])) / d;
    let v = ((c[2] - a[2]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[2] - c[2])) / d;
    let w = 1.0 - u - v;
    (u >= 0.0 && v >= 0.0 && w >= 0.0).then(|| u * a[1] + v * b[1] + w * c[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_on_a_bog_triangle_is_bog_and_floor_off_it_or_far_over_it_isnt() {
        let tri = [[0.0, 1.0, 0.0], [4.0, 1.0, 0.0], [0.0, 1.0, 4.0]];
        let bog = [Wall::new("FakeBog", vec![tri])];
        assert!(on_triangles(&bog, [1.0, 1.2, 1.0]));
        assert!(!on_triangles(&bog, [3.5, 1.0, 3.5]), "off its edge");
        assert!(!on_triangles(&bog, [1.0, 3.0, 1.0]), "a floor over it");
    }
}
