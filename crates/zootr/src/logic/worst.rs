//! Each dungeon's key rules: the worst-order calculator
//! ([`crate::keys::worst`]) over the world logic plays, one part at each
//! age a node.

use std::collections::HashMap;

use anyhow::{Context, Result, bail, ensure};

use super::rooms::RoomPlaces;
use super::scope::Scope;
use super::{Place, World};
use crate::entrances::Dungeon;
use crate::keys::worst::{self, Form, Graph, Pair, Words};
use crate::rules::rooms::key_rules::{self, KEYS, KeyRule};
use crate::rules::rooms::tree::{self, DERIVED};
use crate::rules::rooms::{LOCK, room_part};
use crate::rules::{ALWAYS, Book, Ctx, Expr, NEVER, Need};
use crate::settings::{At, NewGame, Setting};
use crate::vocab;
use crate::world::Era;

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

/// A word of the dungeon's links, at the one age it means anything at
/// when its rule names `adult` or `child`. `None` for a need built up
/// with no words (a gate's): the worst player meets it, and no rule
/// credits Link with it.
type Atom = Option<(String, Option<Era>)>;

/// The graph of one dungeon, and what each of its numbers stands for.
struct Build<'a> {
    book: &'a Book,
    ctx: &'a Ctx,
    /// The scope's places, by node.
    places: Vec<usize>,
    words: Vec<Atom>,
    locks: Vec<u64>,
    /// Each flag a source in the dungeon sets, by its resolved name.
    flags: HashMap<String, usize>,
    /// Each word's need, resolved once.
    resolved: HashMap<String, Need>,
}

const SETTING: &str = "setting:";
const OPEN: Setting = Setting::DungeonShortcuts;

/// The setting `word` names, without the value it asks.
fn id_of(word: &str) -> &str {
    word.split_once('=').map_or(word, |(id, _)| id)
}

/// Whether `need` asks for an age anywhere.
fn aged(need: &Need) -> bool {
    match need {
        Need::Era(_) => true,
        Need::All(ns) | Need::Any(ns) => ns.iter().any(aged),
        _ => false,
    }
}

fn all(forms: Vec<Form>) -> Form {
    let mut out = Vec::new();
    for f in forms {
        match f {
            Form::False => return Form::False,
            Form::True => {}
            Form::All(fs) => out.extend(fs),
            f => out.push(f),
        }
    }
    match out.len() {
        0 => Form::True,
        1 => out.remove(0),
        _ => Form::All(out),
    }
}

fn any(forms: Vec<Form>) -> Form {
    let mut out = Vec::new();
    for f in forms {
        match f {
            Form::True => return Form::True,
            Form::False => {}
            Form::Any(fs) => out.extend(fs),
            f => out.push(f),
        }
    }
    match out.len() {
        0 => Form::False,
        1 => out.remove(0),
        _ => Form::Any(out),
    }
}

impl Build<'_> {
    fn form(&mut self, expr: &Expr, era: Era) -> Result<Form> {
        Ok(match expr {
            Expr::Word(w) => self.word(w, era)?,
            Expr::All(es) => all(es
                .iter()
                .map(|e| self.form(e, era))
                .collect::<Result<_>>()?),
            Expr::Any(es) => any(es
                .iter()
                .map(|e| self.form(e, era))
                .collect::<Result<_>>()?),
        })
    }

    fn word(&mut self, w: &str, era: Era) -> Result<Form> {
        if let Some(id) = w.strip_prefix(LOCK) {
            let id: u64 = id.parse().with_context(|| format!("`{w}`"))?;
            let at = self.locks.iter().position(|&l| l == id);
            let at = at.unwrap_or_else(|| {
                self.locks.push(id);
                self.locks.len() - 1
            });
            return Ok(Form::Lock(at));
        }
        ensure!(
            !w.starts_with("keys:"),
            "`{w}`: a dungeon the calculator counts names its locks, not its keys"
        );
        match w {
            ALWAYS => return Ok(Form::True),
            NEVER => return Ok(Form::False),
            "adult" => {
                return Ok(if era == Era::Adult {
                    Form::True
                } else {
                    Form::False
                });
            }
            "child" => {
                return Ok(if era == Era::Child {
                    Form::True
                } else {
                    Form::False
                });
            }
            _ => {}
        }
        if !self.resolved.contains_key(w) {
            let need = self.book.need(&Expr::Word(w.into()), self.ctx)?;
            self.resolved.insert(w.into(), need);
        }
        let need = &self.resolved[w];
        if let Need::Flag(f) = need
            && let Some(&i) = self.flags.get(f)
        {
            return Ok(Form::Flag(i));
        }
        // The seed settles it, not the player: see [`joined`].
        if w.strip_prefix(SETTING)
            .is_some_and(|s| id_of(s) == OPEN.word())
        {
            match need {
                Need::Always => return Ok(Form::True),
                Need::Never => return Ok(Form::False),
                _ => {}
            }
        }
        Ok(self.atom(Some((w.to_owned(), aged(need).then_some(era)))))
    }

    fn atom(&mut self, atom: Atom) -> Form {
        let at = self.words.iter().position(|a| *a == atom);
        Form::Word(at.unwrap_or_else(|| {
            self.words.push(atom);
            self.words.len() - 1
        }))
    }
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

/// A dungeon's graph, and what each of its numbers stands for.
pub(super) struct Built {
    pub graph: Graph,
    /// Each node's place in the world.
    pub places: Vec<usize>,
    pub words: Vec<Atom>,
    /// Each word's need, resolved.
    pub resolved: HashMap<String, Need>,
    /// Each gate's arc, with the need and age of the edge it stands for:
    /// the gates share one word, which no rule credits Link with.
    pub gates: Vec<(usize, Need, Era)>,
}

/// The graph of the dungeon `scope` holds in `world`, whose small keys
/// are dungeon `n` of [`crate::keys::DUNGEONS`].
pub(super) fn graph(
    world: &World,
    book: &Book,
    ctx: &Ctx,
    scope: &Scope,
    n: usize,
) -> Result<Built> {
    let d = crate::keys::dungeon(n);
    let node = d.name.get();
    let places: Vec<usize> = (0..world.places.len()).filter(|&i| scope.kept[i]).collect();
    let at: HashMap<usize, usize> = places.iter().enumerate().map(|(n, &p)| (p, n)).collect();
    let mut b = Build {
        book,
        ctx,
        places,
        words: Vec::new(),
        locks: Vec::new(),
        flags: HashMap::new(),
        resolved: HashMap::new(),
    };
    let set: Vec<_> = (world.sources.iter())
        .filter(|s| s.gives == super::Gives::Flag)
        .filter(|s| s.places.iter().any(|p| at.contains_key(p)))
        .collect();
    for s in &set {
        let next = b.flags.len();
        b.flags.entry(s.item.clone()).or_insert(next);
    }
    let mut sources = Vec::new();
    for s in set {
        let expr = (s.words.as_ref()).with_context(|| format!("source {}: no words", s.name))?;
        for &p in s.places.iter().filter(|p| at.contains_key(p)) {
            let need = b.form(expr, world.places[p].1)?;
            let flag = b.flags[&s.item];
            sources.push(worst::Source {
                at: vec![at[&p]],
                need,
                flag,
            });
        }
    }
    let boss = d.boss_room.map(|r| r.get());
    let boss_rule = |to: &str| {
        let rules: Vec<_> = (book.exits.iter())
            .filter(|r| r.from == node && r.to == to)
            .collect();
        match rules[..] {
            [r] => Ok(&r.expr),
            _ => bail!("{} exits from {node} to {to}", rules.len()),
        }
    };
    let mut arcs = Vec::new();
    let mut gates = Vec::new();
    let links = world.boss_links();
    for (i, e) in world.edges.iter().enumerate() {
        let Some(from) = e.from else { continue };
        let (Some(&f), Some(&t)) = (at.get(&from), at.get(&e.to)) else {
            continue;
        };
        let (to, era) = (&world.places[e.to].0, world.places[from].1);
        let need = match e.words.as_ref().or(links.get(&i).copied()) {
            Some(words) => b.form(words, era)?,
            None if Some(to.as_str()) == boss => b.form(boss_rule(to)?, era)?,
            // A door between maps that asks nothing.
            None if e.need == Need::Always => Form::True,
            None => {
                gates.push((arcs.len(), e.need.clone(), era));
                b.atom(None)
            }
        };
        if need != Form::False {
            arcs.push(worst::Arc {
                from: f,
                to: t,
                need,
            });
        }
    }
    let starts = (scope.from.iter().flatten())
        .filter_map(|p| at.get(p).copied())
        .collect();
    ensure!(
        b.words.len() <= worst::MAX_WORDS,
        "{node}: {} words",
        b.words.len()
    );
    let graph = Graph {
        nodes: b.places.len(),
        starts,
        arcs,
        sources,
        words: b.words.len(),
        locks: b.locks.len(),
        flags: b.flags.len(),
    };
    Ok(Built {
        graph,
        places: b.places,
        words: b.words,
        resolved: b.resolved,
        gates,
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

/// Each node's rule in the dungeon `scope` holds, whose small keys are
/// dungeon `n` of [`crate::keys::DUNGEONS`], with the settings `ctx` has.
fn rules(
    bare: &super::nothing::Bare,
    book: &Book,
    ctx: &Ctx,
    scope: &Scope,
    n: usize,
) -> Result<Vec<Rule>> {
    let world = &bare.world;
    let node = crate::keys::dungeon(n).name.get();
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
    } = graph(world, book, ctx, scope, n)?;
    let keys = crate::keys::copies_of(n);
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

/// How a keys file names `place`, beside dungeon `node`'s map: its room
/// and part (`12b`), else its map's place word and part
/// (`desert-colossus-adult#01d`), never a map's name.
fn label(rooms: &RoomPlaces, node: &str, place: &str) -> Result<String> {
    match rooms.part_at(node, place) {
        Some((room, part)) => Ok(room_part(room, part)),
        None => past(place),
    }
}

/// How a keys file names `place`, past a dungeon's rooms ([`label`]).
fn past(place: &str) -> Result<String> {
    let (map, part) = place
        .split_once('#')
        .map_or((place, None), |(m, p)| (m, Some(p)));
    let word = vocab::Place::from_name(map).with_context(|| format!("{place}: no place word"))?;
    Ok(match part {
        Some(p) => format!("{word}#{p}"),
        None => word.to_string(),
    })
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
                expr: r.needs.clone().unwrap_or_else(crate::rules::files::always),
            });
        }
    }
    out
}

/// Each dungeon's `keys.derived.toml` but the Water Temple's ([`every`]),
/// by its path under the logic folder.
pub fn files(romfs: &ounce_romfs::Romfs, book: &Book) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for (n, rules) in every(romfs, book, None)? {
        let node = crate::keys::dungeon(n).name.get();
        let place = (book.places.iter())
            .find(|p| p.rooms.as_deref() == Some(node))
            .with_context(|| format!("{node}: no place"))?;
        let path = format!("{}/{KEYS}{DERIVED}", place.path());
        out.push((path, key_rules::text(&entries(&rules))));
    }
    Ok(out)
}

/// The small key rule `place` takes from its dungeon's keys file: `None`
/// where no dungeon's rules reach it (outside the dungeons, or one that
/// keeps its hand table), and `Some(None)` where its dungeon's rules ask
/// it no key. A boss room is its dungeon's.
pub(super) fn rule_at<'b>(
    book: &'b Book,
    rooms: &RoomPlaces,
    (name, era): &Place,
) -> Option<Option<&'b KeyRule>> {
    let map = name.split_once('#').map_or(name.as_str(), |(m, _)| m);
    let find = |p: &'b tree::Place, part: &str| {
        let at = |e: Option<Era>| p.keys.iter().find(|r| r.part == part && r.era == e);
        at(Some(*era)).or_else(|| at(None))
    };
    let own = crate::keys::boss_room_of(map).map_or(map, |n| crate::keys::dungeon(n).name.get());
    match book.places.iter().find(|p| p.rooms.as_deref() == Some(own)) {
        Some(p) if p.keys.is_empty() => None,
        Some(p) => Some(find(p, &label(rooms, own, name).ok()?)),
        // An area's map is no dungeon's, though its places number rooms.
        None => {
            let part = past(name).ok()?;
            let mut derived = book.places.iter().filter(|p| !p.keys.is_empty());
            derived.find_map(|p| find(p, &part)).map(Some)
        }
    }
}

/// The small keys `place` asks by [`rule_at`], resolved for `ctx`.
pub(super) fn small_keys(
    book: &Book,
    rooms: &RoomPlaces,
    place: &Place,
    ctx: &Ctx,
) -> Result<Option<Option<Need>>> {
    let Some(rule) = rule_at(book, rooms, place) else {
        return Ok(None);
    };
    Ok(Some(rule.map(|r| book.need(&r.expr, ctx)).transpose()?))
}

/// What the way into `room` at `era` adds where it's a boss room: its
/// boss key and the small keys its rule asks, or every small key where
/// its dungeon keeps its hand table.
pub(super) fn boss_door_need(
    book: &Book,
    rooms: &RoomPlaces,
    room: &str,
    era: Era,
    ctx: &Ctx,
) -> Result<Option<Need>> {
    door_need(book, rooms, room, &(room.to_owned(), era), ctx)
}

/// [`boss_door_need`] by the small key rule of `place`, the first past the
/// door.
pub(super) fn door_need(
    book: &Book,
    rooms: &RoomPlaces,
    room: &str,
    place: &Place,
    ctx: &Ctx,
) -> Result<Option<Need>> {
    let Some(n) = crate::keys::boss_room_of(room) else {
        return Ok(None);
    };
    let small = match small_keys(book, rooms, place, ctx)? {
        Some(small) => small,
        None => crate::keys::smalls(n, crate::keys::copies_of(n), ctx),
    };
    // Ganon's Castle's key may come from a goal: its word says which.
    let key = match n == crate::keys::castle() {
        true => book.resolve(Setting::GanonsBossKey.word(), ctx)?,
        false => crate::keys::boss_key(n),
    };
    Ok(Some(crate::keys::boss_door(key, small)))
}

/// Each [`counted`] dungeon's rules; only `only`'s when it names one by
/// its id (`fire-temple`).
pub fn every(
    romfs: &ounce_romfs::Romfs,
    book: &Book,
    only: Option<&str>,
) -> Result<Vec<(usize, Vec<Rule>)>> {
    let bare = super::nothing::Bare::build(romfs, book)?;
    let mut opened = super::nothing::settings();
    opened.extend([(OPEN, true.into())]);
    let open = Ctx::unrolled(&NewGame::from_settings(&opened, &[])?);
    let mut out = Vec::new();
    for (n, d) in counted()? {
        if only.is_some_and(|o| o != d.id) {
            continue;
        }
        let scope = Scope::new(&bare.world, book, &bare.ctx, Some(d), d.id)?;
        let [off, on] =
            [&bare.ctx, &open].map(|ctx| rules(&bare, book, ctx, &scope, n).with_context(|| d.id));
        out.push((
            n,
            off?.into_iter()
                .zip(on?)
                .map(|(a, b)| joined(a, b))
                .collect(),
        ));
    }
    Ok(out)
}

/// Each dungeon the calculator counts, by its number in
/// [`crate::keys::DUNGEONS`]: all but the Water Temple, which keeps its
/// hand table until its levels are derived.
pub(super) fn counted() -> Result<Vec<(usize, &'static Dungeon)>> {
    let mut out = Vec::new();
    for n in 1..=crate::keys::DUNGEONS.len() {
        let node = crate::keys::dungeon(n).name.get();
        if node == crate::known::flag::WATER_TEMPLE.get() {
            continue;
        }
        let d = (crate::entrances::DUNGEONS.iter())
            .find(|d| d.node.get() == node)
            .with_context(|| format!("no dungeon's map is {node}"))?;
        out.push((n, d));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::known::flag;
    use crate::rules::Have;

    /// Each dungeon's `keys.derived.toml` is what the calculator makes of
    /// the logic now, and every one it makes is read back as written.
    #[test]
    fn the_keys_files_are_fresh() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        for (path, fresh) in files(&romfs, &book).unwrap() {
            let at = std::path::Path::new(crate::rules::LOGIC_DIR).join(&path);
            let committed = std::fs::read_to_string(at).unwrap_or_default();
            assert!(
                committed == fresh,
                "{path} is stale: rewrite it with `zootr logic keys --write`"
            );
        }
    }

    /// The dungeon shortcuts give the worst player more doors to waste keys
    /// on: only a seed with them open asks for those keys.
    #[test]
    fn shut_shortcuts_ask_for_no_more_keys() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let book = Book::load().unwrap();
        let shadow = (book.places.iter())
            .find(|p| p.rooms.as_deref() == Some(flag::SHADOW_TEMPLE.get()))
            .unwrap();
        let rule = shadow.keys.iter().find(|r| r.part == "8").unwrap();
        let ctx = |on: bool| {
            let mut settings = crate::logic::nothing::settings();
            settings.extend([(OPEN, on.into())]);
            Ctx::unrolled(&NewGame::from_settings(&settings, &[]).unwrap())
        };
        let (shut, open) = (ctx(false), ctx(true));
        let one = Expr::Word("keys:shadow-temple:1".into());
        let met = |ctx: &Ctx| {
            let held = match book.need(&one, ctx).unwrap() {
                Need::Items { actors, count } => (actors[0].clone(), count),
                need => panic!("{need:?}"),
            };
            let mut have = Have::default();
            have.items.insert(held.0, held.1);
            let need = book.need(&rule.expr, ctx).unwrap();
            need.met(&have, Era::Adult)
        };
        assert!(met(&shut), "one key, as in the vanilla dungeon");
        assert!(!met(&open));
    }

    /// The Training Ground's maze right side opens from the lava room's
    /// west ledge with no key (the maintainer's play, 2026-12-08), or off
    /// the maze lobby on every key: in the worst order, Link spends the
    /// rest down the left side before its two doors (the key calculator).
    /// The maze path asks 4 either way.
    #[test]
    fn maze_right_opens_by_the_west_door_or_every_key() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        // The Door of Time open, so adult Link goes without the Song of Time.
        let new_game = crate::settings::NewGame {
            keys: crate::settings::DungeonKeys::Singles,
            on: crate::settings::Words::of([crate::settings::DoorOfTime::Open]),
            ..Default::default()
        };
        let checks = crate::roster::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::unrolled(&new_game);
        let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
        let n = crate::keys::dungeon_in(crate::known::flag::GERUDO_TRAINING_GROUND.get()).unwrap();
        let ring = crate::key_tints::ring(n);
        let song = crate::known::item::MELODY_TIME_SONG.get();
        // The Maze Right Central, Side and Key Chests, then the Maze Path
        // First Chest.
        let chests = [
            Check::GerudoTrainingGroundMazeRightCentralChest,
            Check::GerudoTrainingGroundMazeRightSideChest,
            Check::GerudoTrainingGroundMazeRightKeyChest,
            Check::GerudoTrainingGroundMazePathFirstChest,
        ]
        .map(|p| p.hash());
        let got = |keys: u32, song_of_time: bool| {
            let pool = checks.iter().map(crate::keys::held);
            let mut all = crate::fill::everything(&crate::fill::start(&new_game), pool);
            all.items.insert(ring.clone(), keys);
            if !song_of_time {
                all.items.remove(song);
            }
            let sources =
                |s: &super::super::Source| s.item != ring && (song_of_time || s.item != song);
            let at = [world.start()];
            let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
            let seen = world.seen(&play.have);
            chests.map(|hash| {
                (world.locations.iter())
                    .filter(|l| l.hash == hash && seen[l.place])
                    .any(|l| l.need.met(&play.have, Era::Adult))
            })
        };
        assert_eq!(got(0, true), [true, true, true, false]);
        assert_eq!(got(9, false), [true; 4]);
        assert_eq!(got(8, false), [false, false, false, true]);
        assert_eq!(got(3, false), [false; 4]);
    }
}
