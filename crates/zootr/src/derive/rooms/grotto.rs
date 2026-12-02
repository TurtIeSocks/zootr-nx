//! Grottos: holes under a cover (storm grass, a bomb rock) that drop Link
//! to the grotto's floor beneath, in the same map. An entrance marker
//! stands in each hole's mouth; the cover is an obstacle on the way down.
//! The grotto's own model stands over its floor, under the mouth.

use crate::known::actor;
use crate::nav::graph::{Graph, Hop};
use crate::warp::Placement;

/// How far round a grotto's mouth the floor Link falls in from is looked
/// for, and how far under the mouth that floor may lie, in m.
const RIM: f32 = 3.0;
const RIM_BELOW: f32 = 1.0;
/// How far under the mouth, or under the grotto's model, the grotto's
/// floor may lie, in m: Kokiri Forest's is 17.5 m under its mouth.
const DEPTH: f32 = 40.0;
/// The grotto models' names: one stands at its mouth's x and z, over
/// its floor. Death Mountain Trail's stand 49 and 61 m under their
/// mouths, past other floors under the trail.
const MODEL: &str = "Land_HidingHole_Base_";
/// How far from its mouth's x and z a grotto's model stands, in m.
const MODEL_OFF: f32 = 0.5;

/// Each grotto's way in: from the floor round its mouth down to the floor
/// straight under it, or under its model where one stands there, on faces
/// `keep` allows.
pub(super) fn holes(graph: &Graph, placed: &[Placement], keep: impl Fn(usize) -> bool) -> Vec<Hop> {
    let mouths =
        (placed.iter()).filter(|p| p.name == **actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE);
    mouths
        .filter_map(|p| {
            let at = p.pose.at;
            let high = |f: usize| keep(f) && graph.centers[f][1] >= at[1] - RIM_BELOW;
            let rim = graph.nearest_floor(at, RIM, high)?;
            let model = (placed.iter()).find(|m| {
                let off = (m.pose.at[0] - at[0]).hypot(m.pose.at[2] - at[2]);
                m.name.starts_with(MODEL) && off <= MODEL_OFF && m.pose.at[1] < at[1]
            });
            // A model's own floor (Hyrule Castle's) lies at it: the grotto's
            // is under that.
            let top = model.map_or(at[1], |m| m.pose.at[1]) - RIM_BELOW;
            let land = graph.floor_under([at[0], top, at[2]], DEPTH, &keep)?;
            // He falls in through the mouth, past its cover, wherever on
            // the rim he steps off.
            (land.face != rim.face).then_some(Hop {
                from: rim.face,
                to: land.face,
                leave: [at[0], rim.at[1], at[2]],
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

    /// Link falls in through the mouth, so past the cover over it, from
    /// whichever side of the rim he steps off: Zora's River's storm grotto
    /// for the child, whose rim lies off to one side of its cover.
    #[test]
    fn a_grotto_hole_falls_through_its_mouth() {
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
        let hops = holes(&g, &[mouth], |_| true);
        let [x, y, z] = hops[0].leave;
        assert_eq!((x, z), (5.0, 2.0));
        assert_eq!(y, 10.0, "at the rim's height");
    }

    /// Death Mountain Trail's grottos: a floor under the trail lies between
    /// the mouth and the grotto, whose model stands over its floor.
    #[test]
    fn a_grotto_lands_under_its_model_past_floors_above_it() {
        let m = mesh(&[
            quad(0.0, 0.0, 4.0, 4.0, 60.0),
            quad(3.0, 0.0, 8.0, 4.0, 37.0),
            quad(3.0, 0.0, 8.0, 4.0, 0.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let mouth = placed(
            actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE.get(),
            Some(1),
            [5.0, 60.0, 2.0],
        );
        let hops = holes(&g, std::slice::from_ref(&mouth), |_| true);
        assert_eq!(hops[0].land[1], 37.0, "without a model, the floor under it");
        let model = placed("Land_HidingHole_Base_FakeA", Some(2), [5.0, 12.0, 2.0]);
        let hops = holes(&g, &[mouth, model], |_| true);
        assert_eq!(hops.len(), 1);
        assert_eq!((hops[0].from, hops[0].to), (0, 2));
        assert_eq!(hops[0].land[1], 0.0);
    }

    /// Hyrule Castle's storm grotto: its model's own floor lies at the
    /// model, 5 m down the hole, and the grotto 15.5 m under that.
    #[test]
    fn a_grotto_lands_past_its_models_own_floor() {
        let m = mesh(&[
            quad(0.0, 0.0, 4.0, 4.0, 20.0),
            quad(3.0, 0.0, 8.0, 4.0, 15.0),
            quad(3.0, 0.0, 8.0, 4.0, 0.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let mouth = placed(
            actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE.get(),
            Some(1),
            [5.0, 20.0, 2.0],
        );
        let model = placed("Land_HidingHole_Base_FakeD", Some(2), [5.0, 15.0, 2.0]);
        let hops = holes(&g, &[mouth, model], |_| true);
        assert_eq!(hops[0].to, 2);
        assert_eq!(hops[0].land[1], 0.0);
    }
}
