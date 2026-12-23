//! The spend sim: a filled seed played round by round with each counted
//! dungeon's small keys spent by the worst player ([`crate::keys::worst`]).
//! A round reaches a part of one only when every set of locks he could end
//! on, with the keys Link holds by then, leaves it in reach of the items
//! Link holds. The seed passes when that play beats Ganondorf. It's a check
//! apart from the counts: a calculator bug can't ship a seed the worst
//! player locks himself out of.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, ensure};

use super::scope::Scope;
use super::{Play, World};
use crate::keys::worst::{Form, Graph, MAX_WORDS, Words};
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
        for (n, d) in super::worst::counted()? {
            let scope = Scope::new(world, book, ctx, Some(d), d.id)?;
            let built = super::worst::graph(world, book, ctx, &scope, n).with_context(|| d.id)?;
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
            ensure!(words.len() <= MAX_WORDS, "{}: {} words", d.id, words.len());
            graph.words = words.len();
            let keys = crate::keys::copies_of(n);
            let counts = (1..=keys)
                .map(|k| crate::keys::smalls(n, k, ctx).context("a count of keys"))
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

    /// `items` played from a new game with `start`, as [`World::play`],
    /// with each counted dungeon's keys spent by the worst player, and the
    /// places it lets Link stand at by the end.
    pub fn play(
        &self,
        world: &World,
        start: &Have,
        items: &HashMap<u64, &str>,
    ) -> (Play, Vec<bool>) {
        let from = [world.start()];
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
        let seen = world.seen_in(&[world.start()], &|p| gate[p], &play.have);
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
    use oot_api::Check;

    use super::*;
    use crate::known::map::BOTTOM_OF_THE_WELL;
    use crate::settings::{NewGame, Setting, Settings, SilverRupees};

    /// A Bottom of the Well token in room 5, the skulltula cell, behind
    /// one of the well's three locks.
    const CELL_TOKEN: u64 = Check::BotWB1GSWestInnerRoom.hash();

    /// With the silver rupees in pouches, the way from the Spirit Temple's
    /// hand room out to the Silver Gauntlets ledge asks the sun block
    /// room's pouch, a need code adds with no words: a gate. Holding every
    /// item and each count of every dungeon's keys, the sim lets Link
    /// stand wherever logic gives him a check, through such a gate too.
    #[test]
    fn the_sim_lets_link_through_a_gate_he_meets() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = Settings::from([
            (Setting::Keys, DungeonKeys::Singles.into()),
            (Setting::SilverRupees, SilverRupees::Pouches.into()),
        ]);
        let settings = crate::settings::favorites::randomizer_and(settings);
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let ctx = Ctx::unrolled(&new_game);
        let checks = crate::roster::dealt(&romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
        let sim = Sim::new(&world, &book, &ctx).unwrap();
        let fixed = crate::shuffle::Fixed::new();
        let deal = crate::shuffle::deal(&checks, &fixed, &new_game).unwrap();
        let pool = deal.items.iter().copied();
        let all = crate::fill::everything(&crate::fill::start(&new_game), pool);
        let dungeons = 1..=crate::keys::DUNGEONS.len();
        let most = dungeons.clone().map(crate::keys::copies_of).max().unwrap();
        let mut lost = Vec::new();
        for k in 0..=most {
            let mut have = all.clone();
            for n in dungeons.clone() {
                let ring = crate::key_tints::ring(n);
                have.items.insert(ring, k.min(crate::keys::copies_of(n)));
            }
            let have = world.play(&have, &HashMap::new()).have;
            let (seen, gate) = (world.seen(&have), sim.gate(&have));
            for l in &world.locations {
                let era = world.places[l.place].1;
                if seen[l.place] && l.need.met(&have, era) && !gate[l.place] {
                    let name = Book::name(l.hash).unwrap_or("?");
                    lost.push(format!("{k} keys: {name} at {:?}", world.places[l.place]));
                }
            }
        }
        lost.dedup();
        assert!(lost.is_empty(), "{}", lost.join("\n"));
    }

    /// With one key, the worst player can spend it on the main hall's
    /// side door and leave the skulltula cell locked. A seed whose logic
    /// asks one key there and hides an item Ganondorf needs in the cell
    /// passes logic and fails the sim, which passes with the second key.
    #[test]
    fn a_count_a_bad_order_breaks_fails_the_sim_and_the_right_count_passes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = Settings::from([(Setting::Keys, DungeonKeys::Singles.into())]);
        let settings = crate::settings::favorites::randomizer_and(settings);
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let ctx = Ctx::unrolled(&new_game);
        let mut every = crate::roster::all(&romfs).unwrap();
        every.extend(crate::pickups::every(&romfs).unwrap());
        let mut data = super::super::Data::read(&romfs, &every).unwrap();
        let mut world_of = |book: &Book| World::from_data(&mut data, book, &ctx, &every).unwrap();
        let mut book = Book::load().unwrap();
        let world = world_of(&book);
        let sim = Sim::new(&world, &book, &ctx).unwrap();
        let n = crate::keys::dungeon_in(BOTTOM_OF_THE_WELL.get()).unwrap();
        let ring = crate::key_tints::ring(n);
        let pool = every.iter().map(crate::keys::held);
        let mut all = crate::fill::everything(&crate::fill::start(&new_game), pool);
        all.items.remove(&ring);
        // The first item by name that no source gives, without which Link
        // can't win.
        let given = |i: &String| world.sources.iter().any(|s| s.item == *i);
        let mut names: Vec<String> = all.items.keys().filter(|i| !given(i)).cloned().collect();
        names.sort();
        let needed = names.into_iter().find(|i| {
            let mut less = all.clone();
            less.items.remove(i);
            !world.beaten(&world.play(&less, &HashMap::new()).have)
        });
        let needed = needed.expect("an item Ganondorf needs");
        all.items.remove(&needed);
        let at = HashMap::from([(CELL_TOKEN, needed.as_str())]);
        let with = |keys: u32| {
            let mut have = all.clone();
            have.items.insert(ring.clone(), keys);
            have
        };
        let stuck = |world: &World, keys: u32| {
            let logic = world.play(&with(keys), &at);
            assert!(world.beaten(&logic.have), "logic beats it");
            sim.stuck(world, &with(keys), &at, &logic)
        };
        assert!(!world.beaten(&world.play(&with(1), &at).have));
        assert_eq!(stuck(&world, 2), None);

        let well = (book.places.iter_mut())
            .find(|p| p.rooms.as_deref() == Some(BOTTOM_OF_THE_WELL.get()))
            .unwrap();
        let cell = well.keys.iter_mut().find(|r| r.part == "5").unwrap();
        cell.expr = crate::rules::parse("keys:bottom-of-the-well:1").unwrap();
        let loose = world_of(&book);
        let why = stuck(&loose, 1).expect("the sim finds it stuck");
        assert!(why.contains("BotW B1 GS West Inner Room"), "{why}");
    }
}
