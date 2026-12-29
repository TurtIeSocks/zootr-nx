//! Moving floors on rails: each carries Link between the floors beside
//! its rail's points. The spec leaves them guesses until a playtest. A
//! bean leaf links the stops it slows at: Link gets off it there, by the
//! limits the graph links floors with.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;

use crate::nav::Level;
use crate::nav::graph::{DROP_MIN, Graph, LOOK};
use crate::nav::limits::{Jumps, limits};
use crate::nav::shape::Solid;
use zootr_game::placed::Placement;
use zootr_game::rails::{Rail, Rider, curve};
use zootr_game::soils;
use zootr_logic::rules::rooms::Via;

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
/// How far apart along its rail a leaf's deck is looked from, in m.
const SAMPLE: f32 = 0.5;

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
    let (rails, riders) = zootr_game::rails::rails_in(romfs, &level.map)?;
    let riders: Vec<_> = (riders.iter().filter(|r| platform(&r.name)))
        .map(|r| {
            let p = level.placed.iter().find(|p| p.hash == Some(r.hash));
            let deck = p.map(|p| deck(romfs, p)).transpose()?;
            Ok((r, deck.map_or(0.0, |d| d.height)))
        })
        .collect::<Result<_>>()?;
    Ok(rides(graph, &rails, &riders))
}

/// A moving floor's deck: how far it stands over its origin, which rides
/// the rail, and how far from the origin Link stands on it, flat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Deck {
    pub height: f32,
    pub edge: f32,
}

/// `p`'s deck: the lowest top of a short collision part with room over
/// it, or the origin when it has none. Link stands as far out as that
/// part's rim comes nearest the origin, whichever way it turns.
pub(super) fn deck(romfs: &Romfs, p: &Placement) -> Result<Deck> {
    let parts = crate::nav::shape::parts_of(romfs, p)?;
    let at = p.pose.at;
    let Some(top) = deck_of(&parts) else {
        return Ok(Deck {
            height: 0.0,
            edge: 0.0,
        });
    };
    let part = (parts.iter()).find(|s| s.high == top && s.holds([at[0], at[2]]));
    Ok(Deck {
        height: top - at[1],
        edge: part.map_or(0.0, |s| rim(&s.ring, [at[0], at[2]])),
    })
}

/// How near the rim of `ring` comes to `p`, flat.
fn rim(ring: &[[f32; 2]], p: [f32; 2]) -> f32 {
    let lift = |q: [f32; 2]| [q[0], 0.0, q[1]];
    (0..ring.len())
        .map(|i| {
            let (a, b) = (lift(ring[i]), lift(ring[(i + 1) % ring.len()]));
            dist(ounce_formats::closest(a, b, lift(p)), lift(p))
        })
        .fold(f32::MAX, f32::min)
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

/// How Link gets off a deck onto floor, by the limits the graph links
/// floors with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Off {
    /// A step up or down onto floor at the deck's edge.
    Step,
    /// A level jump across a gap, in m.
    Jump(f32),
    /// A running jump off the deck's edge across a gap, falling the second,
    /// in m.
    Leap(f32, f32),
    /// The Hover Boots' float across a level gap, in m.
    Hover(f32),
}

impl Off {
    /// The ability word it takes.
    pub fn tool(self) -> Option<&'static str> {
        match self {
            Off::Step => None,
            Off::Jump(_) | Off::Leap(..) => Via::Jump.tool(),
            Off::Hover(_) => Via::Hover.tool(),
        }
    }

    /// The way off that asks less first, then the shorter.
    fn rank(self) -> (u8, f32) {
        match self {
            Off::Step => (0, 0.0),
            Off::Jump(w) => (1, w),
            Off::Leap(w, _) => (2, w),
            Off::Hover(w) => (3, w),
        }
    }

    /// Whether it asks less than `other`.
    pub fn easier(self, other: Off) -> bool {
        let (a, b) = (self.rank(), other.rank());
        a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
    }

    /// It in words.
    pub fn words(self) -> String {
        match self {
            Off::Step => "Link steps off".into(),
            Off::Jump(w) => format!("a level jump of {w:.1} m"),
            Off::Leap(w, h) => format!("a running jump of {w:.1} m, falling {h:.1} m"),
            Off::Hover(w) => format!("the Hover Boots float {w:.1} m"),
        }
    }
}

/// A bean leaf on its rail: the stops it slows at (the rail point Link
/// boards from among them), within `slow` m of each to `speed` m/s, and
/// the deck it carries Link on.
#[derive(Clone, Debug)]
pub(super) struct Leaf<'a> {
    pub rail: &'a Rail,
    pub deck: Deck,
    pub stops: Vec<[f32; 3]>,
    pub slow: f32,
    pub speed: f32,
}

impl<'a> Leaf<'a> {
    /// The leaf of `ride` with `deck`: its stops each anchor's position
    /// and each area's centre, after the deck where Link boards. `None`
    /// when its placement says nothing of slowing, or it links no stop.
    pub fn of(ride: &'a soils::Ride, deck: Deck) -> Option<Self> {
        let slow = ride.slow?;
        let board = ride.path.points.first()?;
        let mut stops = vec![[board[0], board[1] + deck.height, board[2]]];
        stops.extend(ride.stops.iter().map(|s| s.anchor.at));
        (stops.len() > 1).then_some(Leaf {
            rail: &ride.path,
            deck,
            stops,
            slow: slow.distance,
            speed: slow.speed,
        })
    }
}

/// Where Link gets off a leaf: at its stop near `stop`, slowed to
/// `speed`, from `leave` on its deck to `land` on face `face`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Landing {
    pub face: usize,
    pub stop: [f32; 3],
    pub speed: f32,
    pub leave: [f32; 3],
    pub land: [f32; 3],
    pub off: Off,
}

/// The deck wherever `leaf` runs within its slowing distance of a stop,
/// every [`SAMPLE`] m along its rail.
pub(super) fn decks(leaf: &Leaf) -> Vec<[f32; 3]> {
    (curve(leaf.rail, SAMPLE).into_iter())
        .map(|p| [p[0], p[1] + leaf.deck.height, p[2]])
        .filter(|d| leaf.stops.iter().any(|s| dist(*d, *s) <= leaf.slow))
        .collect()
}

/// Each face Link gets off `leaf` onto, the easiest way: from its deck
/// wherever it runs within its slowing distance of a stop, sampled every
/// [`SAMPLE`] m along the rail as the game draws it. He goes as far as
/// `jumps` says.
pub(super) fn landings(graph: &Graph, leaf: &Leaf, jumps: &Jumps) -> Vec<Landing> {
    let far = (jumps.level().max(jumps.hover())).max(jumps.leap(limits().drop()));
    let deck = leaf.deck;
    let decks = decks(leaf);
    let mut best: std::collections::BTreeMap<usize, Landing> = Default::default();
    for &stop in &leaf.stops {
        for &on in decks.iter().filter(|d| dist(**d, stop) <= leaf.slow) {
            for floor in graph.floors_near(on, deck.edge + far) {
                let Some((leave, off)) = off(graph, on, deck.edge, floor.at, jumps) else {
                    continue;
                };
                let landing = Landing {
                    face: floor.face,
                    stop,
                    speed: leaf.speed,
                    leave,
                    land: floor.at,
                    off,
                };
                let kept = best.entry(floor.face).or_insert(landing);
                if off.easier(kept.off) {
                    *kept = landing;
                }
            }
        }
    }
    best.into_values().collect()
}

/// How Link gets from the deck at `on`, standing up to `edge` from it, to
/// the floor at `land`, and where he leaves the deck: `None` past every
/// limit, or through a wall.
fn off(
    graph: &Graph,
    on: [f32; 3],
    edge: f32,
    land: [f32; 3],
    jumps: &Jumps,
) -> Option<([f32; 3], Off)> {
    let l = limits();
    let (dx, dz) = (land[0] - on[0], land[2] - on[2]);
    let flat = dx.hypot(dz);
    let out = edge.min(flat) / flat.max(1e-6);
    let leave = [on[0] + dx * out, on[1], on[2] + dz * out];
    let gap = (flat - edge).max(0.0);
    let (fall, up) = (on[1] - land[1], l.step_up());
    let level = fall.abs() <= up;
    let way = if gap <= LOOK && -fall <= up && fall <= l.drop() {
        Off::Step
    } else if level && gap <= jumps.level() {
        Off::Jump(gap)
    } else if fall >= DROP_MIN && fall <= l.drop() && gap <= jumps.leap(fall) {
        Off::Leap(gap, fall)
    } else if level && gap <= jumps.hover() {
        Off::Hover(gap)
    } else {
        return None;
    };
    (!graph.leap_walled(leave, land)).then_some((leave, way))
}

#[cfg(test)]
mod tests {
    use oot_api::{Ability, Area};

    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph;
    use crate::nav::limits::limits;
    use zootr_game::soils;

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
                controls: vec![],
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
                controls: vec![],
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

    const FLOOR: f32 = 1.0;

    /// A leaf whose deck rides 1 m over `rail`, Link standing up to 1 m
    /// from its middle, slowing within 6 m of each of `stops`.
    fn leaf<'a>(rail: &'a Rail, stops: &[[f32; 3]]) -> Leaf<'a> {
        Leaf {
            rail,
            deck: Deck {
                height: 1.0,
                edge: 1.0,
            },
            stops: stops.to_vec(),
            slow: 6.0,
            speed: 0.1,
        }
    }

    fn line() -> Rail {
        Rail {
            closed: false,
            points: vec![[0.0, 0.0, 0.0], [40.0, 0.0, 0.0]],
            controls: vec![],
        }
    }

    /// Each face Link gets off onto, and how.
    fn offs(graph: &Graph, leaf: &Leaf) -> Vec<(usize, Off)> {
        landings(graph, leaf, &limits().jumps())
            .iter()
            .map(|l| (l.face, l.off))
            .collect()
    }

    /// A straight rail with a stop halfway: Link steps off onto the ledge
    /// beside the stop, and not onto one the leaf passes at full speed.
    #[test]
    fn a_stop_on_a_straight_rail_lets_link_off_within_its_span() {
        let m = mesh(&[
            quad(29.0, 1.5, 31.0, 4.0, FLOOR),
            quad(15.0, 1.5, 17.0, 4.0, FLOOR),
        ]);
        let g = Graph::build(&m, &[], graph::step_up());
        let rail = line();
        let ride = landings(&g, &leaf(&rail, &[[30.0, 1.0, 0.0]]), &limits().jumps());
        assert_eq!(
            ride.iter().map(|l| l.face).collect::<Vec<_>>(),
            [0],
            "{ride:?}"
        );
        assert!(
            ride.iter()
                .all(|l| l.off == Off::Step && l.stop == [30.0, 1.0, 0.0])
        );
        assert!(ride.iter().all(|l| (24.0..=36.0).contains(&l.leave[0])));
    }

    /// A quarter turn of radius 20 m drawn along its controls: the stop
    /// halfway round lies on the curve, 5.9 m off the straight line
    /// between its ends, and the floor beside it is reached.
    #[test]
    fn a_stop_on_a_curved_rail_spans_the_curve() {
        let k = 20.0 * 0.5523;
        let rail = Rail {
            closed: false,
            points: vec![[0.0, 0.0, 0.0], [20.0, 0.0, 20.0]],
            controls: vec![
                [None, Some([k, 0.0, 0.0])],
                [Some([20.0, 0.0, 20.0 - k]), None],
            ],
        };
        let m = mesh(&[quad(15.0, 4.0, 16.0, 5.2, FLOOR)]);
        let g = Graph::build(&m, &[], graph::step_up());
        let ride = landings(&g, &leaf(&rail, &[[14.14, 1.0, 5.86]]), &limits().jumps());
        assert!(!ride.is_empty());
        assert!(ride.iter().all(|l| l.off == Off::Step), "{ride:?}");
    }

    /// The leaf's stops are its anchors and its areas' centres, and the
    /// rail point it leaves from.
    #[test]
    fn an_area_stop_lets_link_off_at_its_centre() {
        needs_names!();
        let rail = line();
        let area = soils::Stop {
            anchor: soils::SoilPart {
                map: zootr_game::known::MapName::of("FakeMap_Adult"),
                hash: 3,
                actor: zootr_game::known::actor::AREA.get().to_owned(),
                at: [20.0, 1.0, 0.0],
            },
            along: 20.0,
        };
        let ride = soils::Ride {
            rail: 1,
            length: 40.0,
            path: rail.clone(),
            stops: vec![area],
            others: vec![],
            slow: Some(soils::Slow {
                distance: 6.0,
                speed: 0.1,
            }),
        };
        let deck = Deck {
            height: 1.0,
            edge: 1.0,
        };
        let leaf = Leaf::of(&ride, deck).unwrap();
        assert_eq!(leaf.stops, [[0.0, 1.0, 0.0], [20.0, 1.0, 0.0]]);
        let m = mesh(&[quad(19.0, 1.5, 21.0, 4.0, FLOOR)]);
        let g = Graph::build(&m, &[], graph::step_up());
        assert_eq!(offs(&g, &leaf), [(0, Off::Step)]);
        let still = soils::Ride { slow: None, ..ride };
        assert!(Leaf::of(&still, deck).is_none());
    }

    /// A ledge level with the deck a gap short of a level jump is jumped
    /// to. One a gap past it takes the Hover Boots, and one past their
    /// float is out of reach.
    #[test]
    fn a_gap_past_a_level_jump_takes_the_hover_boots() {
        let (jump, hover) = (limits().level_jump(), limits().hover());
        assert!(hover > jump + 0.5);
        let ledge = |gap: f32| {
            let z = 1.0 + gap;
            quad(19.0, z, 21.0, z + 2.0, FLOOR)
        };
        let rail = line();
        let stop = [[20.0, 1.0, 0.0]];
        let off = |gap: f32| {
            let m = mesh(&[ledge(gap)]);
            let g = Graph::build(&m, &[], graph::step_up());
            offs(&g, &leaf(&rail, &stop)).first().map(|o| o.1)
        };
        let Some(Off::Jump(w)) = off(jump - 0.2) else {
            panic!("{:?}", off(jump - 0.2));
        };
        assert!((w - (jump - 0.2)).abs() < 0.05, "{w}");
        let Some(Off::Hover(w)) = off(jump + 0.2) else {
            panic!("{:?}", off(jump + 0.2));
        };
        assert!((w - (jump + 0.2)).abs() < 0.05, "{w}");
        assert_eq!(Off::Hover(w).tool(), Some(Ability::HoverBoots.word()));
        assert_eq!(Off::Step.tool(), None);
        assert_eq!(off(hover + 0.2), None);
    }

    /// A floor under the deck's edge, further down than a step: a running
    /// jump off it, out as far as a leap carries Link for that fall.
    #[test]
    fn a_floor_below_the_deck_is_leapt_to() {
        let fall = 2.0;
        let far = limits().leap(fall);
        let rail = line();
        let stop = [[20.0, 1.0, 0.0]];
        let off = |gap: f32| {
            let z = 1.0 + gap;
            let m = mesh(&[quad(19.0, z, 21.0, z + 2.0, FLOOR - fall)]);
            let g = Graph::build(&m, &[], graph::step_up());
            offs(&g, &leaf(&rail, &stop)).first().map(|o| o.1)
        };
        assert_eq!(off(0.2), Some(Off::Step));
        let Some(Off::Leap(w, h)) = off(far - 0.2) else {
            panic!("{:?}", off(far - 0.2));
        };
        assert!((w - (far - 0.2)).abs() < 0.05 && (h - fall).abs() < 0.01);
        assert_eq!(off(far + 0.5), None);
    }

    /// The maintainer's ride on the Colossus leaf (2026-12-07): from the
    /// soil it stops at the rock ledge (part e), beside the sand fall
    /// Skulltula (part u) and at the arch (part v), and Link steps off at
    /// each. Derive's own rides, from the data alone, land there and
    /// nowhere else.
    #[test]
    fn the_colossus_leaf_lets_link_off_where_he_got_off_in_play() {
        needs_names!();
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let book = zootr_logic::rules::Book::load().unwrap();
        let Some(flagmap) = zootr_logic::flagmap::Graph::dev() else {
            return;
        };
        let scope = super::super::Scope::of(&romfs, Area::DesertColossus.word()).unwrap();
        let derived = super::super::derive(&romfs, &scope, &book, || Ok(flagmap)).unwrap();
        let mut landed: Vec<&str> = (derived.bean_rides.iter())
            .map(|(_, to)| to.as_str())
            .collect();
        landed.sort_unstable();
        assert_eq!(landed, ["e", "u", "v"], "{:?}", derived.bean_rides);
    }
}
