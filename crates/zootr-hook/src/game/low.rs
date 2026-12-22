//! Which supply Link is lowest on ([`crate::low`]), worked out from
//! GameData as a map loads and as he changes dungeon rooms.

use core::sync::atomic::Ordering;

use super::dev::{get_bool, set_bool, single};
use super::refill::{cap, get_int};
use super::shared;
use crate::low::{ROOM, RULE, Rule, SUPPLIES, SUPPLY, Stock, lowest};
use crate::slots::CHILDHOOD;
use crate::switches::{REFILLS, Refill, WALLET};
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
    let room = unsafe { get_int(gd, ROOM) }?.wrapping_add(2) as u16;
    if shared(main).low.swap(room, Ordering::Relaxed) == room {
        return None;
    }
    unsafe { work_out(main, table) }
}

/// Set the Bool of the supply Link is lowest on and clear the others', in
/// a seed with the rule for it, and have the closed chests follow.
unsafe fn work_out(main: usize, table: &Table) -> Option<()> {
    let o = table.offsets;
    unsafe {
        let gd = single(main, o.gamedata)?;
        let rule = Rule::unpack(get_int(gd, RULE)?);
        let is = |hash| get_bool(main, o, gd, hash) == Some(true);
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
                && (s.found_by == 0 || is(s.found_by))
                && let Some(now) = REFILLS.get(s.refill).and_then(stock)
            {
                *into = now;
            }
        }
        let rupees = REFILLS.get(WALLET).and_then(stock)?;
        let low = lowest(&stocks, rupees, rule.under);
        for (i, s) in SUPPLY.iter().enumerate() {
            set_bool(main, o, gd, s.low, low == Some(i));
        }
    }
    shared(main).with(List::inventory_changed);
    Some(())
}
