use crate::settings::SettingDef;

mod both_ages;
mod rules;
mod win_condition;

pub use both_ages::BOTH_AGES_PLACE;
pub(crate) use rules::LOGIC_PLACE;
pub(crate) use win_condition::WIN_CONDITION_PLACE;

/// How items are placed, what beating the game takes and what either Link
/// can use.
pub(crate) const LOGIC_GROUP: &str = "Logic";

pub(super) fn logic_defs() -> Vec<SettingDef> {
    let mut all = rules::defs();
    all.extend(win_condition::defs());
    all.extend(both_ages::defs());
    all
}
