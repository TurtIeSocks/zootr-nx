//! The Breakables section: things Link breaks, cuts or bonks that give a
//! check once.

use crate::settings::{self, Place, Role, Setting, SettingDef, place};

use super::SHUFFLES_GROUP;

pub(crate) const BREAKABLES_PLACE: Place = place::rows(
    Role::Shuffles,
    SHUFFLES_GROUP,
    "Breakables",
    "Things Link breaks, cuts or bonks that give a check once",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::Pots,
            BREAKABLES_PLACE,
            "Pots",
            "Each pot is a check, flying pots included. One placed with no drop of its own brings a Recovery Heart, a Deku Stick and the like to the pool. Its item stays until Link picks it up. After that the pot drops what it always did",
        ),
        settings::toggle(
            Setting::Crates,
            BREAKABLES_PLACE,
            "Crates",
            "Each wooden crate is a check. Link breaks a big one by rolling into it",
        ),
        settings::toggle(
            Setting::Rocks,
            BREAKABLES_PLACE,
            "Rocks",
            "Each small rock is a check. Link lifts and throws one to break it",
        ),
        settings::toggle(
            Setting::Grass,
            BREAKABLES_PLACE,
            "Grass",
            "Each grass shrub Link can cut or lift is a check, like those outside Saria's house",
        ),
        settings::toggle(
            Setting::Bushes,
            BREAKABLES_PLACE,
            "Bushes",
            "Each fern and leafy plant Link can cut is a check, like those all over Kokiri Forest. A Deku Stick doesn't cut one",
        ),
        settings::toggle(
            Setting::Trees,
            BREAKABLES_PLACE,
            "Trees",
            "Each tree that shakes something loose when Link rolls into it is a check, like the one by Kakariko's entrance. Trees hiding a Gold Skulltula stay as they are",
        ),
        settings::toggle(
            Setting::Hives,
            BREAKABLES_PLACE,
            "Beehives",
            "Each of Kakariko's beehives is a check. Anything thrown or shot but a slingshot seed knocks one down",
        ),
    ]
}
