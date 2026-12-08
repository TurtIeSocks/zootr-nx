//! How many check slots each shop deals: Shop Slots, a count for every
//! shop or a roll for each.

use super::{SHOPS, Slot};
use crate::settings::{NewGame, ShopSlots};

/// How many check slots each shop has on a seed: none with shopsanity off.
#[derive(Clone, Copy)]
pub struct Counts {
    slots: Option<ShopSlots>,
    seed: u64,
    /// Each shop's count where the settings carry it, for Random.
    parts: [Option<ShopSlots>; SHOPS.len()],
}

impl Counts {
    /// Every slot of every shop.
    pub const EVERY: Self = Self::each(ShopSlots::Eight);

    pub(super) const fn each(slots: ShopSlots) -> Self {
        Self {
            slots: Some(slots),
            seed: 0,
            parts: [None; SHOPS.len()],
        }
    }

    pub fn of(new_game: &NewGame) -> Self {
        Self {
            slots: new_game.shop_slots,
            seed: new_game.seed,
            parts: new_game.slot_parts,
        }
    }

    /// Whether `slot` sells a check.
    pub(super) fn deal(self, slot: &Slot) -> bool {
        let shop = SHOPS
            .iter()
            .position(|s| *s == slot.shop)
            .unwrap_or_default();
        let slots = match self.slots {
            Some(ShopSlots::Random) => self.parts[shop].or(self.slots),
            slots => slots,
        };
        slots.is_some_and(|n| slot.number <= n.count(shop, self.seed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::shops::{SOURCES, checks, is_holder, is_shop, slots};

    #[test]
    fn random_slots_roll_one_to_eight_for_each_shop() {
        let rolls = |seed| (0..SHOPS.len()).map(move |shop| ShopSlots::Random.count(shop, seed));
        let seen: std::collections::BTreeSet<usize> = (0..50).flat_map(rolls).collect();
        assert_eq!(seen, (1..=8).collect());
        assert!(rolls(1).eq(rolls(1)) && !rolls(1).eq(rolls(2)));
    }

    #[test]
    fn the_setting_picks_how_many_per_shop() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        assert_eq!(
            checks(
                &slots,
                Counts {
                    slots: None,
                    seed: 0,
                    parts: [None; SHOPS.len()],
                }
            )
            .len(),
            0
        );
        assert_eq!(checks(&slots, Counts::each(ShopSlots::Four)).len(), 32);
        let all = checks(&slots, Counts::EVERY);
        assert_eq!(all.len(), 64);
        assert!(all.iter().all(|c| is_shop(c) && is_holder(&c.holder)));
        assert_eq!(all.iter().filter(|c| c.item == SOURCES[0].1).count(), 1);
    }
}
