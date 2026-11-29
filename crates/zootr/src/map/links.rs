//! The ways from one map into another, where they stand, so an area's
//! map can offer its neighbours.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use super::art::drawn;
use super::pins::Floors;

/// How near two trigger boxes of one way out stand to be one entrance,
/// in m: a wide entrance is several boxes side by side.
const ONE_ENTRANCE: f32 = 40.0;

/// A way out of a map into another, where it stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Link {
    /// The map it stands in, and the map it leads to.
    pub map: String,
    pub to: String,
    /// x, y (up), z in m: the middle of its trigger boxes.
    pub at: [f32; 3],
    /// Its floor's label, in a map with floors.
    pub floor: Option<String>,
}

/// Every way out of a map into another, an entrance's boxes once. In a
/// map with `floors` (a dungeon's), each takes its floor from the height
/// Link arrives at by the way back in, since a trigger box stands above
/// the floor, else from its own.
pub fn links(romfs: &Romfs, floors: &HashMap<String, Floors>) -> Result<Vec<Link>> {
    let mut boxes: BTreeMap<(String, String), Vec<[f32; 3]>> = BTreeMap::new();
    // The start position each way in lands on, by (map, the map it's from).
    let mut starts: HashMap<(String, String), String> = HashMap::new();
    for (exit, at) in crate::world::placed_exits(romfs)? {
        let (map, to) = (drawn(&exit.from), drawn(&exit.to));
        if map != to {
            boxes.entry((map.into(), to.into())).or_default().push(at);
            if exit.to_start != crate::world::NO_START_POS {
                starts.insert((to.into(), map.into()), exit.to_start);
            }
        }
    }
    let mut out = Vec::new();
    for ((map, to), at) in boxes {
        let floor = |y: f32| -> Result<Option<String>> {
            let Some(f) = floors.get(&map) else {
                return Ok(None);
            };
            let start = match starts.get(&(map.clone(), to.clone())) {
                Some(name) => (crate::warp::placements_in(romfs, &map)?.into_iter())
                    .find(|p| p.label.as_deref() == Some(name))
                    .map(|p| p.pose.at[1]),
                None => None,
            };
            Ok(Some(f.at(start.unwrap_or(y))))
        };
        for at in entrances(&at) {
            out.push(Link {
                floor: floor(at[1])?,
                map: map.clone(),
                to: to.clone(),
                at,
            });
        }
    }
    Ok(out)
}

/// `boxes` gathered into entrances, each the middle of the boxes within
/// [`ONE_ENTRANCE`] of its first, in their order.
fn entrances(boxes: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let mut groups: Vec<Vec<[f32; 3]>> = Vec::new();
    for &b in boxes {
        let near = |g: &Vec<[f32; 3]>| {
            let f = g[0];
            (f[0] - b[0]).hypot(f[2] - b[2]) < ONE_ENTRANCE
        };
        match groups.iter_mut().find(|g| near(g)) {
            Some(g) => g.push(b),
            None => groups.push(vec![b]),
        }
    }
    groups
        .into_iter()
        .map(|g| {
            let n = g.len() as f32;
            let sum = g
                .iter()
                .fold([0.0; 3], |s, b| [s[0] + b[0], s[1] + b[1], s[2] + b[2]]);
            sum.map(|c| c / n)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entrances_boxes_are_one_and_another_entrance_its_own() {
        let boxes = [[0.0, 0.0, 0.0], [10.0, 2.0, 0.0], [500.0, 0.0, 0.0]];
        assert_eq!(entrances(&boxes), [[5.0, 1.0, 0.0], [500.0, 0.0, 0.0]]);
    }

    #[test]
    fn kokiri_forest_leads_to_the_field_and_the_woods() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::known::map;
        let game = std::path::Path::new(crate::game::DEV_DUMP);
        let floors = super::super::pins::floors(&romfs, game).unwrap();
        let links = links(&romfs, &floors).unwrap();
        let to = |m: &str| {
            let mut v: Vec<&str> = (links.iter())
                .filter(|l| l.map == m)
                .map(|l| l.to.as_str())
                .collect();
            v.dedup();
            v
        };
        let kf = to(&**map::KOKIRI_FOREST_CHILD);
        assert!(kf.contains(&&**map::HYRULE_FIELD_CHILD), "{kf:?}");
        assert!(kf.contains(&&**map::LOST_WOOD_CHILD), "{kf:?}");
        // The Deku Tree's way out is on 1F, where Link comes in, though
        // its trigger box reaches up past 1F's top.
        let out = (links.iter())
            .find(|l| l.map == **map::INSIDE_THE_DEKU_TREE && l.to == **map::KOKIRI_FOREST_CHILD)
            .unwrap();
        assert_eq!(out.floor.as_deref(), Some("1F"));
    }
}
