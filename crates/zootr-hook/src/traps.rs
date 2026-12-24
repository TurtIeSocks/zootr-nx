//! Ice traps: each one Link gets freezes him once. The hook starts the
//! seed's [`EVENT`], which makes a sensor hitting him with a Freezard's
//! breath, so the freeze, the break, the damage and his voice are the
//! game's own. See `docs/superpowers/specs/2026-11-18-ice-traps-design.md`.

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use crate::{LIST, Shared};

/// The seed's event that springs a trap: it makes [`SENSOR`] on Link.
pub const EVENT: &[u8] = b"Rando_IceTrap\0";
/// The seed's event that takes the sensor away. It outlives Link's freeze,
/// and would freeze him again after each break (live, 2026-11-18).
pub const END: &[u8] = b"Rando_IceTrapEnd\0";
/// The sensor that hits Link with a Freezard's breath.
pub const SENSOR: &str = "Sensor_Rando_IceTrap";
/// What every trap's name starts with, before its disguise and after.
/// With [`ICE_TRAPS`](crate::ICE_TRAPS) on, the table credits each one
/// with a freeze without an entry of its own: a seed's traps would
/// otherwise outgrow it.
pub const ITEM: &str = "Item_Rando_IceTrap";

/// Where the count of traps waiting sits in `main`.
pub const TRAPS: u32 = LIST + core::mem::offset_of!(Shared, traps) as u32;

/// The `Frozen` bad condition's bit: `Burning` is 0, `Frozen` 1. It's up
/// from the hit until Link breaks free (live, 2026-11-18).
pub const FROZEN: u32 = 1 << 1;

/// Seconds from one trap to the next. A freeze shows a few frames after
/// its event starts, its bit flickers for about 1.5 s, and the break plays
/// after (live, 2026-11-18), so neither the bit alone nor the event can
/// say he's free.
pub const THAW: u64 = 4;

/// [`Shared::sensing`] while a trap's sensor is out.
const OUT: u16 = 1;

/// [`Shared::sensing`] once the game has refused to take the sensor away.
const KEPT: u16 = 2;

/// One of Link's updates, with bad conditions `on`, at `now` on a clock of
/// `rate` ticks a second: take the last trap's sensor away once it's done,
/// or spring the next trap waiting. `ask` starts an event, true once the
/// game has it. One it refuses is asked for again after [`THAW`] seconds and
/// not on the next update: a request's memory is never freed.
pub fn step(shared: &Shared, on: u32, now: u64, rate: u64, ask: impl FnOnce(&[u8]) -> bool) {
    let last = shared.sprung.load(Relaxed);
    let since = (last != 0).then(|| now.wrapping_sub(last));
    let sensing = shared.sensing.load(Relaxed);
    if sensing != 0 {
        // A refused one waits its time out, frozen or not.
        let on = if sensing == KEPT { 0 } else { on };
        if unmake(on, since, rate) {
            let gone = ask(END);
            shared.sensing.store(if gone { 0 } else { KEPT }, Relaxed);
            if !gone {
                shared.sprung.store(now, Relaxed);
            }
        }
    } else if spring(&shared.traps, on, since, rate) {
        shared.sprung.store(now, Relaxed);
        if ask(EVENT) {
            shared.sensing.store(OUT, Relaxed);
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
/// conditions `on`, is frozen, or [`THAW`] seconds have gone by `since` it
/// sprang with no freeze to wait for.
fn unmake(on: u32, since: Option<u64>, rate: u64) -> bool {
    on & FROZEN != 0 || thawed(since, rate)
}

/// Whether [`THAW`] seconds have gone by `since` the last trap, a count of
/// `rate` ticks a second (`None` before any).
fn thawed(since: Option<u64>, rate: u64) -> bool {
    since.is_none_or(|ticks| ticks >= THAW * rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u64 = 1000;

    /// One update at `now`, the game answering `took`: what it was asked.
    fn update(shared: &Shared, on: u32, now: u64, took: bool) -> Option<&'static str> {
        let mut asked = None;
        step(shared, on, now, RATE, |event| {
            asked = Some(if event == EVENT { "trap" } else { "end" });
            took
        });
        asked
    }

    #[test]
    fn a_trap_the_game_refuses_still_waits_and_is_asked_for_after_a_pause() {
        let shared = Shared::zeroed();
        shared.traps.store(1, Relaxed);
        assert_eq!(update(&shared, 0, 1, false), Some("trap"));
        assert_eq!(shared.traps.load(Relaxed), 1);
        assert_eq!(update(&shared, 0, 2, true), None);
        assert_eq!(update(&shared, 0, 1 + THAW * RATE, true), Some("trap"));
        assert_eq!(shared.traps.load(Relaxed), 0);
    }

    #[test]
    fn a_sensor_the_game_refuses_to_take_is_asked_for_again() {
        let shared = Shared::zeroed();
        shared.traps.store(1, Relaxed);
        assert_eq!(update(&shared, 0, 1, true), Some("trap"));
        assert_eq!(update(&shared, FROZEN, 2, false), Some("end"));
        assert_eq!(update(&shared, FROZEN, 3, true), None);
        let later = 2 + THAW * RATE;
        assert_eq!(update(&shared, FROZEN, later, true), Some("end"));
        assert_eq!(update(&shared, 0, later + THAW * RATE, true), None);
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
        assert!(unmake(FROZEN, Some(0), RATE));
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
