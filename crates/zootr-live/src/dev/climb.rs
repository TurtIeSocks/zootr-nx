//! `dev climb`: ride a ladder or a climbable wall of Link's map, up or
//! down, and say how it ended.
//!
//! Link is walked to the floor at the end he starts from, as `go` walks,
//! unless he already stands on a block under it. Then he rides it with the
//! legs a route's climb takes, his height read after each. A rise under
//! half a metre means he never took hold.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::{Deserialize, Serialize};

use super::Dev;
use crate::checks::flat;
use crate::live::Memory;
use crate::nav::Level;
use crate::nav::climb::Climb;
use crate::nav::drive::{ARRIVE, CLIMB_SPEED, CLIMBED, Drive, Ride};
use crate::nav::graph::{NoClimb, dist};
use crate::nav::went::{Done, Reason, Went};
use crate::play::Input;
use crate::target;
use crate::warp::Placement;

/// How long a climb takes at most: the walk, the ride and their grace.
pub const BUDGET: Duration = Duration::from_secs(60);
/// What a ride gets over the time its height takes, in s.
const GRACE: f32 = 5.0;
/// Link rose or sank under this, in m, and never took hold.
const HELD: f32 = 0.5;
/// Link ended this far below where he started, in m, and fell.
const FELL: f32 = 1.0;
/// A climb's own foot over the floor under it by more than this is a gap,
/// in m: Dodongo's Cavern's ladder in the blade trap room hangs 1.5 m.
const GAP: f32 = 0.5;
/// How near, flat, Link stands to a climb's foot to mount it from where he
/// is, in m, and how far above the floor at its foot he must be, in m.
const MOUNT: f32 = 1.5;
const BLOCK: f32 = 0.5;
/// How many of the nearest climbs a refusal offers.
const CLOSEST: usize = 5;

/// Which way to ride.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    /// From the floor at its foot to the floor at its top.
    Up,
    /// From the floor at its top to the floor at its foot.
    Down,
}

impl fmt::Display for Way {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Way::Up => "up",
            Way::Down => "down",
        })
    }
}

/// How a climb ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ended {
    /// He stands within a metre of the far end's height.
    Climbed,
    /// He rose (or sank) under half a metre.
    NoHold,
    /// He ended over a metre below where the ride began.
    Fell,
    /// The walk to the end he starts from failed.
    NoRoute,
    /// The budget ran out on the wall.
    OutOfTime,
    /// He stopped partway up or down.
    Stuck,
    /// A map load.
    LeftMap,
    /// A text box or a scene started.
    Event,
}

impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Ended::Climbed => "climbed",
            Ended::NoHold => "no hold",
            Ended::Fell => "fell",
            Ended::NoRoute => "no route",
            Ended::OutOfTime => "out of time",
            Ended::Stuck => "stuck",
            Ended::LeftMap => "left map",
            Ended::Event => "event",
        })
    }
}

/// The heights a ride is judged by, in m: Link's at its start, end and
/// lowest look, and the floors at the foot and top of the climb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heights {
    pub start: f32,
    pub end: f32,
    pub lowest: f32,
    pub foot: f32,
    pub top: f32,
}

impl Heights {
    /// How far he rose, or for a ride down, how far he sank.
    fn gained(&self, way: Way) -> f32 {
        match way {
            Way::Up => self.end - self.start,
            Way::Down => self.start - self.end,
        }
    }

    /// The height below which he fell: where a ride up began, the foot's
    /// floor for a ride down.
    fn floor(&self, way: Way) -> f32 {
        match way {
            Way::Up => self.start,
            Way::Down => self.foot,
        }
    }

    /// How far he fell below [`Heights::floor`], none when he didn't.
    fn lost(&self, way: Way) -> f32 {
        (self.floor(way) - self.lowest).max(0.0)
    }
}

/// How a ride that read `heights` ended, `timed_out` when its budget did.
pub fn judged(way: Way, heights: &Heights, timed_out: bool) -> Ended {
    let far = match way {
        Way::Up => heights.top,
        Way::Down => heights.foot,
    };
    let gained = heights.gained(way);
    match () {
        _ if heights.end < heights.floor(way) - FELL => Ended::Fell,
        _ if gained < HELD => Ended::NoHold,
        _ if (heights.end - far).abs() <= CLIMBED => Ended::Climbed,
        _ if timed_out => Ended::OutOfTime,
        _ => Ended::Stuck,
    }
}

/// The way away from the end Link is nearer to, by height, between the
/// floors at the foot and top.
pub fn way_from(link: f32, foot: f32, top: f32) -> Way {
    match (link - foot).abs() <= (link - top).abs() {
        true => Way::Up,
        false => Way::Down,
    }
}

/// Whether Link at `link` mounts a climb whose own foot is `foot` from
/// where he is: within [`MOUNT`] of it flat, and [`BLOCK`] above the floor at
/// its foot, which is `floor` high (on a block pushed under it).
pub fn mounts(link: [f32; 3], foot: [f32; 3], floor: f32) -> bool {
    flat(link, foot) <= MOUNT && link[1] - floor >= BLOCK
}

/// How far a climb's own foot hangs over the floor under it, when that is
/// a gap.
pub fn gap(foot: f32, floor: f32) -> Option<f32> {
    Some(foot - floor).filter(|g| *g > GAP)
}

/// How long a ride of `rise` m gets: what its height takes at climbing
/// speed, and its grace, at most [`BUDGET`].
pub fn allowance(rise: f32) -> Duration {
    Duration::from_secs_f32(rise.abs() / CLIMB_SPEED + GRACE).min(BUDGET)
}

/// A climb the map has, as a refusal names it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Nearby {
    pub name: String,
    pub hash: u64,
}

/// The climbs of `climbs` that have a hash, nearest `from` first (by their
/// foot), at most [`CLOSEST`].
pub fn nearest(climbs: &[Climb], from: [f32; 3]) -> Vec<Nearby> {
    let mut named: Vec<(f32, Nearby)> = (climbs.iter())
        .filter_map(|c| {
            let hash = c.hash?;
            Some((
                dist(from, c.foot),
                Nearby {
                    name: c.name.clone(),
                    hash,
                },
            ))
        })
        .collect();
    named.sort_by(|a, b| a.0.total_cmp(&b.0));
    named.into_iter().take(CLOSEST).map(|(_, n)| n).collect()
}

/// Why a `climb` rode nothing, before anything was pressed.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refused {
    /// The placement `hash` is no ladder or climbable wall the planner
    /// links. `why` is its reason when it is a climb it couldn't link.
    /// `nearest` are the climbs of the map nearest Link.
    NotAClimb {
        name: String,
        hash: u64,
        why: Option<String>,
        nearest: Vec<Nearby>,
    },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self::NotAClimb {
            name, why, nearest, ..
        } = self;
        match why {
            Some(why) => write!(f, "{name} is a climb the planner can't link: {why}")?,
            None => write!(f, "{name} isn't a ladder or a climbable wall")?,
        }
        if !nearest.is_empty() {
            let each: Vec<String> = (nearest.iter())
                .map(|n| format!("{} {}", n.name, n.hash))
                .collect();
            write!(f, ". Nearest climbs: {}", each.join(", "))?;
        }
        Ok(())
    }
}

impl std::error::Error for Refused {}

fn xyz(at: [f32; 3]) -> String {
    format!("{:.2},{:.2},{:.2}", at[0], at[1], at[2])
}

/// What a climb did.
#[derive(Debug, Serialize)]
pub struct Climbed {
    pub hash: u64,
    pub name: String,
    pub way: Way,
    pub ended: Ended,
    /// How far he rose, or sank for a ride down, and the most he fell below
    /// where he started, in m.
    pub gained: f32,
    pub lost: f32,
    /// The walk and the ride together, in s.
    pub secs: f32,
    /// Where he stands.
    pub at: [f32; 3],
    /// How far the climb's own foot hangs over the floor under it, when
    /// that is a gap.
    pub gap: Option<f32>,
    /// The walk to the end he starts from, none when he mounted from where
    /// he stood.
    pub walk: Option<Went>,
    pub ride: Option<Ride>,
}

impl fmt::Display for Climbed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (way, gained, secs) = (self.way, self.gained, self.secs);
        match self.ended {
            Ended::Climbed => write!(
                f,
                "climbed {way} {gained:.1} m in {secs:.1} s, Link at {}",
                xyz(self.at)
            ),
            Ended::NoHold => {
                write!(f, "no hold: {way} only {gained:.1} m in {secs:.1} s")?;
                match (self.way, self.gap) {
                    (Way::Up, Some(gap)) => write!(
                        f,
                        ", its bottom rung hangs {gap:.1} m over the floor at its foot"
                    ),
                    _ => Ok(()),
                }
            }
            Ended::Fell => write!(f, "fell: lost {:.1} m, Link at {}", self.lost, xyz(self.at)),
            Ended::NoRoute => match &self.walk {
                Some(walk) => write!(f, "no route to where it starts: {walk}"),
                None => write!(f, "no route to where it starts"),
            },
            Ended::OutOfTime => write!(f, "out of time: {way} {gained:.1} m so far"),
            Ended::Stuck => write!(f, "stuck: {way} {gained:.1} m, then no further"),
            Ended::LeftMap => write!(f, "left map after {gained:.1} m {way}"),
            Ended::Event => write!(f, "event after {gained:.1} m {way}"),
        }
    }
}

/// Ride the climb of the placement with `hash` in Link's map, `way` or
/// away from the end he is nearer to. Refused with the nearest climbs when
/// it has no climb link.
pub fn climb<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    game: &Path,
    hash: u64,
    way: Option<Way>,
) -> Result<Climbed> {
    let level = Level::read(dev, romfs, game)?;
    let link = dev.link()?;
    let placement = unplaced(&level, hash)?;
    let graph = level.graph();
    let own = level.climbs.iter().find(|c| c.hash == Some(hash));
    let linked = own.map(|c| graph.climb_ends(c).map(|ends| (c, ends)));
    let Some(Ok((c, (foot, top)))) = linked else {
        let why = linked.and_then(Result::err);
        return Err(refused(&level.climbs, placement, why, link).into());
    };
    let way = way.unwrap_or_else(|| way_from(link[1], foot.at[1], top.at[1]));
    let (from, to) = match way {
        Way::Up => (foot.at, top.at),
        Way::Down => (top.at, foot.at),
    };
    let ride_for = allowance(top.at[1] - foot.at[1]);
    let mut drive = Drive::new(dev, input);
    drive.budget = BUDGET.saturating_sub(ride_for);
    let mounted = way == Way::Up && mounts(link, c.foot, foot.at[1]);
    let walk = match mounted {
        true => None,
        false => Some(drive.walk(&graph, from, ARRIVE)?),
    };
    let gap = gap(c.foot[1], foot.at[1]);
    let climbed = |ended, ride: Option<Ride>, heights: Heights| -> Result<Climbed> {
        Ok(Climbed {
            hash,
            name: placement.name.clone(),
            way,
            ended,
            gained: heights.gained(way),
            lost: heights.lost(way),
            secs: walk.map_or(0.0, |w| w.secs) + ride.map_or(0.0, |r| r.secs),
            at: dev.link()?,
            gap,
            walk,
            ride,
        })
    };
    let here = link[1];
    let heights = Heights {
        start: here,
        end: here,
        lowest: here,
        foot: foot.at[1],
        top: top.at[1],
    };
    if walk.is_some_and(|w| w.result == Done::GaveUp) {
        return climbed(Ended::NoRoute, None, heights);
    }
    drive.budget = ride_for;
    let ride = drive.ride(to)?;
    let heights = Heights {
        start: ride.start,
        end: ride.end,
        lowest: ride.lowest,
        ..heights
    };
    let ended = match ride.stopped {
        Some(Reason::LeftMap) => Ended::LeftMap,
        Some(Reason::Event) => Ended::Event,
        Some(_) => Ended::Fell,
        None => judged(way, &heights, ride.timed_out),
    };
    climbed(ended, Some(ride), heights)
}

/// The placement with `hash` in Link's map, or the refusal that it's
/// unplaced.
fn unplaced(level: &Level, hash: u64) -> Result<&Placement, target::Refused> {
    level
        .placement(hash)
        .map_err(|_| target::Refused::Unplaced {
            target: hash.to_string(),
            map: level.map.clone(),
            nearest: vec![],
        })
}

/// The refusal for `placement`, which has no climb link for `why`, with the
/// nearest of `climbs` to Link at `link`.
fn refused(
    climbs: &[Climb],
    placement: &Placement,
    why: Option<NoClimb>,
    link: [f32; 3],
) -> Refused {
    Refused::NotAClimb {
        name: placement.name.clone(),
        hash: placement.hash.unwrap_or_default(),
        why: why.map(|w| w.to_string()),
        nearest: nearest(climbs, link),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heights(start: f32, end: f32, lowest: f32) -> Heights {
        Heights {
            start,
            end,
            lowest,
            foot: 100.0,
            top: 106.5,
        }
    }

    #[test]
    fn a_ride_that_reaches_the_far_end_climbed() {
        let up = judged(Way::Up, &heights(100.0, 106.0, 100.0), false);
        assert_eq!(up, Ended::Climbed);
        let down = judged(Way::Down, &heights(106.5, 100.4, 100.4), false);
        assert_eq!(down, Ended::Climbed);
    }

    #[test]
    fn a_ride_that_rose_under_half_a_metre_never_took_hold() {
        let none = judged(Way::Up, &heights(100.0, 100.3, 100.0), false);
        assert_eq!(none, Ended::NoHold);
        let down = judged(Way::Down, &heights(106.5, 106.2, 106.2), false);
        assert_eq!(down, Ended::NoHold);
        // Even when the budget ran out on it.
        assert_eq!(
            judged(Way::Up, &heights(100.0, 100.0, 100.0), true),
            Ended::NoHold
        );
    }

    #[test]
    fn a_ride_that_ended_over_a_metre_below_its_start_fell() {
        let h = heights(103.0, 101.0, 100.5);
        assert_eq!(judged(Way::Up, &h, false), Ended::Fell);
        assert_eq!(h.lost(Way::Up), 2.5);
        // Down the climb is no fall, nor is stopping at its foot.
        assert_eq!(
            judged(Way::Down, &heights(106.5, 100.0, 100.0), false),
            Ended::Climbed
        );
        // Below the foot's floor is.
        assert_eq!(
            judged(Way::Down, &heights(106.5, 98.0, 98.0), false),
            Ended::Fell
        );
    }

    #[test]
    fn a_ride_on_the_wall_short_of_the_end_ran_out_of_time_or_stuck() {
        let part = heights(100.0, 103.0, 100.0);
        assert_eq!(judged(Way::Up, &part, true), Ended::OutOfTime);
        assert_eq!(judged(Way::Up, &part, false), Ended::Stuck);
        assert_eq!(part.gained(Way::Up), 3.0);
    }

    #[test]
    fn the_way_left_out_is_away_from_the_nearer_end() {
        assert_eq!(way_from(100.0, 100.0, 106.0), Way::Up);
        assert_eq!(way_from(101.0, 100.0, 106.0), Way::Up);
        assert_eq!(way_from(105.0, 100.0, 106.0), Way::Down);
        // On a block under a foot that hangs high.
        assert_eq!(way_from(111.5, 110.8, 115.3), Way::Up);
    }

    #[test]
    fn a_link_on_a_block_at_the_foot_mounts_from_where_he_is() {
        let foot = [52.9, 112.3, -8.0];
        assert!(mounts([52.9, 111.5, -7.0], foot, 110.8));
        assert!(!mounts([52.9, 110.8, -7.0], foot, 110.8), "on the floor");
        assert!(!mounts([52.9, 111.5, -3.0], foot, 110.8), "too far off");
    }

    #[test]
    fn a_foot_over_half_a_metre_up_is_a_gap() {
        assert_eq!(gap(112.3, 110.8), Some(1.5));
        assert_eq!(gap(100.3, 100.0), None);
    }

    #[test]
    fn a_ride_gets_what_its_height_takes_and_a_grace_up_to_a_minute() {
        assert_eq!(allowance(7.0), Duration::from_secs(10));
        assert_eq!(allowance(-7.0), Duration::from_secs(10));
        assert_eq!(allowance(500.0), BUDGET);
    }

    fn climb_at(name: &str, hash: Option<u64>, x: f32) -> Climb {
        Climb {
            name: name.into(),
            hash,
            foot: [x, 0.0, 0.0],
            top: [x, 4.0, 0.0],
            out: [0.0, 1.0],
            half: 0.1,
        }
    }

    #[test]
    fn a_refusal_lists_at_most_five_climbs_nearest_first() {
        let climbs: Vec<Climb> = (0..7)
            .map(|i| climb_at("Obj_FakeLadder", Some(i), 10.0 - i as f32))
            .chain([climb_at("Obj_FakeWall", None, 3.5)])
            .collect();
        let near = nearest(&climbs, [0.0; 3]);
        let hashes: Vec<u64> = near.iter().map(|n| n.hash).collect();
        assert_eq!(hashes, [6, 5, 4, 3, 2], "no hash, no mention");
    }

    #[test]
    fn a_refusal_says_the_planners_reason_and_the_nearest() {
        let pot = crate::nav::fixture::turned("Obj_FakePot", Some(7), [0.0; 3], [0.0; 3]);
        let climbs = [climb_at("Obj_FakeLadder", Some(9), 2.0)];
        let plain = refused(&climbs, &pot, None, [0.0; 3]);
        assert_eq!(
            plain.to_string(),
            "Obj_FakePot isn't a ladder or a climbable wall. Nearest climbs: \
             Obj_FakeLadder 9"
        );
        let linked = refused(&[], &pot, Some(NoClimb::Top), [0.0; 3]);
        assert_eq!(
            linked.to_string(),
            "Obj_FakePot is a climb the planner can't link: no floor at its top"
        );
        let json = serde_json::to_value(&plain).unwrap();
        assert_eq!(json["refused"], "not_a_climb");
        assert_eq!(json["nearest"][0]["hash"], 9);
    }

    fn done(ended: Ended, way: Way) -> Climbed {
        Climbed {
            hash: 1,
            name: "Obj_FakeLadder".into(),
            way,
            ended,
            gained: 3.5,
            lost: 2.0,
            secs: 4.25,
            at: [1.0, 2.0, 3.0],
            gap: Some(1.5),
            walk: None,
            ride: None,
        }
    }

    #[test]
    fn each_ending_says_what_it_carries() {
        let says = |ended, way| done(ended, way).to_string();
        assert_eq!(
            says(Ended::Climbed, Way::Up),
            "climbed up 3.5 m in 4.2 s, Link at 1.00,2.00,3.00"
        );
        assert_eq!(
            says(Ended::NoHold, Way::Up),
            "no hold: up only 3.5 m in 4.2 s, its bottom rung hangs 1.5 m over the floor at \
             its foot"
        );
        assert_eq!(
            says(Ended::NoHold, Way::Down),
            "no hold: down only 3.5 m in 4.2 s"
        );
        let flush = Climbed {
            gap: None,
            ..done(Ended::NoHold, Way::Up)
        };
        assert_eq!(flush.to_string(), "no hold: up only 3.5 m in 4.2 s");
        assert_eq!(
            says(Ended::Fell, Way::Up),
            "fell: lost 2.0 m, Link at 1.00,2.00,3.00"
        );
        assert_eq!(
            says(Ended::OutOfTime, Way::Up),
            "out of time: up 3.5 m so far"
        );
        assert_eq!(says(Ended::NoRoute, Way::Up), "no route to where it starts");
    }

    #[test]
    fn no_route_says_the_walks_own_reason() {
        let went = Went {
            result: Done::GaveUp,
            reason: Some(Reason::NoRoute),
            secs: 1.0,
            legs: 0,
            left: Some(9.0),
        };
        let said = Climbed {
            walk: Some(went),
            ..done(Ended::NoRoute, Way::Up)
        };
        assert_eq!(
            said.to_string(),
            format!("no route to where it starts: {went}")
        );
        assert!(said.to_string().contains("no route"));
    }

    #[test]
    fn a_way_reads_as_its_word() {
        for (way, word) in [(Way::Up, "\"up\""), (Way::Down, "\"down\"")] {
            assert_eq!(serde_json::to_string(&way).unwrap(), word);
            assert_eq!(serde_json::from_str::<Way>(word).unwrap(), way);
        }
    }
}
