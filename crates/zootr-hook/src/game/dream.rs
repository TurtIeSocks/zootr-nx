//! The Hall of Fallen Foes' pouch swap, as the hook meets it (see
//! [`crate::dream`]). While the swap holds, the pouch system keeps Link's
//! own pouch in a stash: a list of nodes, each an item's name and count.
//! The way out puts back his life and magic, adds every node back with
//! [`RESTORED`], then puts back his rupees. A node the hook adds there
//! comes back with the rest, its effect (a Heart Container's heart)
//! included. See `docs/research/dream-world-pouch-swap.md`.

use super::{at, chests, dev, name, rescue, shared};
use crate::dream::{find, owned, pouched, swapping};
use crate::layout::actor::{Actor, AiActor, Placement};
use crate::layout::data::{GameData, String64};
use crate::layout::pouch::{Pouch, StashNode};
use crate::layout::{At, Pointers};
use crate::saved::{self, Saved};
use crate::shared::DreamGet;
use crate::table::fnv;
use crate::{Offsets, Table};

/// A stash node's room for its name.
const ROOM_FOR_NAME: usize = 64;
/// More nodes than the stash makes room for, so a bad count stops here.
const MOST: u32 = 1024;

/// The placement hash of `actor`.
///
/// # Safety
/// `actor` is null or a live game actor ([`AiActor::ACTOR`]).
pub(super) unsafe fn placed(actor: At<Actor>) -> Option<u64> {
    unsafe {
        actor
            .to(Actor::PLACEMENT)
            .map(|record| record.get(Placement::HASH))
    }
}

/// The pouch system, while the swap holds Link's own pouch in its stash.
///
/// # Safety
/// The offsets are this build's.
pub(super) unsafe fn stash(main: usize, o: &Offsets) -> Option<At<Pouch>> {
    let pouch = unsafe { o.manager.of(main) }?;
    let n = unsafe { pouch.get(Pouch::STASHED) };
    (n > 0 && n <= MOST).then_some(pouch)
}

/// The stash node holding `item`.
///
/// # Safety
/// `pouch` is what [`stash`] answered.
unsafe fn node(pouch: At<Pouch>, item: &[u8]) -> Option<At<StashNode>> {
    let n = unsafe { pouch.get(Pouch::STASHED) }.min(MOST) as usize;
    let rows = unsafe { pouch.to(Pouch::STASH) }?;
    let mut i = 0;
    while i < n {
        let node = unsafe { rows.pick(i) };
        if let Some(node) = node
            && unsafe { name(node.within(StashNode::NAME).chars()) } == Some(item)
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
pub(super) unsafe fn stashed(pouch: At<Pouch>, item: &[u8]) -> bool {
    unsafe { node(pouch, item) }.is_some()
}

/// Put `count` of `item` in the stash: on its node, or on a free node
/// added last. False when it has no room.
///
/// # Safety
/// `pouch` is what [`stash`] answered.
unsafe fn bank(pouch: At<Pouch>, item: &[u8], count: i32) -> bool {
    unsafe {
        if let Some(node) = node(pouch, item) {
            // Under 1 is owned with no stock (its `IsGet` alone).
            let held = node.get(StashNode::HELD).max(0) + count;
            node.set(StashNode::HELD, held);
            return true;
        }
        let n = pouch.get(Pouch::STASHED);
        let (Some(rows), Some(free)) = (pouch.to(Pouch::STASH), pouch.to(Pouch::STASH_FREE)) else {
            return false;
        };
        if n >= pouch.get(Pouch::STASH_ROOM) || item.len() >= ROOM_FOR_NAME {
            return false;
        }
        let text = free.within(StashNode::NAME);
        pouch.set(Pouch::STASH_FREE, free.get(StashNode::NEXT));
        free.set(StashNode::NAMED, text);
        free.set(StashNode::NAME_ROOM, ROOM_FOR_NAME as i32);
        let to = text.0 as *mut u8;
        core::ptr::copy_nonoverlapping(item.as_ptr(), to, item.len());
        *to.add(item.len()) = 0;
        free.set(StashNode::HELD, count);
        rows.nth(n as usize).set(Pointers::FIRST, free);
        pouch.set(Pouch::STASHED, n + 1);
        true
    }
}

/// The once flag of the Dream World check placed as `placed`, its vanilla
/// drop, and whether the flag is set.
///
/// # Safety
/// The table's offsets are this build's.
unsafe fn check<'a>(main: usize, table: &Table<'a>, placed: u64) -> Option<(u32, &'a [u8], bool)> {
    let (flag, vanilla) = find(table.dream, placed)?;
    let o = table.offsets;
    let gd = unsafe { dev::single(main, o.gamedata) }?;
    let given = unsafe { dev::get_bool(main, o, gd, Saved::at(flag)) } == Some(true);
    Some((flag, vanilla, given))
}

/// The chest whose AI's actor object is `ai` is opening on `give`. When it's a Dream World check
/// that gave its item, it gives its vanilla drop instead, the answer;
/// before that, the get's grants go to Link's own pouch too, up to
/// `give`'s.
///
/// # Safety
/// The table's offsets are this build's, `ai` a live AI's actor object.
pub(super) unsafe fn opening<'a>(
    main: usize,
    table: &Table<'a>,
    ai: At<AiActor>,
    give: Option<&[u8]>,
) -> Option<&'a [u8]> {
    let placed = unsafe { placed(ai.to(AiActor::ACTOR)?) }?;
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
pub(super) unsafe fn given<'a>(
    main: usize,
    table: &Table<'a>,
    actor: At<Actor>,
) -> Option<&'a [u8]> {
    let placed = unsafe { placed(actor) }?;
    match unsafe { check(main, table, placed) }? {
        (_, vanilla, true) => Some(vanilla),
        _ => None,
    }
}

/// The item name in the String64 `id`, if the seed wrote one.
///
/// # Safety
/// `gd` is the live GameData.
unsafe fn item<'a>(gd: At<GameData>, id: Saved<saved::String64>) -> Option<&'a [u8]> {
    unsafe { name(rescue::text(gd, id)?.within(String64::FIRST).ptr()) }
}

/// Link takes the pickup dropped at spot `i`. While the swap holds, its
/// grant goes to Link's own pouch too.
///
/// # Safety
/// The offsets are this build's.
pub(super) unsafe fn picked(main: usize, o: &Offsets, i: u32) {
    if unsafe { stash(main, o) }.is_some() {
        shared(main).with(|l| l.dream_opened(DreamGet::of_pickup(i)));
    }
}

/// Set the Bool of each item a Dream World pickup's steps ask for, while
/// Link owns it: in the Hall its `IsGet` tells of the Hall's pouch, not his.
///
/// # Safety
/// The offsets are this build's.
pub(super) unsafe fn own(main: usize, o: &Offsets) {
    unsafe {
        let Some(gd) = dev::single(main, o.gamedata) else {
            return;
        };
        let Some(owns) = chests::progression_owned(main, o) else {
            return;
        };
        let mut k = 0;
        loop {
            let (asked, flag) = owned(k);
            let Some(item) = item(gd, asked) else {
                return;
            };
            if let Some(flag) = dev::get_u64(main, o, gd, flag) {
                let (flag, now) = (Saved::at(flag as u32), owns(item));
                if dev::get_bool(main, o, gd, flag) != Some(now) {
                    dev::set_bool(main, o, gd, flag, now);
                }
            }
            k += 1;
        }
    }
}

/// The pouch add takes `count` of `item` for `reason`. During a Dream World
/// check's get, while the swap holds, put it in the stash too, and once
/// it's the get's own item, mark the check given. A pickup's goes there
/// under its name in Link's pouch: a stand-in's own is only its actor's.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn granted(main: usize, table: &Table, item: &[u8], count: i32, reason: u32) {
    if swapping(reason) {
        return;
    }
    let Some(get) = shared(main).with(|l| l.dream()) else {
        return;
    };
    let o = table.offsets;
    unsafe {
        if let Some(i) = get.spot() {
            shared(main).with(|l| l.dream_given());
            if let Some(pouch) = stash(main, o)
                && let Some(gd) = dev::single(main, o.gamedata)
                && let Some(item) = self::item(gd, pouched(i))
                && bank(pouch, item, count)
            {
                own(main, o);
            }
            return;
        }
        if let Some(pouch) = stash(main, o)
            && bank(pouch, item, count)
            && fnv(item) == get.item
            && let Some(gd) = dev::single(main, o.gamedata)
        {
            dev::set_bool(main, o, gd, Saved::at(get.flag), true);
            shared(main).with(|l| l.dream_given());
        }
    }
}
