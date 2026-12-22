//! Dampé's first dig finds the prize. Each paid dig asks his lottery what
//! the soil holds. Its heart piece outcome asks whether the piece is found:
//! found, a rupee lottery; not yet, his response, a random extra fee, then
//! the demo raising the piece, then its spawn, which sets the Bool and
//! grants. With the toggle on, while the piece isn't found, the piece's
//! outcome closes the rupee display and goes straight to that demo,
//! skipping the response and the fee. The demo needs a big hit soil, the
//! only kind that draws that outcome, so every other outcome digs its soil
//! the plain way and goes on to the spawn. Once it's found, each outcome
//! runs what it runs in the game.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use ounce_formats::{Byml, BymlMap, EventKind, Flowchart, Link};
use ounce_romfs::Romfs;

use crate::checks::{DYNAMIC, GYAML, actors, actors_mut, str_field};
use crate::flows::{self, Bools, GAME_DATA, IS_BOOL, Rewrites};
use crate::known::{Name, actor, field, flag, flow, map};

/// Dampé's flow.
const DAMPE: &Name = actor::NPC_HYLIA_DAMPE_001;
/// Set by the demo once the piece is dug up.
const FOUND: &Name = flag::GRAVE_YARD_DIGGING_HOLE_TOUR_DROP_HEART_PIECE;
/// What a dig asks of the soil Link picked.
const LOTTERY: (&Name, &Name) = (DAMPE, flow::EVENT_QUERY_MINI_GAME_DIGGING_HOLE_LOTTERY);
/// The extra fee he asks once a soil holds the piece.
const FEE: (&Name, &Name) = (
    DAMPE,
    flow::EVENT_QUERY_MINI_GAME_DIGGING_STORED_RANDOM_CHOICE3,
);
/// Dampé digging the soil Link picked.
const DIG_OUT: (&Name, &Name) = (DAMPE, flow::EVENT_MINI_GAME_DIGGING_HOLE_DIG_OUT);
/// Closing the rupee count the dig shows.
const CLOSE_RUPEES: (&Name, &Name) = (field::UI_SYSTEM_ACTOR, flow::EVENT_CLOSE_RUPEE_DISPLAY);
/// A Bool question's case: not set.
const UNSET: u32 = 1;

/// The dig soils, all one actor.
const SOIL: &Name = actor::OBJ_GRAVEYARD_DIGGING_HOLE_SOIL_A_01;
/// The soil type that can hold the piece: the three soils by the demo's
/// camera locators.
const BIG_HIT: i32 = 2;

pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, DAMPE, first_dig)
}

/// Whether event `at` asks whether the piece is found.
fn asks_found(f: &Flowchart, at: u16) -> bool {
    (flows::events(f, IS_BOOL).iter())
        .any(|(i, p)| *i == at && flows::param(p, GAME_DATA) == Some(FOUND.get()))
}

/// The one call to the flow's own dig demo raising the piece.
fn demo(f: &Flowchart) -> Result<u16> {
    let raises = |e: &EventKind| match e {
        EventKind::SubFlow {
            flowchart,
            entry_point,
            params,
            ..
        } => {
            flows::is_local(f, flowchart)
                && entry_point == flow::DIGGING_HOLE_TOUR_DEMO.get()
                && flows::param(params, field::DROP_ACTOR_NAME)
                    == Some(actor::OBJ_HEART_PIECE.get())
        }
        _ => false,
    };
    let found: Vec<u16> = (0u16..)
        .zip(&f.events)
        .filter(|(_, e)| raises(&e.kind))
        .map(|(i, _)| i)
        .collect();
    match found[..] {
        [at] => Ok(at),
        _ => bail!(
            "{} raises the piece {} times, not once",
            f.name,
            found.len()
        ),
    }
}

/// The one event closing the rupee count right before the demo `demo`.
fn closing(f: &Flowchart, demo: u16) -> Result<u16> {
    let closes = flows::running(f, CLOSE_RUPEES);
    let found: Vec<u16> = (f.links_to(demo).into_iter())
        .filter_map(|l| match l {
            Link::Next(e) if closes.contains(&e) => Some(e),
            _ => None,
        })
        .collect();
    match found[..] {
        [at] => Ok(at),
        _ => bail!(
            "{} closes the rupee count before the piece {} times, not once",
            f.name,
            found.len()
        ),
    }
}

/// The cases of question `at`.
fn cases(f: &Flowchart, at: u16) -> Result<Vec<(u32, u16)>> {
    match &f.events[at as usize].kind {
        EventKind::Switch { cases, .. } => Ok(cases.clone()),
        _ => bail!("{} event {at} isn't a question", f.name),
    }
}

/// The paid dig's lottery, the one whose outcomes ask whether the piece
/// is found. The other, for a soil Link comes back to, only asks the fee.
fn paid(f: &Flowchart) -> Result<u16> {
    let asks = |at: u16| cases(f, at).is_ok_and(|c| c.iter().any(|c| asks_found(f, c.1)));
    let found: Vec<u16> = (flows::running(f, LOTTERY).into_iter())
        .filter(|&at| asks(at))
        .collect();
    match found[..] {
        [at] => Ok(at),
        _ => bail!(
            "{} has {} lotteries asking whether the piece is found, not one",
            f.name,
            found.len()
        ),
    }
}

/// The case of question `at` taken when the piece isn't found, by index.
fn unset_case(f: &Flowchart, at: u16) -> Result<(usize, u16)> {
    match &f.events[at as usize].kind {
        EventKind::Switch { cases, .. } => (cases.iter().enumerate())
            .find(|(_, c)| c.0 == UNSET)
            .map(|(n, c)| (n, c.1))
            .with_context(|| format!("{} event {at} has no unset case", f.name)),
        _ => bail!("{} event {at} isn't a question", f.name),
    }
}

/// Push a copy of event `e`, an action, running `next` after it.
fn copy(f: &mut Flowchart, e: u16, next: Option<u16>) -> Result<u16> {
    let mut kind = f.events[e as usize].kind.clone();
    match &mut kind {
        EventKind::Action { next: to, .. } => *to = next,
        _ => bail!("{} event {e} isn't an action", f.name),
    }
    Ok(f.push(kind))
}

/// Push the dig of a soil that isn't a big hit, raising the piece where it
/// lies: a copy of the plain dig at event `from`, its steps up to its first
/// question, then a copy of `close` closing the rupee count, then `spawn`.
/// Returns its first step.
fn dig_here(f: &mut Flowchart, from: u16, close: u16, spawn: Option<u16>) -> Result<u16> {
    let mut steps = Vec::new();
    let mut at = Some(from);
    while let Some(e) = at
        && let EventKind::Action { next, .. } = &f.events[e as usize].kind
    {
        steps.push(e);
        at = *next;
    }
    let mut next = copy(f, close, spawn)?;
    for e in steps.into_iter().rev() {
        next = copy(f, e, Some(next))?;
    }
    Ok(next)
}

fn first_dig(f: &mut Flowchart) -> Result<()> {
    let lottery = paid(f)?;
    let demo = demo(f)?;
    let into = closing(f, demo)?;
    let cases = cases(f, lottery)?;
    // The demo warps Link to anchors only the big hit soils link, and the
    // game crashes when the soil he picked has none. Only a big hit soil
    // draws the piece's outcome, so every other outcome digs where it lies
    // and goes on to the demo's spawn of the piece.
    let spawn = match &f.events[demo as usize].kind {
        EventKind::SubFlow { next, .. } => *next,
        _ => bail!("{} event {demo} isn't a call", f.name),
    };
    let digs = flows::running(f, DIG_OUT);
    let plain = (cases.iter().map(|c| c.1))
        .find(|to| digs.contains(to))
        .with_context(|| format!("{}'s lottery has no plain dig", f.name))?;
    let here = dig_here(f, plain, into, spawn)?;
    // The heart piece's outcome: not found yet, the response and the fee,
    // then the demo.
    let fees = flows::running(f, FEE);
    let heart: Vec<u16> = (cases.iter().map(|c| c.1))
        .filter(|&to| asks_found(f, to))
        .filter(|&to| {
            unset_case(f, to).is_ok_and(|(_, no)| {
                let reached = flows::reachable_from(f, Some(no));
                reached.contains(&demo) && fees.iter().any(|e| reached.contains(e))
            })
        })
        .collect();
    if heart.len() != 1 {
        bail!(
            "{}'s lottery has {} heart piece outcomes asking the fee, not one",
            f.name,
            heart.len()
        );
    }
    let bools = Bools::load(f)?;
    let mut asked: BTreeMap<u16, u16> = BTreeMap::new();
    for (n, (_, to)) in cases.into_iter().enumerate() {
        // The piece's outcome, a big hit soil's, already asks whether the
        // piece is found: not yet goes to the demo.
        if asks_found(f, to) {
            let (case, _) = unset_case(f, to)?;
            f.link(Link::Branch(to, case), Some(into))?;
            continue;
        }
        let ask = match asked.get(&to) {
            Some(&ask) => ask,
            None => {
                let ask = bools.ask(f, flows::string(FOUND.get()), to, here)?;
                asked.insert(to, ask);
                ask
            }
        };
        f.link(Link::Branch(lottery, n), Some(ask))?;
    }
    Ok(())
}

/// The Banc file the dig soils lie in.
fn soils_file() -> String {
    format!(
        "Banc/{}/{}_Static.bcett.byml.zs",
        flag::GRAVEYARD,
        map::GRAVEYARD_CHILD
    )
}

/// The fallback, should a plain soil frame the piece's rise badly: every
/// dig soil in Banc file `rel` gets the big hit soil type, as the three by
/// the demo's camera locators have. Returns how many changed. Off until a
/// live test picks it over the rewire alone. Not safe alone: a soil it
/// changes still links none of the anchors the demo warps Link to.
#[allow(dead_code)]
pub(crate) fn big_hit_soils(rel: &str, root: &mut Byml) -> Result<usize> {
    if rel != soils_file() {
        return Ok(0);
    }
    let soil = |a: &Byml| str_field(a, GYAML) == Some(SOIL.get());
    let kind = |a: &Byml| {
        let dynamic = a.as_map().ok()?.get(DYNAMIC)?;
        dynamic.as_map().ok()?.get(field::SOIL_TYPE.get()).cloned()
    };
    let big = (actors(root)?.iter())
        .filter(|a| soil(a))
        .filter_map(kind)
        .find(|t| t.as_int::<i32>().ok() == Some(BIG_HIT))
        .with_context(|| format!("no big hit soil in {rel}"))?;
    let mut changed = 0;
    for a in actors_mut(root)?.iter_mut().filter(|a| soil(a)) {
        if kind(a).as_ref() == Some(&big) {
            continue;
        }
        let placement = a.as_mut_map()?;
        if placement.get(DYNAMIC).is_none() {
            placement.insert(DYNAMIC.into(), Byml::Map(BymlMap::default()));
        }
        let dynamic = placement.get_mut(DYNAMIC).context("no Dynamic")?;
        (dynamic.as_mut_map()?).insert(field::SOIL_TYPE.get().into(), big.clone());
        changed += 1;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use ounce_formats::BymlDoc;

    use super::super::tests::{FAKE, dealt, on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::settings::Setting;

    const GIVER: &str = "Dampe's dig";

    /// The lottery's outcomes, as the game's flow has them.
    fn outcomes(f: &Flowchart) -> Vec<u32> {
        let lottery = paid(f).unwrap();
        cases(f, lottery).unwrap().iter().map(|c| c.0).collect()
    }

    /// A paid dig drawing `outcome`, with the piece `found` or not.
    fn dig(f: &Flowchart, outcome: u32, found: bool) -> Walk<'_> {
        let mut walk = Walk::new(f);
        let tour = flag::GRAVE_YARD_DIGGING_HOLE_TOUR_START.get();
        walk.bools.insert(tour.into());
        if found {
            walk.bools.insert(FOUND.get().into());
        }
        // A fresh soil, not one he answered before.
        let back = flow::EVENT_QUERY_MINI_GAME_DIGGING_HOLE_CHECK_LEARN_RESPONSE_POINT.get();
        walk.answers.push((back, 1));
        let draw = flow::EVENT_QUERY_MINI_GAME_DIGGING_HOLE_LOTTERY.get();
        walk.answers.push((draw, outcome));
        walk.run(flow::MINI_GAME_ASK_WANT_TO_DIG);
        let lottery = paid(f).unwrap();
        assert!(walk.ran.contains(&lottery), "the dig never draws");
        walk
    }

    /// Whether `walk` asked the extra fee.
    fn asked_fee(f: &Flowchart, walk: &Walk) -> bool {
        let fees = flows::running(f, FEE);
        walk.ran.iter().any(|e| fees.contains(e))
    }

    #[test]
    fn every_outcome_of_the_first_dig_gives_the_prize_without_the_fee() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // The seed writes the rewrite to the flow's twin too.
        assert_eq!(flows::copies(&romfs, &flows::rel(DAMPE)).len(), 2);
        let f = dealt(&romfs, &on(&[Setting::DampeFirstDig]), GIVER);
        let all = outcomes(&f);
        assert!(all.len() > 2, "{all:?}");
        for outcome in all {
            let walk = dig(&f, outcome, false);
            assert_eq!(walk.given(FAKE).len(), 1, "outcome {outcome}");
            assert!(!asked_fee(&f, &walk), "outcome {outcome}");
            assert!(walk.bools.contains(FOUND.get()), "outcome {outcome}");
        }
    }

    /// Whether the game's lottery outcome `outcome` is the piece's, which
    /// only a big hit soil draws.
    fn big_hit(vanilla: &Flowchart, outcome: u32) -> bool {
        let lottery = paid(vanilla).unwrap();
        (cases(vanilla, lottery).unwrap().iter())
            .any(|c| c.0 == outcome && asks_found(vanilla, c.1))
    }

    #[test]
    fn only_a_big_hit_soil_s_first_dig_plays_the_demo() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // The demo warps Link to anchors only a big hit soil links: from
        // any other soil the warp finds none and the game crashes.
        let vanilla = flows::timeline(&romfs, DAMPE).unwrap();
        let f = dealt(&romfs, &on(&[Setting::DampeFirstDig]), GIVER);
        let digs = flows::running(&f, DIG_OUT);
        for outcome in outcomes(&vanilla) {
            let walk = dig(&f, outcome, false);
            let demoed = walk.ran.contains(&demo(&f).unwrap());
            assert_eq!(demoed, big_hit(&vanilla, outcome), "outcome {outcome}");
            // Any other soil is dug where it lies.
            let dug = walk.ran.iter().any(|e| digs.contains(e));
            assert!(demoed || dug, "outcome {outcome}");
        }
    }

    #[test]
    fn once_the_piece_is_found_each_outcome_runs_the_game_s_dig() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = flows::timeline(&romfs, DAMPE).unwrap();
        let f = written(&romfs, &on(&[Setting::DampeFirstDig]), DAMPE);
        assert!(f.events.len() > vanilla.events.len());
        // The game's own events, past the questions the toggle adds.
        let own = |walk: Walk| -> Vec<u16> {
            (walk.ran.into_iter())
                .filter(|&e| (e as usize) < vanilla.events.len())
                .collect()
        };
        for outcome in outcomes(&vanilla) {
            let game = own(dig(&vanilla, outcome, true));
            assert_eq!(own(dig(&f, outcome, true)), game, "outcome {outcome}");
        }
    }

    #[test]
    fn off_only_the_heart_outcome_gives_the_prize_after_the_fee() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let f = dealt(&romfs, &on(&[]), GIVER);
        let prized: Vec<u32> = (outcomes(&f).into_iter())
            .filter(|&o| !dig(&f, o, false).given(FAKE).is_empty())
            .collect();
        let [heart] = prized[..] else {
            panic!("outcomes {prized:?} give the prize");
        };
        assert!(asked_fee(&f, &dig(&f, heart, false)));
    }

    #[test]
    fn the_fallback_makes_every_soil_a_big_hit() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = soils_file();
        let mut doc = BymlDoc::parse(&romfs.read(&rel).unwrap()).unwrap();
        let kinds = |root: &Byml| -> Vec<Option<i32>> {
            (actors(root).unwrap().iter())
                .filter(|a| str_field(a, GYAML) == Some(SOIL.get()))
                .map(|a| {
                    let dynamic = a.as_map().ok()?.get(DYNAMIC)?;
                    let t = dynamic.as_map().ok()?.get(field::SOIL_TYPE.get())?;
                    t.as_int::<i32>().ok()
                })
                .collect()
        };
        let before = kinds(&doc.root);
        let big = before.iter().filter(|k| **k == Some(BIG_HIT)).count();
        assert!(big > 0 && big < before.len(), "{before:?}");
        let changed = big_hit_soils(&rel, &mut doc.root).unwrap();
        assert_eq!(changed, before.len() - big);
        assert!(kinds(&doc.root).iter().all(|k| *k == Some(BIG_HIT)));
        // Another map is left alone.
        let elsewhere = rel.replace(map::GRAVEYARD_CHILD.get(), "Elsewhere");
        assert_eq!(big_hit_soils(&elsewhere, &mut doc.root).unwrap(), 0);
    }
}
