//! A warp: Link moved to a spot, and again until he stays there, turned
//! to a yaw when the warp has one.

use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use super::{Dev, Request, TICK};
use crate::checks::flat;
use crate::live::{self, Memory};

/// How long a warp gets to hold, how long it's given before looking, and
/// how near the spot Link must stand, measured flat.
const HOLD: Duration = Duration::from_secs(15);
const STAY: Duration = Duration::from_millis(500);
const HELD: f32 = 1.0;
/// How far off the spot Link may settle, a step down a slope or off a
/// ledge's lip, and still count as there when he settles in the same place
/// twice: the walk after a warp reaches its goal from it.
const SETTLED: f32 = 3.0;

impl<M: Memory> Dev<M> {
    /// Move Link to `at`, and again until he stays: right after some maps
    /// load, the game puts him back where he arrived. He keeps his facing.
    pub fn warp(&self, at: [f32; 3]) -> Result<&'static str> {
        self.warp_facing(at, None)
    }

    /// [`Dev::warp`], turning him to `yaw` (0 facing `+z`) when there's one.
    /// The hook turns him over the frames after he lands.
    pub fn warp_facing(&self, at: [f32; 3], yaw: Option<f32>) -> Result<&'static str> {
        let start = Instant::now();
        let mut before = None;
        loop {
            let tried = self.ask(&Request::Warp(at, yaw)).and_then(|done| {
                std::thread::sleep(STAY);
                Ok((done, self.link()?))
            });
            match tried {
                Ok((done, here)) if stayed(at, here, before) => return Ok(done),
                Ok((_, here)) if start.elapsed() < HOLD => before = Some(here),
                Err(e) if !live::is_final(&e) && start.elapsed() < HOLD => std::thread::sleep(TICK),
                Ok((_, here)) => bail!("Link didn't stay at {at:?}, he stands at {here:?}"),
                Err(e) => return Err(e),
            }
        }
    }
}

/// Whether Link, warped to `at`, stands there: on the spot, or settled
/// within [`SETTLED`] of it where the last try left him too.
fn stayed(at: [f32; 3], here: [f32; 3], before: Option<[f32; 3]>) -> bool {
    let settled = before.is_some_and(|b| flat(b, here) <= HELD);
    flat(here, at) <= HELD || (settled && flat(here, at) <= SETTLED)
}

#[cfg(test)]
mod tests {
    use std::mem::offset_of;

    use zootr_hook::{MAILBOX, Mailbox, Outcome};

    use super::*;
    use core::f32::consts::FRAC_PI_2;

    use crate::dev::floats;
    use crate::dev::tests::hooked;

    /// Memory past its deadline.
    struct Late;

    impl Memory for Late {
        fn read(&self, _: u64, _: usize) -> Result<Vec<u8>> {
            Err(live::OutOfTime.into())
        }

        fn write(&self, _: u64, _: &[u8]) -> Result<()> {
            Err(live::OutOfTime.into())
        }
    }

    #[test]
    fn a_warp_out_of_time_is_not_tried_again() {
        let dev = Dev {
            game: Late,
            global: 0,
            main: 0,
        };
        let start = Instant::now();
        assert!(dev.warp([0.0; 3]).unwrap_err().is::<live::OutOfTime>());
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_warp_sends_its_facing_and_nan_for_none() {
        let dev = hooked();
        let mail = dev.main + u64::from(MAILBOX);
        let read = |field: usize, n| dev.game.read(mail + field as u64, n).unwrap();
        let at = [1.0, 2.0, 3.0];
        assert_eq!(
            dev.send(&Request::Warp(at, Some(FRAC_PI_2))).unwrap(),
            Outcome::Done
        );
        assert_eq!(floats::<3>(&read(offset_of!(Mailbox, at), 12)), at);
        let [x, z] = floats::<2>(&read(offset_of!(Mailbox, facing), 8));
        assert!((x - 1.0).abs() < 1e-6 && z.abs() < 1e-6, "{x} {z}");
        dev.send(&Request::Warp(at, None)).unwrap();
        assert!(
            floats::<2>(&read(offset_of!(Mailbox, facing), 8))
                .iter()
                .all(|f| f.is_nan())
        );
    }

    #[test]
    fn a_warp_settled_a_step_off_its_spot_twice_stayed() {
        let at = [0.0, 0.0, 0.0];
        let off = [2.8, -0.5, 0.0];
        assert!(!stayed(at, off, None), "once could be a slide still going");
        assert!(stayed(at, off, Some([2.6, -0.4, 0.3])));
        assert!(!stayed(at, off, Some([1.0, 0.0, 0.0])), "still sliding");
        let arrival = [40.0, 0.0, 0.0];
        assert!(
            !stayed(at, arrival, Some(arrival)),
            "put back where he arrived"
        );
    }

    #[test]
    fn a_warp_holds_by_the_flat_distance() {
        assert_eq!(flat([0.0, 9.0, 0.0], [3.0, 0.0, 4.0]), 5.0);
        assert!(flat([1.0, 2.0, 3.0], [1.5, 0.5, 3.0]) <= HELD);
    }
}
