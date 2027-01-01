//! The entrance shuffle's settings: which doors and drops lead elsewhere.

use crate::settings::{
    self, BossEntrances, DungeonEntrances, Place, Role, Setting, SettingDef, place, schema,
};

use super::ACCESS_GROUP;

pub(crate) const ENTRANCES_PLACE: Place = place::rows(
    Role::Rules,
    ACCESS_GROUP,
    "Entrances",
    "Where doors, warps and spawns lead",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::forcing(
            schema::base(
                settings::choice(
                    Setting::ShuffleDungeonEntrances,
                    ENTRANCES_PLACE,
                    "Dungeon Entrances",
                    "Each dungeon's front door leads into another dungeon, and its way out leads back to that door. On swaps the eleven dungeons. With Ganon's Castle, its door joins them, and Ganondorf waits wherever it leads. A door keeps what it needs to open, whatever is behind it. The Deku Tree lets adult Link in, and blue warps lead where they always do at Link's own age",
                    DungeonEntrances::label,
                ),
                DungeonEntrances::Off,
            ),
            DungeonEntrances::forces,
        )
        .all_at(DungeonEntrances::OnGanon),
        settings::toggle(
            Setting::ShuffleOverworldEntrances,
            ENTRANCES_PLACE,
            "Overworld Entrances",
            "Each way between two overworld areas leads to another one, and the way back leads back. Logic follows the layout for both ages",
        ),
        settings::forcing(
            schema::base(
                settings::choice(
                    Setting::ShuffleBossEntrances,
                    ENTRANCES_PLACE,
                    "Boss Entrances",
                    "Each of the eight boss doors leads into another dungeon's boss room, and the way back leads back. Logic follows the layout: a door asks its own dungeon's route and Boss Key, whoever waits behind it. The Deku Tree opens for adult Link too, and blue warps keep Link's age",
                    BossEntrances::label,
                ),
                BossEntrances::Off,
            ),
            BossEntrances::forces,
        )
        .all_at(BossEntrances::On),
        settings::toggle(
            Setting::ShuffleInteriorEntrances,
            ENTRANCES_PLACE,
            "Interior Entrances",
            "Each house and shop door leads into another room, and the room's way out leads back out that door. A locked door keeps its lock and a shop its hours, whatever is behind it",
        ),
        settings::toggle(
            Setting::ShuffleGrottoEntrances,
            ENTRANCES_PLACE,
            "Grotto Entrances",
            "Each grotto's hole drops Link into another grotto, and its bean leaf lifts him back out of the hole he fell through. Four grottos only one age visits stay put",
        ),
        settings::toggle(
            Setting::ShuffleSpawns,
            ENTRANCES_PLACE,
            "Overworld Spawns",
            "Child Link and adult Link each start somewhere else in the overworld: where an exit, a warp song or the owl lands, never in a dungeon, and never both in one area. A new file starts at its age's spot, and Warp (N64) takes Link back to it",
        ),
        settings::toggle(
            Setting::ShuffleWarpSongs,
            ENTRANCES_PLACE,
            "Warp Songs",
            "Each warp song takes Link somewhere else in the overworld, the same spot for both ages: where an exit or another song lands, never in a dungeon, and never two songs into one area. The song's question names where it goes",
        ),
        settings::toggle(
            Setting::ShuffleOwlDrops,
            ENTRANCES_PLACE,
            "Owl Drops",
            "Kaepora Gaebora's two rides, from Death Mountain's summit and from Lake Hylia, each set child Link down somewhere else in the overworld, never in a dungeon and never two into one area",
        ),
    ]
}
