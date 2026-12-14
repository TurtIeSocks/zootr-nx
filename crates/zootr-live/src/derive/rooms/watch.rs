//! The floor a standing guard sees: Link found there is sent away at once,
//! so it is no floor at all, and no way runs through it.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::Romfs;
use zootr::sight::Sight;

use crate::nav::graph::{BODY, Graph};
use crate::nav::mesh::{WallSet, sight_walls};
use crate::warp::Placement;

/// Each standing guard on a map: where he stands, which way he looks and
/// his sight, and the walls only sight meets.
pub struct Watch(Vec<([f32; 3], [f32; 2], Sight)>, WallSet);

impl Watch {
    /// The guards among `placed`, by `sights`.
    pub fn of(romfs: &Romfs, placed: &[Placement], sights: &HashMap<u64, Sight>) -> Result<Self> {
        let guards = (placed.iter())
            .filter_map(|p| {
                let s = sights.get(&p.hash?)?;
                let turn = crate::heights::euler(p.pose.rotate);
                Some((p.pose.at, [turn[0][2], turn[2][2]], *s))
            })
            .collect::<Vec<_>>();
        let walls = match guards.is_empty() {
            true => WallSet::default(),
            false => sight_walls(romfs, placed)?,
        };
        Ok(Self(guards, walls))
    }

    /// Each guard: where he stands, which way he looks, his sight.
    pub fn guards(&self) -> &[([f32; 3], [f32; 2], Sight)] {
        &self.0
    }

    /// Whether a guard finds Link standing at `at`: in his sight, his
    /// waist or head in clear view of the eye, past every wall.
    pub fn sees(&self, graph: &Graph, at: [f32; 3]) -> bool {
        self.seer(graph, at).is_some()
    }

    /// Where the guard stands who finds Link at `at`, if one does.
    pub fn seer(&self, graph: &Graph, at: [f32; 3]) -> Option<[f32; 3]> {
        let found = self.0.iter().find(|&&(g, facing, s)| {
            let eye = [g[0], g[1] + s.eye, g[2]];
            s.finds(g, facing, at)
                && (BODY.iter()).any(|h| {
                    let body = [at[0], at[1] + h, at[2]];
                    !graph.sight_walled(eye, body) && !self.1.crosses(eye, body)
                })
        });
        found.map(|&(g, ..)| g)
    }
}
