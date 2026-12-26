//! The fewest small keys each check asks, by its dungeon's derived key
//! rules.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::Bare;
use crate::logic::{held, worst};
use crate::rules::{Book, Expr};

/// The fewest keys a check's rule asks at its place's age. `None` where
/// no count meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fewest {
    /// Holding every other item, as the hand counts assume: Link holds
    /// what his route there asks.
    pub best: Option<u32>,
    /// Holding what Link starts with: the worst order alone.
    pub alone: Option<u32>,
}

/// How many keys `word` asks: `keys:fire-temple:3` asks 3.
fn count(word: &str) -> Option<u32> {
    let (_, count) = crate::keys::word(word.strip_prefix("keys:")?).ok()?;
    Some(count)
}

/// The fewest keys that meet `rule`, with every other word `held` says.
fn fewest(rule: &Expr, held: &dyn Fn(&str) -> bool) -> Option<u32> {
    match rule {
        Expr::Word(w) => count(w).or(held(w).then_some(0)),
        Expr::All(xs) => (xs.iter()).try_fold(0, |most, x| Some(most.max(fewest(x, held)?))),
        Expr::Any(xs) => xs.iter().filter_map(|x| fewest(x, held)).min(),
    }
}

impl Fewest {
    /// `rule`'s counts, where `holds(word, every)` says whether Link
    /// meets a word holding every item, or only his start.
    fn of(rule: Option<&Expr>, holds: impl Fn(&str, bool) -> bool) -> Self {
        let at = |every| rule.map_or(Some(0), |r| fewest(r, &|w| holds(w, every)));
        Fewest {
            best: at(true),
            alone: at(false),
        }
    }

    /// The fewer of two places' counts, each its own.
    fn min(self, other: Self) -> Self {
        let less = |a: Option<u32>, b: Option<u32>| [a, b].into_iter().flatten().min();
        Fewest {
            best: less(self.best, other.best),
            alone: less(self.alone, other.alone),
        }
    }
}

/// Each check the derived key rules reach, by its hash: the fewest keys
/// at its best place, as logic reaches it at any.
pub fn by_check(romfs: &Romfs, book: &Book) -> Result<BTreeMap<u64, Fewest>> {
    let of = of(&Bare::build(romfs, book)?, book)?;
    Ok(of.into_iter().map(|(hash, (f, _))| (hash, f)).collect())
}

/// Each check's counts, with the part of the place that asks its fewest.
pub fn of<'b>(bare: &Bare, book: &'b Book) -> Result<BTreeMap<u64, (Fewest, Option<&'b str>)>> {
    let world = &bare.world;
    let start = held::start(&bare.new_game);
    let rank = |f: &Fewest| f.best.unwrap_or(u32::MAX);
    let mut out: BTreeMap<u64, (Fewest, Option<&str>)> = BTreeMap::new();
    for l in &world.locations {
        let place = &world.places[l.place];
        let Some(rule) = worst::rule_at(book, &bare.rooms, place)? else {
            continue;
        };
        // A rule under a water level is read at the place's own.
        let level = bare.rooms.level_of(&place.0);
        let leveled = level.map(|l| bare.ctx.at_water(Some(l)));
        let ctx = leveled.as_ref().unwrap_or(&bare.ctx);
        let k = Fewest::of(rule.map(|r| &r.expr), |w, every| {
            let have = if every { &bare.everything } else { &start };
            let need = book.need(&Expr::Word(w.into()), ctx);
            need.is_ok_and(|n| n.met(have, place.1))
        });
        let part = rule.map(|r| r.part.as_str());
        let (f, p) = out.entry(l.hash).or_insert((k, part));
        if rank(&k) < rank(f) {
            *p = part;
        }
        *f = f.min(k);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{ALWAYS, NEVER};

    #[test]
    fn a_rule_asks_fewest_with_every_item_or_none() {
        let word = |w: &str| Expr::Word(w.into());
        let rule = Expr::Any(vec![
            Expr::All(vec![word("keys:fire-temple:6"), word("hammer")]),
            word("keys:fire-temple:8"),
        ]);
        // Every word but never is held with every item; only always with none.
        let holds = |w: &str, every: bool| w == ALWAYS || every && w != NEVER;
        let of = |r: &Expr| Fewest::of(Some(r), holds);
        let f = |best, alone| Fewest { best, alone };
        assert_eq!(of(&rule), f(Some(6), Some(8)));
        assert_eq!(of(&word("keys:fire-temple:2")), f(Some(2), Some(2)));
        assert_eq!(of(&word("hookshot")), f(Some(0), None));
        assert_eq!(of(&word(NEVER)), f(None, None));
        assert_eq!(Fewest::of(None, holds), f(Some(0), Some(0)));
    }
}
