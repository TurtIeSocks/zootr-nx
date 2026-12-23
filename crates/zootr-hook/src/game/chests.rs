//! What the hooks do to chests: listing the ones a map makes, picking the
//! level each gives, and recreating the closed ones when the pouch grows.

use core::ffi::CStr;

use super::{Hash, MAX, at, dev, dream, func, name, shared};
use crate::layout::actor::{Actor, AiActor, Buffer, Components, DropRead, Placed, Text};
use crate::layout::chest::{ContentNode, Holder, HolderName, HolderSlot, Params};
use crate::layout::{At, Field, Pointers};
use crate::low::LOW;
use crate::{CHESTS, Chest, IF, List, Offsets, Table, after_grant, give, pick};

/// The pouch count of a name.
pub(super) type Count = unsafe extern "C" fn(usize, *const *const u8, u32, u32) -> i32;
type Delete = unsafe extern "C" fn(usize, usize) -> bool;
type Create = unsafe extern "C" fn(usize, usize, *const usize, usize) -> bool;

/// The placement param a chest's drop is bound from as the room loads.
const DROP: &[u8] = b"Drop__DropActor";
/// The holder slot a chest's content is made in.
const CONTENT: &CStr = c"Content";
/// Its hash, which a holder lists the slot by.
const CONTENT_SLOT: u32 = 0x4290_322e;
/// More params than any placement has, so a bad count stops here.
const PARAMS: i32 = 256;
/// More slot names than any holder has, so a bad count stops here.
const SLOTS: u32 = 64;

/// List the chest `node` makes content for, when that's a line level.
///
/// # Safety
/// `node` is the create node's run argument.
pub(super) unsafe fn record(main: usize, table: &Table, node: usize) -> Option<()> {
    // Node inputs carry flags in their low bits.
    let bound = |input| {
        unsafe { at(node, input) }
            .map(|v| v & !3)
            .filter(|&v| v != 0)
    };
    let node = At::<ContentNode>::new(node);
    let key = unsafe { name(input(bound, ContentNode::SLOT)?.peek(0).chars()) }?;
    if *key != *CONTENT.to_bytes() {
        return None;
    }
    let file = unsafe { name(input(bound, ContentNode::ACTOR)?.peek(0).chars()) }?;
    let (line, _, level) = table.find(file)?;
    let index = unsafe { *input(bound, ContentNode::INDEX)?.ptr() };
    let actor = unsafe { node.within(ContentNode::NODE).actor()? };
    let holder = unsafe { holder(actor)? };
    let chest = Chest {
        actor: actor.0,
        holder: holder.0,
        name: level.drop.as_ptr() as usize,
        index,
        line,
        done: false,
    };
    shared(main).with(|l| {
        l.made(chest);
        // One made as ammo's Red Rupee copy gives the supply Link is low
        // on from the next refresh.
        l.inventory_changed();
    });
    Some(())
}

/// The input `field` of a create node, by what `bound` finds at its place.
#[inline(always)]
fn input<T>(
    bound: impl Fn(usize) -> Option<usize>,
    field: Field<ContentNode, At<T>>,
) -> Option<At<T>> {
    bound(field.at()).map(At::new)
}

/// The holder of `actor`, an AI's actor object.
///
/// # Safety
/// `actor` is a live actor's.
pub(super) unsafe fn holder(actor: At<AiActor>) -> Option<At<Holder>> {
    unsafe { actor.to(AiActor::ACTOR)?.part(Components::HOLDER) }
}

/// Recreate the content of every closed chest of `added`'s lines as the
/// level it gives once `added` is owned.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn recreate(main: usize, table: &Table, added: &[u8]) -> Option<()> {
    let owns = unsafe { progression_owned(main, table.offsets) }?;
    for (line, next) in after_grant(table, added, &owns) {
        unsafe { remake(main, table, line, next.as_ptr() as usize) };
    }
    Some(())
}

/// A loose pickup may be added under its stand-in name. Refresh the closed
/// chests from the pouch once the get is over.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn refresh(main: usize, table: &Table) -> Option<()> {
    let owns = unsafe { progression_owned(main, table.offsets) }?;
    let shared = shared(main);
    for (line, _, levels) in table.lines() {
        let loaded = shared.with(|l| l.chests().iter().any(|c| c.line == line && !c.done));
        if loaded && let Some(next) = give(table, levels, &owns) {
            unsafe { remake(main, table, line, next.as_ptr() as usize) };
        }
    }
    Some(())
}

/// Recreate the content of every closed chest of `line` as `next`.
///
/// # Safety
/// The table's offsets are this build's, `next` a table name's address.
unsafe fn remake(main: usize, table: &Table, line: u16, next: usize) {
    let stale = |c: &Chest| c.line == line && !c.done;
    for i in 0..CHESTS {
        unsafe { hold(main, table.offsets, i, CONTENT_SLOT, next, stale) };
    }
}

/// Recreate what listed holder `i` holds in its slot `key` as `next`, if
/// it holds another level and `ours` picks it.
///
/// # Safety
/// The offsets are this build's, `next` a table name's address.
pub(super) unsafe fn hold(
    main: usize,
    o: &Offsets,
    i: usize,
    key: u32,
    next: usize,
    ours: impl Fn(&Chest) -> bool,
) {
    let shared = shared(main);
    // Claimed under the lock, swapped outside it, since create may reach
    // code that makes chests.
    let claimed = shared.with(|l| {
        let c = l.chests().get_mut(i)?;
        let stale = ours(c) && c.name != next;
        stale.then(|| core::mem::replace(c, Chest { name: next, ..*c }))
    });
    let Some(old) = claimed else {
        return;
    };
    let done = unsafe { swap(main, o, &old, key, shared.name_at(i)) };
    if done != Some(true) {
        shared.with(|l| {
            if let Some(c) = l.chests().get_mut(i) {
                c.name = old.name;
                c.done |= done.is_none();
            }
            // Create can refuse just after a map loads: try again next frame.
            if done.is_some() {
                l.inventory_changed();
            }
        });
    }
}

/// Delete what `chest` holds in its slot `key` and create `name` there.
/// `None` when the chest fails its check, else whether create took it.
///
/// # Safety
/// The offsets are this build's, `name` holds a table name's address.
unsafe fn swap(
    main: usize,
    o: &Offsets,
    chest: &Chest,
    key: u32,
    name: *const usize,
) -> Option<bool> {
    let slot = unsafe { slot(main, o, chest, key)? };
    let owner = unsafe { At::<Holder>::new(chest.holder).to(Holder::OWNER)? };
    unsafe {
        let delete: Delete = func(main, o.delete);
        let create: Create = func(main, o.create);
        delete(0, slot.0);
        // Create waits for the old actor to die unless the slot's
        // request id is cleared.
        let id = slot.within(HolderSlot::REQUEST).ptr();
        let old = *id;
        *id = -1;
        let made = create(slot.0, owner.0, name, 0);
        if !made && *id == -1 {
            *id = old;
        }
        Some(made)
    }
}

/// `chest`'s slot `key`, if its holder still gives one there.
///
/// # Safety
/// The offsets are this build's, `chest` was made in this map.
unsafe fn slot(main: usize, o: &Offsets, chest: &Chest, key: u32) -> Option<At<HolderSlot>> {
    let holder = At::<Holder>::new(chest.holder);
    let n = unsafe { holder.get(Holder::COUNT) };
    if n > SLOTS {
        return None;
    }
    let names = unsafe { holder.to(Holder::NAMES)? };
    let entry = (0..n as usize)
        .map(|i| names.nth(i))
        .find(|e| unsafe { e.get(HolderName::HASH) } == key)?;
    if chest.index >= unsafe { entry.get(HolderName::COUNT) } {
        return None;
    }
    let slot = unsafe { entry.to(HolderName::SLOTS)?.pick(chest.index as usize)? };
    let vtable = unsafe { slot.get(HolderSlot::VTABLE) };
    (vtable == main + o.slot_vtable as usize).then_some(slot)
}

/// The actor the drop reader's `placement` argument places.
///
/// # Safety
/// As [`drop_value`].
unsafe fn placed(placement: usize) -> Option<At<Actor>> {
    unsafe { At::<DropRead>::new(placement).to(DropRead::ACTOR) }
}

/// The placement's `Drop__DropActor` string.
///
/// # Safety
/// `placement` is the reader's placement argument.
pub(super) unsafe fn drop_value(placement: usize) -> Option<*mut u8> {
    let list = unsafe {
        placed(placement)?
            .part(Components::PLACED)?
            .to(Placed::PARAMS)?
    };
    let count = unsafe { list.get(Params::COUNT) };
    if !(0..=PARAMS).contains(&count) {
        return None;
    }
    let (names, values) = unsafe { (list.to(Params::NAMES)?, list.to(Params::VALUES)?) };
    (0..count as usize)
        .find(|&i| {
            unsafe { name(names.nth(i).get(Pointers::FIRST).chars()) }.is_some_and(|n| *n == *DROP)
        })
        .and_then(|i| unsafe { values.pick(i) })
        .map(|v| v.0 as *mut u8)
}

/// Write what the holder placed as `placement` should give over the fixed
/// string at `value`, when it has room: its vanilla drop once a Dream World
/// check gave its item, else the level Link should get.
///
/// # Safety
/// `placement` is the reader's placement argument, `value` its param's
/// string buffer.
pub(super) unsafe fn rewrite(main: usize, table: &Table, placement: usize, value: *mut u8) {
    let give = (unsafe { placed(placement) })
        .and_then(|a| unsafe { dream::given(main, table, a) })
        .or_else(|| {
            // A supply stays out of the placement: its name wouldn't say
            // which line the chest is.
            (unsafe { name(value) }).and_then(|now| unsafe { level_for(main, table, now, false) })
        });
    let Some(give) = give else {
        return;
    };
    let text = At::<Text>::new(value as usize);
    let buffer = text.outer(Buffer::OWN);
    let (top, cap) = unsafe { (buffer.get(Buffer::TEXT), buffer.get(Buffer::ROOM)) };
    if top != text || cap <= give.len() as i32 {
        return;
    }
    // SAFETY: the buffer holds `cap` bytes, more than the name and NUL.
    unsafe {
        core::ptr::copy_nonoverlapping(give.as_ptr(), value, give.len());
        *value.add(give.len()) = 0;
    }
}

/// Whether Link owns a pouch name.
///
/// # Safety
/// The offsets are this build's.
pub(super) unsafe fn owned(main: usize, o: &Offsets) -> Option<impl Fn(&[u8]) -> bool> {
    let manager = unsafe { at(main, o.manager as usize) }?;
    let count: Count = unsafe { func(main, o.count) };
    Some(move |pouch: &[u8]| unsafe { count(manager, &pouch.as_ptr(), 0, 0) } > 0)
}

/// A stand-in can set a level's ownership flag and capacity without adding
/// stock under the original pouch name. A name that's a
/// BoolExp's ([`IF`]) is owned while that holds, and a supply's ([`LOW`])
/// while its Bool is set.
///
/// # Safety
/// The offsets are this build's.
pub(super) unsafe fn progression_owned(main: usize, o: &Offsets) -> Option<impl Fn(&[u8]) -> bool> {
    let count = unsafe { owned(main, o) }?;
    let gd = unsafe { dev::single(main, o.gamedata) };
    let flagged = move |pouch: &[u8]| gd.is_some_and(|gd| unsafe { owns_flag(main, o, gd, pouch) });
    // In the Hall of Fallen Foes, Link's own pouch is in its stash.
    let stash = unsafe { dream::stash(main, o) };
    Some(move |pouch: &[u8]| match stash {
        // The table's names end with a 0.
        _ if pouch.starts_with(IF.as_bytes()) => gd.is_some_and(|gd| unsafe {
            let hash: Hash = func(main, o.hash);
            dev::get_bool_exp(main, o, gd, hash(pouch.as_ptr(), 0)) == Some(true)
        }),
        _ if pouch.starts_with(LOW.as_bytes()) => flagged(pouch),
        Some(stash) => unsafe { dream::stashed(stash, pouch) },
        None => count(pouch) || flagged(pouch),
    })
}

/// # Safety
/// The GameData manager and offsets are this build's.
unsafe fn owns_flag(main: usize, o: &Offsets, gd: usize, pouch: &[u8]) -> bool {
    const PREFIX: &[u8] = b"IsGet.";
    let mut key = [0; PREFIX.len() + MAX + 1];
    if pouch.len() > MAX {
        return false;
    }
    key[..PREFIX.len()].copy_from_slice(PREFIX);
    // SAFETY: The bounded pouch name fits after the prefix and before the NUL.
    unsafe {
        core::ptr::copy_nonoverlapping(
            pouch.as_ptr(),
            key.as_mut_ptr().add(PREFIX.len()),
            pouch.len(),
        );
    }
    let hash: Hash = unsafe { func(main, o.hash) };
    let hash = unsafe { hash(key.as_ptr(), 0) };
    unsafe { dev::get_bool(main, o, gd, hash) == Some(true) }
}

/// The level to give in place of `now`, when it needs changing: with
/// `supplies`, the one Link is low on in place of ammo he can't fire.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn level_for<'a>(
    main: usize,
    table: &Table<'a>,
    now: &[u8],
    supplies: bool,
) -> Option<&'a [u8]> {
    let owns = unsafe { progression_owned(main, table.offsets) }?;
    let (_, levels, _) = table.find(now)?;
    let level = match supplies {
        true => give(table, levels, &owns),
        false => pick(levels, &owns),
    };
    level.filter(|&give| give != now)
}
