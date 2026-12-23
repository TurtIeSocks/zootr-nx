//! Copying a run of a flow's events, or a whole entry point.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use ounce_formats::{EntryPoint, EventKind, Flowchart};

use super::runs_itself;

/// `kind` with every event it runs next looked up in `to`, and its actor
/// swapped through `actors`.
fn moved(kind: &EventKind, to: &BTreeMap<u16, u16>, actors: &dyn Fn(u16) -> u16) -> EventKind {
    let go = |e: &u16| to[e];
    let mut kind = kind.clone();
    match &mut kind {
        EventKind::Action { next, actor, .. } => {
            *next = next.as_ref().map(go);
            *actor = actors(*actor);
        }
        EventKind::Join { next } | EventKind::SubFlow { next, .. } => *next = next.as_ref().map(go),
        EventKind::Switch { actor, cases, .. } => {
            cases.iter_mut().for_each(|c| c.1 = go(&c.1));
            *actor = actors(*actor);
        }
        EventKind::SubFlowSwitch { cases, .. } => cases.iter_mut().for_each(|c| c.1 = go(&c.1)),
        EventKind::Fork { join, branches } => {
            *join = go(join);
            branches.iter_mut().for_each(|b| *b = go(b));
        }
        EventKind::Return { .. } => {}
    }
    kind
}

/// Copy the events running `start` runs in this flow, calls into other
/// entry points left as calls, each one's actor swapped through `actors`.
/// Returns each event's copy.
pub fn copy_run(
    flow: &mut Flowchart,
    start: Option<u16>,
    actors: &dyn Fn(u16) -> u16,
) -> BTreeMap<u16, u16> {
    let seen = runs_itself(flow, start);
    let first = flow.events.len() as u16;
    let to: BTreeMap<u16, u16> = seen.iter().copied().zip(first..).collect();
    for (&e, &new) in &to {
        let pushed = flow.push(moved(&flow.events[e as usize].kind, &to, actors));
        debug_assert_eq!(pushed, new);
    }
    to
}

/// Add `name`, a copy of the entry point `entry` and the events it runs in
/// this flow, calls into other entry points left as calls. The entry
/// point's argument actor, if it has one, is copied for it. Returns each
/// event's copy.
pub fn copy_entry(flow: &mut Flowchart, entry: &str, name: &str) -> Result<BTreeMap<u16, u16>> {
    let at = flow.entry_points.iter().position(|e| e.name == entry);
    let at = at.with_context(|| format!("no entry point {entry}"))?;
    if flow.entry(name).is_some() {
        bail!("{} already has {name}", flow.name);
    }
    let old = flow.entry_points[at].clone();
    let argument = flow
        .actors
        .iter()
        .position(|a| a.argument_entry == Some(at as u16));
    let new_actor = flow.actors.len() as u16;
    let actors = |a: u16| match argument {
        Some(i) if i == a as usize => new_actor,
        _ => a,
    };
    let to = copy_run(flow, old.main, &actors);
    if let Some(i) = argument {
        let mut actor = flow.actors[i].clone();
        actor.secondary_name = format!("{name}({})", actor.argument);
        actor.argument_entry = Some(flow.entry_points.len() as u16);
        flow.actors.push(actor);
    }
    flow.entry_points.push(EntryPoint {
        name: name.into(),
        main: old.main.map(|m| to[&m]),
        vars: old.vars,
    });
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::*;
    use crate::known::{entry, flow};
    use std::collections::BTreeSet;

    #[test]
    fn a_copied_entry_runs_its_own_events() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = load(&romfs, flow::ENEMY_SCRUB_BUSINESS_COMMON)
            .unwrap()
            .unwrap();
        let one_time = entry::SIMPLE_SHOP_SUB_SCRUB_BUSINESS_ONE_TIME;
        let before = reachable(&flow, one_time).unwrap();
        let events = flow.events.len();
        let map = copy_entry(&mut flow, one_time, "Copy").unwrap();
        assert_eq!(map.keys().copied().collect::<BTreeSet<_>>(), before);
        assert_eq!(flow.events.len(), events + before.len());
        let copy = reachable(&flow, "Copy").unwrap();
        assert_eq!(copy, map.values().copied().collect::<BTreeSet<_>>());
        assert!(copy.is_disjoint(&before));
        assert_eq!(reachable(&flow, one_time).unwrap(), before);
        // The copy takes the same calls, and reads back from the file.
        let calls = |flow: &Flowchart, set: &BTreeSet<u16>| {
            set.iter()
                .filter(|&&e| matches!(flow.events[e as usize].kind, EventKind::SubFlow { .. }))
                .count()
        };
        assert_eq!(calls(&flow, &copy), calls(&flow, &before));
        let back = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
        assert_eq!(reachable(&back, "Copy").unwrap(), copy);
        assert!(copy_entry(&mut flow, one_time, "Copy").is_err());
        assert!(copy_entry(&mut flow, "Nope", "Other").is_err());
    }
}
