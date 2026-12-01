//! The first ZR pick (#636). The pouch add puts a new item on Link's
//! empty ZR without asking whether his age can use it, which a vanilla
//! game never needed: a child's first item could be the Megaton Hammer,
//! which then did nothing and kept him from throwing. The patch sends
//! both calls that do it here in every seed, and with a table each asks
//! the setter for kind -1: the first item the age's usable flags allow,
//! or none.

use super::{func, main, table};
use crate::OFFSETS;

/// Pick the first usable item.
const FIRST_USABLE: i32 = -1;

/// The ZR setter: the manager, age, kind, reason and flag.
type Setter = unsafe extern "C" fn(usize, usize, i32, u32, u32);

/// Called in place of the pouch add's first pick, with its arguments.
///
/// # Safety
/// Only the game calls this, from the rewritten call site.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".far2")]
pub unsafe extern "C" fn zr_first(manager: usize, age: usize, kind: i32, reason: u32, flag: u32) {
    let kind = match table() {
        Some(_) => FIRST_USABLE,
        None => kind,
    };
    unsafe {
        let set: Setter = func(main(), OFFSETS.funcs.zr_set);
        set(manager, age, kind, reason, flag)
    }
}
