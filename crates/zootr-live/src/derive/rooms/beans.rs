//! Bean rides as derive reads them (overworld reach spec, decision 5): the
//! child plants in a soil in his map, and in the adult's the plant there
//! carries Link from the soil to each stop's landing.

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::beans::rides::{self, NEAR, Soil, near};
use crate::nav::graph::dist;

/// How far out from a stop Link steps off onto a floor, flat, in m.
const STEP_OFF: f32 = 3.0;
/// How far below and above a stop that floor may lie, in m.
const DROP: f32 = 3.0;
const RISE: f32 = 1.0;

/// Where Link can get off at a stop: the floor nearest it, and the checks
/// within [`NEAR`].
#[derive(Clone, Debug)]
pub struct Landing {
    pub stop: rides::Stop,
    /// The floor point nearest the stop within [`STEP_OFF`], between
    /// [`DROP`] below and [`RISE`] above it.
    pub floor: Option<[f32; 3]>,
    pub checks: Vec<rides::Near>,
}

/// Each stop of `ride`, in `map`, with its floor and the checks near it.
/// `all` holds the map's checks ([`rides::checks_in`]).
pub fn landings(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    ride: &rides::Ride,
    all: &[(u64, String, [f32; 3])],
) -> Result<Vec<Landing>> {
    let placed = crate::warp::placements_in(romfs, map)?;
    let walls = crate::nav::mesh::walls(romfs, game, map, &placed)?;
    let solid: Vec<_> = walls.solid.iter().filter(|w| w.ridable).collect();
    let floor = |at: [f32; 3]| {
        let mut best: Option<(f32, [f32; 3])> = None;
        let steps = (STEP_OFF / 0.5) as i32;
        for (dx, dz) in (-steps..=steps).flat_map(|i| (-steps..=steps).map(move |j| (i, j))) {
            let (x, z) = (at[0] + dx as f32 * 0.5, at[2] + dz as f32 * 0.5);
            let flat = (x - at[0]).hypot(z - at[2]);
            if flat > STEP_OFF {
                continue;
            }
            for y in solid.iter().flat_map(|w| w.floors_at(x, z)) {
                let fits = y >= at[1] - DROP && y <= at[1] + RISE;
                if fits && best.is_none_or(|(d, _)| flat < d) {
                    best = Some((flat, [x, y, z]));
                }
            }
        }
        best.map(|b| b.1)
    };
    Ok((ride.stops.iter())
        .map(|s| Landing {
            stop: s.clone(),
            floor: floor(s.anchor.at),
            checks: near(all, s.anchor.at),
        })
        .collect())
}

/// A plant's ride in the adult's map.
pub(super) struct Ride {
    pub plant: u64,
    pub soil: u64,
    /// Where it leaves from: the soil.
    pub from: [f32; 3],
    /// Each stop it slows at that has a floor beside it.
    pub lands: Vec<Landing>,
}

/// A stop a plant carries the adult to: the part of its map its soil
/// stands in, the plant and soil, and where it slows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stop {
    pub from: u32,
    pub plant: u64,
    pub soil: u64,
    pub at: [f32; 3],
}

/// The stop nearest `at` within a stop's reach ([`NEAR`]), and how far it
/// is: a check on a ledge the navmesh leaves out is taken from the plant
/// that stops beside it.
pub(super) fn stop_near(stops: &[Stop], at: [f32; 3]) -> Option<(Stop, f32)> {
    (stops.iter())
        .map(|s| (*s, dist(s.at, at)))
        .filter(|(_, d)| *d <= NEAR)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The soils the child plants in `map`, with where each stands. A soil
/// whose plant rides nowhere (Kokiri Forest's copy of the Lost Woods
/// bridge soil) plants nothing logic reads.
pub(super) fn planted<'s>(
    soils: &'s [Soil],
    map: &'s str,
) -> impl Iterator<Item = (u64, [f32; 3])> + 's {
    (soils.iter())
        .filter(move |s| s.child.map == map && s.ride.is_some())
        .map(|s| (s.child.hash, s.child.at))
}

/// The rides that leave from `map`'s soils, each stop with a floor beside
/// it.
pub(super) fn rides(romfs: &Romfs, game: &Path, soils: &[Soil], map: &str) -> Result<Vec<Ride>> {
    let mut out = vec![];
    for s in soils.iter().filter(|s| s.adult.map == map) {
        let Some(ride) = &s.ride else { continue };
        let lands = (landings(romfs, game, map, ride, &[])?.into_iter())
            .filter(|l| l.floor.is_some())
            .collect();
        out.push(Ride {
            plant: s.plant.hash,
            soil: s.adult.hash,
            from: s.adult.at,
            lands,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ledge chest 3 m from the stop the plant pauses at, 9 m from
    /// another plant's: the nearer one carries Link to it.
    #[test]
    fn a_check_is_taken_from_the_nearest_stop_within_reach() {
        let stop = |from, at| Stop {
            from,
            plant: 7,
            soil: 8,
            at,
        };
        let stops = [stop(1, [9.0, 0.0, 0.0]), stop(2, [3.0, 0.0, 0.0])];
        let (s, d) = stop_near(&stops, [0.0, 0.0, 0.0]).unwrap();
        assert_eq!((s.from, d), (2, 3.0));
        assert_eq!(stop_near(&stops[..1], [0.0, 0.0, 0.0]), None);
    }

    #[test]
    fn the_colossus_ride_lands_on_the_heart_piece_ledge() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let soils = rides::soils(&romfs).unwrap();
        let colossus: Vec<&Soil> = (soils.iter())
            .filter(|s| s.area == "DesertColossus")
            .collect();
        let [colossus] = &colossus[..] else {
            panic!("one colossus soil");
        };
        let ride = colossus.ride.as_ref().unwrap();
        let every = rides::every_check(&romfs).unwrap();
        let all = rides::checks_in(&romfs, &every, &colossus.adult.map).unwrap();
        let landings = landings(&romfs, game, &colossus.adult.map, ride, &all).unwrap();
        let ledge = (landings.iter())
            .find(|l| {
                l.checks
                    .iter()
                    .any(|c| c.name == "Colossus Freestanding PoH")
            })
            .unwrap();
        let floor = ledge.floor.expect("a floor by the heart piece's stop");
        let heart = ledge
            .checks
            .iter()
            .find(|c| c.name == "Colossus Freestanding PoH")
            .unwrap();
        assert!(
            (floor[1] - heart.at[1]).abs() < 1.5,
            "{floor:?} {:?}",
            heart.at
        );
    }
}
