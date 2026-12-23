//! What a grant in the opening hands over: the chest item a grid actor
//! stands for, equipped if a child carries it, and what comes with it.

use crate::known::{Name, actor, field, item, ours};
use crate::progressive;

/// Grid actors whose chest item has another name: what a new game is
/// granted, what leaves the pool and what logic counts. The upgrade lines
/// (`progressive::LINES`) name theirs too.
const DROPS: &[(&Name, &Name)] = &[
    (actor::WEAPON_SWORD_KOKIRI, item::SWORD_KOKIRI),
    (actor::WEAPON_SWORD_GIANT, item::SWORD_GIANT),
    (actor::WEAPON_SWORD_BIGGORON, item::SWORD_BIGGORON),
    (actor::WEAPON_SHIELD_DEKU, actor::T_BOX_SHIELD_DEKU),
    (actor::WEAPON_SHIELD_HYLIAN, actor::T_BOX_SHIELD_HYLIAN),
    (actor::WEAPON_SHIELD_MIRROR, item::SHIELD_MIRROR),
    (actor::ARMOR_GLASS_TRUTH, item::GLASS_TRUTH),
    (actor::ARMOR_ADULT_HEAVY_BOOT, item::HEAVY_BOOT),
    (actor::ARMOR_ADULT_HOVER_BOOT, item::HOVER_BOOT),
    (actor::ARMOR_CHILD_MASK_KEATON, item::MASK_KEATON),
    (actor::ARMOR_CHILD_MASK_SKULL, item::MASK_SKULL),
    (actor::ARMOR_CHILD_MASK_SPOOKY, item::MASK_SPOOKY),
    (actor::ARMOR_CHILD_MASK_BUNNY, item::MASK_BUNNY),
    (actor::ARMOR_CHILD_MASK_GORON, item::MASK_GORON),
    (actor::ARMOR_CHILD_MASK_ZORA, item::MASK_ZORA),
    (actor::ARMOR_CHILD_MASK_GERUDO, item::MASK_GERUDO),
    (actor::ARMOR_CHILD_MASK_TRUTH, item::MASK_TRUTH),
    (field::BOTTLE_A, item::BOTTLE),
    (field::BOTTLE_B, item::BOTTLE),
    (field::BOTTLE_C, item::BOTTLE),
    (field::BOTTLE_D, item::BOTTLE),
    (field::BOTTLE_E, item::BOTTLE),
];

/// Granted equipped: the sword and shield a child carries.
const EQUIPPED: [&Name; 2] = [item::SWORD_KOKIRI, actor::T_BOX_SHIELD_DEKU];

/// Granted right after it, e.g. the Slingshot's bullet bag, which the
/// game's own pickup adds but a quiet grant doesn't.
const WITH: [(&Name, &Name); 1] = [(item::RANGE_SLING_SHOT, item::BULLET_BAG_SMALL)];

/// Each grid actor and the chest item that stands for it.
fn stand_ins() -> impl Iterator<Item = (&'static Name, &'static Name)> {
    let lines = (progressive::LINES.iter().flat_map(|l| l.iter())).map(|&(d, p)| (p, d));
    lines.chain(DROPS.iter().copied())
}

/// The chest item a grid actor stands for.
pub fn chest_item(actor: &'static Name) -> &'static Name {
    stand_ins()
        .find(|&(pouch, _)| pouch == actor)
        .map_or(actor, |(_, d)| d)
}

/// The grid actor chest item `item` stands for, if it's another name.
pub fn grid_actor(item: &str) -> Option<&'static Name> {
    stand_ins()
        .find(|&(_, d)| d == item)
        .map(|(pouch, _)| pouch)
}

/// Gear the pool names apart from its grid cell, and that cell's actor.
/// The rest are named by [`grid_actor`].
const GEAR: [(&Name, &Name); 6] = [
    (actor::OBJ_ARMOR_GORON, actor::ARMOR_ADULT_GORON),
    (actor::OBJ_ARMOR_ZORA, actor::ARMOR_ADULT_ZORA),
    (actor::OBJ_SHIELD_DEKU, actor::WEAPON_SHIELD_DEKU),
    (item::RANGE_BOW, actor::WEAPON_RANGE_BOW),
    (item::RANGE_SLING_SHOT, actor::WEAPON_RANGE_SLING_SHOT),
    (ours::name::KOKIRI_WALLET, item::WALLET_SMALL),
];

/// The grid actor `item` gives when the pool names it otherwise.
pub fn cell_actor(item: &str) -> Option<&'static Name> {
    let gear = GEAR.iter().find(|g| g.0 == item).map(|g| g.1);
    gear.or_else(|| grid_actor(item))
}

/// One grant in the opening.
#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    pub actor: String,
    pub num: i32,
    pub equip: bool,
}

impl Grant {
    pub(super) fn new(actor: &str, num: i32) -> Self {
        Self {
            actor: actor.to_owned(),
            num,
            equip: EQUIPPED.iter().any(|e| e.get() == actor),
        }
    }
}

/// What giving `actor` grants: the actor, equipped if a child carries it,
/// then what comes with it.
pub fn granted(actor: &str, num: i32) -> Vec<Grant> {
    let with = WITH.iter().filter(|(a, _)| a.get() == actor);
    let mut out = vec![Grant::new(actor, num)];
    out.extend(with.map(|(_, w)| Grant::new(w, 1)));
    out
}

#[cfg(test)]
mod tests {
    use super::super::ALWAYS;
    use super::*;
    use crate::grid;

    #[test]
    fn grid_drops_are_pouch_items_a_grant_can_give() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for h in grid::held() {
            let d = chest_item(h.actor);
            if ALWAYS.contains(&d) || crate::known::is_ours(d) {
                continue;
            }
            assert!(crate::items::get(&romfs, d).unwrap().is_some(), "{d}");
        }
    }
}
