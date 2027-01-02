//! How far each boulder's and heavy rock's ground lies from its placement,
//! read from the map's solid floor. Its item lies on that ground
//! (`pickups::seats`).

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use oot_api::Check;
use ounce_romfs::Romfs;
use zootr_edits::pickups::{self, seats};
use zootr_game::known::MapName;

use super::Level;
use super::mesh::{WallSet, floor_normal, height_in, through};

/// How far over and under a rock its ground is looked for, in m.
const REACH: f32 = 1.5;

/// How far a rock's item may lie from its ground, in m.
const OFF: f32 = 0.05;

/// How high the highest floor over or under `at` is. The rock placed as
/// `rock` is none: its own collision goes with it. Nor is a face steeper
/// than Link walks: a cliff's edge may cross the spot over its floor.
fn under(walls: &WallSet, rock: u64, at: [f32; 3]) -> Option<f32> {
    let [x, y, z] = at;
    let (from, to) = ([x, y + REACH, z], [x, y - REACH, z]);
    let mut top: Option<f32> = None;
    walls.any_near(from, to, |wall, t| {
        if wall.placed != Some(rock) && floor_normal(t) && through(from, to, t) {
            top = [top, height_in(t, x, z)]
                .into_iter()
                .flatten()
                .reduce(f32::max);
        }
        false
    });
    top
}

/// How far over its placement the ground at each rock's seat lies, in m, in every
/// map that places it.
fn grounds(romfs: &Romfs) -> Result<BTreeMap<Check, Vec<f32>>> {
    let mut by_map: HashMap<&MapName, Vec<Check>> = HashMap::new();
    for check in pickups::every(romfs)?.iter().filter(|c| seats::holds(c)) {
        // The rocks over grottos stay vanilla, and are no checks.
        let Some(check) = Check::from_hash(check.hash) else {
            continue;
        };
        for map in check.maps() {
            by_map.entry(map).or_default().push(check);
        }
    }
    let mut out: BTreeMap<Check, Vec<f32>> = BTreeMap::new();
    for (map, checks) in by_map {
        let level = Level::of(romfs, map)?;
        for check in checks {
            let stands = |p: &&super::Placement| p.hash == Some(check.hash());
            let Some(rock) = level.placed.iter().find(stands) else {
                continue;
            };
            let ([x, y, z], [dx, dz]) = (rock.pose.at, seats::aside(check.hash()));
            // Looked for round where it's kept: one lies a storey down.
            let at = [x + dx, y + seats::ground(check.hash()), z + dz];
            // The solid floor has holes under some walls where the walkable
            // one goes on.
            let ground = under(&level.walls.solid, check.hash(), at)
                .or_else(|| level.mesh.footing(at, REACH).map(|f| f.height));
            // No floor within reach: the item would hang in the air.
            out.entry(check)
                .or_default()
                .push(ground.map_or(f32::NAN, |g| g - y));
        }
    }
    Ok(out)
}

#[test]
fn every_rocks_item_lies_on_its_ground() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let mut wrong = vec![];
    for (check, measured) in grounds(&romfs).unwrap() {
        let kept = seats::ground(check.hash());
        for up in measured {
            if up.is_nan() || (up - kept).abs() > OFF {
                wrong.push(format!("    (Check::{check:?}, {up:.2}),"));
            }
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "seats::GROUND lacks:\n{}",
        wrong.join("\n")
    );
}
