//! Moving floors on rails: each carries Link between the floors beside
//! its rail's points. The spec leaves them guesses until a playtest.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::nav::Level;
use crate::nav::graph::Graph;
use crate::nav::shape::Solid;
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
/// How far below the deck that floor may stand, in m, when none stands
/// level with it: Link steps down off it (the Forest Temple's cage lift
/// stops 0.6 m over the floors at both ends). Floor further down lies
/// under the deck, in the shaft it rides.
const SINK: f32 = 1.0;
/// How far below the deck floor still counts as level with it, in m: a
/// shaft's floor a step under a lift's lowest stop loses to the landing.
const LEVEL: f32 = 0.3;
/// How tall a moving floor's collision part may stand and still be its
/// deck, in m: a taller one is a post, a shaft or a mesh round it all.
const DECK: f32 = 4.0;
/// How much room Link needs over a deck, in m: an elevator's roof stands
/// 4.3 m over its floor.
const HEAD: f32 = 2.0;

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
/// rail: the lowest top of a short collision part with room over it, or
/// the origin when it has none.
fn deck(romfs: &Romfs, p: &Placement) -> Result<f32> {
    let parts = crate::nav::shape::parts_of(romfs, p)?;
    Ok(deck_of(&parts).map_or(0.0, |top| top - p.pose.at[1]))
}

fn deck_of(parts: &[Solid]) -> Option<f32> {
    let short: Vec<&Solid> = parts.iter().filter(|s| s.high - s.low <= DECK).collect();
    let clear = |top: f32| {
        !short
            .iter()
            .any(|o| o.low < top + HEAD && o.high > top + 0.05)
    };
    (short.iter().map(|s| s.high))
        .filter(|&top| clear(top))
        .min_by(f32::total_cmp)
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
                let within =
                    |low: f32| graph.nearest_floor(p, BESIDE, |f| (-low..=RISE).contains(&y(f)));
                within(LEVEL).or_else(|| within(SINK))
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

    fn part(side: f32, low: f32, high: f32) -> Solid {
        let h = side / 2.0;
        Solid {
            name: "FakeLift".into(),
            hash: None,
            ring: vec![[-h, -h], [h, -h], [h, h], [-h, h]],
            low,
            high,
        }
    }

    /// A lift's deck: its floor's top, not its posts', a cage's roof or a
    /// mesh's whole height.
    #[test]
    fn a_deck_is_the_lowest_wide_top_with_room_over_it() {
        let shadow = [
            part(3.6, -0.95, 0.22),
            part(3.9, 0.69, 1.02),
            part(0.3, -0.4, 41.0),
        ];
        assert_eq!(deck_of(&shadow), Some(1.02));
        let cage = [
            part(3.0, -0.52, 0.6),
            part(3.0, 4.94, 5.49),
            part(0.6, -2.2, 2.4),
        ];
        assert_eq!(deck_of(&cage), Some(0.6));
        assert_eq!(deck_of(&[part(0.3, 0.0, 9.0)]), None);
        assert_eq!(deck_of(&[part(4.9, 0.58, 7.52)]), None);
    }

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

    /// A cage lift whose deck stops 0.6 m over the floors at both ends:
    /// Link steps down off it.
    #[test]
    fn a_lift_over_its_landings_steps_down_onto_them() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 10.0),
            quad(5.0, 0.0, 7.0, 2.0, 0.0),
        ]);
        let g = Graph::build(&m, &[], graph::step_up());
        let points = vec![[3.5, 10.0, 1.0], [3.5, 0.0, 1.0]];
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
        let ends: Vec<(usize, usize)> = (rides(&g, &rails, &[(&lift, 0.6)]).iter())
            .map(|r| (r.from, r.to))
            .collect();
        assert_eq!(ends, [(0, 1), (1, 0)]);
    }
}
