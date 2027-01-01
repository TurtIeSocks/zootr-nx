//! The Enemy Kinds checklist: the kinds Shuffled enemies draw from.

use crate::settings::{self, Enemies, Kind, Place, Requires, Role, SettingDef, place, schema};

use super::{ENEMIES_GROUP, ENEMY_KINDS};

pub(crate) const ENEMY_KINDS_PLACE: Place = place::list(
    Role::Shuffles,
    ENEMIES_GROUP,
    "Enemy Kinds",
    "The kinds Shuffled enemies draw from, all on by default",
);

/// The kinds Shuffled draws, each a toggle on by default.
pub(super) fn defs() -> Vec<SettingDef> {
    let shuffled = || Requires::not(Enemies::Vanilla);
    ENEMY_KINDS
        .iter()
        .map(|&(id, label)| {
            let def = schema::toggle(id, ENEMY_KINDS_PLACE, label, ENEMY_KINDS_PLACE.about);
            schema::experimental(settings::any_of(
                &[shuffled()],
                SettingDef {
                    kind: Kind::Toggle { default: true },
                    ..def
                },
            ))
        })
        .collect()
}
