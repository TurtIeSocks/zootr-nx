//! The Dream World section: the Hall of Fallen Foes and its Boss Rush, a
//! side area only the remake has.

use crate::settings::{self, Place, Requires, Role, Setting, SettingDef, place, schema};

use super::SHUFFLES_GROUP;

pub(crate) const DREAM_WORLD_PLACE: Place = place::rows(
    Role::Shuffles,
    SHUFFLES_GROUP,
    "Dream World",
    "The Hall of Fallen Foes and its Boss Rush, a side area only the remake has",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::requires(
            Setting::Chests,
            schema::toggle(
                Setting::BossRushChests,
                DREAM_WORLD_PLACE,
                "Boss Rush Chests",
                "With chests on, the ten chests in the Boss Rush's rest room are checks too. Logic reaches the first eight through a bed once Zelda is met and Sheik has taught the Prelude, each after its rush's monument shows. Off, each holds its Gold Rupee as always",
            ),
        ),
        settings::any_of(
            &[
                Requires::on(Setting::Pots),
                Requires::on(Setting::Crates),
                Requires::on(Setting::Grass),
            ],
            schema::toggle(
                Setting::DreamBreakables,
                DREAM_WORLD_PLACE,
                "Dream World Breakables",
                "The pots, crates and grass in the Dream World's rematch rooms are checks too, each kind while its own setting is on. Logic asks for a bed once Zelda is met and Sheik has taught the Prelude, and for the enemy beaten once outside. The rooms of the Wolfos, Lizalfos and Gerudo Thief rematches drop items, which they never do otherwise. The 12 pots before Ganondorf come only after the seed ends, and one of the Gerudo Thief's stands in a locked cell, so those 13 hold nothing the seed needs",
            ),
        ),
    ]
}
