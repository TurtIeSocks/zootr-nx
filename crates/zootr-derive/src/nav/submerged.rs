//! Which pickups lie under water, read against the surface the game draws
//! ([`sheets`]).

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use oot_api::Check;
use ounce_romfs::Romfs;

use zootr_edits::pickups;
use zootr_game::checks::GYAML;
use zootr_game::known::MapName;
use zootr_game::placed::Map;

use super::sheets::{self, Sheet};

/// How far under a surface a pickup has to lie to be in the water, in m.
const UNDER: f32 = 0.05;

/// Every pickup lying in the open that some water covers, at any level the
/// water is set to and in either age. Not a boss's heart: Morpha's comes
/// once the boss's water is gone.
pub fn submerged(romfs: &Romfs) -> Result<BTreeSet<Check>> {
    let mut by_map: HashMap<&MapName, Vec<Check>> = HashMap::new();
    for check in pickups::every(romfs)? {
        let lies = pickups::kind_of(&check)
            .is_some_and(|k| k.field == GYAML && *k != pickups::BOSS_HEARTS);
        if let Some(check) = Check::from_hash(check.hash).filter(|_| lies) {
            for map in check.maps() {
                by_map.entry(map).or_default().push(check);
            }
        }
    }
    let mut out = BTreeSet::new();
    for (map, checks) in by_map {
        let placed = Map::open(romfs, map)?.placements();
        for water in sheets::sheets(romfs, &placed)? {
            let lies = |c: &&Check| {
                let at = placed.iter().find(|p| p.hash == Some(c.hash()));
                at.is_some_and(|p| covers(&water, p.pose.at))
            };
            out.extend(checks.iter().filter(lies));
        }
    }
    Ok(out)
}

/// Whether `water` has `p` between its surface and its bottom.
fn covers(water: &Sheet, [x, y, z]: [f32; 3]) -> bool {
    (water.surface(x, z)).is_some_and(|top| (top - water.deep..top - UNDER).contains(&y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pickups_in_water_are_the_ones_listed() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let listed = BTreeSet::from(pickups::water::IN_WATER);
        assert_eq!(submerged(&romfs).unwrap(), listed);
    }
}
