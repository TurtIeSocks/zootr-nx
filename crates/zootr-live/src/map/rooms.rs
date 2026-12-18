//! A map's rooms as its navmesh splits them at locked doors.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;
use ounce_formats::{NavMesh, Romfs};

use crate::checks::flat;
use crate::nav::disjoint::DisjointSet;
use crate::nav::graph::{Arc, Cross, Graph, Via, step_up};
use crate::nav::kinds;
use crate::nav::limits::only_child;
use crate::warp::{self, Placement};

/// What marks a locked door, and how far from its door it sits.
pub const LOCK: &str = "DoorChainLock";
pub(crate) const LOCK_REACH: f32 = 1.5;

/// A map's navmesh and its placements, to split into rooms.
pub struct Rooms {
    pub(crate) mesh: NavMesh,
    pub placed: Vec<Placement>,
    /// Only the child walks it: its graph climbs his height.
    pub child: bool,
}

impl Rooms {
    /// `map`'s, its tiles stitched for a tiled map (Hyrule Field's).
    pub fn load(romfs: &Romfs, game: &Path, map: &str) -> Result<Self> {
        Ok(Self {
            mesh: crate::nav::load(romfs, game, map)?,
            placed: warp::placements_in(romfs, map)?,
            child: only_child(map),
        })
    }

    /// The map's graph, its locked doors, and each face's room as `split`
    /// names it.
    pub fn split(&self) -> (Graph<'_>, BTreeSet<u64>, Vec<usize>) {
        let graph = Graph::build(&self.mesh, &self.placed, step_up(self.child));
        let locked = locked_doors(&self.placed);
        let roots = split(&graph, &locked);
        (graph, locked, roots)
    }
}

/// The doors a lock sits beside, by hash.
pub(crate) fn locked_doors(placed: &[Placement]) -> BTreeSet<u64> {
    let locks: Vec<&Placement> = placed.iter().filter(|p| p.name.contains(LOCK)).collect();
    let near_lock = |at: [f32; 3]| locks.iter().any(|l| flat(l.pose.at, at) < LOCK_REACH);
    placed
        .iter()
        .filter(|p| kinds::is_door(&p.name) && near_lock(p.pose.at))
        .filter_map(|p| p.hash)
        .collect()
}

/// Each face's room: the faces joined by any crossing but a locked door,
/// named by one face of each.
pub(crate) fn split(graph: &Graph, locked: &BTreeSet<u64>) -> Vec<usize> {
    let mut sets = DisjointSet::new(graph.centers.len());
    for (from, to) in joins(graph, locked) {
        sets.union(from, to);
    }
    sets.roots()
}

/// Each crossing of `graph` but through a locked door, from face to face.
pub(crate) fn joins<'a>(
    graph: &'a Graph,
    locked: &'a BTreeSet<u64>,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    let open = move |arc: &&Arc| match arc.cross {
        Cross::Link {
            via: Via::Door(Some(h)),
            ..
        } => !locked.contains(&h),
        _ => true,
    };
    (graph.arcs.iter().enumerate())
        .flat_map(move |(from, arcs)| arcs.iter().filter(open).map(move |a| (from, a.to)))
}

/// Each face's neighbours by any crossing but a locked door, either way:
/// what joins its room ([`split`]).
pub(crate) fn joined(graph: &Graph, locked: &BTreeSet<u64>) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new(); graph.centers.len()];
    for (from, to) in joins(graph, locked) {
        out[from].push(to);
        out[to].push(from);
    }
    for joins in &mut out {
        joins.sort_unstable();
        joins.dedup();
    }
    out
}
