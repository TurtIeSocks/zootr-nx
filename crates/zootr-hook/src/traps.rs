//! Ice traps: each one Link gets freezes him once. The hook starts the
//! seed's [`EVENT`], which makes a sensor hitting him with a Freezard's
//! breath, so the freeze, the break, the damage and his voice are the
//! game's own. See `docs/superpowers/specs/2026-11-18-ice-traps-design.md`.

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use crate::Shared;

/// The seed's event that springs a trap: it makes [`SENSOR`] on Link.
pub const EVENT: &[u8] = b"Rando_IceTrap\0";
/// The sensor that hits Link with a Freezard's breath.
pub const SENSOR: &str = "Sensor_Rando_IceTrap";
/// What every trap's name starts with, before its disguise and after.
/// With [`ICE_TRAPS`](crate::ICE_TRAPS) on, the table credits each one
/// with a freeze without an entry of its own: a seed's traps would
/// otherwise outgrow it.
pub const ITEM: &str = "Item_Rando_IceTrap";

/// The `Frozen` bad condition's bit: `Burning` is 0, `Frozen` 1. It's up
/// from the hit until Link breaks free (live, 2026-11-18).
pub const FROZEN: u32 = 1 << 1;

/// Seconds from one trap to the next. A freeze shows a few frames after
/// its event starts, its bit flickers for about 1.5 s, and the break plays
/// after (live, 2026-11-18), so neither the bit alone nor the event can
/// say he's free.
const THAW: u64 = 4;

/// Seconds from a trap to the first take of its sensor. A take before the
/// game has made it finds none, and other ice can freeze Link that early.
/// It's well under a freeze, which the sensor mustn't outlive.
const OUT: u64 = 1;

/// One of Link's updates, with bad conditions `on`, at `now` on a clock of
/// `rate` ticks a second: take the last trap's sensor away once it's done,
/// or spring the next trap waiting.
///
/// `make` starts [`EVENT`], true once the game has it. One it refuses is
/// asked for again after [`THAW`] seconds and not on the next update: a
/// request's memory is never freed.
///
/// `take` takes the sensor away, which outlives Link's freeze and would
/// freeze him again after each break (live, 2026-11-18). It has to do so
/// with no event: the game wipes Link's bad conditions while he's in one,
/// so an event here cut 4 freezes in 10 short (live, 2026-12-24).
pub fn step(
    shared: &Shared,
    on: u32,
    now: u64,
    rate: u64,
    make: impl FnOnce() -> bool,
    take: impl FnOnce(),
) {
    let last = shared.sprung.load(Relaxed);
    let since = (last != 0).then(|| now.wrapping_sub(last));
    if shared.sensing.load(Relaxed) != 0 {
        if unmake(on, since, rate) {
            take();
            shared.sensing.store(0, Relaxed);
        }
    } else if spring(&shared.traps, on, since, rate) {
        shared.sprung.store(now, Relaxed);
        if make() {
            shared.sensing.store(1, Relaxed);
        } else {
            shared.traps.fetch_add(1, Relaxed);
        }
    }
}

/// Whether a trap springs now, taking one from `waiting`: one waits, Link,
/// with bad conditions `on`, isn't frozen, and [`THAW`] seconds have gone
/// by `since` the last, a count of `rate` ticks a second (`None` before
/// any). One at a time: the next waits until he's free.
fn spring(waiting: &AtomicU32, on: u32, since: Option<u64>, rate: u64) -> bool {
    on & FROZEN == 0
        && thawed(since, rate)
        && (waiting.try_update(Relaxed, Relaxed, |n| n.checked_sub(1))).is_ok()
}

/// Whether to take the last trap's sensor away now: Link, with bad
/// conditions `on`, is frozen [`OUT`] seconds or more `since` it sprang, or
/// [`THAW`] seconds have gone by with no freeze to wait for.
fn unmake(on: u32, since: Option<u64>, rate: u64) -> bool {
    on & FROZEN != 0 && past(OUT, since, rate) || thawed(since, rate)
}

/// Whether [`THAW`] seconds have gone by `since` the last trap, a count of
/// `rate` ticks a second (`None` before any).
fn thawed(since: Option<u64>, rate: u64) -> bool {
    past(THAW, since, rate)
}

/// Whether `seconds` have gone by `since` the last trap.
fn past(seconds: u64, since: Option<u64>, rate: u64) -> bool {
    since.is_none_or(|ticks| ticks >= seconds * rate)
}

#[cfg(test)]
mod tests {
    use core::cell::RefCell;

    use super::*;

    const RATE: u64 = 1000;

    /// What an update asked of the game.
    #[derive(Debug, PartialEq)]
    enum Asked {
        Make,
        Take,
    }

    /// One update at `now`, the game answering `made` to a trap's event:
    /// what it was asked.
    fn update(shared: &Shared, on: u32, now: u64, made: bool) -> Vec<Asked> {
        let asked = RefCell::new(vec![]);
        let make = || {
            asked.borrow_mut().push(Asked::Make);
            made
        };
        step(shared, on, now, RATE, make, || {
            asked.borrow_mut().push(Asked::Take);
        });
        asked.into_inner()
    }

    #[test]
    fn a_trap_the_game_refuses_still_waits_and_is_asked_for_after_a_pause() {
        let shared = Shared::zeroed();
        shared.traps.store(1, Relaxed);
        assert_eq!(update(&shared, 0, 1, false), [Asked::Make]);
        assert_eq!(shared.traps.load(Relaxed), 1);
        assert_eq!(update(&shared, 0, 2, true), []);
        assert_eq!(update(&shared, 0, 1 + THAW * RATE, true), [Asked::Make]);
        assert_eq!(shared.traps.load(Relaxed), 0);
    }

    #[test]
    fn a_sensor_is_taken_once_and_starts_no_event() {
        let shared = Shared::zeroed();
        shared.traps.store(1, Relaxed);
        assert_eq!(update(&shared, 0, 1, true), [Asked::Make]);
        assert_eq!(update(&shared, 0, 2, true), []);
        let out = 1 + OUT * RATE;
        assert_eq!(update(&shared, FROZEN, out, true), [Asked::Take]);
        assert_eq!(update(&shared, FROZEN, out + 1, true), []);
        assert_eq!(update(&shared, 0, 1 + THAW * RATE, true), []);
    }

    /// Other ice can freeze Link before the game has made the sensor, and a
    /// take then would find none and leave it out for good.
    #[test]
    fn a_freeze_before_the_sensor_is_out_waits_for_it() {
        let shared = Shared::zeroed();
        shared.traps.store(1, Relaxed);
        assert_eq!(update(&shared, 0, 1, true), [Asked::Make]);
        assert_eq!(update(&shared, FROZEN, 2, true), []);
        assert_eq!(update(&shared, FROZEN, OUT * RATE, true), []);
        assert_eq!(update(&shared, FROZEN, 1 + OUT * RATE, true), [Asked::Take]);
    }

    #[test]
    fn a_trap_that_never_freezes_link_has_its_sensor_taken_before_the_next() {
        let shared = Shared::zeroed();
        shared.traps.store(2, Relaxed);
        assert_eq!(update(&shared, 0, 1, true), [Asked::Make]);
        let thawed = 1 + THAW * RATE;
        assert_eq!(update(&shared, 0, thawed - 1, true), []);
        assert_eq!(update(&shared, 0, thawed, true), [Asked::Take]);
        assert_eq!(update(&shared, 0, thawed + 1, true), [Asked::Make]);
    }

    #[test]
    fn a_trap_waiting_springs_and_is_taken() {
        let waiting = AtomicU32::new(2);
        assert!(spring(&waiting, 1 << 4, None, RATE));
        assert_eq!(waiting.load(Relaxed), 1);
    }

    #[test]
    fn none_waiting_leaves_link_alone() {
        let waiting = AtomicU32::new(0);
        assert!(!spring(&waiting, 0, None, RATE));
        assert_eq!(waiting.load(Relaxed), 0);
    }

    #[test]
    fn the_next_trap_waits_while_link_is_frozen() {
        let waiting = AtomicU32::new(1);
        assert!(!spring(&waiting, FROZEN, None, RATE));
        assert_eq!(waiting.load(Relaxed), 1);
    }

    #[test]
    fn the_sensor_goes_once_link_is_frozen_or_never_will_be() {
        assert!(!unmake(0, Some(0), RATE));
        assert!(!unmake(0, Some(OUT * RATE), RATE));
        assert!(unmake(FROZEN, Some(OUT * RATE), RATE));
        assert!(unmake(0, Some(THAW * RATE), RATE));
    }

    #[test]
    fn the_next_trap_waits_until_the_last_has_thawed() {
        let waiting = AtomicU32::new(1);
        assert!(!spring(&waiting, 0, Some(THAW * RATE - 1), RATE));
        assert_eq!(waiting.load(Relaxed), 1);
        assert!(spring(&waiting, 0, Some(THAW * RATE), RATE));
        assert_eq!(waiting.load(Relaxed), 0);
    }
}
