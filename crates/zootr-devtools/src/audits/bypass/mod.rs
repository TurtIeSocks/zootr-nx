//! The bypass audit (leak net spec): every shutter, flagged door, cracked
//! wall, rock and tombstone a derived link cites is there to block
//! something. Holding every item and the cheapest set that meets a gate's
//! need, logic finds the parts its links lead to. Then, holding every item
//! but those that meet its need, and with every link citing it removed,
//! it plays again. When none of those parts is lost, logic has found a
//! way round it without meeting its need: a real one or a leak.
//!
//! [`FILE`] has a row for each bypass at each age: `ok` once a playtest or
//! a guide's line settles it as real, else `open`, a leak to triage. The
//! dump-backed test fails on a bypass with no row and on a row whose
//! bypass is gone. `ZOOTR_BYPASS=update` keeps the `ok` rows and rewrites
//! the `open` ones; the `open` rows main had on 2026-12-07 are the
//! baseline, which only shrinks as each place is triaged. It grew once,
//! on 2026-12-12, when holding every item came to include the items the
//! shuffles add: 24 gates logic hadn't reached before.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use zootr_game::world::Era;
use zootr_logic::logic::scope::Scope;
use zootr_logic::logic::{Edge, Gives, Graph, Source};
use zootr_logic::rules::rooms::room_part;
use zootr_logic::rules::{Book, Have, Need, flag_hash, water_word};
use zootr_seed::bare::{self, Bare, Set, cheapest};

pub mod gates;
mod report;

pub use report::report;

/// Every bypass the audit finds, in the logic data folder.
pub const FILE: &str = "bypass.tsv";
const HEADER: &str = "place\tgate\tage\tneed\trooms\tstatus\twhy\tevidence";

/// What removing a gate's links does.
#[derive(Debug, PartialEq)]
pub(crate) enum Judged {
    /// None of its links is taken: nothing to test.
    Unreached,
    /// These places behind it are lost.
    Holds(Vec<usize>),
    /// Nothing behind it is lost: the places its taken links lead to, and
    /// the edges of the way logic takes to the first of them without it.
    Bypassed {
        behind: Vec<usize>,
        route: Vec<usize>,
    },
}

/// What a gate's audit holds.
pub(crate) struct Holding<'a> {
    /// Everything and the gate's need: what finds the parts behind it.
    pub with: &'a Have,
    /// Everything but what meets the gate's need.
    pub without: &'a Have,
    /// The sources play takes without the need: none that gives it.
    pub sources: &'a dyn Fn(&Source) -> bool,
    /// The place standing for each place's part: a part's start-level
    /// copy for each of its water levels' copies, else the place itself.
    pub part: &'a dyn Fn(usize) -> usize,
}

/// Whether `world` reaches what the edges `cut` lead to without them and
/// without their need, played from `from` among the places `inside` keeps.
pub(crate) fn judge(
    world: &mut Graph,
    from: &[usize],
    inside: &dyn Fn(usize) -> bool,
    holding: &Holding,
    cut: &[usize],
) -> Judged {
    let reach = |world: &Graph, have: &Have, sources: &dyn Fn(&Source) -> bool| {
        let play = world.play_in(from, inside, sources, have, &HashMap::new());
        let seen = world.seen_in(from, inside, &play.have);
        (seen, play.have)
    };
    let (seen, held) = reach(world, holding.with, &|_| true);
    let taken = |e: &Edge| {
        let era = world.places[e.to].1;
        inside(e.to) && e.from.is_some_and(|f| seen[f]) && e.need.met(&held, era)
    };
    let mut behind: Vec<usize> = (cut.iter().map(|&i| &world.edges[i]))
        .filter(|e| taken(e))
        .map(|e| e.to)
        .collect();
    behind.sort_unstable();
    behind.dedup();
    if behind.is_empty() {
        return Judged::Unreached;
    }
    // The edges left, by their index in the whole.
    let cut: BTreeSet<usize> = cut.iter().copied().collect();
    let mut all: Vec<Option<Edge>> = std::mem::take(&mut world.edges)
        .into_iter()
        .map(Some)
        .collect();
    let left: Vec<usize> = (0..all.len()).filter(|i| !cut.contains(i)).collect();
    world.edges = left.iter().map(|&i| all[i].take().expect("once")).collect();
    let (without, held) = reach(world, holding.without, holding.sources);
    // A part is lost only when none of its copies is reached: a copy at
    // another water level is the same floor.
    let kept: BTreeSet<usize> = (0..without.len())
        .filter(|&i| without[i])
        .map(holding.part)
        .collect();
    let lost: Vec<usize> = (behind.iter().copied())
        .filter(|&i| !without[i] && !kept.contains(&(holding.part)(i)))
        .collect();
    let judged = match lost.is_empty() {
        false => Judged::Holds(lost),
        true => {
            let route = route(world, from, inside, &held, &behind);
            let route = route.into_iter().map(|i| left[i]).collect();
            Judged::Bypassed { behind, route }
        }
    };
    for (i, e) in left.into_iter().zip(std::mem::take(&mut world.edges)) {
        all[i] = Some(e);
    }
    world.edges = all.into_iter().map(|e| e.expect("restored")).collect();
    judged
}

/// The fewest edges from `from` to any of `to`, among the places `inside`
/// keeps, holding `have`.
fn route(
    world: &Graph,
    from: &[usize],
    inside: &dyn Fn(usize) -> bool,
    have: &Have,
    to: &[usize],
) -> Vec<usize> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); world.places.len()];
    let mut warps: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for (i, e) in world.edges.iter().enumerate() {
        match e.from {
            Some(f) => out[f].push(i),
            None => warps[world.places[e.to].1 as usize].push(i),
        }
    }
    let mut via: Vec<Option<usize>> = vec![None; world.places.len()];
    let mut seen = vec![false; world.places.len()];
    let mut todo: std::collections::VecDeque<usize> = from.iter().copied().collect();
    from.iter().for_each(|&f| seen[f] = true);
    while let Some(p) = todo.pop_front() {
        if to.contains(&p) {
            let mut edges = Vec::new();
            let mut at = p;
            while let Some(i) = via[at] {
                edges.push(i);
                match world.edges[i].from {
                    Some(f) if f != at => at = f,
                    _ => break,
                }
            }
            edges.reverse();
            return edges;
        }
        let era = world.places[p].1;
        for &i in out[p].iter().chain(&warps[era as usize]) {
            let e = &world.edges[i];
            if !seen[e.to] && inside(e.to) && e.need.met(have, world.places[e.to].1) {
                seen[e.to] = true;
                via[e.to] = Some(i);
                todo.push_back(e.to);
            }
        }
    }
    Vec::new()
}

/// One gate at one age.
#[derive(Debug)]
pub struct Finding {
    /// Its place's folder under `areas/`.
    pub place: String,
    pub era: Era,
    pub gate: u64,
    pub name: String,
    pub need: String,
    /// Where the links citing it leave from, as room files write them.
    pub rooms: Vec<String>,
    pub verdict: Verdict,
}

#[derive(Debug)]
pub enum Verdict {
    /// Something behind it is lost without its links.
    Holds,
    /// None of its links is taken holding its need.
    Unreached,
    /// Its need isn't a rule logic reads.
    Unread(String),
    /// Nothing is lost: the parts its links lead to, and logic's way to
    /// the first without them.
    Bypassed {
        cuts: Vec<String>,
        route: Vec<String>,
    },
}

impl Finding {
    /// Its key in the lists: place, gate, age.
    pub fn key(&self) -> (String, u64, Era) {
        (self.place.clone(), self.gate, self.era)
    }

    pub fn bypassed(&self) -> bool {
        matches!(self.verdict, Verdict::Bypassed { .. })
    }
}

/// Everything but what meets a need: its items, and the sources that
/// give them or its flags.
pub(crate) struct Without {
    pub(crate) have: Have,
    items: BTreeSet<String>,
    flags: BTreeSet<u32>,
}

impl Without {
    fn new(everything: &Have, need: &Need) -> Self {
        let mut items = BTreeSet::new();
        need.items(&mut items);
        let mut short = Set {
            items: items.into_iter().map(|a| (a.to_owned(), 1)).collect(),
            ..Set::default()
        };
        flags_of(need, &mut short.flags);
        Self::short(everything, &short)
    }

    /// `everything` holding fewer of each actor in `short` than it counts
    /// and none of its flags, and no source that gives one.
    pub(crate) fn short(everything: &Have, short: &Set) -> Self {
        let mut have = everything.clone();
        for (a, &n) in &short.items {
            match have.items.get_mut(a) {
                Some(held) if n > 1 => *held = (*held).min(n - 1),
                _ => {
                    have.items.remove(a);
                }
            }
        }
        let items = short.items.keys().cloned().collect();
        let flags = short.flags.iter().filter_map(|f| flag_hash(f)).collect();
        Self { have, items, flags }
    }

    pub(crate) fn keeps(&self, s: &Source) -> bool {
        match s.gives {
            Gives::Item => !self.items.contains(&s.item),
            Gives::Flag => flag_hash(&s.item).is_none_or(|h| !self.flags.contains(&h)),
        }
    }
}

/// Every flag `need` asks.
fn flags_of(need: &Need, out: &mut BTreeSet<String>) {
    match need {
        Need::Flag(f) => {
            out.insert(f.clone());
        }
        Need::All(needs) | Need::Any(needs) => needs.iter().for_each(|n| flags_of(n, out)),
        _ => {}
    }
}

/// Each live room link's edges in `world`, by its room's index in the
/// book's rooms and its own in the room's. A link's edge is the one from
/// its part to the part it leads to with its rule: two links alike in
/// all three are one way, so which takes which doesn't matter.
fn link_edges(bare: &Bare, book: &Book) -> HashMap<(usize, usize), Vec<usize>> {
    let world = &bare.world;
    let index: HashMap<(&str, Era), usize> = (world.places.iter().enumerate())
        .map(|(i, (n, era))| ((n.as_str(), *era), i))
        .collect();
    let mut by_ends: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    let links = world.boss_links();
    let words = |i: usize| world.edges[i].words.as_ref().or(links.get(&i).copied());
    for (i, e) in world.edges.iter().enumerate() {
        if let (Some(from), Some(_)) = (e.from, words(i)) {
            by_ends.entry((from, e.to)).or_default().push(i);
        }
    }
    let mut out: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (r, room) in book.rooms.iter().enumerate().filter(|(_, r)| r.live) {
        for (l, link) in room.file.link.iter().enumerate() {
            // A link stands at each of its dungeon's water levels.
            for level in bare.rooms.levels(&room.node) {
                let from = (room.file.room, link.from);
                let from = bare.rooms.node_at(&room.node, from, level);
                let to = bare
                    .rooms
                    .node_at(&room.node, (link.to, link.to_part), level);
                for era in Era::BOTH {
                    let ends =
                        (index.get(&(from.as_str(), era))).zip(index.get(&(to.as_str(), era)));
                    let Some((&f, &t)) = ends else { continue };
                    let Some(edges) = by_ends.get_mut(&(f, t)) else {
                        continue;
                    };
                    if let Some(at) = (edges.iter()).position(|&i| words(i) == Some(&link.expr)) {
                        out.entry((r, l)).or_default().push(edges.remove(at));
                    }
                }
            }
        }
    }
    out
}

/// The world's places `kept` keeps, as a world of their own: its edges
/// into them, every source, and no checks. Places keep their indexes;
/// edges are renumbered, `back` gives each its index in the whole.
struct Sub {
    world: Graph,
    index: HashMap<usize, usize>,
    back: Vec<usize>,
}

impl Sub {
    fn new(world: &Graph, kept: &[bool]) -> Self {
        let back: Vec<usize> = (world.edges.iter().enumerate())
            .filter(|(_, e)| kept[e.to] && e.from.is_none_or(|f| kept[f]))
            .map(|(i, _)| i)
            .collect();
        let index = back.iter().enumerate().map(|(s, &i)| (i, s)).collect();
        let world = Graph {
            places: world.places.clone(),
            edges: back.iter().map(|&i| world.edges[i].clone()).collect(),
            sources: world.sources.clone(),
            start: world.start,
            ..Default::default()
        };
        Self { world, index, back }
    }
}

/// Each live place's gates, at each age, or `only`'s.
pub fn audit(romfs: &Romfs, book: &Book, only: Option<&str>) -> Result<Vec<Finding>> {
    let bare = Bare::build(romfs, book)?;
    let links = link_edges(&bare, book);
    let of_edge: HashMap<usize, (usize, usize)> = (links.iter())
        .flat_map(|(&k, edges)| edges.iter().map(move |&e| (e, k)))
        .collect();
    let mut out = Vec::new();
    let live = bare::live(book);
    if let Some(only) = only {
        anyhow::ensure!(live.contains_key(only), "no live place `{only}`");
    }
    for (place, (id, folder)) in live.iter().filter(|(p, _)| only.is_none_or(|o| o == *p)) {
        let rooms: Vec<usize> = (book.rooms.iter().enumerate())
            .filter(|(_, r)| r.live && r.folder == *folder)
            .map(|(i, _)| i)
            .collect();
        // Each part by its place's name, as room files write it, and each
        // of its copies with its water level.
        let places = &bare.rooms;
        let label: HashMap<String, String> = (rooms.iter().map(|&r| &book.rooms[r]))
            .flat_map(|r| {
                let (room, levels) = (r.file.room, places.levels(&r.node));
                let watered = levels.len() > 1;
                (r.file.parts().into_iter()).flat_map(move |p| {
                    levels.clone().into_iter().map(move |level| {
                        let name = match level.filter(|_| watered) {
                            Some(l) => format!("{} ({})", room_part(room, p), water_word(l)),
                            None => room_part(room, p),
                        };
                        (places.node_at(&r.node, (room, p), level), name)
                    })
                })
            })
            .collect();
        let world = &bare.world;
        let name = |p: usize| {
            let node = &world.places[p].0;
            label.get(node).cloned().unwrap_or_else(|| node.clone())
        };
        let step = |e: usize| {
            let edge = &world.edges[e];
            let from = edge.from.map_or("a warp".into(), name);
            match of_edge.get(&e).map(|&(r, l)| &book.rooms[r].file.link[l]) {
                Some(link) => format!(
                    "{from} -> {} by {}: {}",
                    name(edge.to),
                    link.via.word(),
                    link.why
                ),
                None => format!("{from} -> {}", name(edge.to)),
            }
        };
        let gates = gates::gates(book, &rooms);
        // Each place's part's place: a level copy folds to its start copy.
        let index: HashMap<&zootr_logic::logic::Place, usize> = (world.places.iter().enumerate())
            .map(|(i, p)| (p, i))
            .collect();
        let part: Vec<usize> = (world.places.iter().enumerate())
            .map(|(i, (node, era))| {
                let start = (places.start_copy(node).to_owned(), *era);
                index.get(&start).copied().unwrap_or(i)
            })
            .collect();
        let scope =
            Scope::of(world, book, &bare.ctx, id).with_context(|| format!("the scope of {id}"))?;
        let mut sub = Sub::new(world, &scope.kept);
        for era in Era::BOTH {
            // An age with no way in is never there.
            if bare.at(&scope, era).is_none() {
                continue;
            }
            let inside = |i| scope.inside(i, era);
            for gate in gates.values() {
                // Its links in this age's maps.
                let cut: Vec<usize> = (gate.links.iter())
                    .flat_map(|k| links.get(k).into_iter().flatten())
                    .filter_map(|e| sub.index.get(e).copied())
                    .filter(|&e| sub.world.places[sub.world.edges[e].to].1 == era)
                    .collect();
                if cut.is_empty() {
                    continue;
                }
                let here = |k: &(usize, usize)| {
                    let edges = links.get(k).into_iter().flatten();
                    edges
                        .into_iter()
                        .any(|&e| world.places[world.edges[e].to].1 == era)
                };
                let rooms: BTreeSet<String> = (gate.cited.iter().filter(|k| here(k)))
                    .map(|&(r, l)| (&book.rooms[r].file, book.rooms[r].file.link[l].from))
                    .map(|(file, part)| room_part(file.room, part))
                    .collect();
                let finding = |verdict| Finding {
                    place: place.clone(),
                    era,
                    gate: gate.hash,
                    name: gate.name.clone(),
                    need: gate.need.clone(),
                    rooms: rooms.iter().cloned().collect(),
                    verdict,
                };
                let need = match book.resolve(&gate.need, &bare.ctx) {
                    Ok(need) => need,
                    Err(e) => {
                        out.push(finding(Verdict::Unread(format!("{e:#}"))));
                        continue;
                    }
                };
                // An age that can never meet it never passes it.
                let Some(set) = cheapest(&need, era) else {
                    continue;
                };
                let mut with = bare.everything.clone();
                set.add_to(&mut with);
                let without = Without::new(&bare.everything, &need);
                let holding = Holding {
                    with: &with,
                    without: &without.have,
                    sources: &|s| without.keeps(s),
                    part: &|p| part[p],
                };
                let from = &scope.from[era as usize];
                let verdict = match judge(&mut sub.world, from, &inside, &holding, &cut) {
                    Judged::Unreached => Verdict::Unreached,
                    Judged::Holds(_) => Verdict::Holds,
                    Judged::Bypassed { behind, route } => Verdict::Bypassed {
                        cuts: behind.into_iter().map(name).collect(),
                        route: route.into_iter().map(|e| step(sub.back[e])).collect(),
                    },
                };
                out.push(finding(verdict));
            }
        }
    }
    Ok(out)
}

/// What [`FILE`] says of a bypass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Not yet triaged: a leak until shown otherwise.
    Open,
    /// Real: `why` and `evidence` (a playtest or a guide's line) say so.
    Ok,
}

impl Status {
    /// The word [`FILE`] and the report have for it.
    pub fn word(self) -> &'static str {
        match self {
            Status::Open => "open",
            Status::Ok => "ok",
        }
    }

    /// The status `word` names.
    fn of(word: &str) -> Option<Self> {
        [Status::Open, Status::Ok]
            .into_iter()
            .find(|s| s.word() == word)
    }
}

/// A row of [`FILE`].
#[derive(Debug, PartialEq)]
pub struct Row {
    pub place: String,
    pub gate: u64,
    pub era: Era,
    pub need: String,
    /// Where its links leave from, comma apart.
    pub rooms: String,
    pub status: Status,
    pub why: String,
    pub evidence: String,
}

impl Row {
    fn open(f: &Finding) -> Self {
        Self {
            place: f.place.clone(),
            gate: f.gate,
            era: f.era,
            need: f.need.clone(),
            rooms: f.rooms.join(","),
            status: Status::Open,
            why: String::new(),
            evidence: String::new(),
        }
    }

    fn line(&self) -> String {
        [
            &self.place,
            &self.gate.to_string(),
            &self.era.to_string(),
            &self.need,
            &self.rooms,
            self.status.word(),
            &self.why,
            &self.evidence,
        ]
        .join("\t")
    }
}

/// [`FILE`]'s rows, by place, gate and age.
#[derive(Debug, Default)]
pub struct List {
    pub rows: BTreeMap<(String, u64, Era), Row>,
}

impl List {
    pub fn read(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE);
        let text = std::fs::read_to_string(&path).with_context(|| path.display().to_string())?;
        Self::parse(&text).with_context(|| path.display().to_string())
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut lines = text.lines();
        anyhow::ensure!(lines.next() == Some(HEADER), "the header isn't `{HEADER}`");
        let mut out = Self::default();
        for line in lines.filter(|l| !l.is_empty()) {
            let c: Vec<&str> = line.split('\t').collect();
            anyhow::ensure!(c.len() == 8, "`{line}`: not 8 columns");
            let era = match c[2] {
                "child" => Era::Child,
                "adult" => Era::Adult,
                age => anyhow::bail!("`{line}`: no age `{age}`"),
            };
            let status = Status::of(c[5])
                .with_context(|| format!("`{line}`: status `{}` is neither open nor ok", c[5]))?;
            anyhow::ensure!(
                status == Status::Open || !(c[6].is_empty() || c[7].is_empty()),
                "`{line}`: an ok row needs its why and its evidence"
            );
            let row = Row {
                place: c[0].to_owned(),
                gate: (c[1].parse()).with_context(|| format!("gate `{}`", c[1]))?,
                era,
                need: c[3].to_owned(),
                rooms: c[4].to_owned(),
                status,
                why: c[6].to_owned(),
                evidence: c[7].to_owned(),
            };
            let key = (row.place.clone(), row.gate, row.era);
            anyhow::ensure!(out.rows.insert(key, row).is_none(), "`{line}` twice");
        }
        Ok(out)
    }

    /// What its row says of `f`, if it has one.
    pub fn status(&self, f: &Finding) -> Option<Status> {
        self.rows.get(&f.key()).map(|r| r.status)
    }

    /// [`FILE`] with its `ok` rows kept and an `open` row for each of
    /// `found`'s other bypasses.
    pub fn rewrite(&self, found: &[Finding]) -> String {
        let ok = (self.rows.iter()).filter(|(_, r)| r.status == Status::Ok);
        let mut lines: BTreeMap<(String, u64, Era), String> =
            ok.map(|(k, r)| (k.clone(), r.line())).collect();
        for f in found.iter().filter(|f| f.bypassed()) {
            (lines.entry(f.key())).or_insert_with(|| Row::open(f).line());
        }
        let mut out = format!("{HEADER}\n");
        lines.values().for_each(|l| {
            out.push_str(l);
            out.push('\n');
        });
        out
    }
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (place, era, gate, name) = (&self.place, self.era, self.gate, &self.name);
        let rooms = self.rooms.join(", ");
        let head = format!(
            "{place} {era}: {name} {gate} in room {rooms}, needs {}",
            self.need
        );
        match &self.verdict {
            Verdict::Holds => writeln!(f, "{head}: holds"),
            Verdict::Unreached => writeln!(f, "{head}: no link of its is taken"),
            Verdict::Unread(e) => writeln!(f, "{head}: its need doesn't read: {e}"),
            Verdict::Bypassed { cuts, route } => {
                writeln!(
                    f,
                    "{head}: bypassed, {} reached without it",
                    cuts.join(", ")
                )?;
                route.iter().try_for_each(|s| writeln!(f, "    {s}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use oot_api::{Ability, Area, Check, Placement};

    use super::*;
    use zootr_logic::logic::{Gives, Location, Source};
    use zootr_logic::rules::Need;

    const DOOR: &str = "#0d00d00d";

    /// A hall, a vault behind a door that opens on the door's flag, and
    /// with `round`, a walk from the hall round the door into the vault.
    /// The door's edge is the first.
    fn vault(round: bool) -> Graph {
        let place = |name: &str| (name.to_owned(), Era::Child);
        let edge = |from, to, need| Edge {
            from: Some(from),
            to,
            need,
            words: None,
        };
        let mut edges = vec![
            edge(1, 2, Need::Flag(DOOR.into())),
            edge(0, 1, Need::Always),
        ];
        if round {
            edges.push(edge(1, 3, Need::Always));
            edges.push(edge(3, 2, Need::Always));
        }
        Graph {
            places: vec![
                place("FakeKeep_Child"),
                place("FakeKeep_Child#01"),
                place("FakeKeep_Child#02"),
                place("FakeKeep_Child#03"),
            ],
            edges,
            locations: vec![Location {
                hash: 1,
                place: 2,
                need: Need::Always,
            }],
            ..Default::default()
        }
    }

    fn held(flags: &[&str]) -> Have {
        let mut have = Have::default();
        flags.iter().for_each(|f| have.set(f));
        have
    }

    /// `world` without the door's first edge, its need found holding
    /// `with`, then left out.
    fn door(world: &mut Graph, inside: &dyn Fn(usize) -> bool, with: &Have) -> Judged {
        let without = Without::new(&Have::default(), &Need::Flag(DOOR.into()));
        let holding = Holding {
            with,
            without: &without.have,
            sources: &|s| without.keeps(s),
            part: &|p| p,
        };
        judge(world, &[0], inside, &holding, &[0])
    }

    #[test]
    fn a_door_with_a_walk_round_it_is_bypassed() {
        let mut world = vault(true);
        assert_eq!(
            door(&mut world, &|_| true, &held(&[DOOR])),
            Judged::Bypassed {
                behind: vec![2],
                route: vec![1, 2, 3],
            }
        );
        // The door's edge is back where it was.
        assert_eq!(world.edges.len(), 4);
        assert_eq!(world.edges[0].need, Need::Flag(DOOR.into()));
    }

    #[test]
    fn a_door_with_no_way_round_holds() {
        let mut world = vault(false);
        let judged = door(&mut world, &|_| true, &held(&[DOOR]));
        assert_eq!(judged, Judged::Holds(vec![2]));
    }

    /// A door into a part's copy at another water level: the copy is lost
    /// without it, but the part itself is reached round the door, so the
    /// door keeps nothing behind it.
    #[test]
    fn a_part_reached_at_one_level_is_not_lost_at_another() {
        let mut world = vault(true);
        world
            .places
            .push(("FakeKeep_Child#02~low".into(), Era::Child));
        world.edges.push(Edge {
            from: Some(1),
            to: 4,
            need: Need::Flag(DOOR.into()),
            words: None,
        });
        let without = Without::new(&Have::default(), &Need::Flag(DOOR.into()));
        let with = held(&[DOOR]);
        let mut judged = |part: &dyn Fn(usize) -> usize| {
            let holding = Holding {
                with: &with,
                without: &without.have,
                sources: &|s| without.keeps(s),
                part,
            };
            judge(&mut world, &[0], &|_| true, &holding, &[4])
        };
        assert_eq!(judged(&|p| p), Judged::Holds(vec![4]));
        let folded = judged(&|p| if p == 4 { 2 } else { p });
        assert!(matches!(folded, Judged::Bypassed { .. }), "{folded:?}");
    }

    #[test]
    fn a_door_logic_never_opens_is_not_tested() {
        let mut world = vault(true);
        assert_eq!(door(&mut world, &|_| true, &held(&[])), Judged::Unreached);
        // Nor one past the places play keeps.
        let inside = |i| i != 1;
        assert_eq!(door(&mut world, &inside, &held(&[DOOR])), Judged::Unreached);
    }

    /// A second door on the same flag, set by a switch in the hall: no
    /// way round, since play without the need sets no flag it asks.
    #[test]
    fn another_door_on_the_same_need_is_no_way_round() {
        let mut world = vault(false);
        world.edges.push(Edge {
            from: Some(1),
            to: 3,
            need: Need::Flag(DOOR.into()),
            words: None,
        });
        world.edges.push(Edge {
            from: Some(3),
            to: 2,
            need: Need::Always,
            words: None,
        });
        world.sources.push(Source {
            name: "Fake Switch".into(),
            places: vec![1],
            item: DOOR.into(),
            gives: Gives::Flag,
            need: Need::Always,
            words: None,
        });
        let judged = door(&mut world, &|_| true, &Have::default());
        assert_eq!(judged, Judged::Holds(vec![2]));
    }

    /// A maze's pocket behind rocks a bomb breaks, and a hop over its
    /// wall: holding everything but bombs, the feather still hops it.
    #[test]
    fn rocks_with_a_hop_round_them_are_bypassed_while_the_hop_is_held() {
        let item = |a: &str| Need::Items {
            actors: vec![a.into()],
            count: 1,
        };
        let (bomb, feather) = ("Item_FakeBomb", "Item_FakeFeather");
        let mut world = vault(false);
        world.edges[0].need = item(bomb);
        world.edges.push(Edge {
            from: Some(1),
            to: 2,
            need: item(feather),
            words: None,
        });
        let mut judged = |everything: &[&str]| {
            let mut all = Have::default();
            everything.iter().for_each(|a| all.add(a));
            let without = Without::new(&all, &item(bomb));
            let holding = Holding {
                with: &all,
                without: &without.have,
                sources: &|s| without.keeps(s),
                part: &|p| p,
            };
            judge(&mut world, &[0], &|_| true, &holding, &[0])
        };
        assert!(matches!(judged(&[bomb, feather]), Judged::Bypassed { .. }));
        assert_eq!(judged(&[bomb]), Judged::Holds(vec![2]));
    }

    fn bypass(place: &str, gate: u64, era: Era) -> Finding {
        Finding {
            place: place.into(),
            era,
            gate,
            name: "Fake Shutter".into(),
            need: "smash".into(),
            rooms: vec!["1".into(), "2b".into()],
            verdict: Verdict::Bypassed {
                cuts: vec!["3".into()],
                route: vec![],
            },
        }
    }

    #[test]
    fn rewriting_keeps_ok_rows_and_lists_the_rest_open() {
        let text = format!(
            "{HEADER}\n\
             fake-keep\t12\tchild\tsmash\t1\tok\ta ledge\tplaytest 2026-12-07\n\
             fake-keep\t34\tadult\tsmash\t1\topen\t\t\n"
        );
        let list = List::parse(&text).unwrap();
        let ok = bypass("fake-keep", 12, Era::Child);
        assert_eq!(list.status(&ok), Some(Status::Ok));
        assert_eq!(
            list.status(&bypass("fake-keep", 34, Era::Adult)),
            Some(Status::Open)
        );
        assert_eq!(list.status(&bypass("fake-keep", 34, Era::Child)), None);
        // 34 is gone, 56 is new.
        let found = [ok, bypass("fake-keep", 56, Era::Adult)];
        assert_eq!(
            list.rewrite(&found),
            format!(
                "{HEADER}\n\
                 fake-keep\t12\tchild\tsmash\t1\tok\ta ledge\tplaytest 2026-12-07\n\
                 fake-keep\t56\tadult\tsmash\t1,2b\topen\t\t\n"
            )
        );
    }

    #[test]
    fn an_ok_row_needs_its_why_and_its_evidence() {
        for row in [
            "fake-keep\t12\tchild\tsmash\t1\tok\t\tplaytest 2026-12-07",
            "fake-keep\t12\tchild\tsmash\t1\tok\ta ledge\t",
            "fake-keep\t12\tchild\tsmash\t1\tshut\ta ledge\tplaytest",
        ] {
            assert!(List::parse(&format!("{HEADER}\n{row}\n")).is_err(), "{row}");
        }
    }

    /// The audit of every live place, once for the tests that read it.
    fn audited() -> Option<&'static [Finding]> {
        static AUDIT: std::sync::OnceLock<Option<Vec<Finding>>> = std::sync::OnceLock::new();
        AUDIT
            .get_or_init(|| {
                let romfs = zootr_game::game::dev_dump()?;
                Some(audit(&romfs, &Book::load().unwrap(), None).unwrap())
            })
            .as_deref()
    }

    /// [`FILE`] in `dir` as `ZOOTR_BYPASS=update` rewrites it for `found`.
    fn updated(dir: &Path, found: &[Finding]) -> Result<String> {
        let list = match dir.join(FILE).try_exists()? {
            true => List::read(dir)?,
            false => List::default(),
        };
        Ok(list.rewrite(found))
    }

    /// Only a list that isn't there yet starts empty: rewriting one that
    /// won't read would drop its `ok` rows.
    #[test]
    fn an_update_keeps_a_list_it_cant_read() {
        let dir = scratch::dir("zootr-bypass-update");
        std::fs::create_dir_all(&*dir).unwrap();
        assert_eq!(updated(&dir, &[]).unwrap(), format!("{HEADER}\n"));
        std::fs::write(dir.join(FILE), format!("{HEADER}\na bad row\n")).unwrap();
        assert!(updated(&dir, &[]).is_err());
    }

    /// Fails on a bypass with no row, on a row whose bypass is gone, and
    /// on a gate whose need isn't a rule.
    #[test]
    fn every_bypass_has_a_row() {
        let Some(found) = audited() else {
            return;
        };
        let dir = Path::new(zootr_logic::rules::LOGIC_DIR);
        if std::env::var("ZOOTR_BYPASS").as_deref() == Ok("update") {
            std::fs::write(dir.join(FILE), updated(dir, found).unwrap()).unwrap();
        }
        let list = List::read(dir).unwrap();
        let unread: Vec<String> = (found.iter())
            .filter(|f| matches!(f.verdict, Verdict::Unread(_)))
            .map(Finding::to_string)
            .collect();
        assert!(unread.is_empty(), "{}", unread.concat());
        let new: Vec<String> = (found.iter())
            .filter(|f| f.bypassed() && list.status(f).is_none())
            .map(Finding::to_string)
            .collect();
        let bypassed: BTreeSet<_> = (found.iter().filter(|f| f.bypassed()))
            .map(Finding::key)
            .collect();
        let gone: Vec<String> = (list.rows.iter())
            .filter(|(k, _)| !bypassed.contains(*k))
            .map(|(_, r)| r.line())
            .collect();
        assert!(
            new.is_empty() && gone.is_empty(),
            "{FILE} is stale. Fix derive, or settle a real bypass as `ok` with a \
             playtest or a guide's line (`zootr logic bypass PLACE`); \
             ZOOTR_BYPASS=update rewrites the open rows.\n\
             {} bypasses with no row:\n{}\n{} rows whose bypass is gone:\n{}",
            new.len(),
            new.concat(),
            gone.len(),
            gone.join("\n")
        );
    }

    /// The leaks the spec names stay fixed. The maze's shape is
    /// `rocks_with_a_hop_round_them_are_bypassed_while_the_hop_is_held`.
    #[test]
    fn the_known_leaks_stay_shut() {
        let Some(found) = audited() else {
            return;
        };
        let bypassed = |place: Area, gate: &dyn Fn(&Finding) -> bool| -> Vec<String> {
            (found.iter())
                .filter(|f| f.place == place.word() && f.bypassed() && gate(f))
                .map(Finding::to_string)
                .collect()
        };
        // The torch room's shutters to the switch ledge, room 9, which the
        // walk from room 2 landed on (#646, fixed by #1164).
        let shutters = [
            Placement::DodongosCavernTorchRoomShutter1,
            Placement::DodongosCavernTorchRoomShutter2,
        ]
        .map(|p| p.hash());
        let torch = bypassed(Area::DodongosCavern, &|f| shutters.contains(&f.gate));
        assert!(torch.is_empty(), "{}", torch.join("\n"));
        // The Shield Grave Chest's part, which the adult reached round its
        // tombstone through Dampe's race tunnel (#920, fixed by #1161).
        let book = Book::load().unwrap();
        let chest = Check::GraveyardShieldGraveChest.hash();
        let adult = zootr_game::known::map::GRAVEYARD_ADULT.get();
        let part = (book.rooms.iter().filter(|r| r.node == adult))
            .find_map(|r| {
                let c = r.file.check.iter().find(|c| c.hash == chest)?;
                Some(room_part(
                    r.file.room,
                    zootr_logic::rules::rooms::part_of(c.part),
                ))
            })
            .unwrap();
        let grave = bypassed(Area::Graveyard, &|f| match &f.verdict {
            Verdict::Bypassed { cuts, .. } => {
                f.need == Ability::Push.word() && cuts.contains(&part)
            }
            _ => false,
        });
        assert!(grave.is_empty(), "part {part}: {}", grave.join("\n"));
    }
}
