//! The Market Bazaar's keeper takes 20 rupees off the Hylian Shield once the
//! Death Mountain trail's soldier has sent Link. He says so once as Link walks
//! up, and again each time he names the slot's price. Where the slot is a
//! check it asks its shelf's price ([`super::limited`]), so he says neither.

use anyhow::{Result, ensure};
use ounce_formats::{EventKind, Flowchart, Link};

use super::{Counts, Slot, dealt};
use crate::flows::{GAME_DATA, IS_BOOL, Rewrites, param, running_on};
use crate::known::{FlowName, actor, field, flag, flow, item};

const KEEPER: &FlowName = actor::NPC_HYLIA_018_SHOP_CHILD.flow();

/// Has the keeper greet Link and name the shield's slot's price without the
/// discount, if that slot is one of the checks `counts` deals.
pub fn write(rewrites: &mut Rewrites, slots: &[Slot], counts: Counts) -> Result<()> {
    if !dealt(slots, counts).any(discounted) {
        return Ok(());
    }
    rewrites.edit(KEEPER, |flow| {
        let asks = asks(flow);
        ensure!(!asks.is_empty(), "{KEEPER} never asks if he told Link");
        (asks.into_iter()).try_for_each(|ask| flow.settle(ask, EventKind::YES))
    })?;
    rewrites.edit(flow::DISPLAY_SHOP, |shop| {
        let asks = offers(shop);
        ensure!(!asks.is_empty(), "the shop never offers the discount");
        (asks.into_iter()).try_for_each(|ask| shop.settle(ask, EventKind::NO))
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

/// The questions that lead to the price with the discount on a yes: whether
/// the soldier has sent Link, by whichever flag the seed says that with.
fn offers(shop: &Flowchart) -> Vec<u16> {
    let label = format!(":{}", field::SHIELD_SALE_TALK_01);
    let says = |kind: &EventKind| match kind {
        EventKind::Action { params, .. } => {
            param(params, field::MESSAGE_ID).is_some_and(|id| id.ends_with(&label))
        }
        _ => false,
    };
    let lines = (0u16..).zip(&shop.events).filter(|(_, e)| says(&e.kind));
    lines
        .flat_map(|(line, _)| shop.links_to(line))
        .filter_map(|link| match link {
            Link::Branch(ask, _) => Some(ask),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows;
    use crate::game::dev_dump;
    use crate::settings::ShopSlots;
    use crate::shops::slots;

    /// Whether the keeper can still bring up the discount, as Link walks up
    /// and with the price, with `count` slots of each shop as checks.
    fn tells(count: ShopSlots) -> Option<[bool; 2]> {
        let romfs = dev_dump()?;
        let slots = slots(&romfs).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites, &slots, Counts::each(count)).unwrap();
        let told = |name: &FlowName, find: fn(&Flowchart) -> Vec<u16>| {
            let vanilla = flows::load(&romfs, name).unwrap().unwrap();
            let asks = find(&vanilla);
            assert!(!asks.is_empty(), "{name}");
            let flow = rewrites.flow(name).unwrap_or(vanilla);
            asks.iter().any(|ask| !flow.links_to(*ask).is_empty())
        };
        Some([told(KEEPER, asks), told(flow::DISPLAY_SHOP, offers)])
    }

    #[test]
    fn the_discount_goes_unsaid_only_where_the_shield_s_slot_is_a_check() {
        let Some(told) = tells(ShopSlots::Eight) else {
            return;
        };
        assert_eq!(told, [false, false]);
        // The shield's is the Market Bazaar's sixth.
        assert_eq!(tells(ShopSlots::Four), Some([true, true]));
    }
}
