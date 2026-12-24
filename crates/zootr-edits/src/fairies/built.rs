//! Readers of a built give chain, for tests.

use ounce_formats::{EventKind, Flowchart, Params};

use crate::flows::{GAME_DATA, param};

/// The actor and the action or query event `e` runs.
pub(crate) fn runs(flow: &Flowchart, e: u16) -> (&str, &str) {
    match &flow.events[e as usize].kind {
        EventKind::Action { actor, action, .. } => {
            let a = flow.actor_of(*actor);
            (&a.name, &a.actions[*action as usize])
        }
        EventKind::Switch { actor, query, .. } => {
            let a = flow.actor_of(*actor);
            (&a.name, &a.queries[*query as usize])
        }
        other => panic!("event {e} runs nothing: {other:?}"),
    }
}

/// The Bool question `e` asks, then where its yes and its no go.
pub(crate) fn asks(flow: &Flowchart, e: u16) -> (&str, u16, u16) {
    let EventKind::Switch { params, cases, .. } = &flow.events[e as usize].kind else {
        panic!("event {e} isn't a question");
    };
    let [(EventKind::YES, yes), (EventKind::NO, no)] = cases[..] else {
        panic!("{cases:?}");
    };
    (param(params, GAME_DATA).unwrap(), yes, no)
}

/// What action `e` goes on to, and its params.
pub(crate) fn action(flow: &Flowchart, e: u16) -> (Option<u16>, &Params) {
    match &flow.events[e as usize].kind {
        EventKind::Action { next, params, .. } => (*next, params),
        other => panic!("event {e} isn't an action: {other:?}"),
    }
}
