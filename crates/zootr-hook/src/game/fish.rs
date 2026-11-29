//! Fishsanity: which pond fish Link landed. The catch's `SetFishSize`
//! action reads the landed fish's size through one call, which the patch
//! sends here in every seed. The flow never learns which fish it was, but
//! the call's argument is that fish, placement and all: its spot's
//! `Landed` Bool is set here, and the flow's gate gives its item. A seed
//! without fishsanity writes no fish spots, so none matches.

use super::{at, dev, func, main, table};
use crate::OFFSETS;

/// A component's actor.
const OWNER: usize = 0x18;
/// An actor's placement record, and where the record keeps its hash.
const PLACEMENT: usize = 0x3d8;
const HASH: usize = 0x88;

/// The size read: a pointer to the fish's component, its size in cm.
type Size = unsafe extern "C" fn(*const usize) -> i32;

/// Called in place of the catch's size read, with its argument.
///
/// # Safety
/// Only the game calls this, from the rewritten call site, with `fish`
/// pointing at the landed fish's component.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".far2")]
pub unsafe extern "C" fn fish_size(fish: *const usize) -> i32 {
    unsafe {
        land(*fish);
        let size: Size = func(main(), OFFSETS.funcs.fish_size);
        size(fish)
    }
}

/// Set the `Landed` Bool of the spot whose placement `component`'s actor
/// is. Plain loops, not iterator closures: those would land in the cave,
/// which has no room.
///
/// # Safety
/// `component` is null or a live component.
#[unsafe(link_section = ".far2")]
unsafe fn land(component: usize) {
    unsafe {
        let (Some(placed), Some((main, table))) = (placement(component), table()) else {
            return;
        };
        let o = table.offsets;
        let Some(gd) = dev::single(main, o.gamedata) else {
            return;
        };
        let mut i = 0;
        while i < table.spots {
            match dev::spot(main, o, gd, i) {
                Some(spot) if spot.placed == placed => {
                    return dev::set_bool(main, o, gd, spot.flag, true);
                }
                Some(_) => i += 1,
                None => return,
            }
        }
    }
}

/// The placement hash of the actor `component` belongs to.
///
/// # Safety
/// `component` is null or a live component.
#[unsafe(link_section = ".far2")]
unsafe fn placement(component: usize) -> Option<u64> {
    unsafe {
        let record = at(at(component, OWNER)?, PLACEMENT)?;
        Some(*((record + HASH) as *const u64))
    }
}
