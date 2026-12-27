//! The total each small key copy's ammo counter shows beside the count.

use anyhow::Result;

use super::{Bosses, made};
use crate::actors::Tables;
use crate::keys::KeyModes;

/// Each small key copy counts to all the keys its place has. A boss key is
/// the only one, so it has no count.
pub fn write(tables: &mut Tables, modes: &KeyModes, fortress: bool) -> Result<()> {
    (made(modes.copies(), Bosses::None, fortress).into_iter())
        .map(|(copy, _, place)| (copy, modes.total(place)))
        .filter(|(_, total)| *total > 0)
        .try_for_each(|(copy, total)| tables.count_to(&copy, total as i32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::Dungeon;
    use crate::keys::{KeyPlace, ring};
    use crate::known::field;
    use crate::settings::{DungeonKeys, FortressKeys};

    const FOREST: KeyPlace = KeyPlace::Dungeon(Dungeon::ForestTemple);
    const WATER: KeyPlace = KeyPlace::Dungeon(Dungeon::WaterTemple);

    #[test]
    fn a_key_copy_counts_to_all_its_place_has() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let singles = KeyModes::fixed(DungeonKeys::Anywhere);
        let rings = KeyModes::ringed();
        let spare = singles.with_spare(true);
        for (modes, place, total) in [
            (singles, FOREST, 5),
            (rings, FOREST, 5),
            (singles, WATER, Dungeon::WaterTemple.keys()),
            (spare, WATER, Dungeon::WaterTemple.keys() + 1),
            (
                singles.with_fortress(FortressKeys::Singles, 4, 0),
                KeyPlace::Fortress,
                4,
            ),
            (
                singles.with_fortress(FortressKeys::Singles, 1, 0),
                KeyPlace::Fortress,
                1,
            ),
            // A ring fills the counter, however few cells are jailed.
            (
                rings.with_fortress(FortressKeys::Rings, 1, 0),
                KeyPlace::Fortress,
                4,
            ),
        ] {
            let mut tables = Tables::load(&romfs).unwrap();
            for (copy, template, _) in made(true, true.into(), true) {
                tables.copy_pouch(&copy, template).unwrap();
            }
            write(&mut tables, &modes, true).unwrap();
            let row = crate::rsdb::row(&tables.pouch, &ring(place)).unwrap();
            let cap = row.get(field::FIXED_MAX_NUM.get()).unwrap();
            assert_eq!(cap.as_i32().unwrap(), total as i32, "{place:?} {modes:?}");
            assert!(row.contains_key(field::SMALL_BAG_ACTOR.get()), "{place:?}");
        }
    }
}
