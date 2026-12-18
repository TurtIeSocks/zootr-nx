//! Ganon's Boss Key from a goal (`ganons-boss-key`): the seed's half of
//! [`zootr_hook::goal_key`]. Every seed adds [`GOAL`], the goal's program
//! or false. With a goal, the map change flow gains [`EVENT`]: Link holds
//! up Ganon's Castle's boss key copy, which the hook credits to the castle
//! wherever Link stands, as a gift with no giver does (Skull Kid's heart
//! piece). Its event row binds the getting flows, which the map change's
//! own never does: an inline grant there shows the get text alone.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ounce_formats::{EntryPoint, EventKind, Romfs};
use zootr_hook::goal_key::{EVENT, GOAL};

use crate::flows::{self, Rewrites};
use crate::gamedata::{GameData, Op};
use crate::known::{actor, field, flow, scene};
use crate::rsdb;
use crate::settings::NewGame;
use crate::steps::{BANC, arg};

/// [`GOAL`]: `new_game`'s key goal, else false.
pub(crate) fn exp(gd: &GameData, new_game: &NewGame) -> Result<(String, Vec<Op>)> {
    let program = match new_game.key_goal() {
        Some(goal) => goal.program(gd)?,
        None => {
            // `x and not x`, of a Bool every save has.
            let x = Op::read(gd, crate::known::flag::SEQUENCE_IS_CHILDHOOD)?;
            vec![x, x, Op::Not, Op::And]
        }
    };
    Ok((GOAL.0.into(), program))
}

/// The giverless get, and the gift whose call to it [`entry`] copies.
const GET: &crate::known::Name = flow::GET_IN_EVENT_NOT_TURN_NOT_NPC;
const GIVER: &crate::known::Name = actor::NPC_SKULL_KID_CHILD;
/// The flow [`GET`] lives in.
const GETS: &crate::known::Name = scene::SY_GET_IN_EVENT;

/// Add [`EVENT`] to the map change flow: Link holds up the castle's boss
/// key copy, through [`GIVER`]'s call to [`GET`] naming the key.
pub(crate) fn entry(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let key = crate::key_tints::boss(crate::keys::castle());
    let giver = flows::load(romfs, GIVER)?.with_context(|| format!("no {GIVER} flow"))?;
    let mut call = (giver.events.iter().map(|e| &e.kind))
        .find(|k| matches!(k, EventKind::SubFlow { entry_point, .. } if entry_point == GET.get()))
        .with_context(|| format!("{GIVER} never calls {GET}"))?
        .clone();
    let EventKind::SubFlow { next, params, .. } = &mut call else {
        unreachable!()
    };
    *next = None;
    let name = params
        .iter_mut()
        .find(|(k, _)| k == field::ACTOR_NAME.get());
    name.with_context(|| format!("{GIVER}'s {GET} names no actor"))?
        .1 = flows::string(&key);
    flows::edit(romfs, rewrites, BANC, |flow| {
        let main = flow.push(call);
        flow.entry_points.push(EntryPoint {
            name: arg(EVENT),
            main: Some(main),
            vars: vec![],
        });
        Ok(())
    })
}

/// [`EVENT`]'s event row: the map change's own, binding [`binds`].
pub(crate) fn event(romfs: &Romfs, events: &mut rsdb::Events) -> Result<()> {
    events.copy_binding(&arg(EVENT), BANC, &binds(romfs)?, &[])
}

/// Every flow a call to [`GET`] runs, its own included: an event binds
/// each flow it calls into, however deep.
fn binds(romfs: &Romfs) -> Result<Vec<String>> {
    let mut seen = BTreeSet::from([GETS.to_string()]);
    let mut todo = vec![(GETS.to_string(), GET.to_string())];
    let mut done = BTreeSet::new();
    while let Some((name, entry)) = todo.pop() {
        if !done.insert((name.clone(), entry.clone())) {
            continue;
        }
        let chart = flows::load(romfs, &name)?.with_context(|| format!("no {name} flow"))?;
        for e in flows::reachable(&chart, &entry)? {
            if let EventKind::SubFlow {
                flowchart,
                entry_point,
                ..
            }
            | EventKind::SubFlowSwitch {
                flowchart,
                entry_point,
                ..
            } = &chart.events[e as usize].kind
                && !flows::is_local(&chart, flowchart)
            {
                seen.insert(flowchart.clone());
                todo.push((flowchart.clone(), entry_point.clone()));
            }
        }
    }
    Ok(seen.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use ounce_formats::murmur3;
    use zootr_hook::goal_key::HELD;

    use super::*;
    use crate::known::flag;

    #[test]
    fn the_key_s_event_binds_the_getting_flows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut events = rsdb::Events::load(&romfs).unwrap();
        event(&romfs, &mut events).unwrap();
        let bound = events.sub_flows(&arg(EVENT)).unwrap();
        let want = [GETS, flow::GET_POUCH_CONTENT, flow::ACTION_GUIDE];
        assert!(
            want.iter().all(|b| bound.contains(&b.to_string())),
            "{bound:?}"
        );
    }

    #[test]
    fn the_hook_reads_the_goal_and_the_castle_key_by_their_hashes() {
        needs_names!();
        assert_eq!(murmur3(GOAL.0.as_bytes()), GOAL.1);
        let held = crate::keys::boss_flag(flag::INSIDE_GANON_CASTLE);
        assert_eq!(murmur3(held.as_bytes()), HELD, "{held}");
    }
}
