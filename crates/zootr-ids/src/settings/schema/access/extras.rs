//! The extra entrance settings: decoupled, mixed, and locked doors.

use crate::settings::{
    self, BossEntrances, DungeonEntrances, Place, Requires, Role, Setting, SettingDef, place,
    schema,
};

use super::ACCESS_GROUP;

pub(crate) const EXTRAS_PLACE: Place = place::rows(
    Role::Rules,
    ACCESS_GROUP,
    "Extras",
    "Additional options for maximum chaos",
);

/// Each extra, in the order the panel shows them.
pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        // Its keys are items dealt anywhere, so it deals checks: a shuffle,
        // though the section it shows in is rules.
        SettingDef {
            shuffles: true,
            ..schema::toggle(
                Setting::LockOverworldDoors,
                EXTRAS_PLACE,
                "Lock Overworld Doors",
                "Shop and house doors in the overworld are locked until you find their keys. Each key is an item anywhere in the world",
            )
        },
        settings::any_of(
            &any_pool(),
            schema::toggle(
                Setting::MixedEntrancePools,
                EXTRAS_PLACE,
                "Mixed Entrance Pools",
                "Every shuffled kind of entrance trades with every other, so a dungeon's door can lead into an overworld area and an area's way out into a dungeon",
            ),
        ),
        settings::any_of(
            &any_pool(),
            schema::toggle(
                Setting::DecoupledEntrances,
                EXTRAS_PLACE,
                "Decoupled Entrances",
                "Each shuffled entrance leads somewhere on its own: going back the way Link came can take him somewhere else. Every arrival is still reached by one entrance",
            ),
        ),
    ]
}

/// Some kind of entrance is shuffled that the pools can mix.
fn any_pool() -> [Requires; 5] {
    [
        Requires::not(DungeonEntrances::Off),
        Requires::on(Setting::ShuffleOverworldEntrances),
        Requires::not(BossEntrances::Off),
        Requires::on(Setting::ShuffleInteriorEntrances),
        Requires::on(Setting::ShuffleGrottoEntrances),
    ]
}
