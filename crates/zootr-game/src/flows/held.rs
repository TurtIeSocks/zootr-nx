//! What a flow's event holds under a key, set. Reading it is `zootr-raw`'s.

use anyhow::{Context, Result};
use ounce_formats::{EventKind, Params, Value};

/// Set `params`' existing `key`.
pub fn set(params: &mut Params, key: &str, value: Value) -> Result<()> {
    *held_mut(params, key).with_context(|| format!("no {key} param"))? = value;
    Ok(())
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
