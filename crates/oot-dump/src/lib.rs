//! The game's quests and placements, for `oot-api`'s macros and for
//! `zootr api lock`.
//!
//! They come from the player's dump ([`Dump`]), or from the committed lock
//! ([`Lock`]) on a machine with none: [`Source`] picks. The lock holds only
//! what our source uses ([`uses`]), and names in words only what our source
//! already names.

use std::collections::BTreeMap;

mod dump;
#[cfg(test)]
mod fixture;
mod lock;
mod source;
pub mod uses;

pub use dump::{Dump, TITLE, UPDATE};
pub use lock::Lock;
pub use source::{LOCK, Source, root};

/// What GameData calls a quest's saved step: this, then the quest.
pub const SAVED: &str = "Step_";

/// Each quest, by the name our code gives it ([`ident`]).
pub type Quests = BTreeMap<String, Quest>;

/// Each placement's actor, both by hash: the actor's name as [`hash`]
/// makes it.
pub type Placements = BTreeMap<u64, u64>;

/// A quest and its steps, in the game's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quest {
    /// The game's name for it, as [`hash`] makes it.
    pub name: u64,
    pub steps: Vec<Step>,
}

/// One step of a quest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// What the save holds at this step.
    pub saved: u32,
    /// The game's name for it. The lock has none for a step we don't use.
    pub name: Option<String>,
}

/// FNV-1a over the name's bytes: how our source writes a game name.
pub const fn hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    h
}

/// What our code calls the quest `name`: the game's name with no
/// underscores, which the name guard would take for the game's own.
pub fn ident(name: &str) -> String {
    name.replace('_', "")
}
