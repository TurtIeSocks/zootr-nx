//! The calls into event flows a gift's grant goes through.

use std::fmt;

use crate::known::{EntryName, FlowName, entry, flow, scene};

/// A call into an event flow, `Flowchart::Entry`, or `::Entry` for one in the
/// same flow.
#[derive(Clone, Copy)]
pub struct Call(pub Option<&'static FlowName>, pub &'static EntryName);

impl fmt::Display for Call {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.0 {
            Some(flow) => write!(f, "{flow}::{}", self.1),
            None => write!(f, "::{}", self.1),
        }
    }
}

/// `calls` joined by `|`, as a message or a hash says them.
pub fn said(calls: &[Call]) -> String {
    let said: Vec<_> = calls.iter().map(Call::to_string).collect();
    said.join("|")
}

pub const fn call(flow: &'static FlowName, entry: &'static EntryName) -> Call {
    Call(Some(flow), entry)
}

pub const fn local(entry: &'static EntryName) -> Call {
    Call(None, entry)
}

/// A call into the getting flow.
pub const fn get(entry: &'static EntryName) -> Call {
    call(scene::SY_GET_IN_EVENT, entry)
}

/// The getting sub-flows every NPC gift goes through.
pub const GET: Call = get(entry::GET_IN_EVENT);

pub const GET_QUIETLY: Call = get(entry::GET_IN_EVENT_NOT_TURN_NOT_NPC);

pub const HAND_OVER: Call = call(
    flow::NPC_COMMON,
    entry::NPC_COMMON_HAND_OVER_NPC_TO_PLAYER_NO_DISPLAY,
);

/// The fishing pond's two prize paths, a plain win and a new record.
pub const FISHING: [Call; 2] = [HAND_OVER, get(entry::GET_IN_EVENT_NOT_TURN)];

/// How three Great Fairies hand over their gift.
pub const FAIRY: Call = get(entry::GET_IN_EVENT_DEMO_NOT_LOOKAT_OBJECT_ENTRY);

/// The plain grant with a get window, by item name.
pub const POUCH_GRANT: Call = call(
    flow::GET_POUCH_CONTENT,
    entry::GET_POUCH_CONTENT_BY_ACTOR_NAME,
);
