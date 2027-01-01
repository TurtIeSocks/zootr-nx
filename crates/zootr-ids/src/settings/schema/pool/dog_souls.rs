//! The Dog Souls section: whether the 12 dogs' souls are in the pool.

use crate::settings::{Place, Role, Setting, SettingDef, place, schema};

use super::POOL_GROUP;

pub(crate) const DOG_SOULS_PLACE: Place = place::rows(
    Role::Rules,
    POOL_GROUP,
    "Dog Souls",
    "Whether the 12 dogs' souls are in the pool. Until Link holds its soul, a dog is a grey stone statue where it would stand",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![schema::toggle(
        Setting::DogSouls,
        DOG_SOULS_PLACE,
        "Dog Souls",
        "Richard and the Market's 11 strays, each with a soul of its own. A Dog Hunt needs all 12. Without one, only Richard's matters, for his owner's reward",
    )]
}
