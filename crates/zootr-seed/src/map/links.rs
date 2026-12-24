//! The ways from one map into another, where they stand, so an area's
//! map can offer its neighbours.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::pins::Floors;
use crate::area_volumes::Regions;
use crate::placed::Placement;
use crate::world::plain_map;

/// How near two trigger boxes of one way out stand to be one entrance,
/// in m: a wide entrance is several boxes side by side.
const ONE_ENTRANCE: f32 = 40.0;

/// A way out of a map into another, where it stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Link {
    /// The map it stands in, and the map it leads to.
    pub map: String,
    pub to: String,
    /// x, y (up), z in m: the middle of its trigger boxes.
    pub at: [f32; 3],
    /// Its floor's label, in a map with floors.
    pub floor: Option<String>,
    /// Where a map holds several areas (the field holds the ranch and the
    /// lake): the area it stands in, and the one it leads to.
    pub area: Option<String>,
    pub to_area: Option<String>,
}

/// Every way out of a map into another, an entrance's boxes once, then
/// where one area opens into another on a map holding several. In a
/// map with `floors` (a dungeon's), each takes its floor from the height
/// Link arrives at by the way back in, since a trigger box stands above
/// the floor, else from its own. Where `regions` splits a map, a way
/// takes the area it stands in and the area it lands in.
pub fn links(
    romfs: &Romfs,
    floors: &HashMap<String, Floors>,
    regions: &HashMap<String, Regions>,
) -> Result<Vec<Link>> {
    let mut boxes: BTreeMap<(String, String, Option<String>), Vec<[f32; 3]>> = BTreeMap::new();
    // Where each way in lands Link, by (map, the map it's from).
    let mut arrivals: HashMap<(String, String), Vec<[f32; 3]>> = HashMap::new();
    let mut placed: HashMap<String, Vec<Placement>> = HashMap::new();
    for (exit, at) in crate::world::placed_exits(romfs)? {
        let (map, to) = (plain_map(&exit.from), plain_map(&exit.to));
        if map == to {
            continue;
        }
        let start = match regions.contains_key(to) || floors.contains_key(to) {
            true => {
                let here = match placed.entry(to.to_owned()) {
                    Entry::Occupied(e) => e.into_mut(),
                    Entry::Vacant(e) => e.insert(crate::placed::placements_in(romfs, to)?),
                };
                (here.iter())
                    .find(|p| p.label.as_deref() == Some(&exit.to_start))
                    .map(|p| p.pose.at)
            }
            false => None,
        };
        let lands = (regions.get(to))
            .and_then(|r| start.and_then(|s| r.at(s)).or(r.main()))
            .map(str::to_owned);
        boxes
            .entry((map.into(), to.into(), lands))
            .or_default()
            .push(at);
        if let Some(start) = start
            && exit.to_start != crate::world::NO_START_POS
        {
            let back = arrivals.entry((to.into(), map.into()));
            back.or_default().push(start);
        }
    }
    let mut out = Vec::new();
    for ((map, to, to_area), at) in boxes {
        let back = arrivals.get(&(map.clone(), to.clone()));
        // A pair of maps may have several doors: the arrival nearest a way
        // out is the one by its own.
        let floor = |out: [f32; 3]| {
            let near = (back.into_iter().flatten())
                .min_by(|a, b| flat(**a, out).total_cmp(&flat(**b, out)));
            let y = near.map_or(out[1], |a| a[1]);
            floors.get(&map).map(|f| f.at(y))
        };
        for at in entrances(&at) {
            out.push(Link {
                floor: floor(at),
                area: regions.get(&map).and_then(|r| r.at(at)).map(str::to_owned),
                to_area: to_area.clone(),
                map: map.clone(),
                to: to.clone(),
                at,
            });
        }
    }
    for (map, r) in regions {
        out.extend(r.crossings.iter().map(|c| Link {
            map: map.clone(),
            to: map.clone(),
            at: c.at,
            floor: None,
            area: Some(c.from.clone()),
            to_area: Some(c.to.clone()),
        }));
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
            flat(f, b) < ONE_ENTRANCE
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
    fn ways_into_the_field_land_in_its_areas_and_its_areas_meet() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = std::path::Path::new(crate::game::DEV_DUMP);
        let floors = super::super::pins::dungeon_floors(&romfs, game).unwrap();
        let links = links(&romfs, &floors, &Regions::all(&romfs).unwrap()).unwrap();
        use crate::known::map;
        let lands = |from: &str, to: &str| -> Vec<&str> {
            (links.iter())
                .filter(|l| l.map == from && l.to == to)
                .filter_map(|l| l.to_area.as_deref())
                .collect()
        };
        let field = map::HYRULE_FIELD_CHILD.get();
        for from in [
            map::KOKIRI_FOREST_CHILD,
            map::KAKARIKO_VILLAGE_CHILD,
            map::MARKET_CHILD,
            map::ZORA_RIVER_CHILD,
        ] {
            assert_eq!(lands(from, field), ["HyruleField"], "{from}");
        }
        assert_eq!(lands(map::ZORA_DOMAIN_CHILD, field), ["LakeHylia"]);
        let meet = |from: &str, to: &str| {
            (links.iter()).any(|l| {
                l.map == field
                    && l.to == field
                    && l.area.as_deref() == Some(from)
                    && l.to_area.as_deref() == Some(to)
            })
        };
        for (a, b) in [("LonLonRanch", "HyruleField"), ("LakeHylia", "HyruleField")] {
            assert!(meet(a, b) && meet(b, a), "{a} and {b} meet both ways");
        }
    }

    #[test]
    fn kokiri_forest_leads_to_the_field_and_the_woods() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::known::map;
        let game = std::path::Path::new(crate::game::DEV_DUMP);
        let floors = super::super::pins::dungeon_floors(&romfs, game).unwrap();
        let links = links(&romfs, &floors, &Regions::all(&romfs).unwrap()).unwrap();
        let to = |m: &str| {
            let mut v: Vec<&str> = (links.iter())
                .filter(|l| l.map == m)
                .map(|l| l.to.as_str())
                .collect();
            v.dedup();
            v
        };
        let kf = to(map::KOKIRI_FOREST_CHILD);
        assert!(kf.contains(&map::HYRULE_FIELD_CHILD.get()), "{kf:?}");
        assert!(kf.contains(&map::LOST_WOOD_CHILD.get()), "{kf:?}");
        // The Deku Tree's way out is on 1F, where Link comes in, though
        // its trigger box reaches up past 1F's top.
        let out = (links.iter())
            .find(|l| {
                l.map == map::INSIDE_THE_DEKU_TREE.get() && l.to == map::KOKIRI_FOREST_CHILD.get()
            })
            .unwrap();
        assert_eq!(out.floor.as_deref(), Some("1F"));
        // The well's way up to Kakariko is on B1, where Link climbs down.
        let well = (links.iter())
            .find(|l| {
                l.map == map::BOTTOM_OF_THE_WELL.get() && l.to == map::KAKARIKO_VILLAGE_CHILD.get()
            })
            .unwrap();
        assert_eq!(well.floor.as_deref(), Some("B1"));
    }

    /// Two ways from one map into another each take the floor Link arrives
    /// on by their own way back in: the Spirit Temple's front door and its
    /// two hands.
    #[test]
    fn each_way_out_takes_the_floor_of_its_own_arrival() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::known::map;
        let game = std::path::Path::new(crate::game::DEV_DUMP);
        let floors = super::super::pins::dungeon_floors(&romfs, game).unwrap();
        let links = links(&romfs, &floors, &Regions::all(&romfs).unwrap()).unwrap();
        let out: Vec<Option<&str>> = (links.iter())
            .filter(|l| l.map == map::SPIRIT_TEMPLE.get())
            .filter(|l| l.to == map::DESERT_COLOSSUS_ADULT.get())
            .map(|l| l.floor.as_deref())
            .collect();
        assert_eq!(out, [Some("1F"), Some("3F"), Some("3F")]);
    }
}
