//! The Dogs section: where Richard and the Market's strays are.

use crate::settings::{self, Dogs, Place, Requires, Role, Setting, SettingDef, place, schema};

use super::SHUFFLES_GROUP;

pub(crate) const DOGS_PLACE: Place = place::rows(
    Role::Shuffles,
    SHUFFLES_GROUP,
    "Dogs",
    "Where Richard and the Market's strays are",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        schema::base(
            settings::choice(
                Setting::Dogs,
                DOGS_PLACE,
                "Dogs",
                "Where the game's 12 dogs are: Richard and the Market's 11 strays. With Within Market, each has a new spot in its streets, for child Link at night, as in the game. With Anywhere, each is somewhere in the overworld, a house, a shop or a grotto, for either Link, day and night. Greeted there, Richard runs home: from then on he is in the Market at night, for Link to bring to his owner",
                Dogs::label,
            ),
            Dogs::Vanilla,
        ),
        settings::any_of(
            &[Requires::is(Dogs::Anywhere)],
            settings::toggle(
                Setting::DogsInDungeons,
                DOGS_PLACE,
                "Dogs in Dungeons",
                "With Dogs set to Anywhere, they can be in dungeons too. No dog is in a boss's room",
            ),
        ),
    ]
}
