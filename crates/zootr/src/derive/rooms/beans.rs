//! Bean rides as derive reads them (overworld reach spec, decision 5): the
//! child plants in a soil in his map, and in the adult's the plant there
//! carries Link from the soil to each stop's landing.

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::beans::rides::{Soil, landings};

/// A plant's ride in the adult's map.
pub(super) struct Ride {
    pub plant: u64,
    pub soil: u64,
    /// Where it leaves from: the soil.
    pub from: [f32; 3],
    /// The floor beside each stop it slows at.
    pub lands: Vec<[f32; 3]>,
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
            .filter_map(|l| l.floor)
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
