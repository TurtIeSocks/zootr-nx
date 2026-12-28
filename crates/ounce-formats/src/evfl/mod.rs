//! BFEVFL event flows (`Event/EventFlow/*.bfevfl.zs`). Read, written back
//! byte for byte, and relinked in place.
//!
//! The header says version 4. The layout is otherwise Breath of the Wild's
//! version 3, with 0x30-byte events and 0x20-byte entry points. Every
//! pointer is an absolute u64 file offset, and every string is a u16 length
//! followed by the bytes. Of a timeline only the actors' names are read.
//!
//! Strings live in a pool, except a parameter's string values, which sit
//! right after the value.
//!
//! Two event types are new since BotW: a sub-flow call that branches on the
//! callee's return code (5), and the return itself (6).

mod edit;
mod read;
mod timeline;
mod write;

pub use read::relink;
pub use timeline::{rename_timeline_actor, timeline_actors};

const MAGIC: &[u8; 8] = b"BFEVFL\0\0";
const VERSION: [u8; 4] = [0, 4, 0, 0];
const ACTOR_LEN: usize = 0x38;
const EVENT_LEN: usize = 0x30;
const ENTRY_POINT_LEN: usize = 0x20;
const VAR_LEN: usize = 0x10;
const NONE: u16 = 0xFFFF;
/// Field offsets from an event's start, and its type codes.
mod ev {
    pub(super) const KIND: usize = 8;
    /// An action's, join's or sub-flow's next event, and a switch's or
    /// fork's case or branch count.
    pub(super) const NEXT: usize = 0xA;
    pub(super) const COUNT: usize = 0xA;
    /// An action's or switch's actor, a fork's join, a return's code.
    pub(super) const ACTOR: usize = 0xC;
    pub(super) const JOIN: usize = 0xC;
    pub(super) const CODE: usize = 0xC;
    /// An action's action or a switch's query.
    pub(super) const CALL: usize = 0xE;
    /// Parameters, or a fork's branch list.
    pub(super) const PARAMS: usize = 0x10;
    pub(super) const BRANCHES: usize = 0x10;
    pub(super) const CASES: usize = 0x18;
    pub(super) const SUB_FLOWCHART: usize = 0x18;
    pub(super) const SUB_ENTRY: usize = 0x20;
    pub(super) const SWITCH_FLOWCHART: usize = 0x20;
    pub(super) const SWITCH_ENTRY: usize = 0x28;

    pub(super) const ACTION: u8 = 0;
    pub(super) const SWITCH: u8 = 1;
    pub(super) const FORK: u8 = 2;
    pub(super) const JOIN_KIND: u8 = 3;
    pub(super) const SUB_FLOW: u8 = 4;
    pub(super) const SUB_FLOW_SWITCH: u8 = 5;
    pub(super) const RETURN: u8 = 6;
}
/// An entry point's first event, from its start.
const ENTRY_MAIN: usize = 0x1C;

#[derive(Debug, PartialEq)]
pub struct Flowchart {
    pub name: String,
    pub actors: Vec<Actor>,
    pub events: Vec<Event>,
    pub entry_points: Vec<EntryPoint>,
    /// The string pool in file order, which isn't sorted. Writing keeps it
    /// and appends new strings.
    pool: Vec<String>,
}

#[cfg(any(test, feature = "fixture"))]
impl Flowchart {
    /// A made-up flow with nothing in it.
    pub fn empty(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            actors: Vec::new(),
            events: Vec::new(),
            entry_points: Vec::new(),
            pool: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Actor {
    pub name: String,
    pub secondary_name: String,
    pub argument: String,
    pub argument_entry: Option<u16>,
    pub actions: Vec<String>,
    pub queries: Vec<String>,
    pub params: Params,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub name: String,
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventKind {
    Action {
        next: Option<u16>,
        actor: u16,
        action: u16,
        params: Params,
    },
    Switch {
        actor: u16,
        query: u16,
        params: Params,
        /// (query result, event to run).
        cases: Vec<(u32, u16)>,
    },
    Fork {
        join: u16,
        branches: Vec<u16>,
    },
    Join {
        next: Option<u16>,
    },
    SubFlow {
        next: Option<u16>,
        params: Params,
        /// Empty when the entry point is in this same flowchart.
        flowchart: String,
        entry_point: String,
    },
    /// A sub-flow call that picks its next event by the code the callee
    /// returns with.
    SubFlowSwitch {
        params: Params,
        flowchart: String,
        entry_point: String,
        /// (return code, event to run).
        cases: Vec<(u32, u16)>,
    },
    /// Ends a sub-flow with a code for the caller's `SubFlowSwitch`.
    Return {
        code: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntryPoint {
    pub name: String,
    pub main: Option<u16>,
    /// Variable definitions, each kept as its raw 16 bytes.
    pub vars: Vec<(String, [u8; VAR_LEN])>,
}

pub type Params = Vec<(String, Value)>;

/// Something that runs an event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link {
    /// An entry point, by its index in `entry_points`.
    Entry(usize),
    /// An action, join or sub-flow event's `next`.
    Next(u16),
    /// A switch's or a fork's `n`th case or branch: the event, then `n`.
    Branch(u16, usize),
    /// A fork's join, which `relink` can't move.
    Join(u16),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Argument(String),
    Container(Params),
    Int(Vec<i32>),
    Bool(Vec<bool>),
    Float(Vec<f32>),
    String(Vec<String>),
    ActorId { name: String, secondary: String },
}

impl Value {
    /// The single string an argument or one-element string holds.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Argument(s) => Some(s),
            Value::String(v) if v.len() == 1 => Some(&v[0]),
            _ => None,
        }
    }
}

impl EventKind {
    /// What a yes-or-no question answers for yes: the Bool is set, the item
    /// is held, the two are the same.
    pub const YES: u32 = 0;
    /// What it answers for no.
    pub const NO: u32 = 1;

    /// [`Self::YES`] or [`Self::NO`].
    pub const fn answer(yes: bool) -> u32 {
        match yes {
            true => Self::YES,
            false => Self::NO,
        }
    }

    /// Each answer of a question or of a call that branches, with the event
    /// it goes on to. Empty for any other event.
    pub fn cases(&self) -> &[(u32, u16)] {
        match self {
            Self::Switch { cases, .. } | Self::SubFlowSwitch { cases, .. } => cases,
            _ => &[],
        }
    }

    /// Where a question goes on `answer`.
    pub fn case(&self, answer: u32) -> Option<u16> {
        self.cases().iter().find(|c| c.0 == answer).map(|c| c.1)
    }

    /// Every event this one can run next: its next, its cases, or its
    /// branches and then their join. What a call runs isn't among them.
    pub fn after(&self) -> impl Iterator<Item = u16> + '_ {
        self.targets(0).map(|(_, to)| to)
    }

    /// Go on to `to` next. One that branches goes where its cases do, and
    /// stays as it is.
    pub fn set_next(&mut self, to: Option<u16>) {
        if let Some(next) = self.next_mut() {
            *next = to;
        }
    }

    /// What an event goes on to, `None` for one that ends or branches.
    fn next(&self) -> Option<u16> {
        match *self {
            Self::Action { next, .. } | Self::SubFlow { next, .. } | Self::Join { next } => next,
            _ => None,
        }
    }

    /// [`Self::next`], to change.
    fn next_mut(&mut self) -> Option<&mut Option<u16>> {
        match self {
            Self::Action { next, .. } | Self::SubFlow { next, .. } | Self::Join { next } => {
                Some(next)
            }
            _ => None,
        }
    }

    /// The events this one runs next, each with the link that runs it, in
    /// file order: a `next`, then cases or branches, then a fork's join.
    fn targets(&self, e: u16) -> impl Iterator<Item = (Link, u16)> + '_ {
        let (branches, join): (&[u16], _) = match self {
            EventKind::Fork { join, branches } => (branches, Some(*join)),
            _ => (&[], None),
        };
        let cases = self.cases().iter().map(|c| c.1);
        let branches = cases.chain(branches.iter().copied());
        self.next()
            .map(|to| (Link::Next(e), to))
            .into_iter()
            .chain(
                branches
                    .enumerate()
                    .map(move |(n, to)| (Link::Branch(e, n), to)),
            )
            .chain(join.map(|to| (Link::Join(e), to)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn actor(name: &str, actions: &[&str], params: Params) -> Actor {
        Actor {
            name: name.into(),
            secondary_name: String::new(),
            argument: String::new(),
            argument_entry: None,
            actions: actions.iter().map(|&a| a.into()).collect(),
            queries: vec!["Ask".into()],
            params,
        }
    }

    fn event(name: &str, kind: EventKind) -> Event {
        Event {
            name: name.into(),
            kind,
        }
    }

    /// Every event type, value type and table the writer handles.
    pub(super) fn sample() -> Flowchart {
        let values: Params = vec![
            ("Int".into(), Value::Int(vec![-3])),
            ("Bool".into(), Value::Bool(vec![true])),
            ("Float".into(), Value::Float(vec![1.5, 2.0, -0.25])),
            ("Text".into(), Value::String(vec!["odd".into()])),
            ("Arg".into(), Value::Argument("even".into())),
            (
                "Who".into(),
                Value::ActorId {
                    name: "Npc".into(),
                    secondary: String::new(),
                },
            ),
            (
                "Nested".into(),
                Value::Container(vec![("Inner".into(), Value::Int(vec![7]))]),
            ),
        ];
        let action = |next, action| EventKind::Action {
            next,
            actor: 0,
            action,
            params: values.clone(),
        };
        Flowchart {
            name: "Sample".into(),
            actors: vec![
                actor("Hero", &["Walk", "Talk"], values.clone()),
                actor("Door", &[], Vec::new()),
            ],
            events: vec![
                event("Event0", action(Some(1), 0)),
                event(
                    "Event1",
                    EventKind::Switch {
                        actor: 0,
                        query: 0,
                        params: Vec::new(),
                        cases: vec![(0, 2), (1, 5)],
                    },
                ),
                event(
                    "Event2",
                    EventKind::Fork {
                        join: 3,
                        branches: vec![4, 0],
                    },
                ),
                event("Event3", EventKind::Join { next: None }),
                event(
                    "Event4",
                    EventKind::SubFlow {
                        next: Some(3),
                        params: Vec::new(),
                        flowchart: "Other".into(),
                        entry_point: "Start".into(),
                    },
                ),
                event(
                    "Event5",
                    EventKind::SubFlowSwitch {
                        params: values.clone(),
                        flowchart: String::new(),
                        entry_point: "Inner".into(),
                        cases: vec![(1, 6)],
                    },
                ),
                event("Event6", EventKind::Return { code: 1 }),
            ],
            entry_points: vec![
                EntryPoint {
                    name: "Main".into(),
                    main: Some(0),
                    vars: Vec::new(),
                },
                EntryPoint {
                    name: "Inner".into(),
                    main: Some(6),
                    vars: vec![(
                        "Flag".into(),
                        [1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 3, 0, 0, 0, 0, 0],
                    )],
                },
            ],
            pool: Vec::new(),
        }
    }

    pub(super) fn reparse(flow: &Flowchart) -> Flowchart {
        Flowchart::parse(&flow.to_bytes()).unwrap().unwrap()
    }

    #[test]
    fn all_an_event_can_run_next_is_in_file_order() {
        let flow = sample();
        let after = |e: usize| flow.events[e].kind.after().collect::<Vec<_>>();
        assert_eq!(after(0), [1]);
        assert_eq!(after(1), [2, 5]);
        assert_eq!(after(2), [4, 0, 3], "the branches, then the join");
        assert_eq!(after(5), [6]);
        assert!(after(3).is_empty() && after(6).is_empty());
    }
}
