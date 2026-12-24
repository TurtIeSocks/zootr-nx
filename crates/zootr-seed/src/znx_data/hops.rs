//! The data the page's Nearest order reads (znx menu spec, Data): `Maps`,
//! each map's area, and `Hops`, how many areas a walk from each area to
//! each enters over this seed's exits, shuffled entrances included. One
//! way: some exits are (the Wasteland's to Hyrule Field).

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_hook::ui::znx::{self, FAR};

use crate::entrances::{Entrances, Table, folder};
use crate::world::Era;
use crate::{checks, placed};

/// The `Maps` and `Hops` lines for areas `area_of`, each Banc folder's
/// area by its index (folders without checks have none).
pub fn lines(
    romfs: &Romfs,
    entrances: &Entrances,
    area_of: &HashMap<String, usize>,
    areas: usize,
) -> Result<[String; 2]> {
    let mut maps = BTreeSet::new();
    for rel in checks::banc_files(romfs)? {
        let map = placed::map_of(&rel);
        // Its folder, not its name: Ganon's last maps are filed under his castle.
        if let Some(&a) = checks::banc_area(&rel).and_then(|f| area_of.get(f)) {
            maps.insert((zootr_hook::fnv(map.as_bytes()), a));
        }
    }
    let maps: Vec<(u32, usize)> = maps.into_iter().collect();
    let table = Table::read(romfs)?;
    // Each age's own: a child at the Gerudo Valley's gate is sent back to
    // Hyrule Field, where an adult walks on into the fortress.
    let mut edges: Vec<(&str, &str)> = vec![];
    for exit in table.exits() {
        for to in entrances.targets(&exit.id) {
            let Some(to) = table.index(to).map(|i| table.exit(i)) else {
                continue;
            };
            for era in Era::BOTH {
                let lands = to.lands_at(era, era).map(|(map, _)| folder(map.get()));
                edges.extend(lands.map(|to| (exit.door(era).0, to)));
            }
        }
    }
    let hops = hops(&edges, &|f| area_of.get(f).copied(), areas);
    Ok([
        znx::encode_maps(&maps),
        znx::encode_hops(areas, |a, b| hops[a][b]),
    ])
}

/// Each area's hops to each other over `edges` between folders: how many
/// times a way from one to the other walks into another area. A folder
/// with no area (a cave, a house without checks) is walked through for
/// free. [`FAR`] where no way leads.
fn hops(
    edges: &[(&str, &str)],
    area: &dyn Fn(&str) -> Option<usize>,
    areas: usize,
) -> Vec<Vec<u8>> {
    let mut next: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for &(from, to) in edges {
        next.entry(from).or_default().push(to);
    }
    let folders: BTreeSet<&str> = edges.iter().flat_map(|&(a, b)| [a, b]).collect();
    (0..areas)
        .map(|from| {
            // A 0-1 search over (folder, the last area walked into).
            let mut best: HashMap<(&str, usize), u8> = HashMap::new();
            let mut queue = VecDeque::new();
            for &f in folders.iter().filter(|&&f| area(f) == Some(from)) {
                best.insert((f, from), 0);
                queue.push_back((f, from, 0));
            }
            while let Some((f, last, d)) = queue.pop_front() {
                if best.get(&(f, last)).is_some_and(|&b| b < d) {
                    continue;
                }
                for &to in next.get(f).into_iter().flatten() {
                    let (now, cost) = match area(to) {
                        Some(a) if a != last => (a, 1),
                        _ => (last, 0),
                    };
                    let d = d.saturating_add(cost);
                    if best.get(&(to, now)).is_none_or(|&b| d < b) {
                        best.insert((to, now), d);
                        match cost {
                            0 => queue.push_front((to, now, d)),
                            _ => queue.push_back((to, now, d)),
                        }
                    }
                }
            }
            let mut row = vec![FAR; areas];
            for (&(_, last), &d) in &best {
                row[last] = row[last].min(d);
            }
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::MapName;
    use zootr_hook::ui::znx::{hops as read, map_area};

    #[test]
    fn the_forest_is_one_hop_from_the_woods_through_the_game_s_exits() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let forest = crate::known::map::KOKIRI_FOREST_CHILD.get();
        let area_of = HashMap::from([
            (folder(forest).to_string(), 0),
            (
                folder(crate::known::map::LOST_WOOD_CHILD.get()).to_string(),
                1,
            ),
        ]);
        let [maps, hops] = lines(&romfs, &Entrances::default(), &area_of, 2).unwrap();
        let hash = zootr_hook::fnv(forest.as_bytes());
        assert_eq!(map_area(maps.as_bytes(), hash), Some(0));
        assert_eq!(read(hops.as_bytes(), 2, 0, 1), 1);
    }

    #[test]
    fn a_map_filed_under_another_name_is_in_its_folders_area() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        use crate::known::map::*;
        let area_of = HashMap::from([(GANON_CASTLE.to_string(), 0), (DREAM_WORLD.to_string(), 1)]);
        let [maps, _] = lines(&romfs, &Entrances::default(), &area_of, 2).unwrap();
        let area = |map: &MapName| map_area(maps.as_bytes(), zootr_hook::fnv(map.as_bytes()));
        for map in [GANON_CASTLE, CRUMBLING_GANON_CASTLE, FINAL_BATTLE_FIELD] {
            assert_eq!(area(map), Some(0), "{map}");
        }
        // The stages are the Boss Rush's copies: a real boss's room is part
        // of its dungeon's map.
        for map in [BOSS_RUSH_INTERVAL_ROOM, GOHMA_STAGE] {
            assert_eq!(area(map), Some(1), "{map}");
        }
        assert_eq!(area(INSIDE_THE_DEKU_TREE), None);
    }

    #[test]
    fn the_gerudo_route_is_walked_by_the_age_that_walks_it() {
        // A child at the valley's gate is sent back to Hyrule Field, and the
        // wasteland's way back lands by the valley: neither brings the
        // wasteland near the field.
        let Some(romfs) = dev_dump() else {
            return;
        };
        use crate::known::map::*;
        let route = [
            HYRULE_FIELD_ADULT,
            GERUDO_VALLEY_ADULT,
            GERUDO_FORTRESS_ADULT,
            HOUNTED_WASTELAND_ADULT,
        ];
        let area_of: HashMap<String, usize> = (route.iter().enumerate())
            .map(|(a, map)| (folder(map.get()).to_string(), a))
            .collect();
        let [_, hops] = lines(&romfs, &Entrances::default(), &area_of, 4).unwrap();
        let from_field: Vec<u8> = (0..4).map(|b| read(hops.as_bytes(), 4, 0, b)).collect();
        assert_eq!(from_field, [0, 1, 2, 3]);
    }

    #[test]
    fn hops_count_areas_walked_into_and_houses_cost_nothing() {
        // Hill (0) and its house, a cave, Woods (1), Lake (2) one way
        // only, and Peak (3) nowhere.
        let edges = [
            ("FakeHill", "FakeHouse"),
            ("FakeHouse", "FakeHill"),
            ("FakeHill", "FakeCave"),
            ("FakeCave", "FakeWoods"),
            ("FakeWoods", "FakeCave"),
            ("FakeCave", "FakeHill"),
            ("FakeWoods", "FakeLake"),
        ];
        let area = |f: &str| match f {
            "FakeHill" | "FakeHouse" => Some(0),
            "FakeWoods" => Some(1),
            "FakeLake" => Some(2),
            "FakePeak" => Some(3),
            _ => None,
        };
        let h = hops(&edges, &area, 4);
        assert_eq!(h[0], [0, 1, 2, FAR]);
        assert_eq!(h[1], [1, 0, 1, FAR]);
        assert_eq!(h[2], [FAR, FAR, 0, FAR], "the lake has no way out");
        assert_eq!(h[3], [FAR; 4], "the peak isn't on any exit");
    }
}
