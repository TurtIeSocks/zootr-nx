//! What a flow's event holds under a key: its params, read and set.

use anyhow::{Context, Result};
use ounce_formats::{EventKind, Flowchart, Params, Value};

/// Set `params`' existing `key`.
pub fn set(params: &mut Params, key: &str, value: Value) -> Result<()> {
    *held_mut(params, key).with_context(|| format!("no {key} param"))? = value;
    Ok(())
}

/// A one-string param value.
pub fn string(s: &str) -> Value {
    Value::String(vec![s.into()])
}

/// An action's, query's or call's params.
pub fn params_of(kind: &EventKind) -> Option<&Params> {
    match kind {
        EventKind::Action { params, .. }
        | EventKind::Switch { params, .. }
        | EventKind::SubFlow { params, .. }
        | EventKind::SubFlowSwitch { params, .. } => Some(params),
        _ => None,
    }
}

/// [`params_of`], to change.
pub fn params_mut(kind: &mut EventKind) -> &mut Params {
    match kind {
        EventKind::Action { params, .. }
        | EventKind::Switch { params, .. }
        | EventKind::SubFlow { params, .. }
        | EventKind::SubFlowSwitch { params, .. } => params,
        _ => unreachable!("only actions and calls are looked up"),
    }
}

/// What `params` holds under `key`.
pub fn held<'a>(params: &'a Params, key: &str) -> Option<&'a Value> {
    params.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// [`held`], to change.
pub fn held_mut<'a>(params: &'a mut Params, key: &str) -> Option<&'a mut Value> {
    params.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// What event `at` of `flow` holds under `key`.
pub fn held_at<'a>(flow: &'a Flowchart, at: u16, key: &str) -> Option<&'a Value> {
    held(params_of(&flow.events[at as usize].kind)?, key)
}

/// The string `params` holds under `key`.
pub fn param<'a>(params: &'a Params, key: &str) -> Option<&'a str> {
    held(params, key)?.as_str()
}

/// `params`' `key` when it's a plain string, not an argument.
pub fn literal<'a>(params: &'a Params, key: &str) -> Option<&'a str> {
    match held(params, key)? {
        Value::String(s) => s.first().map(String::as_str),
        _ => None,
    }
}

/// The single int `params` holds under `key`.
pub fn int(params: &Params, key: &str) -> Option<i32> {
    match held(params, key)? {
        Value::Int(v) if v.len() == 1 => Some(v[0]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_param_is_read_by_its_key_and_kind() {
        let params: Params = vec![
            ("One".into(), Value::Int(vec![7])),
            ("Two".into(), Value::Int(vec![7, 8])),
            ("Said".into(), string("FakeEntry")),
            ("Asked".into(), Value::Argument("FakeArgument".into())),
        ];
        assert_eq!(held(&params, "Two"), Some(&Value::Int(vec![7, 8])));
        assert_eq!(held(&params, "Three"), None);
        assert_eq!((int(&params, "One"), int(&params, "Two")), (Some(7), None));
        assert_eq!(literal(&params, "Said"), Some("FakeEntry"));
        assert_eq!(literal(&params, "Asked"), None);
    }
}
