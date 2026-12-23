//! What an Archipelago room says of a seed's checks.

use serde::Serialize;

/// A room hint at one of our checks: who the item there is for.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RoomHint {
    #[serde(with = "crate::generate::u64_text")]
    #[cfg_attr(feature = "specta", specta(type = String))]
    pub hash: u64,
    /// As the receiving player's game names it.
    pub item: String,
    /// The receiving player's alias, or "you".
    pub player: String,
}
