//! Finding a flow's events: by what they run, whom they call, and what an
//! entry point reaches.

use std::collections::BTreeSet;

use anyhow::{Context, Result, anyhow, bail};
use ounce_formats::{EventKind, Flowchart, Params};

use super::param;
use crate::known::field;

/// The events in `flow` running `what`, an action or a query, with their
/// params.
pub fn events(flow: &Flowchart, what: (impl AsRef<str>, impl AsRef<str>)) -> Vec<(u16, &Params)> {
    let (actor_name, call) = (what.0.as_ref(), what.1.as_ref());
    (0u16..)
        .zip(&flow.events)
        .filter_map(|(i, e)| {
            let (actor, name, params) = match &e.kind {
                EventKind::Action {
                    actor,
                    action,
                    params,
                    ..
                } => (
                    *actor,
                    &flow.actor_of(*actor).actions[*action as usize],
                    params,
                ),
                EventKind::Switch {
                    actor,
                    query,
                    params,
                    ..
                } => (
                    *actor,
                    &flow.actor_of(*actor).queries[*query as usize],
                    params,
                ),
                _ => return None,
            };
            (flow.actor_of(actor).name == actor_name && name == call).then_some((i, params))
        })
        .collect()
}

/// The events in `flow` running `what`.
pub fn running(flow: &Flowchart, what: (impl AsRef<str>, impl AsRef<str>)) -> Vec<u16> {
    events(flow, what).into_iter().map(|(i, _)| i).collect()
}

/// The events in `flow` running `what` with the text `value` under `key`.
pub fn running_on(
    flow: &Flowchart,
    what: (impl AsRef<str>, impl AsRef<str>),
    key: impl AsRef<str>,
    value: &str,
) -> Vec<u16> {
    (events(flow, what).into_iter())
        .filter(|(_, p)| param(p, key.as_ref()) == Some(value))
        .map(|(i, _)| i)
        .collect()
}

/// The events in `flow` calling its own entry point `entry`.
pub fn calls(flow: &Flowchart, entry: &str) -> Vec<u16> {
    flow.matching(|e| match e {
        EventKind::SubFlow {
            flowchart,
            entry_point,
            ..
        } => entry_point == entry && is_local(flow, flowchart),
        _ => false,
    })
}

/// The talks in `flow` whose line `says` picks, by its id.
pub fn talking(flow: &Flowchart, says: impl Fn(&str) -> bool) -> Vec<u16> {
    flow.matching(|e| match e {
        EventKind::Action { params, .. } => param(params, field::MESSAGE_ID).is_some_and(&says),
        _ => false,
    })
}

/// The one thing `found`, `what` naming several of them.
pub fn single<T>(found: impl IntoIterator<Item = T>, what: impl std::fmt::Display) -> Result<T> {
    let mut found = found.into_iter();
    match (found.next(), found.next()) {
        (Some(only), None) => Ok(only),
        (first, second) => {
            let n = first.iter().count() + second.iter().count() + found.count();
            bail!("{n} {what}, not one")
        }
    }
}

/// The one event `found` in `flow`, `what` naming several of them.
pub fn one(flow: &Flowchart, found: Vec<u16>, what: impl std::fmt::Display) -> Result<u16> {
    single(found, what).map_err(|e| anyhow!("{} has {e}", flow.name))
}

/// `flow`'s one event running `what`.
pub fn only(flow: &Flowchart, what: (impl AsRef<str>, impl AsRef<str>)) -> Result<u16> {
    let (actor, call) = (what.0.as_ref(), what.1.as_ref());
    let found = running(flow, (actor, call));
    one(flow, found, format_args!("events running {actor}.{call}"))
}

/// Every event `flow`'s entry point runs, through calls into its own
/// entry points.
pub fn reachable(flow: &Flowchart, entry: &str) -> Result<BTreeSet<u16>> {
    let start = flow.entry(entry);
    let start = start.with_context(|| format!("no entry point {entry}"))?;
    Ok(reachable_from(flow, start.main))
}

/// Every event that any of `flow`'s entry points runs.
pub fn reached(flow: &Flowchart) -> BTreeSet<u16> {
    (flow.entry_points.iter())
        .flat_map(|e| reachable_from(flow, e.main))
        .collect()
}

/// Every event that running `start` reaches, through calls into the flow's
/// own entry points.
pub fn reachable_from(flow: &Flowchart, start: Option<u16>) -> BTreeSet<u16> {
    reachable_avoiding(flow, start, None)
}

/// [`reachable_from`], never running past event `avoid`: what the flow
/// reaches on paths that don't go through it.
pub fn reachable_avoiding(
    flow: &Flowchart,
    start: Option<u16>,
    avoid: Option<u16>,
) -> BTreeSet<u16> {
    let (mut seen, mut todo) = (BTreeSet::new(), Vec::from_iter(start));
    while let Some(e) = todo.pop() {
        if !seen.insert(e) || Some(e) == avoid {
            continue;
        }
        let kind = &flow.events[e as usize].kind;
        todo.extend(kind.after());
        if let EventKind::SubFlow {
            flowchart,
            entry_point,
            ..
        }
        | EventKind::SubFlowSwitch {
            flowchart,
            entry_point,
            ..
        } = kind
            && is_local(flow, flowchart)
        {
            todo.extend(flow.entry(entry_point).and_then(|e| e.main));
        }
    }
    seen
}

/// Whether a call from `flow` naming `named` stays in `flow`.
pub fn is_local(flow: &Flowchart, named: &str) -> bool {
    callee(&flow.name, named) == flow.name
}

/// The flowchart a call from `flow` that names `named` runs: `flow` itself
/// where it names none.
pub fn callee<'a>(flow: &'a str, named: &'a str) -> &'a str {
    if named.is_empty() { flow } else { named }
}

/// The events running `start` runs itself, not following calls into other
/// entry points.
pub fn runs_itself(flow: &Flowchart, start: Option<u16>) -> BTreeSet<u16> {
    let (mut seen, mut todo) = (BTreeSet::new(), Vec::from_iter(start));
    while let Some(e) = todo.pop() {
        if seen.insert(e) {
            todo.extend(flow.events[e as usize].kind.after());
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::*;
    use crate::known::flow;

    #[test]
    fn a_single_thing_is_taken_and_any_other_count_told() {
        assert_eq!(single([7], "sevens").unwrap(), 7);
        for found in [vec![], vec![1, 2, 3]] {
            let told = format!("{} sevens, not one", found.len());
            assert_eq!(single(found, "sevens").unwrap_err().to_string(), told);
        }
    }

    #[test]
    fn a_call_is_found_by_its_entry_and_a_talk_by_its_line() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = timeline(&romfs, flow::DISPLAY_SHOP).unwrap();
        let call = |flowchart: String| EventKind::SubFlow {
            next: None,
            params: vec![],
            flowchart,
            entry_point: "FakeEntry".into(),
        };
        let own = flow.push(call(String::new()));
        let named = flow.push(call(flow.name.clone()));
        flow.push(call("FakeFlow".into()));
        assert_eq!(calls(&flow, "FakeEntry"), [own, named]);
        assert!(calls(&flow, "FakeOther").is_empty());

        let mut talk = Model::first(&flow, SET_BOOL).unwrap();
        talk.params = vec![(field::MESSAGE_ID.to_string(), string("FakeText:Line"))];
        let said = talk.push(&mut flow, [], None).unwrap();
        assert_eq!(talking(&flow, |id| id == "FakeText:Line"), [said]);
    }

    #[test]
    fn the_one_event_running_a_call_on_a_name_is_found() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = timeline(&romfs, flow::DISPLAY_SHOP).unwrap();
        let asks = |flow: &Flowchart| running_on(flow, IS_BOOL, GAME_DATA, "FakeBool");
        let asked = |flow: &Flowchart| one(flow, asks(flow), "questions on it");
        let none = asked(&flow).unwrap_err().to_string();
        assert_eq!(
            none,
            format!("{} has 0 questions on it, not one", flow.name)
        );
        let first = ask_bool(&mut flow, "FakeBool", 2, 3).unwrap();
        ask_bool(&mut flow, "FakeOther", 2, 3).unwrap();
        assert_eq!(asked(&flow).unwrap(), first);
        let second = ask_bool(&mut flow, "FakeBool", 2, 3).unwrap();
        assert_eq!(asks(&flow), [first, second]);
        assert!(asked(&flow).is_err());
    }
}
