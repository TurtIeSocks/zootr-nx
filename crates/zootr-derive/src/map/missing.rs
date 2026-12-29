//! `zootr logic missing`: each check no room of its hand-owned place lists,
//! with the room and part it stands in. A new kind of check needs an entry
//! for each of its placements before logic builds.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Result, ensure};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use zootr_game::checks::ItemCheck;
use zootr_game::known::MapName;
use zootr_game::placed::{Map, map_of};
use zootr_ids::dungeon::Dungeon;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::{Key, MAIN, Part, Room};
use zootr_logic::shape::{Corners, encloses};

use super::outlines::game_rooms;
use crate::nav::Level;
use crate::nav::bounds::{labels, rooms_on};

/// How far off the navmesh a check may stand and still take the part of the
/// floor nearest it, in m: a Wallmaster waits at its room's ceiling.
const ONTO_MESH: f32 = 40.0;

/// How far over or under a zone's floor a check's own floor may be, in m.
const ON_ZONE: f32 = 1.5;

/// A check no room lists.
pub struct Missing {
    pub check: ItemCheck,
    pub map: MapName,
    pub at: [f32; 3],
    /// Its room's folder and the part of it. `None` with no floor near, or
    /// where the floor is no room's.
    pub stands: Option<(String, Key)>,
    /// How far the floor that says so is from it, in m.
    pub off: f32,
}

/// Those of the checks `every` that stand in a hand-owned place and in none
/// of its rooms, by map.
pub fn missing(romfs: &Romfs, book: &Book, every: &[ItemCheck]) -> Result<Vec<Missing>> {
    let listed: HashSet<u64> = (book.rooms.iter())
        .flat_map(|r| r.file.check.iter().map(|c| c.hash))
        .collect();
    let mut by_map: BTreeMap<MapName, Vec<&ItemCheck>> = BTreeMap::new();
    for c in every {
        // One its rule puts in a region or on a map of its own, as a pond's
        // fish, needs no room.
        let ruled =
            (book.check(c.hash)).is_some_and(|r| r.region.is_some() || !r.places.is_empty());
        if c.file.starts_with("Banc/") && !ruled && !listed.contains(&c.placement()) {
            by_map
                .entry(MapName::of(map_of(&c.file)))
                .or_default()
                .push(c);
        }
    }
    let mut out = vec![];
    for (map, checks) in by_map {
        let rooms: Vec<&Room> = (rooms_on(book, &map).into_iter())
            .filter(|r| r.drawn)
            .collect();
        if !rooms.is_empty() {
            out.extend(on(romfs, &map, &rooms, &checks)?);
        }
    }
    Ok(out)
}

/// Where each of `checks` stands among `rooms`, `map`'s.
fn on(
    romfs: &Romfs,
    map: &MapName,
    rooms: &[&Room],
    checks: &[&ItemCheck],
) -> Result<Vec<Missing>> {
    let opened = Map::open(romfs, map)?;
    let level = Level::read(romfs, &opened)?;
    let graph = level.graph();
    let parts = labels(romfs, &level, &graph, rooms)?;
    let named = opened.rooms();
    // Off a dungeon the map is one room, which the spread knows.
    let dungeon = Dungeon::from_name(map).is_some();
    let tags = dungeon.then(|| game_rooms(&named, &level, &graph));
    let placed: HashMap<u64, [f32; 3]> = (level.placed.iter())
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect();
    let mut out = vec![];
    for &check in checks {
        let hash = check.placement();
        let at = placed.get(&hash).copied();
        ensure!(at.is_some(), "{map} has no placement {hash}");
        let at = at.unwrap_or_default();
        let floor = graph.nearest_floor(at, ONTO_MESH, |_| true);
        let of = |n: u32| rooms.iter().find(|r| r.file.room == n);
        let tag = (named.get(&hash).copied())
            .or_else(|| {
                tags.as_ref()
                    .zip(floor.as_ref())
                    .and_then(|(t, s)| t[s.face])
            })
            .filter(|&n| dungeon && of(n).is_some());
        // The room its number says, else the one whose floor is nearest.
        let own = |f: usize| parts[f].is_some_and(|(n, _)| tag.is_none_or(|t| t == n));
        let near = graph.nearest_floor(at, ONTO_MESH, own);
        let spread = near.and_then(|s| parts[s.face]);
        let stands = spread.or(tag.map(|n| (n, MAIN))).and_then(|(n, key)| {
            let room = of(n)?;
            let y = floor.as_ref().map_or(at[1], |f| f.at[1]);
            let zone = zone_at(&room.file.part, [at[0], y, at[2]]);
            let spread = if outlined(&room.file.part, key) {
                MAIN
            } else {
                key
            };
            Some((room.leaf.clone(), zone.unwrap_or(spread)))
        });
        out.push(Missing {
            check: check.clone(),
            map: map.clone(),
            at,
            stands,
            off: floor.map_or(f32::INFINITY, |s| dist(s.at, at)),
        });
    }
    Ok(out)
}

/// The outlined zone of `parts` whose floor `at` is on: outlines overlap
/// where a ledge hangs over a room's floor. One with no heights yet takes
/// what its outline holds, after those that have them.
fn zone_at(parts: &[Part], [x, y, z]: [f32; 3]) -> Option<Key> {
    let off = |p: &Part| {
        Corners::of(&p.outline, &p.heights).map_or(ON_ZONE, |c| (c.at([x, z]) - y).abs())
    };
    (parts.iter())
        .filter(|p| encloses(&p.outline, [x, z]))
        .map(|p| (p.key, off(p)))
        .filter(|(_, off)| *off <= ON_ZONE)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(key, _)| key)
}

/// Whether zone `key` of `parts` is outlined, so what no outline holds isn't
/// in it.
fn outlined(parts: &[Part], key: Key) -> bool {
    parts.iter().any(|p| p.key == key && !p.outline.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ledge's outline says nothing of what stands on the floor under it.
    #[test]
    fn a_ledge_takes_only_what_stands_on_it() {
        let ledge: Part = toml::from_str(
            "key = \"b\"\nat = \"2,4.6,2\"\nwhy = \"a ledge\"\noutline = [[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]]\nheights = [[4.6, 4.6, 4.6, 4.6]]\n",
        )
        .unwrap();
        let parts = [ledge];
        assert_eq!(zone_at(&parts, [2.0, 4.6, 2.0]), Some(parts[0].key));
        assert_eq!(zone_at(&parts, [2.0, 0.0, 2.0]), None);
        assert_eq!(zone_at(&parts, [5.0, 4.6, 2.0]), None);
    }
}
