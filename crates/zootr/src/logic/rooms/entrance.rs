//! The part of a live map an exit from outside lands in, which keeps the
//! map's own place ([`super::RoomPlaces`]).

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use zootr_hook::starts::From;

use super::Part;
use super::made::Made;
use crate::entrances::DUNGEONS;
use crate::rules::rooms::spot;
use crate::world;

/// The entrance part of `node`, among the parts its `arrivals` stand in:
/// its front door's, else an age's vanilla start's, else the landing of
/// one of `exits` from another map. A start in one of `houses`, Link's bed,
/// counts as the part outside its door: the map's place is its field.
pub(super) fn of(
    node: &str,
    arrivals: &HashMap<u32, Part>,
    exits: &BTreeSet<world::Exit>,
    houses: &[Made],
) -> Result<Part> {
    // The front door's part, not a boss stage's way back: the place
    // `logic sample` starts in, and what a rule's bare dungeon names.
    let front = (DUNGEONS.iter())
        .find(|d| d.node.get() == node)
        .and_then(|d| arrivals.get(&spot(node, d.inside.get())).copied());
    // An age's vanilla start keeps its map's place, in the part it
    // lands in. Rooms are shared by every seed, so never a rolled one.
    let vanilla = crate::entrances::Spawns::default();
    let start = (crate::return_start::starts(&vanilla).into_iter())
        .filter(|s| matches!(s.from, From::Child | From::Adult))
        .filter_map(|s| s.to)
        .filter(|to| to.map == node)
        .find_map(|to| arrivals.get(&spot(node, to.spot)).copied())
        .map(|part| (houses.iter().find(|h| h.room == part)).map_or(part, |h| h.field));
    // Else an exit's, from another area before a dungeon's front
    // exit, which lands on its doorstep: the Forest Temple's ledge,
    // not the meadow Saria and Sheik stand in. An `_Alternative`
    // map is entered by its plain map's exits.
    let plain = node.strip_suffix("_Alternative").unwrap_or(node);
    let mut ins: Vec<_> = (exits.iter())
        .filter(|e| e.to == plain && e.from != plain)
        .collect();
    ins.sort_by_key(|e| {
        let role = crate::entrances::role(&e.from, [e.to.as_str()], &e.to_start);
        matches!(role, Some(crate::entrances::Role::OutOf(_)))
    });
    (front.or(start))
        .or_else(|| (ins.into_iter()).find_map(|e| arrivals.get(&spot(node, &e.to_start)).copied()))
        .with_context(|| format!("no exit into {node} lands in one of its rooms"))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::RoomPlaces;
    use super::super::tests::{exit, room};
    use crate::rules::rooms::spot;
    use crate::world;

    /// The game loads an `_Alternative` map through its plain map's exits,
    /// so the same spot lands in the copy.
    #[test]
    fn an_alternative_map_is_entered_by_its_plain_maps_exits() {
        let alt = "FakeVale_Adult_Alternative";
        let vale = format!(
            "room = 1\nname = \"Vale\"\n[[arrival]]\nhash = {}\nname = \"in\"\n\
             [[part]]\nkey = \"b\"\nat = \"1,2,3\"\nwhy = \"den\"\n\
             [[arrival]]\nhash = {}\nname = \"back\"\npart = \"b\"\n",
            spot(alt, "Front"),
            spot(alt, "Back")
        );
        let rooms = [room(alt, &vale)];
        let exits = BTreeSet::from([exit("FakeField", "FakeVale_Adult", "Front")]);
        let places = RoomPlaces::new(&rooms, &[], &exits).unwrap();
        assert_eq!(places.arrive(alt, "Front").unwrap(), alt);
        assert_eq!(places.arrive(alt, "Back").unwrap(), format!("{alt}#01b"));
    }

    #[test]
    fn a_live_areas_place_is_where_the_area_next_door_lands_not_a_dungeons_doorstep() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        let exits = world::exits(&romfs).unwrap();
        let places = RoomPlaces::new(&book.rooms, &book.places, &exits).unwrap();
        let temple = crate::known::map::FOREST_TEMPLE.get();
        let ledge = crate::known::field::OUTSIDE_OF_FOREST_TEMPLE.get();
        // Saria and Sheik wait in the meadow, which the Lost Woods' way in
        // reaches by walking: the Forest Temple's way out lands on its
        // ledge, a hookshot over it.
        for meadow in [
            crate::known::map::SACRED_FOREST_MEADOW_CHILD,
            crate::known::map::SACRED_FOREST_MEADOW_ADULT,
        ] {
            let meadow = meadow.get();
            assert_ne!(places.arrive(meadow, ledge).unwrap(), meadow);
            let woods = (exits.iter())
                .filter(|e| e.to == meadow && e.from != temple && e.from != meadow)
                .map(|e| places.arrive(meadow, &e.to_start).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(woods, [meadow]);
        }
    }
}
