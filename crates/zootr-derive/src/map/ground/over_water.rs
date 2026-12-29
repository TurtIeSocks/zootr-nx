//! Holds [`over_water`]'s list to the game's own water.

use std::collections::BTreeSet;

use ounce_formats::par_map;
use zootr_game::placed::placed_by_map;
use zootr_logic::check_names;
use zootr_logic::holders::enemies::{Dump, Habitat, habitat};
use zootr_logic::holders::over_water;
use zootr_logic::holders::pickups::variants;

use super::*;
use crate::nav::water::float;

/// How far under an enemy its water is looked for where no floor is, in m:
/// the middle of Lake Hylia has none.
const NO_BED: f32 = 3.0;

/// Whether something with no footing at `p` would sink: there's water Link
/// swims in under it. One the game itself stands in water that never goes
/// is down there already.
fn sinks(ground: &Ground, p: [f32; 3]) -> bool {
    let any = |_: Option<&Presence>| true;
    let [x, y, z] = p;
    let deep = |o: &Over| o.deep >= float(false);
    if (ground.over(p, &any).iter()).any(|o| o.presence.is_none() && deep(o)) {
        return false;
    }
    let bed = (ground.floors(x, z).iter())
        .map(|f| f.y)
        .find(|f| *f <= y + UNDER);
    let bed = bed.unwrap_or(y - NO_BED);
    ground.over([x, bed, z], &any).iter().any(deep)
}

/// Shuffle Enemies draws walkers for the spots of its ground and air kinds.
#[test]
fn every_check_over_water_is_listed() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let dump = Dump::of(&romfs).unwrap();
    let check = |hash: u64| check_names::of(variants::check_of(hash));
    let walkable = |hash: u64| {
        let kind = dump.placed.get(&hash).and_then(|p| habitat(&p.kind));
        matches!(kind, Some(Habitat::Ground | Habitat::Air)) && check(hash).is_some()
    };
    let maps: Vec<_> = (placed_by_map(&romfs, |_| true).unwrap().into_iter())
        .map(|(map, mut placed)| {
            placed.retain(|p| p.hash.is_some_and(walkable));
            (map, placed)
        })
        .filter(|(_, placed)| !placed.is_empty())
        .collect();
    let found = par_map(&maps, |(map, placed)| {
        let ground = Ground::of(&romfs, map, None).unwrap();
        let sunk = placed.iter().filter(|p| sinks(&ground, p.pose.at));
        sunk.filter_map(|p| check(p.hash?)).collect::<Vec<_>>()
    });
    let found: BTreeSet<&str> = found.into_iter().flatten().collect();
    let listed = over_water::CHECKS.iter().filter_map(|c| check(c.hash()));
    assert_eq!(listed.collect::<BTreeSet<_>>(), found);
}
