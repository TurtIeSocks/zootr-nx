//! The dev switches, held on Link's update.

use core::slice;
use core::sync::atomic::Ordering;

use super::dev::{player, single};
use super::shared;
use crate::Table;
use crate::layout::At;
use crate::layout::actor::Actor;
use crate::layout::data::{GameData, INT, Int, Kind, STRING64, String64, Table as Values};
use crate::saved::{self, InTable, Saved};
use crate::switches::{Cap, LIFE, bag_cap, held, index, meter, take_kill, top_up};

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
        && let Some(life) = unsafe { meter(owner, LIFE, saved::HEARTS) }
    {
        unsafe { At::<Int>::new(life).set(Int::NOW, 0) };
    }
    let Some(gd) = (unsafe { single(main, o.gamedata) }) else {
        return;
    };
    for r in held(word) {
        let at = match r.meter {
            Some(m) => unsafe { meter(owner, m, r.value) },
            None => unsafe { entry(gd, INT, r.value) }.map(|int| int.0),
        };
        let Some(value) = at else {
            continue;
        };
        let value = At::<Int>::new(value);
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

/// The Int `id`'s current value, if GameData holds it.
pub(super) unsafe fn get_int(gd: At<GameData>, id: Saved<saved::Int>) -> Option<i32> {
    unsafe { entry(gd, INT, id).map(|int| int.get(Int::NOW)) }
}

/// Sets the Int `id` and its saved copy to `n`, if GameData holds it.
pub(super) unsafe fn set_int(gd: At<GameData>, id: Saved<saved::Int>, n: i32) {
    if let Some(at) = unsafe { entry(gd, INT, id) } {
        unsafe { at.set(Int::NOW, n) };
        unsafe { at.set(Int::SAVED, n) };
    }
}

/// Adds `n` to the Int `id`, and sets its saved copy to the sum, if
/// GameData holds it.
pub(super) unsafe fn add_int(gd: At<GameData>, id: Saved<saved::Int>, n: i32) {
    if let Some(at) = unsafe { entry(gd, INT, id) } {
        let sum = unsafe { at.get(Int::NOW) }.saturating_add(n);
        unsafe { at.set(Int::NOW, sum) };
        unsafe { at.set(Int::SAVED, sum) };
    }
}

/// `id`'s value, if GameData holds it.
///
/// # Safety
/// `gd` is GameData.
#[inline(always)]
pub(super) unsafe fn entry<K: InTable>(
    gd: At<GameData>,
    kind: Kind<K::Value>,
    id: Saved<K>,
) -> Option<At<K::Value>> {
    unsafe { place(gd, kind.0, id.id()) }.map(At::new)
}

/// Where `id`'s value sits, of a [`Kind`] given as its numbers: one
/// function for every type.
unsafe fn place(
    gd: At<GameData>,
    (table, row, value): (usize, usize, usize),
    id: u32,
) -> Option<usize> {
    let tables = gd.within(GameData::TABLES);
    let table = tables.nth(table);
    let map = unsafe { table.to(Values::MAP)? };
    let size = unsafe { table.get(Values::MAP_SIZE) } as usize;
    let pairs = unsafe { slice::from_raw_parts(map.ptr(), size) };
    let i = index(pairs, unsafe { table.get(Values::COUNT) }, id)?;
    Some(unsafe { table.to(Values::ROWS)? }.0 + i * row + value)
}
