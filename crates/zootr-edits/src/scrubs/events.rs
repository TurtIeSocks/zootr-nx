//! Finding and copying events in the shared scrub flow.

use anyhow::{Context, Result};
use ounce_formats::{EventKind, Flowchart};

use super::{SELECTED, SET_STRING};
use crate::flows::{self, GAME_DATA, params_mut, running_on, string};
use crate::known::field::VALUE;

/// A copy of call `e` that ends the flow.
pub(super) fn last(flow: &Flowchart, e: u16) -> EventKind {
    let mut call = flow.events[e as usize].kind.clone();
    call.set_next(None);
    call
}

/// Send the yes-or-no question `kind` to `yes` and `no`.
pub(super) fn set_cases(kind: &mut EventKind, [yes, no]: [u16; 2]) {
    if let EventKind::Switch { cases, .. } = kind {
        *cases = vec![(EventKind::YES, yes), (EventKind::NO, no)];
    }
}

/// A copy of the first event running `what` that sets `name` to `value`.
pub(super) fn set_string(
    flow: &Flowchart,
    name: &str,
    value: &str,
    next: Option<u16>,
) -> Result<EventKind> {
    let sets = running_on(flow, SET_STRING, GAME_DATA, SELECTED);
    let mut set = flow.events[*sets.first().context("no string set to copy")? as usize]
        .kind
        .clone();
    flows::set(params_mut(&mut set), GAME_DATA, string(name))?;
    flows::set(params_mut(&mut set), VALUE, string(value))?;
    if let EventKind::Action { next: n, .. } = &mut set {
        *n = next;
    }
    Ok(set)
}
