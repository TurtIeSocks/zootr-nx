//! A pickup Link takes: the flag of the twinned holder it dropped from.

use super::start::current_banc;
use super::{break_together, dev, dream, hooked, key_entries, pickup, pot, shared};
use crate::layout::At;
use crate::layout::actor::Actor;
use crate::layout::chest::PouchContent;
use crate::layout::data::GameData;
use crate::saved::Saved;
use crate::{List, Spot, Table, keys, nearest};

/// Link takes a pickup into the pouch, window or not: set the flag of the
/// twinned holder it dropped from. A repeat take opens no window, so
/// `picked` misses it, and skips the pickup's own event too.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn taken(pouched: usize) {
    hooked(|main, table| unsafe {
        shared(main).with(List::inventory_changed);
        mark_spot(main, table, pouched);
        pot::taken(main, table, pouched);
    })
}

/// Link takes a pickup the pouch has no room for (a rupee with the wallet
/// full, or none held): the game drops it without the take [`taken`]
/// hooks. Its get window, when one opened, already ran that take.
///
/// # Safety
/// Only the hooked function's body calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn taken_full(pouched: usize) {
    hooked(|main, table| unsafe {
        let state = At::<PouchContent>::new(pouched).get(PouchContent::STATE);
        if state & WINDOW_TOOK == 0 {
            mark_spot(main, table, pouched);
        }
    })
}

/// Set in a pickup's state once its get window's event has put it in the
/// pouch.
const WINDOW_TOOK: u32 = 1 << 26;

/// Set the flag of the twinned holder the pickup whose pouch content is
/// `pouched` dropped from: the nearest unpicked one dropping its name.
/// During an event (a get window) it waits for the event's end
/// ([`mark_due`]): a step copy's gate reads the flag, and lazily, so it
/// would take the pickup away under its own get, which then never ends.
/// Its twin is held at once ([`hold_twin`]): a stand-in's own Bool, which
/// the get sets, would stand the twin up before the event ends.
///
/// # Safety
/// `pouched` is a live pickup's pouch content.
unsafe fn mark_spot(main: usize, table: &Table, pouched: usize) {
    unsafe {
        if table.spots == 0 {
            return;
        }
        let Some((actor, name)) = pickup(pouched) else {
            return;
        };
        let lies = actor.get(Actor::POSITION);
        break_together(main, table);
        let Some(gd) = dev::single(main, table.offsets.gamedata) else {
            return;
        };
        // A flag missing from GameData counts as picked, so nothing sets it.
        let picked = |flag| dev::get_bool(main, table.offsets, gd, Saved::at(flag)) != Some(false);
        // A key missing from GameData counts as broken, as before keys
        // were asked.
        let whole = |placed| key_entries(gd).and_then(|e| keys::value(e, placed)) == Some(0);
        let here = current_banc(gd).map_or(0, Spot::map_hash);
        let spots = (0..table.spots).map_while(|i| dev::spot(main, table.offsets, gd, i));
        let Some((i, spot)) = nearest(spots, name, lies, here, picked, whole) else {
            return;
        };
        hold_twin(main, table, gd, &spot);
        dream::picked(main, table.offsets, i);
        let now = match dev::playing(main, table.offsets) {
            Some(true) => shared(main).with(|l| l.defer(i)),
            _ => Some(i),
        };
        if let Some(now) = now {
            mark(main, table, gd, now);
        }
    }
}

/// Mark the spot whose take waited for the event that has now ended.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn mark_due(main: usize, table: &Table) {
    unsafe {
        if let Some(i) = shared(main).with(List::due)
            && let Some(gd) = dev::single(main, table.offsets.gamedata)
        {
            mark(main, table, gd, i);
        }
    }
}

/// Set spot `i`'s flag.
///
/// # Safety
/// `gd` is the GameData manager and the table's offsets are this build's.
unsafe fn mark(main: usize, table: &Table, gd: At<GameData>, i: u32) {
    unsafe {
        if let Some(spot) = dev::spot(main, table.offsets, gd, i) {
            dev::set_bool(main, table.offsets, gd, Saved::at(spot.flag), true);
        }
    }
}

/// Hold back `spot`'s twin, if it has one, until the next map load, which
/// clears this, and break it as its holder is, so it resets as that would.
///
/// # Safety
/// `gd` is the GameData manager and the table's offsets are this build's.
unsafe fn hold_twin(main: usize, table: &Table, gd: At<GameData>, spot: &Spot) {
    if spot.held == 0 {
        return;
    }
    unsafe {
        dev::set_bool(main, table.offsets, gd, Saved::at(spot.held), true);
        if let Some(entries) = key_entries(gd) {
            keys::follow(entries, spot.placed, spot.twin);
        }
    }
}
