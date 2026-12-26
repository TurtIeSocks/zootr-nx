//! Each dungeon's `keys.derived.toml`, as `zootr logic keys` makes it: the
//! worst-order calculator's answer at each part and age, in words.

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{At, NewGame};
use zootr_ids::vocab;
use zootr_logic::engine::worst::{Pair, Words};
use zootr_logic::keys::DUNGEONS;
use zootr_logic::logic::Place;
use zootr_logic::logic::scope::Scope;
use zootr_logic::logic::worst::{Atom, Built, OPEN, SETTING, door, graph, label, named};
use zootr_logic::rules::data;
use zootr_logic::rules::rooms::draw::Files;
use zootr_logic::rules::rooms::key_rules::{self, KEYS, KeyRule};
use zootr_logic::rules::rooms::tree::DERIVED;
use zootr_logic::rules::{Book, Ctx, Expr, NEVER};

use crate::bare::{self, Bare};

/// One node's rule: a part of the dungeon at one age.
#[derive(Debug)]
pub struct Rule {
    pub place: Place,
    /// Its room and part (`12b`), or past the dungeon's rooms its place
    /// word ([`label`]): its boss's room, a ledge only it reaches.
    pub part: String,
    /// Whether Link reaches it at all, holding every key.
    pub reached: bool,
    /// Its pairs as a rule, or `None` when it needs no key, and `never`
    /// when no keys make it safe.
    pub needs: Option<Expr>,
    /// The worst order behind the fewest keys it asks.
    pub why: Option<String>,
    /// Its fewest keys spent well, holding every word: the doors the
    /// shortest way to it opens. `None` where no keys reach it.
    pub best: Option<u32>,
}

/// The rule of a node at `era`: its pairs that ask nothing of the other
/// age, in words.
fn rule_of(
    pairs: &[Pair],
    words: &[Atom],
    keys_word: &dyn Fn(u32) -> String,
    era: Era,
) -> Option<Expr> {
    let mut ways = Vec::new();
    for pair in pairs {
        let named: Vec<&Atom> = (0..words.len())
            .filter(|w| pair.words & (1 as Words) << w != 0)
            .map(|w| &words[w])
            .collect();
        let mut terms = Vec::new();
        for atom in &named {
            match atom {
                Some((w, e)) if e.is_none_or(|e| e == era) => {
                    terms.push(Expr::Word(vocab::spelled(w)))
                }
                _ => break,
            }
        }
        if terms.len() < named.len() {
            continue;
        }
        if pair.keys > 0 {
            terms.insert(0, Expr::Word(keys_word(pair.keys)));
        }
        if terms.is_empty() {
            return None;
        }
        ways.push(match terms.len() {
            1 => terms.remove(0),
            _ => Expr::All(terms),
        });
    }
    Some(match ways.len() {
        0 => Expr::Word(NEVER.into()),
        1 => ways.remove(0),
        _ => Expr::Any(ways),
    })
}

/// A node's rule from its rule with the dungeon shortcuts shut (`off`) and
/// open (`on`). A shortcut gives the worst player more doors to waste keys
/// on, so an open one can ask more keys, and a shut one must not.
fn joined(off: Rule, on: Rule) -> Rule {
    if (off.reached, &off.needs) == (on.reached, &on.needs) {
        return off;
    }
    let (shut, open) = (
        Expr::Word(format!("{SETTING}{}", At::Off(OPEN))),
        Expr::Word(format!("{SETTING}{}", At::On(OPEN))),
    );
    let both = |setting: Expr, needs: &Option<Expr>| match needs {
        Some(needs) => Expr::All(vec![setting, needs.clone()]),
        None => setting,
    };
    let needs = match (off.reached, on.reached) {
        (true, true) => Expr::Any(vec![both(open, &on.needs), both(shut, &off.needs)]),
        (true, false) => both(shut, &off.needs),
        (false, _) => both(open, &on.needs),
    };
    let why = match (off.why, on.why) {
        (Some(off), Some(on)) if off != on => {
            Some(format!("{off}. With the dungeon shortcuts open: {on}"))
        }
        (off, on) => off.or(on),
    };
    Rule {
        reached: true,
        needs: Some(needs),
        why,
        best: off.best.or(on.best),
        ..off
    }
}

/// Each node's rule in `dungeon`, which `scope` holds, with the settings
/// `ctx` has.
fn rules(
    bare: &Bare,
    book: &Book,
    ctx: &Ctx,
    scope: &Scope,
    dungeon: Dungeon,
) -> Result<Vec<Rule>> {
    let world = &bare.world;
    let node = dungeon.name().get();
    let name = |p: usize| named(Some(&bare.rooms), node, &world.places[p].0);
    let Built {
        graph,
        places,
        words,
        ..
    } = graph(world, book, ctx, scope, dungeon)?;
    let keys = dungeon.keys();
    let word = vocab::Place::from_name(node).with_context(|| format!("{node}: no place word"))?;
    let keys_word = |k: u32| format!("keys:{word}:{k}");
    let lock = |l: usize| door(&graph, l, |n| name(places[n]));
    let rules = graph.rules(keys);
    let best = graph.best(Words::MAX);
    (places.iter().zip(rules).zip(best))
        .map(|((&p, r), best)| {
            let place = world.places[p].clone();
            let needs = r
                .reached
                .then(|| rule_of(&r.pairs, &words, &keys_word, place.1));
            let needs = needs.flatten();
            let why = r.worst.map(|order| {
                let order: Vec<String> = order.into_iter().map(lock).collect();
                match order.is_empty() {
                    true => "no order spends a key before it's out of reach".into(),
                    false => format!("{} first, then out of reach", order.join(", ")),
                }
            });
            // A part that asks no key may have no name a keys file takes.
            let part = label(&bare.rooms, node, &place.0);
            let part = match needs {
                Some(_) => part?,
                None => part.unwrap_or_else(|_| place.0.clone()),
            };
            Ok(Rule {
                place,
                part,
                reached: r.reached,
                needs,
                why,
                best,
            })
        })
        .collect()
}

/// Each of `all`, once, in the order it first shows.
fn distinct<T: PartialEq>(all: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for one in all {
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}

/// A part's rule at one age from `copies`, its rule at each water level
/// that reaches it: any copy's gets Link what the part holds, so the rule
/// is whichever of theirs he meets, and none where a copy asks none.
fn over_levels(copies: &[&Rule]) -> Option<(Expr, String)> {
    let needs = (copies.iter().map(|r| r.needs.as_ref())).collect::<Option<Vec<_>>>()?;
    let never = Expr::Word(NEVER.into());
    let ways = needs.into_iter().flat_map(|n| match n {
        Expr::Any(ways) => ways.clone(),
        way => vec![way.clone()],
    });
    let mut ways = distinct(ways.filter(|w| *w != never));
    let whys = distinct(copies.iter().filter_map(|r| r.why.as_deref()));
    let needs = match ways.len() {
        0 => never,
        1 => ways.remove(0),
        _ => Expr::Any(ways),
    };
    Some((needs, whys.join(". Or: ")))
}

/// A dungeon's rules as its keys file holds them: one entry for a part
/// every age that reaches it asks alike, else one for each age.
fn entries(rules: &[Rule]) -> Vec<KeyRule> {
    let mut out: Vec<KeyRule> = Vec::new();
    for part in distinct(rules.iter().map(|r| r.part.as_str())) {
        let of: Vec<&Rule> = rules
            .iter()
            .filter(|r| r.part == part && r.reached)
            .collect();
        let aged: Vec<(Era, Option<(Expr, String)>)> = distinct(of.iter().map(|r| r.place.1))
            .into_iter()
            .map(|era| {
                let copies: Vec<&Rule> = of.iter().copied().filter(|r| r.place.1 == era).collect();
                (era, over_levels(&copies))
            })
            .collect();
        let needs =
            |a: &(Era, Option<(Expr, String)>)| a.1.as_ref().map(|(needs, _)| needs.clone());
        let alike = aged.windows(2).all(|w| needs(&w[0]) == needs(&w[1]));
        let asked = aged
            .into_iter()
            .filter_map(|(era, rule)| Some((era, rule?)));
        for (era, (needs, why)) in asked.take(if alike { 1 } else { 2 }) {
            out.push(KeyRule {
                part: part.to_owned(),
                era: (!alike).then_some(era),
                needs: needs.to_string(),
                why,
                evidence: vec![],
                expr: needs,
            });
        }
    }
    out
}

/// Each dungeon's `keys.derived.toml` ([`every`]), by its path under the
/// logic folder.
pub fn files(romfs: &Romfs, book: &Book) -> Result<Vec<(String, String)>> {
    (every(romfs, book, None)?.into_iter())
        .map(|(dungeon, rules)| Ok((path(book, dungeon)?, key_rules::text(&entries(&rules)))))
        .collect()
}

/// Where `dungeon`'s `keys.derived.toml` is under the logic folder.
fn path(book: &Book, dungeon: Dungeon) -> Result<String> {
    let node = dungeon.name().get();
    let place = (book.places.iter())
        .find(|p| p.rooms.as_deref() == Some(node))
        .with_context(|| format!("{node}: no place"))?;
    Ok(format!("{}/{KEYS}{DERIVED}", place.path()))
}

/// Whether `dungeon`'s counts name a part of the map `node`: its own, or
/// one outside that Link leaves it to, as the Spirit Temple's hands are.
fn counts_in(book: &Book, dungeon: Dungeon, node: &str) -> bool {
    let own = dungeon.name().get();
    let outside = |k: &KeyRule| {
        let map = k
            .part
            .split_once('#')
            .and_then(|(map, _)| vocab::Place::from_word(map));
        map.is_some_and(|m| m.name().get() == node)
    };
    own == node
        || (book.places.iter())
            .filter(|p| p.rooms.as_deref() == Some(own))
            .any(|p| p.keys.iter().any(outside))
}

/// Writes the counts that name the map `node` in `files` anew, from the
/// rest of them. `book` is what they were before an edit there.
pub fn recount(romfs: &Romfs, book: &Book, files: &mut Files, node: &str) -> Result<()> {
    let stale = (DUNGEONS.into_iter().filter(|&d| counts_in(book, d, node)))
        .map(|d| Ok((d, path(book, d)?)))
        .collect::<Result<Vec<_>>>()?;
    if stale.is_empty() {
        return Ok(());
    }
    // The old counts may name parts there are no more.
    let mut rest = files.clone();
    rest.retain(|(path, _)| stale.iter().all(|(_, old)| old != path));
    let book = Book::from_tree(&data::pairs(&rest))?;
    for (dungeon, path) in stale {
        let rules = every(romfs, &book, Some(dungeon))?;
        let (_, rules) = rules
            .first()
            .with_context(|| format!("{dungeon}: no rules"))?;
        let text = key_rules::text(&entries(rules));
        match files.iter_mut().find(|(p, _)| *p == path) {
            Some((_, old)) => *old = text,
            None => files.push((path, text)),
        }
    }
    Ok(())
}

/// The rules of each dungeon with small keys, or only `only`'s when given.
pub fn every(
    romfs: &Romfs,
    book: &Book,
    only: Option<Dungeon>,
) -> Result<Vec<(Dungeon, Vec<Rule>)>> {
    let bare = Bare::build(romfs, book)?;
    let mut opened = bare::settings();
    opened.extend([(OPEN, true.into())]);
    let open = Ctx::unrolled(&NewGame::from_settings(&opened)?);
    let mut out = Vec::new();
    for d in DUNGEONS {
        if only.is_some_and(|o| o != d) {
            continue;
        }
        let scope = Scope::of(&bare.world, book, &bare.ctx, d.word())?;
        let [off, on] =
            [&bare.ctx, &open].map(|ctx| rules(&bare, book, ctx, &scope, d).with_context(|| d));
        out.push((
            d,
            off?.into_iter()
                .zip(on?)
                .map(|(a, b)| joined(a, b))
                .collect(),
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use zootr_logic::rules::parse;

    use super::*;

    /// A rule of part `5b` at `era` in the copy `place` names, asking
    /// `needs`.
    fn rule(place: &str, era: Era, needs: Option<&str>) -> Rule {
        Rule {
            place: (place.to_owned(), era),
            part: "5b".into(),
            reached: true,
            needs: needs.map(|n| parse(n).unwrap()),
            why: needs.map(|n| format!("why {n}")),
            best: None,
        }
    }

    fn needs(entries: &[KeyRule]) -> Vec<(Option<Era>, &str)> {
        (entries.iter().map(|e| (e.era, e.needs.as_str()))).collect()
    }

    /// Link gets a part's checks at whichever water level he stands in
    /// it, so its rule is any of its copies'.
    #[test]
    fn a_part_asks_what_any_of_its_water_levels_does() {
        let rules = [
            rule("Hall#05b", Era::Adult, Some("keys:hall:2")),
            rule(
                "Hall#05b~low",
                Era::Adult,
                Some("keys:hall:1 and hookshot or keys:hall:2"),
            ),
            rule("Hall#05b~middle", Era::Adult, Some("never")),
        ];
        let entries = entries(&rules);
        assert_eq!(
            needs(&entries),
            [(None, "keys:hall:2 or (keys:hall:1 and hookshot)")]
        );
        let why = "why keys:hall:2. Or: why keys:hall:1 and hookshot or keys:hall:2. Or: why never";
        assert_eq!(entries[0].why, why);
    }

    /// A level whose copy asks no key frees the part at that age.
    #[test]
    fn a_water_level_that_asks_no_key_frees_its_part() {
        let rules = [
            rule("Hall#05b", Era::Child, Some("keys:hall:2")),
            rule("Hall#05b", Era::Adult, Some("keys:hall:2")),
            rule("Hall#05b~low", Era::Adult, None),
        ];
        assert_eq!(needs(&entries(&rules)), [(Some(Era::Child), "keys:hall:2")]);
    }

    /// No level's copy safe at any count leaves the part at `never`.
    #[test]
    fn a_part_no_water_level_makes_safe_is_never() {
        let rules = [
            rule("Hall#05b", Era::Adult, Some("never")),
            rule("Hall#05b~low", Era::Adult, Some("never")),
        ];
        assert_eq!(needs(&entries(&rules)), [(None, "never")]);
    }
}
