//! Needs as the item sets that meet them, for the scorer: two needs written
//! in different words are the same when the same items meet them
//! (`explore-well` against `hover-jump`, a child holding no Iron Boots).

use std::collections::{BTreeMap, BTreeSet};

use crate::logic::benchmark::{minimal, ways};
use crate::logic::nothing::Set;
use crate::map::zone_links::{Needs, Parts};
use crate::progressive::Lines;
use crate::rules::rooms::LOCK;
use crate::rules::{Book, Ctx, Expr, parse, vocab};
use crate::world::Era;

/// Sets a node keeps on a path: past this the path's need reads as many.
const MOST: usize = 64;

/// The abilities the maintainer's drawn needs take as shuffled.
const SHUFFLED: [&str; 2] = ["shuffle-swim=on", "shuffle-jump=on"];

/// What the maintainer's sheet writes for every small-key door. Derive
/// names each door (`lock:<id>`), which counts as it.
const KEY: &str = "key";

/// Sets [`text`] prints, the rest counted.
const SHOWN: usize = 4;

/// Needs at one era with every toggle off but the shuffled abilities and
/// every bag on its line, so each word asks for its item: `swim` the
/// Bronze Scale, `jump` the Feather.
pub(super) struct Meets {
    book: Book,
    ctx: Ctx,
    era: Era,
}

impl Meets {
    pub fn new(era: Era) -> anyhow::Result<Self> {
        Ok(Self {
            book: Book::load()?,
            ctx: Ctx {
                lines: Lines::widest(true),
                on: SHUFFLED.iter().map(|w| w.to_string()).collect(),
                ..Ctx::for_checks()
            },
            era,
        })
    }

    /// The smallest sets meeting `text`. A word the book doesn't know
    /// (`key`, a word derive made up) stands for itself.
    pub fn of(&self, text: &str) -> Vec<Set> {
        match parse(text) {
            Ok(expr) => self.expr(&expr),
            Err(_) => vec![atom(text)],
        }
    }

    fn expr(&self, expr: &Expr) -> Vec<Set> {
        match expr {
            Expr::Word(word) if word.starts_with(LOCK) => vec![atom(KEY)],
            Expr::Word(word) => (self.book.resolve(word, &self.ctx).ok())
                .and_then(|need| ways(&need, self.era).ok())
                .unwrap_or_else(|| vec![atom(word)]),
            Expr::All(exprs) => {
                (exprs.iter()).fold(vec![Set::default()], |out, e| both(&out, &self.expr(e)))
            }
            Expr::Any(exprs) => minimal(exprs.iter().flat_map(|e| self.expr(e)).collect()),
        }
    }
}

/// A word as an item of its own.
fn atom(word: &str) -> Set {
    Set {
        items: BTreeMap::from([(word.to_owned(), 1)]),
        ..Set::default()
    }
}

/// Each set of `a` with each of `b`, the smallest kept.
fn both(a: &[Set], b: &[Set]) -> Vec<Set> {
    let joined = (a.iter()).flat_map(|x| b.iter().map(move |y| x.clone().and(y.clone())));
    let mut out = minimal(joined.collect());
    out.truncate(MOST);
    out
}

/// What a path from `a` to `b` over `ways` needs: the smallest sets that
/// open every way along one path. Empty when none reaches it.
pub(super) fn path(ways: &BTreeMap<(usize, usize), Vec<Set>>, a: usize, b: usize) -> Vec<Set> {
    let mut at: BTreeMap<usize, Vec<Set>> = BTreeMap::from([(a, vec![Set::default()])]);
    loop {
        let mut grew = false;
        for (&(from, to), need) in ways {
            let Some(here) = at.get(&from) else {
                continue;
            };
            let more = both(here, need);
            let there = at.entry(to).or_default();
            let mut joined = minimal(there.iter().cloned().chain(more).collect());
            joined.truncate(MOST);
            if !same(&joined, there) {
                *there = joined;
                grew = true;
            }
        }
        if !grew {
            return at.remove(&b).unwrap_or_default();
        }
    }
}

/// Whether `have` opens a path from `a` to `b` over `ways`.
pub(super) fn opens(
    ways: &BTreeMap<(usize, usize), Vec<Set>>,
    a: usize,
    b: usize,
    have: &Set,
) -> bool {
    let mut seen = BTreeSet::from([a]);
    let mut next = vec![a];
    while let Some(at) = next.pop() {
        for (&(_, to), need) in ways.range((at, 0)..=(at, usize::MAX)) {
            if need.iter().any(|s| holds(have, s)) && seen.insert(to) {
                next.push(to);
            }
        }
    }
    seen.contains(&b)
}

/// Whether two lists hold the same sets, in any order.
pub(super) fn same(a: &[Set], b: &[Set]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// `sets` in words: `nothing`, `never`, or each set's items with `+`
/// between, `|` between sets.
pub(super) fn text(sets: &[Set]) -> String {
    match sets {
        [] => "never".to_owned(),
        [only] if only.items.is_empty() && only.flags.is_empty() => "nothing".to_owned(),
        _ => {
            let set = |s: &Set| {
                let items = (s.items.iter()).map(|(id, n)| {
                    let word = vocab::spelled(id);
                    let word = word.strip_prefix("item:").unwrap_or(&word).to_owned();
                    match n {
                        1 => word,
                        n => format!("{word}x{n}"),
                    }
                });
                let flags = s.flags.iter().cloned();
                items.chain(flags).collect::<Vec<_>>().join("+")
            };
            let mut out: Vec<String> = sets.iter().take(SHOWN).map(set).collect();
            if sets.len() > SHOWN {
                out.push(format!("{} more", sets.len() - SHOWN));
            }
            out.join(" | ")
        }
    }
}

impl Meets {
    /// The sets meeting every word of `words` at once.
    pub fn all(&self, words: &Needs) -> Vec<Set> {
        (words.iter()).fold(vec![Set::default()], |out, w| both(&out, &self.of(w)))
    }

    /// The ways between `parts`' parts as sets.
    pub fn between(&self, parts: &Parts) -> BTreeMap<(usize, usize), Vec<Set>> {
        (parts.between().into_iter())
            .map(|(k, ways)| (k, minimal(ways.iter().flat_map(|w| self.all(w)).collect())))
            .collect()
    }
}

/// How ours stands to hers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Verdict {
    Same,
    /// Ours opens with less: each of her sets holds one of ours.
    Less,
    /// Ours asks more: each of our sets holds one of hers.
    More,
    Other,
}

impl Verdict {
    pub fn of(hers: &[Set], ours: &[Set]) -> Verdict {
        let under = |a: &[Set], b: &[Set]| b.iter().all(|y| a.iter().any(|x| holds(y, x)));
        match () {
            _ if same(hers, ours) => Verdict::Same,
            _ if !ours.is_empty() && under(ours, hers) => Verdict::Less,
            _ if !hers.is_empty() && under(hers, ours) => Verdict::More,
            _ => Verdict::Other,
        }
    }

    /// How ours stands to hers along a path, where the sets of a long
    /// one are too many to list: whether each side's way opens (`open`,
    /// hers then ours) to every set the other's lists.
    pub fn along(hers: &[Set], ours: &[Set], open: [&dyn Fn(&Set) -> bool; 2]) -> Verdict {
        let [her_way, our_way] = open;
        let (less, more) = (hers.iter().all(our_way), ours.iter().all(her_way));
        match (hers.is_empty(), ours.is_empty()) {
            (true, true) => Verdict::Same,
            (true, false) => Verdict::Less,
            (false, true) => Verdict::More,
            _ if less && more => Verdict::Same,
            _ if less => Verdict::Less,
            _ if more => Verdict::More,
            _ => Verdict::Other,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Verdict::Same => "same",
            Verdict::Less => "ours less",
            Verdict::More => "ours more",
            Verdict::Other => "other",
        }
    }
}

/// Whether `b` holds all of `a`.
fn holds(b: &Set, a: &Set) -> bool {
    let items = (a.items.iter()).all(|(x, n)| b.items.get(x).is_some_and(|m| m >= n));
    items && a.flags.is_subset(&b.flags)
}
