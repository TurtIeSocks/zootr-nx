//! All bowling prizes on one win. The prize talk asks the first win's
//! flag, then the second's, then the third's, and hands over one prize: the
//! Bombchus, the bomb bag, the heart piece, then a Red Rupee for good. The
//! first win's hand-over goes on to the bomb bag's, then the heart
//! piece's, which sets all three flags before the win's count. Later wins
//! find every flag set: the Red Rupee, and the hard course. The second and
//! third wins' paths, which share the bag's and heart piece's hand-overs
//! with the first's, are never taken after a first win.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use ounce_formats::{EventKind, Flowchart, Link};
use ounce_romfs::Romfs;

use super::case;
use crate::flows::{self, GAME_DATA, IS_BOOL, Rewrites};
use crate::known::{Name, flag, flow};

const FIRST: &Name = flag::MINI_GAME_BOMBCHU_BOWLING_CLEAR_FIRST_TIME;
const SECOND: &Name = flag::MINI_GAME_BOMBCHU_BOWLING_CLEAR_SECOND_TIME;
const THIRD: &Name = flag::MINI_GAME_BOMBCHU_BOWLING_CLEAR_THIRD_TIME;

/// A Bool question's cases: set, and not.
const SET: u32 = 0;
const UNSET: u32 = 1;

pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, flow::MINI_GAME_BOMBCHU_BOWLING, all_prizes)
}

/// The Bool each of `flow`'s Bool questions asks, by event.
fn questions(flow: &Flowchart) -> BTreeMap<u16, String> {
    (flows::events(flow, IS_BOOL).into_iter())
        .filter_map(|(i, p)| Some((i, flows::param(p, GAME_DATA)?.to_owned())))
        .collect()
}

/// The call event `at` runs on to, if it's a call.
fn after(flow: &Flowchart, at: u16) -> Option<Option<u16>> {
    match flow.events[at as usize].kind {
        EventKind::SubFlow { next, .. } => Some(next),
        _ => None,
    }
}

fn all_prizes(f: &mut Flowchart) -> Result<()> {
    // The prize talk's question: the first win's flag, set going on to the
    // second's, unset handing over the first prize.
    let questions = questions(f);
    let asks = |at: u16, name: &Name| questions.get(&at).is_some_and(|b| b == name.get());
    let firsts: Vec<u16> = (questions.keys().copied())
        .filter(|&q| asks(q, FIRST))
        .filter(|&q| case(f, q, SET).is_ok_and(|s| asks(s, SECOND)))
        .filter(|&q| case(f, q, UNSET).is_ok_and(|g| after(f, g).is_some()))
        .collect();
    let [first] = firsts[..] else {
        bail!("{} asks for its first prize {} times", f.name, firsts.len());
    };
    let (second, chus) = (case(f, first, SET)?, case(f, first, UNSET)?);
    let (third, bag) = (case(f, second, SET)?, case(f, second, UNSET)?);
    if !asks(third, THIRD) {
        bail!("{} doesn't ask the third win after the second", f.name);
    }
    let heart = case(f, third, UNSET)?;
    let count = after(f, chus)
        .flatten()
        .context("the first prize ends the talk")?;
    // The bomb bag's hand-overs, by the bag Link holds.
    let bags = match &f.events[bag as usize].kind {
        EventKind::Switch { cases, .. } => cases.iter().map(|c| c.1).collect(),
        _ => vec![bag],
    };
    for &given in bags.iter().chain([&heart]) {
        if after(f, given) != Some(Some(count)) {
            bail!("{} event {given} isn't a prize counting the win", f.name);
        }
    }
    let marks = flows::set_true(f, THIRD, Some(count))?;
    let marks = flows::set_true(f, SECOND, Some(marks))?;
    let marks = flows::set_true(f, FIRST, Some(marks))?;
    f.link(Link::Next(chus), Some(bag))?;
    for given in bags {
        f.link(Link::Next(given), Some(heart))?;
    }
    f.link(Link::Next(heart), Some(marks))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{FAKE, dealt, on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::known::{actor, item};
    use crate::settings::Setting;

    /// The prizes, in the order the game gives them.
    const PRIZES: [&Name; 3] = [
        item::BOMBCHU_BUNDLE_MEDIUM,
        item::BOMB_BAG_MEDIUM,
        actor::OBJ_HEART_PIECE,
    ];

    /// What each of `wins` hands over, by item, in order, with no bomb bag.
    fn prizes(flow: &Flowchart, wins: usize, items: &[&str]) -> Vec<Vec<String>> {
        prizes_holding(flow, wins, items, false)
    }

    /// What each of `wins` hands over, by item, in order, with the medium
    /// bomb bag held or not.
    fn prizes_holding(
        flow: &Flowchart,
        wins: usize,
        items: &[&str],
        bag: bool,
    ) -> Vec<Vec<String>> {
        let mut walk = Walk::new(flow);
        let held = if bag { 0 } else { 1 };
        walk.answers
            .push((flow::EVENT_QUERY_IS_EXIST_IN_POUCH.get(), held));
        (0..wins)
            .map(|_| {
                walk.ran.clear();
                walk.run(flow::MINI_GAME_BOMBCHU_BOWLING_GET_PRISE);
                let mut given: Vec<(u16, &str)> = (items.iter())
                    .flat_map(|&i| walk.given(i).into_iter().map(move |at| (at, i)))
                    .collect();
                let order = |at: u16| walk.ran.iter().position(|&e| e == at);
                given.sort_by_key(|&(at, _)| order(at));
                given.into_iter().map(|(_, i)| i.to_owned()).collect()
            })
            .collect()
    }

    fn names(names: &[&Name]) -> Vec<String> {
        names.iter().map(|n| n.get().to_owned()).collect()
    }

    #[test]
    fn the_first_win_gives_all_three_prizes_and_later_ones_the_red_rupee() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut items: Vec<&str> = PRIZES.iter().map(|p| p.get()).collect();
        items.push(actor::OBJ_RUPEE_RED.get());
        let red = names(&[actor::OBJ_RUPEE_RED]);
        let flow = written(
            &romfs,
            &on(&[Setting::BowlingAllPrizes]),
            flow::MINI_GAME_BOMBCHU_BOWLING,
        );
        assert_eq!(
            prizes(&flow, 3, &items),
            [names(&PRIZES), red.clone(), red.clone()]
        );
        let vanilla = flows::timeline(&romfs, flow::MINI_GAME_BOMBCHU_BOWLING).unwrap();
        let one_each: Vec<Vec<String>> = PRIZES.iter().map(|p| names(&[p])).collect();
        assert_eq!(prizes(&vanilla, 3, &items), one_each, "one a win");
    }

    #[test]
    fn holding_the_medium_bag_the_first_win_gives_the_large_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let large = item::BOMB_BAG_LARGE;
        let mut items: Vec<&str> = PRIZES.iter().map(|p| p.get()).collect();
        items.push(large.get());
        let flow = written(
            &romfs,
            &on(&[Setting::BowlingAllPrizes]),
            flow::MINI_GAME_BOMBCHU_BOWLING,
        );
        let [chus, _, heart] = PRIZES;
        assert_eq!(
            prizes_holding(&flow, 1, &items, true),
            [names(&[chus, large, heart])]
        );
    }

    #[test]
    fn each_prize_gift_still_finds_its_grant() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for giver in [
            "Bombchu bowling: first prize",
            "Bombchu bowling: second prize",
            "Bombchu bowling: third prize",
        ] {
            let flow = dealt(&romfs, &on(&[Setting::BowlingAllPrizes]), giver);
            assert_eq!(prizes(&flow, 1, &[FAKE]), [[FAKE]], "{giver}");
        }
    }
}
