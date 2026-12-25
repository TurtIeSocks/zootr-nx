use oot_api::Check;
use zootr_game::known::map;
use zootr_logic::logic::LEVEL;

use super::*;

/// The Water Temple's Dragon Chest needs the low water: its rule holds
/// only at the low copy of its room, and an arrival lands at the high
/// water, where a new file starts.
#[test]
fn the_dragon_chest_is_reached_only_at_the_low_water() {
    if no_names() {
        return;
    }
    let world = world(&[]);
    let at: Vec<&str> = (world.locations.iter())
        .filter(|l| l.hash == Check::WaterTemple1FDragonChest)
        .filter(|l| l.need.ever(world.places[l.place].1))
        .map(|l| world.places[l.place].0.as_str())
        .collect();
    assert!(
        !at.is_empty() && at.iter().all(|p| p.ends_with("~low")),
        "{at:?}"
    );
    let water = map::WATER_TEMPLE.get();
    let inside = (world.edges.iter()).filter(|e| {
        e.from
            .is_some_and(|f| !world.places[f].0.starts_with(water))
            && world.places[e.to].0.starts_with(water)
    });
    for e in inside {
        assert!(
            !world.places[e.to].0.contains(LEVEL),
            "{:?}",
            world.places[e.to]
        );
    }
}
