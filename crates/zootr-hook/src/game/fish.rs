//! Fishsanity: which pond fish Link landed. The catch's `SetFishSize`
//! action reads the landed fish's size through one call, which the patch
//! sends here in every seed. The flow never learns which fish it was, but
//! the call's argument is that fish, placement and all: its spot's
//! `Landed` Bool is set here, and the flow's gate gives its item. A seed
//! without fishsanity writes no fish spots, so none matches.

use super::{at, dev, func, hooked, main};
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
#[unsafe(link_section = ".far")]
pub unsafe extern "C" fn fish_size(fish: *const usize) -> i32 {
    unsafe {
        if let Some(placed) = placement(*fish) {
            hooked(|main, table| {
                let o = table.offsets;
                let Some(gd) = dev::single(main, o.gamedata) else {
                    return;
                };
                let mut spots = (0..table.spots).map_while(|i| dev::spot(main, o, gd, i));
                if let Some(spot) = spots.find(|s| s.placed == placed) {
                    dev::set_bool(main, o, gd, spot.flag, true);
                }
            });
        }
        let size: Size = func(main(), OFFSETS.funcs.fish_size);
        size(fish)
    }
}

/// The placement hash of the actor `component` belongs to.
///
/// # Safety
/// `component` is null or a live component.
unsafe fn placement(component: usize) -> Option<u64> {
    unsafe {
        let record = at(at(component, OWNER)?, PLACEMENT)?;
        Some(*((record + HASH) as *const u64))
    }
}
