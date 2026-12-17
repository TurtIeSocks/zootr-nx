//! Return to Start in logic: each age's start from anywhere in its era, a
//! dungeon's entrance from any of its places, from the starts the seed
//! writes ([`crate::return_start::starts`], with its spawns). No item
//! needed.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use zootr_hook::starts::{Arrival, From};

use super::{Build, Edge, Place};
use crate::entrances::DUNGEONS;
use crate::entrances::Spawns;
use crate::rules::Need;
use crate::world::Era;

/// Where a new file starts at `age`: the child forest, or adult in the
/// Temple of Time, which sits in the adult market.
/// The map `age` starts on, with `spawns`.
pub fn start_of(spawns: &Spawns, age: Era) -> Place {
    (spawns.of(age).map.clone(), age)
}

/// Each age's Return to Start edge to its spawn, by index in
/// [`super::World::edges`].
pub type Returns = Vec<(Era, usize)>;

/// What a world that rolls the starts itself reads of each one.
#[derive(Clone, Debug, Default)]
pub struct Starts {
    pub returns: Returns,
    /// Where each of [`crate::rules::Ctx::landing`]'s starts lands, if anywhere.
    pub landings: Vec<Option<usize>>,
    /// The checks the opening gives, at the starting age's spawn.
    pub pocket: BTreeSet<u64>,
}

impl Build<'_> {
    /// The warp's edges, and each age's edge to its spawn among them, by
    /// index. `maps` names the map of each place the rooms and regions
    /// added. A dungeon's boss room is a room of its map in the game, so
    /// it counts as the dungeon.
    pub(super) fn start_edges(
        &self,
        maps: &HashMap<String, String>,
    ) -> Result<(Vec<Edge>, Returns)> {
        let bosses = DUNGEONS
            .iter()
            .filter_map(|d| Some((d.boss?.get(), d.node.get())));
        let bosses: HashMap<&str, &str> = bosses.collect();
        // Each place with its era and its map, read once for every start,
        // in place order: the index is a hash map.
        let mut mapped: Vec<(usize, Era, &str, &str)> = (self.index.iter())
            .map(|((place, era), &i)| {
                let of = maps.get(place).map_or(place.as_str(), String::as_str);
                (i, *era, bosses.get(of).copied().unwrap_or(of), &**place)
            })
            .collect();
        mapped.sort_unstable_by_key(|&(i, ..)| i);
        let (mut edges, mut returns) = (Vec::new(), Vec::new());
        if !self.ctx.on.contains(crate::settings::RETURN_TO_START) {
            return Ok((edges, returns));
        }
        for start in crate::return_start::starts(&self.ctx.spawns) {
            let Some(to) = start.to else { continue };
            match start.from {
                From::Child | From::Adult => {
                    let era = if start.from == From::Child {
                        Era::Child
                    } else {
                        Era::Adult
                    };
                    returns.push((era, edges.len()));
                    edges.push(Edge {
                        from: None,
                        to: self.lands(&to, era)?,
                        need: Need::Always,
                        words: None,
                    });
                }
                From::Map(map) => {
                    // Another dungeon's door may have led to a boss's room.
                    // At home he came by this entrance, so it asks nothing
                    // new. It's asked either way because the AP export keeps
                    // one set of edges for both.
                    let boss = DUNGEONS.iter().any(|d| d.node == map && d.boss.is_some());
                    let inside = match boss {
                        true => self.book.inside(map, self.ctx)?,
                        false => Need::Always,
                    };
                    for &(i, era, _, place) in mapped.iter().filter(|(.., of, _)| *of == map) {
                        // A dungeon's copy for an era its entrance lacks.
                        let Ok(lands) = self.lands(&to, era) else {
                            continue;
                        };
                        edges.push(Edge {
                            from: Some(i),
                            to: lands,
                            need: match super::doorways::past(&self.rooms, place) {
                                true => inside.clone(),
                                false => Need::Always,
                            },
                            words: None,
                        });
                    }
                }
            }
        }
        Ok((edges, returns))
    }

    /// What a world that rolls the starts reads: `returns`, where each of
    /// the context's starts lands, and the opening's checks.
    pub(super) fn starts(&self, returns: Returns) -> Starts {
        Starts {
            returns,
            landings: (self.ctx.landing.iter())
                .map(|(era, map, spot)| self.lands_at(map, spot, *era).ok())
                .collect(),
            pocket: crate::gifts::pocket(&self.ctx.on),
        }
    }

    /// The place an arrival lands at in `era`: its room in a live dungeon,
    /// its region in an overworld map.
    fn lands(&self, to: &Arrival<str>, era: Era) -> Result<usize> {
        self.lands_at(to.map, to.spot, era)
    }

    /// The place an arrival at `map`'s spot `spot` lands at in `era`.
    pub(super) fn lands_at(&self, map: &str, spot: &str, era: Era) -> Result<usize> {
        let node = self.rooms.arrive(map, spot)?;
        self.at(&self.regions.arrive(&node, spot), era)
    }
}

/// How far Link goes from one start with what he starts with, nothing
/// found on the way: the areas he walks into and the checks he gets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    /// By [`super::regions::area`]: `kokiri-forest`, or a dungeon's folder.
    pub areas: BTreeSet<String>,
    pub checks: usize,
}

impl super::World {
    /// The [`Reach`] of each of the context's starts
    /// ([`crate::rules::Ctx::landing`]), in its order: `None` for one that
    /// lands nowhere.
    pub fn start_reaches(&self, have: &crate::rules::Have) -> Vec<Option<Reach>> {
        (self.starts.landings.iter())
            .map(|at| {
                let (play, seen) = self.reach_from((*at)?, have);
                let places = self.places.iter().zip(seen).filter(|(_, s)| *s);
                Some(Reach {
                    areas: places.map(|((p, _), _)| super::regions::area(p)).collect(),
                    checks: play.reached.len(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::entrances::DUNGEONS;
    use crate::known::map;
    use crate::logic::tests::world;
    use crate::logic::{doorways, start_of};
    use crate::rules::{Book, Ctx, Have};
    use crate::settings::{NewGame, RETURN_TO_START};

    /// Whether `place` stands in `map`: the map itself, or one of its rooms.
    fn in_map(place: &str, map: &str) -> bool {
        place == map || place.strip_prefix(map).is_some_and(|r| r.starts_with('#'))
    }

    #[test]
    fn every_place_reaches_its_ages_start_with_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = world(&romfs, &[RETURN_TO_START]);
        let refused = [map::CRUMBLING_GANON_CASTLE, map::FINAL_BATTLE_FIELD];
        for (i, (node, era)) in world.places.iter().enumerate() {
            if refused.iter().any(|m| in_map(node, m)) {
                continue;
            }
            let start = start_of(&crate::entrances::Spawns::default(), *era);
            let at = world.places.iter().position(|p| *p == start).unwrap();
            let seen = world.seen_in(&[i], &|_| true, &Have::default());
            assert!(seen[at], "{node} {era} never gets back to {start:?}");
        }
    }

    #[test]
    fn without_the_warp_no_place_goes_back_by_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        assert!(world(&romfs, &[]).starts.returns.is_empty());
        assert_eq!(world(&romfs, &[RETURN_TO_START]).starts.returns.len(), 2);
    }

    /// Every start a spawn can roll lands in a place of its own map, at its
    /// age, as logic's start and as the warp's. Each world takes a child
    /// start and an adult one.
    #[test]
    fn every_start_a_spawn_rolls_lands_in_logic() {
        use crate::entrances::{Entrances, SpawnPool, Spawns, Table};
        use crate::logic::{Data, World};
        use crate::world::Era;
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let pool = SpawnPool::read(&romfs, &Table::read(&romfs).unwrap(), &book).unwrap();
        let of = |era| -> Vec<_> {
            (pool.starts().iter())
                .filter(|(e, _)| *e == era)
                .map(|(_, s)| s.clone())
                .collect()
        };
        let (child, adult) = (of(Era::Child), of(Era::Adult));
        let checks = crate::checks::dealt(&romfs, &NewGame::default()).unwrap();
        let mut data = Data::read(&romfs, &checks).unwrap();
        for i in 0..child.len().max(adult.len()) {
            let spawns = Spawns {
                child: child[i % child.len()].clone(),
                adult: adult[i % adult.len()].clone(),
            };
            for age in Era::BOTH {
                let mut new_game = NewGame {
                    age,
                    entrances: Entrances::default(),
                    ..NewGame::default()
                };
                new_game.entrances.spawns = spawns.clone();
                let ctx = Ctx::new(&new_game);
                let start = spawns.of(age);
                let world = World::from_data(&mut data, &book, &ctx, &checks)
                    .unwrap_or_else(|e| panic!("{age} {}: {e:#}", start.spawn()));
                let (node, era) = &world.places[world.start()];
                assert_eq!(*era, age, "{}", start.spawn());
                assert!(
                    node.starts_with(&start.map),
                    "{} lands in {node}",
                    start.spawn()
                );
            }
        }
    }

    #[test]
    fn a_dungeons_places_reach_its_entrance_without_leaving_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = world(&romfs, &[RETURN_TO_START]);
        let (book, new_game) = (Book::load().unwrap(), NewGame::default());
        for d in &DUNGEONS {
            let ours = |p: usize| in_map(&world.places[p].0, d.node);
            // The way back from a boss's room asks what his dungeon does of
            // Link inside: another dungeon's door may have led there.
            let inside = book.inside(d.node, &Ctx::new(&new_game)).unwrap();
            let refused = |node: &str, era| {
                let room = node.split_once('#').map(|(_, part)| part.split('~').next());
                let past = |r: &u32| room == Some(Some(&*r.to_string()));
                doorways::rooms(d.node).iter().any(past) && !inside.met(&Have::default(), era)
            };
            for (i, (node, era)) in world.places.iter().enumerate() {
                if !ours(i) || refused(node, *era) {
                    continue;
                }
                let entrance = (world.places.iter())
                    .position(|p| p.0 == d.node.get() && p.1 == *era)
                    .unwrap();
                let seen = world.seen_in(&[i], &ours, &Have::default());
                assert!(seen[entrance], "{node} {era} never gets back to {}", d.id);
            }
        }
    }
}
