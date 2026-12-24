//! The search [`Fewest`] and [`sets::Sets`] share: the item sets that get
//! Link to each place, source and check.
//!
//! Each place and source carries up to `keep` item sets that get Link
//! there, none holding another, smallest first, the start's one empty.
//! Crossing an edge, or meeting a source's or a check's rule, adds what
//! the rule still lacks to each set at its start. A node takes what that
//! brings it while its sets improve, until nothing changes. Keeping `keep`
//! a node bounds the search, so a set may stand where a smaller one was
//! cut along the way.

use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};

use zootr_game::world::Era;

use super::fewest::Rule;
use super::*;
use crate::lang::flag_hash;

/// Items still to find, by actor, with how many copies, sorted by actor.
pub(super) type Set = Vec<(u16, u32)>;

fn size(s: &Set) -> u32 {
    s.iter().map(|(_, n)| n).sum()
}

fn copies(s: &Set, a: u16) -> u32 {
    s.binary_search_by_key(&a, |(b, _)| *b)
        .map_or(0, |i| s[i].1)
}

fn add(s: &mut Set, a: u16, n: u32) {
    match s.binary_search_by_key(&a, |(b, _)| *b) {
        Ok(i) => s[i].1 += n,
        Err(i) => s.insert(i, (a, n)),
    }
}

/// Both sets at once: each actor's larger count.
fn merge(a: &Set, b: &Set) -> Set {
    let mut out = a.clone();
    for &(x, n) in b {
        let have = copies(&out, x);
        if n > have {
            add(&mut out, x, n - have);
        }
    }
    out
}

/// `sets` smallest first, without repeats or any set that holds another,
/// at most `keep` of them. A `keep` of 1 takes the first of the smallest,
/// so a node keeps the set it has until a smaller one comes.
fn minimal<S: Borrow<Set>>(sets: impl Iterator<Item = S>, keep: usize) -> Vec<S> {
    if keep == 1 {
        return sets.min_by_key(|s| size(s.borrow())).into_iter().collect();
    }
    let mut sets: Vec<S> = sets.collect();
    sets.sort_by(|a, b| {
        let (a, b) = (a.borrow(), b.borrow());
        (size(a), a).cmp(&(size(b), b))
    });
    let mut out: Vec<S> = Vec::new();
    for s in sets {
        if out.len() == keep {
            break;
        }
        // Smallest first, so any set `s` holds, itself too, is already out.
        if !out.iter().any(|o| within(o.borrow(), s.borrow())) {
            out.push(s);
        }
    }
    out
}

/// Whether `b` holds every copy `a` asks.
fn within(a: &Set, b: &Set) -> bool {
    a.iter().all(|&(x, n)| copies(b, x) >= n)
}

/// One search: what Link holds, and each node's sets so far. Its rules, the
/// `f` each step takes, stay with whoever holds it.
pub(super) struct Search {
    keep: usize,
    /// Copies held, by actor.
    held: Vec<u32>,
    /// Copies there are to find, by actor.
    pool: Vec<u32>,
    /// By source, what it gives when it's held back, by its number in
    /// [`Fewest::names`]: reaching it still leaves that to get or do.
    withheld: Vec<Option<u16>>,
    flags: HashSet<u32>,
    places: Vec<Vec<Set>>,
    sources: Vec<Vec<Set>>,
}

impl Search {
    /// A search of `world` holding `have`, keeping `keep` sets a node.
    /// `pool` and `withheld` are [`Fewest::count_in`]'s.
    pub(super) fn new(
        world: &Graph,
        f: &Fewest,
        have: &Have,
        pool: &HashMap<&str, u32>,
        withheld: &dyn Fn(&Source) -> bool,
        keep: usize,
    ) -> Self {
        let number = |s: &Source| f.names.iter().position(|n| *n == s.item);
        Self {
            held: f.held(have),
            pool: f.pool(pool),
            withheld: (world.sources.iter())
                .map(|s| withheld(s).then(|| number(s)).flatten().map(|a| a as u16))
                .collect(),
            flags: have.flags().iter().filter_map(|f| flag_hash(f)).collect(),
            places: vec![vec![]; world.places.len()],
            sources: vec![vec![]; world.sources.len()],
            keep,
        }
    }

    /// The sets that get each check `asked` picks, smallest first, once
    /// settled. A check no items get has none.
    pub(super) fn found(
        &self,
        world: &Graph,
        f: &Fewest,
        asked: impl Fn(u64) -> bool,
    ) -> HashMap<u64, Vec<Set>> {
        let mut out: HashMap<u64, Vec<Set>> = HashMap::new();
        let locations = world.locations.iter().zip(&f.locations);
        for (l, rule) in locations.filter(|(l, _)| asked(l.hash)) {
            let new = self.over(f, rule, world.places[l.place].1, &self.places[l.place]);
            if !new.is_empty() {
                out.entry(l.hash).or_default().extend(new);
            }
        }
        for sets in out.values_mut() {
            *sets = minimal(sets.drain(..), self.keep);
        }
        out
    }

    /// What `old` becomes with `new` brought to it, if it changes.
    fn better(&self, old: &[Set], new: Vec<Set>) -> Option<Vec<Set>> {
        let joined = minimal(old.iter().chain(&new), self.keep);
        (!joined.iter().copied().eq(old)).then(|| joined.into_iter().cloned().collect())
    }

    /// From the places `from`, passes sets along edges and into sources
    /// until none improves, into no place `inside` refuses. A pass asks
    /// again only what a node that changed in the last one feeds.
    pub(super) fn settle(
        &mut self,
        world: &Graph,
        f: &Fewest,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
    ) {
        from.iter().for_each(|&p| self.places[p] = vec![Set::new()]);
        let mut places_moved = vec![true; world.places.len()];
        let mut sources_moved = vec![true; world.sources.len()];
        // One set a node also asks what this pass has just changed. With
        // more, the order would decide what a full node cuts.
        let one = self.keep == 1;
        let mut by_era: [Vec<Set>; 2] = [vec![], vec![]];
        loop {
            let mut era_moved = [false; 2];
            for (p, moved) in places_moved.iter().enumerate() {
                era_moved[world.places[p].1 as usize] |= moved;
            }
            for era in Era::BOTH {
                if era_moved[era as usize] {
                    let sets = (self.places.iter().enumerate())
                        .filter(|(p, _)| world.places[*p].1 == era)
                        .flat_map(|(_, s)| s);
                    by_era[era as usize] = minimal(sets, self.keep).into_iter().cloned().collect();
                }
            }
            let mut places_now = vec![false; world.places.len()];
            let mut sources_now = vec![false; world.sources.len()];
            let asked = |asks: &[usize], now: &[bool]| {
                (asks.iter()).any(|&s| sources_moved[s] || (one && now[s]))
            };
            for (e, (rule, asks)) in world.edges.iter().zip(f.edges.iter().zip(&f.edge_asks)) {
                if !inside(e.to) {
                    continue;
                }
                let (bases, era, moved) = match e.from {
                    Some(from) => {
                        let moved = places_moved[from] || (one && places_now[from]);
                        (&self.places[from], world.places[from].1, moved)
                    }
                    None => {
                        let era = world.places[e.to].1;
                        (&by_era[era as usize], era, era_moved[era as usize])
                    }
                };
                if !moved && !asked(asks, &sources_now) {
                    continue;
                }
                let new = self.over(f, rule, era, bases);
                if let Some(sets) = self.better(&self.places[e.to], new) {
                    self.places[e.to] = sets;
                    places_now[e.to] = true;
                }
            }
            for (i, s) in world.sources.iter().enumerate() {
                let moved = s.places.iter().any(|&p| places_moved[p] || places_now[p]);
                if !moved && !asked(&f.source_asks[i], &sources_now) {
                    continue;
                }
                let mut new: Vec<Set> = (s.places.iter())
                    .flat_map(|&p| self.over(f, &f.sources[i], world.places[p].1, &self.places[p]))
                    .collect();
                if let Some(a) = self.withheld[i] {
                    new.iter_mut().for_each(|s| *s = merge(s, &vec![(a, 1)]));
                }
                if let Some(sets) = self.better(&self.sources[i], new) {
                    self.sources[i] = sets;
                    sources_now[i] = true;
                }
            }
            if !places_now.contains(&true) && !sources_now.contains(&true) {
                break;
            }
            (places_moved, sources_moved) = (places_now, sources_now);
        }
    }

    /// Each way to meet `rule` in `era` from any of `bases`.
    fn over(&self, f: &Fewest, rule: &Rule, era: Era, bases: &[Set]) -> Vec<Set> {
        (bases.iter())
            .flat_map(|b| self.cost(f, rule, era, b))
            .collect()
    }

    /// Each way to meet `rule` in `era` from `base`: `base` plus what it
    /// still lacks. Empty when nothing meets it yet.
    fn cost(&self, f: &Fewest, rule: &Rule, era: Era, base: &Set) -> Vec<Set> {
        match rule {
            Rule::Always => vec![base.clone()],
            Rule::Never | Rule::Flag(None) => vec![],
            Rule::Era(e) if *e == era => vec![base.clone()],
            Rule::Era(_) => vec![],
            Rule::Flag(Some(h)) if self.flags.contains(h) => vec![base.clone()],
            Rule::Flag(Some(h)) => {
                let by = f.by_flag.get(h).map_or(&[][..], Vec::as_slice);
                let sets = (by.iter())
                    .flat_map(|&s| &self.sources[s])
                    .map(|s| merge(base, s));
                minimal(sets, self.keep)
            }
            Rule::Items(actors, count) => self.items(f, actors, *count, base),
            Rule::All(rules) => {
                let Some((first, rest)) = rules.split_first() else {
                    return vec![base.clone()];
                };
                rest.iter()
                    .fold(self.cost(f, first, era, base), |sets, r| match &sets[..] {
                        // One set's ways are minimal as they come.
                        [set] => self.cost(f, r, era, set),
                        _ => minimal(self.over(f, r, era, &sets).into_iter(), self.keep),
                    })
            }
            Rule::Any(rules) => {
                let sets = rules.iter().flat_map(|r| self.cost(f, r, era, base));
                minimal(sets, self.keep)
            }
        }
    }

    /// Each way to make `count` of `actors` from `base`: the copies it
    /// lacks found, spread over the actors each way there's room for, or
    /// from the sources that give them. One missing copy takes any one
    /// source's sets. More, or a search for one set, take the cheapest
    /// sources first.
    fn items(&self, f: &Fewest, actors: &[u16], count: u32, base: &Set) -> Vec<Set> {
        let got: u32 = (actors.iter())
            .map(|&a| self.held[a as usize].saturating_add(copies(base, a)))
            .fold(0, u32::saturating_add);
        if got >= count {
            return vec![base.clone()];
        }
        let missing = count - got;
        let mut out = Vec::new();
        self.spread(base, actors, missing, &mut out);
        // A source already reached is in what Link holds.
        let mut given: Vec<&Set> = (actors.iter())
            .flat_map(|&a| &f.by_item[a as usize])
            .flat_map(|&s| &self.sources[s])
            .filter(|s| !s.is_empty())
            .collect();
        match missing {
            1 if self.keep > 1 => out.extend(given.iter().map(|s| merge(base, s))),
            _ => {
                given.sort_by_key(|s| size(s));
                let mut set = base.clone();
                for (k, s) in given.into_iter().take(missing as usize).enumerate() {
                    set = merge(&set, s);
                    let mut found = Vec::new();
                    self.spread(&set, actors, missing - k as u32 - 1, &mut found);
                    out.extend(found.into_iter().take(1));
                }
            }
        }
        minimal(out.into_iter(), self.keep)
    }

    /// Into `out`, `set` with `need` more copies spread over `actors`, each
    /// way the pool has room for, up to `keep` ways.
    fn spread(&self, set: &Set, actors: &[u16], need: u32, out: &mut Vec<Set>) {
        if need == 0 {
            out.push(set.clone());
            return;
        }
        let Some((&a, rest)) = actors.split_first() else {
            return;
        };
        let room = |a: u16| self.pool[a as usize].saturating_sub(copies(set, a));
        let later = rest.iter().map(|&a| room(a)).fold(0, u32::saturating_add);
        for take in (need.saturating_sub(later)..=room(a).min(need)).rev() {
            if take == 0 {
                self.spread(set, rest, need, out);
            } else {
                let mut with = set.clone();
                add(&mut with, a, take);
                self.spread(&with, rest, need - take, out);
            }
            if out.len() >= self.keep {
                break;
            }
        }
    }
}
