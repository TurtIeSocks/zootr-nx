//! The counts the pickup window and the shop shelf show beside an item.

use super::{dev, gamedata, main, name, returned, table};
use crate::build::Fixed;
use crate::layout::At;
use crate::layout::pouch::Pouch;
use crate::saved::Saved;
use crate::{Credit, OFFSETS, Table};

/// Called in place of the pouch counts the pickup window and the shop
/// shelf show, with their arguments. A key copy (a ring, or a key outside
/// its own dungeon) has no pouch count of its own, so it shows its
/// dungeon's key counter. A shelf counts its goods by their own name, so
/// they show their item's. Otherwise the game's own count.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pickup_count(
    pouch: At<Pouch>,
    got: *const *const u8,
    a: u32,
    b: u32,
) -> i32 {
    unsafe {
        if let Some((main, table)) = table()
            && let Some(counter) = counter(main, &table, got)
            && let Some(gd) = dev::single(main, table.offsets.gamedata)
            && let Some(count) = gamedata::get_int(gd, Saved::at(counter))
        {
            return count;
        }
        returned(OFFSETS.funcs.count.of(main())(pouch, got, a, b))
    }
}

/// The Int the table credits `got` in, or the item that taking `got`
/// gives.
///
/// # Safety
/// `got` is a live name, and the table's offsets are this build's.
unsafe fn counter(main: usize, table: &Table, got: *const *const u8) -> Option<u32> {
    let credited = |text| match table.credit(unsafe { name(text) }?)? {
        Credit::Int(counter, _) | Credit::Add(counter, _) | Credit::Ring(counter, _) => {
            Some(counter)
        }
        Credit::Bool(_) | Credit::Freeze => None,
    };
    credited(unsafe { *got }).or_else(|| {
        let mut item = Fixed::new();
        credited(item.fill(|to| unsafe { OFFSETS.funcs.item_of.of(main)(to, got, 0) }))
    })
}
