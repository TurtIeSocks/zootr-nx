//! Cows as checks: Epona's Song at each cow gives the seed's item once,
//! then milk as before.
//!
//! The game places 8 cows, each once per era's file, so 14 placements. The
//! 5 plain cows share one pack and one song event, so each gets a clone of
//! the pack naming its own event. The 3 named cows already have their own.
//! Every cow's entry asks its own GameData Bool first. Each cow also gets a
//! gold copy, which stands until it has given (`look`). How the flows
//! change lives in `flow`, the packs, rows and Bools in `write`.

use std::collections::HashMap;

use crate::checks::{self, Dropped};
use crate::known::ItemName;

mod flow;
mod look;
#[cfg(test)]
mod tests;
mod write;

pub use crate::holders::cows::*;
pub(crate) use flow::ARG_ITEM;
pub use flow::give;
pub use look::{exps, held_flags, place};
pub use write::{fields, flags, write};

/// The item the seed gives at `cow`.
fn item<'a>(drops: &'a HashMap<u64, Dropped>, cow: &Cow) -> &'a ItemName {
    checks::item_at(drops, cow.hash(), VANILLA)
}
