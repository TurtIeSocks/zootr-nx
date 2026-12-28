//! The Market Bazaar's keeper takes 20 rupees off the Hylian Shield once the
//! Death Mountain trail's soldier has sent Link, and says so as Link walks up.
//! Where the shield's slot is a check it asks its shelf's price
//! ([`super::limited`]), so he never brings the discount up. He says it once,
//! so he's taken to have said it already.

use anyhow::{Result, ensure};
use ounce_formats::{EventKind, Flowchart};

use super::{Counts, Slot, dealt};
use crate::flows::{GAME_DATA, IS_BOOL, Rewrites, running_on};
use crate::known::{FlowName, actor, flag, item};

const KEEPER: &FlowName = actor::NPC_HYLIA_018_SHOP_CHILD.flow();

/// Has the keeper greet Link without the discount if the shield's slot is
/// one of the checks `counts` deals.
pub fn write(rewrites: &mut Rewrites, slots: &[Slot], counts: Counts) -> Result<()> {
    if !dealt(slots, counts).any(discounted) {
        return Ok(());
    }
    rewrites.edit(KEEPER, |flow| {
        let asks = asks(flow);
        ensure!(!asks.is_empty(), "{KEEPER} never asks if he told Link");
        (asks.into_iter()).try_for_each(|ask| flow.settle(ask, EventKind::YES))
    })
}

/// Whether `slot` is the shield's in this keeper's shop.
fn discounted(slot: &Slot) -> bool {
    slot.goods == *item::SHOP_WEAPON_SHIELD_HYLIAN && slot.shop == "Market Bazaar"
}

/// The questions whether he has told Link of the discount.
fn asks(flow: &Flowchart) -> Vec<u16> {
    let told = flag::NPC_HYLIA_018_SHOP_CHILD_SHIELD_FIRST_TALK.get();
    running_on(flow, IS_BOOL, GAME_DATA, told)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows;
    use crate::game::dev_dump;
    use crate::settings::ShopSlots;
    use crate::shops::slots;

    /// Whether the keeper can still tell Link of the discount, with `count`
    /// slots of each shop as checks.
    fn tells(count: ShopSlots) -> Option<bool> {
        let romfs = dev_dump()?;
        let slots = slots(&romfs).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites, &slots, Counts::each(count)).unwrap();
        let flow = match rewrites.flow(KEEPER) {
            Ok(flow) => flow,
            Err(_) => flows::load(&romfs, KEEPER).unwrap().unwrap(),
        };
        let asks = asks(&flow);
        assert!(!asks.is_empty());
        Some(asks.iter().any(|ask| !flow.links_to(*ask).is_empty()))
    }

    #[test]
    fn the_discount_goes_unsaid_only_where_the_shield_s_slot_is_a_check() {
        let Some(told) = tells(ShopSlots::Eight) else {
            return;
        };
        assert!(!told);
        // The shield's is the Market Bazaar's sixth.
        assert_eq!(tells(ShopSlots::Four), Some(true));
    }
}
