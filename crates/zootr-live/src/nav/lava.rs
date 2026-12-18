//! Lava Link burns in: placed lava planes. The floor under one carries no
//! lava material, and the navmesh lays faces over its pool as over any
//! floor, so a face standing on one is no floor: no route walks, jumps,
//! drops or steps onto it. Stepped off Gerudo Training Ground's lava room
//! platform, Link fell onto its pool, took damage and was set back on the
//! platform (2026-11-29). Each plane is its model's box at its top, scaled
//! and turned by its placement, as a water plane's is.

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use super::kinds;
use super::water::{Water, model_box, planes};
use crate::warp::Placement;

/// How far over a lava plane's top a face may stand and still be on it,
/// in m. The navmesh lays its faces over a pool at the lava's visible top,
/// 0.7 m over the plane's, in every pool of the Fire Temple, Dodongo's
/// Cavern, Gerudo Training Ground and Ganon's Castle (the dump), while
/// Link sinks to the plane's own top (Gerudo Training Ground: he fell to
/// y 90.0, its top, 2026-11-29). A face higher rises out of the lava.
const OVER: f32 = 0.75;

/// The lava planes among `placed`: each placement [`kinds::lava`] names
/// whose actor has a model, its box as the model spans it.
pub fn lavas(romfs: &Romfs, game: &Path, placed: &[Placement]) -> Result<Vec<Water>> {
    planes(
        placed,
        kinds::lava,
        |a| Ok(model_box(romfs, game, a)?.map(|b| (b, vec![]))),
        |_| false,
    )
}

/// Whether floor at `p` stands on one of `lava`: where it spreads (its
/// box, or its model's triangles when it was read with them), from its
/// bottom to [`OVER`] over its top.
pub fn on_lava(lava: &[Water], p: [f32; 3]) -> bool {
    (lava.iter())
        .any(|l| l.spreads(p[0], p[2]) && (l.surface - l.depth..=l.surface + OVER).contains(&p[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::{Graph, step_up};
    use crate::nav::route::plan;
    use crate::nav::water::tests::{TILE, placed};

    /// A plain 10 m tile at `at`, 1 m deep, as lava.
    fn pool(at: [f32; 3]) -> Water {
        let (min, max) = TILE;
        Water::of(&placed(at, 0.0, [1.0; 3]), ([min[0], -1.0, min[2]], max))
    }

    #[test]
    fn floor_on_a_lava_plane_is_its_footprint_from_its_bottom_to_just_over_its_top() {
        let lava = [pool([0.0, 10.0, 0.0])];
        assert!(on_lava(&lava, [2.0, 10.7, 3.0]), "the navmesh over it");
        assert!(on_lava(&lava, [2.0, 9.2, 3.0]));
        assert!(!on_lava(&lava, [2.0, 11.0, 3.0]), "a ledge over it");
        assert!(!on_lava(&lava, [2.0, 5.0, 3.0]), "a room under it");
        assert!(!on_lava(&lava, [6.0, 10.0, 3.0]), "beside it");
    }

    /// Two banks with 6 m of floor between, the navmesh's over a pool.
    fn banks() -> ounce_formats::NavMesh {
        mesh(&[
            quad(-10.0, -1.0, -3.0, 1.0, 0.0),
            quad(-3.0, -1.0, 3.0, 1.0, 0.0),
            quad(3.0, -1.0, 10.0, 1.0, 0.0),
        ])
    }

    #[test]
    fn a_route_never_crosses_lava() {
        let m = banks();
        let (a, b) = ([-8.0, 0.0, 0.0], [8.0, 0.0, 0.0]);
        assert!(plan(&Graph::build(&m, &[], step_up(true)), a, b).is_ok());
        let lava = [pool([0.0, -0.7, 0.0])];
        let g = Graph::build_without_floor(&m, &[], step_up(true), &lava);
        assert!(g.no_floor[1] && !g.no_floor[0] && !g.no_floor[2]);
        assert!(plan(&g, a, b).is_err());
        assert!(g.arcs[1].is_empty(), "{:?}", g.arcs[1]);
        assert!((g.arcs.iter().flatten()).all(|arc| arc.to != 1));
        assert_eq!(g.locate([0.0, 0.0, 0.0]), None, "nothing to stand on");
        // Its edges are the banks' borders now, so a jump may clear it.
        assert!(g.gaps(7.0).iter().any(|h| (h.from, h.to) == (0, 2)));
    }

    #[test]
    fn a_hookshot_pulls_across_lava() {
        let m = banks();
        let g = Graph::build_without_floor(&m, &[], step_up(true), &[pool([0.0, -0.7, 0.0])]);
        let pulls = g.pulls([9.0, 1.5, 0.0], 15.0, false);
        assert!(
            pulls.iter().any(|(h, _)| (h.from, h.to) == (0, 2)),
            "{pulls:?}"
        );
    }
}
