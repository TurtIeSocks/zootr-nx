//! Each dungeon's `keys.derived.toml`, as `zootr logic keys` makes it: the
//! worst-order calculator's answer at each part and age, in words.

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use zootr_logic::engine::worst::{Pair, Words};

use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{At, NewGame};
use zootr_ids::vocab;
use zootr_logic::logic::Place;
use zootr_logic::logic::scope::Scope;
use zootr_logic::logic::worst::{Atom, Built, OPEN, SETTING, counted, graph, label};
use zootr_logic::rules::rooms::key_rules::{self, KEYS, KeyRule};
use zootr_logic::rules::rooms::tree::DERIVED;
use zootr_logic::rules::{Book, Ctx, Expr, NEVER, always};
use zootr_seed::bare::{self, Bare};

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
    // In a why, a place with no word goes by its name.
    let named = |p: usize| {
        let name = &world.places[p].0;
        label(&bare.rooms, node, name).unwrap_or_else(|_| name.clone())
    };
    let Built {
        graph,
        places,
        words,
        ..
    } = graph(world, book, ctx, scope, dungeon)?;
    let keys = dungeon.keys();
    let word = vocab::Place::from_name(node).with_context(|| format!("{node}: no place word"))?;
    let keys_word = |k: u32| format!("keys:{word}:{k}");
    // Each lock by the first way through its door.
    let door = |l: usize| {
        let through = (graph.arcs.iter()).find(|a| a.need.names(l));
        let (from, to) = through.map_or((0, 0), |a| (a.from, a.to));
        format!(
            "the door from {} to {}",
            named(places[from]),
            named(places[to])
        )
    };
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
                let order: Vec<String> = order.into_iter().map(door).collect();
                match order.is_empty() {
                    true => "no order spends a key before it's out of reach".into(),
                    false => format!("{} first, then out of reach", order.join(", ")),
                }
            });
            let part = match needs {
                Some(_) => label(&bare.rooms, node, &place.0)?,
                None => named(p),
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

/// A dungeon's rules as its keys file holds them: one entry for a part
/// every age that reaches it asks alike, else one for each age.
fn entries(rules: &[Rule]) -> Vec<KeyRule> {
    let mut out: Vec<KeyRule> = Vec::new();
    let mut parts: Vec<&str> = Vec::new();
    for r in rules {
        if !parts.contains(&r.part.as_str()) {
            parts.push(&r.part);
        }
    }
    for part in parts {
        let of: Vec<&Rule> = rules
            .iter()
            .filter(|r| r.part == part && r.reached)
            .collect();
        let asked = |r: &&&Rule| r.needs.is_some();
        let alike = of.windows(2).all(|w| w[0].needs == w[1].needs);
        for r in of.iter().filter(asked).take(if alike { 1 } else { 2 }) {
            out.push(KeyRule {
                part: part.to_owned(),
                era: (!alike).then_some(r.place.1),
                needs: r.needs.as_ref().map(Expr::to_string).unwrap_or_default(),
                why: r.why.clone().unwrap_or_default(),
                evidence: vec![],
                expr: r.needs.clone().unwrap_or_else(always),
            });
        }
    }
    out
}

/// Each dungeon's `keys.derived.toml` but the Water Temple's ([`every`]),
/// by its path under the logic folder.
pub fn files(romfs: &Romfs, book: &Book) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for (dungeon, rules) in every(romfs, book, None)? {
        let node = dungeon.name().get();
        let place = (book.places.iter())
            .find(|p| p.rooms.as_deref() == Some(node))
            .with_context(|| format!("{node}: no place"))?;
        let path = format!("{}/{KEYS}{DERIVED}", place.path());
        out.push((path, key_rules::text(&entries(&rules))));
    }
    Ok(out)
}

/// Each [`counted`] dungeon's rules; only `only`'s when it names one by
/// its id (`fire-temple`).
pub fn every(romfs: &Romfs, book: &Book, only: Option<&str>) -> Result<Vec<(Dungeon, Vec<Rule>)>> {
    let bare = Bare::build(romfs, book)?;
    let mut opened = bare::settings();
    opened.extend([(OPEN, true.into())]);
    let open = Ctx::unrolled(&NewGame::from_settings(&opened)?);
    let mut out = Vec::new();
    for d in counted() {
        if only.is_some_and(|o| o != d.word()) {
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
    use super::*;

    /// Each dungeon's `keys.derived.toml` is what the calculator makes of
    /// the logic now, and every one it makes is read back as written.
    #[test]
    fn the_keys_files_are_fresh() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        for (path, fresh) in files(&romfs, &book).unwrap() {
            let at = std::path::Path::new(zootr_logic::rules::LOGIC_DIR).join(&path);
            let committed = std::fs::read_to_string(at).unwrap_or_default();
            assert!(
                committed == fresh,
                "{path} is stale: rewrite it with `zootr logic keys --write`"
            );
        }
    }
}
