//! A check's entry in the book: what it needs beyond reaching its place,
//! and how its kind's need joins that.

use super::rooms::Key;
use super::{Expr, Origin};
use crate::world::Era;

/// What a check needs beyond reaching its place.
#[derive(Clone)]
pub struct CheckEntry {
    pub name: String,
    /// Its rule wherever it's got, one of [`Self::parts`]' where they
    /// differ.
    pub needs: Expr,
    /// `needs` as its file spells it, before its words are the game's
    /// names. Of a room's check, its first copy's.
    pub written: String,
    /// Each part's own rule, where the live parts it's taken from don't
    /// share one.
    pub parts: Vec<PartRule>,
    /// Each map it stands in and the age it's got there, for a check that
    /// isn't a placed actor. Empty for one that is.
    pub places: Vec<(String, Era)>,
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

/// A check's rule in one part of a live map.
#[derive(Clone)]
pub struct PartRule {
    /// The map's node.
    pub node: String,
    /// Its room and part.
    pub part: (u32, Key),
    pub needs: Expr,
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
