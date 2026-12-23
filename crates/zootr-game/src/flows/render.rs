//! A flow in a greppable form, and the strings it holds.

use std::fmt::Write;

use ounce_formats::{EventKind, Flowchart, Params, Value};

pub fn value(v: &Value) -> String {
    let list = |items: Vec<String>| match items.len() {
        1 => items.into_iter().next().unwrap(),
        _ => format!("[{}]", items.join(", ")),
    };
    match v {
        Value::Argument(s) => format!("${s}"),
        Value::Container(p) => format!("{{{}}}", params(p)),
        Value::Int(v) => list(v.iter().map(i32::to_string).collect()),
        Value::Bool(v) => list(v.iter().map(bool::to_string).collect()),
        Value::Float(v) => list(v.iter().map(f32::to_string).collect()),
        Value::String(v) => list(v.iter().map(|s| format!("{s:?}")).collect()),
        Value::ActorId { name, secondary } => format!("<{name} {secondary}>"),
    }
}

pub fn params(p: &Params) -> String {
    p.iter()
        .map(|(k, v)| format!("{k}={}", value(v)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn next(n: &Option<u16>) -> String {
    n.map_or("end".into(), |n| format!("#{n}"))
}

/// One line per entry point and per event.
pub fn render(flow: &Flowchart) -> String {
    let mut out = String::new();
    for ep in &flow.entry_points {
        let calls: Vec<String> = flow
            .calls_from(ep.main)
            .iter()
            .map(|e| format!("#{e}"))
            .collect();
        let calls = match calls.is_empty() {
            true => String::new(),
            false => format!(" (calls {})", calls.join(" ")),
        };
        let vars: Vec<&str> = ep.vars.iter().map(|(n, _)| n.as_str()).collect();
        let vars = match vars.is_empty() {
            true => String::new(),
            false => format!("({})", vars.join(" ")),
        };
        let main = next(&ep.main);
        writeln!(out, "entry {}{vars} -> {main}{calls}", ep.name).unwrap();
    }
    for (i, e) in flow.events.iter().enumerate() {
        let line = match &e.kind {
            EventKind::Action {
                next: n,
                actor,
                action,
                params: p,
            } => {
                let a = flow.actor_of(*actor);
                format!(
                    "{}.{}({}) -> {}",
                    a.name,
                    a.actions[*action as usize],
                    params(p),
                    next(n)
                )
            }
            EventKind::Switch {
                actor,
                query,
                params: p,
                cases,
            } => {
                let a = flow.actor_of(*actor);
                let cases: Vec<_> = cases.iter().map(|(v, e)| format!("{v}:#{e}")).collect();
                format!(
                    "{}.{}({})? {}",
                    a.name,
                    a.queries[*query as usize],
                    params(p),
                    cases.join(" ")
                )
            }
            EventKind::Fork { join, branches } => {
                let b: Vec<_> = branches.iter().map(|b| format!("#{b}")).collect();
                format!("fork {} join #{join}", b.join(" "))
            }
            EventKind::Join { next: n } => format!("join -> {}", next(n)),
            EventKind::SubFlow {
                next: n,
                params: p,
                flowchart,
                entry_point,
            } => {
                format!(
                    "call {flowchart}::{entry_point}({}) -> {}",
                    params(p),
                    next(n)
                )
            }
            EventKind::SubFlowSwitch {
                params: p,
                flowchart,
                entry_point,
                cases,
            } => {
                let cases: Vec<_> = cases.iter().map(|(v, e)| format!("{v:#x}:#{e}")).collect();
                format!(
                    "call {flowchart}::{entry_point}({})? {}",
                    params(p),
                    cases.join(" ")
                )
            }
            EventKind::Return { code } => format!("return {code:#x}"),
        };
        writeln!(out, "#{i} {line}").unwrap();
    }
    out
}

/// Every string a flowchart holds: its name, entry points, sub-flow
/// targets and string params, nested containers included.
pub fn strings(flow: &Flowchart) -> Vec<&str> {
    fn collect<'a>(p: &'a Params, out: &mut Vec<&'a str>) {
        for (_, v) in p {
            match v {
                Value::String(s) => out.extend(s.iter().map(String::as_str)),
                Value::Container(c) => collect(c, out),
                _ => {}
            }
        }
    }
    let mut out = vec![flow.name.as_str()];
    out.extend(flow.entry_points.iter().map(|e| e.name.as_str()));
    for e in &flow.events {
        match &e.kind {
            EventKind::Action { params, .. } | EventKind::Switch { params, .. } => {
                collect(params, &mut out)
            }
            EventKind::SubFlow {
                params,
                flowchart,
                entry_point,
                ..
            }
            | EventKind::SubFlowSwitch {
                params,
                flowchart,
                entry_point,
                ..
            } => {
                collect(params, &mut out);
                out.extend([flowchart.as_str(), entry_point.as_str()]);
            }
            _ => {}
        }
    }
    out
}
