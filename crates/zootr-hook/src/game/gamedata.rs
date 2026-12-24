//! GameData's values, each found by its name's hash.

use core::slice;

use crate::layout::At;
use crate::layout::data::{GameData, INT, Int, Kind, Table};
use crate::saved::{self, InTable, Saved};
use crate::switches::index;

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
    let map = unsafe { table.to(Table::MAP)? };
    let size = unsafe { table.get(Table::MAP_SIZE) } as usize;
    let pairs = unsafe { slice::from_raw_parts(map.ptr(), size) };
    let i = index(pairs, unsafe { table.get(Table::COUNT) }, id)?;
    Some(unsafe { table.to(Table::ROWS)? }.0 + i * row + value)
}
