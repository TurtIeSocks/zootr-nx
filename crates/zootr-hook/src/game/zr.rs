//! The first ZR pick (#636). The pouch add puts a new item on Link's
//! empty ZR without asking whether his age can use it, which a vanilla
//! game never needed: a child's first item could be the Megaton Hammer,
//! which then did nothing and kept him from throwing. The patch sends
//! both calls that do it here in every seed, and with a table each asks
//! the setter for kind -1: the first item the age's usable flags allow,
//! or none.

use super::{main, table};
use crate::OFFSETS;
use crate::layout::At;
use crate::layout::pouch::Pouch;

/// Pick the first usable item.
const FIRST_USABLE: i32 = -1;

/// Called in place of the pouch add's first pick, with its arguments.
///
/// # Safety
/// Only the game calls this, from the rewritten call site.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zr_first(pouch: At<Pouch>, age: usize, kind: i32, reason: u32, flag: u32) {
    let kind = match table() {
        Some(_) => FIRST_USABLE,
        None => kind,
    };
    super::returned(unsafe { OFFSETS.funcs.zr_set.of(main())(pouch, age, kind, reason, flag) })
}
