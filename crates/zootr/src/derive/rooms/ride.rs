//! Moving floors on rails: each carries Link between the floors beside
//! its rail's points. The spec leaves them guesses until a playtest.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::nav::Level;
use crate::nav::graph::Graph;
use crate::rails::{Rail, Rider};
use crate::warp::Placement;

/// The logic node that drives a lift, and its input that starts it: Link
/// on the deck, and any flags it waits on (the Jabu-Jabu lift's switch).
pub(super) const LIFT: &str = "ActorLogicElevatorLift_A_00";
pub(super) const STARTS: &str = "IsInPlayer";

/// How far from a rail's point the floor Link steps on or off from may
/// lie, flat, in m: a moving floor is 2 to 4 m across.
const BESIDE: f32 = 3.0;
/// How far above the deck that floor may stand, in m: Link steps up off
/// it (the Shadow Temple's lift stops 1.2 m under the corridor it leaves
/// and 1.4 m under the landing it reaches).
const RISE: f32 = 1.5;
/// How far below the deck that floor may stand, in m. Floor further down
/// lies under the deck, in the shaft it rides.
const SINK: f32 = 0.3;
/// How tall a moving floor's collision part may stand and still be its
/// deck, in m: a taller one is a wall or a shaft round it.
const DECK: f32 = 4.0;

/// One ride: from the floor beside one of a rail's points to the floor
/// beside another, on the moving floor `by`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ride {
    pub from: usize,
    pub to: usize,
    pub leave: [f32; 3],
    pub land: [f32; 3],
    pub by: u64,
}

/// Each ride in `level`, on the moving floors whose actor names
/// `platform` takes.
pub(super) fn in_level(
    romfs: &Romfs,
    level: &Level,
    graph: &Graph,
    platform: impl Fn(&str) -> bool,
) -> Result<Vec<Ride>> {
    let (rails, riders) = crate::rails::rails_in(romfs, &level.map)?;
    let riders: Vec<_> = (riders.iter().filter(|r| platform(&r.name)))
        .map(|r| {
            let p = level.placed.iter().find(|p| p.hash == Some(r.hash));
            Ok((r, p.map(|p| deck(romfs, p)).transpose()?.unwrap_or(0.0)))
        })
        .collect::<Result<_>>()?;
    Ok(rides(graph, &rails, &riders))
}

/// How far a moving floor's deck stands over its origin, which rides the
/// rail: the highest top of its collision parts short enough to be one.
fn deck(romfs: &Romfs, p: &Placement) -> Result<f32> {
    let parts = crate::nav::shape::parts_of(romfs, p)?;
    let top = (parts.iter().filter(|s| s.high - s.low <= DECK))
        .map(|s| s.high)
        .fold(p.pose.at[1], f32::max);
    Ok(top - p.pose.at[1])
}

/// Each ride the `riders` give, between every two of their rails' points
/// that have floor beside them, both ways: a moving floor comes back.
/// Each rider comes with how far its deck stands over its origin, which
/// rides the rail.
pub(super) fn rides(
    graph: &Graph,
    rails: &HashMap<u64, Rail>,
    riders: &[(&Rider, f32)],
) -> Vec<Ride> {
    let mut found = vec![];
    for &(r, deck) in riders {
        let beside: Vec<_> = (r.rails.iter())
            .filter_map(|h| rails.get(h))
            .flat_map(|rail| rail.points.iter())
            .map(|p| [p[0], p[1] + deck, p[2]])
            .filter_map(|p| {
                let y = |f: usize| graph.centers[f][1] - p[1];
                graph.nearest_floor(p, BESIDE, |f| (-SINK..=RISE).contains(&y(f)))
            })
            .collect();
        for a in &beside {
            for b in beside.iter().filter(|b| b.face != a.face) {
                found.push(Ride {
                    from: a.face,
                    to: b.face,
                    leave: a.at,
                    land: b.at,
                    by: r.hash,
                });
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph;

    /// A lift between a floor at 10 m and a landing at 0.5 m, over a shaft
    /// whose floor (-1.5 m) lies under its deck.
    #[test]
    fn a_lift_carries_link_between_the_floors_beside_its_rails_ends() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 10.0),
            quad(2.5, 0.0, 4.5, 2.0, -1.5),
            quad(5.0, 0.0, 7.0, 2.0, 0.5),
        ]);
        let g = Graph::build(&m, &[], graph::step_up());
        let points = vec![[3.5, 9.0, 1.0], [3.5, -1.0, 1.0]];
        let rails = HashMap::from([(
            1,
            Rail {
                closed: false,
                points,
            },
        )]);
        let lift = Rider {
            hash: 7,
            name: "FakeLift".into(),
            rails: vec![1],
        };
        let rides = rides(&g, &rails, &[(&lift, 0.5)]);
        let ends: Vec<(usize, usize)> = rides.iter().map(|r| (r.from, r.to)).collect();
        assert_eq!(ends, [(0, 2), (2, 0)]);
        assert!(rides.iter().all(|r| r.by == 7));
    }
}
