//! Grottos: holes under a cover (storm grass, a bomb rock) that drop Link
//! to the grotto's floor beneath, in the same map. An entrance marker
//! stands in each hole's mouth; the cover is an obstacle on the way down.
//! The grotto's own model stands over its floor, under the mouth.

use std::collections::BTreeSet;

use crate::known::actor;
use crate::nav::graph::{Graph, Hop};
use crate::rules::quote;
use crate::rules::rooms::{Point, UNDER};
use crate::warp::Placement;

use super::confirmed::split;
use super::render::Traced;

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

/// A grotto under a mouth: the entrance marker's spot and the node Link
/// lands on through it.
pub(in crate::derive) struct Found {
    pub mouth: [f32; 3],
    pub land: u32,
}

/// Each grotto's way in: from the floor round its mouth down to the floor
/// straight under it, or under its model where one stands there, on faces
/// `keep` allows.
pub(super) fn holes(graph: &Graph, placed: &[Placement], keep: impl Fn(usize) -> bool) -> Vec<Hop> {
    mouths(graph, placed, keep)
        .into_iter()
        .map(|(_, h)| h)
        .collect()
}

/// Each grotto under a mouth in `placed`, by the node `room` gives the
/// floor Link lands on, and each named gossip stone by its floor's node:
/// into `traced`.
pub(super) fn trace(
    graph: &Graph,
    placed: &[Placement],
    room: &[Option<u32>],
    traced: &mut Traced,
) {
    for (mouth, hop) in mouths(graph, placed, |f| room[f].is_some()) {
        if let Some(land) = room[hop.to] {
            let mouth = mouth.pose.at;
            traced.grottos.push(Found { mouth, land });
        }
    }
    let stones = (placed.iter()).filter(|p| p.name == **actor::OBJ_GOSSIP_STONE_A_01);
    for p in stones {
        let node = graph.locate(p.pose.at).and_then(|s| room[s.face]);
        if let (Some(name), Some(n)) = (&p.label, node) {
            traced.stones.push((zootr::known::hash(name), n));
        }
    }
}

/// The parts of `grotto`: the one Link lands in, then each part of its
/// room linked to one already in, by `links` between nodes, whose spot
/// (`at`) lies more than [`UNDER`] under the mouth. A grotto split by a
/// jump stays one, and the way back up never adds the surface.
pub(in crate::derive) fn parts(
    grotto: &Found,
    links: impl Iterator<Item = (u32, u32)>,
    at: impl Fn(u32) -> Option<[f32; 3]>,
) -> BTreeSet<u32> {
    let under = |n: u32| {
        split(n).0 == split(grotto.land).0 && at(n).is_some_and(|p| p[1] < grotto.mouth[1] - UNDER)
    };
    let links: Vec<(u32, u32)> = links.collect();
    let (mut out, mut todo) = (BTreeSet::from([grotto.land]), vec![grotto.land]);
    while let Some(n) = todo.pop() {
        for &(a, b) in &links {
            let next = match (a == n, b == n) {
                (true, _) => b,
                (_, true) => a,
                _ => continue,
            };
            if under(next) && out.insert(next) {
                todo.push(next);
            }
        }
    }
    out
}

/// Each of `things` (a key and the node it's in) in each grotto of
/// `parts` holding its node.
fn share<K: Ord + Clone>(
    parts: &[BTreeSet<u32>],
    things: impl Iterator<Item = (K, u32)>,
) -> Vec<BTreeSet<K>> {
    let mut out = vec![BTreeSet::new(); parts.len()];
    for (k, n) in things {
        for i in (0..parts.len()).filter(|&i| parts[i].contains(&n)) {
            out[i].insert(k.clone());
        }
    }
    out
}

/// The fields of each grotto table in room `room`: its mouth, its parts
/// (its landing first, which the map names it by), and its checks and
/// stones.
pub(super) fn tables(room: u32, traced: &Traced) -> Vec<Vec<(&'static str, String)>> {
    let grottos: Vec<&Found> = (traced.grottos.iter())
        .filter(|g| split(g.land).0 == room)
        .collect();
    let parts: Vec<BTreeSet<u32>> = (grottos.iter())
        .map(|g| {
            let links = traced.seen.keys().map(|&(a, b, _)| (a, b));
            parts(g, links, |n| traced.parts.get(&n).map(|p| p.0.0))
        })
        .collect();
    let checks = (traced.checks.iter()).flat_map(|(&n, cs)| cs.iter().map(move |c| (c.hash, n)));
    let checks = share(&parts, checks);
    let stones = share(&parts, traced.stones.iter().copied());
    let list = |items: Vec<String>| format!("[{}]", items.join(", "));
    (grottos
        .iter()
        .zip(&parts)
        .zip(checks.into_iter().zip(stones)))
    .map(|((g, parts), (checks, stones))| {
        let rest = parts.iter().filter(|&&n| n != g.land);
        let keys = (std::iter::once(&g.land).chain(rest))
            .map(|&n| quote(&split(n).1.to_string()))
            .collect();
        vec![
            ("mouth", quote(&Point(g.mouth).to_string())),
            ("parts", list(keys)),
            ("checks", list(checks.iter().map(u64::to_string).collect())),
            ("stones", list(stones.iter().map(u64::to_string).collect())),
        ]
    })
    .collect()
}

/// [`holes`], each with its mouth's marker.
pub(crate) fn mouths<'p>(
    graph: &Graph,
    placed: &'p [Placement],
    keep: impl Fn(usize) -> bool,
) -> Vec<(&'p Placement, Hop)> {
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
            let hop = Hop {
                from: rim.face,
                to: land.face,
                leave: [at[0], rim.at[1], at[2]],
                land: land.at,
            };
            (land.face != rim.face).then_some((p, hop))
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

    /// Kakariko's open grotto: Link lands in part `h`, under the back
    /// yard. The way back up reaches the surface, which stays out, as does
    /// a sunken rim 1.5 m down (the graveyard's), and a ledge of the
    /// grotto past a jump joins it.
    #[test]
    fn a_grotto_holds_the_parts_under_its_mouth_linked_to_its_landing() {
        use super::super::confirmed::node;
        use crate::rules::rooms::Key;
        let n = |k: u16| node(3, Key(k));
        let grotto = found([0.0, 100.0, 0.0], n(7));
        let at = |x: u32| match split(x) {
            (3, Key(7)) => Some([15.0, 80.0, 0.0]),
            (3, Key(8)) => Some([20.0, 84.0, 0.0]),
            (3, Key(9)) => Some([20.0, 98.5, 0.0]),
            (4, Key(8)) => Some([20.0, 80.0, 0.0]),
            _ => None,
        };
        let links = [
            (n(7), n(0)),
            (n(0), n(7)),
            (n(7), n(8)),
            (n(9), n(8)),
            (n(8), node(4, Key(8))),
        ];
        let held = parts(&grotto, links.into_iter(), at);
        assert_eq!(held, BTreeSet::from([n(7), n(8)]));
        let alone = parts(&grotto, std::iter::empty(), at);
        assert_eq!(alone, BTreeSet::from([n(7)]), "with no links, its landing");
    }

    fn found(mouth: [f32; 3], land: u32) -> Found {
        Found { mouth, land }
    }

    /// Each check goes to the grotto whose parts hold its node, and one in
    /// no grotto's part to none.
    #[test]
    fn a_grotto_holds_what_lies_in_its_parts() {
        let parts = [BTreeSet::from([7, 8]), BTreeSet::from([9])];
        let things = [(1, 7), (2, 9), (3, 8), (4, 5)].into_iter();
        let held = share(&parts, things);
        assert_eq!(held, [BTreeSet::from([1, 3]), BTreeSet::from([2])]);
    }

    /// A grotto's mouth gives its landing's node, and a named gossip stone
    /// in it its floor's.
    #[test]
    fn tracing_finds_each_grotto_and_stone() {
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
        let mut stone = placed(
            actor::OBJ_GOSSIP_STONE_A_01.get(),
            Some(2),
            [7.0, -7.5, 2.0],
        );
        stone.label = Some("FakeStone".into());
        let unnamed = placed(
            actor::OBJ_GOSSIP_STONE_A_01.get(),
            Some(3),
            [7.0, -7.5, 2.0],
        );
        let mut traced = Traced::default();
        let placed = [mouth, stone, unnamed];
        trace(&g, &placed, &[Some(30), Some(31)], &mut traced);
        let found: Vec<([f32; 3], u32)> =
            traced.grottos.iter().map(|f| (f.mouth, f.land)).collect();
        assert_eq!(found, [([5.0, 10.0, 2.0], 31)]);
        assert_eq!(traced.stones, [(zootr::known::hash("FakeStone"), 31)]);
    }
}
