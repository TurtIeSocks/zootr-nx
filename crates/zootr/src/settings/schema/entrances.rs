//! The entrance shuffle's settings: which doors and drops lead elsewhere.

use super::*;

pub(super) fn entrance_defs() -> Vec<SettingDef> {
    vec![
        forcing(
            base(
                choice(
                    Setting::ShuffleDungeonEntrances,
                    place::ENTRANCES,
                    "Dungeon Entrances",
                    "Each dungeon's front door leads into another dungeon, and its way out leads back to that door. On swaps the eleven dungeons. With Ganon's Castle, its door joins them, and Ganondorf waits wherever it leads. A door keeps what it needs to open, whatever is behind it. The Deku Tree lets adult Link in, and blue warps lead where they always do at Link's own age",
                    DungeonEntrances::label,
                ),
                DungeonEntrances::Off,
            ),
            DungeonEntrances::forces,
        ),
        experimental(toggle(
            Setting::ShuffleOverworldEntrances,
            place::ENTRANCES,
            "Overworld Entrances",
            "Each way between two overworld areas leads to another one, and the way back leads back. Logic follows the layout for both ages",
        )),
        experimental(forcing(
            base(
                choice(
                    Setting::ShuffleBossEntrances,
                    place::ENTRANCES,
                    "Boss Entrances",
                    "Each of the eight boss doors leads into another dungeon's boss room, and the way back leads back. Logic follows the layout: a door asks its own dungeon's route and Boss Key, whoever waits behind it. The Deku Tree opens for adult Link too, and blue warps keep Link's age",
                    BossEntrances::label,
                ),
                BossEntrances::Off,
            ),
            BossEntrances::forces,
        )),
        experimental(toggle(
            Setting::ShuffleInteriorEntrances,
            place::ENTRANCES,
            "Interior Entrances",
            "Each house and shop door leads into another room, and the room's way out leads back out that door. Logic doesn't follow them yet",
        )),
        experimental(toggle(
            Setting::ShuffleGrottoEntrances,
            place::ENTRANCES,
            "Grotto Entrances",
            "Each grotto's hole drops Link into another grotto, and its bean leaf lifts him back out of the hole he fell through. Four grottos only one age visits stay put",
        )),
        experimental(toggle(
            Setting::ShuffleSpawns,
            place::ENTRANCES,
            "Overworld Spawns",
            "Child Link and adult Link each start somewhere else in the overworld: where an exit, a warp song or the owl lands, never in a dungeon, and never both in one area. A new file starts at its age's spot, and Warp (N64) takes Link back to it",
        )),
        experimental(toggle(
            Setting::ShuffleWarpSongs,
            place::ENTRANCES,
            "Warp Songs",
            "Each warp song takes Link somewhere else in the overworld, the same spot for both ages: where an exit or another song lands, never in a dungeon, and never two songs into one area. The song's question names where it goes",
        )),
        experimental(toggle(
            Setting::ShuffleOwlDrops,
            place::ENTRANCES,
            "Owl Drops",
            "Kaepora Gaebora's two rides, from Death Mountain's summit and from Lake Hylia, each set child Link down somewhere else in the overworld, never in a dungeon and never two into one area",
        )),
        experimental(any_of(
            &[
                Requires::not(Setting::ShuffleDungeonEntrances, DUNGEON_ENTRANCES_OFF_PICK),
                Requires::on(Setting::ShuffleOverworldEntrances),
                Requires::not(Setting::ShuffleBossEntrances, BOSS_ENTRANCES_OFF_PICK),
                Requires::on(Setting::ShuffleInteriorEntrances),
                Requires::on(Setting::ShuffleGrottoEntrances),
            ],
            toggle(
                Setting::MixedEntrancePools,
                place::ENTRANCES,
                "Mixed Entrance Pools",
                "Every shuffled kind of entrance trades with every other, so a dungeon's door can lead into an overworld area and an area's way out into a dungeon",
            ),
        )),
        experimental(any_of(
            &[
                Requires::not(Setting::ShuffleDungeonEntrances, DUNGEON_ENTRANCES_OFF_PICK),
                Requires::on(Setting::ShuffleOverworldEntrances),
                Requires::not(Setting::ShuffleBossEntrances, BOSS_ENTRANCES_OFF_PICK),
                Requires::on(Setting::ShuffleInteriorEntrances),
                Requires::on(Setting::ShuffleGrottoEntrances),
            ],
            toggle(
                Setting::DecoupledEntrances,
                place::ENTRANCES,
                "Decoupled Entrances",
                "Each shuffled entrance leads somewhere on its own: going back the way Link came can take him somewhere else. Every arrival is still reached by one entrance",
            ),
        )),
    ]
}
