//! Grottos: holes under a cover (storm grass, a bomb rock) that drop Link
//! to the grotto's floor beneath, in the same map. An entrance marker
//! stands in each hole's mouth; the cover is an obstacle on the way down.

use crate::known::actor;
use crate::nav::graph::{Graph, Hop};
use crate::warp::Placement;

/// How far round a grotto's mouth the floor Link falls in from is looked
/// for, and how far under the mouth that floor may lie, in m.
const RIM: f32 = 3.0;
const RIM_BELOW: f32 = 1.0;
/// How far under the mouth the grotto's floor may lie, in m: Kokiri
/// Forest's is 17.5 m down.
const DEPTH: f32 = 40.0;

/// Each grotto's way in: from the floor round its mouth down to the floor
/// straight under it, on faces `keep` allows.
pub(super) fn holes(graph: &Graph, placed: &[Placement], keep: impl Fn(usize) -> bool) -> Vec<Hop> {
    let mouths =
        (placed.iter()).filter(|p| p.name == **actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE);
    mouths
        .filter_map(|p| {
            let at = p.pose.at;
            let high = |f: usize| keep(f) && graph.centers[f][1] >= at[1] - RIM_BELOW;
            let rim = graph.nearest_floor(at, RIM, high)?;
            let under = [at[0], at[1] - RIM_BELOW, at[2]];
            let land = graph.floor_under(under, DEPTH, &keep)?;
            (land.face != rim.face).then_some(Hop {
                from: rim.face,
                to: land.face,
                leave: rim.at,
                land: land.at,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, placed, quad};
    use crate::nav::graph::step_up;

    /// Kokiri Forest's storm grotto: its mouth on the forest floor, the
    /// grotto 17.5 m under it.
    #[test]
    fn a_grotto_mouth_drops_to_the_floor_under_it() {
        let m = mesh(&[
            quad(0.0, 0.0, 4.0, 4.0, 10.0),
            quad(3.0, 0.0, 8.0, 4.0, -7.5),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let mouth = placed(
            actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE.get(),
            Some(1),
            [5.0, 10.0, 2.0],
        );
        let hops = holes(&g, std::slice::from_ref(&mouth), |_| true);
        assert_eq!(hops.len(), 1);
        assert_eq!((hops[0].from, hops[0].to), (0, 1));
        assert_eq!(hops[0].land[1], -7.5);
        assert!(
            holes(&g, &[mouth], |f| f == 0).is_empty(),
            "no floor under it"
        );
        let other = placed("Obj_FakeRock", Some(2), [5.0, 10.0, 2.0]);
        assert!(holes(&g, &[other], |_| true).is_empty(), "no mouth");
    }
}
