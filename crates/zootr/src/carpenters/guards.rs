//! The Gerudo membership card and the fortress guards. The guards stop
//! watching for Link once the Spirit sage's challenge is past its first
//! step, which the game moves only when the fourth carpenter is freed. Its
//! guard graphs never read the card or the saved step, so a card from a
//! chest, or a save edited to match, leaves them on watch.
//!
//! A seed where the two can come apart ([`super::apart`]) checks at each map change: once Link holds the card while the
//! quest is still at its first step, the quest moves on, as freeing the
//! carpenters would. That covers every way of getting it, a shop, a scrub,
//! a gift granted in its own flow, a start item or the dev panel. A seed
//! that moves the card also checks right after every grant the game runs
//! by a variable item, so a card found in the fortress works at once.
//!
//! The head carpenter's intro moves the quest to its first step. Met only
//! after the guards stood down (Link came in from the Colossus side, or a
//! seed started him past the valley), it put them back on watch, so in
//! those seeds it moves the quest only while it isn't past that step.

use std::collections::HashMap;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{EventKind, Flowchart, Link, Params, Romfs, Value};

use crate::checks::Drop;
use crate::flows::{self, GRANT, IS_BOOL, IS_EXP, Model, Rewrites, running, set, string, switch};
use crate::gifts::GIFTS;
use crate::known::{Name, actor, flag, flow, item, scene};
use crate::steps;

/// What the Gerudo give.
pub const CARD: &Name = item::TOKEN_GERUDO;
/// The quest the guards read.
pub const CHALLENGE: &Name = flow::SAGE_OF_SPIRIT;
/// The step past which the guards stand down.
const STAND_DOWN: &str = super::CLEARED;
/// The quest's first step, which the head carpenter's intro moves it to.
const FIRST: &str = "Step01";
/// The quest's steps before the guards stand down: a card held moves it
/// on from any of them.
pub const ON_WATCH: [&str; 3] = ["NotReady", "Ready", FIRST];
/// The step the card moves the quest to.
pub const STANDING_DOWN: &str = STAND_DOWN;
/// The Haunted Wasteland's gate, which the fortress's own get of the card
/// opens.
pub const GATE: &Name = flag::GERUDO_PHANTOMDESERT_GATE;
/// The head carpenter's flow, named for him.
const HEAD_CARPENTER: &Name = actor::NPC_HYLIA_012_ADULT;
/// The Banc folders the guards watch.
const GUARDED: [&Name; 2] = [flag::GERUDO_FORTRESS, flag::GERUDO_TRAINING_GROUND];
/// True while the quest is past its first step.
const PAST_FIRST: &Name = flag::SAGE_OF_SPIRIT_IS_AFTER_STEP01_EXP;
/// The flows that grant an item they are handed by name: the shared get
/// flow every chest and gift goes through, the cutscene one, and the plain
/// hand-over.
const GRANTERS: [&Name; 3] = [
    flow::GET_POUCH_CONTENT,
    scene::SY_GET_IN_EVENT,
    flow::NPC_COMMON,
];

/// The card a spot in `area` needs where the guards watch, unless its own
/// `steps` move their quest: holding it stands them down at the next map
/// change, as in a seed. They never read the quest's save copy.
pub fn guard_card(area: &str, steps: &[(String, String)]) -> Option<&'static Name> {
    let own = steps.iter().any(|(c, _)| *c == **CHALLENGE);
    (!own && GUARDED.iter().any(|g| **g == *area)).then_some(CARD)
}

/// The shapes the hook copies from the quest's own flow.
struct Models {
    progress: Model,
    is_bool: Model,
    is_exp: Model,
}

impl Models {
    fn load(romfs: &Romfs) -> Result<Self> {
        let flow = steps::template(romfs)?;
        Ok(Self {
            progress: steps::progress(&flow)?,
            is_bool: asked(&flow, IS_BOOL)?,
            is_exp: asked(&flow, IS_EXP)?,
        })
    }

    /// The progress to `step`, with no banner.
    fn progress(&self, challenge: &str, step: &str) -> Result<Params> {
        steps::moving(&self.progress, string(challenge), string(step))
    }
}

/// The quest flow's own ask of `what`, to copy.
fn asked(flow: &Flowchart, what: (&Name, &Name)) -> Result<Model> {
    let at = switch(flow, what).with_context(|| format!("{} never asks {what:?}", flow.name))?;
    flows::model(flow, what, at)
}

/// An ask of the GameData entry `name` through `model`, a copy of a
/// GameData query: on to `yes` when it's true, else `no`. Returns the ask.
fn ask(flow: &mut Flowchart, model: &Model, name: &str, yes: u16, no: u16) -> Result<u16> {
    let (actor, query) = flow.query(&model.actor, model.name);
    let mut params = model.params.clone();
    set(&mut params, flows::GAME_DATA, string(name))?;
    // Case 0 is true.
    Ok(flow.push(EventKind::Switch {
        actor,
        query,
        params,
        cases: vec![(0, yes), (1, no)],
    }))
}

/// Whether the seed holds the card anywhere but its vanilla check.
fn moved(drops: &HashMap<u64, Drop>) -> bool {
    let vanilla = GIFTS.iter().find(|g| g.item == CARD).map(|g| g.hash());
    drops.iter().any(|(hash, d)| {
        let swapped = d.swap.is_some_and(|s| s.then == CARD);
        (d.item == CARD || swapped) && Some(*hash) != vanilla
    })
}

/// Every event in `flow` that grants an item named by a variable.
fn grants(flow: &Flowchart) -> Vec<u16> {
    let named = |e: &u16| match &flow.events[*e as usize].kind {
        EventKind::Action { params, .. } => params
            .iter()
            .any(|(k, v)| k == flows::ACTOR && matches!(v, Value::Argument(_))),
        _ => false,
    };
    running(flow, GRANT).into_iter().filter(named).collect()
}

/// The check: if Link holds the card and the quest is still at its first
/// step, move it on, then go to `after`. Returns the check's first event.
fn check(flow: &mut Flowchart, models: &Models, after: u16) -> Result<u16> {
    let (actor, action) = flow.action(&models.progress.actor, models.progress.name);
    let params = models.progress(CHALLENGE, STAND_DOWN)?;
    let progress = flow.push(EventKind::Action {
        next: Some(after),
        actor,
        action,
        params,
    });
    let early = ask(flow, &models.is_exp, PAST_FIRST, after, progress)?;
    ask(
        flow,
        &models.is_bool,
        &format!("IsGet.{CARD}"),
        early,
        after,
    )
}

/// The check right after each variable grant in `flow`, then on as the
/// flow went.
fn hook(flow: &mut Flowchart, models: &Models) -> Result<()> {
    let sites = grants(flow);
    ensure!(!sites.is_empty(), "{} grants nothing by name", flow.name);
    for site in sites {
        let EventKind::Action { next, .. } = flow.events[site as usize].kind else {
            unreachable!("grants finds actions");
        };
        let after = match next {
            Some(next) => next,
            None => {
                flows::ending(flow).with_context(|| format!("{} ends on a grant", flow.name))?
            }
        };
        let head = check(flow, models, after)?;
        flow.link(Link::Next(site), Some(head))?;
    }
    Ok(())
}

/// The check at the head of the map change flow, then the map change.
fn at_map_change(flow: &mut Flowchart, models: &Models) -> Result<()> {
    let (entry, main) = steps::entry(flow)?;
    let head = check(flow, models, main)?;
    flow.link(Link::Entry(entry), Some(head))
}

/// Check at every map change, and after the grant flows if `drops` moves
/// the card, so any way of getting it stands the guards down.
pub fn stand_down(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    drops: &HashMap<u64, Drop>,
) -> Result<()> {
    let models = Models::load(romfs)?;
    flows::edit(romfs, rewrites, steps::BANC, |flow| {
        at_map_change(flow, &models)
    })?;
    if !moved(drops) {
        return Ok(());
    }
    for name in GRANTERS {
        flows::edit(romfs, rewrites, name, |flow| hook(flow, &models))?;
    }
    Ok(())
}

/// Put each of the head carpenter's moves to the quest's first step behind
/// an ask: once the quest is past it, go on as the move did.
pub fn never_back(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let models = Models::load(romfs)?;
    flows::edit(romfs, rewrites, HEAD_CARPENTER, |flow| {
        let moves = steps::rewinds(flow, CHALLENGE, &[FIRST.to_owned()]);
        ensure!(
            !moves.is_empty(),
            "{} never moves {} to {FIRST}",
            flow.name,
            &**CHALLENGE
        );
        for e in moves {
            let EventKind::Action {
                next: Some(after), ..
            } = flow.events[e as usize].kind
            else {
                bail!("{}'s move to {FIRST} ends the flow", flow.name);
            };
            let into = flow.links_to(e);
            let head = ask(flow, &models.is_exp, PAST_FIRST, after, e)?;
            for link in into {
                flow.link(link, Some(head))?;
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::only;
    use crate::game::dev_dump;
    use crate::known::{field, flag, flow, item};
    use crate::steps::QUIET;

    const ELSEWHERE: u64 = 1;

    #[test]
    fn the_card_is_given_only_where_the_guards_watch() {
        needs_names!();
        assert_eq!(guard_card(flag::GERUDO_FORTRESS, &[]), Some(CARD));
        assert_eq!(guard_card(flag::GERUDO_TRAINING_GROUND, &[]), Some(CARD));
        assert_eq!(guard_card(flow::GERUDO_VALLEY, &[]), None);
        // A spot that moves the quest itself keeps its own step.
        let own = [(CHALLENGE.to_string(), "Step04".to_owned())];
        assert_eq!(guard_card(flag::GERUDO_FORTRESS, &own), None);
    }

    fn card_at(hash: u64) -> HashMap<u64, Drop> {
        HashMap::from([(hash, Drop::from(CARD.to_string()))])
    }

    #[test]
    fn the_card_is_moved_only_off_its_own_check() {
        needs_names!();
        let own = GIFTS.iter().find(|g| g.item == CARD).unwrap().hash();
        assert!(moved(&card_at(ELSEWHERE)));
        assert!(!moved(&card_at(own)));
        assert!(!moved(&HashMap::new()));
        let other = HashMap::from([(ELSEWHERE, Drop::from(item::BOTTLE.to_string()))]);
        assert!(!moved(&other));
    }

    #[test]
    fn a_card_left_where_it_is_checks_only_at_map_changes() {
        let Some(romfs) = dev_dump() else { return };
        let own = GIFTS.iter().find(|g| g.item == CARD).unwrap().hash();
        let mut rewrites = Rewrites::new();
        stand_down(&romfs, &mut rewrites, &card_at(own)).unwrap();
        let only: Vec<_> = rewrites.keys().cloned().collect();
        assert_eq!(only, [flows::rel(steps::BANC)]);
    }

    #[test]
    fn every_map_change_checks_the_card_then_changes_the_map() {
        let Some(romfs) = dev_dump() else { return };
        let before = flows::load(&romfs, steps::BANC).unwrap().unwrap();
        let (_, was) = steps::entry(&before).unwrap();
        let mut rewrites = Rewrites::new();
        stand_down(&romfs, &mut rewrites, &HashMap::new()).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(steps::BANC)])
            .unwrap()
            .unwrap();
        let (_, head) = steps::entry(&flow).unwrap();
        assert_chain(&flow, head, was);
        assert_eq!(Flowchart::parse(&flow.to_bytes()).unwrap().unwrap(), flow);
    }

    /// The check at `head` in `flow`: whether Link holds the card, then
    /// whether the quest is past its first step, then the progress, every
    /// way out going on to `after`.
    fn assert_chain(flow: &Flowchart, head: u16, after: u16) {
        let (held, early, progress, exits) = chain(flow, head);
        assert_eq!(held, format!("IsGet.{CARD}"));
        assert_eq!(early, PAST_FIRST);
        assert_eq!(flows::param(&progress, field::STEP_NAME), Some(STAND_DOWN));
        assert_eq!(
            flows::param(&progress, field::CHALLENGE_NAME),
            Some(&**CHALLENGE)
        );
        assert!(progress.contains(&(QUIET.to_string(), Value::Bool(vec![true]))));
        assert_eq!(exits, [after; 3], "no card, past it, and moved on");
    }

    /// The check at `head`: what it asks first and second, the progress,
    /// and where each way out goes.
    fn chain(flow: &Flowchart, head: u16) -> (String, String, Params, [u16; 3]) {
        let at = |e: u16| &flow.events[e as usize].kind;
        let EventKind::Switch {
            params: held,
            cases,
            ..
        } = at(head)
        else {
            panic!("no switch at the head")
        };
        let EventKind::Switch {
            params: early,
            cases: early_cases,
            ..
        } = at(cases[0].1)
        else {
            panic!("no second switch")
        };
        let EventKind::Action { params, next, .. } = at(early_cases[1].1) else {
            panic!("no progress")
        };
        let name = |p: &Params| flows::param(p, flows::GAME_DATA).unwrap().to_owned();
        let exits = [cases[1].1, early_cases[0].1, next.unwrap()];
        (name(held), name(early), params.clone(), exits)
    }

    #[test]
    fn a_moved_card_moves_the_quest_after_every_named_grant() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new();
        stand_down(&romfs, &mut rewrites, &card_at(ELSEWHERE)).unwrap();
        for name in GRANTERS {
            let before = flows::load(&romfs, name).unwrap().unwrap();
            let flow = Flowchart::parse(&rewrites[&flows::rel(name)])
                .unwrap()
                .unwrap();
            let sites = grants(&before);
            assert!(!sites.is_empty(), "{name}");
            for site in sites {
                // The check rejoins where the grant went, or the flow's end.
                let EventKind::Action { next: was, .. } = before.events[site as usize].kind else {
                    panic!("not an action")
                };
                let was = was.or_else(|| flows::ending(&before)).expect("an end");
                let EventKind::Action { next, .. } = &flow.events[site as usize].kind else {
                    panic!("not an action")
                };
                assert_chain(&flow, next.unwrap(), was);
            }
        }
    }

    #[test]
    fn a_hooked_flow_rejoins_where_it_was() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new();
        stand_down(&romfs, &mut rewrites, &card_at(ELSEWHERE)).unwrap();
        let before = flows::load(&romfs, flow::GET_POUCH_CONTENT)
            .unwrap()
            .unwrap();
        let after = Flowchart::parse(&rewrites[&flows::rel(flow::GET_POUCH_CONTENT)])
            .unwrap()
            .unwrap();
        let site = only(&before, GRANT).unwrap();
        let EventKind::Action { next: was, .. } = &before.events[site as usize].kind else {
            unreachable!()
        };
        let EventKind::Action { next, .. } = &after.events[site as usize].kind else {
            unreachable!()
        };
        let EventKind::Switch { cases, .. } = &after.events[next.unwrap() as usize].kind else {
            panic!("no switch")
        };
        assert_eq!(Some(cases[1].1), *was, "no card goes straight on");
    }

    #[test]
    fn meeting_the_head_carpenter_late_never_moves_the_quest_back() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new();
        // Every seed's edits, in order: the valley's points his reads of the
        // quest elsewhere, and must leave this ask alone.
        super::super::flows(&romfs, &mut rewrites, &HashMap::new()).unwrap();
        let name = HEAD_CARPENTER;
        let before = flows::load(&romfs, name).unwrap().unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(name)])
            .unwrap()
            .unwrap();
        let moves = steps::rewinds(&before, CHALLENGE, &[FIRST.to_owned()]);
        assert!(!moves.is_empty());
        for e in moves {
            let EventKind::Action { next: was, .. } = before.events[e as usize].kind else {
                panic!("not an action")
            };
            // The move is reached only through an ask: past the first step
            // it goes on as the move did, else it moves. The ask takes over
            // whatever led to the move.
            let into = flow.links_to(e);
            let [Link::Branch(head, 1)] = into[..] else {
                panic!("the move isn't behind an ask: {into:?}")
            };
            let EventKind::Switch { params, cases, .. } = &flow.events[head as usize].kind else {
                panic!("no ask")
            };
            assert_eq!(flows::param(params, flows::GAME_DATA), Some(&**PAST_FIRST));
            assert_eq!(cases, &[(0, was.unwrap()), (1, e)]);
            assert_eq!(flow.links_to(head), before.links_to(e));
        }
    }
}
