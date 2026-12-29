//! Each dungeon's `keys.derived.toml`, as `zootr logic keys` makes it: the
//! worst-order calculator's answer at each part and age, in words. And the
//! same for a seed that lays a dungeon's keys inside it ([`layout`]).

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{At, NewGame};
use zootr_ids::vocab;
use zootr_logic::engine::worst::{Graph, Pair, Words};
use zootr_logic::keys::DUNGEONS;
use zootr_logic::logic::scope::Scope;
use zootr_logic::logic::worst::{Atom, Built, OPEN, SETTING, door, graph, label, named};
use zootr_logic::logic::{Place, RoomPlaces, World};
use zootr_logic::rules::data;
use zootr_logic::rules::rooms::WATER;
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
    /// The water level its copy of the part stands at: `None` with no
    /// water, and past the levels.
    pub level: Option<String>,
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

/// `needs` and `keys`, a count of the dungeon's keys by its word: what a
/// part asks under a layout, where its rule alone names no key.
fn with_keys(needs: Option<Expr>, keys: Expr) -> Expr {
    match needs {
        None => keys,
        Some(never) if never == Expr::Word(NEVER.into()) => never,
        Some(Expr::All(terms)) => Expr::All([vec![keys], terms].concat()),
        Some(needs) => Expr::All(vec![keys, needs]),
    }
}

/// All a dungeon's rules are worked out from but its rooms' names: two
/// alike ask the same of every part.
#[derive(PartialEq, Eq, Hash)]
pub struct Asks {
    dungeon: Dungeon,
    /// Whether its keys lie inside it.
    laid: bool,
    graph: Graph,
    /// Each node's place.
    places: Vec<Place>,
    words: Vec<Atom>,
    levels: Vec<String>,
}

impl Asks {
    /// What `dungeon`, which `scope` holds, asks in `world` with the
    /// settings `ctx` has: with its keys brought in, or lying at the
    /// checks `lying`.
    pub fn of(
        world: &World,
        book: &Book,
        ctx: &Ctx,
        scope: &Scope,
        dungeon: Dungeon,
        lying: &[u64],
    ) -> Result<Self> {
        let Built {
            graph,
            places,
            words,
            levels,
            ..
        } = graph(world, book, ctx, scope, dungeon, lying).with_context(|| dungeon)?;
        Ok(Self {
            dungeon,
            laid: !lying.is_empty(),
            graph,
            places: (places.iter()).map(|&p| world.places[p].clone()).collect(),
            words,
            levels,
        })
    }

    /// The rules of a dungeon with its keys laid, as a keys file's text:
    /// what a seed that lays them there plays by ([`Book::lay`]), with
    /// `never` for an age that never stands in a part ([`barred`]).
    pub fn layout(&self, rooms: &RoomPlaces) -> Result<String> {
        let rules = self.rules(rooms).with_context(|| self.dungeon)?;
        Ok(key_rules::text(&entries(&barred(rules))))
    }

    /// Each node's rule. A layout's part asks its words and as many
    /// of the dungeon's keys as the fewest locks on a way to it, so logic
    /// counts the keys of a layout as it counts any.
    fn rules(&self, rooms: &RoomPlaces) -> Result<Vec<Rule>> {
        let Self {
            dungeon,
            laid,
            graph,
            places,
            words,
            levels,
        } = self;
        let node = dungeon.name().get();
        let keys = match laid {
            false => dungeon.keys(),
            true => 0,
        };
        let word =
            vocab::Place::from_name(node).with_context(|| format!("{node}: no place word"))?;
        let keys_word = |k: u32| format!("keys:{word}:{k}");
        let lock = |l: usize| door(graph, l, |n| named(Some(rooms), node, &places[n].0));
        let rules = graph.rules(keys);
        let best = graph.best(Words::MAX);
        (places.iter().zip(rules).zip(best))
            .map(|((place, r), best)| {
                let needs = r
                    .reached
                    .then(|| rule_of(&r.pairs, words, &keys_word, place.1));
                let locks = best.filter(|&b| b > 0 && r.reached && *laid);
                let needs = match locks {
                    Some(locks) => Some(with_keys(needs.flatten(), Expr::Word(keys_word(locks)))),
                    None => needs.flatten(),
                };
                let why = r.worst.map(|lost| {
                    let order: Vec<String> = lost.locks.into_iter().map(lock).collect();
                    let water = (levels.get(lost.level).filter(|_| lost.level > 0))
                        .map(|level| format!("the water left {level}"));
                    match (order.is_empty(), water) {
                        (true, None) => "no order spends a key before it's out of reach".into(),
                        (true, Some(water)) => format!("{water}, then out of reach"),
                        (false, None) => format!("{} first, then out of reach", order.join(", ")),
                        (false, Some(water)) => {
                            format!("{} first, {water}, then out of reach", order.join(", "))
                        }
                    }
                });
                // A part that asks no key may have no name a keys file takes.
                let part = label(rooms, node, &place.0);
                let part = match needs {
                    Some(_) => part?,
                    None => part.unwrap_or_else(|_| place.0.clone()),
                };
                Ok(Rule {
                    level: rooms.level_of(&place.0).map(str::to_owned),
                    place: place.clone(),
                    part,
                    reached: r.reached,
                    needs,
                    why,
                    best,
                })
            })
            .collect()
    }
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
/// that reaches it. Each level's copy keeps its own rule, since Link at
/// the low water isn't at the high: written once where they ask alike,
/// else each under its level (`water:low and ...`), which logic reads at
/// the copy's own. Copies with no level are one place past the water (a
/// boss's room), and logic can't tell which level's way Link took in: a
/// copy's rule leaves out what its own way in asks, so the place asks
/// what every one of them does.
fn over_levels(copies: &[&Rule]) -> Option<(Expr, String)> {
    let never = Expr::Word(NEVER.into());
    let levels: Option<Vec<&str>> = copies.iter().map(|r| r.level.as_deref()).collect();
    let Some(levels) = levels else {
        let mut needs = distinct(copies.iter().filter_map(|r| r.needs.clone()));
        let whys = distinct(copies.iter().filter_map(|r| r.why.as_deref()));
        let needs = match needs.len() {
            0 => return None,
            _ if needs.contains(&never) => never,
            1 => needs.remove(0),
            _ => Expr::All(needs),
        };
        return Some((needs, whys.join(". And: ")));
    };
    if copies.windows(2).all(|w| w[0].needs == w[1].needs) {
        let first = copies.first()?;
        return Some((first.needs.clone()?, first.why.clone().unwrap_or_default()));
    }
    let at = |level: &str, needs: &Option<Expr>| {
        let water = Expr::Word(format!("{WATER}{level}"));
        match needs.clone() {
            None => water,
            Some(Expr::All(terms)) => Expr::All([vec![water], terms].concat()),
            Some(needs) => Expr::All(vec![water, needs]),
        }
    };
    let asked = (levels.iter().zip(copies)).filter(|(_, r)| r.needs.as_ref() != Some(&never));
    let mut ways: Vec<Expr> = asked.map(|(level, r)| at(level, &r.needs)).collect();
    let needs = match ways.len() {
        0 => never,
        1 => ways.remove(0),
        _ => Expr::Any(ways),
    };
    let whys = levels.iter().zip(copies).filter_map(|(level, r)| {
        let why = r.why.as_deref()?;
        Some(format!("at the {level} water: {why}"))
    });
    Some((needs, whys.collect::<Vec<_>>().join(". ")))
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

/// `rules` with `never` for an age that stands in no copy of a part the
/// other age stands in. A keys file leaves that age out, so it reads the
/// other's rule, which the settings that made the file keep out of reach
/// by the way there. A layout's rules are read under other settings too
/// (a world that takes one from a pool), where that way may open: a child
/// in the Water Temple, by another dungeon's door.
fn barred(mut rules: Vec<Rule>) -> Vec<Rule> {
    let stands: Vec<(String, Era)> = (rules.iter().filter(|r| r.reached))
        .map(|r| (r.part.clone(), r.place.1))
        .collect();
    for r in rules.iter_mut().filter(|r| !r.reached) {
        let other = stands
            .iter()
            .any(|(part, era)| *part == r.part && *era != r.place.1);
        if other && !stands.contains(&(r.part.clone(), r.place.1)) {
            r.reached = true;
            r.needs = Some(Expr::Word(NEVER.into()));
        }
    }
    rules
}

/// The rules of `dungeon` in `world` with its small keys lying at the
/// checks `lying` ([`Asks::layout`]). `scope` is the dungeon's in `world`,
/// the same for each of its layouts.
pub fn layout(
    world: &World,
    rooms: &RoomPlaces,
    book: &Book,
    ctx: &Ctx,
    scope: &Scope,
    dungeon: Dungeon,
    lying: &[u64],
) -> Result<String> {
    Asks::of(world, book, ctx, scope, dungeon, lying)?.layout(rooms)
}

/// How many keys have a spot to wait at, where `asking[k]` spots ask `k`
/// keys: the spots that ask `k` keys or fewer hold the first `k + 1`.
pub fn room_in(asking: &[usize]) -> u32 {
    let upto = asking.iter().scan(0, |spots, n| {
        *spots += n;
        Some(*spots)
    });
    upto.enumerate().take_while(|(k, spots)| spots > k).count() as u32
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
        let [off, on] = [&bare.ctx, &open].map(|ctx| {
            let asks = Asks::of(&bare.world, book, ctx, &scope, d, &[])?;
            asks.rules(&bare.rooms).with_context(|| d)
        });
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

    /// A key waits at a spot that asks fewer keys than it's the nth of:
    /// two spots that ask none hold the first two, and a third key needs
    /// a spot that asks two or fewer.
    #[test]
    fn a_key_has_room_where_the_keys_before_it_reach_a_spot() {
        assert_eq!(room_in(&[2, 0, 0, 5]), 2);
        assert_eq!(room_in(&[2, 0, 1, 5]), 4);
        assert_eq!(room_in(&[0, 9, 9]), 0);
        assert_eq!(room_in(&[9, 0, 0]), 3);
        assert_eq!(room_in(&[]), 0);
    }

    /// A rule of part `5b` at `era` in the copy `place` names, asking
    /// `needs`: a place with a `#` is a part's copy, at the high water
    /// unless its name says another.
    fn rule(place: &str, era: Era, needs: Option<&str>) -> Rule {
        let level = place.contains('#').then(|| {
            let level = place.split_once('~').map_or("high", |(_, level)| level);
            level.to_owned()
        });
        Rule {
            place: (place.to_owned(), era),
            part: "5b".into(),
            level,
            reached: true,
            needs: needs.map(|n| parse(n).unwrap()),
            why: needs.map(|n| format!("why {n}")),
            best: None,
        }
    }

    fn needs(entries: &[KeyRule]) -> Vec<(Option<Era>, &str)> {
        (entries.iter().map(|e| (e.era, e.needs.as_str()))).collect()
    }

    /// Link at one water level isn't at another, so a part asks under
    /// each level what its copy there does, and nothing at a level that
    /// never has it safe.
    #[test]
    fn a_part_asks_at_each_water_level_what_its_copy_there_does() {
        let rules = [
            rule("Hall#05b", Era::Adult, Some("keys:hall:2")),
            rule("Hall#05b~low", Era::Adult, Some("keys:hall:1 and hookshot")),
            rule("Hall#05b~middle", Era::Adult, Some("never")),
        ];
        let entries = entries(&rules);
        let asked = "(water:high and keys:hall:2) or (water:low and keys:hall:1 and hookshot)";
        assert_eq!(needs(&entries), [(None, asked)]);
        let why = "at the high water: why keys:hall:2. at the low water: why keys:hall:1 and hookshot. at the middle water: why never";
        assert_eq!(entries[0].why, why);
    }

    /// A level whose copy asks no key frees the part at that level alone.
    #[test]
    fn a_water_level_that_asks_no_key_frees_its_part_there() {
        let rules = [
            rule("Hall#05b", Era::Child, Some("keys:hall:2")),
            rule("Hall#05b", Era::Adult, Some("keys:hall:2")),
            rule("Hall#05b~low", Era::Adult, None),
        ];
        assert_eq!(
            needs(&entries(&rules)),
            [
                (Some(Era::Child), "keys:hall:2"),
                (
                    Some(Era::Adult),
                    "(water:high and keys:hall:2) or water:low"
                )
            ]
        );
    }

    /// Levels that ask alike are written once, with no level named.
    #[test]
    fn a_part_every_water_level_asks_alike_names_no_level() {
        let rules = [
            rule("Hall#05b", Era::Adult, Some("keys:hall:2")),
            rule("Hall#05b~low", Era::Adult, Some("keys:hall:2")),
        ];
        assert_eq!(needs(&entries(&rules)), [(None, "keys:hall:2")]);
    }

    /// A place past the levels is one place, whichever level Link came
    /// to it at: it asks what each level's way in leaves over.
    #[test]
    fn a_place_past_the_water_asks_what_every_level_does() {
        let rules = [
            rule("Lair", Era::Adult, Some("keys:hall:2")),
            rule("Lair", Era::Adult, Some("keys:hall:2")),
            rule("Lair", Era::Adult, Some("keys:hall:1 and hookshot")),
            rule("Lair", Era::Adult, None),
        ];
        assert_eq!(
            needs(&entries(&rules)),
            [(None, "keys:hall:2 and (keys:hall:1 and hookshot)")]
        );
        let lost = [
            rule("Lair", Era::Adult, Some("keys:hall:2")),
            rule("Lair", Era::Adult, Some("never")),
        ];
        assert_eq!(needs(&entries(&lost)), [(None, "never")]);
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
