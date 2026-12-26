//! What each key copy sets as it's found, and the hook's credit for it.

#[cfg(any(test, feature = "fixture"))]
use zootr_hook::Credit;

use super::Bosses;
use crate::copies::Sets;
#[cfg(any(test, feature = "fixture"))]
use crate::copies::as_credits;
use crate::keys::{DUNGEONS, KeyModes, KeyPlace, boss_copy, boss_flag, ring, small_flag};
use crate::known::ItemName;
use crate::settings::KeyMode;

/// What each copy sets as it's found: with `bosses` a boss key's flag, with
/// a dungeon's keys coming as a ring that ring's counter, full (and the
/// boss key's flag where it's on the ring), with them coming one at a time
/// one more on its counter, and with `fortress` the Fortress's counter the
/// same way.
pub fn sets(bosses: Bosses, modes: &KeyModes, fortress: bool) -> Vec<(ItemName, Sets)> {
    let mut out = Vec::new();
    let small = |place: KeyPlace| {
        let (counter, keys) = (small_flag(place), place.keys() as i32);
        let sets = match (modes.mode(place), place) {
            (KeyMode::Rings, KeyPlace::Dungeon(d)) if modes.boss_on_ring(d) => Sets::Ring {
                counter,
                keys,
                boss: boss_flag(d),
            },
            (KeyMode::Rings, _) => Sets::Int(counter, keys),
            (KeyMode::Singles, _) => Sets::Add(counter, 1),
        };
        (ring(place), sets)
    };
    for d in DUNGEONS {
        if bosses.has(d) {
            out.push((boss_copy(d), Sets::Bool(boss_flag(d))));
        }
        if modes.copies() {
            out.push(small(d.into()));
        }
    }
    if fortress {
        out.push(small(KeyPlace::Fortress));
    }
    out
}

/// [`sets`] as the hook's table names it. The seed adds the map copies'
/// (`generate::write`), so only tests ask for the keys' alone.
#[cfg(any(test, feature = "fixture"))]
pub fn credits(bosses: Bosses, modes: &KeyModes, fortress: bool) -> Vec<(ItemName, Credit)> {
    as_credits(sets(bosses, modes, fortress))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::Dungeon;
    use crate::settings::{BossKeys, DungeonKeys};

    #[test]
    fn each_copy_credits_its_dungeon_s_flag_or_counter() {
        if crate::game::no_names() {
            return;
        }
        let bosses = DUNGEONS.iter().filter(|d| d.boss_key()).count();
        assert_eq!(
            credits(true.into(), &KeyModes::fixed(DungeonKeys::Start), false).len(),
            bosses
        );
        assert_eq!(
            credits(false.into(), &KeyModes::fixed(DungeonKeys::Rings), false).len(),
            DUNGEONS.len()
        );
        assert!(credits(false.into(), &KeyModes::fixed(DungeonKeys::Vanilla), false).is_empty());
        // The Fortress copy, one more on its counter, as `probe data` names it.
        let fortress = credits(false.into(), &KeyModes::fixed(DungeonKeys::Vanilla), true);
        assert_eq!(
            fortress,
            [(
                crate::keys::fortress(),
                Credit::Add(crate::saved::FORTRESS_KEYS.id(), 1)
            )]
        );
        let forest = Dungeon::ForestTemple;
        let credits = credits(true.into(), &KeyModes::fixed(DungeonKeys::Rings), false);
        let of = |name: ItemName| credits.iter().find(|(n, _)| *n == name).map(|c| c.1);
        let boss = crate::saved::HAS_FOREST_TEMPLE_BOSS_KEY.id();
        assert_eq!(of(boss_copy(forest)), Some(Credit::Bool(boss)));
        assert_eq!(
            of(ring(forest)),
            Some(Credit::Int(crate::saved::FOREST_TEMPLE_KEYS.id(), 5))
        );
        let singles = super::credits(true.into(), &KeyModes::fixed(DungeonKeys::Singles), false);
        let one = singles
            .iter()
            .find(|(n, _)| *n == ring(forest))
            .map(|c| c.1);
        assert_eq!(
            one,
            Some(Credit::Add(crate::saved::FOREST_TEMPLE_KEYS.id(), 1))
        );
    }

    /// The hook gives the keys found what a copy credits to the keys held.
    #[test]
    fn the_hook_pairs_each_place_s_held_counter_with_its_found_one() {
        use crate::saved::Saved;
        if crate::game::no_names() {
            return;
        }
        let counter = |name: String| Saved::at(ounce_formats::murmur3(name));
        let pairs =
            KeyPlace::all().map(|p| (counter(small_flag(p)), counter(crate::keys::found_flag(p))));
        assert!(pairs.eq(zootr_hook::small_keys::COUNTERS));
        let boss = counter(boss_flag(Dungeon::ForestTemple));
        assert_eq!(zootr_hook::small_keys::found(boss), None);
    }

    /// A ring with its boss key credits both, and the hook knows the flag
    /// its counter goes with.
    #[test]
    fn a_ring_with_its_boss_key_credits_both() {
        use crate::saved::Saved;
        if crate::game::no_names() {
            return;
        }
        let modes = KeyModes::fixed(DungeonKeys::Rings).with_bosses(BossKeys::Rings);
        let (sets, credits) = (
            sets(true.into(), &modes, false),
            credits(true.into(), &modes, false),
        );
        for d in DUNGEONS {
            let (counter, keys) = (small_flag(d), d.keys() as i32);
            let held = ounce_formats::murmur3(&counter);
            let boss = zootr_hook::small_keys::boss(Saved::at(held)).map(Saved::id);
            let of_ring = sets.iter().find(|(name, _)| *name == ring(d)).unwrap();
            let credit = credits.iter().find(|(name, _)| *name == ring(d)).unwrap();
            let (want, credited) = match modes.boss_on_ring(d) {
                true => {
                    assert_eq!(boss, Some(ounce_formats::murmur3(boss_flag(d))), "{d}");
                    let boss = boss_flag(d);
                    let ring = Sets::Ring {
                        counter,
                        keys,
                        boss,
                    };
                    (ring, Credit::Ring(held, keys as i16))
                }
                false => {
                    assert_eq!(boss, None, "{d}");
                    (Sets::Int(counter, keys), Credit::Int(held, keys as i16))
                }
            };
            assert_eq!((&of_ring.1, credit.1), (&want, credited), "{d}");
        }
    }

    #[test]
    fn a_mixed_seed_fills_its_ring_dungeons_counter_and_ticks_the_rest_one_a_key() {
        if crate::game::no_names() {
            return;
        }
        let modes = KeyModes::roll(DungeonKeys::Mixed, 7);
        let sets = sets(true.into(), &modes, false);
        let mixed = modes.rings().len();
        assert!(mixed > 0 && mixed < DUNGEONS.len(), "seed 7 rolls one way");
        for d in DUNGEONS {
            let counter = small_flag(d);
            let found = sets.iter().find(|(name, _)| *name == ring(d));
            let want = match modes.mode(d) {
                KeyMode::Rings => Sets::Int(counter, d.keys() as i32),
                KeyMode::Singles => Sets::Add(counter, 1),
            };
            assert_eq!(found.map(|(_, sets)| sets), Some(&want), "{d}");
        }
    }
}
