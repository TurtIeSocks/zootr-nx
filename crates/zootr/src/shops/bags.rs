//! With a bag setting on and shops unshuffled, buying Deku sticks or nuts
//! still works before Link has found the bag: the shop's add hands him the
//! bag itself (the vanilla first-pickup mechanic), which defeats the
//! shuffle. Seeds and arrows refuse with an "Oh, wait"-family line when
//! their bag is missing; the same refusal now covers sticks and nuts. At
//! talk start a bagless buy of one is held and routed to the game's own
//! full-pouch refusal. With Shopsanity the slot sells a check, never these
//! goods, so the gate is only for unshuffled shops.

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart};
use ounce_romfs::Romfs;

use crate::flows::{self, Bools, GAME_DATA, Rewrites, events, param, params_mut, string};
use crate::known::{Name, actor, field, flag, flow, item};

/// The query comparing a GameData String64 with its `Value`. Case 0 is equal.
const COMPARE: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_QUERY_IS_GAME_DATA_STRING64,
);
/// The goods' name under the browse cursor.
const SELECTED: &Name = flag::SHOP_SELECT_ITEM_NAME;
/// The return code for goods the shop cannot add, which sends the talk to
/// the keeper's refusal.
const CANNOT_ADD: u32 = 0xe14e923b;

/// Hold a bagless buy of the stick and nut goods: the talk asks each goods'
/// name in turn, and one it sells without its bag goes to the refusal.
pub fn write(romfs: &Romfs, rewrites: &mut Rewrites, sticks: bool, nuts: bool) -> Result<()> {
    if !sticks && !nuts {
        return Ok(());
    }
    flows::edit(romfs, rewrites, flow::DISPLAY_SHOP, move |flow| {
        gate(flow, sticks, nuts)
    })
}

/// The shop's check that the selected goods can be added, run at talk start.
fn availability(flow: &Flowchart) -> Result<u16> {
    let calls: Vec<u16> = (0u16..)
        .zip(&flow.events)
        .filter_map(|(i, e)| match &e.kind {
            EventKind::SubFlowSwitch { entry_point, .. }
                if entry_point == flow::SELECT_ITEM_CHECK_AVAILABLE =>
            {
                Some(i)
            }
            _ => None,
        })
        .collect();
    ensure!(
        calls.len() == 1,
        "the shop checks availability {} times",
        calls.len()
    );
    Ok(calls[0])
}

/// Where the availability check sends a buy that cannot be added.
fn cannot_add(flow: &Flowchart, proceed: u16) -> Option<u16> {
    match &flow.events[proceed as usize].kind {
        EventKind::SubFlowSwitch { cases, .. } => {
            cases.iter().find(|c| c.0 == CANNOT_ADD).map(|c| c.1)
        }
        _ => None,
    }
}

fn gate(flow: &mut Flowchart, sticks: bool, nuts: bool) -> Result<()> {
    let proceed = availability(flow)?;
    let into = flow.links_to(proceed);
    ensure!(!into.is_empty(), "nothing leads to the availability check");
    let reject = cannot_add(flow, proceed)
        .with_context(|| format!("the availability check {proceed} never refuses"))?;

    let bools = Bools::load(flow)?;
    let mut goods: Vec<(&str, u16)> = Vec::new();
    if sticks {
        let bag = bools.ask(
            flow,
            string(&format!("IsGet.{}", item::STICK_BAG_SMALL)),
            proceed,
            reject,
        )?;
        goods.extend([
            (item::DEKU_STICK.get(), bag),
            (actor::SHOP_DEKU_STICK_BUNDLE_MEDIUM.get(), bag),
        ]);
    }
    if nuts {
        let bag = bools.ask(
            flow,
            string(&format!("IsGet.{}", item::NUT_BAG_SMALL)),
            proceed,
            reject,
        )?;
        goods.extend([
            (actor::SHOP_DEKU_NUT_BUNDLE_01.get(), bag),
            (actor::SHOP_DEKU_NUT_BUNDLE_02.get(), bag),
        ]);
    }

    let template = (events(flow, COMPARE).into_iter())
        .find(|(_, p)| param(p, GAME_DATA) == Some(SELECTED.get()))
        .context("no compare of the selected item")?
        .0;
    let mut next = proceed;
    for (good, bag) in goods.iter().rev() {
        let mut compare = flow.events[template as usize].kind.clone();
        flows::set(params_mut(&mut compare), field::VALUE, string(good))?;
        if let EventKind::Switch { cases, .. } = &mut compare {
            *cases = vec![(0, *bag), (1, next)];
        }
        next = flow.push(compare);
    }
    for link in into {
        flow.link(link, Some(next))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use ounce_formats::Link;

    /// The compares on the way to `target`, walking back along their
    /// no-match cases, each as its event and the goods it names. A bag
    /// check reaches `target` by its yes (case 0), so the walk starts from
    /// the compares' no-match case (case 1) alone.
    fn compares_before(flow: &Flowchart, target: u16) -> Vec<(u16, String)> {
        let mut seen = Vec::new();
        let mut at: Vec<Link> = flow
            .links_to(target)
            .into_iter()
            .filter(|l| matches!(l, Link::Branch(_, 1)))
            .collect();
        while let [Link::Branch(e, 1)] = at[..] {
            let EventKind::Switch { params, .. } = &flow.events[e as usize].kind else {
                break;
            };
            if param(params, GAME_DATA) != Some(SELECTED.get()) {
                break;
            }
            let Some(good) = param(params, field::VALUE) else {
                break;
            };
            seen.push((e, good.to_owned()));
            at = flow.links_to(e);
        }
        seen.reverse();
        seen
    }

    fn goods_of(compares: &[(u16, String)]) -> Vec<String> {
        compares.iter().map(|(_, good)| good.clone()).collect()
    }

    #[test]
    fn a_bagless_stick_or_nut_sale_is_held() {
        let Some(romfs) = dev_dump() else { return };
        let vanilla = flows::load(&romfs, flow::DISPLAY_SHOP).unwrap().unwrap();
        let proceed = availability(&vanilla).unwrap();
        let reject = cannot_add(&vanilla, proceed).unwrap();

        let mut rewrites = Rewrites::default();
        write(&romfs, &mut rewrites, true, true).unwrap();
        let flow = flows::current(&romfs, &rewrites, flow::DISPLAY_SHOP).unwrap();

        // The talk no longer reaches the availability check from the
        // sold-out question; the gate walks the goods instead.
        assert!(compares_before(&vanilla, proceed).is_empty());
        let compares = compares_before(&flow, proceed);
        assert_eq!(
            goods_of(&compares),
            [
                item::DEKU_STICK.get(),
                actor::SHOP_DEKU_STICK_BUNDLE_MEDIUM.get(),
                actor::SHOP_DEKU_NUT_BUNDLE_01.get(),
                actor::SHOP_DEKU_NUT_BUNDLE_02.get(),
            ]
        );

        // The last goods' no-match case still reaches the availability check.
        let (last, _) = compares.last().unwrap();
        let EventKind::Switch { cases, .. } = &flow.events[*last as usize].kind else {
            panic!("the last compare is not a switch");
        };
        assert_eq!(cases[1].1, proceed, "the last goods' no-match case buys");

        // Each goods' match case asks its bag: the bag in hand goes on to
        // the availability check, the bagless to the refusal.
        for (compare, good) in &compares {
            let EventKind::Switch { cases, .. } = &flow.events[*compare as usize].kind else {
                panic!("{good} is not a switch");
            };
            let bag = cases[0].1;
            let EventKind::Switch { params, cases, .. } = &flow.events[bag as usize].kind else {
                panic!("{good}'s bag check is not a switch");
            };
            let is_nut = good == actor::SHOP_DEKU_NUT_BUNDLE_01.get()
                || good == actor::SHOP_DEKU_NUT_BUNDLE_02.get();
            let want = format!(
                "IsGet.{}",
                if is_nut {
                    item::NUT_BAG_SMALL
                } else {
                    item::STICK_BAG_SMALL
                }
            );
            assert_eq!(param(params, GAME_DATA), Some(want.as_str()), "{good}");
            assert_eq!(cases[0].1, proceed, "{good}: the bag in hand buys");
            assert_eq!(cases[1].1, reject, "{good}: the bagless is refused");
        }
    }

    #[test]
    fn sticks_alone_hold_only_the_stick_goods() {
        let Some(romfs) = dev_dump() else { return };
        let vanilla = flows::load(&romfs, flow::DISPLAY_SHOP).unwrap().unwrap();
        let proceed = availability(&vanilla).unwrap();

        let mut rewrites = Rewrites::default();
        write(&romfs, &mut rewrites, true, false).unwrap();
        let flow = flows::current(&romfs, &rewrites, flow::DISPLAY_SHOP).unwrap();

        let goods = goods_of(&compares_before(&flow, proceed));
        assert_eq!(
            goods,
            [
                item::DEKU_STICK.get(),
                actor::SHOP_DEKU_STICK_BUNDLE_MEDIUM.get(),
            ]
        );
        assert!(
            !goods.contains(&actor::SHOP_DEKU_NUT_BUNDLE_01.get().to_owned()),
            "the nut goods are left alone"
        );
    }

    #[test]
    fn both_off_leaves_the_talk_alone() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::default();
        write(&romfs, &mut rewrites, false, false).unwrap();
        assert!(rewrites.is_empty(), "nothing is rewritten with both off");
    }
}
