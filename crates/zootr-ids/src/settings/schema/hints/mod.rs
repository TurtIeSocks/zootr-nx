//! The Hints panel: gossip stones, reward hints and item hints.

use crate::settings::{Place, SettingDef};

mod gossip_stones;
mod item_hints;
mod reward_hints;
pub(crate) use gossip_stones::GOSSIP_STONES_PLACE;
pub(crate) use item_hints::ITEM_HINTS_PLACE;
pub(crate) use reward_hints::REWARD_HINTS_PLACE;

/// Who tells Link where things are.
pub(crate) const HINTS_GROUP: &str = "Hints";

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 3] = [GOSSIP_STONES_PLACE, REWARD_HINTS_PLACE, ITEM_HINTS_PLACE];

pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = gossip_stones::defs();
    all.extend(reward_hints::defs());
    all.extend(item_hints::defs());
    all
}
