//! The Pro section for explosives: what else logic may count as what breaks
//! a breakable.

use crate::settings::{Place, Role, Setting, SettingDef, place, schema};

use super::PRO_GROUP;

pub(crate) const EXPLOSIVES_PLACE: Place = place::rows(
    Role::Extras,
    PRO_GROUP,
    "Explosives",
    "What else logic counts as a way to break a breakable, all off by default",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![schema::toggle(
        Setting::ExplosivesBreakables,
        EXPLOSIVES_PLACE,
        "Explosives Break Breakables",
        "Logic may count a bomb or a Bombchu as what breaks a pot, a crate, a small rock, a shrub of grass or a plant, and reach its check that way. Off, it asks for something else at those checks: a blade, the Megaton Hammer, lifting it and throwing it, a roll, or a shot. Either way the game breaks them to a blast, as it always did",
    )]
}
