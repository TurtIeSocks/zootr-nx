//! The silver rupees: the puzzles that ask for them ([`puzzles`]), the five
//! each counter links, and the check at each one's spot. `silver` puts the
//! markers in their place, `silver_items` makes the copies.

use anyhow::{Result, ensure};
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use crate::checks::{ItemCheck, hash_of, load_banc, referred};
use crate::entrances::shared_area;
use crate::known::{self, MapName};
use crate::per_dump::PerDump;

mod puzzles;
pub use puzzles::*;

/// The placement hash of the check standing at rupee `rupee`'s spot.
pub fn spot_hash(rupee: u64) -> u64 {
    known::hash(&format!("silver/{rupee}"))
}

/// Each rupee a counter in `list` (a map's actors) links, with its
/// puzzle's number and its own (1 to 5) among the counter's links.
pub fn linked(list: &[Byml]) -> Result<Vec<(usize, usize, u64)>> {
    let mut out = Vec::new();
    for (nn, puzzle) in numbered() {
        let Some(counter) = list.iter().find(|a| hash_of(a) == Some(puzzle.counter)) else {
            continue;
        };
        let rupees = references(counter);
        let n = rupees.len();
        ensure!(n == PER_PUZZLE, "{} links {n} rupees", puzzle.slug);
        out.extend((1..).zip(rupees).map(|(k, hash)| (nn, k, hash)));
    }
    Ok(out)
}

/// The check at a linked rupee's spot, from `check`, the rupee's own: its
/// copy's hash, holding its puzzle's rupee copy. `None` for a rupee no
/// counter in its map links.
pub fn spot_check(mut check: ItemCheck, linked: &[(usize, usize, u64)]) -> Option<ItemCheck> {
    let (nn, ..) = linked.iter().find(|(.., h)| *h == check.hash)?;
    check.hash = spot_hash(check.hash);
    check.item = rupee(*nn);
    Some(check)
}

/// Each linked rupee, all 85: its map, its placement hash and its spot
/// copy's.
pub fn spots(romfs: &Romfs) -> Result<Vec<(&'static MapName, u64, u64)>> {
    Ok((sets(romfs)?.into_iter())
        .map(|(map, _, h)| (map, h, spot_hash(h)))
        .collect())
}

/// Each linked rupee, all 85: its map, its puzzle's number and its
/// placement hash. Read once a dump.
pub fn sets(romfs: &Romfs) -> Result<Vec<(&'static MapName, usize, u64)>> {
    static KEPT: PerDump<Vec<(&'static MapName, usize, u64)>> = PerDump::new();
    KEPT.get(romfs, || read_sets(romfs))
}

/// [`sets`], read from each map's counters.
fn read_sets(romfs: &Romfs) -> Result<Vec<(&'static MapName, usize, u64)>> {
    let mut out = Vec::new();
    for map in MAPS.iter().map(|(m, ..)| *m) {
        let doc = load_banc(romfs, &static_banc(map))?;
        let list = crate::checks::actors(&doc.root)?;
        out.extend(linked(list)?.into_iter().map(|(nn, _, h)| (map, nn, h)));
    }
    ensure!(
        out.len() == PUZZLES.len() * PER_PUZZLE,
        "{} linked rupees",
        out.len()
    );
    Ok(out)
}

/// The Banc file of `map`'s placements that hold its counters.
pub fn static_banc(map: &MapName) -> String {
    crate::placed::static_file(&shared_area(map), map)
}

/// The placements `counter` counts, in link order.
pub fn references(counter: &Byml) -> Vec<u64> {
    referred(counter).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use oot_api::Check;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::{AreaName, ItemName, area, map};

    #[test]
    fn a_check_is_behind_a_puzzle_by_its_room_or_its_hash() {
        let core = by_slug("inside-ganon-castle-forest-trial-fan-room")
            .unwrap()
            .1;
        let check = |area: AreaName, room, hash| ItemCheck {
            area,
            room,
            hash,
            ..crate::checks::chest(hash, &ItemName::of("Fake_Item"))
        };
        let castle = *area::INSIDE_GANON_CASTLE;
        assert!(core.behind(&check(castle, Some(4), 1)));
        assert!(!core.behind(&check(castle, Some(3), 1)));
        assert!(!core.behind(&check(*area::SHADOW_TEMPLE, Some(4), 1)));
        let hand = by_slug("spirit-temple-sun-block-room").unwrap().1;
        assert!(hand.behind(&check(
            AreaName::of("FakeColossus"),
            None,
            Check::SpiritTempleSilverGauntletsChest.hash()
        )));
    }

    #[test]
    fn every_counter_links_five_rupees_in_its_map() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        for (nn, puzzle) in numbered() {
            let path = static_banc(puzzle.map);
            let doc = load_banc(&romfs, &path).unwrap();
            let list = doc.root.as_map().unwrap()["Actors"].as_array().unwrap();
            let counter = list.iter().find(|a| hash_of(a) == Some(puzzle.counter));
            let counter =
                counter.unwrap_or_else(|| panic!("{nn:02} {} isn't in {path}", puzzle.slug));
            assert_eq!(
                references(counter).len(),
                PER_PUZZLE,
                "{nn:02} {}",
                puzzle.slug
            );
        }
    }

    /// Every linked rupee has a room: the Gerudo Training Ground's two
    /// sets lie in room 2, the lava room's in 6, the underwater one's in 9.
    #[test]
    fn every_counter_s_rupees_have_a_room() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let gtg = map::GERUDO_TRAINING_GROUND;
        let mut rooms: BTreeMap<u32, usize> = BTreeMap::new();
        for map in MAPS.iter().map(|(m, ..)| *m) {
            let doc = load_banc(&romfs, &static_banc(map)).unwrap();
            let list = crate::checks::actors(&doc.root).unwrap();
            for (_, nn, h) in sets(&romfs).unwrap().into_iter().filter(|s| s.0 == map) {
                let rupee = list.iter().find(|a| hash_of(a) == Some(h)).unwrap();
                let room = crate::checks::room_of(rupee);
                let room = room.unwrap_or_else(|| panic!("puzzle {nn:02}'s rupee {h} has no room"));
                if map == gtg {
                    *rooms.entry(room).or_default() += 1;
                }
            }
        }
        assert_eq!(rooms, BTreeMap::from([(2, 10), (6, 5), (9, 5)]));
    }
}
