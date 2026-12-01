//! A map as derive reads it: its level, its rooms and the obstacles
//! placed in it, with how a path meets one.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3, par_map};

use super::label::{self, label};
use crate::nav::Level;
use crate::nav::shape::{Solid, parts_of};
use crate::rules::kinds::{Kind, Sets};

/// How far round an obstacle's collision a path still meets it, in m.
const ON: f32 = 0.5;

/// Whether the straight path from `a` to `b` passes through `solid`.
fn meets(solid: &Solid, a: [f32; 3], b: [f32; 3]) -> bool {
    // Exactly, not by samples: a Deku shutter is 0.11 m thick, and the
    // collision floors' small triangles make short paths that step over it.
    let Some((t0, t1)) = solid.over([a[0], a[2]], [b[0], b[2]]) else {
        return false;
    };
    let y = |t: f32| a[1] + (b[1] - a[1]) * t;
    let (lo, hi) = (y(t0).min(y(t1)), y(t0).max(y(t1)));
    lo <= solid.high + ON && hi >= solid.low - ON
}

/// One map as derive reads it: its level, the rooms its placements
/// number, and the obstacles placed in it with their collision.
pub(super) struct Floor<'k> {
    pub level: Level,
    pub rooms_of: HashMap<u64, u32>,
    pub obstacles: Vec<(u64, &'k Kind, Vec<Solid>)>,
}

impl<'k> Floor<'k> {
    /// `map`, with the rooms the game numbers in it, or with every
    /// placement in room `seed` (an overworld map is one room). A dungeon
    /// map is read as a child (how deep he wades, his crawls): age lives
    /// in its `needs`. An overworld map is read at its own age.
    pub fn of(
        romfs: &Romfs,
        game: &Path,
        map: &str,
        seed: Option<u32>,
        kinds: &HashMap<u32, &'k Kind>,
    ) -> Result<Self> {
        let mut level = Level::of(romfs, game, map)?;
        let rooms_of = match seed {
            Some(room) => (level.placed.iter())
                .filter_map(|p| Some((p.hash?, room)))
                .collect(),
            None => {
                level.child = true;
                crate::warp::rooms_in(romfs, map)?
            }
        };
        let mut obstacles = vec![];
        for p in &level.placed {
            if let (Some(h), Some(k)) = (p.hash, kinds.get(&murmur3(p.name.as_bytes())))
                && k.sets == Sets::Opens
            {
                obstacles.push((h, *k, parts_of(romfs, p)?));
            }
        }
        // No collision floor under a shutter or a web: a doorway joins its
        // rooms through the navmesh, where the obstacle stands on the way.
        let under: Vec<Solid> = obstacles.iter().flat_map(|(_, _, s)| s.clone()).collect();
        let level = level.with_floors(romfs, &under)?;
        Ok(Self {
            level,
            rooms_of,
            obstacles,
        })
    }

    /// Each of `maps` with its room (see [`Floor::of`]), in their order. A
    /// map's floor hangs on no other map's: all are read at once, over the
    /// cores.
    pub fn each(
        romfs: &Romfs,
        game: &Path,
        maps: &[(String, Option<u32>)],
        kinds: &HashMap<u32, &'k Kind>,
    ) -> Vec<Result<Self>> {
        par_map(maps, |(map, seed)| Self::of(romfs, game, map, *seed, kinds))
    }

    /// The obstacles standing on the way from `a` to `b`.
    pub fn on(&self, a: [f32; 3], b: [f32; 3]) -> Vec<(u64, &'k Kind)> {
        (self.obstacles.iter())
            .filter(|(_, _, solids)| solids.iter().any(|s| meets(s, a, b)))
            .map(|(h, k, _)| (*h, *k))
            .collect()
    }

    /// Each face's room, labelled over `graph`.
    pub fn labels(&self, graph: &crate::nav::graph::Graph) -> label::Labels {
        let first = self.level.floors.unwrap_or(usize::MAX);
        label(graph, &self.level.placed, &self.rooms_of, first, |a, b| {
            !self.on(a, b).is_empty()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_meets_a_solid_it_passes_through() {
        let wall = Solid {
            name: "Obj_FakeShutter".into(),
            hash: Some(3),
            ring: vec![[1.9, 0.0], [2.1, 0.0], [2.1, 2.0], [1.9, 2.0]],
            low: 0.0,
            high: 3.0,
        };
        assert!(meets(&wall, [1.0, 0.0, 1.0], [3.0, 0.0, 1.0]));
        assert!(!meets(&wall, [3.0, 0.0, 1.0], [5.0, 0.0, 1.0]));
        // Over its top, past the margin.
        assert!(!meets(&wall, [1.0, 4.0, 1.0], [3.0, 4.0, 1.0]));
    }
}
