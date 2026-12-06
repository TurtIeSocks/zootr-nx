//! A ride up or down one climb, with the legs a route's climb takes.

use std::time::Instant;

use anyhow::Result;
use serde::Serialize;

use super::{Drive, Hold, Leg, SPEED, Sense, Via, stuck};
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
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn a_leg_down_that_sank_nowhere_ends_the_ride_with_no_hold_and_no_walk_off_the_ledge() {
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
}
