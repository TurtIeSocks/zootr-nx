//! A ride up or down one climb, with the legs a route's climb takes.

use std::time::Instant;

use anyhow::Result;
use serde::Serialize;

use super::{CLIMBED, Drive, OFF_CLIMB, SPEED, Sense, Via, lean_via, stuck, unheld};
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
    /// His lowest height at any look.
    pub lowest: f32,
    pub legs: u32,
    pub secs: f32,
    /// A map load, an event, or a fall the game put him back from.
    pub stopped: Option<Reason>,
    /// The budget ran out.
    pub timed_out: bool,
}

impl<S: Sense, I: Input> Drive<'_, S, I> {
    /// Ride the climb whose other end is `to`, from where Link stands, until
    /// he is within reach of that end's height, a leg that moved him
    /// nowhere has come twice, or the budget is out. Up steers at `to`, and
    /// down takes hold at the top first, as a route's climb does.
    pub fn ride(&mut self, to: [f32; 3]) -> Result<Ride> {
        let begun = Instant::now();
        let map = self.sense.state()?.map;
        let first = self.sense.link()?[1];
        let up = to[1] > first;
        let mut ride = Ride {
            start: first,
            end: first,
            lowest: first,
            legs: 0,
            secs: 0.0,
            stopped: None,
            timed_out: false,
        };
        let (mut held, mut missed, mut stalls) = (false, false, 0);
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
            let on = if held { OFF_CLIMB } else { CLIMBED };
            let reached = (here[1] - to[1]).abs() <= on || (up && here[1] > to[1]);
            if ride.stopped.is_some() || reached || stalls >= STALLS {
                break;
            }
            if begun.elapsed() >= self.budget {
                ride.timed_out = true;
                break;
            }
            let above = here[1] - to[1] > on;
            if above && !held {
                self.take_hold(to)?;
                held = true;
                continue;
            }
            let secs = lean_via(here, to, Via::Climb(None));
            let down = held && above && !missed;
            self.leg(to, secs, down, None)?;
            ride.legs += 1;
            let now = self.sense.link()?;
            let state = self.sense.state()?;
            if voided(here, now, secs * SPEED) && !state.loading && state.map == map {
                ride.stopped = Some(Reason::VoidedOut);
            }
            if down && unheld(here, now) {
                missed = true;
            }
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
