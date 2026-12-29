//! Where a climb's ends are: on floor Link walks off, in the zone beside it.

use zootr_logic::rules::rooms::Via;
use zootr_logic::shape::{Rings, encloses};

use super::{LEVEL, Place};
use crate::map::room_links::Crossing;
use crate::nav::graph::{Cross, Graph, Via as By};

/// How far past its outline a climb's end is still a zone's, in m.
const LIP: f32 = 2.0;

/// Whether Link walks off face `f` of `graph` onto another.
fn walks_on(graph: &Graph, f: usize) -> bool {
    graph.arcs[f].iter().any(|arc| {
        let walk = matches!(
            arc.cross,
            Cross::Edge(_) | Cross::Link { via: By::Walk, .. }
        );
        walk && !graph.squeezed(graph.centers[f], graph.centers[arc.to])
    })
}

/// Moves each end of a climb among `found` that's on a sliver, collision
/// floor (face `first` on) he can't walk off, to the nearest floor level with
/// it that he can, no further than [`LIP`] off. A ledge's floor runs on into
/// the vines hung on it, as it does on the Deku Tree's third floor.
pub(super) fn off_slivers(graph: &Graph, first: usize, found: &mut [Crossing]) {
    let real = |f: usize| f < first || walks_on(graph, f);
    let moved = |f: usize, at: [f32; 3]| {
        if real(f) {
            return None;
        }
        let level = |q: [f32; 3]| (q[1] - at[1]).abs() <= LEVEL;
        graph.nearest(at, LIP, |g, q| level(q) && real(g) && !graph.walled(at, q))
    };
    for c in (found.iter_mut()).filter(|c| c.via == Via::Climb && c.by.is_some()) {
        if let Some(s) = moved(c.from, c.leave) {
            (c.from, c.leave) = (s.face, s.at);
        }
        if let Some(s) = moved(c.to, c.land) {
            (c.to, c.land) = (s.face, s.at);
        }
    }
}

/// Gives each end of a climb among `found` that's in no place the nearest
/// one level with it, no further than [`LIP`] off: outlines stop short of the
/// lip a ladder or ivy ends on.
pub(super) fn lips(places: &[Place], found: &[Crossing], of: &mut [Option<usize>]) {
    let climbs = (found.iter()).filter(|c| c.via == Via::Climb && c.by.is_some());
    for (f, [x, y, z]) in climbs.flat_map(|c| [(c.from, c.leave), (c.to, c.land)]) {
        if of[f].is_some() {
            continue;
        }
        let off = |p: &Place| {
            let at = nearest_on(&p.zone.0, [x, z])?;
            let level = (p.zone.1.middle(at) - y).abs() <= LEVEL;
            let off = (at[0] - x).hypot(at[1] - z);
            (level && off <= LIP).then_some(off)
        };
        of[f] = (places.iter().enumerate())
            .filter_map(|(i, p)| Some((off(p)?, i)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i);
    }
}

/// The spot of `rings`' edges nearest `p`, or `p` itself inside them.
fn nearest_on(rings: &Rings, p: [f32; 2]) -> Option<[f32; 2]> {
    if encloses(rings, p) {
        return Some(p);
    }
    let edges = (rings.iter()).flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)));
    let on = edges.map(|(a, b)| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = (d[0] * d[0] + d[1] * d[1]).max(f32::EPSILON);
        let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long).clamp(0.0, 1.0);
        [a[0] + d[0] * t, a[1] + d[1] * t]
    });
    let far = |q: &[f32; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
    on.min_by(|a, b| far(a).total_cmp(&far(b)))
}

#[cfg(test)]
mod tests {
    use super::super::asks::tests::over;
    use super::super::tests::zone;
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::step_up;

    /// The ivy by Zora's River's grotto ends on a lip a metre past the zone on
    /// top.
    #[test]
    fn a_climbs_end_just_past_a_zone_is_the_zones() {
        let places = [
            zone([-4.0, 0.0, 0.0, 4.0], 6.5),
            zone([0.5, 0.0, 9.0, 4.0], 3.0),
        ];
        let climb = |x: f32| Crossing {
            leave: [2.0, 3.0, 2.0],
            land: [x, 6.0, 2.0],
            by: Some(1),
            ..over(0, 1, Via::Climb, 0.0, 0.0)
        };
        let ends = |c: Crossing| {
            let mut of = [None; 2];
            lips(&places, &[c], &mut of);
            of
        };
        assert_eq!(ends(climb(1.0)), [Some(1), Some(0)]);
        assert_eq!(ends(climb(2.5)), [Some(1), None], "too far off");
        let ledge = Crossing {
            by: None,
            ..climb(1.0)
        };
        assert_eq!(ends(ledge), [None, None]);
    }

    /// The vine to the Deku Tree's third floor ends on a scrap of floor inside
    /// the vine.
    #[test]
    fn a_climb_ends_on_floor_he_walks_off() {
        let floors = mesh(&[
            quad(0.0, 0.0, 4.0, 4.0, 0.0),
            quad(5.0, 0.0, 5.4, 4.0, 10.0),
            quad(6.0, 0.0, 8.0, 4.0, 10.0),
            quad(8.0, 0.0, 10.0, 4.0, 10.0),
        ]);
        let graph = Graph::build(&floors, &[], step_up());
        let ends = |first: usize| {
            let mut up = [Crossing {
                leave: [4.0, 0.0, 2.0],
                land: [5.2, 10.0, 2.0],
                by: Some(1),
                ..over(0, 1, Via::Climb, 0.0, 0.0)
            }];
            off_slivers(&graph, first, &mut up);
            (up[0].from, up[0].to, up[0].land)
        };
        assert_eq!(ends(1), (0, 2, [6.0, 10.0, 2.0]));
        assert_eq!(ends(9), (0, 1, [5.2, 10.0, 2.0]), "the navmesh's own");
    }
}
