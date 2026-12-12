//! The known poll: when Link reveals a check out in the world — a
//! breakable breaks, or he walks within a reach of a pickup lying in the
//! open — the check's `Rando_Known` Bool is set before he collects it, so
//! the tracker marks it known.
//!
//! The poll walks the spot table at a slow clock: a breakable's break
//! key is read, and a pickup lying in the open is measured against
//! Link's walk, each marked known once its trigger fires and its Bool is
//! still false. The break key persists until the area reset, so a
//! throttled poll still catches every break, a few frames late. A holder
//! with no key (a regrowing shrub, an `AlwaysRespawn` pot) reads no key
//! and is never marked: that gap is the spec's, settled before the build.

use super::{dev, key_entries};
use crate::{Table, keys};

/// Every half second of the game's tick, while he plays: walk the spot
/// table, and mark known every spot whose trigger has fired — a
/// breakable's break key reads broken, a pickup lying in the open lies
/// within the table's reach of Link — and whose `Rando_Known` Bool is
/// still false.
///
/// # Safety
/// Only the hooked function's entry calls this. `actor` is Link.
pub(super) unsafe fn watch(main: usize, table: &Table, actor: usize) {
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
        // Where Link lies, and the reach a pickup lying in the open must
        // be within of him, in metres as the table writes it.
        let lies = *((actor + dev::POSITION) as *const [f32; 3]);
        let reach = table.reach as f32 / 1000.0;
        for i in 0..table.spots {
            let Some(spot) = dev::spot(main, o, gd, i) else {
                return;
            };
            // A spot with no known Bool of its own — a fish, a Skulltula,
            // a boulder's seat — is never marked.
            if spot.known == 0 {
                continue;
            }
            // A pickup lying in the open is revealed by Link walking
            // within its reach; a breakable, by its break key reading
            // broken.
            let revealed = if spot.walk {
                spot.within(lies, reach)
            } else {
                keys::value(entries, spot.placed).is_some_and(|v| v != 0)
            };
            // Set only a Bool that exists and is still false: a missing
            // one never gets set, as the flag's take never sets one.
            if revealed && dev::get_bool(main, o, gd, spot.known) == Some(false) {
                dev::set_bool(main, o, gd, spot.known, true);
            }
        }
    }
}
