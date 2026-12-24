//! What a grant in the opening hands over: the chest item a grid actor
//! stands for, equipped if a child carries it, and what comes with it.

use crate::bottles::FIELDS;
use crate::known::{ItemName, item, ours};
use crate::progressive;

/// Grid actors whose chest item has another name: what a new game is
/// granted, what leaves the pool and what logic counts. The upgrade lines
/// (`progressive::LINES`) name theirs too.
const DROPS: &[(&ItemName, &ItemName)] = &[
    (item::WEAPON_SWORD_KOKIRI, item::SWORD_KOKIRI),
    (item::WEAPON_SWORD_GIANT, item::SWORD_GIANT),
    (item::WEAPON_SWORD_BIGGORON, item::SWORD_BIGGORON),
    (item::WEAPON_SHIELD_DEKU, item::T_BOX_SHIELD_DEKU),
    (item::WEAPON_SHIELD_HYLIAN, item::T_BOX_SHIELD_HYLIAN),
    (item::WEAPON_SHIELD_MIRROR, item::SHIELD_MIRROR),
    (item::ARMOR_GLASS_TRUTH, item::GLASS_TRUTH),
    (item::ARMOR_ADULT_HEAVY_BOOT, item::HEAVY_BOOT),
    (item::ARMOR_ADULT_HOVER_BOOT, item::HOVER_BOOT),
    (item::ARMOR_CHILD_MASK_KEATON, item::MASK_KEATON),
    (item::ARMOR_CHILD_MASK_SKULL, item::MASK_SKULL),
    (item::ARMOR_CHILD_MASK_SPOOKY, item::MASK_SPOOKY),
    (item::ARMOR_CHILD_MASK_BUNNY, item::MASK_BUNNY),
    (item::ARMOR_CHILD_MASK_GORON, item::MASK_GORON),
    (item::ARMOR_CHILD_MASK_ZORA, item::MASK_ZORA),
    (item::ARMOR_CHILD_MASK_GERUDO, item::MASK_GERUDO),
    (item::ARMOR_CHILD_MASK_TRUTH, item::MASK_TRUTH),
    (FIELDS[0], item::BOTTLE),
    (FIELDS[1], item::BOTTLE),
    (FIELDS[2], item::BOTTLE),
    (FIELDS[3], item::BOTTLE),
    (FIELDS[4], item::BOTTLE),
];

/// Granted equipped: the sword and shield a child carries.
const EQUIPPED: [&ItemName; 2] = [item::SWORD_KOKIRI, item::T_BOX_SHIELD_DEKU];

/// Granted right after it, e.g. the Slingshot's bullet bag, which the
/// game's own pickup adds but a quiet grant doesn't.
const WITH: [(&ItemName, &ItemName); 1] = [(item::RANGE_SLING_SHOT, item::BULLET_BAG_SMALL)];

/// Each grid actor and the chest item that stands for it.
fn stand_ins() -> impl Iterator<Item = (&'static ItemName, &'static ItemName)> {
    let lines = (progressive::LINES.iter().flat_map(|l| l.iter())).map(|&(d, p)| (p, d));
    lines.chain(DROPS.iter().copied())
}

/// The chest item a grid actor stands for.
pub fn chest_item(actor: &'static ItemName) -> &'static ItemName {
    stand_ins()
        .find(|&(pouch, _)| pouch == actor)
        .map_or(actor, |(_, d)| d)
}

/// The grid actor chest item `item` stands for, if it's another name.
pub fn grid_actor(item: &ItemName) -> Option<&'static ItemName> {
    stand_ins()
        .find(|&(_, d)| d == item)
        .map(|(pouch, _)| pouch)
}

/// Gear the pool names apart from its grid cell, and that cell's actor.
/// The rest are named by [`grid_actor`].
const GEAR: [(&ItemName, &ItemName); 4] = [
    (item::OBJ_ARMOR_GORON, item::ARMOR_ADULT_GORON),
    (item::OBJ_ARMOR_ZORA, item::ARMOR_ADULT_ZORA),
    (item::OBJ_SHIELD_DEKU, item::WEAPON_SHIELD_DEKU),
    (ours::name::KOKIRI_WALLET, item::WALLET_SMALL),
];

/// The grid actor `item` gives when the pool names it otherwise.
pub fn cell_actor(item: &ItemName) -> Option<&'static ItemName> {
    let gear = GEAR.iter().find(|g| g.0 == item).map(|g| g.1);
    gear.or_else(|| grid_actor(item))
}

/// The grid actor `item` gives, or `item` when the pool names it the same.
pub fn cell_name(item: &ItemName) -> &ItemName {
    cell_actor(item).unwrap_or(item)
}

/// One grant in the opening.
#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    pub item: ItemName,
    pub num: i32,
    pub equip: bool,
}

impl Grant {
    pub(super) fn new(item: &ItemName, num: i32) -> Self {
        Self {
            item: *item,
            num,
            equip: EQUIPPED.contains(&item),
        }
    }
}

/// What giving `item` grants: the item, equipped if a child carries it,
/// then what comes with it.
pub fn granted(item: &ItemName, num: i32) -> Vec<Grant> {
    let with = WITH.iter().filter(|(a, _)| *a == item);
    let mut out = vec![Grant::new(item, num)];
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
