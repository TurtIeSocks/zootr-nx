//! The seen poll: when Link reveals a check out in the world — a
//! breakable breaks, or he walks within a reach of a pickup lying in the
//! open — the check's `Rando_Seen` Bool is set before he collects it, so
//! the tracker marks it seen.
//!
//! The poll walks the spot table at a slow clock: every breakable's
//! break key is read, and each broken one whose Bool is still false is
//! set. The key persists until the area reset, so a throttled poll still
//! catches every break, a few frames late. A holder with no key (a
//! regrowing shrub, an `AlwaysRespawn` pot) reads no key and is never
//! marked: that gap is the spec's, settled before the build.

use super::{dev, key_entries};
use crate::{Table, keys, spots::pollable};

/// Every half second of the game's tick, while he plays: walk the spot
/// table, and mark seen every breakable whose break key reads broken and
/// whose `Rando_Seen` Bool is still false.
///
/// # Safety
/// Only the hooked function's entry calls this.
pub(super) unsafe fn watch(main: usize, table: &Table) {
    let o = table.offsets;
    unsafe {
        if dev::playing(main, o) != Some(true) || table.spots == 0 {
            return;
        }
        // The game's own tick is the slow clock: a pass runs when the
        // tick lands in the first thirtieth of a second of each
        // half-second window. At 30 to 60 fps that's one or two passes
        // a window, so a break is marked within half a second of
        // breaking. The Shared page has no byte to spare for a frame
        // counter — 1.1.1's list sits exactly at its floor — so the
        // clock is the throttle. The tick only counts up; two threads
        // in one window pass twice, harmlessly, the mark being set once.
        let (tick, rate) = dev::clock();
        let (half, slack) = (rate / 2, rate / 30);
        if half == 0 || tick % half >= slack {
            return;
        }
        let Some(gd) = dev::single(main, o.gamedata) else {
            return;
        };
        // A key missing from GameData counts as unbroken, as before keys
        // were asked: nothing is marked on it.
        let Some(entries) = key_entries(gd) else {
            return;
        };
        for i in 0..table.spots {
            let Some(spot) = dev::spot(main, o, gd, i) else {
                return;
            };
            if pollable(&spot) {
                let broken = keys::value(entries, spot.placed).is_some_and(|v| v != 0);
                // Set only a Bool that exists and is still false: a
                // missing one never gets set, as the flag's take never
                // sets one.
                if broken && dev::get_bool(main, o, gd, spot.seen) == Some(false) {
                    dev::set_bool(main, o, gd, spot.seen, true);
                }
            }
        }
    }
}
