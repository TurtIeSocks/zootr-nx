//! A map's rooms as its navmesh splits them at locked doors.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::{NavMesh, Romfs};

use crate::checks::flat;
use crate::nav::disjoint::DisjointSet;
use crate::nav::graph::{Cross, Graph, Via, step_up};
use crate::nav::{kinds, navmesh_file};
use crate::warp::{self, Placement};

/// What marks a locked door, and how far from its door it sits.
pub(crate) const LOCK: &str = "DoorChainLock";
pub(crate) const LOCK_REACH: f32 = 1.5;

/// A map's navmesh and its placements, to split into rooms.
pub(crate) struct Rooms {
    pub(crate) mesh: NavMesh,
    pub(crate) placed: Vec<Placement>,
}

impl Rooms {
    pub(crate) fn load(romfs: &Romfs, game: &Path, map: &str) -> Result<Self> {
        let bytes =
            navmesh_file(romfs, game, map)?.with_context(|| format!("{map} has no navmesh"))?;
        Ok(Self {
            mesh: NavMesh::parse(&bytes)?,
            placed: warp::placements_in(romfs, map)?,
        })
    }

    /// The map's graph, its locked doors, and each face's room as `split`
    /// names it.
    pub(crate) fn split(&self) -> (Graph<'_>, BTreeSet<u64>, Vec<usize>) {
        let graph = Graph::build(&self.mesh, &self.placed, step_up());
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
    for (from, arcs) in graph.arcs.iter().enumerate() {
        for arc in arcs {
            if let Cross::Link {
                via: Via::Door(Some(h)),
                ..
            } = arc.cross
                && locked.contains(&h)
            {
                continue;
            }
            sets.union(from, arc.to);
        }
    }
    sets.roots()
}
