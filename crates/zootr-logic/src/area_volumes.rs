//! Where one map holds several of the pause map's areas (Hyrule Field's
//! holds Lon Lon Ranch and Lake Hylia), the game's own `LocationArea`
//! volumes say which area a spot is in, by the area's menu name, and its
//! `MapIconEntranceAnchor`s mark where one area opens into another.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;

use crate::checks::{DYNAMIC, GYAML, actors, banc_files, hash_of, load_banc, str_field};
use crate::known::{MapName, field};
use crate::placed::{Placement, files_of, map_of, pose_of};
use crate::shape::{Part, Shape, Solid, link_param, shape_of, solid, tight};
use crate::world::Era;

/// The actors that mark an area: `LocationArea`, and kin with a shape of
/// their own (the ranch's).
const VOLUME: &str = "LocationArea";
/// The pause map's icon for a way into an area.
const ANCHOR: &str = "MapIconEntranceAnchor";
/// `RigidBodyShapeType` for a round volume, read as an upright cylinder.
const ROUND: i32 = 3;
/// A round volume's corners.
const SIDES: usize = 32;
/// A box volume's half width at scale 1.
const HALF: f32 = 0.5;
/// A round volume's radius at scale 1: Lake Hylia's (scale 199) meets the
/// field where the game's map icons for the way in stand, about 199 m out.
const RADIUS: f32 = 1.0;

/// One area's volume.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Region {
    name: String,
    solids: Vec<Solid>,
    /// Its footprint in square m, so a smaller one inside wins.
    size: f32,
}

/// Where one area opens into another on the same map.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Crossing {
    pub from: String,
    pub to: String,
    /// x, y (up), z in m.
    pub at: [f32; 3],
}

/// One map's areas, the smallest first, and where they meet.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Regions {
    regions: Vec<Region>,
    pub crossings: Vec<Crossing>,
    /// Link's body radius, child and adult: the game's volumes sense his
    /// body, not the point under him.
    #[serde(default)]
    body: [f32; 2],
}

impl Regions {
    /// Each map holding more than one area, read in one pass.
    pub fn all(romfs: &Romfs) -> Result<HashMap<MapName, Regions>> {
        Self::holding(romfs, 2)
    }

    /// Each map holding at least one area, the single-area maps too: what
    /// names the area of a spot on any map ([`Self::main`]).
    pub fn every(romfs: &Romfs) -> Result<HashMap<MapName, Regions>> {
        Self::holding(romfs, 1)
    }

    /// Each map holding at least `least` areas, read in one pass.
    fn holding(romfs: &Romfs, least: usize) -> Result<HashMap<MapName, Regions>> {
        let mut by_map: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let files = banc_files(romfs)?;
        for rel in files.iter() {
            by_map.entry(map_of(rel)).or_default().push(rel.clone());
        }
        let body = body_radius(romfs)?;
        let mut shapes = HashMap::new();
        let mut out = HashMap::new();
        for (map, rels) in by_map {
            let regions = Self::of(romfs, &rels, body, &mut shapes)?;
            let names: BTreeSet<&str> = regions.regions.iter().map(|r| r.name.as_str()).collect();
            if names.len() >= least {
                out.insert(MapName::of(map), regions);
            }
        }
        Ok(out)
    }

    /// `map`'s areas, when it holds more than one.
    pub fn of_map(romfs: &Romfs, map: &MapName) -> Result<Option<Regions>> {
        let body = body_radius(romfs)?;
        let rels = files_of(romfs, map)?;
        let regions = Self::of(romfs, &rels, body, &mut HashMap::new())?;
        let names: BTreeSet<&str> = regions.regions.iter().map(|r| r.name.as_str()).collect();
        Ok((names.len() > 1).then_some(regions))
    }

    /// The volumes and anchors placed in one map's banc files.
    fn of(
        romfs: &Romfs,
        rels: &[String],
        body: [f32; 2],
        shapes: &mut HashMap<String, Option<Shape>>,
    ) -> Result<Self> {
        let mut regions = Vec::new();
        // Each volume's area, by its placement hash.
        let mut volumes: HashMap<u64, String> = HashMap::new();
        // Each anchor's area, spot and the volumes it shows in.
        let mut anchors: Vec<(String, [f32; 3], Vec<u64>)> = Vec::new();
        for rel in rels {
            let doc = load_banc(romfs, rel)?;
            for a in actors(&doc.root)? {
                let actor = str_field(a, GYAML).unwrap_or_default();
                let dynamic = a.as_map()?.get(DYNAMIC);
                let Some(name) = dynamic.and_then(|d| str_field(d, "Location")) else {
                    continue;
                };
                let hash = hash_of(a);
                if actor == ANCHOR {
                    anchors.push((name.to_owned(), pose_of(a).at, shown_in(a)));
                } else if actor.starts_with(VOLUME)
                    && hash.is_none_or(|h| volumes.insert(h, name.to_owned()).is_none())
                {
                    if !shapes.contains_key(actor) {
                        shapes.insert(actor.to_owned(), shape_of(romfs, actor)?);
                    }
                    regions.push(region(shapes[actor].as_ref(), actor, a, name, dynamic));
                }
            }
        }
        regions.sort_by(|a, b| a.size.total_cmp(&b.size));
        let mut crossings: Vec<Crossing> = Vec::new();
        for (to, at, shown) in anchors {
            for from in shown.iter().filter_map(|h| volumes.get(h)) {
                if *from != to {
                    crossings.push(Crossing {
                        from: from.clone(),
                        to: to.clone(),
                        at,
                    });
                }
            }
        }
        // A way in is a way back out: the field has no icon toward the
        // ranch, only the ranch's toward the field.
        let back: Vec<Crossing> = (crossings.iter())
            .filter(|c| !crossings.iter().any(|d| d.from == c.to && d.to == c.from))
            .map(|c| Crossing {
                from: c.to.clone(),
                to: c.from.clone(),
                at: c.at,
            })
            .collect();
        crossings.extend(back);
        Ok(Self {
            regions,
            crossings,
            body,
        })
    }

    /// Each volume's area and footprint in square m, the smallest first.
    pub fn sizes(&self) -> impl Iterator<Item = (&str, f32)> {
        self.regions.iter().map(|r| (r.name.as_str(), r.size))
    }

    /// The map's own area, its widest: the field's, for a way in that
    /// names no spot to land on.
    pub fn main(&self) -> Option<&str> {
        self.regions.last().map(|r| r.name.as_str())
    }

    /// The area `at` lies in: the smallest volume holding it, as the
    /// ranch's lies inside the field's.
    pub fn at(&self, at: [f32; 3]) -> Option<&str> {
        self.within(at, 0.0)
    }

    /// The area Link stands in at `at`: the smallest volume his body at
    /// his age touches, as the game's sensors find him.
    pub fn link_at(&self, at: [f32; 3], era: Era) -> Option<&str> {
        self.within(at, self.body[era as usize])
    }

    /// The smallest volume a circle `radius` round `(x, _, z)` touches.
    fn within(&self, [x, _, z]: [f32; 3], radius: f32) -> Option<&str> {
        (self.regions.iter())
            .find(|r| r.solids.iter().any(|s| s.touches([x, z], radius)))
            .map(|r| r.name.as_str())
    }
}

/// Link's body radius at each age, the child's first.
fn body_radius(romfs: &Romfs) -> Result<[f32; 2]> {
    let body = Era::BOTH.map(|era| link_param(romfs, era, field::CCT_RADIUS));
    let [Ok(child), Ok(adult)] = body else {
        anyhow::bail!("Link's body radius: {body:?}");
    };
    Ok([child, adult])
}

/// The placement hashes an anchor's links point at: the volumes it shows
/// in.
fn shown_in(anchor: &Byml) -> Vec<u64> {
    crate::checks::linked(anchor).collect()
}

/// A volume placement `a` of `actor` as the area `name`: its pack's own
/// parts in `shape`, each polytope by its corners (the ranch's rounded
/// walls), else a box or a cylinder its scale sizes.
fn region(
    shape: Option<&Shape>,
    actor: &str,
    a: &Byml,
    name: &str,
    dynamic: Option<&Byml>,
) -> Region {
    let round = (dynamic.and_then(|d| d.look("RigidBodyShapeType")))
        .and_then(|t| t.as_int::<i32>().ok())
        == Some(ROUND);
    let placed = Placement {
        name: actor.to_owned(),
        hash: hash_of(a),
        label: None,
        pose: pose_of(a),
        presence: None,
    };
    let solids: Vec<Solid> = match shape {
        Some(s) if !s.parts.is_empty() => s.parts.iter().map(|p| tight(p, &placed)).collect(),
        _ if round => vec![cylinder(&placed)],
        _ => vec![solid(&unit(), &placed)],
    };
    Region {
        name: name.to_owned(),
        size: solids.iter().map(|s| footprint(&s.ring)).sum(),
        solids,
    }
}

/// A box volume's shape at scale 1, about its middle.
fn unit() -> Part {
    Part {
        kind: "Box".into(),
        min: [-HALF; 3],
        max: [HALF; 3],
        points: vec![],
    }
}

/// A round volume as an upright cylinder of [`SIDES`] corners.
fn cylinder(placed: &Placement) -> Solid {
    let [x, y, z] = placed.pose.at;
    let [sx, sy, _] = placed.pose.scale;
    let r = sx * RADIUS;
    let ring = (0..SIDES).map(|i| {
        let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        [x + r * a.cos(), z + r * a.sin()]
    });
    Solid {
        name: placed.name.clone(),
        hash: placed.hash,
        ring: ring.collect(),
        low: y - sy * RADIUS,
        high: y + sy * RADIUS,
    }
}

/// A footprint's area, in square m.
pub fn footprint(ring: &[[f32; 2]]) -> f32 {
    let n = ring.len();
    let twice: f32 = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_footprint_measures_its_area() {
        let square = [[0.0, 0.0], [2.0, 0.0], [2.0, 3.0], [0.0, 3.0]];
        assert_eq!(footprint(&square), 6.0);
    }

    /// Lon Lon Ranch's volume is polytopes, each moved by its offset:
    /// the maintainer's lap inside its palisade and round the tower
    /// (2026-12-11) stays in the ranch, and the field starts past it.
    #[test]
    fn the_ranch_is_its_polytopes_moved_by_their_offset() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Regions::all(&romfs).unwrap();
        let field = &all[crate::known::map::HYRULE_FIELD_CHILD];
        let lap = [
            [-28.4, 151.4, 225.7],
            [-44.0, 150.5, 245.6],
            [-17.0, 151.0, 252.8],
            [-23.7, 151.0, 283.8],
            [-47.1, 151.0, 301.9],
            [-94.5, 151.0, 293.6],
            [-138.5, 150.6, 269.2],
            [-158.1, 151.0, 267.8],
            [-135.8, 151.0, 224.7],
            [-108.9, 150.6, 206.6],
        ];
        for at in lap {
            assert_eq!(field.link_at(at, Era::Child), Some("LonLonRanch"), "{at:?}");
        }
        for at in [
            [-134.0, 150.0, 200.0],
            [-70.0, 150.0, 170.0],
            [-5.0, 151.0, 260.0],
        ] {
            assert_eq!(field.link_at(at, Era::Child), Some("HyruleField"), "{at:?}");
        }
    }
}
