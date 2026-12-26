//! The spend sim: a filled seed played round by round with each counted
//! dungeon's small keys spent by the worst player ([`crate::engine::worst`]).
//! A round reaches a part of one only when every set of locks he could end
//! on, with the keys Link holds by then, leaves it in reach of the items
//! Link holds. The seed passes when that play beats Ganondorf. It's a check
//! apart from the counts: a calculator bug can't ship a seed the worst
//! player locks himself out of.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, Result, ensure};

use super::scope::Scope;
use super::{Gives, Got, Play, World};
use crate::engine::worst::{Form, Graph, MAX_WORDS, Words};
use crate::rules::{Book, Ctx, Have, Need};
use crate::settings::DungeonKeys;
use crate::world::Era;

/// The checks a stuck seed's reason names before it counts the rest.
const NAMED: usize = 8;

/// A dungeon the sim plays.
struct Dungeon {
    of: crate::dungeon::Dungeon,
    graph: Graph,
    /// Each node, as a why names it ([`super::worst::named`]).
    names: Vec<String>,
    /// Each word's need and the age it's met at: `None` for the gates'
    /// shared word, which no arc names here: each gate has its own.
    words: Vec<Option<(Need, Era)>>,
    /// What holding each count of its small keys asks, from one up.
    counts: Vec<Need>,
}

impl Dungeon {
    /// How many of its keys Link holds with `have`, and which of its words.
    fn held(&self, have: &Have) -> (u32, Words) {
        let keys = (self.counts.iter())
            .take_while(|n| n.met(have, Era::Adult))
            .count();
        let held = |w: &Option<(Need, Era)>| w.as_ref().is_some_and(|(n, e)| n.met(have, *e));
        let words = (self.words.iter().enumerate())
            .filter(|(_, w)| held(w))
            .fold(0 as Words, |ws, (w, _)| ws | 1 << w);
        (keys as u32, words)
    }

    /// Its nodes Link is sure to reach holding `have`, the worst player
    /// spending his keys with Link's own items.
    fn sure(&self, have: &Have) -> Vec<bool> {
        let (keys, words) = self.held(have);
        (self.graph).sure(words, &self.graph.ends(words, keys))
    }

    /// How the worst player keeps Link holding `have` from `node`: the keys
    /// he holds there and the doors they go on first.
    fn spent(&self, have: &Have, node: usize) -> String {
        let (keys, words) = self.held(have);
        let order = self.graph.worst(words, keys, node).unwrap_or_default();
        let doors: Vec<String> = (order.into_iter())
            .map(|l| super::worst::door(&self.graph, l, |n| self.names[n].clone()))
            .collect();
        let first = match doors.is_empty() {
            true => String::new(),
            false => format!(", {} first", doors.join(", ")),
        };
        let (label, all) = (self.of.label(), self.of.keys());
        format!("{label} with {keys} of its {all} keys{first}")
    }
}

/// The counted dungeons of one world ([`super::worst::counted`]).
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
        let mut at = vec![None; world.places.len()];
        let mut dungeons = Vec::new();
        for d in super::worst::counted() {
            let scope = Scope::of(world, book, ctx, d.word())?;
            let built = super::worst::graph(world, book, ctx, &scope, d).with_context(|| d)?;
            let need = |(w, era): &(String, Option<Era>)| {
                (built.resolved[w].clone(), era.unwrap_or(Era::Adult))
            };
            let mut words: Vec<_> = built.words.iter().map(|a| a.as_ref().map(need)).collect();
            // Link passes a gate as logic does, by its edge's own need.
            let mut graph = built.graph;
            for (arc, need, era) in built.gates {
                let gate = Some((need, era));
                let w = words.iter().position(|x| *x == gate).unwrap_or_else(|| {
                    words.push(gate);
                    words.len() - 1
                });
                graph.arcs[arc].need = Form::Word(w);
            }
            ensure!(words.len() <= MAX_WORDS, "{d}: {} words", words.len());
            graph.words = words.len();
            let counts = (1..=d.keys())
                .map(|k| crate::keys::smalls(d, k, ctx).context("a count of keys"))
                .collect::<Result<_>>()?;
            // A boss's room another door leads into is past none of this
            // dungeon's locks.
            let free = led_to(world, &scope.kept);
            for (node, &p) in built.places.iter().enumerate() {
                at[p] = (!free.contains(&p)).then_some((dungeons.len(), node));
            }
            let name = |&p: &usize| super::worst::named(None, d.name().get(), &world.places[p].0);
            dungeons.push(Dungeon {
                of: d,
                graph,
                names: built.places.iter().map(name).collect(),
                words,
                counts,
            });
        }
        Ok(Self { dungeons, at })
    }

    /// Whether Link holding `have` may stand at each place: in a counted
    /// dungeon, only where he's sure to reach.
    fn gate(&self, have: &Have) -> Vec<bool> {
        let sure: Vec<Vec<bool>> = self.dungeons.iter().map(|d| d.sure(have)).collect();
        (self.at.iter())
            .map(|a| a.is_none_or(|(d, node)| sure[d][node]))
            .collect()
    }

    /// `items` played from a new game with `start`, as [`Graph::play`](crate::engine::Graph::play),
    /// with each counted dungeon's keys spent by the worst player, and the
    /// places it lets Link stand at by the end.
    pub fn play(
        &self,
        world: &World,
        start: &Have,
        items: &HashMap<u64, &str>,
    ) -> (Play, Vec<bool>) {
        let from = [world.start];
        let mut gate = self.gate(start);
        // More items only open more, so the plays grow to a fixed point.
        loop {
            let play = world.play_in(&from, &|p| gate[p], &|_| true, start, items);
            let next = self.gate(&play.have);
            if next == gate {
                return (play, gate);
            }
            gate = next;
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
        let (play, gate) = self.play(world, start, items);
        let seen = world.seen_in(&[world.start], &|p| gate[p], &play.have);
        if world.beaten_at(&seen, &play.have) {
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
            self.parted(world, &play, &gate)
        ))
    }

    /// Where logic and the sim's `play` part ways: the checks and sources
    /// logic opens with what that play leaves Link holding, at places
    /// `gate` shuts, under how the worst player shuts each dungeon's
    /// ([`Dungeon::spent`]). A rule and the sim disagree there. The rest of
    /// what the sim loses only follows.
    fn parted(&self, world: &World, play: &Play, gate: &[bool]) -> String {
        let seen = world.seen(&play.have);
        let opens = |p: usize, need: &Need| seen[p] && need.met(&play.have, world.places[p].1);
        let how = |p: usize| match self.at[p] {
            Some((d, node)) if !gate[p] => self.dungeons[d].spent(&play.have, node),
            _ => "Past what they shut".into(),
        };
        let mut shut: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for l in &world.locations {
            if opens(l.place, &l.need) && !play.reached.contains(&l.hash) {
                shut.entry(how(l.place))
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
                shut.entry(how(p)).or_default().push(s.name.clone());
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

/// Whether a seed the sim finds stuck is refused under `keys`. In Vanilla
/// mode each key lies where the game put it, so a dungeon the worst player
/// locks himself out of is the game's own, and only warned of.
pub fn refuses(keys: DungeonKeys) -> bool {
    keys != DungeonKeys::Vanilla
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::fixture::{A, K, at, edge, item, items};
    use crate::engine::worst::Arc;

    /// Two caves off a hall, a lock on each, and an item in each cave.
    fn caves() -> (World, Sim) {
        let place = |name: &str| (name.to_owned(), Era::Child);
        let world = World::of(crate::engine::Graph {
            places: ["FakeHall", "FakeCave_A", "FakeCave_B"].map(place).into(),
            edges: vec![edge(0, 1, item(K)), edge(0, 2, item(K))],
            locations: vec![at(1, 1, Need::Always), at(2, 2, item(A))],
            ..Default::default()
        });
        let arc = |lock| Arc {
            from: 0,
            to: lock + 1,
            need: Form::Lock(lock),
        };
        let dungeon = Dungeon {
            of: crate::dungeon::Dungeon::BottomOfTheWell,
            names: ["hall", "cave A", "cave B"].map(String::from).into(),
            graph: Graph {
                nodes: 3,
                starts: vec![0],
                arcs: vec![arc(0), arc(1)],
                locks: 2,
                ..Default::default()
            },
            words: vec![],
            counts: vec![item(K), items(K, 2)],
        };
        let at = (0..3).map(|node| Some((0, node))).collect();
        let dungeons = vec![dungeon];
        (world, Sim { dungeons, at })
    }

    #[test]
    fn one_key_for_two_locks_lets_link_in_neither_cave_for_sure() {
        let (world, sim) = caves();
        let played = |keys: u32| {
            let mut have = Have::default();
            (0..keys).for_each(|_| have.add(K));
            sim.play(&world, &have, &HashMap::from([(1, A)]))
        };
        let (play, gate) = played(1);
        assert_eq!(gate, [true, false, false]);
        assert!(play.reached.is_empty());
        // The first cave's item opens the second's check.
        let (play, gate) = played(2);
        assert_eq!(gate, [true; 3]);
        assert_eq!(play.reached.len(), 2);
    }

    #[test]
    fn a_shut_cave_goes_by_the_keys_held_and_the_door_they_went_on() {
        let (_, sim) = caves();
        let mut have = Have::default();
        have.add(K);
        assert_eq!(
            sim.dungeons[0].spent(&have, 1),
            "Bottom of the Well with 1 of its 2 keys, the door from hall to cave B first"
        );
    }
}
