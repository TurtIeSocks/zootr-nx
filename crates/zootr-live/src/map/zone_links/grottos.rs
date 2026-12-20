//! The grottos a map's links pass through.

use std::collections::BTreeSet;

use super::ZoneLink;
use crate::derive::rooms::grotto;
use crate::nav::graph::Graph;
use crate::rules::rooms::UNDER;
use crate::warp::Placement;

/// A grotto: the floor down a hole, which the game enters with a fade
/// and not through open air (Hyrule Castle's lies under a gap in the
/// moat's ground). Link gets in only down its mouth, and out only back
/// up to it.
pub(super) struct Grotto {
    /// Its mouth's marker, [`actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE`].
    pub(super) hash: Option<u64>,
    pub(super) mouth: [f32; 3],
    /// The zone round the mouth he steps in from and comes back to.
    pub(super) rim: usize,
    /// The zone he lands in, and where.
    pub(super) land: usize,
    pub(super) landing: [f32; 3],
    /// Its zones: the landing's, and those its moves reach that lie all
    /// more than [`UNDER`] under the mouth.
    pub(super) zones: BTreeSet<usize>,
}

/// Each grotto in `placed` with a rim round its mouth and a floor under
/// it ([`grotto::mouths`]: under the grotto's model, where one stands
/// there).
pub(super) fn grottos(
    graph: &Graph,
    zone: &[Option<usize>],
    placed: &[Placement],
    links: &[ZoneLink],
) -> Vec<Grotto> {
    (grotto::mouths(graph, placed, |f| zone[f].is_some()).into_iter())
        .filter_map(|(p, hop)| {
            let at = p.pose.at;
            let (rim, land) = (zone[hop.from]?, zone[hop.to]?);
            // The room: what its floor reaches on, under the mouth. Not
            // what falls into it: the trail over Death Mountain's grottos
            // falls in past their walls.
            let deep = |z: usize| z != rim;
            let mut zones = BTreeSet::from([land]);
            let mut todo = vec![land];
            while let Some(z) = todo.pop() {
                for l in links.iter().filter(|l| l.from == z) {
                    let low = l.leave[1].max(l.land[1]) < at[1] - UNDER;
                    if low && deep(l.to) && zones.insert(l.to) {
                        todo.push(l.to);
                    }
                }
            }
            (rim != land).then_some(Grotto {
                hash: p.hash,
                mouth: at,
                rim,
                land,
                landing: hop.land,
                zones,
            })
        })
        .collect()
}
