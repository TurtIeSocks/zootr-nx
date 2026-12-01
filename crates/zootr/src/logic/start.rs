//! Return to Start in logic: each age's start from anywhere in its era, a
//! dungeon's entrance from any of its places, from the starts the seed
//! writes ([`crate::return_start::starts`]). No item needed.

use std::collections::HashMap;

use anyhow::Result;
use zootr_hook::starts::{Arrival, From};

use super::{Build, Edge};
use crate::entrances::DUNGEONS;
use crate::rules::Need;
use crate::world::Era;

impl Build<'_> {
    /// The warp's edges. `maps` names the map of each place the rooms and
    /// regions added. A dungeon's boss room is a room of its map in the
    /// game, so it counts as the dungeon.
    pub(super) fn start_edges(&self, maps: &HashMap<String, String>) -> Result<Vec<Edge>> {
        let bosses = DUNGEONS
            .iter()
            .filter_map(|d| Some((d.boss?.get(), d.node.get())));
        let bosses: HashMap<&str, &str> = bosses.collect();
        let in_map = |place: &str, map: &str| {
            let of = maps.get(place).map_or(place, String::as_str);
            bosses.get(of).copied().unwrap_or(of) == map
        };
        let mut edges = Vec::new();
        for start in crate::return_start::starts() {
            let Some(to) = start.to else { continue };
            match start.from {
                From::Child | From::Adult => {
                    let era = if start.from == From::Child {
                        Era::Child
                    } else {
                        Era::Adult
                    };
                    edges.push(Edge {
                        from: None,
                        to: self.lands(&to, era)?,
                        need: Need::Always,
                    });
                }
                From::Map(map) => {
                    let mut from: Vec<_> = (self.index.iter())
                        .filter(|((p, _), _)| in_map(p, map))
                        .map(|((_, era), &i)| (i, *era))
                        .collect();
                    // In place order: the index is a hash map.
                    from.sort_unstable_by_key(|&(i, _)| i);
                    for (i, era) in from {
                        // A dungeon's copy for an era its entrance lacks.
                        let Ok(lands) = self.lands(&to, era) else {
                            continue;
                        };
                        edges.push(Edge {
                            from: Some(i),
                            to: lands,
                            need: Need::Always,
                        });
                    }
                }
            }
        }
        Ok(edges)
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

#[cfg(test)]
mod tests {
    use crate::entrances::DUNGEONS;
    use crate::known::map;
    use crate::logic::start_of;
    use crate::logic::tests::world;
    use crate::rules::Have;

    /// Whether `place` stands in `map`: the map itself, or one of its rooms.
    fn in_map(place: &str, map: &str) -> bool {
        place == map || place.strip_prefix(map).is_some_and(|r| r.starts_with('#'))
    }

    #[test]
    fn every_place_reaches_its_ages_start_with_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = world(&romfs, &[]);
        let refused = [map::CRUMBLING_GANON_CASTLE, map::FINAL_BATTLE_FIELD];
        for (i, (node, era)) in world.places.iter().enumerate() {
            if refused.iter().any(|m| in_map(node, m)) {
                continue;
            }
            let start = start_of(*era);
            let at = world.places.iter().position(|p| *p == start).unwrap();
            let seen = world.seen_in(&[i], &|_| true, &Have::default());
            assert!(seen[at], "{node} {era} never gets back to {start:?}");
        }
    }

    #[test]
    fn a_dungeons_places_reach_its_entrance_without_leaving_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = world(&romfs, &[]);
        for d in &DUNGEONS {
            let ours = |p: usize| in_map(&world.places[p].0, d.node);
            for (i, (node, era)) in world.places.iter().enumerate() {
                if !ours(i) {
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
