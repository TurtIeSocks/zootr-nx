//! With a bag setting on, a scrub the seed doesn't deal still sells Deku
//! Sticks, Deku Nuts and their bigger bags as vanilla does, and each would
//! hand Link a bag he hasn't found (#1817). Each such sale asks for the
//! first bag, and without it the scrub sends Link off as with a full pouch.
//! A dealt scrub sells through a call of its own, which none of this meets.

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart, Value};

use super::{FLOW, NAME, ONE_TIME, TEXT};
use crate::flows::{self, Bools, Rewrites, calls, one, param, params_mut, string};
use crate::gamedata::got_flag;
use crate::known::{EntryName, ItemName, Name, entry, field, item};

/// What scrubs sell of each ammo, by the bag it asks for.
const STICKS: (&ItemName, [&ItemName; 4]) = (
    item::STICK_BAG_SMALL,
    [
        item::SHOP_DEKU_STICK,
        item::SHOP_DEKU_STICK_BUNDLE_MEDIUM,
        item::STICK_BAG_MEDIUM,
        item::STICK_BAG_LARGE,
    ],
);
const NUTS: (&ItemName, [&ItemName; 3]) = (
    item::NUT_BAG_SMALL,
    [
        item::SHOP_DEKU_NUT_BUNDLE_01,
        item::NUT_BAG_MEDIUM,
        item::NUT_BAG_LARGE,
    ],
);
/// Each kind of sale, and its param naming what it sells.
const SALES: [(&EntryName, &Name); 2] = [
    (ONE_TIME, NAME),
    (
        entry::SIMPLE_SHOP_SUB_SCRUB_BUSINESS_SEED_CONSUME,
        field::ACTOR,
    ),
];
/// What a one-time scrub says to a Link without the rupees, on the way out
/// of its shop with nothing sold.
const SHORT: &Name = field::ENEMY_SCRUB_BUSINESS_COMMON_003;
/// What a scrub says when the pouch is full.
const FULL: &Name = field::ENEMY_SCRUB_BUSINESS_COMMON_004;

/// Hold back the undealt scrubs' sales of `sticks` and `nuts` until Link
/// has their first bag.
pub fn write(rewrites: &mut Rewrites, sticks: bool, nuts: bool) -> Result<()> {
    if !sticks && !nuts {
        return Ok(());
    }
    rewrites.edit(FLOW, |flow| {
        let refusal = refusal(flow)?;
        if sticks {
            hold(flow, STICKS.0, &STICKS.1, refusal)?;
        }
        if nuts {
            hold(flow, NUTS.0, &NUTS.1, refusal)?;
        }
        Ok(())
    })
}

/// A copy of the talk that turns away a Link short of rupees, saying his
/// pouch is full. Returns the talk.
fn refusal(flow: &mut Flowchart) -> Result<u16> {
    let line = |label: &Name| format!("{}:{label}", *TEXT);
    let short = flows::talking(flow, |said| said == line(SHORT));
    let short = one(flow, short, "talks to a Link short of rupees")?;
    let talk = flow.copy(short, flow.next(short));
    let params = params_mut(&mut flow.events[talk as usize].kind);
    flows::set(params, field::MESSAGE_ID, string(&line(FULL)))?;
    Ok(talk)
}

/// Every sale of one of `goods` asks for `bag`, and goes to `refusal`
/// without it.
fn hold(flow: &mut Flowchart, bag: &ItemName, goods: &[&ItemName], refusal: u16) -> Result<()> {
    let bools = Bools::load(flow)?;
    let has: Value = string(&got_flag(bag));
    for good in goods {
        let sales = sales(flow, good);
        ensure!(!sales.is_empty(), "no scrub sells {good}");
        for sale in sales {
            // The refusal ends the talk, as the sale does.
            ensure!(flow.next(sale).is_none(), "a sale of {good} goes on");
            let into = flow.links_to(sale);
            let asked = bools.ask(flow, has.clone(), sale, refusal)?;
            flow.link_all(into, Some(asked))
                .with_context(|| format!("holding the sale of {good}"))?;
        }
    }
    Ok(())
}

/// The calls that sell `good`.
fn sales(flow: &Flowchart, good: &ItemName) -> Vec<u16> {
    let sells = |&e: &u16, key: &Name| match &flow.events[e as usize].kind {
        EventKind::SubFlow { params, .. } => param(params, key) == Some(good.get()),
        _ => false,
    };
    (SALES.iter())
        .flat_map(|(kind, key)| calls(flow, kind).into_iter().filter(|e| sells(e, key)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::GAME_DATA;
    use crate::game::dev_dump;

    /// The flow with each bag held or not.
    fn held(sticks: bool, nuts: bool) -> Option<Flowchart> {
        let romfs = dev_dump()?;
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites, sticks, nuts).unwrap();
        Some(rewrites.flow(FLOW).unwrap())
    }

    /// Whether every way into every sale of `good` asks for `bag` first.
    fn asks(flow: &Flowchart, good: &ItemName, bag: &ItemName) -> bool {
        let sales = sales(flow, good);
        assert!(!sales.is_empty(), "nothing sells {good}");
        let asked = |sale: u16| {
            let into = flow.links_to(sale);
            !into.is_empty()
                && into.iter().all(|link| {
                    let ounce_formats::Link::Branch(e, _) = *link else {
                        return false;
                    };
                    let EventKind::Switch { params, .. } = &flow.events[e as usize].kind else {
                        return false;
                    };
                    param(params, GAME_DATA) == Some(got_flag(bag).as_str())
                        && flow.case(e, EventKind::YES).unwrap() == sale
                })
        };
        sales.into_iter().all(asked)
    }

    #[test]
    fn a_bag_setting_holds_every_sale_of_its_ammo_and_bags() {
        for (sticks, nuts) in [(true, true), (true, false), (false, true)] {
            let Some(flow) = held(sticks, nuts) else {
                return;
            };
            for good in STICKS.1 {
                assert_eq!(asks(&flow, good, STICKS.0), sticks, "{good}");
            }
            for good in NUTS.1 {
                assert_eq!(asks(&flow, good, NUTS.0), nuts, "{good}");
            }
        }
    }

    /// The refusal says the pouch is full, then leaves the shop as a Link
    /// short of rupees does: nothing paid, the scrub still there.
    #[test]
    fn a_refusal_sells_nothing() {
        let Some(flow) = held(true, true) else {
            return;
        };
        let says = |label: &Name| {
            let line = format!("{}:{label}", *TEXT);
            flows::talking(&flow, |said| said == line)
        };
        let [short] = says(SHORT)[..] else {
            panic!("one talk to a Link short of rupees")
        };
        let [full] = says(FULL)[..] else {
            panic!("one refusal")
        };
        assert_eq!(flow.next(full), flow.next(short));
        let sale = sales(&flow, item::STICK_BAG_MEDIUM)[0];
        let [ounce_formats::Link::Branch(asked, _)] = flow.links_to(sale)[..] else {
            panic!("one way into the sale")
        };
        assert_eq!(flow.case(asked, EventKind::NO).unwrap(), full);
    }

    #[test]
    fn both_off_leaves_the_scrubs_alone() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites, false, false).unwrap();
        assert!(rewrites.is_empty());
    }
}
