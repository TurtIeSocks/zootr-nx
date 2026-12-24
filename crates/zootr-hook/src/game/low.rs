//! Which supply Link is lowest on ([`crate::low`]), worked out from
//! GameData as a map loads and as he changes dungeon rooms.

use core::sync::atomic::Ordering;

use super::dev::{get_bool, set_bool, single};
use super::gamedata::get_int;
use super::refill::cap;
use super::shared;
use crate::low::{Rule, SUPPLIES, SUPPLY, Stock, Supply, lowest};
use crate::saved::{CHILDHOOD, DUNGEON_ROOM, LOW_RULE, Saved};
use crate::switches::{REFILLS, Refill};
use crate::{List, Table};

/// A map has started loading: work it out before the map's placements ask.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn loaded(main: usize, table: &Table) {
    shared(main).low.store(0, Ordering::Relaxed);
    unsafe { work_out(main, table) };
}

/// Work it out again on Link's first update of a map and in each room he
/// comes to.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn watch(main: usize, table: &Table) -> Option<()> {
    let gd = unsafe { single(main, table.offsets.gamedata) }?;
    // -1 is no room, and 0 in the word is none yet.
    let room = unsafe { get_int(gd, DUNGEON_ROOM) }?.wrapping_add(2) as u16;
    if shared(main).low.swap(room, Ordering::Relaxed) == room {
        return None;
    }
    unsafe { work_out(main, table) }?;
    shared(main).with(List::inventory_changed);
    Some(())
}

/// Link got something and is free again. With nothing low till now, work it
/// out again: a new game's starting items come after his first update.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn granted(main: usize, table: &Table) -> Option<()> {
    let o = table.offsets;
    let gd = unsafe { single(main, o.gamedata) }?;
    let low = |s: &Supply| unsafe { get_bool(main, o, gd, s.low) } == Some(true);
    if SUPPLY.iter().any(low) {
        return None;
    }
    // The Bools read as before until the next frame, so the chests wait for it.
    if unsafe { work_out(main, table) }? {
        shared(main).with(List::inventory_changed);
    }
    Some(())
}

/// Set the Bool of the supply Link is lowest on and clear the others', in
/// a seed with the rule for it: `None` in any other. Whether there's one.
unsafe fn work_out(main: usize, table: &Table) -> Option<bool> {
    let o = table.offsets;
    unsafe {
        let gd = single(main, o.gamedata)?;
        let rule = Rule::unpack(get_int(gd, LOW_RULE)?);
        let is = |id| get_bool(main, o, gd, id) == Some(true);
        let stock = |of: &Refill| {
            Some(Stock {
                have: get_int(gd, of.value)?,
                cap: cap(gd, table.flags, of.cap)?,
            })
        };
        let child = is(CHILDHOOD);
        let mut stocks = [Stock::default(); SUPPLIES];
        for (i, (s, into)) in SUPPLY.iter().zip(&mut stocks).enumerate() {
            if rule.usable(i, child)
                && (s.found_by == 0 || is(Saved::at(s.found_by)))
                && let Some(now) = REFILLS.get(s.refill).and_then(stock)
            {
                *into = now;
            }
        }
        let low = lowest(&stocks);
        for (i, s) in SUPPLY.iter().enumerate() {
            set_bool(main, o, gd, s.low, low == Some(i));
        }
        Some(low.is_some())
    }
}
