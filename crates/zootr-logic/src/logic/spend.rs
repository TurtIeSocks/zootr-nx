//! The spend sim: a filled seed played round by round with each counted
//! dungeon's small keys spent by the worst player ([`crate::engine::worst`]).
//! A round reaches a part of one only when every set of locks he could end
//! on, with the keys Link holds by then, leaves it in reach of the items
//! Link holds. The seed passes when that play beats Ganondorf. It's a check
//! apart from the counts: a calculator bug can't ship a seed the worst
//! player locks himself out of.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, ensure};

use super::scope::Scope;
use super::{Play, World};
use crate::engine::worst::{Form, Graph, MAX_WORDS, Words};
use crate::rules::{Book, Ctx, Have, Need};
use crate::settings::DungeonKeys;
use crate::world::Era;

/// The checks a stuck seed's reason names before it counts the rest.
const NAMED: usize = 8;

/// A dungeon the sim plays.
struct Dungeon {
    graph: Graph,
    /// Each word's need and the age it's met at: `None` for the gates'
    /// shared word, which no arc names here: each gate has its own.
    words: Vec<Option<(Need, Era)>>,
    /// What holding each count of its small keys asks, from one up.
    counts: Vec<Need>,
}

impl Dungeon {
    /// Its nodes Link is sure to reach holding `have`, the worst player
    /// spending his keys with Link's own items.
    fn sure(&self, have: &Have) -> Vec<bool> {
        let keys = (self.counts.iter())
            .take_while(|n| n.met(have, Era::Adult))
            .count();
        let held = |w: &Option<(Need, Era)>| w.as_ref().is_some_and(|(n, e)| n.met(have, *e));
        let words = (self.words.iter().enumerate())
            .filter(|(_, w)| held(w))
            .fold(0 as Words, |ws, (w, _)| ws | 1 << w);
        (self.graph).sure(words, &self.graph.ends(words, keys as u32))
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
            dungeons.push(Dungeon {
                graph,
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
    /// plays as `logic`: the checks logic reaches and the sim doesn't.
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
        let name = |h: &u64| Book::name(*h).map_or_else(|| h.to_string(), String::from);
        let mut lost: Vec<String> = logic.reached.difference(&play.reached).map(name).collect();
        lost.sort();
        let more = lost.len().saturating_sub(NAMED);
        lost.truncate(NAMED);
        let more = match more {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        Some(format!(
            "the worst key spends keep Link from Ganondorf and {}{more}",
            lost.join(", ")
        ))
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
}
