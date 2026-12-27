//! The spend sim: a filled seed played round by round with each counted
//! dungeon's small keys spent by the worst player ([`crate::engine::worst`]).
//! Link walks the world up to a counted dungeon's doors and no further.
//! Past them he stands only where every set of locks the worst player
//! could end on, with the keys Link holds by then, leaves a part in reach
//! of the items Link holds, from the doors he walked in by. The seed
//! passes when that play beats Ganondorf. It's a check apart from the
//! counts: a calculator bug can't ship a seed the worst player locks
//! himself out of. A dungeon that keeps its hand counts is left to them
//! ([`crate::keys::by_hand`]).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::sync::Mutex;

use anyhow::{Context, Result, ensure};

use super::scope::Scope;
use super::worst::Atom;
use super::{Gives, Got, Play, World};
use crate::engine::Past;
use crate::engine::worst::{Form, Graph, MAX_WORDS, State, Words};
use crate::keys::{DUNGEONS, by_hand};
use crate::rules::{Book, Ctx, Have, Need};
use crate::world::Era;

/// The checks a stuck seed's reason names before it counts the rest.
const NAMED: usize = 8;

/// Why a seed whose play never settles ([`Sim::play`]) is stuck.
const UNSETTLED: &str = "the worst key spends never settle: \
    what Link finds past a door of theirs gives them a way to shut it";

/// The keys of a dungeon Link holds, and which of its words.
type Held = (u32, Words);

/// What's made for each key, each once: a fill asks the same many times.
type Found<K, V> = Mutex<HashMap<K, V>>;

/// `make`'s value for `key`, from `found` once it's there.
fn found<K: Clone + Eq + Hash, V: Clone>(
    found: &Found<K, V>,
    key: K,
    make: impl FnOnce(&K) -> V,
) -> V {
    if let Some(value) = found.lock().unwrap().get(&key) {
        return value.clone();
    }
    let value = make(&key);
    found.lock().unwrap().insert(key, value.clone());
    value
}

/// A dungeon the sim plays.
struct Dungeon {
    of: crate::dungeon::Dungeon,
    graph: Graph,
    /// Each node, as a why names it ([`super::worst::named`]).
    names: Vec<String>,
    /// Each node's place in the world.
    places: Vec<usize>,
    /// Each word's need and the age it's met at: `None` for the gates'
    /// shared word, which no arc names here: each gate has its own.
    words: Vec<Option<(Need, Era)>>,
    /// What holding each count of its small keys asks, from one up.
    counts: Vec<Need>,
    /// Its water's levels, as the graph numbers them.
    levels: Vec<String>,
    /// The world's edges Link walks in by to stand at each of the
    /// graph's starts: those into its entrance from outside.
    doors: Vec<Vec<usize>>,
    /// The word Link holds once he comes in at each of the graph's
    /// starts, where keys lie inside: the age he stands there at, and
    /// takes a key at. Empty where none do.
    entry: Vec<Words>,
    /// What the worst player can leave ([`Graph::ends`]), by what's held.
    ends: Found<Held, Vec<State>>,
    /// [`Self::sure`], by what's held and the starts come in at.
    sure: Found<(Held, Vec<usize>), [Vec<bool>; 2]>,
}

impl Dungeon {
    /// How many of its keys come in from outside: every one, or none
    /// where they lie inside.
    fn brought(&self) -> u32 {
        self.counts.len() as u32
    }

    /// How many of its keys Link holds with `have`, and which of its words.
    fn held(&self, have: &Have) -> Held {
        let keys = (self.counts.iter())
            .take_while(|n| n.met(have, Era::Adult))
            .count();
        let held = |w: &Option<(Need, Era)>| w.as_ref().is_some_and(|(n, e)| n.met(have, *e));
        let words = (self.words.iter().enumerate())
            .filter(|(_, w)| held(w))
            .fold(0 as Words, |ws, (w, _)| ws | 1 << w);
        (keys as u32, words)
    }

    /// Its starts Link holding `have` comes in at, from the places `at`.
    fn entered(&self, world: &World, at: &[bool], have: &Have) -> Vec<usize> {
        let walks = |&e: &usize| world.crosses(&world.edges[e], at, have);
        let by = self.graph.starts.iter().zip(&self.doors);
        by.filter(|(_, doors)| doors.iter().any(walks))
            .map(|(&s, _)| s)
            .collect()
    }

    /// The words of the ages Link stands inside at, come in at `starts`
    /// ([`Self::entry`]).
    fn ages(&self, starts: &[usize]) -> Words {
        let entered = self.graph.starts.iter().zip(&self.entry);
        let entered = entered.filter(|(s, _)| starts.contains(s));
        entered.fold(0, |ages, (_, age)| ages | age)
    }

    /// Its graph with Link come in at `starts` alone. The worst player
    /// comes in at them all ([`Self::ends`]): he's Link in any play, and
    /// some play may walk up to a door this one hasn't.
    fn link(&self, starts: Vec<usize>) -> Graph {
        Graph {
            starts,
            ..self.graph.clone()
        }
    }

    /// Its nodes Link is sure of with `held`, come in at `starts`, the
    /// worst player spending his keys with Link's own items: those whose
    /// place he stands at whatever was left, then those whose checks he
    /// reaches. A copy alike one he stands at holds the same checks, and
    /// not the same ways on or flags to set. A key that lies inside is
    /// the worst player's too only at an age Link stands there at.
    fn sure(&self, held: Held, starts: Vec<usize>) -> [Vec<bool>; 2] {
        if starts.is_empty() {
            return [(); 2].map(|_| vec![false; self.graph.nodes]);
        }
        let held = (held.0, held.1 | self.ages(&starts));
        found(&self.sure, (held, starts), |(held, starts)| {
            let ends = |&(keys, words): &Held| self.graph.ends(words, keys, self.brought());
            let (ends, words) = (found(&self.ends, *held, ends), held.1);
            let link = self.link(starts.clone());
            [
                link.sure_as(words, &ends, &self.places),
                link.sure(words, &ends),
            ]
        })
    }

    /// How the worst player keeps Link holding `have`, come in from the
    /// places `at`, from `node` or any other of its group in `groups`:
    /// the keys he holds there, the doors they go on first, and the level
    /// the water is left at when it isn't a new game's. `None` when he
    /// doesn't, or Link comes in by no door.
    fn spent(
        &self,
        world: &World,
        (have, at): (&Have, &[bool]),
        node: usize,
        groups: &[usize],
    ) -> Option<String> {
        let (keys, words) = self.held(have);
        let all = self.brought();
        let starts = Some(self.entered(world, at, have)).filter(|s| !s.is_empty())?;
        let words = words | self.ages(&starts);
        let link = self.link(starts);
        let lost = |end: State| !link.sure_as(words, &[end], groups)[node];
        let lost = self.graph.worst(words, keys, all, lost)?;
        let doors: Vec<String> = (lost.locks.into_iter())
            .map(|l| super::worst::door(&self.graph, l, |n| self.names[n].clone()))
            .collect();
        let first = match doors.is_empty() {
            true => String::new(),
            false => format!(", {} first", doors.join(", ")),
        };
        let water = match self.levels.get(lost.level).filter(|_| lost.level > 0) {
            Some(level) => format!(", the water left {level}"),
            None => String::new(),
        };
        // Keys that lie inside aren't Link's to count: the worst player
        // takes them as he goes.
        let held = match self.graph.keys.len() {
            0 => format!("{keys} of its {all} keys"),
            lying => format!("its {lying} keys lying inside"),
        };
        Some(format!("{} with {held}{first}{water}", self.of.label()))
    }
}

/// The dungeons the sim plays in one world: each with small keys that
/// reads its rules there ([`by_hand`]).
pub struct Sim {
    dungeons: Vec<Dungeon>,
    /// Each place's dungeon and node there, if a counted dungeon holds it.
    at: Vec<Option<(usize, usize)>>,
}

/// The places among `kept`, a dungeon's, past a boss door that another
/// dungeon's door leads into.
fn led_to(world: &World, kept: &[bool]) -> HashSet<usize> {
    let doors: HashSet<usize> = world.vias.iter().map(|v| v.edge).collect();
    let mut grew: Vec<usize> = (world.vias.iter())
        .filter(|v| v.boss_room && v.target != v.door)
        .map(|v| world.edges[v.edge].to)
        .filter(|&p| kept[p])
        .collect();
    let mut out: HashSet<usize> = grew.iter().copied().collect();
    while let Some(p) = grew.pop() {
        for (i, e) in world.edges.iter().enumerate() {
            let on = e.from == Some(p) && kept[e.to] && !doors.contains(&i);
            if on && out.insert(e.to) {
                grew.push(e.to);
            }
        }
    }
    out
}

impl Sim {
    /// The sim over `world`, built for `ctx`'s seed.
    pub fn new(world: &World, book: &Book, ctx: &Ctx) -> Result<Self> {
        let ctx = &world.reads(ctx);
        let mut at = vec![None; world.places.len()];
        let mut dungeons = Vec::new();
        for d in DUNGEONS
            .into_iter()
            .filter(|&d| !by_hand(d, ctx.keys.setting()))
        {
            let scope = Scope::of(world, book, ctx, d.word())?;
            // Keys a seed lays inside lie there for the worst player too,
            // and none is brought in.
            let lying = super::worst::lying(book, d);
            let built =
                super::worst::graph(world, book, ctx, &scope, d, lying).with_context(|| d)?;
            // An age's word is Link's by the door he came in at, never
            // by what he holds.
            let mut graph = built.graph;
            let entry = std::mem::take(&mut graph.entry);
            let ages = entry.iter().fold(0, |ages, age| ages | age);
            let need = |(i, atom): (usize, &Atom)| {
                let (w, era) = atom.as_ref().filter(|_| ages & (1 << i) == 0)?;
                Some((built.resolved[w].clone(), era.unwrap_or(Era::Adult)))
            };
            let mut words: Vec<_> = built.words.iter().enumerate().map(need).collect();
            let shared = built.words.iter().position(Option::is_none);
            let mut word = |need: Need, era: Era| {
                let gate = Some((need, era));
                words.iter().position(|x| *x == gate).unwrap_or_else(|| {
                    words.push(gate);
                    words.len() - 1
                })
            };
            // Link passes a gate as logic does, by its edge's own need,
            // and takes a key by all its check asks.
            for (arc, need, era) in built.gates {
                graph.arcs[arc].need = Form::Word(word(need, era));
            }
            for (source, need, era) in built.takes {
                let shared = shared.context("a take with no gate")?;
                let take = &mut graph.sources[source].need;
                *take = take.renamed(shared, word(need, era));
            }
            ensure!(words.len() <= MAX_WORDS, "{d}: {} words", words.len());
            graph.words = words.len();
            let brought = match lying.is_empty() {
                true => d.keys(),
                false => 0,
            };
            let counts = (1..=brought)
                .map(|k| crate::keys::smalls(d, k, ctx).context("a count of keys"))
                .collect::<Result<_>>()?;
            // A boss's room another door leads into is past none of this
            // dungeon's locks.
            let free = led_to(world, &scope.kept);
            for (node, &p) in built.places.iter().enumerate() {
                at[p] = (!free.contains(&p)).then_some((dungeons.len(), node));
            }
            let name = |&p: &usize| super::worst::named(None, d.name().get(), &world.places[p].0);
            // He walks in by any edge to the entrance from outside it.
            let inner: HashSet<usize> = built.places.iter().copied().collect();
            let outside = |from: Option<usize>| from.is_none_or(|f| !inner.contains(&f));
            let ways = |&door: &usize| {
                let into = |(_, e): &(usize, &super::Edge)| e.to == door && outside(e.from);
                let ways = world.edges.iter().enumerate().filter(into);
                ways.map(|(i, _)| i).collect()
            };
            dungeons.push(Dungeon {
                of: d,
                graph,
                names: built.places.iter().map(name).collect(),
                words,
                counts,
                levels: built.levels,
                doors: built.doors.iter().map(ways).collect(),
                entry,
                places: built.places,
                ends: Mutex::default(),
                sure: Mutex::default(),
            });
        }
        Ok(Self { dungeons, at })
    }

    /// What Link has past the doors he walks up to from the places `at`,
    /// holding `have`, each dungeon's keys and words being `held`: the
    /// places he's sure to stand at, and those whose checks he's sure of
    /// ([`Dungeon::sure`]).
    fn past(&self, world: &World, held: &[Held], at: &[bool], have: &Have) -> Past {
        let mut past = Past::default();
        for (d, &held) in self.dungeons.iter().zip(held) {
            let sure = d.sure(held, d.entered(world, at, have));
            let [at, checks] = sure.map(|sure| {
                let ours = |(p, sure): &(&usize, bool)| *sure && self.at[**p].is_some();
                (d.places.iter().zip(sure).filter(ours)).map(|(&p, _)| p)
            });
            past.at.extend(at);
            past.checks.extend(checks);
        }
        past
    }

    /// `items` played from a new game with `start`, as [`Graph::play`](crate::engine::Graph::play),
    /// with each counted dungeon's keys spent by the worst player, and by
    /// the end the places Link stands at, then those whose checks he
    /// reaches. `None` when it never settles: what Link finds past a
    /// door gives the worst player a way to shut it.
    pub fn play(
        &self,
        world: &World,
        start: &Have,
        items: &HashMap<u64, &str>,
    ) -> Option<(Play, [Vec<bool>; 2])> {
        let held =
            |have: &Have| -> Vec<Held> { self.dungeons.iter().map(|d| d.held(have)).collect() };
        // The worst player holds what Link ends with, so each play is
        // of what the last one held, until one ends holding the same.
        let mut tried = vec![held(start)];
        loop {
            let last = tried.last()?;
            let past = |at: &[bool], have: &Have| self.past(world, last, at, have);
            let outside = |p: usize| self.at[p].is_none();
            let (play, at) = world.play_past(&[world.start], &outside, &past, start, items);
            let next = held(&play.have);
            if next == *last {
                return Some((play, at));
            }
            if tried.contains(&next) {
                return None;
            }
            tried.push(next);
        }
    }

    /// Why the worst player keeps Link from beating `items`, which logic
    /// plays as `logic`: where the two part ways ([`Self::parted`]), then
    /// the checks logic reaches and the sim doesn't.
    /// `None` when the sim beats it, or when logic itself doesn't (a fill
    /// asks every provable check reached, not Ganondorf).
    pub fn stuck(
        &self,
        world: &World,
        start: &Have,
        items: &HashMap<u64, &str>,
        logic: &Play,
    ) -> Option<String> {
        if !world.beaten(&logic.have) {
            return None;
        }
        let Some((play, at)) = self.play(world, start, items) else {
            return Some(UNSETTLED.into());
        };
        if world.beaten_at(&at[0], &play.have) {
            return None;
        }
        let lost = logic
            .reached
            .difference(&play.reached)
            .map(|&h| Book::named(h))
            .collect();
        Some(format!(
            "the worst key spends keep Link from Ganondorf and {}. {}",
            listed(lost),
            self.parted(world, &play, &at)
        ))
    }

    /// Where logic and the sim's `play` part ways: the checks and sources
    /// logic opens with what that play leaves Link holding, at places the
    /// sim keeps him from (`at` being those he stands at, then those
    /// whose checks he reaches), under how the worst player shuts each
    /// dungeon's ([`Dungeon::spent`]). A rule and the sim disagree there.
    /// The rest of what the sim loses only follows.
    fn parted(&self, world: &World, play: &Play, [at, near]: &[Vec<bool>; 2]) -> String {
        let seen = world.seen(&play.have);
        let opens = |p: usize, need: &Need| seen[p] && need.met(&play.have, world.places[p].1);
        // A check is lost with every copy alike its place, a source with
        // its own place.
        let how = |p: usize, check: bool| {
            let reach = if check { near } else { at };
            let spent = self.at[p].filter(|_| !reach[p]).and_then(|(d, node)| {
                let d = &self.dungeons[d];
                let groups = if check { &d.graph.alike } else { &d.places };
                d.spent(world, (&play.have, at), node, groups)
            });
            spent.unwrap_or_else(|| "Past what they shut".into())
        };
        let mut shut: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for l in &world.locations {
            if opens(l.place, &l.need) && !play.reached.contains(&l.hash) {
                shut.entry(how(l.place, true))
                    .or_default()
                    .push(Book::named(l.hash));
            }
        }
        // A flag is taken by each of its sources, an item by its first.
        let took = |got: &Got| match got {
            Got::Source(i) => Some(*i),
            Got::Check(_) => None,
        };
        let took: HashSet<usize> = play.rounds.iter().flatten().filter_map(took).collect();
        let held: HashSet<&str> = took.iter().map(|&i| &*world.sources[i].name).collect();
        for (i, s) in world.sources.iter().enumerate() {
            let taken = took.contains(&i) || s.gives != Gives::Flag && held.contains(&*s.name);
            let at = s.places.iter().find(|&&p| opens(p, &s.need));
            if let Some(&p) = at.filter(|_| !taken) {
                shut.entry(how(p, false)).or_default().push(s.name.clone());
            }
        }
        if shut.is_empty() {
            return "Logic opens nothing they shut with what Link holds by then".into();
        }
        let shut: Vec<String> = (shut.into_iter())
            .map(|(how, names)| format!("{how}: {}", listed(names)))
            .collect();
        format!("Logic opens what they shut. {}", shut.join(". "))
    }
}

/// The first [`NAMED`] of `names` in order, and how many more there are.
fn listed(mut names: Vec<String>) -> String {
    names.sort();
    names.dedup();
    let more = names.len().saturating_sub(NAMED);
    names.truncate(NAMED);
    match more {
        0 => names.join(", "),
        n => format!("{} and {n} more", names.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::fixture::{A, B, C, K, at, edge, item, items};
    use crate::engine::worst::{Arc, Source};

    /// A hall off a field, past `B`. Two caves off the hall, a lock on
    /// each and an item in each, and a back room off both caves with a
    /// third. The field's own way into the second cave, past `C`, is no
    /// door of the dungeon's until a test makes it one.
    fn caves() -> (World, Sim) {
        let place = |name: &str| (name.to_owned(), Era::Child);
        let names = ["Field", "Hall", "Cave_A", "Cave_B", "Back"];
        let world = World::of(crate::engine::Graph {
            places: names.map(|n| place(&format!("Fake{n}"))).into(),
            edges: vec![
                edge(0, 1, item(B)),
                edge(1, 2, item(K)),
                edge(1, 3, item(K)),
                edge(2, 4, Need::Always),
                edge(3, 4, Need::Always),
                edge(0, 3, item(C)),
            ],
            locations: vec![
                at(1, 2, Need::Always),
                at(2, 3, item(A)),
                at(3, 4, Need::Always),
            ],
            ..Default::default()
        });
        let arc = |from, to, need| Arc { from, to, need };
        let dungeon = Dungeon {
            of: crate::dungeon::Dungeon::BottomOfTheWell,
            names: ["hall", "cave A", "cave B", "back"]
                .map(String::from)
                .into(),
            places: (1..5).collect(),
            graph: Graph {
                nodes: 4,
                starts: vec![0],
                arcs: vec![
                    arc(0, 1, Form::Lock(0)),
                    arc(0, 2, Form::Lock(1)),
                    arc(1, 3, Form::True),
                    arc(2, 3, Form::True),
                ],
                locks: 2,
                ..Default::default()
            },
            words: vec![],
            counts: vec![item(K), items(K, 2)],
            levels: vec![],
            doors: vec![vec![0]],
            entry: vec![],
            ends: Mutex::default(),
            sure: Mutex::default(),
        };
        let at = (0..5).map(|place: usize| Some((0, place.checked_sub(1)?)));
        let (dungeons, at) = (vec![dungeon], at.collect());
        (world, Sim { dungeons, at })
    }

    /// `keys` keys and the hall's `B`, if `door`.
    fn held(keys: u32, door: bool) -> Have {
        let mut have = Have::default();
        (0..keys).for_each(|_| have.add(K));
        door.then(|| have.add(B));
        have
    }

    #[test]
    fn one_key_for_two_locks_lets_link_in_neither_cave_for_sure() {
        let (world, sim) = caves();
        let played = |keys| {
            let items = HashMap::from([(1, A)]);
            let (play, [at, _]) = sim.play(&world, &held(keys, true), &items).unwrap();
            (play.reached, at)
        };
        // The back room is past whichever lock the key went on: it's
        // Link's, though he's sure of neither cave on his way.
        assert_eq!(
            played(1),
            (HashSet::from([3]), vec![true, true, false, false, true])
        );
        // The first cave's item opens the second's check.
        assert_eq!(played(2), (HashSet::from([1, 2, 3]), vec![true; 5]));
    }

    #[test]
    fn a_dungeon_link_cant_walk_up_to_is_shut() {
        let (world, sim) = caves();
        let (play, [at, near]) = sim.play(&world, &held(2, false), &HashMap::new()).unwrap();
        assert_eq!(at, [true, false, false, false, false]);
        assert_eq!(near, at);
        assert!(play.reached.is_empty());
    }

    /// The door's item lies past the door: Link never holds it, though a
    /// play that began past the door would.
    #[test]
    fn what_lies_past_a_door_doesnt_open_it() {
        let (world, sim) = caves();
        let items = HashMap::from([(3, B)]);
        let (play, [at, _]) = sim.play(&world, &held(2, false), &items).unwrap();
        assert_eq!(at, [true, false, false, false, false]);
        assert!(play.reached.is_empty());
    }

    /// The second cave has a door of its own, and its lock is on the
    /// way from it to the back room. Link comes in by the hall alone,
    /// where the first cave's lock is the only one in reach. The worst
    /// player came in by either door.
    #[test]
    fn the_worst_player_comes_in_by_a_door_link_hasnt() {
        let (world, mut sim) = caves();
        let dungeon = &mut sim.dungeons[0];
        let arc = |from, to, need| Arc { from, to, need };
        dungeon.graph.starts = vec![0, 2];
        dungeon.doors = vec![vec![0], vec![5]];
        dungeon.graph.arcs = vec![
            arc(0, 1, Form::Lock(0)),
            arc(1, 3, Form::True),
            arc(2, 3, Form::Lock(1)),
        ];
        let stood = |keys| {
            let (_, [at, _]) = sim.play(&world, &held(keys, true), &HashMap::new())?;
            Some(at)
        };
        assert_eq!(stood(1), Some(vec![true, true, false, false, false]));
        assert_eq!(stood(2), Some(vec![true, true, true, false, true]));
    }

    /// Two keys lie inside, none brought in: one in the hall and one at
    /// the second cave's own door, each taken at its door's age. A key at
    /// a door Link hasn't come in by is no one's: the worst player has
    /// the hall's alone for two locks. Come in by both, both are spent.
    #[test]
    fn a_key_lies_untaken_at_a_door_link_hasnt_come_in_by() {
        let stood = |doors: Vec<Vec<usize>>| {
            let (world, mut sim) = caves();
            let dungeon = &mut sim.dungeons[0];
            let lies = |at, age, flag| Source {
                at: vec![at],
                need: Form::Word(age),
                flag,
            };
            (dungeon.counts, dungeon.words) = (vec![], vec![None, None]);
            (dungeon.doors, dungeon.entry) = (doors, vec![1, 2]);
            let graph = &mut dungeon.graph;
            graph.starts = vec![0, 2];
            graph.sources = vec![lies(0, 0, 0), lies(2, 1, 1)];
            (graph.words, graph.flags, graph.keys) = (2, 2, vec![0, 1]);
            let (_, [at, _]) = sim.play(&world, &held(0, true), &HashMap::new()).unwrap();
            at
        };
        assert_eq!(
            stood(vec![vec![0], vec![5]]),
            [true, true, false, false, true]
        );
        assert_eq!(stood(vec![vec![0], vec![0]]), [true; 5]);
    }

    /// The caves hold the same checks. With one key Link is in one of
    /// them, so both caves' checks are his, and he stands in neither:
    /// what's on from a cave isn't.
    #[test]
    fn alike_caves_share_their_checks_and_not_where_link_stands() {
        let (world, mut sim) = caves();
        sim.dungeons[0].graph.alike = vec![0, 1, 1, 2];
        let items = HashMap::from([(1, A)]);
        let (play, [at, near]) = sim.play(&world, &held(1, true), &items).unwrap();
        assert_eq!(at, [true, true, false, false, true]);
        assert_eq!(near, [true; 5]);
        assert_eq!(play.reached, HashSet::from([1, 2, 3]));
    }

    /// The first cave holds the item that reaches the second lock: with
    /// it the worst player may shut the cave it came from, and without
    /// it he can't. No play is of what it ends holding.
    #[test]
    fn a_play_that_never_settles_is_none() {
        let (world, mut sim) = caves();
        let dungeon = &mut sim.dungeons[0];
        dungeon.words = vec![Some((item(A), Era::Child))];
        dungeon.graph.words = 1;
        let arc = |from, to, need| Arc { from, to, need };
        dungeon.graph.arcs = vec![
            arc(0, 1, Form::Lock(0)),
            arc(0, 3, Form::Word(0)),
            arc(3, 2, Form::Lock(1)),
        ];
        let items = HashMap::from([(1, A)]);
        assert!(sim.play(&world, &held(1, true), &items).is_none());
        // With both keys neither lock is the worst player's to waste.
        assert!(sim.play(&world, &held(2, true), &items).is_some());
    }

    #[test]
    fn a_shut_cave_goes_by_the_keys_held_and_the_door_they_went_on() {
        let (world, sim) = caves();
        let spent = |door| {
            let have = held(1, door);
            sim.dungeons[0].spent(&world, (&have, &[true, false, false, false, false]), 1, &[])
        };
        assert_eq!(
            spent(true).as_deref(),
            Some("Bottom of the Well with 1 of its 2 keys, the door from hall to cave B first")
        );
        // No door he comes in by, no spend to blame.
        assert_eq!(spent(false), None);
    }
}
