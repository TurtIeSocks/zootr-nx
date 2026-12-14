//! The ways between faces that the graph's own arcs leave out: a breaking
//! floor's fall, a grotto's hole, a level gap's jump and the Hover Boots'
//! float.

use super::Segment;
use super::floor::catches;
use super::tuning::{FALL_REACH, FLOOR_DEPTH, NEAR};
use crate::nav::graph::{Graph, Hop};
use crate::nav::limits::limits;
use crate::rules::rooms::Via;

/// A way from face `from` to face `to`: how, how far (a fall's height, a
/// jump's width), along what path, how far Link falls on it, and whether
/// it counts as a crossing between two parts of one room.
pub(super) struct Way {
    pub from: usize,
    pub to: usize,
    pub via: Via,
    pub metric: f32,
    pub path: Segment,
    pub fall: f32,
    pub crossed: bool,
}

/// The ways past `graph`'s arcs between faces `placed` keeps, in the order
/// derive notes them: falls through the `breaking` floors, the grotto
/// `holes`, level gaps within `jump` and leaps, then hover floats.
pub(super) fn past_arcs(
    graph: &Graph,
    breaking: &[[f32; 3]],
    holes: Vec<Hop>,
    placed: impl Fn(usize) -> bool + Copy,
    jump: f32,
) -> Vec<Way> {
    let mut ways = vec![];
    // A floor that breaks drops Link to the floor under it. The navmesh
    // stops at its rim, so no arc crosses it: the fall runs from the rim
    // nearest it to the floor straight under it, through it. A breaking
    // floor on the way down holds until it's broken in turn: Link lands on
    // its rim (the Fire Temple's two face blocks, one over the other).
    for &at in breaking {
        let Some(rim) = graph.nearest_floor(at, NEAR, placed) else {
            continue;
        };
        let below = [at[0], at[1] - FLOOR_DEPTH, at[2]];
        let under = graph.floor_under(below, FALL_REACH, placed);
        let low = under.map_or(at[1] - FALL_REACH, |u| u.at[1]);
        let Some(land) =
            catches(breaking, at, low).map_or(under, |q| graph.nearest_floor(q, NEAR, placed))
        else {
            continue;
        };
        let over = [at[0], at[1] + FLOOR_DEPTH, at[2]];
        let height = rim.at[1] - land.at[1];
        ways.push(Way {
            from: rim.face,
            to: land.face,
            via: Via::Fall,
            metric: height,
            path: (over, land.at),
            fall: height,
            crossed: false,
        });
    }
    // A grotto's hole drops Link to its floor, past the hole's cover.
    for hop in holes {
        let height = hop.leave[1] - hop.land[1];
        ways.push(Way {
            from: hop.from,
            to: hop.to,
            via: Via::Fall,
            metric: height,
            path: (hop.leave, hop.land),
            fall: height,
            crossed: true,
        });
    }
    // A level gap with refused floor rising into it is no gap: the floor
    // stands in Link's way, though the line over it is clear.
    let open = |h: &Hop| !graph.risen(h.leave, h.land);
    // Level jumps fall nothing; a leap falls from its edge to its floor.
    let gaps = (graph.gaps(jump).into_iter())
        .filter(open)
        .map(|g| (g, false));
    for (hop, leap) in gaps.chain(graph.leaps().into_iter().map(|g| (g, true))) {
        let (from, to) = (hop.leave, hop.land);
        ways.push(Way {
            from: hop.from,
            to: hop.to,
            via: Via::Jump,
            metric: (from[0] - to[0]).hypot(from[2] - to[2]),
            path: (from, to),
            fall: if leap { from[1] - to[1] } else { 0.0 },
            crossed: true,
        });
    }
    // The Hover Boots carry Link level across a gap too wide to jump,
    // either way: the far edge may first meet floor in no room.
    for hop in graph.gaps(limits().hover()).into_iter().filter(open) {
        let (from, to) = (hop.leave, hop.land);
        let width = (from[0] - to[0]).hypot(from[2] - to[2]);
        if width <= jump {
            continue;
        }
        for (a, b, path) in [
            (hop.from, hop.to, (from, to)),
            (hop.to, hop.from, (to, from)),
        ] {
            ways.push(Way {
                from: a,
                to: b,
                via: Via::Hover,
                metric: width,
                path,
                fall: 0.0,
                crossed: true,
            });
        }
    }
    ways
}
