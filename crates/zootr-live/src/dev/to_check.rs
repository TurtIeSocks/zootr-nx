//! A warp to a check: to a map placing it, then beside its placement, or
//! what stands for it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use super::place::nearest_first;
use super::stand::Spot;
use super::teleport::Teleported;
use super::{Dev, Place, spots};
use crate::live::Memory;
use zootr_game::known::{AreaName, MapName};
use zootr_game::placed::{self, Pose};

impl<M: Memory> Dev<M> {
    /// Teleports Link to one of `places` in a map placing `check`, then
    /// beside its placement on its `spot`.
    pub fn to_check(
        &self,
        romfs: &Romfs,
        game: &Path,
        places: &BTreeSet<Place>,
        check: &zootr_seed::generate::Spot,
        spot: Spot,
    ) -> Result<Teleported> {
        let maps = placed::poses_in(romfs, &AreaName::of(&check.area))?;
        let mut on = placed(&maps, &[check.hash]);
        if on.is_empty() {
            on = placed(&maps, &stand_ins(romfs, check.hash)?);
        }
        let (place, near) = arrival(&on, places, self.child()?, |map| spots(romfs, map))?
            .with_context(|| format!("no exit arrives in a map placing {}", check.name()))?;
        let (place, near) = (place.to_string(), near.to_string());
        self.teleport(romfs, game, &place, Some(&near), spot, None)
    }
}

/// A placement standing for a check: in which map, its hash, and where.
#[derive(Debug, PartialEq)]
struct Placed {
    map: MapName,
    hash: u64,
    at: [f32; 3],
}

/// Where the first of `hashes` each of an area's `maps` places stands.
fn placed(maps: &BTreeMap<MapName, HashMap<u64, Pose>>, hashes: &[u64]) -> Vec<Placed> {
    (maps.iter())
        .filter_map(|(map, poses)| {
            let (&hash, pose) = hashes.iter().find_map(|h| poses.get_key_value(h))?;
            Some(Placed {
                map: *map,
                hash,
                at: pose.at,
            })
        })
        .collect()
}

/// What stands for check `hash` where no map places it: a gift's givers,
/// a silver rupee's rupee. As [`pins_on`](zootr_seed::map::pins::pins_on) pins it.
fn stand_ins(romfs: &Romfs, hash: u64) -> Result<Vec<u64>> {
    if let Some(givers) = zootr_seed::map::givers::givers(romfs)?.remove(&hash) {
        return Ok(givers);
    }
    Ok((zootr_edits::silver::spots(romfs)?.into_iter())
        .filter(|&(_, _, copy)| copy == hash)
        .map(|(_, rupee, _)| rupee)
        .collect())
}

/// Where a warp to a check lands, and the placement to stand beside: a
/// map of `on` an exit arrives in, one Link's age (`child`) needs no
/// switch for first and an alternative map last, then that map's
/// arrival nearest the placement, by where `spots` puts each.
fn arrival(
    on: &[Placed],
    places: &BTreeSet<Place>,
    child: bool,
    spots: impl Fn(&MapName) -> Result<HashMap<String, [f32; 3]>>,
) -> Result<Option<(Place, u64)>> {
    let mut maps: Vec<&Placed> = on.iter().collect();
    maps.sort_by_key(|p| {
        let plain = zootr_game::world::plain_map(&p.map);
        let switch = placed::era(&p.map).is_some_and(|c| c != child);
        (switch, plain != p.map, p.map)
    });
    for p in maps {
        let arrivals: Vec<&Place> = places.iter().filter(|a| a.map == p.map).collect();
        if arrivals.is_empty() {
            continue;
        }
        let nearest = nearest_first(arrivals, &spots(&p.map)?, p.at);
        return Ok(nearest.first().map(|&a| (a.clone(), p.hash)));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(map: &str, spot: &str) -> Place {
        Place {
            map: map.into(),
            spot: spot.into(),
        }
    }

    fn on(map: &str, hash: u64, at: [f32; 3]) -> Placed {
        Placed {
            map: MapName::of(map),
            hash,
            at,
        }
    }

    /// Two arrivals in the child field, one in the adult field, one in
    /// the field's alternative map.
    fn places() -> BTreeSet<Place> {
        BTreeSet::from([
            place("FakeField_Child", "FakeGate"),
            place("FakeField_Child", "FakeBridge"),
            place("FakeField_Adult", "FakeGate"),
            place("FakeField_Adult_Alternative", "FakeGate"),
        ])
    }

    fn spots(_: &MapName) -> Result<HashMap<String, [f32; 3]>> {
        Ok(HashMap::from([
            ("FakeGate".to_string(), [0.0, 0.0, 0.0]),
            ("FakeBridge".to_string(), [100.0, 0.0, 0.0]),
        ]))
    }

    #[test]
    fn a_warp_lands_at_the_arrival_nearest_the_check() {
        let field = [on("FakeField_Child", 7, [90.0, 0.0, 0.0])];
        let (to, near) = arrival(&field, &places(), true, spots).unwrap().unwrap();
        assert_eq!(to, place("FakeField_Child", "FakeBridge"));
        assert_eq!(near, 7);
    }

    #[test]
    fn a_warp_keeps_links_age_where_it_can_and_switches_where_it_must() {
        let both = [
            on("FakeField_Adult_Alternative", 7, [0.0; 3]),
            on("FakeField_Adult", 7, [0.0; 3]),
            on("FakeField_Child", 7, [0.0; 3]),
        ];
        let to = |child| arrival(&both, &places(), child, spots).unwrap().unwrap().0;
        assert_eq!(to(true), place("FakeField_Child", "FakeGate"));
        assert_eq!(to(false), place("FakeField_Adult", "FakeGate"));
        let adult = [on("FakeField_Adult", 7, [0.0; 3])];
        let (to, _) = arrival(&adult, &places(), true, spots).unwrap().unwrap();
        assert_eq!(to, place("FakeField_Adult", "FakeGate"), "switches age");
        // The alternative map is the adult's too: it's no way to keep a
        // child's age.
        let (to, _) = arrival(&both[..2], &places(), true, spots)
            .unwrap()
            .unwrap();
        assert_eq!(to, place("FakeField_Adult", "FakeGate"));
    }

    #[test]
    fn a_check_in_no_map_an_exit_arrives_in_has_no_warp() {
        let inside = [on("FakeShed", 7, [0.0; 3])];
        assert_eq!(arrival(&inside, &places(), true, spots).unwrap(), None);
        assert_eq!(arrival(&[], &places(), true, spots).unwrap(), None);
    }

    #[test]
    fn a_check_stands_where_the_first_of_its_hashes_a_map_places_does() {
        let pose = |x| Pose {
            at: [x, 0.0, 0.0],
            rotate: [0.0; 3],
            scale: [1.0; 3],
        };
        let maps = BTreeMap::from([
            (
                MapName::of("FakeField_Child"),
                HashMap::from([(7, pose(1.0)), (8, pose(2.0))]),
            ),
            (
                MapName::of("FakeField_Adult"),
                HashMap::from([(8, pose(3.0))]),
            ),
            (MapName::of("FakeShed"), HashMap::new()),
        ]);
        assert_eq!(
            placed(&maps, &[7]),
            [on("FakeField_Child", 7, [1.0, 0.0, 0.0])]
        );
        assert_eq!(
            placed(&maps, &[7, 8]),
            [
                on("FakeField_Adult", 8, [3.0, 0.0, 0.0]),
                on("FakeField_Child", 7, [1.0, 0.0, 0.0]),
            ]
        );
    }
}
