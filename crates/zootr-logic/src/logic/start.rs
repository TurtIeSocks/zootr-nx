//! Return to Start in logic: each age's start from anywhere in its era, a
//! dungeon's entrance from any of its places but its boss's room, from the
//! starts the seed writes ([`crate::return_start::starts`], with its
//! spawns). No item needed.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use zootr_hook::starts::{self, Arrival};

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
    /// index. `maps` names the map of each place the rooms added. A dungeon's
    /// boss room is a room of its map in the game, so it counts as the dungeon.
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
                starts::Place::Child | starts::Place::Adult => {
                    let era = if start.from == starts::Place::Child {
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
                starts::Place::Map(map, _) => {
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
                .map(|(era, s)| self.lands_at(&s.map, &s.spot, *era).ok())
                .collect(),
            pocket: crate::holders::gifts::pocket(&self.ctx.on),
        }
    }

    /// The place an arrival lands at in `era`: its room in a live map.
    fn lands(&self, to: &Arrival<str>, era: Era) -> Result<usize> {
        self.lands_at(to.map, to.spot, era)
    }

    /// The place an arrival at `map`'s spot `spot` lands at in `era`.
    pub(super) fn lands_at(&self, map: &str, spot: &str, era: Era) -> Result<usize> {
        self.at(&self.rooms.arrive(map, spot)?, era)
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

    use crate::logic::Build;
    use crate::logic::rooms::RoomPlaces;
    use crate::logic::rooms::tests::{exit, room};
    use crate::logic::scan::Scan;
    use crate::rules::rooms::spot;
    use crate::rules::{Book, Ctx};
    use crate::settings::{Setting, Words};
    use crate::world::Era;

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
        };
        let err = b.start_edges(&Default::default()).err().unwrap();
        assert!(format!("{err:#}").contains("is in no room"), "{err:#}");
    }
}
