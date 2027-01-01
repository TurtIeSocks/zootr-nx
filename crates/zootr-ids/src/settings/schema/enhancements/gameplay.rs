//! The Gameplay section: changes to what Link can do.

use crate::settings::{self, Place, Role, Setting, SettingDef, place};

use super::ENHANCEMENTS_GROUP;

pub(crate) const GAMEPLAY_PLACE: Place = place::rows(
    Role::Extras,
    ENHANCEMENTS_GROUP,
    "Gameplay",
    "Changes to what Link can do",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::number(
            Setting::BunnyHoodSpeed,
            GAMEPLAY_PLACE,
            "Bunny Hood Speed %",
            "How fast Link moves while he wears the Bunny Hood: his run, a hop out of it and the slide as he stops. 100 is his own speed, 150 half again as fast. Backflips and side hops keep theirs",
            (100, 150, 10),
            100,
        )
        .all_to(150),
        settings::toggle(
            Setting::DaySkulltulas,
            GAMEPLAY_PLACE,
            "Gold Skulltulas by Day",
            "Gold Skulltulas that only come out at night show at any hour",
        ),
        settings::toggle(
            Setting::BlueFireArrows,
            GAMEPLAY_PLACE,
            "Blue Fire Arrows",
            "Ice Arrows act like Blue Fire, making them able to melt red ice. Item placement logic will respect this option, so it might be required to use this to progress",
        ),
    ]
}
