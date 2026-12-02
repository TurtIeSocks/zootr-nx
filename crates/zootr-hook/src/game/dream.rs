//! The Hall of Fallen Foes' pouch swap, as the hook meets it (see
//! [`crate::dream`]). While the swap holds, the pouch system keeps Link's
//! own pouch in a stash: a list of nodes, each an item's name and count.
//! The way out puts back his life and magic, adds every node back with
//! [`RESTORED`], then puts back his rupees. A node the hook adds there
//! comes back with the rest, its effect (a Heart Container's heart)
//! included. See `docs/research/dream-world-pouch-swap.md`.
//!
//! Plain loops, not iterator closures: those would land in the cave, which
//! has no room.

use super::{ACTOR, at, dev, name, shared};
use crate::dream::{find, swapping};
use crate::shared::DreamGet;
use crate::table::fnv;
use crate::{Offsets, Table};

/// The stash, on the pouch system: its node count, how many nodes it has
/// room for, the node pointers, and the first free node, each free node's
/// first word the next.
const COUNT: usize = 0xb28;
const ROOM: usize = 0xb2c;
const NODES: usize = 0xb30;
const FREE: usize = 0xb38;
/// A node: a pointer to its name, the name's room, the name, the count.
const NAME_ROOM: usize = 0x8;
const NAME: usize = 0xc;
const ROOM_FOR_NAME: usize = 0x40;
const HELD: usize = 0x50;
/// More nodes than the stash makes room for, so a bad count stops here.
const MOST: u32 = 1024;
/// An actor's placement record, and where the record keeps its hash.
const PLACEMENT: usize = 0x3d8;
const HASH: usize = 0x88;

/// The placement hash of `actor`.
///
/// # Safety
/// `actor` is null or a live game actor (`[ai + ACTOR]`).
#[inline(never)]
#[unsafe(link_section = ".far2")]
pub(super) unsafe fn placed(actor: usize) -> Option<u64> {
    unsafe { at(actor, PLACEMENT).map(|record| *((record + HASH) as *const u64)) }
}

/// The pouch system, while the swap holds Link's own pouch in its stash.
///
/// # Safety
/// The offsets are this build's.
#[inline(never)]
#[unsafe(link_section = ".far6")]
pub(super) unsafe fn stash(main: usize, o: &Offsets) -> Option<usize> {
    let pouch = unsafe { at(main, o.manager as usize) }?;
    let n = unsafe { *((pouch + COUNT) as *const u32) };
    (n > 0 && n <= MOST).then_some(pouch)
}

/// The stash node holding `item`.
///
/// # Safety
/// `pouch` is what [`stash`] answered.
#[inline(never)]
#[unsafe(link_section = ".far6")]
unsafe fn node(pouch: usize, item: &[u8]) -> Option<usize> {
    let n = unsafe { *((pouch + COUNT) as *const u32) }.min(MOST) as usize;
    let nodes = unsafe { at(pouch, NODES) }?;
    let mut i = 0;
    while i < n {
        let node = unsafe { at(nodes, i * 8) };
        if let Some(node) = node
            && unsafe { name((node + NAME) as *const u8) } == Some(item)
        {
            return Some(node);
        }
        i += 1;
    }
    None
}

/// Whether Link's own pouch, in the stash, holds `item`.
///
/// # Safety
/// `pouch` is what [`stash`] answered.
#[inline(never)]
#[unsafe(link_section = ".far6")]
pub(super) unsafe fn stashed(pouch: usize, item: &[u8]) -> bool {
    unsafe { node(pouch, item) }.is_some()
}

/// Put `count` of `item` in the stash: on its node, or on a free node
/// added last. False when it has no room.
///
/// # Safety
/// `pouch` is what [`stash`] answered.
#[inline(never)]
#[unsafe(link_section = ".far6")]
unsafe fn bank(pouch: usize, item: &[u8], count: i32) -> bool {
    unsafe {
        if let Some(node) = node(pouch, item) {
            // Under 1 is owned with no stock (its `IsGet` alone).
            let held = (node + HELD) as *mut i32;
            *held = (*held).max(0) + count;
            return true;
        }
        let n = *((pouch + COUNT) as *const u32);
        let (Some(nodes), Some(free)) = (at(pouch, NODES), at(pouch, FREE)) else {
            return false;
        };
        if n >= *((pouch + ROOM) as *const u32) || item.len() >= ROOM_FOR_NAME {
            return false;
        }
        *((pouch + FREE) as *mut usize) = *(free as *const usize);
        *(free as *mut usize) = free + NAME;
        *((free + NAME_ROOM) as *mut i32) = ROOM_FOR_NAME as i32;
        let to = (free + NAME) as *mut u8;
        core::ptr::copy_nonoverlapping(item.as_ptr(), to, item.len());
        *to.add(item.len()) = 0;
        *((free + HELD) as *mut i32) = count;
        *((nodes + n as usize * 8) as *mut usize) = free;
        *((pouch + COUNT) as *mut u32) = n + 1;
        true
    }
}

/// The once flag of the Dream World check placed as `placed`, and whether
/// it's set.
///
/// # Safety
/// The table's offsets are this build's.
#[inline(never)]
#[unsafe(link_section = ".far6")]
unsafe fn check<'a>(main: usize, table: &Table<'a>, placed: u64) -> Option<(u32, &'a [u8], bool)> {
    let (flag, vanilla) = find(table.dream, placed)?;
    let o = table.offsets;
    let gd = unsafe { dev::single(main, o.gamedata) }?;
    let given = unsafe { dev::get_bool(main, o, gd, flag) } == Some(true);
    Some((flag, vanilla, given))
}

/// The chest whose AI's actor object is `ai` is opening on `give`. When it's a Dream World check
/// that gave its item, it gives its vanilla drop instead, the answer;
/// before that, the get's grants go to Link's own pouch too, up to
/// `give`'s.
///
/// # Safety
/// The table's offsets are this build's, `ai` a live AI's actor object.
#[inline(never)]
#[unsafe(link_section = ".far6")]
pub(super) unsafe fn opening<'a>(
    main: usize,
    table: &Table<'a>,
    ai: usize,
    give: Option<&[u8]>,
) -> Option<&'a [u8]> {
    let placed = unsafe { placed(at(ai, ACTOR)?) }?;
    let (flag, vanilla, given) = unsafe { check(main, table, placed) }?;
    if given {
        return Some(vanilla);
    }
    let get = DreamGet {
        flag,
        item: fnv(give?),
    };
    shared(main).with(|l| l.dream_opened(get));
    None
}

/// The drop the holder `actor` gives in place of its own: its vanilla
/// one, once it's a Dream World check that gave its item.
///
/// # Safety
/// The table's offsets are this build's, `actor` a live game actor.
#[inline(never)]
#[unsafe(link_section = ".far6")]
pub(super) unsafe fn given<'a>(main: usize, table: &Table<'a>, actor: usize) -> Option<&'a [u8]> {
    let placed = unsafe { placed(actor) }?;
    match unsafe { check(main, table, placed) }? {
        (_, vanilla, true) => Some(vanilla),
        _ => None,
    }
}

/// The pouch add takes `count` of `item` for `reason`. During a Dream World
/// check's get, while the swap holds, put it in the stash too, and once
/// it's the get's own item, mark the check given.
///
/// # Safety
/// The table's offsets are this build's.
#[inline(never)]
#[unsafe(link_section = ".far6")]
pub(super) unsafe fn granted(main: usize, table: &Table, item: &[u8], count: i32, reason: u32) {
    if swapping(reason) {
        return;
    }
    let Some(get) = shared(main).with(|l| l.dream()) else {
        return;
    };
    let o = table.offsets;
    unsafe {
        if let Some(pouch) = stash(main, o)
            && bank(pouch, item, count)
            && fnv(item) == get.item
            && let Some(gd) = dev::single(main, o.gamedata)
        {
            dev::set_bool(main, o, gd, get.flag, true);
            shared(main).with(|l| l.dream_given());
        }
    }
}
