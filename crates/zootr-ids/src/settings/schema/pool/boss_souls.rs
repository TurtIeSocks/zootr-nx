//! The Boss Souls section: whose souls are in the pool.

use crate::settings::{self, Place, Role, Setting, SettingDef, place};

use super::POOL_GROUP;

pub(crate) const BOSS_SOULS_PLACE: Place = place::rows(
    Role::Rules,
    POOL_GROUP,
    "Boss Souls",
    "Whose souls are in the pool. A boss isn't there to fight until Link holds its soul",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::ShuffleBossSouls,
            BOSS_SOULS_PLACE,
            "Boss Souls",
            "A dungeon's boss isn't in its room until Link holds its soul, and the eight souls are in the pool. Twinrova's covers Koume and Kotake. Off, every boss waits in its room, as in the game",
        ),
        settings::toggle(
            Setting::ShuffleGanonsSoul,
            BOSS_SOULS_PLACE,
            "Ganon's Soul",
            "Ganondorf and Ganon aren't there to fight until Link holds Ganon's soul, which is in the pool. Off, they wait for him, as in the game",
        ),
    ]
}
