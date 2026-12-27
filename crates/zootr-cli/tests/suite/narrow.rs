//! The spots whose statues Link walks through, against the dungeons' floors.

use std::collections::{BTreeSet, HashMap};

use ounce_romfs::Romfs;
use zootr_derive::map::narrow::Floor;
use zootr_derive::map::plan::{Spot, plan};
use zootr_edits::statues::narrow::MEASURED;
use zootr_game::game::dev_dump;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::foes::soul_of;
use zootr_logic::holders::enemies::Dump;

/// The placements on narrow floor in `dungeon`, of a kind the seed draws or
/// one with a soul.
fn narrow_in(romfs: &Romfs, dump: &Dump, dungeon: Dungeon) -> Vec<u64> {
    let plan = plan(romfs, dungeon.name()).unwrap();
    let mut floors: HashMap<u32, Floor> = HashMap::new();
    let mut narrow = |spot: &Spot| {
        let hash = spot.hash.as_ref()?.parse().unwrap();
        let room = spot.dungeon_room?;
        let foe = dump.placed.contains_key(&hash) || soul_of(&spot.name).is_some();
        let floor = floors.entry(room);
        (foe && floor
            .or_insert_with(|| Floor::of(&plan, room))
            .narrow_at(spot.at))
        .then_some(hash)
    };
    plan.placed.iter().filter_map(|s| narrow(s)).collect()
}

#[test]
fn the_narrow_spots_are_as_the_floors_measure() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let dump = Dump::of(&romfs).unwrap();
    let found: BTreeSet<u64> = std::thread::scope(|s| {
        let maps = Dungeon::ALL.iter().map(|&d| {
            s.spawn({
                let (romfs, dump) = (&romfs, &dump);
                move || narrow_in(romfs, dump, d)
            })
        });
        maps.collect::<Vec<_>>()
            .into_iter()
            .flat_map(|m| m.join().unwrap())
            .collect()
    });
    assert_eq!(found, MEASURED.into());
}
