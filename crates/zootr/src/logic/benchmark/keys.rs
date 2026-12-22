//! The hand key counts as the derived rules' answer key (small key
//! calculator spec, part 4): each check a dungeon's derived key rules
//! reach, its `[keys]` table's count against the fewest keys its part's
//! rule asks.

use std::collections::BTreeMap;

use anyhow::Result;

use super::Verdict;
use crate::logic::nothing::Bare;
use crate::rules::vocab::place_word;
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

/// One check's key counts.
pub struct KeyRow {
    pub check: u64,
    pub name: String,
    /// The part whose rule asks its fewest, none where it needs no key.
    pub part: Option<String>,
    /// The hand table's count, 0 outside a dungeon's maps.
    pub hand: u32,
    pub derived: Fewest,
    pub verdict: Verdict,
}

/// How many keys `word` asks: `keys:fire-temple:3` asks 3.
fn count(word: &str) -> Option<u32> {
    word.strip_prefix("keys:")?.rsplit_once(':')?.1.parse().ok()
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
pub fn by_check(romfs: &ounce_formats::Romfs, book: &Book) -> Result<BTreeMap<u64, Fewest>> {
    let of = of(&Bare::build(romfs, book)?, book);
    Ok(of.into_iter().map(|(hash, (f, _))| (hash, f)).collect())
}

/// Each check's counts, with the part of the place that asks its fewest.
fn of<'b>(bare: &Bare, book: &'b Book) -> BTreeMap<u64, (Fewest, Option<&'b str>)> {
    let world = &bare.world;
    let start = crate::fill::start(&bare.new_game);
    let rank = |f: &Fewest| f.best.unwrap_or(u32::MAX);
    let mut out: BTreeMap<u64, (Fewest, Option<&str>)> = BTreeMap::new();
    for l in &world.locations {
        let place = &world.places[l.place];
        let Some(rule) = crate::logic::worst::rule_at(book, &bare.rooms, place) else {
            continue;
        };
        let k = Fewest::of(rule.map(|r| &r.expr), |w, every| {
            let have = if every { &bare.everything } else { &start };
            let need = book.need(&Expr::Word(w.into()), &bare.ctx);
            need.is_ok_and(|n| n.met(have, place.1))
        });
        let part = rule.map(|r| r.part.as_str());
        let (f, p) = out.entry(l.hash).or_insert((k, part));
        if rank(&k) < rank(f) {
            *p = part;
        }
        *f = f.min(k);
    }
    out
}

/// Each check the derived key rules reach against its hand count, by its
/// dungeon's place word.
pub fn rows(romfs: &ounce_formats::Romfs, book: &Book) -> Result<BTreeMap<String, Vec<KeyRow>>> {
    let bare = Bare::build(romfs, book)?;
    let checks: BTreeMap<u64, _> = bare.checks.iter().map(|c| (c.hash, c)).collect();
    let mut out: BTreeMap<String, Vec<KeyRow>> = BTreeMap::new();
    for (hash, (derived, part)) in of(&bare, book) {
        let Some(&check) = checks.get(&hash) else {
            continue;
        };
        let (n, hand) = crate::key_rooms::count(check).unwrap_or_default();
        let node = match n {
            0 => check.area.as_str(),
            n => crate::keys::dungeon(n).name.get(),
        };
        let dungeon = place_word(node);
        let verdict = match derived.best {
            Some(k) if k == hand => Verdict::Match,
            Some(k) if k < hand => Verdict::Looser,
            _ => Verdict::Stricter,
        };
        out.entry(dungeon.to_owned()).or_default().push(KeyRow {
            check: hash,
            name: crate::check_names::of(hash).unwrap_or("").to_owned(),
            part: part.map(String::from),
            hand,
            derived,
            verdict,
        });
    }
    Ok(out)
}

/// The rows as `zootr logic benchmark --keys` prints them: each
/// dungeon's verdicts, then each row that isn't a match.
pub fn report(rows: &BTreeMap<String, Vec<KeyRow>>) -> String {
    let words: Vec<&str> = Verdict::ALL.iter().map(|v| v.word()).collect();
    let mut out = format!("dungeon\t{}\n", words.join("\t"));
    let count = |rs: &mut dyn Iterator<Item = &KeyRow>| -> String {
        let rs: Vec<_> = rs.collect();
        (Verdict::ALL.iter())
            .map(|v| rs.iter().filter(|r| r.verdict == *v).count().to_string())
            .collect::<Vec<_>>()
            .join("\t")
    };
    for (d, rs) in rows {
        out += &format!("{d}\t{}\n", count(&mut rs.iter()));
    }
    out += &format!("total\t{}\n\n", count(&mut rows.values().flatten()));
    let shown = |k: Option<u32>| k.map_or("-".into(), |k| k.to_string());
    for (d, rs) in rows {
        for r in rs.iter().filter(|r| r.verdict != Verdict::Match) {
            out += &format!(
                "{}\t{d}\t{}\t{}\t{}\thand: {}\tbest: {}\talone: {}\n",
                r.verdict.word(),
                r.part.as_deref().unwrap_or("-"),
                r.check,
                r.name,
                r.hand,
                shown(r.derived.best),
                shown(r.derived.alone),
            );
        }
    }
    out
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
