//! A ride up or down one climb, with the legs a route's climb takes.

use std::thread::sleep;
use std::time::Instant;

use anyhow::Result;
use serde::Serialize;

use super::{CLIMBED, Drive, OFF_CLIMB, SPEED, Sense, TAP_MS, Via, lean_via, millis, stuck};
use crate::nav::shove::voided;
use crate::nav::went::Reason;
use crate::play::Input;

/// How many legs in a row that move him nowhere end a ride.
const STALLS: usize = 2;

/// A ride: the heights Link stood at, and why it stopped short, if it did.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Ride {
    pub start: f32,
    pub end: f32,
    /// His lowest and highest height at any look.
    pub lowest: f32,
    pub highest: f32,
    pub legs: u32,
    pub secs: f32,
    /// A map load, an event, or a fall the game put him back from.
    pub stopped: Option<Reason>,
    /// A leg down that never took hold: the game offered no way down.
    pub missed: bool,
    /// The budget ran out.
    pub timed_out: bool,
}

impl<S: Sense, I: Input> Drive<'_, S, I> {
    /// Ride the climb whose other end is `to`, from where Link stands, until
    /// he is within reach of that end's height, a leg down misses its hold,
    /// two legs in a row have moved him nowhere, or the budget is out. It
    /// takes the legs a route's climb takes.
    pub fn ride(&mut self, to: [f32; 3]) -> Result<Ride> {
        let begun = Instant::now();
        let map = self.sense.state()?.map;
        let first = self.sense.link()?[1];
        let up = to[1] > first;
        let mut ride = Ride {
            start: first,
            end: first,
            lowest: first,
            highest: first,
            legs: 0,
            secs: 0.0,
            stopped: None,
            missed: false,
            timed_out: false,
        };
        let (mut hold, mut stalls) = (Hold::new(0), 0);
        loop {
            let state = self.sense.state()?;
            if state.loading || state.map != map {
                ride.stopped = Some(Reason::LeftMap);
            } else if state.event {
                ride.stopped = Some(Reason::Event);
            }
            let here = self.sense.link()?;
            ride.end = here[1];
            ride.lowest = ride.lowest.min(here[1]);
            ride.highest = ride.highest.max(here[1]);
            let reached = (here[1] - to[1]).abs() <= hold.on() || (up && here[1] > to[1]);
            if ride.stopped.is_some() || ride.missed || reached || stalls >= STALLS {
                break;
            }
            if begun.elapsed() >= self.budget {
                ride.timed_out = true;
                break;
            }
            let via = Via::Climb(None);
            let Leg::Pushed { secs, now } = self.climb_leg(here, to, via, &mut hold, None)? else {
                continue;
            };
            ride.legs += 1;
            let state = self.sense.state()?;
            if voided(here, now, secs * SPEED) && !state.loading && state.map == map {
                ride.stopped = Some(Reason::VoidedOut);
            }
            ride.missed = hold.missed;
            stalls = if stuck(here, now, secs * SPEED) {
                stalls + 1
            } else {
                0
            };
        }
        ride.secs = begun.elapsed().as_secs_f32();
        Ok(ride)
    }
    /// Onto the climb down to `foot` from its top: facing it at its edge,
    /// the game offers "A Climb Down". At the Well ladder it did 0.8 m
    /// from the top's waypoint, not 0.9 m, and Link stops at the edge
    /// (Mac, 2026-11-18), so he steps up to it first.
    fn take_hold(&mut self, foot: [f32; 3]) -> Result<()> {
        self.face(foot)?;
        self.steer(foot, TAP_MS)?;
        self.input.press("A")?;
        sleep(self.settle);
        Ok(())
    }

    /// One leg from `here` toward `target`, reached `via`: on a climb down
    /// from above, first take hold, then push the stick down, else steer at
    /// it, with `dash` held along with the stick. A leg down that sank under
    /// [`OFF_CLIMB`] marks the `hold` missed. A route's legs and a ride's
    /// both take it, so a tuning of one is the other's.
    pub(super) fn climb_leg(
        &mut self,
        here: [f32; 3],
        target: [f32; 3],
        via: Via,
        hold: &mut Hold,
        dash: Option<&str>,
    ) -> Result<Leg> {
        let below = here[1] - target[1] > hold.on();
        if via.is_climb() && below && !hold.taken {
            self.take_hold(target)?;
            hold.taken = true;
            return Ok(Leg::Held);
        }
        let secs = lean_via(here, target, via);
        let down = hold.taken && below && !hold.missed;
        if down {
            // On the climb, down climbs down: steered at the foot, Link
            // hung on the Well ladder until the budget ran out (Mac,
            // 2026-11-18).
            self.push("LDown", millis(secs))?;
        } else {
            self.steer_with(target, millis(secs), dash)?;
        }
        let now = self.sense.link()?;
        hold.missed |= down && unheld(here, now);
        Ok(Leg::Pushed { secs, now })
    }
}

/// Whether a leg down a climb from `before` to `after` sank under
/// [`OFF_CLIMB`]: no "A Climb Down" there, as the Kokiri Forest vines run up
/// beside their ledge, 3.2 m over the floor at their foot (Mac,
/// 2026-11-18).
fn unheld(before: [f32; 3], after: [f32; 3]) -> bool {
    before[1] - after[1] < OFF_CLIMB
}

/// Link's hold on the climb that waypoint `at` (an index into the route, 0
/// for a lone ride) is the far end of: whether he took hold at its top, and whether that missed, so he drops
/// to its foot instead.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hold {
    pub at: usize,
    pub taken: bool,
    pub missed: bool,
}

impl Hold {
    pub fn new(at: usize) -> Self {
        Self {
            at,
            taken: false,
            missed: false,
        }
    }

    /// This hold for waypoint `next`: a fresh one when it is another's.
    pub fn of(self, next: usize) -> Self {
        if self.at == next {
            self
        } else {
            Self::new(next)
        }
    }

    /// How near in height the climb's far end is reached.
    pub fn on(self) -> f32 {
        if self.taken { OFF_CLIMB } else { CLIMBED }
    }
}

/// What one leg of a walk or a ride did.
pub(super) enum Leg {
    /// Link took hold at the top of a climb down: no push yet.
    Held,
    /// A push of `secs` s, which left him at `now`.
    Pushed { secs: f32, now: [f32; 3] },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::climb::Climb;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::{Graph, step_up};
    use crate::nav::sim;

    /// Link at the foot of a climb 6 m tall, facing it, with the wall it
    /// stands on 0.4 m ahead.
    fn foot() -> (sim::Eyes, sim::Hands) {
        let (eyes, hands) = sim::start([0.0, 100.0, 0.0], 0.0);
        eyes.0.borrow_mut().walls = vec![[-1.0, 0.4, 1.0, 1.0]];
        (eyes, hands)
    }

    const TOP: [f32; 3] = [0.0, 106.0, 0.5];

    #[test]
    fn a_ride_up_steers_at_the_top_until_he_is_there() {
        let (eyes, mut hands) = foot();
        eyes.0.borrow_mut().after_push = Some(Box::new(|w| w.at[1] += 3.0));
        let ride = sim::drive(&eyes, &mut hands).ride(TOP).unwrap();
        assert_eq!((ride.start, ride.end, ride.legs), (100.0, 106.0, 2));
        assert_eq!((ride.stopped, ride.timed_out), (None, false));
        assert!(
            eyes.0.borrow().pushes.iter().all(|(d, _)| d == "up"),
            "{:?}",
            eyes.0.borrow().pushes
        );
    }

    #[test]
    fn a_ride_down_takes_hold_at_the_top_then_holds_the_stick_down() {
        let (eyes, mut hands) = foot();
        eyes.0.borrow_mut().at[1] = 106.0;
        eyes.0.borrow_mut().after_push = Some(Box::new(|w| w.at[1] -= 3.0));
        let ride = sim::drive(&eyes, &mut hands)
            .ride([0.0, 100.0, 0.5])
            .unwrap();
        assert_eq!((ride.start, ride.end, ride.lowest), (106.0, 100.0, 100.0));
        let world = eyes.0.borrow();
        assert!(
            world.presses.contains(&"A".to_string()),
            "{:?}",
            world.presses
        );
        assert_eq!(world.pushes.last().unwrap().0, "LDown");
    }

    #[test]
    fn a_missed_hold_down_ends_the_ride_without_walking_off() {
        let (eyes, mut hands) = foot();
        eyes.0.borrow_mut().at[1] = 106.0;
        let ride = sim::drive(&eyes, &mut hands)
            .ride([0.0, 100.0, 0.5])
            .unwrap();
        assert_eq!((ride.legs, ride.missed, ride.end), (1, true, 106.0));
        // Held at the top, one push down, and no steering toward the foot.
        let world = eyes.0.borrow();
        assert_eq!(world.pushes.iter().filter(|(d, _)| d == "LDown").count(), 1);
        assert_eq!(world.pushes.last().unwrap().0, "LDown");
    }

    #[test]
    fn a_wall_that_never_takes_hold_ends_the_ride_after_two_legs() {
        let (eyes, mut hands) = foot();
        let ride = sim::drive(&eyes, &mut hands).ride(TOP).unwrap();
        assert_eq!((ride.legs, ride.end, ride.timed_out), (2, 100.0, false));
    }

    #[test]
    fn a_ride_out_of_time_says_so() {
        let (eyes, mut hands) = foot();
        let mut drive = sim::drive(&eyes, &mut hands);
        drive.budget = std::time::Duration::ZERO;
        let ride = drive.ride(TOP).unwrap();
        assert_eq!((ride.legs, ride.timed_out), (0, true));
    }

    #[test]
    fn a_load_ends_the_ride() {
        let (eyes, mut hands) = foot();
        eyes.0.borrow_mut().after_push = Some(Box::new(|w| w.map = "Other".into()));
        let ride = sim::drive(&eyes, &mut hands).ride(TOP).unwrap();
        assert_eq!(ride.stopped, Some(Reason::LeftMap));
    }

    /// A 6 m climb between a floor at 100 and a ledge at 106, and a walk from `from` to `to` on it.
    fn walked_on_the_climb(
        from: [f32; 3],
        to: [f32; 3],
        on_push: fn(&mut sim::World),
    ) -> (crate::nav::went::Went, sim::Eyes) {
        let (eyes, mut hands) = sim::start(from, 0.0);
        eyes.0.borrow_mut().after_push = Some(Box::new(on_push));
        let floors = mesh(&[
            quad(0.0, -3.0, 2.0, 0.2, 100.0),
            quad(0.0, 0.6, 2.0, 4.0, 106.0),
        ]);
        let ladder = Climb {
            name: "Obj_FakeLadder".into(),
            hash: Some(9),
            foot: [1.0, 100.0, 0.4],
            top: [1.0, 106.0, 0.4],
            out: [0.0, 1.0],
            half: 0.1,
            ladder: true,
        };
        let graph = Graph::build(&floors, &[], step_up()).with_climbs(&[ladder], None);
        let went = sim::drive(&eyes, &mut hands).walk(&graph, to, 1.0).unwrap();
        (went, eyes)
    }

    /// Link on the wall climbs 3 m with each push, as far as the ledge.
    fn climbs_up(w: &mut sim::World) {
        let near = (w.at[2] - 0.4).abs() < 0.6;
        if near && w.pushes.last().is_some_and(|(d, _)| d != "LDown") {
            w.at[1] = (w.at[1] + 3.0).min(106.0);
        }
    }

    #[test]
    fn a_walk_up_a_climb_steers_up_it_and_goes_on_from_the_top() {
        let (went, eyes) = walked_on_the_climb([1.0, 100.0, -2.0], [1.0, 106.0, 2.5], climbs_up);
        assert_eq!(went.result, crate::nav::went::Done::Arrived, "{went}");
        let world = eyes.0.borrow();
        assert_eq!(world.at[1], 106.0);
        assert!(
            world.pushes.iter().all(|(d, _)| d != "LDown"),
            "{:?}",
            world.pushes
        );
        assert!(
            !world.presses.contains(&"A".to_string()),
            "{:?}",
            world.presses
        );
    }

    #[test]
    fn a_walk_down_a_climb_takes_hold_then_pushes_down_to_the_foot() {
        let (went, eyes) = walked_on_the_climb([1.0, 106.0, 2.5], [1.0, 100.0, -2.0], |w| {
            if w.pushes.last().is_some_and(|(d, _)| d == "LDown") {
                w.at[1] = (w.at[1] - 3.0).max(100.0);
            }
        });
        assert_eq!(went.result, crate::nav::went::Done::Arrived, "{went}");
        let world = eyes.0.borrow();
        assert!(
            world.presses.contains(&"A".to_string()),
            "{:?}",
            world.presses
        );
        let down = world.pushes.iter().filter(|(d, _)| d == "LDown").count();
        assert_eq!(down, 2, "{:?}", world.pushes);
    }

    #[test]
    fn a_walk_down_whose_hold_misses_steers_on_to_the_foot_as_it_always_did() {
        // The game offers no way down: the stick down moves him nowhere, and
        // a push at the foot walks him off the ledge.
        let (went, eyes) = walked_on_the_climb([1.0, 106.0, 2.5], [1.0, 100.0, -2.0], |w| {
            let pressed_down = w.pushes.iter().any(|(d, _)| d == "LDown");
            if pressed_down && w.pushes.last().is_some_and(|(d, _)| d != "LDown") {
                w.at[1] = 100.0;
            }
        });
        assert_eq!(went.result, crate::nav::went::Done::Arrived, "{went}");
        let pushes = &eyes.0.borrow().pushes;
        let missed = pushes.iter().position(|(d, _)| d == "LDown").unwrap();
        assert!(
            pushes[missed + 1..].iter().all(|(d, _)| d != "LDown"),
            "{pushes:?}"
        );
        assert!(
            missed + 1 < pushes.len(),
            "steered on after the miss: {pushes:?}"
        );
    }
}
