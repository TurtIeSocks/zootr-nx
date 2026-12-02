//! `zootr probe rooms`: a map's rooms as its navmesh splits them at
//! locked doors.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::checks::xyz;
use crate::map::rooms::{LOCK, Rooms};
use crate::nav::kinds;
use crate::warp;

/// Prints each room (the faces joined without a locked door) holding a
/// chest or a lock, and each locked door's two rooms.
pub(super) fn rooms(romfs: &Romfs, game: &Path, map: &str) -> Result<()> {
    let level = Rooms::load(romfs, game, map)?;
    let placed = &level.placed;
    let (graph, locked, roots) = level.split();
    let room = |at: [f32; 3]| graph.locate(at).map(|s| roots[s.face]);
    for p in placed {
        if !kinds::is_chest(&p.name) && !p.name.contains(LOCK) {
            continue;
        }
        let r = room(p.pose.at).map_or("off".into(), |r| r.to_string());
        let hash = p.hash.map_or("-".into(), |h| h.to_string());
        println!("{r} {} {hash} {}", p.name, xyz(p.pose.at));
    }
    let rooms: BTreeSet<usize> = roots.iter().copied().collect();
    println!("{} rooms, {} locked doors", rooms.len(), locked.len());
    for door in placed
        .iter()
        .filter(|p| p.hash.is_some_and(|h| locked.contains(&h)))
    {
        let ahead = warp::landing_at(&door.pose, warp::Side::Front, 1.0);
        let behind = warp::landing_at(&door.pose, warp::Side::Back, 1.0);
        let (a, b) = (room(ahead), room(behind));
        println!(
            "door {} {}: {a:?} | {b:?}",
            door.hash.unwrap_or(0),
            xyz(door.pose.at)
        );
    }
    Ok(())
}
