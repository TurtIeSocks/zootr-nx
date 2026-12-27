//! A world as the search sees it: places, the edges between them, and what
//! each check and source asks, whatever they were built from.

use std::collections::{BTreeSet, HashSet};

use zootr_game::world::Era;

use super::{Have, Need};
use crate::lang::Expr;

/// A part of the world at one age: its name and the era.
pub type Place = (String, Era);

/// A way from one place to another, and what it asks.
#[derive(Clone, Debug, PartialEq)]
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
#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub hash: u64,
    pub place: usize,
    pub need: Need,
    /// The rule its rule file gives it there, as written: the check panel
    /// reads it. `need` can ask more: keys, a price, what breaks a rock.
    pub words: Option<Expr>,
    /// The rules `need` asks beside `words`, as written: the soul of
    /// each person it rests on.
    pub also: Vec<Expr>,
    /// What `need` asks past `words`, `also` and its part's small keys,
    /// each in one `All`: its holder's presence flag, a price, its kind's
    /// word, a puzzle's silver rupees, and all of it where no rule file
    /// gives it one. What's met with nothing in hand is left out, and
    /// `None` is where that leaves nothing.
    pub more: Option<Need>,
}

/// An item Link gets outside the shuffle, or a flag he sets in a room.
#[derive(Clone, Debug, PartialEq)]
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

/// What a source's `item` names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives {
    Item,
    /// A room file's `[[flag]]`.
    Flag,
}

/// What Link can walk, collect and finish.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graph {
    pub places: Vec<Place>,
    pub edges: Vec<Edge>,
    pub locations: Vec<Location>,
    pub sources: Vec<Source>,
    /// Each exit into the goal: its place and what it needs.
    pub goal: Vec<(usize, Need)>,
    /// Where the new file starts.
    pub start: usize,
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
