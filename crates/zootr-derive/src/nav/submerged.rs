//! Which pickups lie under water, read against the surface the game draws:
//! Zora's River slopes, so the top of its plane's box is over dry banks.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use oot_api::Check;
use ounce_romfs::Romfs;

use zootr_edits::pickups;
use zootr_game::checks::GYAML;
use zootr_game::known::MapName;
use zootr_game::placed::{Map, Placement};

use super::kinds;
use super::mesh::height_in;
use super::shape::{cached, place};
use super::water::{Bounds, Triangles, volume};

/// How far under a surface a pickup has to lie to be in the water, in m.
const UNDER: f32 = 0.05;

/// Every pickup lying in the open that some water covers, at any level the
/// water is set to and in either age. Not a boss's heart: Morpha's comes
/// once the boss's water is gone.
pub fn submerged(romfs: &Romfs) -> Result<BTreeSet<Check>> {
    let mut by_map: HashMap<&MapName, Vec<Check>> = HashMap::new();
    for check in pickups::every(romfs)? {
        let lies = pickups::kind_of(&check)
            .is_some_and(|k| k.field == GYAML && *k != pickups::BOSS_HEARTS);
        if let Some(check) = Check::from_hash(check.hash).filter(|_| lies) {
            for map in check.maps() {
                by_map.entry(map).or_default().push(check);
            }
        }
    }
    let mut models = HashMap::new();
    let mut out = BTreeSet::new();
    for (map, checks) in by_map {
        let placed = Map::open(romfs, map)?.placements();
        for water in placed.iter().filter(|p| drawn(&p.name)) {
            let Some(model) = cached(&mut models, water.name.clone(), || {
                volume(romfs, &water.name)
            })?
            else {
                continue;
            };
            let lies = |c: &&Check| {
                let at = placed.iter().find(|p| p.hash == Some(c.hash()));
                at.is_some_and(|p| covers(water, model, p.pose.at))
            };
            out.extend(checks.iter().filter(lies));
        }
    }
    Ok(out)
}

/// Whether a placement named `name` draws water with a volume: a plane
/// Link swims in, or a river's or a wet floor's own piece, which holds no
/// plane.
fn drawn(name: &str) -> bool {
    kinds::water(name)
        || ["RiverRail", "ShallowWater"]
            .iter()
            .any(|w| name.contains(w))
}

/// Whether the water placed as `water`, whose model spans `bounds` and
/// draws `triangles` (none when they can't be read: its box's top stands
/// in), has `p` between its surface and its bottom.
fn covers(water: &Placement, (bounds, triangles): &(Bounds, Triangles), p: [f32; 3]) -> bool {
    let deep = (bounds.1[1] - bounds.0[1]) * water.pose.scale[1].abs();
    let [lo, hi] = [bounds.0, bounds.1];
    let corner = |x: f32, z: f32| [x, hi[1], z];
    let [a, b, c, d] = [
        corner(lo[0], lo[2]),
        corner(hi[0], lo[2]),
        corner(hi[0], hi[2]),
        corner(lo[0], hi[2]),
    ];
    let top = [[a, b, c], [a, c, d]];
    let drawn = match triangles.is_empty() {
        true => &top[..],
        false => triangles,
    };
    let heights = drawn.iter().filter_map(|t| {
        let world = t.map(|c| place(c, &water.pose));
        height_in(&world, p[0], p[2])
    });
    heights
        .max_by(f32::total_cmp)
        .is_some_and(|surface| (surface - deep..surface - UNDER).contains(&p[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pickups_in_water_are_the_ones_listed() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let listed = BTreeSet::from(pickups::water::IN_WATER);
        assert_eq!(submerged(&romfs).unwrap(), listed);
    }
}
