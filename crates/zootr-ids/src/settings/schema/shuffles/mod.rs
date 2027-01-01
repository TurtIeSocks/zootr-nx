//! The Shuffles panel: the world, people, dogs, breakables, enemy drops,
//! dungeons and the Dream World.

use crate::settings::{Place, SettingDef};

mod breakables;
mod dogs;
mod dream_world;
mod dungeons;
mod enemy_drops;
mod people;
mod world;
pub(crate) use breakables::BREAKABLES_PLACE;
pub(crate) use dogs::DOGS_PLACE;
pub(crate) use dream_world::DREAM_WORLD_PLACE;
pub(crate) use dungeons::DUNGEONS_PLACE;
pub(crate) use enemy_drops::ENEMY_DROPS_PLACE;
pub(crate) use people::PEOPLE_PLACE;
pub(crate) use world::WORLD_PLACE;

/// Which places, people and things become checks, and what dungeons give.
pub(crate) const SHUFFLES_GROUP: &str = "Shuffles";

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 7] = [
    WORLD_PLACE,
    PEOPLE_PLACE,
    DOGS_PLACE,
    BREAKABLES_PLACE,
    ENEMY_DROPS_PLACE,
    DUNGEONS_PLACE,
    DREAM_WORLD_PLACE,
];

pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = world::defs();
    all.extend(people::defs());
    all.extend(dogs::defs());
    all.extend(breakables::defs());
    all.extend(enemy_drops::defs());
    all.extend(dungeons::defs());
    all.extend(dream_world::defs());
    all
}
