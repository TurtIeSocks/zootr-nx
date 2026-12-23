//! Ganon's Boss Key from a goal (`ganons-boss-key`). Every seed adds
//! [`GANONS_BOSS_KEY_DUE`](crate::saved::GANONS_BOSS_KEY_DUE), false unless a
//! goal gives the key. Once it holds and
//! [`HAS_GANONS_BOSS_KEY`](crate::saved::HAS_GANONS_BOSS_KEY) doesn't, Link's update asks for [`EVENT`], which grants the key with
//! its get window. See `game/ask.rs`.

/// The seed's event that grants the key, in the map change flow.
pub const EVENT: &[u8] = b"Rando_GoalKey\0";
