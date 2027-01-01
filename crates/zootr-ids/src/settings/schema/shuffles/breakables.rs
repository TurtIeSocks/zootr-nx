//! The Breakables section: things Link breaks, cuts or bonks that give a
//! check once.

use crate::settings::{Place, Role, Setting, SettingDef, place, schema};

use super::SHUFFLES_GROUP;

pub(crate) const BREAKABLES_PLACE: Place = place::rows(
    Role::Shuffles,
    SHUFFLES_GROUP,
    "Breakables",
    "Things Link breaks, cuts or bonks that give a check once",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        schema::toggle(
            Setting::Pots,
            BREAKABLES_PLACE,
            "Pots",
            "Each pot is a check, flying pots included. One placed with no drop of its own brings a Recovery Heart, a Deku Stick and the like to the pool. Its item stays until Link picks it up. After that the pot drops what it always did",
        ),
        schema::toggle(
            Setting::Crates,
            BREAKABLES_PLACE,
            "Crates",
            "Each wooden crate is a check. Link breaks a big one by rolling into it",
        ),
        schema::toggle(
            Setting::Rocks,
            BREAKABLES_PLACE,
            "Rocks",
            "Each small rock is a check. Link lifts and throws one to break it",
        ),
        schema::toggle(
            Setting::SmashableWalls,
            BREAKABLES_PLACE,
            "Smashable Walls",
            "Each cracked wall Link breaks with a bomb or the Megaton Hammer is a check, in Hyrule and the dungeons. Its item lies where the wall stood and shows only once it's broken. The walls the castle's fall at the end of the game features stay as they are",
        ),
        schema::toggle(
            Setting::Grass,
            BREAKABLES_PLACE,
            "Grass",
            "Each grass shrub Link can cut or lift is a check, like those outside Saria's house, the ones that grow back after a cut included",
        ),
        schema::toggle(
            Setting::TallGrass,
            BREAKABLES_PLACE,
            "Tall Grass",
            "Each tall grass shrub is a check: the bigger model of the same plant, two behind Kokiri Forest's shop, the rest at Zora's River and Lake Hylia's island",
        ),
        schema::toggle(
            Setting::FieldGrass,
            BREAKABLES_PLACE,
            "Field Grass",
            "Each grass shrub in Hyrule Field is a check: the leafy plants the game places at its Storms grotto entrance",
        ),
        schema::toggle(
            Setting::Bushes,
            BREAKABLES_PLACE,
            "Bushes",
            "Each fern and leafy plant Link can cut is a check, like those all over Kokiri Forest. A Deku Stick doesn't cut one",
        ),
        schema::toggle(
            Setting::Trees,
            BREAKABLES_PLACE,
            "Trees",
            "Each tree that shakes something loose when Link rolls into it is a check, like the one by Kakariko's entrance. Trees hiding a Gold Skulltula stay as they are",
        ),
        schema::toggle(
            Setting::Hives,
            BREAKABLES_PLACE,
            "Beehives",
            "Each of Kakariko's beehives is a check. Anything thrown or shot but a slingshot seed knocks one down",
        ),
    ]
}
