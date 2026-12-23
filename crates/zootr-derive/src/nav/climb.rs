//! Ladders and climbable walls (ivy, grating): placed actors Link climbs,
//! which the navmesh leaves out. Each is read from its pack's shape like a
//! solid, as one box placed in the world. Its most upright side is the
//! climb and its thinnest the way its face looks, so a box modelled lying
//! down and stood up by its placement reads the same as one modelled
//! upright. A route climbs one as a link between the floor at its foot and
//! the floor at its top, like a door's.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::vec3::{flat, length, sub};
use ounce_romfs::Romfs;

use super::kinds;
use super::shape::{Shape, cached, place, shape_of};
use zootr_game::placed::Placement;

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
    /// Half its width, in m.
    pub wide: f32,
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
        let flat = flat(at, on);
        (self.foot[1]..=self.top[1]).contains(&at[1]) && flat <= ON + self.half
    }
}

/// How far out from a climb's face Link gets on it from, in m.
const BEFORE: f32 = 0.7;
/// How far behind a climb's face Link may stand and still be on it, in m.
const PAST: f32 = 0.4;
/// How near the plane of a climb a floor may lie and still be on one side
/// of it, in m.
const SIDE: f32 = 0.1;

/// The way onto a climb from the floor at its foot: from `at`, in front of
/// its middle, or up to `wide` to the side of there, straight along `into`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    pub at: [f32; 3],
    /// Flat and of length 1.
    pub into: [f32; 2],
    /// Half its climb's width, in m.
    pub wide: f32,
}

impl Front {
    /// How far to the side of its middle `at` is, flat, in m.
    pub fn aside(&self, at: [f32; 3]) -> f32 {
        let [x, z] = self.into;
        ((at[0] - self.at[0]) * z - (at[2] - self.at[2]) * x).abs()
    }

    /// How far in front of the climb's face `at` is, flat, in m: less than
    /// none past it.
    fn left(&self, at: [f32; 3]) -> f32 {
        let [x, z] = self.into;
        BEFORE - (at[0] - self.at[0]) * x - (at[2] - self.at[2]) * z
    }

    /// Whether a push from `at` into the climb meets it, when it may go
    /// `drift` m aside for each one ahead.
    pub fn meets(&self, at: [f32; 3], drift: f32) -> bool {
        let left = self.left(at);
        left >= -PAST && self.aside(at) + drift * left.max(0.0) <= self.wide
    }

    /// How far off [`Front::at`] such a push may start, in m: under none
    /// for a climb narrower than its drift from there.
    pub fn spare(&self, drift: f32) -> f32 {
        (self.wide - drift * BEFORE) / (1.0 + drift)
    }

    /// The point behind the climb straight across from `at`: past it, that
    /// is back the way he came.
    pub fn ahead(&self, at: [f32; 3]) -> [f32; 3] {
        let [x, z] = self.into;
        let far = BEFORE + self.left(at);
        [at[0] + x * far, at[1], at[2] + z * far]
    }
}

impl Climb {
    /// The way onto it from the floor `low` at its foot to the floor `high`
    /// at its top. Link climbs facing the ledge, so its front is the side
    /// `high` isn't on: the nearest floor to its foot can lie under it or
    /// behind, as at the Kokiri Forest ladder. With `high` straight over
    /// it, the side `low` is on. None when that is straight under it too.
    pub fn front(&self, low: [f32; 3], high: [f32; 3]) -> Option<Front> {
        let [x, z] = self.out;
        let side = |at: [f32; 3], end: [f32; 3]| {
            let out = (at[0] - end[0]) * x + (at[2] - end[2]) * z;
            Some(out).filter(|o| o.abs() > SIDE).map(f32::signum)
        };
        let front = (side(high, self.top).map(|s| -s)).or_else(|| side(low, self.foot))?;
        let far = BEFORE * front;
        Some(Front {
            at: [self.foot[0] + x * far, low[1], self.foot[2] + z * far],
            into: [-x * front, -z * front],
            wide: self.wide,
        })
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
    let wide = 3 - up - thin;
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
        wide: length(across[wide]) / 2.0,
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
            let flat = flat(b.top, c.foot);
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
    fn a_climb_is_got_on_from_in_front_of_its_middle() {
        // 1.1 m wide, its middle at x 10 and z 5.1, its faces along z.
        let c = climb(
            [-0.57, 0.0, 0.0],
            [0.57, 6.5, 0.2],
            &placed([10.0, 2.0, 5.0], [0.0; 3]),
        )
        .unwrap();
        let near = |a: [f32; 3], b: [f32; 3]| length(sub(a, b)) < 1e-3;
        let at = |x: f32, y: f32, out: f32| [x, y, 5.1 + out];
        let over = at(10.0, 8.5, 0.0);
        for side in [-1.0, 1.0] {
            let front = c.front(at(10.4, 1.8, side * 0.6), over).unwrap();
            assert!(near(front.at, at(10.0, 1.8, side * BEFORE)), "{front:?}");
            for from in [1.5, BEFORE, -2.0] {
                let ahead = front.ahead(at(10.3, 1.8, side * from));
                assert!(near(ahead, at(10.3, 1.8, -side * BEFORE)), "{ahead:?}");
            }
            assert!((front.wide - 0.57).abs() < 1e-3, "{front:?}");
            assert!((front.aside([10.75, 1.8, 7.0]) - 0.75).abs() < 1e-3);
            // Half a metre wide each way: from 0.4 m aside a push meets it
            // only when it goes straight, and never from behind.
            let slim = Front { wide: 0.5, ..front };
            let from = at(10.4, 1.8, side * BEFORE);
            assert!(slim.meets(from, 0.0) && !slim.meets(from, 0.4));
            assert!(slim.meets(at(10.1, 1.8, side * BEFORE), 0.4));
            assert!(!slim.meets(at(10.0, 1.8, -side * 1.0), 0.0));
            assert!((front.aside([9.5, 1.8, 3.0]) - 0.5).abs() < 1e-3);
            // The ledge says it, wherever the floor at its foot is.
            let ledge = at(10.0, 8.5, -side * 1.2);
            for low in [0.0, side * 0.6, side * -0.13] {
                assert_eq!(c.front(at(10.0, 1.8, low), ledge), Some(front));
            }
        }
        assert_eq!(c.front(at(10.4, 1.8, 0.0), over), None, "straight under it");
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
        assert!((c.wide - 1.6).abs() < 1e-3);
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
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = std::path::Path::new(zootr_game::game::DEV_DUMP);
        let level =
            crate::nav::Level::of(&romfs, game, zootr_game::known::map::FOREST_TEMPLE).unwrap();
        let hash = oot_api::Placement::ForestTempleWellLadder.hash();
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
