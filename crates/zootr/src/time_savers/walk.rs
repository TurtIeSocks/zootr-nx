//! A first pass through a flow, for the tests: from an entry point, each
//! GameData question answered from the Bools and Ints the pass has set so
//! far (an Int's branch takes the case of its value), every other
//! question by its first case unless told otherwise.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use ounce_formats::{EventKind, Flowchart, Params, Value};

use crate::flows::{self, EQUAL, GAME_DATA, GREATER, LESS};
use crate::known::{Name, field, flow};

pub(super) struct Walk<'a> {
    pub flow: &'a Flowchart,
    /// The Bools set so far.
    pub bools: BTreeSet<String>,
    /// The Ints set so far. One never set reads 0.
    pub ints: BTreeMap<String, i32>,
    /// Answers to other questions, by query name.
    pub answers: Vec<(&'static str, u32)>,
    /// The BoolExps the walk holds true or false. Others take the first
    /// case.
    pub exps: BTreeMap<String, bool>,
    /// The local entries whose calls end the walk's talk, as a menu's.
    pub ends: Vec<&'static str>,
    /// Every event run, in order.
    pub ran: Vec<u16>,
}

impl<'a> Walk<'a> {
    pub fn new(flow: &'a Flowchart) -> Self {
        Self {
            flow,
            bools: BTreeSet::new(),
            ints: BTreeMap::new(),
            answers: Vec::new(),
            ends: Vec::new(),
            exps: BTreeMap::new(),
            ran: Vec::new(),
        }
    }

    /// Run entry point `entry` to its end. Returns its code, if it ends on
    /// one.
    pub fn run(&mut self, entry: &str) -> Option<u32> {
        let start = (self.flow.entry_points.iter())
            .find(|e| e.name == entry)
            .unwrap_or_else(|| panic!("{} has no entry {entry}", self.flow.name));
        self.from(start.main)
    }

    /// The calls run so far that name `item`, in order.
    pub fn given(&self, item: &str) -> Vec<u16> {
        let names = |p: &Params| p.iter().any(|(_, v)| v.as_str() == Some(item));
        (self.ran.iter().copied())
            .filter(|&e| match &self.flow.events[e as usize].kind {
                EventKind::SubFlow { params, .. } => names(params),
                _ => false,
            })
            .collect()
    }

    fn from(&mut self, mut at: Option<u16>) -> Option<u32> {
        let flow = self.flow;
        while let Some(e) = at {
            self.ran.push(e);
            assert!(self.ran.len() < 100_000, "{} runs in a loop", flow.name);
            let kind = &flow.events[e as usize].kind;
            at = match kind {
                EventKind::Action {
                    next,
                    actor,
                    action,
                    params,
                } => {
                    self.act(&flow.actor_of(*actor).actions[*action as usize], params);
                    *next
                }
                EventKind::Switch {
                    actor,
                    query,
                    params,
                    cases,
                } => {
                    let asked = self.ask(&flow.actor_of(*actor).queries[*query as usize], params);
                    let answer = asked.unwrap_or(cases[0].0);
                    kind.case(answer)
                }
                EventKind::Fork { join, branches } => {
                    for &b in branches {
                        self.from(Some(b));
                    }
                    Some(*join)
                }
                EventKind::Join { next } => *next,
                EventKind::SubFlow {
                    next,
                    flowchart,
                    entry_point,
                    ..
                } => {
                    if !flows::is_local(flow, flowchart) {
                        *next
                    } else if self.ends.contains(&entry_point.as_str()) {
                        None
                    } else {
                        self.run(entry_point);
                        *next
                    }
                }
                EventKind::SubFlowSwitch {
                    flowchart,
                    entry_point,
                    cases,
                    ..
                } => {
                    let code = match flows::is_local(flow, flowchart) {
                        true => self.run(entry_point),
                        false => None,
                    };
                    let to = code.and_then(|code| kind.case(code));
                    to.or(cases.first().map(|c| c.1))
                }
                EventKind::Return { code } => return Some(*code),
            };
        }
        None
    }

    fn act(&mut self, action: &str, params: &Params) {
        let name = flows::param(params, GAME_DATA).map(str::to_owned);
        let value = params.iter().find(|(k, _)| k == field::VALUE.get());
        let is = |n: &Name| action == n.get();
        match (name, value.map(|(_, v)| v)) {
            (Some(name), Some(Value::Bool(b))) if is(flow::EVENT_TRIGGER_SET_GAME_DATA_BOOL) => {
                match b[0] {
                    true => self.bools.insert(name),
                    false => self.bools.remove(&name),
                };
            }
            (Some(name), Some(Value::Int(v))) if is(flow::EVENT_TRIGGER_SET_GAME_DATA_INT) => {
                self.ints.insert(name, v[0]);
            }
            (Some(name), Some(Value::Int(v)))
                if is(flow::EVENT_TRIGGER_ADD_OR_SUB_GAME_DATA_INT) =>
            {
                *self.ints.entry(name).or_default() += v[0];
            }
            _ if is(flow::EVENT_TRIGGER_SUB_GAME_DATA_INT) => {
                let (a, b) = (
                    flows::param(params, field::GAME_DATA_A).unwrap().to_owned(),
                    flows::param(params, field::GAME_DATA_B).unwrap(),
                );
                let b = self.ints.get(b).copied().unwrap_or_default();
                *self.ints.entry(a).or_default() -= b;
            }
            _ => {}
        }
    }

    fn ask(&self, query: &str, params: &Params) -> Option<u32> {
        let name = flows::param(params, GAME_DATA);
        if query == flow::EVENT_QUERY_IS_GAME_DATA_BOOL.get() {
            return Some(EventKind::answer(self.bools.contains(name?)));
        }
        if query == flow::EVENT_QUERY_IS_GAME_DATA_BOOL_EXP.get()
            && let Some(&held) = self.exps.get(name?)
        {
            return Some(EventKind::answer(held));
        }
        if query == flow::EVENT_QUERY_IS_GAME_DATA_INT.get() {
            let held = self.ints.get(name?).copied().unwrap_or_default();
            return Some(match held.cmp(&flows::int(params, field::VALUE)?) {
                Ordering::Less => LESS,
                Ordering::Equal => EQUAL,
                Ordering::Greater => GREATER,
            });
        }
        if query == flow::EVENT_QUERY_GAME_DATA_INT_BRANCH.get() {
            let held = self.ints.get(name?).copied().unwrap_or_default();
            return u32::try_from(held).ok();
        }
        (self.answers.iter())
            .find(|(q, _)| *q == query)
            .map(|&(_, a)| a)
    }
}
