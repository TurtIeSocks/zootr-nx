//! Bean rides as derive reads them (overworld reach spec, decision 5): the
//! child plants in a soil in his map, and in the adult's the plant there
//! carries Link from the soil to each stop's landing.

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::beans::rides::{Landing, NEAR, Soil, landings};
use crate::nav::graph::dist;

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
}
