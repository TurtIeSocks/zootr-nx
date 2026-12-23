//! Event flows, found and read, and what an event holds under a key.

use anyhow::{Context, Result};
use ounce_formats::{EventKind, Flowchart, Params, Value};
use ounce_romfs::{Romfs, files_with_suffix};

const DIR: &str = "Event/EventFlow";
const SUFFIX: &str = ".bfevfl.zs";

/// Every flowchart name, as the game spells it.
pub fn names(romfs: &Romfs) -> Result<Vec<String>> {
    files_with_suffix(&romfs.root().join(DIR), SUFFIX)?
        .iter()
        .map(|p| {
            Ok(romfs
                .rel(p)?
                .trim_start_matches(DIR)
                .trim_start_matches('/')
                .trim_end_matches(SUFFIX)
                .to_owned())
        })
        .collect()
}

/// A flowchart's romfs path.
pub fn rel(name: &str) -> String {
    format!("{DIR}/{name}{SUFFIX}")
}

/// The flowchart a romfs path `rel` names, the inverse of [`rel`].
pub fn name_of(rel: &str) -> Option<&str> {
    rel.strip_prefix(DIR)?
        .strip_prefix('/')?
        .strip_suffix(SUFFIX)
}

/// `rel`, plus the `.110` copy the update ships beside 13 flows, like a
/// cutscene's `NAME.110`. Which of the two the game loads isn't known, so
/// a rewrite of one goes to both.
pub fn copies(romfs: &Romfs, rel: &str) -> Vec<String> {
    let twin = rel
        .strip_suffix(SUFFIX)
        .map(|stem| format!("{stem}.110{SUFFIX}"))
        .filter(|twin| romfs.root().join(twin).is_file());
    std::iter::once(rel.to_owned()).chain(twin).collect()
}

/// `None` when the file only holds a cutscene timeline.
pub fn load(romfs: &Romfs, name: &str) -> Result<Option<Flowchart>> {
    let rel = rel(name);
    Flowchart::parse(&romfs.read(&rel)?).with_context(|| format!("parsing {rel}"))
}

/// `name`, which must be a flowchart rather than a cutscene timeline.
pub fn timeline(romfs: &Romfs, name: &str) -> Result<Flowchart> {
    load(romfs, name)?.with_context(|| timeline_error(name))
}

/// `data`, the bytes of flow `name`, parsed as [`timeline`] loads it.
pub fn parse(name: &str, data: &[u8]) -> Result<Flowchart> {
    Flowchart::parse(data)?.with_context(|| timeline_error(name))
}

fn timeline_error(name: &str) -> String {
    format!("{name} is a timeline")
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

/// What `params` holds under `key`.
pub fn held<'a>(params: &'a Params, key: &str) -> Option<&'a Value> {
    params.iter().find(|(k, _)| k == key).map(|(_, v)| v)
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
            ("Said".into(), Value::String(vec!["FakeEntry".into()])),
            ("Asked".into(), Value::Argument("FakeArgument".into())),
        ];
        assert_eq!(held(&params, "Two"), Some(&Value::Int(vec![7, 8])));
        assert_eq!(held(&params, "Three"), None);
        assert_eq!((int(&params, "One"), int(&params, "Two")), (Some(7), None));
        assert_eq!(literal(&params, "Said"), Some("FakeEntry"));
        assert_eq!(literal(&params, "Asked"), None);
    }
}
