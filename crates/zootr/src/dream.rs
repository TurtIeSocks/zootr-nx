//! The Dream World's checks (the Hall of Fallen Foes, [`crate::pickups::REMIX`]).
//! The Hall swaps Link's pouch for its own while he's inside, so the hook
//! writes each check's grant into his own pouch too ([`zootr_hook::dream`]).
//! Its flags reset every run, so each check has a saved Bool of its own,
//! set as it gives its item: from then on the hook makes it hold its
//! vanilla drop.

use std::collections::HashMap;

use oot_api::{Holds, Placement, placement};
use ounce_formats::murmur3;
use zootr_hook::dream::DreamSpec;

use crate::checks::Drop;
use crate::generate::Spot;

/// The Boss Rush rest room's ten chests, one a round, all on one spot.
pub const CHESTS: [Placement; 10] = [
    placement!(7589985979641292928),
    placement!(7234638808238324101),
    placement!(15858708076894317041),
    placement!(4529748032854378492),
    placement!(566103236844767323),
    placement!(3522439980243161940),
    placement!(7346745174625046398),
    placement!(7458365564915336038),
    placement!(2854211238375368215),
    placement!(9947351236862205040),
];

/// The saved Bool set once the check placed as `hash` gives its item.
pub fn flag(hash: u64) -> String {
    format!("Randomizer_Dream_{hash}")
}

/// Whether the holder placed as `hash` is a Dream World check.
pub fn is_check(hash: u64) -> bool {
    CHESTS.holds(hash)
}

/// [`flag`], when `hash` is a Dream World check.
pub fn flag_at(hash: u64) -> Option<String> {
    is_check(hash).then(|| flag(hash))
}

/// The once flags of the checks `drops` deals.
pub fn flags(drops: &HashMap<u64, Drop>) -> Vec<String> {
    (CHESTS.iter())
        .filter(|chest| drops.contains_key(&chest.hash))
        .map(|chest| flag(chest.hash))
        .collect()
}

/// What the hook's table holds for the dealt checks among `spots`: each
/// one's placement, once flag and vanilla drop.
pub fn table(spots: &[Spot]) -> Vec<DreamSpec<'_>> {
    (spots.iter())
        .filter(|s| is_check(s.hash))
        .map(|s| DreamSpec {
            placement: s.hash,
            flag: murmur3(flag(s.hash).as_bytes()),
            vanilla: &s.vanilla,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{self, is_chest};

    #[test]
    fn the_ten_are_every_dream_world_chest_and_each_holds_gold() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut found: Vec<_> = (checks::scan(&romfs).unwrap().into_iter())
            .filter(|c| c.file.starts_with(crate::pickups::REMIX) && is_chest(&c.holder))
            .collect();
        found.sort_by_key(|c| c.hash);
        let mut hashes = CHESTS.map(|p| p.hash);
        hashes.sort();
        assert_eq!(found.iter().map(|c| c.hash).collect::<Vec<_>>(), hashes);
        // The drop each is written with, which the hook writes back.
        let gold = crate::known::actor::T_BOX_RUPEE_GOLD.get();
        let items: Vec<&str> = found.iter().map(|c| c.item.as_str()).collect();
        assert!(items.iter().all(|&i| i == gold), "{items:?}");
    }

    #[test]
    fn only_dealt_chests_get_a_flag_and_a_row() {
        let drop = |item: &str| Drop {
            item: item.into(),
            swap: None,
        };
        let drops = HashMap::from([(CHESTS[2].hash, drop("FakeItem")), (1, drop("FakeItem"))]);
        assert_eq!(flags(&drops), [flag(CHESTS[2].hash)]);
        let spot = |hash, vanilla: &str| Spot {
            hash,
            vanilla: vanilla.into(),
            ..Default::default()
        };
        let spots = [spot(CHESTS[2].hash, "FakeGold"), spot(1, "FakeRupee")];
        let rows = table(&spots);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].placement, CHESTS[2]);
        assert_eq!(rows[0].flag, murmur3(flag(CHESTS[2].hash).as_bytes()));
        assert_eq!(rows[0].vanilla, "FakeGold");
        assert_eq!(flag_at(CHESTS[0].hash), Some(flag(CHESTS[0].hash)));
        assert_eq!(flag_at(1), None);
    }
}
