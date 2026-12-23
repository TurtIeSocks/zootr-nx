//! A world as the search sees it: places, the edges between them, and what
//! each check and source asks, whatever they were built from.

use std::collections::{BTreeSet, HashSet};

use crate::rules::{Expr, Have, Need};
use crate::world::Era;

pub type Place = (String, Era);

#[derive(Clone)]
pub struct Edge {
    /// `None` for a warp, usable from any place in the destination's era.
    pub from: Option<usize>,
    pub to: usize,
    pub need: Need,
    /// The rule as its rule file writes it, when `need` is that rule alone:
    /// the check panel reads it. `None` where `need` is built up (a gate's
    /// flag, a dungeon's inside, its keys).
    pub words: Option<Expr>,
}

/// A check at one place. A dungeon check can be at both eras' copies.
#[derive(Clone)]
pub struct Location {
    pub hash: u64,
    pub place: usize,
    pub need: Need,
}

/// An item Link gets outside the shuffle, or a flag he sets in a room.
#[derive(Clone)]
pub struct Source {
    pub name: String,
    /// Reaching any one of them is enough.
    pub places: Vec<usize>,
    /// The item actor, or the flag as `#hash`.
    pub item: String,
    pub gives: Gives,
    pub need: Need,
    /// The rule as its file writes it, when `need` is that rule alone,
    /// as [`Edge::words`].
    pub words: Option<Expr>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives {
    Item,
    /// A room file's `[[flag]]`.
    Flag,
}

/// What Link can walk, collect and finish.
#[derive(Clone, Default)]
pub struct Graph {
    pub places: Vec<Place>,
    pub edges: Vec<Edge>,
    pub locations: Vec<Location>,
    pub sources: Vec<Source>,
    /// Each exit into the goal: its place and what it needs.
    pub(super) goal: Vec<(usize, Need)>,
    /// Where the new file starts.
    pub(super) start: usize,
}

/// Something collected in a playthrough.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Got {
    Check(u64),
    Source(usize),
}

/// What a playthrough collected.
pub struct Play {
    pub have: Have,
    /// What each round collected, everything reachable with what came before.
    pub rounds: Vec<Vec<Got>>,
    /// Every check reached.
    pub reached: HashSet<u64>,
    /// The round each of the world's locations was reached in, by index:
    /// a check's sphere at each of its eras.
    pub first: Vec<Option<usize>>,
}

impl Graph {
    /// Where the new file starts.
    pub fn start(&self) -> usize {
        self.start
    }

    /// Every item actor any rule here mentions.
    pub fn items(&self) -> BTreeSet<&str> {
        let mut out = BTreeSet::new();
        let edges = self.edges.iter().map(|e| &e.need);
        let checks = self.locations.iter().map(|l| &l.need);
        let sources = self.sources.iter().map(|s| &s.need);
        // The goal's own need too: some items are asked for nowhere else.
        let goal = self.goal.iter().map(|(_, n)| n);
        edges
            .chain(checks)
            .chain(sources)
            .chain(goal)
            .for_each(|n| n.items(&mut out));
        out
    }

    /// Each exit into the goal: its place and what it needs.
    pub fn goal(&self) -> &[(usize, Need)] {
        &self.goal
    }

    /// Whether Link reaches the goal with `have`.
    pub fn beaten(&self, have: &Have) -> bool {
        self.beaten_at(&self.seen(have), have)
    }

    /// Whether Link reaches the goal with `have` from the places `seen`.
    pub fn beaten_at(&self, seen: &[bool], have: &Have) -> bool {
        let era = |p: usize| self.places[p].1;
        self.goal
            .iter()
            .any(|(p, need)| seen[*p] && need.met(have, era(*p)))
    }
}
