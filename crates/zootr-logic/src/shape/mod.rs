//! What a placed actor stands as in the world: its shape, which `zootr-raw`
//! reads from its pack, placed with its pose as a footprint on the floor
//! that a route keeps clear of. No Havok mesh is read.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::Hash;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlMap, Fields};
use ounce_romfs::{ActorPack, Romfs};
pub use zootr_raw::form::*;
pub use zootr_raw::physics::*;
pub use zootr_raw::pose::{place, rotation};
pub use zootr_raw::shape::*;

use crate::known::{Name, actor, field};
use crate::placed::Placement;
use crate::world::Era;

mod corners;

pub use corners::{Corners, Heights, fits, nearest};

const EXTENSION: &Name = field::EXTENSION_PATH;
/// What an elastic body's controller extension file is named for.
const ELASTIC: &str = "ElasticBody";

/// `key`'s value in `map`, loaded by `load` the first time it's asked
/// for.
pub fn cached<K: Eq + Hash, V>(
    map: &mut HashMap<K, V>,
    key: K,
    load: impl FnOnce() -> Result<V>,
) -> Result<&V> {
    Ok(match map.entry(key) {
        Entry::Occupied(e) => e.into_mut(),
        Entry::Vacant(e) => e.insert(load()?),
    })
}

/// One of Link's numbers at his age, from his game params, like his
/// height or his body's radius.
pub fn link_param(romfs: &Romfs, era: Era, key: &Name) -> Result<f32> {
    // The child's params are named for his actor, the adult's plain.
    let (who, param) = match era {
        Era::Child => (actor::PLAYER_CHILD, actor::PLAYER_CHILD.get()),
        Era::Adult => (actor::PLAYER_ADULT, "Player"),
    };
    let pack = ActorPack::load(romfs, who.get())?;
    let path = format!("Player/PlayerGameParam/{param}.game__player__PlayerGameParam.gyml");
    let params = pack.resolve(&path)?.with_context(|| format!("no {path}"))?;
    let key = key.get();
    let found = params.iter().find_map(|(_, v)| match v {
        Byml::Map(m) => m.get(key).cloned(),
        _ => None,
    });
    match params.get(key).cloned().or(found) {
        Some(Byml::Float(h)) => Ok(h),
        other => anyhow::bail!("{path}: {key} is {other:?}"),
    }
}

/// A part placed in the world: its footprint on the floor, a convex ring
/// of (x, z) counterclockwise seen from above, and the heights it spans.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Solid {
    pub name: String,
    pub hash: Option<u64>,
    pub ring: Vec<[f32; 2]>,
    pub low: f32,
    pub high: f32,
}

impl Solid {
    /// What spans `corners` of the placement `placed`.
    fn from_corners(placed: &Placement, corners: &[[f32; 3]]) -> Self {
        let heights = corners.iter().map(|c| c[1]);
        Solid {
            name: placed.name.clone(),
            hash: placed.hash,
            ring: hull(corners.iter().map(|c| [c[0], c[2]]).collect()),
            low: heights.clone().fold(f32::MAX, f32::min),
            high: heights.fold(f32::MIN, f32::max),
        }
    }

    /// Whether (x, z) lies inside its footprint, its edge included.
    pub fn holds(&self, p: [f32; 2]) -> bool {
        inside(&self.ring, p)
    }

    /// Whether a circle `radius` round `p` overlaps its footprint: `p`
    /// inside it, or within `radius` of an edge.
    pub fn touches(&self, p: [f32; 2], radius: f32) -> bool {
        let ring = &self.ring;
        let near = |a: [f32; 2], b: [f32; 2]| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let len = d[0] * d[0] + d[1] * d[1];
            let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len.max(f32::EPSILON);
            let t = t.clamp(0.0, 1.0);
            (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t) <= radius
        };
        self.holds(p) || (0..ring.len()).any(|i| near(ring[i], ring[(i + 1) % ring.len()]))
    }

    /// The share of the way from `a` to `b` (each x, z) over its
    /// footprint, as the part from `t0` to `t1`: the line clipped by each
    /// edge of its convex ring in turn. `None` when it misses.
    pub fn over(&self, a: [f32; 2], b: [f32; 2]) -> Option<(f32, f32)> {
        let ring = &self.ring;
        if ring.len() < 3 {
            return None;
        }
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for i in 0..ring.len() {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            let (fa, fb) = (turn(p, q, a), turn(p, q, b));
            match (fa < 0.0, fb < 0.0) {
                (true, true) => return None,
                (true, false) => t0 = t0.max(fa / (fa - fb)),
                (false, true) => t1 = t1.min(fa / (fa - fb)),
                (false, false) => {}
            }
        }
        (t0 <= t1).then_some((t0, t1))
    }
}

/// Whether `p` lies inside the convex counterclockwise `ring`, its edge
/// included.
pub fn inside(ring: &[[f32; 2]], p: [f32; 2]) -> bool {
    ring.len() >= 3 && (0..ring.len()).all(|i| turn(ring[i], ring[(i + 1) % ring.len()], p) >= 0.0)
}

/// An outline: a ring round each stretch of it, and one round each hole.
pub type Rings = Vec<Vec<[f32; 2]>>;

/// Where the line at height `z` crosses `rings`, left to right: inside
/// from the first to the second, and so on by twos.
pub fn crossings(rings: &Rings, z: f32) -> Vec<f32> {
    let mut xs: Vec<f32> = (rings.iter())
        .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
        .filter(|(a, b)| (a[1] > z) != (b[1] > z))
        .map(|(a, b)| a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
        .collect();
    xs.sort_by(f32::total_cmp);
    xs
}

/// Whether `p` lies inside `rings`, any simple rings, convex or not: in
/// one and not in a hole of it.
pub fn encloses(rings: &Rings, p: [f32; 2]) -> bool {
    let left = crossings(rings, p[1]).into_iter().filter(|x| *x <= p[0]);
    left.count() % 2 == 1
}

/// `p`, or where it's outside `rings` the point of their border nearest it.
pub fn nearest_in(rings: &Rings, p: [f32; 2]) -> [f32; 2] {
    match encloses(rings, p) {
        true => p,
        false => on_border(rings, p).unwrap_or(p),
    }
}

/// The point of `rings`' border nearest `p`, in or out of them.
pub fn on_border(rings: &Rings, p: [f32; 2]) -> Option<[f32; 2]> {
    let far = |q: &[f32; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
    (rings.iter())
        .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
        .map(|(a, b)| {
            let [dx, dz] = [b[0] - a[0], b[1] - a[1]];
            let long = dx * dx + dz * dz;
            let along = (p[0] - a[0]) * dx + (p[1] - a[1]) * dz;
            let t = if long > 0.0 { along / long } else { 0.0 }.clamp(0.0, 1.0);
            [a[0] + t * dx, a[1] + t * dz]
        })
        .min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// The floor `ring` encloses, in m².
pub fn area(ring: &[[f32; 2]]) -> f32 {
    let next = ring.iter().cycle().skip(1);
    let twice: f32 = (ring.iter().zip(next))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum();
    twice.abs() / 2.0
}

/// A point well inside `rings`: the middle of the biggest of the bands
/// their corners' heights cut them in.
pub fn a_point_in(rings: &Rings) -> Option<[f32; 2]> {
    let mut heights: Vec<f32> = rings.iter().flatten().map(|p| p[1]).collect();
    heights.sort_by(f32::total_cmp);
    heights.dedup();
    let bands = heights.windows(2).flat_map(|h| {
        let z = (h[0] + h[1]) / 2.0;
        let band = |[a, b]: &[f32; 2]| ((b - a) * (h[1] - h[0]), [(a + b) / 2.0, z]);
        let xs = crossings(rings, z);
        xs.as_chunks::<2>().0.iter().map(band).collect::<Vec<_>>()
    });
    (bands.filter(|(size, _)| *size > 0.0))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, at)| at)
}

/// Every primitive in `actor`'s shape files a hookshot's tip sticks in
/// (a convex hull as the box round it):
/// all its pack's shapes, not just its main body's, since Pierre's own
/// body stands beside the physics he shares with other scarecrows. Empty
/// with no pack, or none that sticks.
pub fn hook_faces(romfs: &Romfs, actor: &str) -> Result<Vec<Face>> {
    let mut out = vec![];
    for shape in shape_files(romfs, actor)? {
        for kind in [
            BOX,
            POLYTOPE,
            field::SPHERE.get(),
            field::CAPSULE.get(),
            field::CYLINDER.get(),
        ] {
            out.extend(maps(&shape, kind).filter_map(|prim| face(kind, prim)));
        }
    }
    Ok(out)
}

/// A primitive of kind `kind` as a [`Face`], when it sticks.
fn face(kind: &str, prim: &BymlMap) -> Option<Face> {
    let sticks = preset_names(prim).any(|m| m == field::WALL_STICK_HOOKSHOT.get());
    if !sticks {
        return None;
    }
    shaped(kind, prim)
}

/// How near two corners of a footprint are to be one, in m.
const SAME: f32 = 0.01;
/// How little a footprint's corner may turn and still be one: twice the
/// area it adds, in square m.
const STRAIGHT: f32 = 1e-4;

/// Twice the signed area of a, b, c: positive when they turn
/// counterclockwise.
pub fn turn(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// The convex hull of `points`, counterclockwise, with no two corners
/// `SAME` and none `STRAIGHT`.
pub fn hull(points: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    let mut points = points
        .into_iter()
        .fold(vec![], |mut kept: Vec<[f32; 2]>, p| {
            if kept
                .iter()
                .all(|q| (p[0] - q[0]).hypot(p[1] - q[1]) >= SAME)
            {
                kept.push(p);
            }
            kept
        });
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    if points.len() < 3 {
        return points;
    }
    // Andrew's monotone chain: the lower side left to right, then the
    // upper side back.
    let mut ring: Vec<[f32; 2]> = vec![];
    let backward: Vec<[f32; 2]> = points.iter().rev().copied().collect();
    for side in [&points, &backward] {
        let start = ring.len();
        for &p in side {
            while ring.len() >= start + 2
                && turn(ring[ring.len() - 2], ring[ring.len() - 1], p) <= STRAIGHT
            {
                ring.pop();
            }
            ring.push(p);
        }
        ring.pop();
    }
    ring
}

/// `part` of the placement `placed`, in the world.
pub fn solid(part: &Part, placed: &Placement) -> Solid {
    let corners = (0..8).map(|i| {
        let pick = |axis: usize| match i >> axis & 1 {
            0 => part.min[axis],
            _ => part.max[axis],
        };
        place([pick(0), pick(1), pick(2)], &placed.pose)
    });
    let corners: Vec<[f32; 3]> = corners.collect();
    Solid::from_corners(placed, &corners)
}

/// `part` placed in the world as tight as its shape file says: a
/// polytope's corners' footprint, else its bounds' ([`solid`]).
pub fn tight(part: &Part, placed: &Placement) -> Solid {
    if part.points.is_empty() {
        return solid(part, placed);
    }
    let corners: Vec<[f32; 3]> = part
        .points
        .iter()
        .map(|&p| place(p, &placed.pose))
        .collect();
    Solid::from_corners(placed, &corners)
}

/// The placements of `placed` Link pushes through: an actor whose physics
/// is an elastic body, like Jabu-Jabu's flesh gates. The navmesh is cut
/// under them, so the graph links them as doors.
pub fn soft(romfs: &Romfs, placed: &[Placement]) -> Result<Vec<Placement>> {
    let mut elastic: HashMap<&str, bool> = HashMap::new();
    let mut out = vec![];
    for p in placed {
        let soft = cached(&mut elastic, &p.name, || {
            Ok(physics_of(romfs, &p.name)?.is_some_and(|ph| {
                ph.set
                    .text(EXTENSION)
                    .is_some_and(|path| path.contains(ELASTIC))
            }))
        })?;
        if *soft {
            out.push(p.clone());
        }
    }
    Ok(out)
}

/// Every collision part of `placed`, mesh-cutting or not: what a path
/// through it meets.
pub fn parts_of(romfs: &Romfs, placed: &Placement) -> Result<Vec<Solid>> {
    Ok((shape_of(romfs, &placed.name)?.into_iter())
        .flat_map(|shape| shape.parts)
        .map(|part| solid(&part, placed))
        .collect())
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::known::actor;
    use crate::placed::Pose;

    /// An L-shaped ring holds its arm and its corner, not the notch
    /// between them, and offers a point inside it.
    #[test]
    fn a_ring_that_isnt_convex_holds_its_arms_alone() {
        let l = vec![vec![
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 1.0],
            [1.0, 1.0],
            [1.0, 4.0],
            [0.0, 4.0],
        ]];
        assert!(encloses(&l, [3.0, 0.5]) && encloses(&l, [0.5, 3.0]));
        assert!(!encloses(&l, [3.0, 3.0]) && !encloses(&l, [5.0, 0.5]));
        assert!(a_point_in(&l).is_some_and(|p| encloses(&l, p)));
        assert_eq!(a_point_in(&vec![l[0][..2].to_vec()]), None);
    }

    /// A square with a hole holds what's round the hole and not what's in
    /// it, and an island in the hole again.
    #[test]
    fn a_hole_is_outside_and_an_island_in_it_inside() {
        let square = |low: f32, high: f32| vec![[low, low], [high, low], [high, high], [low, high]];
        let rings = vec![square(0.0, 10.0), square(2.0, 8.0), square(4.0, 6.0)];
        assert!(encloses(&rings, [1.0, 5.0]) && encloses(&rings, [5.0, 5.0]));
        assert!(!encloses(&rings, [3.0, 5.0]) && !encloses(&rings, [11.0, 5.0]));
        let at = a_point_in(&rings[..2].to_vec()).unwrap();
        assert!(encloses(&rings[..2].to_vec(), at), "{at:?} is in the hole");
    }

    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3
    }

    fn placed(at: [f32; 3], rotate: [f32; 3], scale: [f32; 3]) -> Placement {
        Placement {
            name: "FakeCrate".into(),
            hash: Some(1),
            label: None,
            pose: Pose { at, rotate, scale },
            presence: None,
        }
    }

    #[test]
    fn a_hull_keeps_the_outer_corners_counterclockwise() {
        let ring = hull(vec![
            [0.0, 0.0],
            [2.0, 0.0],
            [1.0, 0.5],
            [2.0, 1.0],
            [0.0, 1.0],
            [2.004, 1.0],
            [1.0, 0.0],
        ]);
        assert_eq!(ring.len(), 4, "{ring:?}");
        for i in 0..4 {
            assert!(turn(ring[i], ring[(i + 1) % 4], ring[(i + 2) % 4]) > 0.0);
        }
        assert!(inside(&ring, [1.0, 0.5]) && !inside(&ring, [2.5, 0.5]));
    }

    #[test]
    fn a_part_is_scaled_turned_and_moved_into_the_world() {
        // A box 2 m along its x and 1 m along its z, 1 m tall, doubled
        // across its x, turned a quarter about y: its x lies along -z.
        let part = Part {
            kind: "Box".into(),
            min: [-1.0, 0.0, -0.5],
            max: [1.0, 1.0, 0.5],
            points: vec![],
        };
        let s = solid(
            &part,
            &placed([10.0, 5.0, 20.0], [0.0, FRAC_PI_2, 0.0], [2.0, 1.0, 1.0]),
        );
        assert_eq!(s.ring.len(), 4, "{:?}", s.ring);
        for corner in [[9.5, 18.0], [10.5, 18.0], [10.5, 22.0], [9.5, 22.0]] {
            assert!(
                s.ring.iter().any(|&c| near(c, corner)),
                "{corner:?} {:?}",
                s.ring
            );
        }
        assert!((s.low - 5.0).abs() < 1e-4 && (s.high - 6.0).abs() < 1e-4);
        assert!(s.holds([10.0, 21.5]) && !s.holds([11.0, 20.0]));
    }

    /// A small chest's body: one polytope, 0.73 by 0.57 m and 0.38 m tall,
    /// standing on its origin, and its pack cuts the mesh round it.
    #[test]
    fn a_chest_reads_to_the_bounds_of_its_body() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let shape = shape_of(&romfs, actor::OBJ_T_BOX_A_01).unwrap().unwrap();
        assert!(shape.cuts_mesh);
        let [part] = &shape.parts[..] else {
            panic!("{shape:?}");
        };
        assert_eq!(part.kind, "Polytope");
        let want = ([-0.364, 0.0, -0.283], [0.364, 0.378, 0.283]);
        for i in 0..3 {
            assert!((part.min[i] - want.0[i]).abs() < 1e-3, "{part:?}");
            assert!((part.max[i] - want.1[i]).abs() < 1e-3, "{part:?}");
        }
    }
}
