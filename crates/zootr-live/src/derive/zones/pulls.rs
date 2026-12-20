//! A map's hook targets as moves (shippable logic spec, "The moves the
//! engine trusts"): from each zone a weapon reaches a target from, by
//! range and sight ([`hooks::on`]), to the zone its pull lands Link in.
//! The Hookshot's floor takes `hookshot`, and the floor only the Longshot
//! reaches takes `longshot`.

use anyhow::Result;
use ounce_formats::Romfs;

use crate::derive::rooms::buildings::{self, Insides};
use crate::map::hooks;
use crate::map::zone_links::{Needs, Parts, ZoneLink};
use crate::nav::hook::PIERRE;
use crate::rules::rooms::Via;

/// The pulls to `map`'s hook targets on `parts`' floor. A pull between a
/// building's inside and anything else is no move: it's entered by its
/// door alone, as the engine's moves are.
pub(super) fn pulls(romfs: &Romfs, map: &str, parts: &Parts) -> Result<Vec<ZoneLink>> {
    let floor = &parts.floor;
    let graph = floor.level.graph();
    let navmesh = floor.level.floors.unwrap_or(floor.level.mesh.faces.len());
    let ins = buildings::ways_in(&floor.level.placed);
    let insides = Insides::of(&graph, &floor.level.doorways, navmesh, &ins);
    let mut building: Vec<Option<&str>> = vec![None; floor.zones.len()];
    for (f, z) in floor.zone.iter().enumerate() {
        if let (Some(z), Some(b)) = (z, insides.of_face(f)) {
            building[*z] = Some(b);
        }
    }
    let mut out = vec![];
    for h in hooks::on(romfs, map, floor)? {
        let (Some(to), Some(land), [short, long]) = (h.lands, h.landing, &h.reach[..]) else {
            continue;
        };
        let by = h.hash.as_deref().and_then(|s| s.parse().ok());
        let only_long = &long.zones - &short.zones;
        for (via, zones) in [(Via::Hookshot, &short.zones), (Via::Longshot, &only_long)] {
            let needs: Needs = (via.tool().map(str::to_owned).into_iter())
                .chain(h.pierre.then(|| PIERRE.to_owned()))
                .collect();
            for &from in zones {
                if from == to || building[from] != building[to] {
                    continue;
                }
                out.push(ZoneLink {
                    from,
                    to,
                    via,
                    leave: floor.zones[from].label,
                    land,
                    by,
                    needs: needs.clone(),
                });
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::*;
    use crate::known::map;
    use crate::map::zone_links::parts;

    /// The meadow's plain target and Pierre: the Hookshot pulls Link from
    /// its floor to where the pull lands, the Longshot from the floor past
    /// it alone, and a pull to Pierre takes his song too.
    #[test]
    fn a_hook_target_pulls_by_range_to_where_it_lands() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let map = map::SACRED_FOREST_MEADOW_ADULT.get();
        let parts = parts(&romfs, game, map, None).unwrap();
        let pulls = pulls(&romfs, map, &parts).unwrap();
        for (hash, needs) in [
            (13524664132418240791_u64, vec!["hookshot"]),
            (10439607860043865459, vec!["hookshot", PIERRE]),
        ] {
            let by = |via: Via| -> Vec<&ZoneLink> {
                (pulls.iter())
                    .filter(|l| l.by == Some(hash) && l.via == via)
                    .collect()
            };
            let (short, long) = (by(Via::Hookshot), by(Via::Longshot));
            assert!(!short.is_empty() && !long.is_empty(), "{hash}");
            let froms: BTreeSet<usize> = short.iter().map(|l| l.from).collect();
            for l in short.iter().chain(&long) {
                assert_ne!(l.from, l.to, "{hash}");
                assert_eq!(parts.zone(l.land), Some(l.to), "{hash}");
            }
            assert!(long.iter().all(|l| !froms.contains(&l.from)), "{hash}");
            let words: Vec<&str> = short[0].needs.iter().map(String::as_str).collect();
            assert_eq!(BTreeSet::from_iter(words), BTreeSet::from_iter(needs));
            let long_words: BTreeSet<&str> = long[0].needs.iter().map(String::as_str).collect();
            assert!(long_words.contains("longshot"), "{hash}");
        }
    }
}
