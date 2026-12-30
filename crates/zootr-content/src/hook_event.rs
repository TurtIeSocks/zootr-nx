//! The hook's own events: two entries in the map change flow. The hook
//! starts one to show a notice or to grant or take an item, and the other to
//! move a quest on.

use anyhow::Result;
use ounce_formats::{EventKind, Flowchart, Value};
use zootr_hook::{
    ARG_ACTOR, ARG_CHALLENGE, ARG_EQUIP, ARG_NOTICE, ARG_STEP_NAME, ARG_TAKE, DEV_EVENT, STEP_EVENT,
};

use crate::flows::{self, Model, Rewrites};
use crate::grant::{self, grant_event, granting};
use crate::notice::Shows;
use crate::rsdb;
use crate::steps::{BANC, IS_BOOL, arg, moving, progress, template, when};

/// Add the hook's own entries to the map change flow. [`DEV_EVENT`]: when
/// the hook passes `ZootrNotice`, show a received item's notice
/// ([`crate::notice`]). Else take the item `ZootrActor` if `ZootrTake`, or
/// grant it, equipped if `ZootrEquip`. [`STEP_EVENT`]: run the quest step
/// named by `ZootrChallenge` and `ZootrStepName`. Each ends its event.
///
/// The map change's own entry stays as it was. A request's arguments
/// outlive it and a doorway names none of them, so branches there took over
/// every doorway after a notice ("+N more", and no map change).
pub fn dev_branch(rewrites: &mut Rewrites) -> Result<()> {
    let romfs = rewrites.romfs();
    let template = template(romfs)?;
    let progress = progress(&template)?;
    let grant = grant::template(romfs)?;
    let shows = Shows::load(romfs)?;
    rewrites.edit(BANC, |flow| branch(flow, &progress, &grant, &shows))
}

/// [`dev_branch`]'s event rows: the map change's, each starting its entry.
/// [`DEV_EVENT`] runs beside play so a received item doesn't flicker the HUD
/// (issue #458). [`STEP_EVENT`] is a full event: beside play the game runs a
/// quest step and moves nothing (other machine, 2026-12-30).
pub fn dev_event(events: &mut rsdb::Events) -> Result<()> {
    events.copy_beside_play(&arg(DEV_EVENT), BANC)?;
    events.copy(&arg(STEP_EVENT), BANC)
}

/// The game's own take of `ZootrActor`: its grant with `Num=-1`, as a
/// mask sale takes the mask.
fn take(flow: &mut Flowchart, template: &Flowchart) -> Result<u16> {
    let at = grant(flow, template, false)?;
    let EventKind::Action { params, .. } = &mut flow.events[at as usize].kind else {
        unreachable!("grant pushes an action");
    };
    flows::set(params, flows::NUM, Value::Int(vec![-1]))?;
    Ok(at)
}

/// The grant of the item the hook names, then the end. It's the starting
/// items' own grant event, so no "You got" window.
fn grant(flow: &mut Flowchart, template: &Flowchart, equip: bool) -> Result<u16> {
    let (actor, params) = grant_event(template)?;
    let params = granting(
        params,
        Value::Argument(arg(ARG_ACTOR)),
        Value::Bool(vec![equip]),
    )?;
    Ok(flow.act(actor, flows::GRANT.1, params, None))
}

/// [`dev_branch`]'s edit of the map change flow, each event a copy of one
/// of the models.
fn branch(
    flow: &mut Flowchart,
    progress: &Model,
    template: &Flowchart,
    shows: &Shows,
) -> Result<()> {
    let asks = Model::first(flow, IS_BOOL)?;
    let params = moving(
        progress,
        Value::Argument(arg(ARG_CHALLENGE)),
        Value::Argument(arg(ARG_STEP_NAME)),
    )?;
    let run = flow.act(&progress.actor, progress.name, params, None);
    // Equipping is a second query, between two grants, so the only argument
    // a flow reads is the one the steps already prove: a query's `BoolValue`.
    let plain = grant(flow, template, false)?;
    let equipped = grant(flow, template, true)?;
    let take = take(flow, template)?;
    let give = when(flow, &asks, ARG_EQUIP, equipped, plain)?;
    let give = when(flow, &asks, ARG_TAKE, take, give)?;
    let notice = shows.branch(flow, |flow, name, yes, no| when(flow, &asks, name, yes, no))?;
    let head = when(flow, &asks, ARG_NOTICE, notice, give)?;
    flow.add_entry(arg(DEV_EVENT), head)?;
    flow.add_entry(arg(STEP_EVENT), run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::running;
    use crate::game::dev_dump;
    use crate::known::{actor, entry, field};
    use crate::steps::{ENTRY, PROGRESS, QUIET};
    use ounce_romfs::Romfs;
    use zootr_hook::Notice;

    /// The argument a switch asks, and the events its yes and no go to.
    fn asks(flow: &Flowchart, at: u16) -> (Value, [u16; 2]) {
        let held = flows::held_at(flow, at, field::BOOL_VALUE).unwrap();
        let answers = [EventKind::YES, EventKind::NO];
        (held.clone(), answers.map(|a| flow.case(at, a).unwrap()))
    }

    fn param<'a>(flow: &'a Flowchart, at: u16, key: &str) -> &'a Value {
        flows::held_at(flow, at, key).unwrap()
    }

    fn argument(name: &str) -> Value {
        Value::Argument(name.into())
    }

    /// The map change flow with the dev branches, and its first event before.
    fn branched(romfs: &Romfs) -> (Flowchart, Flowchart, u16) {
        let before = flows::load(romfs, BANC).unwrap().unwrap();
        let was = before.start(ENTRY).unwrap();
        let mut rewrites = Rewrites::new(romfs);
        dev_branch(&mut rewrites).unwrap();
        let data = &rewrites[&flows::rel(BANC)];
        let flow = Flowchart::parse(data).unwrap().unwrap();
        assert_eq!(Flowchart::parse(&flow.to_bytes()).unwrap().unwrap(), flow);
        (before, flow, was)
    }

    /// The first event of the dev entry.
    fn head(flow: &Flowchart) -> u16 {
        flow.start(&arg(DEV_EVENT)).unwrap()
    }

    /// The item branch: where ZootrNotice false, asked first, goes.
    fn past_notice(flow: &Flowchart) -> u16 {
        let (notice, [_, rest]) = asks(flow, head(flow));
        assert_eq!(notice, argument("ZootrNotice"));
        rest
    }

    /// The event after the action at `at`.
    fn then(flow: &Flowchart, at: u16) -> Option<u16> {
        let EventKind::Action { next, .. } = &flow.events[at as usize].kind else {
            panic!("event {at} isn't an action")
        };
        *next
    }

    #[test]
    fn a_dev_branch_shows_a_notice_first() {
        let Some(romfs) = dev_dump() else { return };
        let (_, flow, _) = branched(&romfs);
        let (_, [notice, _]) = asks(&flow, head(&flow));
        let (asked, [summary, popup]) = asks(&flow, notice);
        assert_eq!(asked, argument("ZootrSummary"));
        assert_eq!(
            param(&flow, popup, field::ACTOR_NAME),
            &argument("ZootrActor")
        );
        let banner = then(&flow, popup).expect("the popup goes on to the banner");
        let kind = |notice| Value::Int(vec![crate::notice::banner(notice).kind]);
        assert_eq!(param(&flow, banner, field::TYPE), &kind(Notice::Item));
        assert_eq!(then(&flow, banner), None, "a notice ends the event");
        let (asked, [mixed, from]) = asks(&flow, summary);
        assert_eq!(asked, argument("ZootrMixed"));
        for (at, notice) in [(mixed, Notice::Mixed), (from, Notice::Summary)] {
            assert_eq!(param(&flow, at, field::TYPE), &kind(notice));
            assert_eq!(then(&flow, at), None, "a summary has no popup");
        }
    }

    #[test]
    fn a_doorways_map_change_reads_no_hook_argument() {
        let Some(romfs) = dev_dump() else { return };
        let (_, flow, was) = branched(&romfs);
        let main = flow.start(ENTRY).unwrap();
        assert_eq!(main, was, "the map change starts where it did");
        let read = |e: u16| match &flow.events[e as usize].kind {
            EventKind::Switch { params, .. } | EventKind::Action { params, .. } => params
                .iter()
                .any(|(_, v)| matches!(v, Value::Argument(a) if a.starts_with("Zootr"))),
            _ => false,
        };
        let reads: Vec<u16> = (flows::reachable_from(&flow, Some(main)).into_iter())
            .filter(|&e| read(e))
            .collect();
        assert!(
            reads.is_empty(),
            "a doorway reads a hook argument at {reads:?}"
        );
    }

    #[test]
    fn a_quest_step_has_an_entry_of_its_own() {
        let Some(romfs) = dev_dump() else { return };
        let (before, flow, _) = branched(&romfs);
        let run = flow.start(&arg(STEP_EVENT)).unwrap();
        assert_eq!(then(&flow, run), None);
        for (key, arg) in [
            (field::CHALLENGE_NAME, "ZootrChallenge"),
            (field::STEP_NAME, "ZootrStepName"),
        ] {
            assert_eq!(param(&flow, run, key), &argument(arg), "{key}");
        }
        assert_eq!(param(&flow, run, QUIET), &Value::Bool(vec![true]));
        let steps = running(&flow, PROGRESS);
        assert_eq!(steps, [run], "one step in the flow");
        // Nothing else changed: every old event is as it was.
        for (i, e) in before.events.iter().enumerate() {
            assert_eq!(flow.events[i], *e, "event {i}");
        }
    }

    #[test]
    fn a_dev_branch_grants_or_takes_what_the_hook_names() {
        let Some(romfs) = dev_dump() else { return };
        let (_, flow, _) = branched(&romfs);
        let (asked, [take, equip]) = asks(&flow, past_notice(&flow));
        assert_eq!(asked, argument("ZootrTake"));
        let (asked, [equipped, plain]) = asks(&flow, equip);
        assert_eq!(asked, argument("ZootrEquip"));
        let grants = running(&flow, flows::GRANT);
        assert_eq!(grants.len(), 3, "no other grant joined the flow");
        // The take is the plain grant with `Num=-1`, as a mask sale's.
        assert!(grants.contains(&take));
        assert_eq!(then(&flow, take), None, "a take ends the event");
        assert_eq!(param(&flow, take, "Actor"), &argument("ZootrActor"));
        assert_eq!(param(&flow, take, crate::flows::NUM), &Value::Int(vec![-1]));
        assert_eq!(
            param(&flow, take, field::IS_EQUIP_D_IRECT),
            &Value::Bool(vec![false])
        );
        for (at, equips) in [(equipped, true), (plain, false)] {
            assert!(grants.contains(&at));
            assert_eq!(then(&flow, at), None, "a grant ends the event");
            assert_eq!(param(&flow, at, "Actor"), &argument("ZootrActor"));
            assert_eq!(
                param(&flow, at, field::IS_EQUIP_D_IRECT),
                &Value::Bool(vec![equips])
            );
            // One item and no get event, as the opening grants.
            assert_eq!(
                param(&flow, at, field::IS_GET_EVENT),
                &Value::Bool(vec![false])
            );
            assert_eq!(param(&flow, at, crate::flows::NUM), &Value::Int(vec![1]));
        }
    }

    #[test]
    fn a_dev_branch_never_warps() {
        let Some(romfs) = dev_dump() else { return };
        let (_, flow, _) = branched(&romfs);
        let warp = (
            actor::PLAYER_EVENT,
            entry::EVENT_PLAYER_WARP_TO_TARGET_ACTOR,
        );
        assert!(
            running(&flow, warp).is_empty(),
            "the hook moves Link itself"
        );
    }

    #[test]
    fn the_hook_and_the_flow_name_the_same_arguments() {
        assert_eq!(
            [DEV_EVENT, STEP_EVENT, ARG_CHALLENGE, ARG_STEP_NAME].map(arg),
            ["Rando_Dev", "Rando_Step", "ZootrChallenge", "ZootrStepName"]
        );
        assert_eq!(
            [ARG_ACTOR, ARG_TAKE, ARG_EQUIP].map(arg),
            ["ZootrActor", "ZootrTake", "ZootrEquip"]
        );
        assert_eq!(
            [ARG_NOTICE, zootr_hook::ARG_SUMMARY, zootr_hook::ARG_MIXED].map(arg),
            ["ZootrNotice", "ZootrSummary", "ZootrMixed"]
        );
    }
}
