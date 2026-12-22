//! Fewer Big Poes for the Poe collector's checks. He counts 100 points a
//! Big Poe. Each sale asks whether the points are 400 (the fifth: the
//! bottle), then whether they're 900 or more (the tenth: the Gold Rupee).
//!
//! The count is the gold's. Past five, the bottle stays the fifth's and
//! the 900 question asks for the count's points. At five or fewer both
//! come at once: the 400 questions ask for the count's points, and the
//! bottle's grant goes on to the gold's.
//!
//! The game has ten Big Poes, so he never buys one after the gold. With
//! fewer to bring, the 900 question would pass every later sale. So the
//! gold's grant sets its gift's once-flag, and the question asks that flag
//! first: set, the plain sale. The gold's path completes the Poe quest as
//! in vanilla, and a sale after that adds no points.
//!
//! His English lines naming 500 points and 1,000 name the points the
//! bottle and the gold now come at.

use crate::settings::Words;
use std::sync::LazyLock;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{EventKind, Flowchart, Link, Value};
use ounce_romfs::Romfs;

use super::{LESS, Runs, case, revalue, reworded, valued};
use crate::flows::{self, IS_INT, Rewrites};
use crate::gifts::{GIFTS, Gift};
use crate::known::{Name, actor, field, flag, item};
use crate::text::Copies;

/// The game's count: the Big Poes the gold takes.
pub(crate) const ALL: i32 = 10;

/// The Big Poes the bottle takes, or fewer when the gold does.
const FIRST: i32 = 5;

/// The points the bottle comes at, and the gold.
const BOTTLE: i32 = before(FIRST);
const GOLD: i32 = before(ALL);

/// The points he has when he's sold Big Poe `n`, counted once he pays.
const fn before(n: i32) -> i32 {
    100 * (n - 1)
}

/// How many times a sale asks whether the points are [`BOTTLE`].
const BOTTLE_QUESTIONS: usize = 7;

/// The gold comes with Big Poe `n`, once, and the bottle no later.
pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites, n: i32) -> Result<()> {
    let gave = gold_flag()?;
    flows::edit(romfs, rewrites, actor::NPC_HYLIA_048_BOTTLE_SHOP, |f| {
        let gold = once(f, &gave)?;
        match n <= FIRST {
            true => both(f, gold, n),
            false => revalue(f, IS_INT, flag::GHOST_SHOP_COUPON_NUM, GOLD, before(n)),
        }
    })
}

/// His message file.
static FILE: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{}/{}",
        field::EVENT_FLOW_MSG,
        actor::NPC_HYLIA_048_BOTTLE_SHOP
    )
});

/// His lines naming the bottle's 500 points: the two at the sale that
/// reaches them, the promise and the thanks.
const BOTTLE_LINES: [&Name; 4] = [
    field::TALK_59,
    field::TALK_62,
    field::TALK_63,
    field::TALK_64,
];

/// His lines naming the gold's 1,000 points: the thanks, the turning away
/// after it, the two at the sale that reaches them, and the promise.
const GOLD_LINES: [&Name; 5] = [
    field::TALK_23,
    field::TALK_27,
    field::TALK_57,
    field::TALK_58,
    field::TALK_66,
];

/// "Sell it, and you'll finally `$verb` `$old` points!", at `$new`.
macro_rules! finally {
    ($verb:literal, $old:literal, $new:literal) => {
        &[(
            concat!(
                " Sell it, and you'll finally\n",
                $verb,
                " ",
                $old,
                " points!"
            ),
            concat!(
                " Sell it, and you'll finally\n",
                $verb,
                " ",
                $new,
                " points!"
            ),
        )]
    };
}

/// [`BOTTLE_LINES`] at `$p` points.
macro_rules! bottle {
    ($p:literal) => {
        [
            finally!("have", "500", $p),
            finally!("reach", "500", $p),
            &[("500 points", concat!($p, " points"))],
            &[("500 points", concat!($p, " points"))],
        ]
    };
}

/// [`GOLD_LINES`] at `$p` points.
macro_rules! gold {
    ($p:literal) => {
        [
            &[("1,000 points", concat!($p, " points"))],
            &[("1,000", $p)],
            finally!("reach", "1,000", $p),
            finally!("reach", "1,000", $p),
            &[("1,000 points", concat!($p, " points"))],
        ]
    };
}

/// [`BOTTLE_LINES`] by the Big Poes he wants, from one to one short of
/// [`FIRST`]: from then on the bottle keeps its 500.
const BOTTLE_AT: [[Runs; BOTTLE_LINES.len()]; FIRST as usize - 1] = [
    bottle!("100"),
    bottle!("200"),
    bottle!("300"),
    bottle!("400"),
];

/// [`GOLD_LINES`] by the Big Poes he wants, from one to one short of
/// [`ALL`].
const GOLD_AT: [[Runs; GOLD_LINES.len()]; ALL as usize - 1] = [
    gold!("100"),
    gold!("200"),
    gold!("300"),
    gold!("400"),
    gold!("500"),
    gold!("600"),
    gold!("700"),
    gold!("800"),
    gold!("900"),
];

/// His lines naming the points the bottle and the gold come at, for `n`
/// Big Poes.
pub(super) fn captions(n: i32) -> Copies<'static> {
    let at = n as usize - 1;
    let gold = GOLD_LINES.into_iter().zip(GOLD_AT[at]);
    let bottle = BOTTLE_AT
        .get(at)
        .map(|runs| BOTTLE_LINES.into_iter().zip(*runs));
    let lines: Vec<_> = gold.chain(bottle.into_iter().flatten()).collect();
    reworded(&FILE, &lines)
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
/// itself doesn't: the gold isn't dealt, yet [`once`] asks and sets it.
pub(super) fn flags(on: &Words) -> Result<Vec<String>> {
    match gold_gift()?.dealt(on) {
        true => Ok(Vec::new()),
        false => Ok(vec![gold_flag()?]),
    }
}

/// The gold comes once: its grant sets the flag `gave`, and a sale with it set
/// is a plain one. Gives back the grant.
fn once(f: &mut Flowchart, gave: &str) -> Result<u16> {
    let [golds] = valued(f, IS_INT, flag::GHOST_SHOP_COUPON_NUM, GOLD)[..] else {
        bail!("{} doesn't ask once for {GOLD} points", f.name);
    };
    let plain = case(f, golds, LESS)?;
    let gold = grant(f, actor::OBJ_RUPEE_GOLD)?;
    let after = match &f.events[gold as usize].kind {
        EventKind::SubFlow { next, .. } => *next,
        _ => None,
    };
    let sets = flows::set_true(f, gave, after)?;
    f.link(Link::Next(gold), Some(sets))?;
    let before = f.links_to(golds);
    let asks = flows::Bools::load(f)?.ask(f, flows::string(gave), plain, golds)?;
    for link in before {
        f.link(link, Some(asks))?;
    }
    Ok(gold)
}

/// Big Poe `n` gives the bottle, then goes on to the `gold` grant.
fn both(f: &mut Flowchart, gold: u16, n: i32) -> Result<()> {
    let bottles = valued(f, IS_INT, flag::GHOST_SHOP_COUPON_NUM, BOTTLE);
    ensure!(
        bottles.len() == BOTTLE_QUESTIONS,
        "{} asks for {BOTTLE} points {} times",
        f.name,
        bottles.len()
    );
    for at in bottles {
        let params = flows::params_mut(&mut f.events[at as usize].kind);
        flows::set(params, field::VALUE, Value::Int(vec![before(n)]))?;
    }
    let bottle = grant(f, item::BOTTLE)?;
    f.link(Link::Next(bottle), Some(gold))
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
    use super::super::tests::{FAKE, dealt, line, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::known::flow;
    use crate::settings::{NewGame, Setting, Settings};
    use oot_api::SubEventGhostShop;

    /// A new game whose collector's last check takes `n`, as the setting
    /// reads.
    fn takes(n: i32) -> NewGame {
        let settings = Settings::from([(Setting::BigPoeCount, n.into())]);
        NewGame::from_settings(&settings, &[]).unwrap()
    }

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
                == Some(SubEventGhostShop::Complete.name())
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
    fn ten_writes_nothing() {
        assert_eq!(takes(ALL).big_poes, None);
        assert_eq!(takes(3).big_poes, Some(3));
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::default();
        super::super::flows(&romfs, &mut rewrites, &takes(ALL)).unwrap();
        assert!(rewrites.is_empty());
    }

    #[test]
    fn the_counts_big_poe_gives_the_gold_and_the_fifth_at_latest_the_bottle() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (bottle, gold) = (item::BOTTLE.get(), actor::OBJ_RUPEE_GOLD.get());
        let items = [bottle, gold];
        let name = actor::NPC_HYLIA_048_BOTTLE_SHOP;
        for n in 1..=ALL {
            let flow = match n {
                ALL => flows::timeline(&romfs, name).unwrap(),
                _ => written(&romfs, &takes(n), name),
            };
            // The game has no Big Poe left to sell after the tenth.
            let sales = (n + 2).min(ALL) as usize;
            let mut want = vec![Vec::new(); sales];
            want[n.min(FIRST) as usize - 1].push(bottle.to_owned());
            want[n as usize - 1].push(gold.to_owned());
            let sold = sold(&flow, sales, &items);
            let given: Vec<_> = sold.iter().map(|s| s.0.clone()).collect();
            assert_eq!(given, want, "{n}");
            // The quest done, later sales add no points, but still pay.
            let points: Vec<i32> = sold.iter().map(|s| s.1).collect();
            let rises: Vec<i32> = (1..=sales as i32).map(|i| 100 * i.min(n)).collect();
            assert_eq!(points, rises, "{n}");
            assert!(sold[n as usize..].iter().all(|s| s.2), "{n}");
        }
        for (giver, other) in [
            ("Poe collector", gold),
            ("Poe collector: 1000 points", bottle),
        ] {
            for n in [1, 3] {
                let flow = dealt(&romfs, &takes(n), giver);
                let sold = sold(&flow, n as usize + 1, &[FAKE, other]);
                let given = &sold[n as usize - 1].0;
                assert_eq!(given.len(), 2, "{giver} {n}: {given:?}");
                assert!(given.contains(&FAKE.to_owned()), "{giver} {n}");
                let others = sold.iter().filter(|s| !s.0.is_empty()).count();
                assert_eq!(others, 1, "{giver} {n}");
            }
        }
        let flow = dealt(&romfs, &takes(7), "Poe collector: 1000 points");
        let given: Vec<_> = (sold(&flow, 8, &[FAKE, bottle]).into_iter())
            .map(|s| s.0)
            .collect();
        assert_eq!(given[4], [bottle]);
        assert_eq!(given[6], [FAKE]);
    }

    #[test]
    fn with_the_gold_given_900_points_sell_plainly() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gold = actor::OBJ_RUPEE_GOLD.get();
        let name = actor::NPC_HYLIA_048_BOTTLE_SHOP;
        let flow = written(&romfs, &takes(1), name);
        let points = flag::GHOST_SHOP_COUPON_NUM.get();
        let mut asked = walk(&flow);
        asked.ints.insert(points.into(), 900);
        assert_eq!(sell(&mut asked, &[gold]).0, [gold]);
        let mut given = walk(&flow);
        given.ints.insert(points.into(), 900);
        given.bools.insert(gold_flag().unwrap());
        assert_eq!(sell(&mut given, &[gold]), (Vec::new(), 1000, true));
    }

    #[test]
    fn his_english_lines_name_the_points_and_others_keep_theirs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let archives = crate::text::archives(&romfs).unwrap();
        // Big Poes wanted, the bottle's points, the gold's.
        for (n, bottle, gold) in [(3, "300", "300"), (7, "500", "700")] {
            let copies = captions(n);
            for rel in &archives {
                let said = |label: &Name| line(&romfs, rel, &copies, label.get());
                for label in BOTTLE_LINES.iter().chain(&GOLD_LINES) {
                    let [(says, tags), (was, was_tags)] = said(label);
                    assert_eq!(tags, was_tags, "{rel}: his voice and colors stay");
                    if !crate::text::is_english(rel) {
                        assert_eq!(says, was, "{rel}");
                        continue;
                    }
                    let points = match BOTTLE_LINES.contains(label) {
                        true => bottle,
                        false => gold,
                    };
                    let named = format!("{points} points");
                    assert!(was.is_empty() || says.contains(&named), "{n}: {says}");
                    assert!(!says.contains("1,000") || n == ALL, "{says}");
                }
            }
        }
    }
}
