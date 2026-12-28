//! The counts the pickup window and the shop shelf show beside an item.

use super::{dev, gamedata, main, name, returned, table};
use crate::build::Fixed;
use crate::counted::{Counted, held};
use crate::layout::At;
use crate::layout::data::GameData;
use crate::layout::pouch::Pouch;
use crate::saved::Saved;
use crate::{Credit, OFFSETS, Table};

/// Called in place of the pouch counts the pickup window and the shop
/// shelf show, with their arguments. A key copy (a ring, or a key outside
/// its own dungeon) has no pouch count of its own, so it shows its
/// dungeon's key counter, and a soul or a building's key how many of its
/// kind Link holds. A shelf counts its goods by their own name, so they show
/// their item's. Otherwise the game's own count.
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
            && let Some(gd) = dev::single(main, table.offsets.gamedata)
            && let Some(count) = count(main, &table, gd, got)
        {
            return count;
        }
        returned(OFFSETS.funcs.count.of(main())(pouch, got, a, b))
    }
}

/// The count of ours for `got`, or for the item that taking `got` gives.
///
/// # Safety
/// `got` is a live name, `gd` is GameData, and the table's offsets are this
/// build's.
unsafe fn count(
    main: usize,
    table: &Table,
    gd: At<GameData>,
    got: *const *const u8,
) -> Option<i32> {
    let ours = |text| {
        let name = unsafe { name(text) }?;
        match table.credit(name) {
            Some(Credit::Int(counter, _) | Credit::Add(counter, _) | Credit::Ring(counter, _)) => unsafe {
                gamedata::get_int(gd, Saved::at(counter))
            },
            Some(Credit::Bool(_) | Credit::Freeze) => None,
            None => unsafe { of_kind(main, table, gd, name) },
        }
    };
    ours(unsafe { *got }).or_else(|| {
        let mut item = Fixed::new();
        ours(item.fill(|to| unsafe { OFFSETS.funcs.item_of.of(main)(to, got, 0) }))
    })
}

/// How many items of `name`'s kind Link holds, if it's one the seed lists
/// ([`Counted`]).
unsafe fn of_kind(main: usize, table: &Table, gd: At<GameData>, name: &[u8]) -> Option<i32> {
    let o = table.offsets;
    let listed = (0..).map_while(|i| {
        let word = unsafe { dev::get_u64(main, o, gd, Counted::key(i)) }?;
        Some(Counted::from_word(word))
    });
    held(listed, name, |has| {
        (unsafe { dev::get_bool(main, o, gd, has) }) == Some(true)
    })
}
