//! A dungeon counts its small keys twice: the ones Link holds, which a
//! door takes from, and the ones he has found. The game's own key adds to
//! both. A key copy's credit names the first, and the hook gives the
//! second the same.
//!
//! They're here and not in the seed's table: every seed has the same ones,
//! and 1.0.0's table has no room.

use crate::saved::*;

/// Each place with small keys: its held counter, then its found counter.
pub const COUNTERS: [(Saved<Int>, Saved<Int>); 9] = [
    (WELL_KEYS, WELL_KEYS_FOUND),
    (FOREST_TEMPLE_KEYS, FOREST_TEMPLE_KEYS_FOUND),
    (FIRE_TEMPLE_KEYS, FIRE_TEMPLE_KEYS_FOUND),
    (WATER_TEMPLE_KEYS, WATER_TEMPLE_KEYS_FOUND),
    (SHADOW_TEMPLE_KEYS, SHADOW_TEMPLE_KEYS_FOUND),
    (SPIRIT_TEMPLE_KEYS, SPIRIT_TEMPLE_KEYS_FOUND),
    (TRAINING_GROUND_KEYS, TRAINING_GROUND_KEYS_FOUND),
    (GANONS_CASTLE_KEYS, GANONS_CASTLE_KEYS_FOUND),
    (FORTRESS_KEYS, FORTRESS_KEYS_FOUND),
];

/// The counter of the keys found, beside `held`, the one of those held.
/// None when `held` counts something else.
pub fn found(held: Saved<Int>) -> Option<Saved<Int>> {
    (COUNTERS.iter().find(|c| c.0 == held)).map(|c| c.1)
}
