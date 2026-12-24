//! How a climb is judged: the pure part of `dev climb`, from the heights a
//! ride read to the word it ended as.

use std::fmt;
use std::time::Duration;

use ounce_formats::vec3::flat;
use serde::Serialize;

use super::{BUDGET, Way};
use crate::nav::drive::{CLIMBED, Ride, ride_secs};
use crate::nav::went::{Reason, Went};
use zootr_derive::nav::graph::CLIMB_REACH;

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
/// is, in m.
const MOUNT: f32 = 1.5;
/// How far above the floor at its foot he must be for that, in m.
const BLOCK: f32 = 0.5;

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
    pub(super) fn gained(&self, way: Way) -> f32 {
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
    pub(super) fn lost(&self, way: Way) -> f32 {
        let slid = if self.slid(way) {
            self.highest - self.end
        } else {
            0.0
        };
        (self.floor(way) - self.lowest).max(slid).max(0.0)
    }
}

/// How a ride that read `heights` ended, `timed_out` when its budget did.
fn judged(way: Way, heights: &Heights, timed_out: bool) -> Ended {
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
        // A climb's walk never warps, so nothing throws it back.
        Some(Reason::NoRoute | Reason::Blocked | Reason::ThrownBack) | None => Ended::NoRoute,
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

/// How long a ride of `rise` m gets: what its legs take, settles and all,
/// and its grace, at most [`BUDGET`].
pub fn allowance(rise: f32) -> Duration {
    Duration::from_secs_f32(ride_secs(rise) + GRACE).min(BUDGET)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::went::Done;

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
        // 5 s of height, four legs of 1 s settles, and the grace.
        assert_eq!(allowance(7.0), Duration::from_secs(14));
        assert_eq!(allowance(-7.0), Duration::from_secs(14));
        assert_eq!(allowance(500.0), BUDGET);
    }

    #[test]
    fn a_long_ride_gets_the_settles_around_each_leg() {
        // Down the 14.5 m ladder of the adult Gerudo Fortress, each leg
        // pushed 1.5 s between two 0.5 s settles and sank 2.1 m: 10.5 m in
        // five legs, then the 15.4 s it was allowed ran out (2026-12-06).
        // Its seven legs, six full and one of 1.9 m, leave the whole grace.
        let legs = 6.0 * 2.5 + 1.9 / 1.4 + 1.0;
        let allowed = allowance(14.5).as_secs_f32();
        assert!(allowed + 0.01 >= legs + GRACE, "{allowed}");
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
}
