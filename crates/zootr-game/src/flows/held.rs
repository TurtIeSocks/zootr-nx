//! What a flow's event holds under a key, set. Reading it is `zootr-raw`'s.

use anyhow::{Context, Result};
use ounce_formats::{Actor, EventKind, Params, Value};

use crate::known::field;

/// Set `params`' existing `key`.
pub fn set(params: &mut Params, key: &str, value: Value) -> Result<()> {
    *held_mut(params, key).with_context(|| format!("no {key} param"))? = value;
    Ok(())
}

/// How a flow finds an actor it names: it uses the one in the world and makes
/// none, as it finds Link's ocarina, whichever he has.
pub const IF_THERE: i32 = 3;

/// Have a flow go without `actor` where it isn't in the world. The game makes
/// most of them beside Link otherwise, for as long as the flow runs.
pub fn only_if_there(actor: &mut Actor) -> Result<()> {
    let method = Value::Int(vec![IF_THERE]);
    set(
        &mut actor.params,
        field::EVENT_MEMBER_CREATE_METHOD.get(),
        method,
    )
}

/// A one-string param value.
pub fn string(s: &str) -> Value {
    Value::String(vec![s.into()])
}

/// What an action or call runs next, `None` when `kind` is neither.
pub fn next_of(kind: &EventKind) -> Option<Option<u16>> {
    match kind {
        EventKind::Action { next, .. } | EventKind::SubFlow { next, .. } => Some(*next),
        _ => None,
    }
}

/// [`params_of`](super::params_of), to change.
pub fn params_mut(kind: &mut EventKind) -> &mut Params {
    match kind {
        EventKind::Action { params, .. }
        | EventKind::Switch { params, .. }
        | EventKind::SubFlow { params, .. }
        | EventKind::SubFlowSwitch { params, .. } => params,
        _ => unreachable!("only actions and calls are looked up"),
    }
}

/// [`held`](super::held), to change.
pub fn held_mut<'a>(params: &'a mut Params, key: &str) -> Option<&'a mut Value> {
    params.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
}
