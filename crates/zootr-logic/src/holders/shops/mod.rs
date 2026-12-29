//! The shops' shelf slots, as checks: where each stands, what it sells and
//! who keeps it. `find` reads them from the maps, `goods` says what each
//! brings to the pool, `offsets` what a keeper takes off their price, and
//! `counts` how many a new game deals. What a seed
//! writes at them is `shops`.

mod counts;
mod find;
mod goods;
mod offsets;

use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::checks::{self, Filler, ItemCheck};
use crate::known::{AreaName, ItemName, item};
use crate::per_dump::PerDump;
use crate::world::Presence;

pub use counts::Counts;
pub use find::{BOARD, MASK_SHELF, signs_of, sold_out};
pub use offsets::is_shop_param;

/// A shop check's `file`, since its slot spans several map files.
pub const FILE: &str = "Shop";
/// Each check slot's actor is this plus the slot's number.
pub const NEW: &str = "Shop_Rando_";
/// Goods that are a vanilla logic source, with the item the source gives.
/// Their slots become checks last.
pub const SOURCES: [(&ItemName, &ItemName); 1] =
    [(item::SHOP_WEAPON_SHIELD_DEKU, item::T_BOX_SHIELD_DEKU)];
/// Every shop, in spoiler order.
pub const SHOPS: [&str; crate::settings::SHOPS] = [
    "Kokiri Shop",
    "Market Bazaar",
    "Market Potion Shop",
    "Bombchu Shop",
    "Kakariko Bazaar",
    "Kakariko Potion Shop",
    "Goron Shop",
    "Zora Shop",
];

/// A shelf slot, one spot on a shop's shelf.
#[derive(Clone)]
pub struct Slot {
    pub area: AreaName,
    pub shop: &'static str,
    /// From 1, in the order slots become checks.
    pub number: usize,
    /// The vanilla goods' actor.
    pub goods: ItemName,
    /// What the slot brings to the pool as a check: its goods as the pool
    /// holds them (`goods`).
    brings: ItemName,
    /// Every placement, child maps first. The first is the check's id.
    pub placements: Vec<u64>,
    /// The placements standing only on a flag, with it.
    pub presence: HashMap<u64, Presence>,
    /// The sign under each placement that has one.
    pub signs: HashMap<u64, u64>,
    /// How far behind its goods its vanilla sign stands, in metres.
    pub sign_behind: Option<f32>,
    /// The vanilla "Sold Out" board behind each placement that has one.
    pub boarded: HashMap<u64, u64>,
    pub pos: [f32; 3],
    /// The placement's own turn, Euler X, Y, Z in radians, which the game
    /// gives its goods.
    pub rotate: Option<[f32; 3]>,
    /// From 0, across every shop, for the new actor's name.
    index: usize,
    /// The slot's entry in its keepers' goods list.
    pub goods_index: i32,
    /// The actors near the slot's shop that may keep it, each age's.
    pub keepers: Vec<String>,
    /// The flag every keeper selling the slot stands on, when they all
    /// stand on one: the slot sells only while it's set.
    pub gate: Option<Presence>,
    /// What its vanilla goods sell for in this shop: what Vanilla prices ask.
    pub vanilla: i32,
}

impl Slot {
    pub fn hash(&self) -> u64 {
        self.placements[0]
    }

    /// Its shop and number, as the spoiler says it.
    pub fn holder(&self) -> String {
        format!("{} {}", self.shop, self.number)
    }

    /// What the check adds to the pool.
    pub fn vanilla(&self) -> &ItemName {
        &self.brings
    }

    /// The new actor selling the seed's item here.
    pub fn actor(&self) -> String {
        format!("{NEW}{:02}", self.index)
    }
}

/// The slot among `slots` whose check is `hash`.
pub fn slot(slots: &[Slot], hash: u64) -> Option<&Slot> {
    slots.iter().find(|s| s.hash() == hash)
}

/// Every shelf slot outside the mask shop, by shop in `SHOPS` order, each
/// shop's in the order they become checks.
pub fn slots(romfs: &Romfs) -> Result<Vec<Slot>> {
    static KEPT: PerDump<Vec<Slot>> = PerDump::new();
    KEPT.get(romfs, || find::slots(romfs))
}

/// The first `count` slots of each shop, as checks.
pub fn checks(slots: &[Slot], counts: Counts) -> Vec<ItemCheck> {
    dealt(slots, counts)
        .map(|s| ItemCheck {
            filler: (goods::REFILL == s.vanilla()).then_some(Filler::Refills),
            ..checks::event_check(FILE.into(), &s.area, s.hash(), s.holder(), s.vanilla())
        })
        .collect()
}

/// The first `count` slots of each shop: the check slots.
pub fn dealt(slots: &[Slot], counts: Counts) -> impl Iterator<Item = &Slot> {
    slots.iter().filter(move |s| counts.deal(s))
}

pub fn is_shop(check: &ItemCheck) -> bool {
    check.file == FILE
}

/// Whether `holder` names a shop slot, like `Goron Shop 3`.
pub fn is_holder(holder: &str) -> bool {
    SHOPS.iter().any(|s| {
        holder
            .strip_prefix(s)
            .and_then(|n| n.strip_prefix(' '))
            .is_some_and(|n| n.parse::<usize>().is_ok())
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::{area, flag};

    #[test]
    fn sixty_four_slots_in_eight_shops() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        assert_eq!(slots.len(), 64);
        for shop in SHOPS {
            let numbers: Vec<_> = slots
                .iter()
                .filter(|s| s.shop == shop)
                .map(|s| s.number)
                .collect();
            assert_eq!(numbers, (1..=8).collect::<Vec<_>>(), "{shop}");
        }
        let shield = slots.iter().find(|s| s.goods == SOURCES[0].0).unwrap();
        assert_eq!((shield.shop, shield.number), ("Kokiri Shop", 8));
        assert!(slots.iter().all(|s| !s.goods.starts_with(MASK_SHELF)));
        let kokiri = slots.iter().filter(|s| s.area == area::KOKIRI_FOREST);
        assert_eq!(kokiri.map(|s| s.placements.len()).sum::<usize>(), 24);
    }

    #[test]
    fn two_vanilla_prices_are_less_than_the_goods_own() {
        let Some(romfs) = dev_dump() else { return };
        let own = |s: &Slot| crate::actors::buying_price(&romfs, &s.goods).unwrap();
        let slots = slots(&romfs).unwrap();
        let less: Vec<_> = (slots.iter())
            .filter(|s| s.vanilla != own(s))
            .map(|s| (s.holder(), own(s), s.vanilla))
            .collect();
        let want = [("Goron Shop 2", 35, 25), ("Zora Shop 3", 50, 30)];
        assert_eq!(
            less,
            want.map(|(slot, own, asks)| (slot.to_owned(), own, asks))
        );
    }

    #[test]
    fn the_bombchu_shop_alone_waits_on_its_keepers_flag() {
        let Some(romfs) = dev_dump() else { return };
        let book = crate::rules::Book::built_in().unwrap();
        let ctx = crate::rules::Ctx::for_checks();
        for slot in slots(&romfs).unwrap() {
            let flag = slot.gate.as_ref().map(|g| g.flag.as_str());
            let chu = slot.shop == "Bombchu Shop";
            let gated = chu.then(|| flag::GET_STONE_OF_FIRE_IS_COMPLETED_EXP.get());
            assert_eq!(flag, gated, "{} {}", slot.shop, slot.number);
            if let Some(flag) = flag {
                book.keeper(flag, &ctx).unwrap();
            }
        }
    }

    #[test]
    fn each_slot_placement_names_a_sign_of_its_own() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let signs: Vec<u64> = slots
            .iter()
            .flat_map(|s| s.signs.values().copied())
            .collect();
        let unique: HashSet<_> = signs.iter().collect();
        // Single goods (a heart, a shield, a bottle) stand on no sign.
        assert_eq!((signs.len(), unique.len()), (47, 47));
    }

    #[test]
    fn holders_name_a_shop_and_a_number() {
        assert!(is_holder("Goron Shop 3"));
        assert!(is_holder("Kakariko Potion Shop 8"));
        assert!(!is_holder("Goron Shop"));
        assert!(!is_holder("Business Scrub"));
    }
}
