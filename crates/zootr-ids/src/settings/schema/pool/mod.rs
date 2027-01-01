//! The Item Pool panel: the pool, abilities and bags, the souls and the
//! resource pool.

use crate::settings::{Place, SettingDef};

mod abilities;
mod boss_souls;
mod dog_souls;
mod enemy_souls;
mod items;
mod npc_souls;
mod resource_pool;
pub(crate) use abilities::ABILITIES_PLACE;
pub(crate) use boss_souls::BOSS_SOULS_PLACE;
pub(crate) use dog_souls::DOG_SOULS_PLACE;
pub(crate) use items::POOL_PLACE;
pub(crate) use resource_pool::RESOURCE_POOL_PLACE;

pub use enemy_souls::ENEMY_SOULS_PLACE;
pub use npc_souls::NPC_SOULS_PLACE;

/// What the pool holds, and what Link does or carries only once he finds it.
pub(crate) const POOL_GROUP: &str = "Item Pool";

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 7] = [
    POOL_PLACE,
    ABILITIES_PLACE,
    BOSS_SOULS_PLACE,
    NPC_SOULS_PLACE,
    ENEMY_SOULS_PLACE,
    DOG_SOULS_PLACE,
    RESOURCE_POOL_PLACE,
];

pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = items::defs();
    all.extend(abilities::defs());
    all.extend(boss_souls::defs());
    all.extend(npc_souls::defs());
    all.extend(enemy_souls::defs());
    all.extend(dog_souls::defs());
    all.extend(resource_pool::defs());
    all
}
