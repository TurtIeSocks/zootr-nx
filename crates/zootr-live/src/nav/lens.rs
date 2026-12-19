//! Lens holes: floor the Lens of Truth shows isn't there. The game marks
//! each of its lens floors with an effect marker standing on it, named for
//! the Lens and the floor. Over a lens object that disappears (its pack's
//! controller says so) the marker shows a hole drawn as floor: Link falls
//! through it with no Lens, as he did at the Bottom of the Well's X
//! (2026-11-28). The navmesh lays faces over some of them and leaves others
//! out, so each is no floor, as lava is ([`super::lava`]). Over one that
//! appears instead, the floor is real and only hidden, so it stays. One
//! that disappears with no marker on it is a wall Link walks through, as
//! at the Bottom of the Well's entrance.

use anyhow::Result;
use ounce_formats::{ActorPack, Romfs};
use zootr::known::flag;

use super::water::{Bounds, Water};
use crate::warp::Placement;

/// A lens floor's marker carries both words in its name.
const MARK: [&str; 2] = ["GlassOfTruth", "Floor"];
/// The controller a lens object that disappears under the Lens holds.
const DISAPPEARS: &str = "GlassTruthDisappearObj";
/// How far over or under a lens object's top its marker may stand, in m.
const NEAR: f32 = 0.5;
/// The longest edge a face a hole crosses keeps, in m.
pub const FINE: f32 = 0.5;

/// What the lens objects that disappear among `placed` draw and isn't
/// there.
#[derive(Debug, Default)]
pub struct Fakes {
    /// Under a floor marker, each one's shape's box as a plane at its top.
    pub holes: Vec<Water>,
    /// With no marker on it: walls Link walks through, each its shape's
    /// box widened by [`BESIDE`].
    pub walls: Vec<Water>,
}

/// The [`Fakes`] among `placed`.
pub fn fakes(romfs: &Romfs, placed: &[Placement]) -> Result<Fakes> {
    fakes_by(placed, |gyaml| bounds(romfs, gyaml))
}

/// Whether a face with `corners` reaches over one of `holes`: their
/// boxes overlap in x, z, and it stands at the hole's height.
pub fn crosses(holes: &[Water], corners: &[[f32; 3]]) -> bool {
    let axis = |i: usize| span(corners.iter().map(|c| c[i]));
    let (x, y, z) = (axis(0), axis(1), axis(2));
    holes.iter().any(|h| {
        let hx = span(h.corners.iter().map(|c| c[0]));
        let hz = span(h.corners.iter().map(|c| c[1]));
        let hy = (h.surface - NEAR, h.surface + NEAR);
        meet(x, hx) && meet(z, hz) && meet(y, hy)
    })
}

/// How far from a fake wall's box a gap still counts as at it: the
/// Bottom of the Well's entrance has its navmesh's gap just beside its
/// wall's box.
const BESIDE: f32 = 0.5;

/// Whether `p` is at one of `walls`: in its widened box, at its height.
pub fn beside(walls: &[Water], p: [f32; 3]) -> bool {
    walls.iter().any(|w| w.holds(p))
}

/// Whether the line from `a` to `b` passes [`beside`] one of `walls`,
/// tried every quarter metre: a gap's ends can lie well clear of the
/// wall it crosses.
pub fn across(walls: &[Water], a: [f32; 3], b: [f32; 3]) -> bool {
    let steps = (super::graph::dist(a, b) / 0.25).ceil().max(1.0) as usize;
    (0..=steps).any(|i| {
        let t = i as f32 / steps as f32;
        beside(walls, std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t))
    })
}

/// Whether `p` stands on one of `holes`.
pub fn over(holes: &[Water], p: [f32; 3]) -> bool {
    holes.iter().any(|h| on(h, p))
}

/// How far from a lens hole's box floor still lies beside it, in m: a
/// Link who doesn't know where the holes are needs the Lens to walk it
/// (the maintainer, 2026-12-19).
pub const PIT: f32 = 1.0;

/// Whether floor at `p` lies beside one of `holes` ([`hole_beside`]).
pub fn beside_hole(holes: &[Water], p: [f32; 3]) -> bool {
    hole_beside(holes, p).is_some()
}

/// Which of `holes` floor at `p` lies beside: within [`PIT`] of its box,
/// at its height.
pub fn hole_beside(holes: &[Water], p: [f32; 3]) -> Option<usize> {
    holes.iter().position(|h| {
        let level = (p[1] - h.surface).abs() <= NEAR;
        level && (h.covers(p[0], p[2]) || off(&h.corners, [p[0], p[2]]) <= PIT)
    })
}

/// Whether a fall from `leave` to `land` goes down one of `holes`: its
/// way out, at `leave`'s height, passes over one.
pub fn down(holes: &[Water], leave: [f32; 3], land: [f32; 3]) -> bool {
    let steps = (super::graph::dist(leave, land) / 0.25).ceil().max(1.0) as usize;
    (0..=steps).any(|i| {
        let t = i as f32 / steps as f32;
        let at = |k: usize| leave[k] + (land[k] - leave[k]) * t;
        over(holes, [at(0), leave[1], at(2)])
    })
}

/// How far `p` lies from the nearest side of the box with `corners`.
fn off(corners: &[[f32; 2]; 4], p: [f32; 2]) -> f32 {
    let side = |a: [f32; 2], b: [f32; 2]| {
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let long = dx * dx + dz * dz;
        let t = match long > 0.0 {
            true => (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / long).clamp(0.0, 1.0),
            false => 0.0,
        };
        (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dz)
    };
    (0..4)
        .map(|i| side(corners[i], corners[(i + 1) % 4]))
        .fold(f32::INFINITY, f32::min)
}

/// Whether `p` stands on `hole`: over its box, within [`NEAR`] of its top.
fn on(hole: &Water, p: [f32; 3]) -> bool {
    hole.covers(p[0], p[2]) && (p[1] - hole.surface).abs() <= NEAR
}

/// The lowest and highest of `values`.
fn span(values: impl Iterator<Item = f32>) -> (f32, f32) {
    values.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    })
}

/// Whether two spans overlap, ends included.
fn meet(a: (f32, f32), b: (f32, f32)) -> bool {
    a.0 <= b.1 && b.0 <= a.1
}

/// [`fakes`], each lens object's box from `bounds`: `None` for one that
/// doesn't disappear or has no shape.
fn fakes_by(
    placed: &[Placement],
    mut bounds: impl FnMut(&str) -> Result<Option<Bounds>>,
) -> Result<Fakes> {
    let marks: Vec<[f32; 3]> = (placed.iter())
        .filter(|p| MARK.iter().all(|w| p.name.contains(w)))
        .map(|p| p.pose.at)
        .collect();
    let mut out = Fakes::default();
    for p in placed
        .iter()
        .filter(|p| p.name.contains(flag::GLASS_TRUTH.get()))
    {
        let Some(b) = bounds(&p.name)? else { continue };
        let plane = Water::of(p, b);
        if marks.iter().any(|&m| on(&plane, m)) {
            out.holes.push(plane);
        } else {
            let wide = |c: [f32; 3], by: f32| [c[0] + by, c[1], c[2] + by];
            out.walls
                .push(Water::of(p, (wide(b.0, -BESIDE), wide(b.1, BESIDE))));
        }
    }
    Ok(out)
}

/// The box of `gyaml`'s shape, all its parts, when its pack holds the
/// disappearing controller.
fn bounds(romfs: &Romfs, gyaml: &str) -> Result<Option<Bounds>> {
    let Some(shape) = zootr::shape::shape_of(romfs, gyaml)? else {
        return Ok(None);
    };
    let pack = ActorPack::load(romfs, gyaml)?;
    if !pack.files().iter().any(|f| f.contains(DISAPPEARS)) {
        return Ok(None);
    }
    let span = (shape.parts.iter()).fold(None, |s: Option<Bounds>, p| {
        Some(match s {
            None => (p.min, p.max),
            Some((lo, hi)) => (
                std::array::from_fn(|i| lo[i].min(p.min[i])),
                std::array::from_fn(|i| hi[i].max(p.max[i])),
            ),
        })
    });
    Ok(span)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::water::tests::placed;

    fn named(name: &str, at: [f32; 3]) -> Placement {
        Placement {
            name: name.into(),
            ..placed(at, 0.0, [1.0; 3])
        }
    }

    /// A 2 m plate whose top is at its placement.
    fn plate(_: &str) -> Result<Option<Bounds>> {
        Ok(Some(([-1.0, -0.1, -1.0], [1.0, 0.0, 1.0])))
    }

    #[test]
    fn a_lens_object_is_a_hole_under_a_floor_marker_and_else_a_wall() {
        let lens = format!("Obj_FakeWell_{}_A_01", flag::GLASS_TRUTH.get());
        let mark = format!("EftLoc_{}_{}_A_01", MARK[0], MARK[1]);
        let placed = [
            named(&lens, [0.0, 10.0, 0.0]),
            named(&mark, [0.3, 10.0, -0.2]),
            // A fake wall: no marker on it.
            named(&lens, [20.0, 10.0, 0.0]),
            // A marker a floor below another plate.
            named(&lens, [40.0, 10.0, 0.0]),
            named(&mark, [40.0, 6.0, 0.0]),
        ];
        let Fakes { holes, walls } = fakes_by(&placed, plate).unwrap();
        assert_eq!(holes.len(), 1, "{holes:?}");
        assert_eq!(walls.len(), 2, "{walls:?}");
        assert!(beside(&walls, [21.4, 10.0, 0.0]), "within its reach");
        assert!(!beside(&walls, [21.6, 10.0, 0.0]), "past it");
        assert!(beside(&walls, [40.0, 10.0, 0.0]));
        let (west, east) = ([18.0, 10.0, 0.0], [23.0, 10.0, 0.0]);
        assert!(across(&walls, west, east) && !beside(&walls, west) && !beside(&walls, east));
        assert!(!across(&walls, west, [18.0, 10.0, 5.0]));
        assert!(holes[0].covers(0.9, 0.9) && !holes[0].covers(1.1, 0.0));
        assert_eq!(holes[0].surface, 10.0);
        let face = |x: f32, y: f32| [[x, y, 0.0], [x + 3.0, y, 0.0], [x, y, 3.0]];
        assert!(crosses(&holes, &face(0.5, 10.0)), "over its edge");
        assert!(!crosses(&holes, &face(1.5, 10.0)), "beside it");
        assert!(!crosses(&holes, &face(0.5, 6.0)), "a floor below");
    }

    #[test]
    fn one_that_doesnt_disappear_is_no_hole_or_wall() {
        let lens = format!("Obj_FakeWell_{}_A_01", flag::GLASS_TRUTH.get());
        let mark = format!("EftLoc_{}_{}_A_01", MARK[0], MARK[1]);
        let placed = [
            named(&lens, [0.0, 10.0, 0.0]),
            named(&mark, [0.0, 10.0, 0.0]),
        ];
        let fakes = fakes_by(&placed, |_| Ok(None)).unwrap();
        assert!(fakes.holes.is_empty() && fakes.walls.is_empty());
    }
}
