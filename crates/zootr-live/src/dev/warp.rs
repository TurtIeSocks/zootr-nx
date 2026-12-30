//! A warp: Link moved to a spot, and again until he stays there, turned
//! to a yaw when the warp has one. A warp beside a thing or onto a point
//! then watches him for the game throwing him back.

use std::fmt;
use std::time::Duration;

use anyhow::Result;
use ounce_formats::vec3::{dist, flat};

use super::stand::FELL;
use super::{Dev, Request, TICK};
use crate::live::{self, Memory};
use crate::nav::here;
use crate::time;

/// How long a warp gets to hold, how long it's given before looking, and
/// how near the spot Link must stand, measured flat.
const HOLD: Duration = Duration::from_secs(15);
const STAY: Duration = Duration::from_millis(500);
const HELD: f32 = 1.0;
/// How far under the spot Link is after [`STAY`] when he's falling, in m:
/// past the drop every warp ends with, short of the 1.1 m he had fallen in
/// Ganon's Castle (other machine, 2026-12-30).
const SINKING: f32 = 0.8;
/// How far off the spot Link may settle, a step down a slope or off a
/// ledge's lip, and still count as there when he settles in the same place
/// twice: the walk after a warp reaches its goal from it.
const SETTLED: f32 = 3.0;
/// How long Link is watched after a warp holds: the game threw him back
/// off the Kokiri Forest ledge chest 0.85 to 0.97 s after it held, in one
/// step to the arrival 93 m off (Mac, 2026-12-03).
const WATCH: Duration = Duration::from_millis(1500);
/// How far off the spot, measured flat, Link stands once thrown back: past
/// what a held warp settles at ([`SETTLED`]). A good warp hadn't moved
/// at all 3 s after it held, and a fall to a floor 3.7 m down was 0.5 m
/// off.
const THROWN: f32 = SETTLED + HELD;
/// How far above the spot he stands once thrown back: he lands at it, can
/// only fall from there, and never climbs a step this tall by himself.
const RISEN: f32 = 2.0;

/// Link didn't stay where he was warped: a typed failure of [`Dev::warp`].
#[derive(Debug)]
pub struct Slid {
    at: [f32; 3],
    here: [f32; 3],
}

impl fmt::Display for Slid {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self { at, here } = self;
        write!(f, "Link didn't stay at {at:?}, he stands at {here:?}")
    }
}

impl std::error::Error for Slid {}

impl<M: Memory> Dev<M> {
    /// Move Link to `at`, and again until he stays: right after some maps
    /// load, the game puts him back where he arrived, or a room far from
    /// there has no floor yet and he falls through it. He keeps his facing.
    pub fn warp(&self, at: [f32; 3]) -> Result<&'static str> {
        self.warp_facing(at, None)
    }

    /// [`Dev::warp`], turning him to `yaw` (0 facing `+z`) when there's one.
    /// The hook turns him over the frames after he lands.
    pub fn warp_facing(&self, at: [f32; 3], yaw: Option<f32>) -> Result<&'static str> {
        let start = time::now();
        let mut before = None;
        loop {
            let tried = self.ask(&Request::Warp(at, yaw)).and_then(|done| {
                time::sleep(STAY);
                Ok((done, self.landed(at)?))
            });
            match tried {
                Ok((done, here)) if stayed(at, here, before) => return Ok(done),
                Ok((_, here)) if time::since(start) < HOLD => before = Some(here),
                Err(e) if !live::is_final(&e) && time::since(start) < HOLD => time::sleep(TICK),
                Ok((_, here)) => return Err(Slid { at, here }.into()),
                Err(e) => return Err(e),
            }
        }
    }

    /// Where Link is after a warp to `at`: where his fall ends, when he's
    /// falling from it.
    fn landed(&self, at: [f32; 3]) -> Result<[f32; 3]> {
        let here = self.link()?;
        match at[1] - here[1] > SINKING {
            true => here::settled(self),
            false => Ok(here),
        }
    }

    /// Watch Link a moment after a warp to `at` held: where he stands if
    /// the game throws him back off it, else `None`.
    pub fn thrown_back(&self, at: [f32; 3]) -> Result<Option<[f32; 3]>> {
        let start = time::now();
        loop {
            let here = self.link()?;
            let in_water = || Ok(live::swim::swim(self.game(), self.main)?.in_water());
            if thrown(at, here, in_water)? {
                return Ok(Some(here));
            }
            if time::since(start) >= WATCH {
                return Ok(None);
            }
            time::sleep(TICK);
        }
    }
}

/// Whether Link, warped to `at`, has been thrown back to `here`: far off
/// it, or above it. A fall to a floor below is no throw, nor is floating
/// straight up in water, which `in_water` is asked only for that.
fn thrown(at: [f32; 3], here: [f32; 3], in_water: impl FnOnce() -> Result<bool>) -> Result<bool> {
    let off = flat(here, at);
    if off > THROWN || here[1] - at[1] <= RISEN {
        return Ok(off > THROWN);
    }
    Ok(off > HELD || !in_water()?)
}

/// Whether Link, warped to `at`, stands there: on the spot, or settled
/// within [`SETTLED`] of it where the last try left him too. One who fell
/// off it stands there only once two tries end the same.
fn stayed(at: [f32; 3], here: [f32; 3], before: Option<[f32; 3]>) -> bool {
    let again = |off: fn([f32; 3], [f32; 3]) -> f32| before.is_some_and(|b| off(b, here) <= HELD);
    let near = flat(here, at) <= HELD || (again(flat) && flat(here, at) <= SETTLED);
    near && (at[1] - here[1] <= FELL || again(dist))
}

#[cfg(test)]
mod tests {
    use std::mem::offset_of;
    use std::time::Instant;

    use zootr_hook::{Mailbox, Outcome};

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
        let dev = Dev::unchecked(
            Late,
            crate::dev::tests::fake_main(zootr_game::game::Release::V111),
        );
        let start = Instant::now();
        assert!(dev.warp([0.0; 3]).unwrap_err().is::<live::OutOfTime>());
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_warp_sends_its_facing_and_nan_for_none() {
        let dev = hooked();
        let mail = dev.mailbox();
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

    /// Ganon's Castle's barrier pots, their room not loaded yet (other
    /// machine, 2026-12-30).
    #[test]
    fn a_warp_that_fell_through_its_floor_is_tried_again() {
        let at = [-1.2, 105.4, -18.6];
        assert!(stayed(at, [-1.2, 104.9, -18.6], None), "its own drop");
        assert!(!stayed(at, [-1.2, 80.0, -18.6], None));
        assert!(!stayed(at, [-1.2, 60.0, -18.6], Some([-1.2, 80.0, -18.6])));
        // Its floor is that far down: every try ends there.
        assert!(stayed(at, [-1.2, 80.0, -18.6], Some([-1.2, 80.2, -18.6])));
    }

    #[test]
    fn a_warp_is_thrown_back_far_off_or_above_its_spot_and_a_fall_is_no_throw() {
        let at = [-133.0, 123.9, -16.2];
        let thrown = |at, here| super::thrown(at, here, || Ok(false)).unwrap();
        assert!(thrown(at, [-45.9, 118.4, 15.5]), "back at the arrival");
        assert!(!thrown(at, at));
        assert!(!thrown(at, [-130.2, 123.4, -16.2]), "settled off a lip");
        assert!(!thrown(at, [-132.5, 100.0, -16.2]), "fell to a floor below");
        assert!(thrown(at, [-133.0, 127.0, -16.2]), "put back up a ledge");
    }

    /// Zora's Domain's pool (player run, 2026-12-07).
    #[test]
    fn a_warp_under_water_floats_up_and_is_not_thrown_back() {
        let at = [10.3, 93.0, -14.0];
        let wet = |here| thrown(at, here, || Ok(true)).unwrap();
        assert!(!wet([10.3, 95.2, -14.0]));
        assert!(wet([13.8, 95.2, -14.0]), "moved aside too");
        assert!(wet([40.0, 95.2, -14.0]), "back at the arrival");
        assert!(thrown(at, [10.3, 95.2, -14.0], || Ok(false)).unwrap());
    }

    #[test]
    fn a_warp_holds_by_the_flat_distance() {
        let at = [1.0, 2.0, 3.0];
        assert!(
            stayed(at, [1.0, 11.0, 3.0], None),
            "height over it doesn't count"
        );
        assert!(!stayed(at, [1.0 + 2.0 * SETTLED, 2.0, 3.0], None));
    }
}
