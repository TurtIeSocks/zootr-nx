//! Sales a vanilla keeper refuses, which a check slot has to make:
//!
//! - Bombs before the Goron's Ruby quest is complete, when the vanilla game
//!   hands Link his Bomb Bag. Once his bag is in, from anywhere, they sell
//!   (maintainer, 2026-11-28).
//! - A tunic to a child, who'd trip over it.
//! - Blue Fire that Link has never had.
//! - Anything bottled, without an empty bottle to put it in. A check slot's
//!   is a bottle of its own, and is given as one: poured into Link's, the
//!   bottle the seed dealt would be lost.
//!
//! The shop's flow asks by the goods' name or kind, so a slot with vanilla
//! goods sells the first three too. Vanilla bottled goods stay refills.

use anyhow::{Result, ensure};
use ounce_formats::{EventKind, Flowchart};

use super::picks::Picks;
use super::rupees::FITS;
use super::{Counts, SELECTED, Slot};
use crate::blue_warps::IS_CHILD;
use crate::flows::{
    Bools, GAME_DATA, IS_BOOL, IS_EXP, IS_STRING, Rewrites, running, running_on, string,
};
use crate::gamedata::got_flag;
use crate::known::{ActorName, EntryName, ItemName, actor, entry, field, flag, flow, item};

/// What kind of goods is under the cursor.
const KIND: (&ActorName, &EntryName) = (
    actor::NPC_EVENT_STARTER,
    entry::EVENT_QUERY_CHECK_SHOP_SELECT_ITEM_NAME,
);
/// [`KIND`]'s answer for bombs.
const BOMBS: u32 = 4;
/// [`KIND`]'s answer for anything bottled.
const BOTTLED: u32 = 5;

/// Whether Link has an empty bottle.
const ANY_EMPTY: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_QUERY_IS_ANY_BOTTLE_EMPTY,
);

/// Whether the goods' get was played before, asked first of a refill.
const HAD_GET: (&ActorName, &EntryName) = (
    actor::NPC_EVENT_STARTER,
    entry::EVENT_QUERY_HAVE_PLAYED_GET_EVENT_AT_SHOP,
);

/// Has the shop's flow sell what a check slot can be dealt. It comes before
/// [`rupees`](super::rupees), which asks its own ahead of the pouch's.
pub fn write(rewrites: &mut Rewrites, slots: &[Slot], counts: Counts) -> Result<()> {
    let picks = Picks::of(rewrites.romfs(), slots, counts)?;
    rewrites.edit(flow::DISPLAY_SHOP, |shop| {
        sell_bombs(shop)?;
        sell_bottles(shop, &picks)?;
        for tunic in [item::ARMOR_ADULT_GORON, item::ARMOR_ADULT_ZORA] {
            settle(shop, tunic, IS_CHILD, EventKind::NO)?;
        }
        settle(shop, item::BOTTLE_BLUE_FIRE, IS_BOOL, EventKind::YES)
    })
}

/// The questions whether the Ruby quest is complete, asked of bombs.
fn ruby(shop: &Flowchart) -> Vec<u16> {
    let quest = flag::GET_STONE_OF_FIRE_IS_COMPLETED_EXP.get();
    answers(shop, running(shop, KIND), BOMBS, |ask| {
        running_on(shop, IS_EXP, GAME_DATA, quest).contains(&ask)
    })
}

/// The questions `what` asked of `goods`.
fn asked_of(shop: &Flowchart, goods: &ItemName, what: (&ActorName, &EntryName)) -> Vec<u16> {
    let selected = running_on(shop, IS_STRING, GAME_DATA, SELECTED.get());
    let is_goods = running_on(shop, IS_STRING, field::VALUE, goods.get());
    let named = is_goods.into_iter().filter(|e| selected.contains(e));
    answers(shop, named, EventKind::YES, |ask| {
        running(shop, what).contains(&ask)
    })
}

/// Where `questions` go on `answer`, of the events `keep` holds for.
fn answers(
    shop: &Flowchart,
    questions: impl IntoIterator<Item = u16>,
    answer: u32,
    keep: impl Fn(u16) -> bool,
) -> Vec<u16> {
    (questions.into_iter())
        .filter_map(|q| shop.case(q, answer).ok())
        .filter(|&to| keep(to))
        .collect()
}

/// Has bombs sell to a Link with a Bomb Bag, whatever the quest says.
fn sell_bombs(shop: &mut Flowchart) -> Result<()> {
    let asks = ruby(shop);
    ensure!(!asks.is_empty(), "the shop never asks for the Ruby quest");
    let bools = Bools::load(shop)?;
    let bag = got_flag(item::BOMB_BAG_SMALL);
    for ask in asks {
        let into = shop.links_to(ask);
        let sells = shop.case(ask, EventKind::YES)?;
        let has_bag = bools.ask(shop, string(&bag), sells, ask)?;
        shop.link_all(into, Some(has_bag))?;
    }
    Ok(())
}

/// The questions of a sale that take anything bottled for a refill, each
/// with where a bottle of its own goes instead: past the question for an
/// empty bottle, and on to where bombs are bought, past the question
/// whether they fit. The pool deals no bottle Link has no room for.
fn refills(shop: &Flowchart) -> Result<Vec<(u16, u16)>> {
    let (empty, had_get) = (running(shop, ANY_EMPTY), running(shop, HAD_GET));
    let mut found = Vec::new();
    for kind in running(shop, KIND) {
        let Ok(bottled) = shop.case(kind, BOTTLED) else {
            continue;
        };
        if empty.contains(&bottled) {
            found.push((kind, shop.case(bottled, EventKind::YES)?));
        } else if had_get.contains(&bottled) {
            let fits = shop.case(kind, BOMBS)?;
            ensure!(running(shop, FITS).contains(&fits), "bombs skip the pouch");
            found.push((kind, shop.case(fits, EventKind::YES)?));
        }
    }
    ensure!(found.len() == 2, "a bottled sale asks {found:?}");
    Ok(found)
}

/// Has a check slot's bottle sell as a bottle of its own.
fn sell_bottles(shop: &mut Flowchart, picks: &Picks) -> Result<()> {
    for (kind, own) in refills(shop)? {
        let refill = shop.case(kind, BOTTLED)?;
        let which = picks.ask(shop, refill, |_, _| Ok(own))?;
        shop.reroute(kind, BOTTLED, which)?;
    }
    Ok(())
}

/// Skip the question `what` of `goods`, as if it always answered `answer`.
fn settle(
    shop: &mut Flowchart,
    goods: &ItemName,
    what: (&ActorName, &EntryName),
    answer: u32,
) -> Result<()> {
    // The tunics share theirs, which the first of them settles.
    let asks = asked_of(shop, goods, what);
    asks.into_iter()
        .try_for_each(|ask| shop.settle(ask, answer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows;
    use crate::game::dev_dump;
    use crate::settings::ShopSlots;
    use crate::shops::slots;

    /// The shop's vanilla flow, and as written with four slots a shop.
    fn before_and_after() -> Option<(Flowchart, Flowchart)> {
        let romfs = dev_dump()?;
        let vanilla = flows::load(&romfs, flow::DISPLAY_SHOP).unwrap().unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        let slots = slots(&romfs).unwrap();
        write(&mut rewrites, &slots, Counts::each(ShopSlots::Four)).unwrap();
        let flow = rewrites.flow(flow::DISPLAY_SHOP).unwrap();
        Some((vanilla, flow))
    }

    #[test]
    fn only_a_check_slots_bottle_sells_without_an_empty_one() {
        let Some((vanilla, flow)) = before_and_after() else {
            return;
        };
        for (kind, own) in refills(&vanilla).unwrap() {
            let refill = vanilla.case(kind, BOTTLED).unwrap();
            let asks = flow.case(kind, BOTTLED).unwrap();
            assert!(asks as usize >= vanilla.events.len(), "asks which slot");
            let into = |to| flow.links_to(to).len() - vanilla.links_to(to).len();
            assert_eq!(into(own), 32, "each check slot's");
            // Each keeper's last entry goes on by less and by greater.
            assert!(into(refill) > 8, "every other's");
        }
    }

    #[test]
    fn a_keeper_sells_a_child_a_tunic_and_blue_fire_he_never_had() {
        let Some((vanilla, flow)) = before_and_after() else {
            return;
        };
        for (goods, what) in [
            (item::ARMOR_ADULT_GORON, IS_CHILD),
            (item::ARMOR_ADULT_ZORA, IS_CHILD),
            (item::BOTTLE_BLUE_FIRE, IS_BOOL),
        ] {
            assert!(
                !asked_of(&vanilla, goods, what).is_empty(),
                "vanilla asks {goods}"
            );
            assert!(asked_of(&flow, goods, what).is_empty(), "{goods}");
        }
    }

    #[test]
    fn bombs_sell_by_the_bag_and_ask_for_the_ruby_only_without_one() {
        let Some((vanilla, flow)) = before_and_after() else {
            return;
        };
        let asks = ruby(&vanilla);
        assert_eq!(asks.len(), 2, "one before the sale, one of the stock");
        assert!(ruby(&flow).is_empty(), "the bag is asked for first");
        let bag = running_on(&flow, IS_BOOL, GAME_DATA, &got_flag(item::BOMB_BAG_SMALL));
        let sells: Vec<_> = (bag.iter().map(|&b| flow.case(b, EventKind::YES).unwrap())).collect();
        let vanilla_sells = asks
            .iter()
            .map(|&a| vanilla.case(a, EventKind::YES).unwrap());
        assert_eq!(sells, vanilla_sells.collect::<Vec<_>>());
        let without: Vec<_> = (bag.iter().map(|&b| flow.case(b, EventKind::NO).unwrap())).collect();
        assert_eq!(without, asks);
    }
}
