//! A dungeon counts its small keys twice: the ones Link holds, which a
//! door takes from, and the ones he has found. The game's own key adds to
//! both. A key copy's credit names the first, and the hook gives the
//! second the same.
//!
//! They're here and not in the seed's table: every seed has the same ones,
//! and 1.0.0's table has no room.

/// Each place with small keys: the murmur3 of its held counter's name, then
/// of its found counter's.
pub const COUNTERS: [(u32, u32); 9] = [
    (0x7dd7_9d10, 0x085d_f1c9), // the Bottom of the Well
    (0x9023_7092, 0x8e3c_aa01), // the Forest Temple
    (0x1df1_1487, 0x8b3e_a4e5), // the Fire Temple
    (0x877b_dcee, 0xdb94_bf89), // the Water Temple
    (0x5edd_a9e3, 0x134b_e288), // the Shadow Temple
    (0x79ee_ec8e, 0xe250_88aa), // the Spirit Temple
    (0xea97_86f5, 0xb6e1_50c9), // the Gerudo Training Ground
    (0xfbfd_2910, 0x1f25_1941), // Ganon's Castle
    (0x3a28_b6a4, 0x138e_10b3), // the Gerudo Fortress
];

/// The counter of the keys found, beside `held`, the one of those held.
/// None when `held` counts something else.
pub fn found(held: u32) -> Option<u32> {
    (COUNTERS.iter().find(|c| c.0 == held)).map(|c| c.1)
}
