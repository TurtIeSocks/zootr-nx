//! The Logic panel: logic, the win condition and both ages.

use crate::settings::{Place, SettingDef};

mod both_ages;
mod rules;
mod win_condition;
pub(crate) use rules::LOGIC_PLACE;
pub(crate) use win_condition::WIN_CONDITION_PLACE;

pub use both_ages::BOTH_AGES_PLACE;

/// How items are placed, what beating the game takes and what either Link
/// can use.
pub(crate) const LOGIC_GROUP: &str = "Logic";

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 3] = [LOGIC_PLACE, WIN_CONDITION_PLACE, BOTH_AGES_PLACE];

pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = rules::defs();
    all.extend(win_condition::defs());
    all.extend(both_ages::defs());
    all
}
