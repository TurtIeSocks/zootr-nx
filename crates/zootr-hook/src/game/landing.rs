//! Landing by age, in the game: a reserved map change that boots a
//! marker gets the landing for Link's age (`crate::landing`). The map and
//! arrival point are read soon after the reserve and before the map load,
//! so this runs on Link's update, ahead of the rescue's copy.

use super::dev::{get_bool, get_u64, single};
use super::rescue::{overwrite, text, whole};
use crate::Offsets;
use crate::landing::{Field, event, flag, key, slot_of};
use crate::layout::data::String64;
use crate::rescue::RESERVED;
use crate::saved::{CHILDHOOD, NEXT_EVENT, NEXT_STARTER, Saved};

/// On Link's update, every seed: one with no marked doors never reserves
/// a marker. The marker is gone once written over, so it runs once.
///
/// # Safety
/// The offsets are this build's.
pub(super) unsafe fn redirect(main: usize, o: &Offsets) {
    let Some(gd) = (unsafe { single(main, o.gamedata) }) else {
        return;
    };
    let Some(boot) = (unsafe { text(gd, NEXT_EVENT) }) else {
        return;
    };
    let Some(slot) = slot_of(unsafe { &*boot.within(String64::NOW).ptr() }) else {
        return;
    };
    let child = unsafe { get_bool(main, o, gd, CHILDHOOD) } != Some(false);
    let at = |field| key(slot, child, field);
    let has_init = unsafe { text(gd, at(Field::Init)) }
        .is_some_and(|t| unsafe { t.get(String64::FIRST) } != 0);
    let flag = unsafe { get_u64(main, o, gd, flag(slot, child)) }.unwrap_or(0) as u32;
    let flag_set = match flag {
        0 => None,
        f => unsafe { get_bool(main, o, gd, Saved::at(f)) },
    };
    let event = at(event(has_init, flag_set));
    unsafe {
        overwrite(gd, &[at(Field::Map), at(Field::Spot), event], &RESERVED);
        // A map change that names no starter keeps none.
        if whole(gd, NEXT_STARTER) {
            overwrite(gd, &[at(Field::Spot)], &[NEXT_STARTER]);
        }
    }
}
