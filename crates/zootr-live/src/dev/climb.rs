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
use crate::nav::graph::{CLIMB_REACH, Graph, NoClimb, dist};
use crate::nav::kinds;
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

/// The heights a ride is judged by, in m: Link's at its start, end, lowest
/// and highest look, and the floors at the foot and top of the climb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heights {
    pub start: f32,
    pub end: f32,
    pub lowest: f32,
    pub highest: f32,
    pub foot: f32,
    pub top: f32,
}

impl Heights {
    /// The heights `ride` of a climb with floors at `foot` and `top` read.
    pub fn of(ride: &Ride, foot: f32, top: f32) -> Self {
        Self {
            start: ride.start,
            end: ride.end,
            lowest: ride.lowest,
            highest: ride.highest,
            foot,
            top,
        }
    }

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

    /// Whether a ride up gained over [`FELL`] and ended that far back down.
    fn slid(&self, way: Way) -> bool {
        way == Way::Up && self.highest - self.start > FELL && self.highest - self.end > FELL
    }

    /// How far he fell: below [`Heights::floor`], or for a ride up that
    /// slid, from its highest look. None when he didn't.
    fn lost(&self, way: Way) -> f32 {
        let slid = if self.slid(way) {
            self.highest - self.end
        } else {
            0.0
        };
        (self.floor(way) - self.lowest).max(slid).max(0.0)
    }
}

/// How a ride that read `heights` ended, `timed_out` when its budget did.
pub fn judged(way: Way, heights: &Heights, timed_out: bool) -> Ended {
    let far = match way {
        Way::Up => heights.top,
        Way::Down => heights.foot,
    };
    let gained = heights.gained(way);
    if heights.end < heights.floor(way) - FELL {
        Ended::Fell
    } else if gained >= HELD && (heights.end - far).abs() <= CLIMBED {
        Ended::Climbed
    } else if heights.slid(way) {
        Ended::Fell
    } else if gained < HELD {
        Ended::NoHold
    } else if timed_out {
        Ended::OutOfTime
    } else {
        Ended::Stuck
    }
}

/// How `ride` of a climb with `heights` ended: what stopped it, a hold that
/// missed, else its heights.
pub fn ended(ride: &Ride, way: Way, heights: &Heights) -> Ended {
    match ride.stopped {
        Some(Reason::LeftMap) => Ended::LeftMap,
        Some(Reason::Event) => Ended::Event,
        Some(_) => Ended::Fell,
        None if ride.missed => Ended::NoHold,
        None => judged(way, heights, ride.timed_out),
    }
}

/// How a walk that gave up (`went`) ended the climb: its own reason, and no
/// route only for no route or blocked.
pub fn walked(went: &Went) -> Ended {
    match went.reason {
        Some(Reason::LeftMap) => Ended::LeftMap,
        Some(Reason::Event) => Ended::Event,
        Some(Reason::Budget) => Ended::OutOfTime,
        Some(Reason::VoidedOut) => Ended::Fell,
        Some(Reason::NoRoute | Reason::Blocked) | None => Ended::NoRoute,
    }
}

/// The way away from the end Link is nearer to, by height, between the
/// floors at the foot and top.
pub fn way_from(link: f32, foot: f32, top: f32) -> Way {
    if (link - foot).abs() <= (link - top).abs() {
        Way::Up
    } else {
        Way::Down
    }
}

/// Whether Link at `link` already stands at the end `way` rides to, `foot`
/// and `top` being the floors there: as high as it within [`CLIMBED`] and
/// within [`CLIMB_REACH`] of it flat. Never for a climb under [`CLIMBED`]
/// tall.
pub fn at_end(way: Way, link: [f32; 3], foot: [f32; 3], top: [f32; 3]) -> bool {
    let end = match way {
        Way::Up => top,
        Way::Down => foot,
    };
    (top[1] - foot[1]).abs() >= CLIMBED
        && (link[1] - end[1]).abs() <= CLIMBED
        && flat(link, end) <= CLIMB_REACH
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

/// The climbs of `climbs` the planner links in `graph`, with a hash and
/// not `not` (the target), nearest `from` first (by their foot), at most
/// [`CLOSEST`].
pub fn nearest(climbs: &[Climb], graph: &Graph, from: [f32; 3], not: u64) -> Vec<Nearby> {
    let mut named: Vec<(f32, Nearby)> = (climbs.iter())
        .filter(|c| c.hash != Some(not) && graph.climb_ends(c).is_ok())
        .filter_map(|c| {
            let hash = c.hash?;
            let name = c.name.clone();
            Some((dist(from, c.foot), Nearby { name, hash }))
        })
        .collect();
    named.sort_by(|a, b| a.0.total_cmp(&b.0));
    named.into_iter().take(CLOSEST).map(|(_, n)| n).collect()
}

/// Why a `climb` rode nothing, before anything was pressed.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refused {
    /// The placement `hash` has no climb link. `why` says what it is
    /// instead when it is a climb kind: one the planner couldn't link, part
    /// of another climb, or one it holds none for. `nearest` are the linked
    /// climbs of the map nearest Link.
    NotAClimb {
        name: String,
        hash: u64,
        why: Option<String>,
        nearest: Vec<Nearby>,
    },
    /// Link already stands at the end `way` rides to.
    AlreadyAtEnd { name: String, hash: u64, way: Way },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (name, why, nearest) = match self {
            Self::AlreadyAtEnd { name, way, .. } => {
                let end = if *way == Way::Up { "top" } else { "foot" };
                return write!(f, "{name}: Link is already at its {end}");
            }
            Self::NotAClimb {
                name, why, nearest, ..
            } => (name, why, nearest),
        };
        match why {
            Some(why) => write!(f, "{name} is {why}")?,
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
        if let (None, Some(walk)) = (&self.ride, &self.walk) {
            return write!(f, "{} on the walk to where it starts: {walk}", self.ended);
        }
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
            Ended::NoRoute => write!(f, "no route to where it starts"),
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
        let why = why_not(
            placement,
            (&level.climbs, &graph),
            linked.and_then(Result::err),
        );
        let nearest = nearest(&level.climbs, &graph, link, hash);
        return Err(refused(placement, why, nearest).into());
    };
    if let Some(way) = way
        && at_end(way, link, foot.at, top.at)
    {
        let name = placement.name.clone();
        return Err(Refused::AlreadyAtEnd { name, hash, way }.into());
    }
    let way = way.unwrap_or_else(|| way_from(link[1], foot.at[1], top.at[1]));
    let (from, to) = match way {
        Way::Up => (foot.at, top.at),
        Way::Down => (top.at, foot.at),
    };
    let ride_for = allowance(top.at[1] - foot.at[1]);
    let mut drive = Drive::new(dev, input);
    drive.budget = BUDGET.saturating_sub(ride_for);
    let mounted = way == Way::Up && mounts(link, c.foot, foot.at[1]);
    let walk = if mounted {
        None
    } else {
        Some(drive.walk(&graph, from, ARRIVE)?)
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
        highest: here,
        foot: foot.at[1],
        top: top.at[1],
    };
    if let Some(went) = walk.filter(|w| w.result == Done::GaveUp) {
        return climbed(walked(&went), None, heights);
    }
    drive.budget = ride_for;
    let ride = drive.ride(to)?;
    let heights = Heights::of(&ride, foot.at[1], top.at[1]);
    climbed(ended(&ride, way, &heights), Some(ride), heights)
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

/// What `placement`, which has no climb link of its own, is when it is a
/// climb kind: a climb the planner couldn't link (`own`'s reason), part of
/// the climb of `climbs` that holds it when `graph` links that one, or one
/// it holds no linked climb for. None for any other kind.
fn why_not(
    placement: &Placement,
    (climbs, graph): (&[Climb], &Graph),
    own: Option<NoClimb>,
) -> Option<String> {
    if let Some(no) = own {
        return Some(format!("a climb the planner can't link: {no}"));
    }
    if !kinds::climbs(&placement.name) {
        return None;
    }
    let holder =
        (climbs.iter()).find(|c| c.holds(placement.pose.at) && graph.climb_ends(c).is_ok());
    Some(match holder.and_then(|c| c.hash) {
        Some(hash) => format!("part of the climb {hash}: give that one"),
        None => "a climb the planner holds no linked climb for".into(),
    })
}

/// The refusal for `placement`, which has no climb link: `why` it is none
/// when it is a climb kind, and the `nearest` climbs.
fn refused(placement: &Placement, why: Option<String>, nearest: Vec<Nearby>) -> Refused {
    Refused::NotAClimb {
        name: placement.name.clone(),
        hash: placement.hash.unwrap_or_default(),
        why,
        nearest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::graph::step_up;

    fn heights(start: f32, end: f32, lowest: f32) -> Heights {
        Heights {
            start,
            end,
            lowest,
            highest: start.max(end),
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
    fn a_ride_up_that_gained_a_metre_and_slid_back_to_its_start_fell() {
        let slid = Heights {
            highest: 103.0,
            ..heights(100.0, 100.2, 100.0)
        };
        assert_eq!(judged(Way::Up, &slid, false), Ended::Fell);
        assert!((slid.lost(Way::Up) - 2.8).abs() < 1e-3);
        // Under a metre up and back is a hold that never took.
        let less = Heights {
            highest: 100.8,
            ..heights(100.0, 100.2, 100.0)
        };
        assert_eq!(judged(Way::Up, &less, false), Ended::NoHold);
        // Reaching the top and stepping off it is no slide.
        let over = Heights {
            highest: 108.0,
            ..heights(100.0, 106.5, 100.0)
        };
        assert_eq!(judged(Way::Up, &over, false), Ended::Climbed);
    }

    fn ridden(start: f32, end: f32) -> Ride {
        Ride {
            start,
            end,
            lowest: start.min(end),
            highest: start.max(end),
            legs: 2,
            secs: 3.0,
            stopped: None,
            missed: false,
            timed_out: false,
        }
    }

    #[test]
    fn a_ride_ends_as_what_stopped_it_then_a_missed_hold_then_its_heights() {
        let ends = |ride: Ride, way| ended(&ride, way, &Heights::of(&ride, 100.0, 106.5));
        assert_eq!(ends(ridden(100.0, 106.0), Way::Up), Ended::Climbed);
        let stopped = |reason| Ride {
            stopped: Some(reason),
            ..ridden(100.0, 103.0)
        };
        assert_eq!(ends(stopped(Reason::LeftMap), Way::Up), Ended::LeftMap);
        assert_eq!(ends(stopped(Reason::Event), Way::Up), Ended::Event);
        assert_eq!(ends(stopped(Reason::VoidedOut), Way::Up), Ended::Fell);
        // A hold that missed at the top is no hold, even out of time.
        let missed = Ride {
            missed: true,
            timed_out: true,
            ..ridden(106.5, 106.5)
        };
        assert_eq!(ends(missed, Way::Down), Ended::NoHold);
        let late = Ride {
            timed_out: true,
            ..ridden(100.0, 103.0)
        };
        assert_eq!(ends(late, Way::Up), Ended::OutOfTime);
        assert_eq!(ends(ridden(100.0, 103.0), Way::Up), Ended::Stuck);
    }

    #[test]
    fn a_walk_that_gave_up_ends_as_its_own_reason() {
        let gave = |reason| Went {
            result: Done::GaveUp,
            reason: Some(reason),
            secs: 1.0,
            legs: 1,
            left: Some(4.0),
        };
        for (reason, ended) in [
            (Reason::NoRoute, Ended::NoRoute),
            (Reason::Blocked, Ended::NoRoute),
            (Reason::LeftMap, Ended::LeftMap),
            (Reason::Event, Ended::Event),
            (Reason::Budget, Ended::OutOfTime),
            (Reason::VoidedOut, Ended::Fell),
        ] {
            assert_eq!(walked(&gave(reason)), ended, "{reason}");
        }
    }

    #[test]
    fn a_way_to_an_end_link_stands_at_is_no_ride() {
        let (foot, top) = ([0.0, 100.0, 0.0], [0.0, 106.0, 1.0]);
        assert!(at_end(Way::Up, [0.0, 105.5, 1.0], foot, top));
        assert!(!at_end(Way::Down, [0.0, 105.5, 1.0], foot, top));
        assert!(at_end(Way::Down, [0.5, 100.2, 0.0], foot, top));
        assert!(!at_end(Way::Up, [0.5, 100.2, 0.0], foot, top));
        // Level with the top but across the room is not at it.
        assert!(!at_end(Way::Up, [9.0, 106.0, 1.0], foot, top));
    }

    #[test]
    fn a_link_on_the_floor_by_the_top_a_couple_of_metres_off_is_at_it() {
        // Live: Link at 0,106,32, the top's floor point 2 m away.
        let (foot, top) = ([0.0, 100.0, 31.0], [0.0, 106.0, 34.0]);
        assert!(at_end(Way::Up, [0.0, 106.0, 32.0], foot, top));
        assert!(!at_end(Way::Down, [0.0, 106.0, 32.0], foot, top));
        // A far ledge at the top's height is not the top.
        let far = [0.0, 106.0, 40.0];
        assert!(!at_end(Way::Up, [0.0, 106.0, 32.0], foot, far));
        // A climb under a metre tall is never refused this way.
        let step = ([0.0, 105.5, 34.0], [0.0, 106.0, 34.0]);
        assert!(!at_end(Way::Up, [0.0, 106.0, 32.0], step.0, step.1));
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

    /// A climb of `hash` up a 6 m rise at x, where the mesh has floor.
    fn rise(hash: u64, x: f32) -> Climb {
        Climb {
            foot: [x, 0.0, 4.0],
            top: [x, 6.0, 4.0],
            ..climb_at("Obj_FakeLadder", Some(hash), x)
        }
    }

    /// A floor at 0 and a ledge at 6 beside it, as the climbs of `rise` link.
    fn ledge() -> ounce_formats::NavMesh {
        use crate::nav::fixture::{mesh, quad};
        mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0), quad(0.0, 4.0, 4.0, 8.0, 6.0)])
    }

    #[test]
    fn a_refusal_lists_the_linked_climbs_but_the_target_nearest_first_at_most_five() {
        // 0 to 6 are linked, and the target is 3. 7 hangs far from any
        // floor, and the last has no hash.
        let mut climbs: Vec<Climb> = (0..7).map(|i| rise(i, 1.0 + i as f32 * 0.25)).collect();
        climbs.push(rise(7, 50.0));
        climbs.push(Climb {
            hash: None,
            ..rise(0, 1.0)
        });
        let floors = ledge();
        let graph = Graph::build(&floors, &[], step_up());
        assert!(graph.climb_ends(&climbs[3]).is_ok());
        assert_eq!(graph.climb_ends(&climbs[7]).err(), Some(NoClimb::Foot));
        let near = nearest(&climbs, &graph, [0.0, 0.0, 4.0], 3);
        let hashes: Vec<u64> = near.iter().map(|n| n.hash).collect();
        assert_eq!(
            hashes,
            [0, 1, 2, 4, 5],
            "no target, no unlinked, no unnamed"
        );
    }

    #[test]
    fn a_refusal_says_what_the_placement_is_and_the_nearest() {
        let pot = crate::nav::fixture::turned("Obj_FakePot", Some(7), [0.0; 3], [0.0; 3]);
        let near = vec![Nearby {
            name: "Obj_FakeLadder".into(),
            hash: 9,
        }];
        let plain = refused(&pot, None, near);
        assert_eq!(
            plain.to_string(),
            "Obj_FakePot isn't a ladder or a climbable wall. Nearest climbs: \
             Obj_FakeLadder 9"
        );
        let linked = refused(
            &pot,
            why_not(
                &pot,
                (&[], &Graph::build(&ledge(), &[], step_up())),
                Some(NoClimb::Top),
            ),
            vec![],
        );
        assert_eq!(
            linked.to_string(),
            "Obj_FakePot is a climb the planner can't link: no floor at its top"
        );
        let json = serde_json::to_value(&plain).unwrap();
        assert_eq!(json["refused"], "not_a_climb");
        assert_eq!(json["nearest"][0]["hash"], 9);
    }

    #[test]
    fn a_climb_kind_with_no_entry_is_part_of_a_linked_climb_or_has_none() {
        use crate::nav::fixture::turned;
        let floors = ledge();
        let graph = Graph::build(&floors, &[], step_up());
        let upper = turned("Obj_FakeLadder", Some(8), [1.0, 4.0, 4.0], [0.0; 3]);
        let stack = [rise(9, 1.0)];
        let part = why_not(&upper, (&stack, &graph), None).unwrap();
        assert_eq!(part, "part of the climb 9: give that one");
        let none = why_not(&upper, (&[], &graph), None).unwrap();
        assert_eq!(none, "a climb the planner holds no linked climb for");
        let away = [rise(9, 30.0)];
        assert_eq!(why_not(&upper, (&away, &graph), None).unwrap(), none);
        // A holder the planner can't link is not named.
        let unlinked = turned("Obj_FakeLadder", Some(8), [50.0, 4.0, 4.0], [0.0; 3]);
        let hung = [rise(9, 50.0)];
        assert!(graph.climb_ends(&hung[0]).is_err());
        assert_eq!(why_not(&unlinked, (&hung, &graph), None).unwrap(), none);
        let pot = turned("Obj_FakePot", Some(7), [1.0, 4.0, 4.0], [0.0; 3]);
        assert_eq!(why_not(&pot, (&stack, &graph), None), None);
        let said = refused(&upper, Some(part), vec![]).to_string();
        assert_eq!(said, "Obj_FakeLadder is part of the climb 9: give that one");
    }

    #[test]
    fn a_way_to_the_end_link_is_at_is_refused_in_words_and_json() {
        let refused = Refused::AlreadyAtEnd {
            name: "Obj_FakeLadder".into(),
            hash: 3,
            way: Way::Up,
        };
        assert_eq!(
            refused.to_string(),
            "Obj_FakeLadder: Link is already at its top"
        );
        let down = Refused::AlreadyAtEnd {
            name: "Obj_FakeLadder".into(),
            hash: 3,
            way: Way::Down,
        };
        assert!(down.to_string().ends_with("already at its foot"));
        let json = serde_json::to_value(&refused).unwrap();
        assert_eq!(json["refused"], "already_at_end");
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
        assert_eq!(
            says(Ended::Stuck, Way::Up),
            "stuck: up 3.5 m, then no further"
        );
        assert_eq!(says(Ended::LeftMap, Way::Up), "left map after 3.5 m up");
        assert_eq!(says(Ended::Event, Way::Down), "event after 3.5 m down");
    }

    #[test]
    fn each_ending_has_its_word_and_its_json() {
        for (ended, word, json) in [
            (Ended::Climbed, "climbed", "climbed"),
            (Ended::NoHold, "no hold", "no-hold"),
            (Ended::Fell, "fell", "fell"),
            (Ended::NoRoute, "no route", "no-route"),
            (Ended::OutOfTime, "out of time", "out-of-time"),
            (Ended::Stuck, "stuck", "stuck"),
            (Ended::LeftMap, "left map", "left-map"),
            (Ended::Event, "event", "event"),
        ] {
            assert_eq!(ended.to_string(), word);
            assert_eq!(serde_json::to_value(ended).unwrap(), json);
        }
    }

    #[test]
    fn a_walk_that_gave_up_is_the_line_with_its_own_reason() {
        let went = Went {
            result: Done::GaveUp,
            reason: Some(Reason::LeftMap),
            secs: 1.0,
            legs: 0,
            left: None,
        };
        let said = Climbed {
            walk: Some(went),
            ..done(Ended::LeftMap, Way::Up)
        };
        assert_eq!(
            said.to_string(),
            format!("left map on the walk to where it starts: {went}")
        );
    }

    #[test]
    fn a_way_reads_as_its_word() {
        for (way, word) in [(Way::Up, "\"up\""), (Way::Down, "\"down\"")] {
            assert_eq!(serde_json::to_string(&way).unwrap(), word);
            assert_eq!(serde_json::from_str::<Way>(word).unwrap(), way);
        }
    }
}
