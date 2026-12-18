//! Ganon's Boss Key from a goal (`ganons-boss-key`). Every seed adds
//! [`GOAL`], false unless a goal gives the key. Once it holds and [`HELD`]
//! doesn't, Link's update asks for [`EVENT`], which grants the key with
//! its get window. See `game/goal_key.rs`.

/// The seed's event that grants the key, in the map change flow.
pub const EVENT: &[u8] = b"Rando_GoalKey\0";
/// The BoolExp that holds once the key's goal is met: its name and murmur3.
pub const GOAL: (&str, u32) = ("Rando_GanonBossKeyGoal", 0xfaaa_e7dc);
/// Ganon's Castle's boss key flag, by its murmur3.
pub const HELD: u32 = 0x2fd5_9293;
