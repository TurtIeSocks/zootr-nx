//! The dev switches, held on Link's update.

use core::sync::atomic::Ordering;

use super::dev::{player, single};
use super::gamedata::{entry, get_int};
use super::shared;
use crate::Table;
use crate::layout::At;
use crate::layout::actor::Actor;
use crate::layout::data::{GameData, INT, Int, STRING64, String64};
use crate::saved;
use crate::switches::{Cap, Meter, bag_cap, held, meter, take_kill, top_up};

/// Top each value a switch that is on holds up to its cap. A value at its
/// cap, or one GameData doesn't hold yet, is left alone.
pub unsafe fn refill(main: usize, table: &Table, actor: At<Actor>) {
    let word = shared(main).switches.load(Ordering::Relaxed);
    if word == 0 {
        return;
    }
    let o = table.offsets;
    let Some(owner) = (unsafe { player(main, o, actor) }) else {
        return;
    };
    if take_kill(&shared(main).switches)
        && let Some(life) = unsafe { meter(owner, Meter::Life, saved::HEARTS) }
    {
        unsafe { life.set(Int::NOW, 0) };
    }
    let Some(gd) = (unsafe { single(main, o.gamedata) }) else {
        return;
    };
    for r in held(word) {
        let at = match r.meter {
            Some(m) => unsafe { meter(owner, m, r.value) },
            None => unsafe { entry(gd, INT, r.value) },
        };
        let Some(value) = at else {
            continue;
        };
        if let Some(full) = unsafe { cap(gd, table.flags, r.cap) }
            .and_then(|cap| top_up(unsafe { value.get(Int::NOW) }, cap))
        {
            unsafe { value.set(Int::NOW, full) };
            // GameData's saved copy follows its value. Link copies a meter
            // to GameData himself.
            if r.meter.is_none() {
                unsafe { value.set(Int::SAVED, full) };
            }
        }
    }
}

/// What `of` caps a value at in a seed with the table's `flags`: 0 for a
/// bag Link doesn't have, `None` when GameData doesn't hold it.
pub(super) unsafe fn cap(gd: At<GameData>, flags: u32, of: Cap) -> Option<i32> {
    match of.in_seed(flags) {
        Cap::Int(id) => unsafe { get_int(gd, id) },
        Cap::Bag(id, caps) => unsafe {
            entry(gd, STRING64, id).map(|e| bag_cap(&*e.within(String64::NOW).ptr(), caps))
        },
        Cap::Fixed(cap) => Some(cap),
        // `in_seed` has picked the bag or a fixed cap.
        Cap::Bombchus => None,
    }
}
