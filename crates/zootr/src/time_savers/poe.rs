//! One Big Poe for both. The Poe collector counts 100 points a Big Poe.
//! Each sale asks whether the points are 400 (the bottle), then whether
//! they're 900 or more (the Gold Rupee). The 400 questions ask for 0, so
//! the first sale takes the bottle path, and the bottle's grant goes on to
//! the gold's, which sets the gold gift's once-flag. The 900 question,
//! which every later sale with the points for it would pass, first asks
//! that flag: set, the plain sale. The gold's path completes the Poe quest
//! as in vanilla, and a sale after that adds no points: they stay at 100.

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{EventKind, Flowchart, Link, Romfs, Value};

use super::{LESS, case, valued};
use crate::flows::{self, IS_INT, Rewrites};
use crate::gifts::{GIFTS, Gift};
use crate::known::{Name, actor, field, flag, item};

/// The points the bottle comes at, and the gold.
const BOTTLE: i32 = 400;
const GOLD: i32 = 900;

/// How many times a sale asks whether the points are [`BOTTLE`].
const BOTTLE_QUESTIONS: usize = 7;

pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let gold = gold_flag()?;
    flows::edit(romfs, rewrites, actor::NPC_HYLIA_048_BOTTLE_SHOP, |f| {
        both(f, &gold)
    })
}

/// The Gold Rupee gift: its once-flag is the one asked.
fn gold_gift() -> Result<&'static Gift> {
    (GIFTS.iter())
        .find(|g| g.flow == actor::NPC_HYLIA_048_BOTTLE_SHOP && g.item == actor::OBJ_RUPEE_GOLD)
        .context("no gift is the Poe collector's Gold Rupee")
}

/// The Gold Rupee gift's once-flag.
fn gold_flag() -> Result<String> {
    gold_gift()?
        .found()
        .context("the Poe collector's Gold Rupee has no once-flag")
}

/// The once-flag a new game with `on` adds to its save data, if the gift
/// itself doesn't: the gold isn't dealt, yet this edit asks and sets it.
pub(super) fn flags(on: &BTreeSet<String>) -> Result<Vec<String>> {
    match gold_gift()?.dealt(on) {
        true => Ok(Vec::new()),
        false => Ok(vec![gold_flag()?]),
    }
}

fn both(f: &mut Flowchart, gold_flag: &str) -> Result<()> {
    let points = flag::GHOST_SHOP_COUPON_NUM;
    let bottles = valued(f, IS_INT, points, BOTTLE);
    ensure!(
        bottles.len() == BOTTLE_QUESTIONS,
        "{} asks for {BOTTLE} points {} times",
        f.name,
        bottles.len()
    );
    for at in bottles {
        let params = flows::params_mut(&mut f.events[at as usize].kind);
        flows::set(params, field::VALUE, Value::Int(vec![0]))?;
    }
    let [golds] = valued(f, IS_INT, points, GOLD)[..] else {
        bail!("{} doesn't ask once for {GOLD} points", f.name);
    };
    let plain = case(f, golds, LESS)?;
    let bottle = grant(f, item::BOTTLE)?;
    let gold = grant(f, actor::OBJ_RUPEE_GOLD)?;
    let after = match &f.events[gold as usize].kind {
        EventKind::SubFlow { next, .. } => *next,
        _ => None,
    };
    let sets = flows::set_true(f, gold_flag, after)?;
    f.link(Link::Next(gold), Some(sets))?;
    f.link(Link::Next(bottle), Some(gold))?;
    let before = f.links_to(golds);
    let asks = flows::Bools::load(f)?.ask(f, flows::string(gold_flag), plain, golds)?;
    for link in before {
        f.link(link, Some(asks))?;
    }
    Ok(())
}

/// The one call that hands over `what`.
fn grant(f: &Flowchart, what: &Name) -> Result<u16> {
    let names = |e: &ounce_formats::Event| match &e.kind {
        EventKind::SubFlow { params, .. } => {
            flows::param(params, field::ACTOR_NAME) == Some(what.get())
        }
        _ => false,
    };
    let grants: Vec<u16> = (0u16..)
        .zip(&f.events)
        .filter(|(_, e)| names(e))
        .map(|(i, _)| i)
        .collect();
    match grants[..] {
        [at] => Ok(at),
        _ => bail!("{} hands over {what} {} times", f.name, grants.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{FAKE, dealt, on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::known::flow;
    use crate::settings::ONE_BIG_POE;

    /// A walk of `flow` that sells him a Big Poe each run.
    fn walk(flow: &Flowchart) -> Walk<'_> {
        let mut walk = Walk::new(flow);
        let bottles = flag::HAS_ANY_SELLABLE_BOTTLE_NPC_HYLIA_048;
        walk.exps.insert(bottles.get().into(), true);
        walk.exps.insert(COMPLETED.get().into(), false);
        // The Big Poe, of the three a bottle can hold.
        walk.answers.push((flow::EVENT_QUERY_TALK_CHOICE3.get(), 1));
        let poe = flow::EVENT_QUERY_IS_GHOST_SHOP_SELL_BY_BOTTLE_CONTENT;
        walk.answers.push((poe.get(), 1));
        // A wallet with room for the Gold Rupee's 200.
        let room = flow::EVENT_QUERY_CHECK_LOSE_MONEY_IF_SELL_SOME;
        walk.answers.push((room.get(), 2));
        // Back to his menu or on to another sale, the next sale is the
        // next walk's.
        walk.ends
            .extend([flow::BACKTO_CHOICE.get(), flow::SELL_INPUT_RETURN2.get()]);
        walk
    }

    /// The quest's done once a sale runs its last step.
    const COMPLETED: &Name = flag::SUB_EVENT_GHOST_SHOP_IS_COMPLETED_EXP;

    /// One sale: what it gives of `items`, the points after, and whether
    /// it pays the plain price.
    fn sell(walk: &mut Walk, items: &[&str]) -> (Vec<String>, i32, bool) {
        walk.ran.clear();
        walk.run(flow::SELL);
        let flow = walk.flow;
        let paid = (walk.ran.iter()).any(|&e| {
            matches!(&flow.events[e as usize].kind, EventKind::Action { actor, action, .. }
                if flow.actor_of(*actor).actions[*action as usize] == flow::EVENT_TRIGGER_INCREASE_RUPEE_BY_SELL.get())
        });
        let done = (walk.ran.iter()).any(|&e| {
            flows::params_of(&flow.events[e as usize].kind)
                .and_then(|p| flows::param(p, field::STEP_NAME))
                == Some("Complete")
        });
        if done {
            walk.exps.insert(COMPLETED.get().into(), true);
        }
        let given = items.iter().filter(|i| !walk.given(i).is_empty());
        let points = walk.ints.get(flag::GHOST_SHOP_COUPON_NUM.get());
        let given = given.map(|i| (*i).to_owned()).collect();
        (given, points.copied().unwrap_or_default(), paid)
    }

    /// What each of `sales` Big Poes sold gives, of `items`, and the points
    /// after.
    fn sold(flow: &Flowchart, sales: usize, items: &[&str]) -> Vec<(Vec<String>, i32, bool)> {
        let mut walk = walk(flow);
        (0..sales).map(|_| sell(&mut walk, items)).collect()
    }

    #[test]
    fn the_first_big_poe_gives_the_bottle_then_the_gold_and_later_ones_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (bottle, gold) = (item::BOTTLE.get(), actor::OBJ_RUPEE_GOLD.get());
        let items = [bottle, gold];
        let name = actor::NPC_HYLIA_048_BOTTLE_SHOP;
        let flow = written(&romfs, &on(&[ONE_BIG_POE]), name);
        let given = |sold: Vec<(Vec<String>, i32, bool)>| -> Vec<Vec<String>> {
            sold.into_iter().map(|s| s.0).collect()
        };
        let none: Vec<String> = Vec::new();
        let sales = sold(&flow, 4, &items);
        // The quest done, later sales add no points, as after vanilla's
        // tenth, but still pay.
        assert_eq!(sales.iter().map(|s| s.1).collect::<Vec<_>>(), [100; 4]);
        assert!(sales.iter().all(|s| s.2));
        let mut both = vec![vec![bottle.to_owned(), gold.to_owned()]];
        both.extend(vec![none.clone(); 3]);
        assert_eq!(given(sales), both);
        let vanilla = flows::timeline(&romfs, name).unwrap();
        let mut ten = vec![none.clone(); 10];
        ten[4] = vec![bottle.to_owned()];
        ten[9] = vec![gold.to_owned()];
        let plain = sold(&vanilla, 10, &items);
        let points: Vec<i32> = plain.iter().map(|s| s.1).collect();
        assert_eq!(points, [100, 200, 300, 400, 500, 600, 700, 800, 900, 1000]);
        assert_eq!(given(plain), ten);
        for (giver, other) in [
            ("Poe collector", gold),
            ("Poe collector: 1000 points", bottle),
        ] {
            let flow = dealt(&romfs, &on(&[ONE_BIG_POE]), giver);
            let given = given(sold(&flow, 2, &[FAKE, other]));
            assert_eq!(given[0].len(), 2, "{giver}: {given:?}");
            assert!(given[0].contains(&FAKE.to_owned()), "{giver}");
            assert!(given[1].is_empty(), "{giver}: {given:?}");
        }
    }

    #[test]
    fn with_the_gold_given_900_points_sell_plainly() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gold = actor::OBJ_RUPEE_GOLD.get();
        let name = actor::NPC_HYLIA_048_BOTTLE_SHOP;
        let flow = written(&romfs, &on(&[ONE_BIG_POE]), name);
        let points = flag::GHOST_SHOP_COUPON_NUM.get();
        let mut asked = walk(&flow);
        asked.ints.insert(points.into(), 900);
        assert_eq!(sell(&mut asked, &[gold]).0, [gold]);
        let mut given = walk(&flow);
        given.ints.insert(points.into(), 900);
        given.bools.insert(gold_flag().unwrap());
        assert_eq!(sell(&mut given, &[gold]), (Vec::new(), 1000, true));
    }
}
