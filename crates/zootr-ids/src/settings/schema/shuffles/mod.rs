use crate::settings::SettingDef;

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

pub(super) fn shuffle_defs() -> Vec<SettingDef> {
    let mut all = world::defs();
    all.extend(people::defs());
    all.extend(dogs::defs());
    all.extend(breakables::defs());
    all.extend(enemy_drops::defs());
    all.extend(dream_world::defs());
    all.extend(dungeons::defs());
    all
}
