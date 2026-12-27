//! Each dungeon's key rules: the worst-order calculator
//! ([`crate::engine::worst`]) over the world logic plays, one part at each
//! age a node.

use std::collections::HashMap;

use anyhow::{Context, Result, bail, ensure};

use super::regions::map_of;
use super::rooms::{LEVEL, Part, RoomPlaces, named_part};
use super::scope::Scope;
use super::{Place, World};
use crate::dungeon::Dungeon;
use crate::engine::worst::{self, Form, Graph};
use crate::keys::{boss_room_of, by_hand, doors, dungeon_in, open_by_hand};
use crate::lang::setting_id;
use crate::rules::rooms::key_rules::KeyRule;
use crate::rules::rooms::tree;
use crate::rules::rooms::{LOCK, WATER, Water, room_part};
use crate::rules::{ALWAYS, Book, Ctx, Expr, NEVER, Need};
use crate::settings::{KeyMode, Setting};
use crate::vocab;
use crate::world::Era;

/// A word of the dungeon's links, at the one age it means anything at
/// when its rule names `adult` or `child`. `None` for a need built up
/// with no words (a gate's): the worst player meets it, and no rule
/// credits Link with it.
pub type Atom = Option<(String, Option<Era>)>;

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

pub use crate::lang::SETTING;
pub const OPEN: Setting = Setting::DungeonShortcuts;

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

/// An age and the water level a rule is read at ([`level_at`]).
type At<'a> = (Era, Option<&'a str>);

/// The water level the place `place` stands at, beside a dungeon `node`
/// with `water`: its copy's, or the level a new file starts at.
fn level_at<'a>(water: Option<&'a Water>, node: &str, place: &'a str) -> Option<&'a str> {
    let water = water?;
    match place.split_once(LEVEL) {
        Some((_, level)) => Some(level),
        None => (map_of(place) == node).then_some(water.start.as_str()),
    }
}

impl Build<'_> {
    fn form(&mut self, expr: &Expr, at: At) -> Result<Form> {
        Ok(match expr {
            Expr::Word(w) => self.word(w, at)?,
            Expr::All(es) => all(es.iter().map(|e| self.form(e, at)).collect::<Result<_>>()?),
            Expr::Any(es) => any(es.iter().map(|e| self.form(e, at)).collect::<Result<_>>()?),
        })
    }

    fn word(&mut self, w: &str, (era, level): At) -> Result<Form> {
        // The water stands at one level in each copy of a part.
        if let (Some(asked), Some(level)) = (w.strip_prefix(WATER), level) {
            return Ok(if asked == level {
                Form::True
            } else {
                Form::False
            });
        }
        if let Some(id) = w.strip_prefix(LOCK) {
            let id: u64 = id.parse().with_context(|| format!("`{w}`"))?;
            // A door the new game opens is no lock.
            if doors::unlocked(&self.ctx.keys) == Some(id) {
                return Ok(Form::True);
            }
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
        // The seed settles it, not the player: `logic keys` asks both ways.
        if w.strip_prefix(SETTING)
            .is_some_and(|s| setting_id(s) == OPEN.word())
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

    /// What a check asks past its rule ([`super::Location::more`]), as
    /// the graph reads it, and what's left of it for the sim. A flag set
    /// inside is the graph's own: a chest that shows once its room is
    /// cleared holds a key for whoever clears it. The rest is the gates'
    /// shared word.
    fn past(&mut self, more: Option<&Need>) -> (Form, Option<Need>) {
        let (mut forms, mut rest) = (Vec::new(), Vec::new());
        for need in more.into_iter().flat_map(Need::asked) {
            match need {
                Need::Flag(f) if self.flags.contains_key(f) => {
                    forms.push(Form::Flag(self.flags[f]));
                }
                need => rest.push(need.clone()),
            }
        }
        if !rest.is_empty() {
            forms.push(self.atom(None));
        }
        (all(forms), (!rest.is_empty()).then_some(Need::All(rest)))
    }

    /// The word for Link standing in the dungeon at `era`: what coming
    /// in at that age's door asks, and taking a key that lies there.
    fn stands(&mut self, era: Era) -> Form {
        self.atom(Some((era.word().to_owned(), Some(era))))
    }
}

/// A dungeon's graph, and what each of its numbers stands for.
pub struct Built {
    pub graph: Graph,
    /// Each node's place in the world. A place past the water's levels
    /// (the boss's room) is a node at each.
    pub places: Vec<usize>,
    /// The place Link walks in to, to stand at each of the graph's
    /// starts: the entrance, whichever level its copy is at.
    pub doors: Vec<usize>,
    pub words: Vec<Atom>,
    /// Each word's need, resolved.
    pub resolved: HashMap<String, Need>,
    /// Each gate's arc, with the need and age of the edge it stands for:
    /// the gates share one word, which no rule credits Link with.
    pub gates: Vec<(usize, Need, Era)>,
    /// Each source of a key lying inside whose check asks more than its
    /// rule and the flags set inside ([`super::Location::more`]), with
    /// that and its age: a gate beside its rule, as an arc's is.
    pub takes: Vec<(usize, Need, Era)>,
    /// The water's levels by the graph's number for each, a new game's
    /// first: none where the dungeon has no water.
    pub levels: Vec<String>,
}

/// The nodes of a dungeon whose water may have levels.
struct Nodes<'a> {
    world: &'a World,
    /// The dungeon's node, and the part its entrance is: its start
    /// level's copy takes the dungeon's own name.
    node: &'a str,
    entrance: Option<Part>,
    /// Each node's place and level.
    all: Vec<(usize, usize)>,
    /// Each place's nodes.
    of: HashMap<usize, Vec<usize>>,
    /// Each part's copy at each level and age.
    copies: HashMap<(Part, Era, usize), usize>,
}

impl<'a> Nodes<'a> {
    /// The nodes of `places`, where `level` gives a place its level's
    /// number among `levels`, or `None` past them.
    fn new(
        world: &'a World,
        node: &'a str,
        places: impl Iterator<Item = usize>,
        levels: usize,
        level: impl Fn(usize) -> Option<usize>,
    ) -> Self {
        let parts = |off: bool| -> Vec<Part> {
            let names = world.places.iter().map(|p| p.0.as_str());
            (names.filter(|n| n.contains(LEVEL) == off))
                .filter_map(|n| named_part(node, n))
                .collect()
        };
        let here = parts(false);
        let entrance = parts(true).into_iter().find(|p| !here.contains(p));
        let mut nodes = Self {
            world,
            node,
            entrance,
            all: Vec::new(),
            of: HashMap::new(),
            copies: HashMap::new(),
        };
        for p in places {
            let at = match level(p) {
                Some(l) => l..l + 1,
                None => 0..levels.max(1),
            };
            for l in at {
                nodes.of.entry(p).or_default().push(nodes.all.len());
                if let Some(part) = level(p).and_then(|_| nodes.part(p)) {
                    let era = world.places[p].1;
                    nodes.copies.insert((part, era, l), nodes.all.len());
                }
                nodes.all.push((p, l));
            }
        }
        nodes
    }

    /// The part the place `p` is a copy of.
    fn part(&self, p: usize) -> Option<Part> {
        let name = self.world.places[p].0.as_str();
        match name == self.node {
            true => self.entrance,
            false => named_part(self.node, name),
        }
    }

    /// The node of the place `p` at `level`: its part's copy there, or
    /// its own past the levels.
    fn at(&self, p: usize, level: usize) -> Option<usize> {
        let own = || self.of.get(&p)?.iter().find(|&&n| self.all[n].1 == level);
        let copy = |part| self.copies.get(&(part, self.world.places[p].1, level));
        match self.of.get(&p)?.len() {
            1 => self.part(p).and_then(copy).or_else(own).copied(),
            _ => own().copied(),
        }
    }
}

/// The graph of `dungeon`, which `scope` holds in `world`, with a key
/// lying at each of the checks `lying`.
pub fn graph(
    world: &World,
    book: &Book,
    ctx: &Ctx,
    scope: &Scope,
    dungeon: Dungeon,
    lying: &[u64],
) -> Result<Built> {
    let node = dungeon.name().get();
    let water = (book.places.iter())
        .find(|p| p.rooms.as_deref() == Some(node))
        .and_then(|p| p.water.as_ref());
    // A new game's level is the graph's first.
    let levels: Vec<&str> = water.map_or(Vec::new(), |w| {
        let rest = w.levels.iter().filter(|l| **l != w.start);
        [&w.start]
            .into_iter()
            .chain(rest)
            .map(String::as_str)
            .collect()
    });
    let name = |p: usize| world.places[p].0.as_str();
    let level = |p: usize| {
        let at = level_at(water, node, name(p))?;
        levels.iter().position(|l| *l == at)
    };
    let kept = (0..world.places.len()).filter(|&i| scope.kept[i]);
    let nodes = Nodes::new(world, node, kept, levels.len(), level);
    let read_at = |p: usize| (world.places[p].1, level_at(water, node, name(p)));
    let mut b = Build {
        book,
        ctx,
        places: nodes.all.iter().map(|&(p, _)| p).collect(),
        words: Vec::new(),
        locks: Vec::new(),
        flags: HashMap::new(),
        resolved: HashMap::new(),
    };
    let set: Vec<_> = (world.sources.iter())
        .filter(|s| s.gives == super::Gives::Flag)
        .filter(|s| s.places.iter().any(|p| nodes.of.contains_key(p)))
        .collect();
    for s in &set {
        let next = b.flags.len();
        b.flags.entry(s.item.clone()).or_insert(next);
    }
    let mut sources = Vec::new();
    for s in set {
        let expr = (s.words.as_ref()).with_context(|| format!("source {}: no words", s.name))?;
        for (&p, at) in s.places.iter().filter_map(|p| Some((p, nodes.of.get(p)?))) {
            let need = b.form(expr, read_at(p))?;
            let flag = b.flags[&s.item];
            sources.extend(at.iter().map(|&n| worst::Source {
                at: vec![n],
                need: need.clone(),
                flag,
            }));
        }
    }
    let boss = dungeon.boss().map(|r| r.get());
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
        let (Some(at), true) = (nodes.of.get(&from), nodes.of.contains_key(&e.to)) else {
            continue;
        };
        let (to, read) = (name(e.to), read_at(from));
        let era = read.0;
        let words = e.words.as_ref().or(links.get(&i).copied());
        // A tablet's link, between two levels' copies of its part, sets
        // the water. Any other way keeps it: Return to Start, a boss's
        // door.
        let sets = words.is_some()
            && level(from).is_some_and(|l| level(e.to).is_some_and(|m| l != m))
            && nodes.part(from) == nodes.part(e.to);
        for &f in at {
            let t = match sets {
                true => nodes.of[&e.to][0],
                false => (nodes.at(e.to, nodes.all[f].1))
                    .with_context(|| format!("{to}: no copy at the level of {}", name(from)))?,
            };
            let need = match words {
                Some(words) => b.form(words, read)?,
                None if Some(to) == boss => b.form(boss_rule(to)?, read)?,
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
    }
    let (starts, doors): (Vec<usize>, Vec<usize>) = (scope.from.iter().flatten())
        .flat_map(|&p| (0..levels.len().max(1)).map(move |l| (p, l)))
        .filter_map(|(p, l)| Some((nodes.at(p, l)?, p)))
        .unzip();
    // A key that lies inside is in hand only at an age that takes it,
    // so each age's door asks that age: a rule credits a part with what
    // its own age takes, and never with the other's.
    let mut entry = Vec::new();
    if !lying.is_empty() {
        for &p in &doors {
            let Form::Word(w) = b.stands(world.places[p].1) else {
                bail!("{node}: no word for an age");
            };
            entry.push((1 as worst::Words) << w);
        }
    }
    // A key is taken wherever its check is, by the check's own rule, the
    // souls it rests on and whatever else the check asks: a flag of its
    // own says so. A ring is
    // every key at one flag.
    let mut keys = Vec::new();
    let mut takes = Vec::new();
    for hash in lying {
        let flag = b.flags.len();
        b.flags.insert(format!("key {hash:#x}"), flag);
        keys.extend(std::iter::repeat_n(flag, worth(ctx, dungeon)));
        for l in world.locations.iter().filter(|l| l.hash == *hash) {
            let Some(here) = nodes.of.get(&l.place) else {
                continue;
            };
            let era = world.places[l.place].1;
            let asked = l.words.iter().chain(&l.also);
            let asked = asked.map(|e| b.form(e, read_at(l.place)));
            let rule = all(asked.collect::<Result<_>>()?);
            let (more, rest) = b.past(l.more.as_ref());
            let need = all(vec![rule, b.stands(era), more]);
            if need == Form::False {
                continue;
            }
            for &n in here {
                if let Some(rest) = &rest {
                    takes.push((sources.len(), rest.clone(), era));
                }
                sources.push(worst::Source {
                    at: vec![n],
                    need: need.clone(),
                    flag,
                });
            }
        }
    }
    ensure!(
        b.words.len() <= worst::MAX_WORDS,
        "{node}: {} words",
        b.words.len()
    );
    let (level, alike) = match levels.is_empty() {
        true => (Vec::new(), Vec::new()),
        false => (
            nodes.all.iter().map(|&(_, l)| l).collect(),
            alike(world, book, ctx, &nodes, read_at)?,
        ),
    };
    let graph = Graph {
        nodes: nodes.all.len(),
        starts,
        entry,
        arcs,
        sources,
        words: b.words.len(),
        locks: b.locks.len(),
        flags: b.flags.len(),
        level,
        alike,
        keys,
    };
    Ok(Built {
        graph,
        places: b.places,
        doors,
        words: b.words,
        resolved: b.resolved,
        gates,
        takes,
        levels: levels.into_iter().map(str::to_owned).collect(),
    })
}

/// The group each of `nodes` is of ([`Graph::alike`]): a place past the
/// levels is one, and so are the copies of a part whose checks read
/// alike at their levels. A key rule is a check's, so Link at any copy
/// that holds what another does is as good as at the other.
fn alike<'a>(
    world: &World,
    book: &Book,
    ctx: &Ctx,
    nodes: &Nodes,
    read_at: impl Fn(usize) -> At<'a>,
) -> Result<Vec<usize>> {
    // Read apart from the graph's words: these are compared, never met.
    let mut b = Build {
        book,
        ctx,
        places: Vec::new(),
        words: Vec::new(),
        locks: Vec::new(),
        flags: HashMap::new(),
        resolved: HashMap::new(),
    };
    let mut holds: HashMap<usize, Vec<(u64, Form)>> = HashMap::new();
    for l in world
        .locations
        .iter()
        .filter(|l| nodes.of.contains_key(&l.place))
    {
        let rule = match &l.words {
            Some(words) => b.form(words, read_at(l.place))?,
            None => Form::True,
        };
        if rule != Form::False {
            holds.entry(l.place).or_default().push((l.hash, rule));
        }
    }
    holds
        .values_mut()
        .for_each(|h| h.sort_by_key(|(hash, _)| *hash));
    let none = Vec::new();
    // A part's copy is told by what it holds, any other place by its
    // number.
    let key = |p: usize| match (nodes.part(p), nodes.of[&p].len()) {
        (Some(part), 1) => (Some(part), holds.get(&p).unwrap_or(&none), usize::MAX),
        _ => (None, &none, p),
    };
    let mut groups = Vec::new();
    let mut group = |p: usize| {
        let key = (world.places[p].1, key(p));
        groups.iter().position(|g| *g == key).unwrap_or_else(|| {
            groups.push(key);
            groups.len() - 1
        })
    };
    Ok(nodes.all.iter().map(|&(p, _)| group(p)).collect())
}

/// How a keys file names `place`, beside dungeon `node`'s map: its room
/// and part (`12b`), else its map's place word and part
/// (`desert-colossus-adult#01d`), never a map's name.
pub fn label(rooms: &RoomPlaces, node: &str, place: &str) -> Result<String> {
    match rooms.part_at(node, place) {
        Some((room, part)) => Ok(room_part(room, part)),
        None => past(place),
    }
}

/// How a why names `place` beside dungeon `node`'s map: as [`label`] does
/// where a keys file can name it, with `rooms` or by its name alone, else
/// its name. A water level's copy of a part says which ([`leveled`]).
pub fn named(rooms: Option<&RoomPlaces>, node: &str, place: &str) -> String {
    let part = match rooms {
        Some(rooms) => rooms.part_at(node, place),
        None => named_part(node, place),
    };
    let name = part
        .map(|(room, part)| room_part(room, part))
        .or_else(|| past(place).ok())
        .unwrap_or_else(|| place.to_owned());
    leveled(name, place)
}

/// `name` with the water level `place` is a part's copy at: nothing more
/// at the level a new file starts at, or with no water.
pub fn leveled(name: String, place: &str) -> String {
    match place.split_once(LEVEL) {
        Some((_, level)) => format!("{name} at the {level} water"),
        None => name,
    }
}

/// How a why names lock `l` of `graph`: by the first way through its door,
/// each side as `named` has its node.
pub fn door(graph: &Graph, l: usize, named: impl Fn(usize) -> String) -> String {
    let (from, to) = graph.door(l).unwrap_or((0, 0));
    format!("the door from {} to {}", named(from), named(to))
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

/// The place whose rooms are those of the map `node`.
fn place_of<'b>(book: &'b Book, node: &str) -> Option<&'b tree::Place> {
    book.places
        .iter()
        .find(|p| p.rooms.as_deref() == Some(node))
}

/// How many of `dungeon`'s small keys a check that holds them holds: one,
/// or every one where they come as a ring.
pub fn worth(ctx: &Ctx, dungeon: Dungeon) -> usize {
    match ctx.keys.mode(dungeon) {
        KeyMode::Rings => dungeon.keys() as usize,
        KeyMode::Singles => 1,
    }
}

/// The checks `dungeon`'s small keys lie at in a seed that lays them
/// ([`Book::lay`]): none where they may come from anywhere.
pub fn lying(book: &Book, dungeon: Dungeon) -> &[u64] {
    place_of(book, dungeon.name().get()).map_or(&[], |p| &p.lying)
}

/// Whether `dungeon`'s keys file rules its parts, so a check there asks
/// its part's keys ([`rule_at`]) and not every key.
pub fn ruled(book: &Book, dungeon: Dungeon) -> bool {
    place_of(book, dungeon.name().get()).is_some_and(|p| !p.keys.is_empty())
}

/// The small key rule `place` takes from its dungeon's keys file: `None`
/// where no dungeon's rules reach it (outside the dungeons, or one that
/// keeps its hand table), and `Some(None)` where its dungeon's rules ask
/// it no key. A boss room is its dungeon's.
pub fn rule_at<'b>(
    book: &'b Book,
    rooms: &RoomPlaces,
    (name, era): &Place,
) -> Result<Option<Option<&'b KeyRule>>> {
    let map = map_of(name);
    let find = |p: &'b tree::Place, part: &str| {
        let at = |e: Option<Era>| p.keys.iter().find(|r| r.part == part && r.era == e);
        at(Some(*era)).or_else(|| at(None))
    };
    let own = boss_room_of(map).map_or(map, |d| d.name().get());
    Ok(match place_of(book, own) {
        Some(p) if p.keys.is_empty() => None,
        Some(p) => Some(find(p, &label(rooms, own, name)?)),
        // An area's map is no dungeon's, though its places number rooms.
        // No keys file can name one with no place word.
        None => past(name).ok().and_then(|part| {
            let mut derived = book.places.iter().filter(|p| !p.keys.is_empty());
            derived.find_map(|p| find(p, &part)).map(Some)
        }),
    })
}

/// The small keys `place` asks by [`rule_at`], resolved for `ctx`: `None`
/// too where its dungeon keeps its hand counts there ([`by_hand`]). With
/// Keys left open, `hand` is what those counts ask.
pub(super) fn small_keys(
    book: &Book,
    rooms: &RoomPlaces,
    place: &Place,
    ctx: &Ctx,
    hand: impl Fn() -> Option<Need>,
) -> Result<Option<Option<Need>>> {
    let map = map_of(&place.0);
    let dungeon = boss_room_of(map).or_else(|| dungeon_in(map));
    let Some(rule) = rule_at(book, rooms, place)? else {
        return Ok(None);
    };
    let rule = rule.map(|r| book.need(&r.expr, ctx)).transpose()?;
    if let Some(open) = dungeon.and_then(|d| open_by_hand(d, ctx, &hand(), &rule)) {
        return Ok(Some(Some(open)));
    }
    let kept = dungeon.is_some_and(|d| by_hand(d, ctx.keys.setting()));
    Ok((!kept).then_some(rule))
}

/// The small keys `place` asks by its dungeon's keys file in `ctx`'s seed
/// ([`rule_at`]): nothing where no file's rules reach it. A rule under a
/// water level is read at the place's own, as a check there reads it.
pub fn keys_at(book: &Book, rooms: &RoomPlaces, place: &Place, ctx: &Ctx) -> Result<Option<Need>> {
    let leveled = rooms.level_of(&place.0).map(|l| ctx.at_water(Some(l)));
    let ctx = leveled.as_ref().unwrap_or(ctx);
    Ok(small_keys(book, rooms, place, ctx, || None)?.flatten())
}

/// What the way into `room` at `era` adds where it's a boss room: its
/// boss key and the small keys its rule asks, or its hand table's count
/// ([`crate::key_rooms::boss_door`]) where its dungeon keeps one.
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
    let Some(dungeon) = crate::keys::boss_room_of(room) else {
        return Ok(None);
    };
    let hand = || crate::keys::smalls(dungeon, crate::key_rooms::boss_door(dungeon), ctx);
    let small = small_keys(book, rooms, place, ctx, hand)?.unwrap_or_else(hand);
    // Ganon's Castle's key may come from a goal: its word says which.
    let key = match dungeon == Dungeon::GanonsCastle {
        true => book.resolve(Setting::GanonsBossKey.word(), ctx)?,
        false => crate::keys::boss_key(dungeon, ctx),
    };
    Ok(Some(crate::keys::boss_door(key, small)))
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::known::map;
    use crate::rules::Have;
    use crate::settings::{DungeonKeys, NewGame, Words};

    /// A part's copy is read at its own water level, the part's own place
    /// at the level a new file starts at, and a place outside at none.
    #[test]
    fn a_place_is_read_at_the_water_level_it_is_a_copy_at() {
        let water = Water {
            levels: vec!["low".into(), "high".into()],
            start: "high".into(),
        };
        let at = |place| level_at(Some(&water), "FakeWater", place);
        assert_eq!(at("FakeWater#04b~low"), Some("low"));
        assert_eq!(at("FakeWater#04b"), Some("high"));
        assert_eq!(at("FakeWater"), Some("high"));
        assert_eq!(at("FakeField"), None);
        assert_eq!(level_at(None, "FakeWater", "FakeWater#04b"), None);
        // A why says which copy, and a keys file names the part alone.
        let name = named(None, "FakeWater", "FakeWater#04b~low");
        assert_eq!(name, "4b at the low water");
        assert_eq!(named(None, "FakeWater", "FakeWater#04b"), "4b");
    }

    /// `water:low` holds in the low water's copy alone: there a door's
    /// lock is all that's left to ask, and at another level no key opens
    /// the way.
    #[test]
    fn a_water_word_holds_at_its_level_alone() {
        needs_names!();
        let ctx = Ctx::for_checks();
        let mut b = Build {
            book: Book::built_in().unwrap(),
            ctx: &ctx,
            places: vec![],
            words: vec![],
            locks: vec![],
            flags: HashMap::new(),
            resolved: HashMap::new(),
        };
        let door = crate::rules::parse("water:low and lock:7").unwrap();
        let at = |b: &mut Build, level| b.form(&door, (Era::Adult, Some(level))).unwrap();
        assert_eq!(at(&mut b, "low"), Form::Lock(0));
        assert_eq!(at(&mut b, "high"), Form::False);
    }

    /// A place a keys file can't name is an error, not a dungeon that
    /// keeps its hand table.
    #[test]
    fn a_place_no_keys_file_can_name_is_an_error() {
        needs_names!();
        let mut book = Book::load().unwrap();
        let keyed = book.places.iter_mut().find(|p| !p.keys.is_empty()).unwrap();
        keyed.rooms = Some("FakeHall".into());
        let place = ("FakeHall".to_owned(), Era::Adult);
        let got = small_keys(
            &book,
            &RoomPlaces::default(),
            &place,
            &Ctx::for_checks(),
            || None,
        );
        assert!(format!("{:#}", got.unwrap_err()).contains("no place word"));
    }

    /// What the Water Temple's room 8 asks in `ctx`, its hand count `hand`:
    /// its own rule asks 4, at any water. `None` with no game data.
    fn water_room_8(ctx: &Ctx, hand: Option<Need>) -> Option<Option<Option<Need>>> {
        let romfs = crate::game::dev_dump()?;
        let book = Book::built_in().unwrap();
        let exits = crate::world::exits(&romfs).unwrap();
        let rooms = RoomPlaces::new(&book.rooms, &book.places, &exits).unwrap();
        let place = (format!("{}#08", map::WATER_TEMPLE.get()), Era::Adult);
        Some(small_keys(book, &rooms, &place, ctx, || hand.clone()).unwrap())
    }

    fn water_keys(count: u32, ctx: &Ctx) -> Option<Need> {
        crate::keys::smalls(Dungeon::WaterTemple, count, ctx)
    }

    /// With its keys in their own chests the Water Temple keeps its hand
    /// counts: a place of its reads no rule there, and reads its part's
    /// with the keys dealt.
    #[test]
    fn the_water_temple_reads_no_rule_with_its_keys_in_their_chests() {
        for keys in [DungeonKeys::Vanilla, DungeonKeys::Anywhere] {
            let mut settings = crate::settings::favorites::randomizer();
            settings.extend([(Setting::Keys, keys.into())]);
            let ctx = Ctx::unrolled(&NewGame::from_settings(&settings).unwrap());
            let Some(rule) = water_room_8(&ctx, water_keys(3, &ctx)) else {
                return;
            };
            let dealt = keys != DungeonKeys::Vanilla;
            assert_eq!(rule, dealt.then(|| water_keys(4, &ctx)), "{keys:?}");
        }
    }

    /// With Keys left open, as the Archipelago export has it, a place of the
    /// Water Temple asks its hand count under Vanilla and its part's rule
    /// under the rest.
    #[test]
    fn the_water_temple_asks_by_each_open_value_of_keys() {
        let [vanilla, singles] = [DungeonKeys::Vanilla, DungeonKeys::Anywhere];
        let ctx = Ctx {
            open: Words::of([vanilla, singles]),
            ..Ctx::for_checks()
        };
        let Some(rule) = water_room_8(&ctx, water_keys(3, &ctx)) else {
            return;
        };
        let asks = [(vanilla, 3), (singles, 4)].map(|(keys, count)| {
            let word = Need::Setting(keys.at().to_string());
            Need::All(vec![word, water_keys(count, &ctx).unwrap()])
        });
        assert_eq!(rule, Some(Some(Need::Any(asks.into()))));
    }

    /// The dungeon shortcuts give the worst player more doors to waste keys
    /// on: only a seed with them open asks for those keys.
    #[test]
    fn shut_shortcuts_ask_for_no_more_keys() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let shadow = (book.places.iter())
            .find(|p| p.rooms.as_deref() == Some(map::SHADOW_TEMPLE.get()))
            .unwrap();
        let rule = shadow.keys.iter().find(|r| r.part == "8").unwrap();
        let ctx = |on: bool| {
            let mut settings = crate::settings::favorites::randomizer();
            settings.extend([(OPEN, on.into())]);
            Ctx::unrolled(&NewGame::from_settings(&settings).unwrap())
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
}
