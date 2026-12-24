//! Return to Start in logic: each age's start from anywhere in its era, a
//! dungeon's entrance from any of its places but its boss's room, from the
//! starts the seed writes ([`crate::return_start::starts`], with its
//! spawns). No item needed.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use zootr_hook::starts::{Arrival, From};

use super::{Build, Edge, Place};
use crate::dungeon::Dungeon;
use crate::entrances::Spawns;
use crate::rules::Need;
use crate::settings::Setting;
use crate::world::Era;

/// Where a new file starts at `age` with `spawns`: in the vanilla game the
/// child's forest, or the adult's market, which holds the Temple of Time.
pub fn start_of(spawns: &Spawns, age: Era) -> Place {
    (spawns.of(age).map.clone(), age)
}

/// Each age's Return to Start edge to its spawn, by index in
/// [`Graph::edges`](crate::engine::Graph::edges).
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
        let (mut edges, mut returns) = (Vec::new(), Vec::new());
        if !self.ctx.on.has(Setting::ReturnToStart) {
            return Ok((edges, returns));
        }
        // Each place with its era and its map, read once for every start,
        // in place order: the index is a hash map.
        let mut mapped: Vec<(usize, Era, &str, &str)> = (self.index.iter())
            .map(|((place, era), &i)| {
                let of = maps.get(place).map_or(place.as_str(), String::as_str);
                let map = Dungeon::holding(of).map_or(of, |d| d.name().get());
                (i, *era, map, &**place)
            })
            .collect();
        mapped.sort_unstable_by_key(|&(i, ..)| i);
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
                From::Map(map, _) => {
                    for &(i, era, _, place) in mapped.iter().filter(|(.., of, _)| *of == map) {
                        // Past a boss doorway the warp goes back to the
                        // dungeon whose door led there. Its places already
                        // reach its entrance.
                        if super::doorways::past(&self.rooms, place) {
                            continue;
                        }
                        let node = self.rooms.arrive(to.map, to.spot)?;
                        // A dungeon's copy for an era its entrance lacks.
                        let Some(&lands) = self.index.get(&(node, era)) else {
                            continue;
                        };
                        edges.push(Edge {
                            from: Some(i),
                            to: lands,
                            need: Need::Always,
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
            pocket: crate::holders::gifts::pocket(&self.ctx.on),
        }
    }

    /// The place an arrival lands at in `era`: its room in a live dungeon,
    /// its region in an overworld map.
    fn lands(&self, to: &Arrival<str>, era: Era) -> Result<usize> {
        self.lands_at(to.map, to.spot, era)
    }

    /// The place an arrival at `map`'s spot `spot` lands at in `era`.
    pub(super) fn lands_at(&self, map: &str, spot: &str, era: Era) -> Result<usize> {
        self.at(&self.node_of_arrival(map, spot)?, era)
    }

    /// The node an arrival at `map`'s spot `spot` stands in: a room, or a
    /// region.
    pub(super) fn node_of_arrival(&self, map: &str, spot: &str) -> Result<String> {
        let node = self.rooms.arrive(map, spot)?;
        Ok(self.regions.arrive(&node, spot))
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
        // Return to Start lands at the seed's own starts, not this one.
        let returns: Vec<usize> = self.starts.returns.iter().map(|&(_, e)| e).collect();
        (self.starts.landings.iter())
            .map(|at| {
                let (play, seen) = self.reach_from((*at)?, &returns, have);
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
    use std::collections::BTreeSet;

    use crate::dungeon::Dungeon;
    use crate::known::map;
    use crate::logic::rooms::RoomPlaces;
    use crate::logic::rooms::tests::{exit, room};
    use crate::logic::scan::Scan;
    use crate::logic::tests::world;
    use crate::logic::{Build, doorways, start_of};
    use crate::rules::rooms::spot;
    use crate::rules::{Book, Ctx, Have};
    use crate::settings::{At, NewGame, Setting, Words};
    use crate::world::Era;

    /// Whether `place` stands in `map`: the map itself, or one of its rooms.
    fn in_map(place: &str, map: &str) -> bool {
        place == map || place.strip_prefix(map).is_some_and(|r| r.starts_with('#'))
    }

    /// A start at a spot no room of its live map holds fails the build,
    /// rather than leave the warp's edges out.
    #[test]
    fn a_return_to_a_spot_in_no_room_is_an_error() {
        needs_names!();
        let dungeon = Dungeon::SpiritTemple.name().get();
        let hall = format!(
            "room = 1\nname = \"Hall\"\n[[arrival]]\nhash = {}\nname = \"in\"\n",
            spot(dungeon, "Front")
        );
        let exits = BTreeSet::from([exit("FakeField", dungeon, "Front")]);
        let rooms = RoomPlaces::new(&[room(dungeon, &hall)], &[], &exits).unwrap();
        let book = Book::from_files(&[("player/abilities.toml", "")]).unwrap();
        let mut ctx = Ctx::for_checks();
        ctx.on = Words::of([Setting::ReturnToStart]);
        for start in [&mut ctx.spawns.child, &mut ctx.spawns.adult] {
            (start.map, start.spot) = (dungeon.into(), "Front".into());
        }
        let scan = Scan {
            places: Default::default(),
            obstacles: Default::default(),
            warps: Default::default(),
            starts: Default::default(),
            nodes_of: Default::default(),
        };
        let (gates, ages) = Default::default();
        let b = Build {
            book: &book,
            ctx: &ctx,
            waters: Default::default(),
            scan: &scan,
            rooms,
            index: (Era::BOTH.into_iter().enumerate())
                .map(|(i, era)| ((dungeon.to_owned(), era), i))
                .collect(),
            boss_rooms: Default::default(),
            gates: &gates,
            creation_ages: &ages,
            shop_slots: &[],
            cows: &[],
            moved_doors: Default::default(),
            regions: Default::default(),
        };
        let err = b.start_edges(&Default::default()).err().unwrap();
        assert!(format!("{err:#}").contains("is in no room"), "{err:#}");
    }

    #[test]
    fn every_place_reaches_its_ages_start_with_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = world(&romfs, &[At::On(Setting::ReturnToStart)]);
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
        assert_eq!(
            world(&romfs, &[At::On(Setting::ReturnToStart)])
                .starts
                .returns
                .len(),
            2
        );
    }

    /// Every start a spawn can roll lands in a place of its own map, at its
    /// age, as logic's start and as the warp's. Each world takes a child
    /// start and an adult one.
    #[test]
    fn every_start_a_spawn_rolls_lands_in_logic() {
        use crate::entrances::{Entrances, SpawnPool, Spawns, Table};
        use crate::logic::{Data, World};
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
        let checks = crate::holders::roster::dealt(&romfs, &NewGame::default()).unwrap();
        let mut data = Data::read(&romfs, &checks).unwrap();
        for i in 0..child.len().max(adult.len()) {
            let spawns = Spawns {
                child: child[i % child.len()].clone(),
                adult: adult[i % adult.len()].clone(),
            };
            for age in Era::BOTH {
                let new_game = NewGame {
                    age,
                    ..NewGame::default()
                };
                let mut doors = Entrances::default();
                doors.spawns = spawns.clone();
                let ctx = Ctx::new(&new_game, &doors);
                let start = spawns.of(age);
                let world = World::from_data(&mut data, &book, &ctx, &checks)
                    .unwrap_or_else(|e| panic!("{age} {}: {e:#}", start.spawn()));
                let (node, era) = &world.places[world.start];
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
        let world = world(&romfs, &[At::On(Setting::ReturnToStart)]);
        for d in Dungeon::ALL {
            let ours = |p: usize| in_map(&world.places[p].0, d.name());
            // The warp from a boss's room is to the dungeon whose door led
            // there, by its own places.
            let boss = |node: &str| {
                let room = node.split_once('#').map(|(_, part)| part.split('~').next());
                let past = |r: &u8| room == Some(Some(&*r.to_string()));
                doorways::rooms(d.name()).iter().any(past)
            };
            for (i, (node, era)) in world.places.iter().enumerate() {
                if !ours(i) || boss(node) {
                    continue;
                }
                let entrance = (world.places.iter())
                    .position(|p| p.0 == d.name().get() && p.1 == *era)
                    .unwrap();
                let seen = world.seen_in(&[i], &ours, &Have::default());
                assert!(seen[entrance], "{node} {era} never gets back to {d}");
            }
        }
    }
}
