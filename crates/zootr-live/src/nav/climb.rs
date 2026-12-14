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
use ounce_formats::vec3::{length, sub};

use super::kinds;
use super::mesh::WallSet;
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
    /// A ladder, which takes no climbing: not a wall of ivy or grating.
    pub ladder: bool,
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
        ladder: kinds::ladder(&placed.name),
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

/// The climbs among `placed` and `ladders`, [`joined`]: each placement
/// [`kinds::climbs`] names that has a shape. Each actor's shape is read
/// once.
pub fn climbs(romfs: &Romfs, placed: &[Placement], ladders: &[Climb]) -> Result<Vec<Climb>> {
    let mut shapes: HashMap<&str, Option<Bounds>> = HashMap::new();
    let mut out = ladders.to_vec();
    for p in placed.iter().filter(|p| kinds::climbs(&p.name)) {
        let load = || Ok(shape_of(romfs, &p.name)?.as_ref().and_then(bounds));
        if let Some((min, max)) = *cached(&mut shapes, &p.name, load)? {
            out.extend(climb(min, max, p));
        }
    }
    Ok(joined(out))
}

/// How near two of a mesh's ladder triangles come to be one ladder, in m:
/// a rung and its rail.
const TOUCH: f32 = 0.3;

/// The climbs among `triangles`, the ones of `placed`'s mesh a ladder's
/// tag marks, in the world: each piece of them that touch, from the middle
/// of its lowest edge to the middle of its highest.
pub fn mesh_climbs(triangles: &[[[f32; 3]; 3]], placed: &Placement) -> Vec<Climb> {
    let bounds: Vec<Bounds> = (triangles.iter())
        .map(|t| {
            let lo = std::array::from_fn(|i| t.iter().map(|v| v[i]).fold(f32::MAX, f32::min));
            let hi = std::array::from_fn(|i| t.iter().map(|v| v[i]).fold(f32::MIN, f32::max));
            (lo, hi)
        })
        .collect();
    let near = |a: &Bounds, b: &Bounds| {
        (0..3).all(|i| a.0[i] <= b.1[i] + TOUCH && b.0[i] <= a.1[i] + TOUCH)
    };
    let mut piece: Vec<usize> = (0..triangles.len()).collect();
    let root = |piece: &[usize], mut i: usize| {
        while piece[i] != i {
            i = piece[i];
        }
        i
    };
    for a in 0..bounds.len() {
        for b in a + 1..bounds.len() {
            if near(&bounds[a], &bounds[b]) {
                let (ra, rb) = (root(&piece, a), root(&piece, b));
                piece[ra.max(rb)] = ra.min(rb);
            }
        }
    }
    let mut pieces: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..triangles.len() {
        pieces.entry(root(&piece, i)).or_default().push(i);
    }
    let mut out: Vec<Climb> = (pieces.into_values())
        .filter_map(|tris| ladder(tris.iter().map(|&i| &triangles[i]), placed))
        .collect();
    out.sort_by(|a, b| a.foot.map(f32::to_bits).cmp(&b.foot.map(f32::to_bits)));
    out
}

/// How far out from a mesh ladder's face a wall closes its side, in m.
const BEHIND: f32 = 1.0;
/// How far out in front of a mesh ladder's face Link stands on it, in m.
const STAND: f32 = 0.4;

impl Climb {
    /// The mesh ladder turned to look out its open side, its foot and top
    /// moved out in front of it: a ladder in a shaft backs onto its wall,
    /// with a sliver of floor behind it that Link never stands on.
    pub fn faced(mut self, solid: &WallSet) -> Self {
        let mid = (self.foot[1] + self.top[1]) / 2.0;
        let open = |s: f32| {
            let at = |d: f32| {
                let [x, z] = self.out.map(|o| s * o * d);
                [self.foot[0] + x, mid, self.foot[2] + z]
            };
            !solid.crosses(at(self.half + 0.05), at(self.half + BEHIND))
        };
        if !open(1.0) && open(-1.0) {
            self.out = self.out.map(|o| -o);
        }
        let [x, z] = self.out.map(|o| o * (self.half + STAND));
        for p in [&mut self.foot, &mut self.top] {
            (p[0], p[2]) = (p[0] + x, p[2] + z);
        }
        self
    }
}

/// The climb of one ladder's triangles, or `None` when it rises under
/// [`RISE`]. Its face looks the way its triangles' do, flat, and it is as
/// thick as they stand apart that way.
fn ladder<'t>(
    tris: impl Iterator<Item = &'t [[f32; 3]; 3]> + Clone,
    placed: &Placement,
) -> Option<Climb> {
    let points = || tris.clone().flatten();
    let lo = |i: usize| points().map(|v| v[i]).fold(f32::MAX, f32::min);
    let hi = |i: usize| points().map(|v| v[i]).fold(f32::MIN, f32::max);
    if hi(1) - lo(1) < RISE {
        return None;
    }
    // Each triangle's flat facing, turned to agree with the first: a
    // ladder's front and back face opposite ways.
    let mut way = [0.0f32; 2];
    for t in tris.clone() {
        let n = ounce_formats::vec3::cross(sub(t[1], t[0]), sub(t[2], t[0]));
        let f = [n[0], n[2]];
        let sign = if f[0] * way[0] + f[1] * way[1] < 0.0 {
            -1.0
        } else {
            1.0
        };
        way = [way[0] + sign * f[0], way[1] + sign * f[1]];
    }
    let flat = way[0].hypot(way[1]);
    let out = match flat > 1e-4 {
        true => [way[0] / flat, way[1] / flat],
        false => match hi(0) - lo(0) < hi(2) - lo(2) {
            true => [1.0, 0.0],
            false => [0.0, 1.0],
        },
    };
    let along = points().map(|v| v[0] * out[0] + v[2] * out[1]);
    let half = (along.clone().fold(f32::MIN, f32::max) - along.fold(f32::MAX, f32::min)) / 2.0;
    let (x, z) = ((lo(0) + hi(0)) / 2.0, (lo(2) + hi(2)) / 2.0);
    Some(Climb {
        name: placed.name.clone(),
        hash: placed.hash,
        foot: [x, lo(1), z],
        top: [x, hi(1), z],
        out,
        half,
        ladder: true,
    })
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
