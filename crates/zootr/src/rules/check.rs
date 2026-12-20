//! A check's entry in the book: what it needs beyond reaching its place,
//! and how its kind's need joins that.

use super::{Expr, Origin};
use crate::world::Era;

/// What a check needs beyond reaching its place.
pub struct CheckEntry {
    pub name: String,
    pub needs: Expr,
    /// Set for checks that aren't placed actors.
    pub place: Option<(String, Era)>,
    /// The region of its map it stands in, when the map has regions and
    /// it isn't in the map's own.
    pub region: Option<String>,
    /// Dealt only with a setting on.
    pub optional: bool,
    /// From a live room file, which already measured what reaches it.
    pub room: bool,
    /// How its kind's need joins its rule.
    pub takes: Takes,
    /// Why the quest gate audit may pass a gate the rule names no word for.
    pub quest_gate_ok: Option<String>,
    /// Its `[[check]]`: the hand rule's, or the live room file's.
    pub origin: Origin,
}

/// How a check's kind's need joins its rule (hand-owned places spec, A1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// A hand rule, or a room's in a place derive writes: its kind's word
    /// is added where the room didn't measure it (`logic::added::kind`).
    Measured,
    /// A moved place's check with a rule of its own, which replaces its
    /// kind's need.
    Own,
    /// A moved place's check with no rule of its own: its kind's need is
    /// its rule.
    Kind,
}
