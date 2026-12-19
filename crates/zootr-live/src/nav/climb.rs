//! Ladders and climbable walls (ivy, grating): placed actors Link climbs,
//! which the navmesh leaves out. Each is read from its pack's shape like a
//! solid, as one box placed in the world. Its most upright side is the
//! climb and its thinnest the way its face looks, so a box modelled lying
//! down and stood up by its placement reads the same as one modelled
//! upright. A route climbs one as a link between the floor at its foot and
//! the floor at its top, like a door's.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::Romfs;
use ounce_formats::vec3::{cross, length, sub};

use super::kinds;
use super::mesh::Wall;
use super::shape::{Shape, cached, place, shape_of};
use crate::warp::Placement;

/// The least a climb rises to be one, in m: lower, Link steps or pulls
/// himself up instead.
const RISE: f32 = 1.0;
/// How near, flat, the foot of a climb is to the top of the one below for
/// the two to be one climb, in m.
const JOIN: f32 = 1.0;
/// How far over the top of the climb below the foot of the one above may
/// start, in m.
const GAP: f32 = 0.5;
/// The most a triangle of climbing net may face up, as the up part of
/// its normal, to be the wall Link climbs: flatter, it's the ledge on top.
const UPRIGHT: f32 = 0.5;
/// How near its lowest or highest corner, in height, a corner of a net
/// is to be one of its foot's or top's.
const EDGE: f32 = 0.3;

/// A placed climb, in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Climb {
    pub name: String,
    pub hash: Option<u64>,
    /// The middle of its lowest and of its highest side.
    pub foot: [f32; 3],
    pub top: [f32; 3],
    /// Flat and of length 1, out of one of its faces. The other looks the
    /// opposite way.
    pub out: [f32; 2],
    /// Half its thickness, in m.
    pub half: f32,
}

/// How far, flat, from a climb's face a thing on it may stand, in m.
const ON: f32 = 1.0;

impl Climb {
    /// Whether `at` is on it: between its foot and top, and within [`ON`]
    /// of its face, flat.
    pub fn holds(&self, at: [f32; 3]) -> bool {
        let rise = self.top[1] - self.foot[1];
        let t = ((at[1] - self.foot[1]) / rise).clamp(0.0, 1.0);
        let on: [f32; 3] = std::array::from_fn(|i| self.foot[i] + t * (self.top[i] - self.foot[i]));
        let flat = (at[0] - on[0]).hypot(at[2] - on[2]);
        (self.foot[1]..=self.top[1]).contains(&at[1]) && flat <= ON + self.half
    }
}

/// The climb of the box `min` to `max` in the actor's space, placed as
/// `placed`, or `None` when it rises under [`RISE`] or its thinnest side
/// stands upright.
pub fn climb(min: [f32; 3], max: [f32; 3], placed: &Placement) -> Option<Climb> {
    let mid: [f32; 3] = std::array::from_fn(|i| (min[i] + max[i]) / 2.0);
    // The middle of the box's side at `min` or `max` of `axis`, placed.
    let side = |axis: usize, end: [f32; 3]| {
        let mut p = mid;
        p[axis] = end[axis];
        place(p, &placed.pose)
    };
    let across: [[f32; 3]; 3] = std::array::from_fn(|i| sub(side(i, max), side(i, min)));
    let up = (0..3).max_by(|&a, &b| across[a][1].abs().total_cmp(&across[b][1].abs()))?;
    let thin = (0..3)
        .filter(|&i| i != up)
        .min_by(|&a, &b| length(across[a]).total_cmp(&length(across[b])))?;
    let [x, _, z] = across[thin];
    let flat = x.hypot(z);
    if across[up][1].abs() < RISE || flat < 1e-4 {
        return None;
    }
    let (low, high) = (side(up, min), side(up, max));
    let (foot, top) = if low[1] <= high[1] {
        (low, high)
    } else {
        (high, low)
    };
    Some(Climb {
        name: placed.name.clone(),
        hash: placed.hash,
        foot,
        top,
        out: [x / flat, z / flat],
        half: length(across[thin]) / 2.0,
    })
}

/// The lowest and highest corner of a box.
type Bounds = ([f32; 3], [f32; 3]);

/// The bounds of all of `shape`'s parts together.
fn bounds(shape: &Shape) -> Option<Bounds> {
    shape.parts.iter().fold(None, |acc, p| {
        Some(match acc {
            None => (p.min, p.max),
            Some((lo, hi)) => (
                std::array::from_fn(|i| p.min[i].min(lo[i])),
                std::array::from_fn(|i| p.max[i].max(hi[i])),
            ),
        })
    })
}

/// `climbs` with each stack of them joined into one: a climb whose foot
/// starts by the top of a lower one, up to [`GAP`] over it, and whose face
/// looks the same way carries the lower one up to its own top. A vine wall
/// is pieces of ivy, and the invisible climb walls in front of one stack
/// the same way.
pub fn joined(mut climbs: Vec<Climb>) -> Vec<Climb> {
    climbs.sort_by(|a, b| a.foot[1].total_cmp(&b.foot[1]));
    let mut out: Vec<Climb> = vec![];
    for c in climbs {
        let below = out.iter_mut().find(|b| {
            let flat = (b.top[0] - c.foot[0]).hypot(b.top[2] - c.foot[2]);
            let same_way = (b.out[0] * c.out[0] + b.out[1] * c.out[1]).abs() > 0.9;
            flat <= JOIN && c.foot[1] <= b.top[1] + GAP && c.top[1] > b.top[1] && same_way
        });
        match below {
            Some(b) => b.top = c.top,
            None => out.push(c),
        }
    }
    out
}

/// The climb walls in `nets`, the climbing net in pieces' collision,
/// [`joined`]: each run of upright triangles that share a corner and face
/// the same way climbs from its lowest corners to its highest.
pub fn nets(nets: &[Wall]) -> Vec<Climb> {
    let mut out = vec![];
    for w in nets {
        let upright: Vec<Facing> = (w.triangles.iter())
            .map(|t| (*t, cross(sub(t[1], t[0]), sub(t[2], t[0]))))
            .filter(|(_, n)| length(*n) > 0.0 && (n[1] / length(*n)).abs() <= UPRIGHT)
            .collect();
        out.extend(runs(&upright).iter().filter_map(|r| net(&w.name, r)));
    }
    joined(out)
}

/// A triangle's corners and its normal.
type Facing = ([[f32; 3]; 3], [f32; 3]);

/// `tris` (each with its normal) in runs: two that share a corner and
/// face the same way are in one.
fn runs(tris: &[Facing]) -> Vec<Vec<Facing>> {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let key = |p: [f32; 3]| p.map(|v| (v * 1000.0).round() as i64);
    let mut parent: Vec<usize> = (0..tris.len()).collect();
    let mut at: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (i, (t, n)) in tris.iter().enumerate() {
        for c in t {
            let others = at.entry(key(*c)).or_default();
            for &j in others.iter() {
                let m = tris[j].1;
                if n[0] * m[0] + n[2] * m[2] > 0.0 {
                    let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                    parent[a] = b;
                }
            }
            others.push(i);
        }
    }
    let mut runs: HashMap<usize, Vec<_>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        runs.entry(root(&mut parent, i)).or_default().push(*t);
    }
    let mut out: Vec<_> = runs.into_values().collect();
    out.sort_by(|a, b| a[0].0[0][0].total_cmp(&b[0].0[0][0]));
    out
}

/// The climb up one run of net named `name`, or `None` when it rises under
/// [`RISE`]: from the middle of its lowest corners to that of its highest,
/// facing the way its triangles do together.
fn net(name: &str, run: &[Facing]) -> Option<Climb> {
    let mut corners: Vec<[f32; 3]> = run.iter().flat_map(|(t, _)| *t).collect();
    corners.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    corners.dedup();
    let lo = corners.iter().map(|c| c[1]).fold(f32::INFINITY, f32::min);
    let hi = corners
        .iter()
        .map(|c| c[1])
        .fold(f32::NEG_INFINITY, f32::max);
    if hi - lo < RISE {
        return None;
    }
    let middle = |keep: &dyn Fn(f32) -> bool| {
        let near: Vec<_> = corners.iter().filter(|c| keep(c[1])).collect();
        let n = near.len() as f32;
        std::array::from_fn(|i| near.iter().map(|c| c[i]).sum::<f32>() / n)
    };
    let [x, z] = (run.iter()).fold([0.0, 0.0], |[x, z], (_, n)| [x + n[0], z + n[2]]);
    let flat = x.hypot(z);
    (flat > 1e-4).then(|| Climb {
        name: name.to_owned(),
        hash: None,
        foot: middle(&|y| y <= lo + EDGE),
        top: middle(&|y| y >= hi - EDGE),
        out: [x / flat, z / flat],
        half: 0.0,
    })
}

/// The climbs among `placed`, [`joined`]: each placement
/// [`kinds::climbs`] names that has a shape. Each actor's shape is read
/// once.
pub fn climbs(romfs: &Romfs, placed: &[Placement]) -> Result<Vec<Climb>> {
    let mut shapes: HashMap<&str, Option<Bounds>> = HashMap::new();
    let mut out = vec![];
    for p in placed.iter().filter(|p| kinds::climbs(&p.name)) {
        let load = || Ok(shape_of(romfs, &p.name)?.as_ref().and_then(bounds));
        if let Some((min, max)) = *cached(&mut shapes, &p.name, load)? {
            out.extend(climb(min, max, p));
        }
    }
    Ok(joined(out))
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::nav::graph::{Graph, Via, step_up};

    fn placed(at: [f32; 3], rotate: [f32; 3]) -> Placement {
        crate::nav::fixture::turned("Obj_FakeLadder", Some(1), at, rotate)
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        length(sub(a, b)) < 1e-3
    }

    fn net_of(triangles: Vec<[[f32; 3]; 3]>) -> Wall {
        Wall {
            name: "FakeCliff__Physical".into(),
            triangles,
            lo: [0.0; 3],
            hi: [0.0; 3],
            ridable: true,
        }
    }

    #[test]
    fn an_upright_net_climbs_from_its_lowest_corners_to_its_highest() {
        // A 2 m wide, 3 m tall net facing +z, and the flat net on its top.
        let (a, b, c, d) = (
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [2.0, 3.0, 0.0],
            [0.0, 3.0, 0.0],
        );
        let top = [[0.0, 3.0, 0.0], [2.0, 3.0, -1.0], [2.0, 3.0, 0.0]];
        let climbs = nets(&[net_of(vec![[a, b, c], [a, c, d], top])]);
        assert_eq!(climbs.len(), 1, "{climbs:?}");
        let c = &climbs[0];
        assert!(near(c.foot, [1.0, 0.0, 0.0]), "{:?}", c.foot);
        assert!(near(c.top, [1.0, 3.0, 0.0]), "{:?}", c.top);
        assert!(
            near([c.out[0], 0.0, c.out[1]], [0.0, 0.0, 1.0]),
            "{:?}",
            c.out
        );
    }

    #[test]
    fn a_flat_or_low_net_is_no_climb() {
        let flat = [[0.0, 3.0, 0.0], [2.0, 3.0, -1.0], [2.0, 3.0, 0.0]];
        let low = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 0.5, 0.0]];
        assert_eq!(nets(&[net_of(vec![flat, low])]), vec![]);
    }

    #[test]
    fn an_upright_ladder_climbs_from_its_foot_to_its_top() {
        // The well's ladder: 1.1 m wide, 6.5 m tall, 0.2 m thick.
        let c = climb(
            [-0.57, 0.0, 0.0],
            [0.56, 6.5, 0.2],
            &placed([10.0, 2.0, 5.0], [0.0; 3]),
        )
        .unwrap();
        assert!(near(c.foot, [9.995, 2.0, 5.1]), "{:?}", c.foot);
        assert!(near(c.top, [9.995, 8.5, 5.1]), "{:?}", c.top);
        assert_eq!(c.out.map(f32::abs), [0.0, 1.0]);
        assert!((c.half - 0.1).abs() < 1e-4);
    }

    #[test]
    fn a_ladder_holds_what_hangs_on_it_and_not_what_stands_off_it() {
        let c = climb(
            [-0.57, 0.0, 0.0],
            [0.56, 6.5, 0.2],
            &placed([10.0, 2.0, 5.0], [0.0; 3]),
        )
        .unwrap();
        assert!(c.holds([10.0, 6.0, 5.1]));
        assert!(!c.holds([10.0, 9.5, 5.1]), "over its top");
        assert!(!c.holds([13.0, 6.0, 5.1]), "beside it");
    }

    #[test]
    fn a_wall_modelled_lying_down_climbs_once_stood_up() {
        // Ivy is modelled flat, 3 m along z, and stood up by its rotation.
        let c = climb(
            [-1.6, -0.9, 0.0],
            [1.6, 0.1, 3.0],
            &placed([0.0; 3], [-FRAC_PI_2, 0.0, 0.0]),
        )
        .unwrap();
        assert!((c.top[1] - c.foot[1] - 3.0).abs() < 1e-3, "{c:?}");
        assert!((c.half - 0.5).abs() < 1e-3);
        assert!(c.out[0].abs() < 1e-3 && (c.out[1].abs() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_stack_of_pieces_is_one_climb_but_pieces_side_by_side_are_two() {
        let piece = |x: f32, y: f32| {
            climb(
                [0.0, 0.0, 0.0],
                [1.0, 3.0, 0.2],
                &placed([x, y, 0.0], [0.0; 3]),
            )
            .unwrap()
        };
        let joined = joined(vec![piece(0.0, 3.2), piece(0.0, 0.0), piece(4.0, 0.0)]);
        assert_eq!(joined.len(), 2);
        assert_eq!((joined[0].foot[1], joined[0].top[1]), (0.0, 6.2));
        assert_eq!((joined[1].foot[1], joined[1].top[1]), (0.0, 3.0));
    }

    /// The Forest Temple's 12.5 m ladder: a route from its foot to the
    /// ledge it reaches goes up it, where without it the way is far round
    /// or none.
    #[test]
    fn a_route_up_to_the_forest_temple_ledge_climbs_its_ladder() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = std::path::Path::new(crate::game::DEV_DUMP);
        let level = crate::nav::Level::of(&romfs, game, crate::known::map::FOREST_TEMPLE).unwrap();
        let hash = 6306446343189810327;
        let ladder = level.climbs.iter().find(|c| c.hash == Some(hash)).unwrap();
        let graph = level.graph();
        let (foot, top) = graph.climb_ends(ladder).unwrap();
        assert!(top.at[1] - foot.at[1] > 10.0, "{foot:?} {top:?}");
        let route = crate::nav::route::plan(&graph, foot.at, top.at).unwrap();
        let vias: Vec<Via> = route.waypoints.iter().map(|w| w.via).collect();
        assert!(vias.contains(&Via::Climb(Some(hash))), "{route:?}");
        let bare = Graph::build(&level.mesh, &level.placed, step_up()).with_solids(&level.solids);
        if let Ok(round) = crate::nav::route::plan(&bare, foot.at, top.at) {
            assert!(round.length > route.length + 10.0, "{round:?}");
        }
    }

    #[test]
    fn a_low_or_flat_box_is_no_climb() {
        let low = climb([0.0; 3], [1.0, 0.8, 0.2], &placed([0.0; 3], [0.0; 3]));
        assert_eq!(low, None);
        // Lying flat, it rises too little: a floor, not a wall.
        let flat = climb([0.0; 3], [3.0, 0.2, 3.0], &placed([0.0; 3], [0.0; 3]));
        assert_eq!(flat, None);
    }
}
