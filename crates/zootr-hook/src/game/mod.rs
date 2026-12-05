//! The hooks as the game runs them: the entry stubs the patches branch to,
//! the handlers behind them, and the reads of the game's memory they share.

use core::{arch::asm, arch::global_asm, slice};

use crate::{
    CAVE, Credit, Credited, DEV, Found, HEADER, Header, ICE_TRAPS, LIST, List, OFFSETS, Shared,
    TABLE, Table, fnv, keys, nearest,
};

mod arrows;
mod bracelet;
mod bunny;
mod chests;
mod cursor;
mod dev;
mod dream;
mod feather;
mod fish;
mod freeze;
mod full_wallets;
mod landing;
mod look;
mod menu;
mod refill;
mod rescue;
mod rt;
mod songbook;
mod start;
mod swap;
mod swim;
mod weapon_bags;
mod znx;
mod zr;

use chests::{Count, drop_value, level_for, owned, record, recreate, rewrite};

type Childhood = unsafe extern "C" fn(usize) -> bool;
/// The equipment menu's test of whether the cell named by its second
/// argument is worn.
type WornTest = unsafe extern "C" fn(usize, *const *const u8) -> bool;
type Setter = unsafe extern "C" fn(*mut u8, *const *const u8, *const *const u8);
type Reader = unsafe extern "C" fn(*mut u8, *const u8, usize, usize) -> usize;
/// The game's name hash, as the nock and the chest list use it.
type Hash = unsafe extern "C" fn(*const u8, u32) -> u32;

/// The argument the chest's get event gives and shows.
const KEY: &[u8] = b"ContentName";
/// Longer than any actor name, so a runaway string stops here.
const MAX: usize = 128;
/// The game actor of an AI's actor object (`[[node + 8] + 8]`): the one
/// with the components and the placement record.
const ACTOR: usize = 0x1f0;

// The call sites `bl` to content_name, drop_actor, run_speed, the
// controller reads and seed_guide, and the hooked functions reach their
// entries, each at its offset in `entry`, one word apart in the order the
// table below lays them out. A hooked function comes in one of three
// ways: a `b` over its pacibsp (an entry hook), a `bl` from each of its
// callers in place of theirs to it (a call wrap: the pouch add, the drop
// selector), or a `bl` inside its body (a body hook: Link's update, the
// Items page build, the UI update). The last two leave the function's
// first word alone, and nothing branches into its middle, so a build that
// translates the game's code ahead of time lifts it whole.
// The opening node is in x20 at both content_name call sites.
//
// A function hook keeps every argument register and the link register,
// calls its handler, runs the pacibsp it replaced with the same sp, and
// goes on through its slot at `SLOTS`, where the patch writes a `b`
// past that pacibsp. With `sign` off it runs no pacibsp: a call wrap's
// slot `b`s to the function's own, and a body hook's slot runs the word
// its `bl` took the place of, then `ret`s past that `bl`. A controller
// read calls the game's `GetNpadStates` stub through its own slot, where
// the patch writes a `b` to the stub. Every branch is direct, so a build
// that translates the game's code ahead of time can follow each one: it
// lifts an import stub as an import, never as code a pointer could reach.
global_asm!(
    ".macro function_hook handler, resume, may_skip=0, sign=1",
    "sub sp, sp, #0xd0",
    "stp x0, x1, [sp]",
    "stp x2, x3, [sp, #0x10]",
    "stp x4, x5, [sp, #0x20]",
    "stp x6, x7, [sp, #0x30]",
    "stp x8, x30, [sp, #0x40]",
    "stp q0, q1, [sp, #0x50]",
    "stp q2, q3, [sp, #0x70]",
    "stp q4, q5, [sp, #0x90]",
    "stp q6, q7, [sp, #0xb0]",
    "bl \\handler",
    ".if \\may_skip",
    "mov w9, w0",
    ".endif",
    "ldp q6, q7, [sp, #0xb0]",
    "ldp q4, q5, [sp, #0x90]",
    "ldp q2, q3, [sp, #0x70]",
    "ldp q0, q1, [sp, #0x50]",
    "ldp x8, x30, [sp, #0x40]",
    "ldp x6, x7, [sp, #0x30]",
    "ldp x4, x5, [sp, #0x20]",
    "ldp x2, x3, [sp, #0x10]",
    "ldp x0, x1, [sp]",
    "add sp, sp, #0xd0",
    ".if \\may_skip",
    "cbnz w9, 1f",
    ".endif",
    ".if \\sign",
    "pacibsp",
    ".endif",
    "b \\resume",
    ".if \\may_skip",
    "1: ret",
    ".endif",
    ".endm",
    // A hook that runs its handler after the function returns, for a
    // function called with no stack arguments: it calls the function
    // through the pacibsp and slot, keeps its result, hands the handler
    // that result and the function's first argument, and then returns to
    // the function's caller. With `keep` off, the handler's answer goes
    // back in the result's place.
    ".macro function_hook_after handler, resume, keep=1",
    "stp x29, x30, [sp, #-0x30]!",
    "mov x29, sp",
    "str x0, [sp, #0x18]",
    "bl 1f",
    ".if \\keep",
    "str x0, [sp, #0x10]",
    "str q0, [sp, #0x20]",
    ".endif",
    "ldr x1, [sp, #0x18]",
    "bl \\handler",
    ".if \\keep",
    "ldr q0, [sp, #0x20]",
    "ldr x0, [sp, #0x10]",
    ".endif",
    "ldp x29, x30, [sp], #0x30",
    "ret",
    "1:",
    "pacibsp",
    "b \\resume",
    ".endm",
    // A controller read: calls the game's stub through `stub`, then hands
    // the states it wrote and their count to `npad_states`.
    ".macro npad_read stub",
    "stp x29, x30, [sp, #-0x20]!",
    "mov x29, sp",
    "str x0, [sp, #0x10]",
    "bl \\stub",
    "mov x1, x0",
    "ldr x0, [sp, #0x10]",
    "bl npad_states",
    "ldp x29, x30, [sp], #0x20",
    "ret",
    ".endm",
    ".section .text.entry, \"ax\"",
    ".global entries",
    "entries:",
    "b content_name_entry",
    "b drop_actor",
    "b map_loaded_entry",
    "b chest_made_entry",
    "b granted_entry",
    "b link_update_entry",
    "b run_speed",
    "b picked_entry",
    "b npad_full_entry",
    "b npad_handheld_entry",
    "b npad_dual_entry",
    "b items_built_entry",
    "b items_left_entry",
    "b ui_update_entry",
    "b taken_entry",
    "b nocked_entry",
    "b emptied_entry",
    "b seed_guide",
    "b equipment_built_entry",
    "b equipment_left_entry",
    "b resident_made_entry",
    "b gear_child_entry",
    "b gear_hud_entry",
    "b gear_create_entry",
    "b gear_menu_entry",
    "b gear_worn_entry",
    "b gear_mark_entry",
    "b ocarina_input_entry",
    "b select_drops_entry",
    "b pickup_count",
    "b shop_select",
    "b fish_size",
    "b zr_first",
    "b lift_grade_entry",
    "b lift_target",
    "b bracelet_worn",
    "b guides_set_entry",
    "b system_update_entry",
    "b preset_map_entry",
    "b preset_sound_entry",
    "b minus_header_entry",
    "b jump_check_entry",
    "b song_guides_entry",
    "entries_end:",
    "map_loaded_resume:",
    "brk #0",
    "chest_made_resume:",
    "brk #0",
    "picked_resume:",
    "brk #0",
    "items_left_resume:",
    "brk #0",
    "taken_resume:",
    "brk #0",
    "nocked_resume:",
    "brk #0",
    "emptied_resume:",
    "brk #0",
    "equipment_built_resume:",
    "brk #0",
    "equipment_left_resume:",
    "brk #0",
    "resident_made_resume:",
    "brk #0",
    "ocarina_input_resume:",
    "brk #0",
    "lift_grade_resume:",
    "brk #0",
    "guides_set_resume:",
    "brk #0",
    "system_update_resume:",
    "brk #0",
    "jump_check_resume:",
    "brk #0",
    "song_guides_resume:",
    "brk #0",
    // The call wraps' slots: each a `b` to its function's first word.
    // The hook's own calls of the pouch add come here too.
    ".global add_to_pouch",
    "add_to_pouch:",
    "granted_resume:",
    "brk #0",
    "select_drops_resume:",
    "brk #0",
    // The body hooks' slots, two words each: the word the `bl` took the
    // place of, then `ret`.
    "link_update_resume:",
    "brk #0",
    "brk #0",
    "items_built_resume:",
    "brk #0",
    "brk #0",
    "ui_update_resume:",
    "brk #0",
    "brk #0",
    "npad_full_stub:",
    "brk #0",
    "npad_handheld_stub:",
    "brk #0",
    "npad_dual_stub:",
    "brk #0",
    ".global tick_stub",
    "tick_stub:",
    "brk #0",
    ".global tick_frequency_stub",
    "tick_frequency_stub:",
    "brk #0",
    "preset_map_rebuild:",
    "brk #0",
    "preset_map_store:",
    "brk #0",
    "preset_sound_default:",
    "brk #0",
    "preset_sound_table:",
    "brk #0",
    "minus_header_resume:",
    "brk #0",
    ".text",
    "content_name_entry:",
    "mov x4, x20",
    "b content_name",
    "gear_child_entry:",
    "mov w1, w20",
    "b gear_child",
    // In place of the boots icon's `ldrb w8, [x8, #0x5c0]`: x8 is the HUD
    // status, and the answer goes back in w8.
    "gear_hud_entry:",
    "stp x29, x30, [sp, #-0x10]!",
    "ldrb w0, [x8, #0x5c0]",
    "bl gear_hud",
    "mov w8, w0",
    "ldp x29, x30, [sp], #0x10",
    "ret",
    // A section of their own, so the build packs these stubs like any
    // function.
    ".pushsection .text.equip_stubs, \"ax\"",
    // In place of each equipment creation's `bl` to the creator: saves the
    // creator's register args (its stack args stay put), asks `gear_create`
    // which name to make, then goes on to the creator as the call would.
    "gear_create_entry:",
    "stp x29, x30, [sp, #-0x60]!",
    "stp x0, x1, [sp, #0x10]",
    "stp x2, x3, [sp, #0x20]",
    "stp x4, x5, [sp, #0x30]",
    "stp x6, x7, [sp, #0x40]",
    "str x8, [sp, #0x50]",
    "mov x0, x1",
    "mov x1, x2",
    "bl gear_create",
    "mov x16, x1",
    "mov x1, x0",
    "ldr x0, [sp, #0x10]",
    "ldp x2, x3, [sp, #0x20]",
    "ldp x4, x5, [sp, #0x30]",
    "ldp x6, x7, [sp, #0x40]",
    "ldr x8, [sp, #0x50]",
    "ldp x29, x30, [sp], #0x60",
    "br x16",
    // In place of the pause menu's `ldrb w25, [x9, #0x5c0]`, its read of
    // whether Link is a child, which greys a child's tunics out. Every
    // register but w25 is the menu's, so all it may hold are kept.
    "gear_menu_entry:",
    "stp x29, x30, [sp, #-0xa0]!",
    "stp x0, x1, [sp, #0x10]",
    "stp x2, x3, [sp, #0x20]",
    "stp x4, x5, [sp, #0x30]",
    "stp x6, x7, [sp, #0x40]",
    "stp x8, x9, [sp, #0x50]",
    "stp x10, x11, [sp, #0x60]",
    "stp x12, x13, [sp, #0x70]",
    "stp x14, x15, [sp, #0x80]",
    "stp x16, x17, [sp, #0x90]",
    "ldrb w0, [x9, #0x5c0]",
    "bl gear_hud",
    "mov w25, w0",
    "ldp x0, x1, [sp, #0x10]",
    "ldp x2, x3, [sp, #0x20]",
    "ldp x4, x5, [sp, #0x30]",
    "ldp x6, x7, [sp, #0x40]",
    "ldp x8, x9, [sp, #0x50]",
    "ldp x10, x11, [sp, #0x60]",
    "ldp x12, x13, [sp, #0x70]",
    "ldp x14, x15, [sp, #0x80]",
    "ldp x16, x17, [sp, #0x90]",
    "ldp x29, x30, [sp], #0xa0",
    "ret",
    // In place of the equipment cells' `ccmp w28, #0x0, #0x0, ne`, after
    // `cmp w8, #0x0` on the worn armor's first byte, with the child byte in
    // w28. Its flags pick the cell's worn mark: equal tests the cell's
    // name, else every Kokiri Tunic cell shows as worn. No scratch register
    // is live: both paths reload x8.
    "gear_worn_entry:",
    "stp x29, x30, [sp, #-0x10]!",
    "cmp w8, #0x0",
    "cset w0, eq",
    "mov w1, w28",
    "bl gear_worn",
    "ldp x29, x30, [sp], #0x10",
    "cmp w0, #0x0",
    "ret",
    // In place of the equipment cells' call to the worn test, with the
    // menu in x0, the cell's name in x1 and the worn name at the refresh's
    // [sp, #0x20].
    "gear_mark_entry:",
    "ldr x2, [sp, #0x20]",
    "b gear_mark",
    "select_drops_entry:",
    "function_hook skip_baba_drop, select_drops_resume, 1, 0",
    ".popsection",
    // Link's lift grade, as the game works it out: `lift_grade` answers in
    // the getter's place.
    ".pushsection .text.answer_stubs, \"ax\"",
    "lift_grade_entry:",
    "function_hook_after lift_grade, lift_grade_resume, 0",
    // Link's jump check: `jump_check` answers in its place.
    "jump_check_entry:",
    "function_hook_after jump_check, jump_check_resume, 0",
    // The one-tap songs: Y's guide in the songbook's strip.
    "song_guides_entry:",
    "function_hook_after song_guides, song_guides_resume",
    // Return to Start: the System page's guide and its frames up.
    "guides_set_entry:",
    "function_hook_after guides_set, guides_set_resume",
    "system_update_entry:",
    "function_hook system_update, system_update_resume",
    ".popsection",
    "map_loaded_entry:",
    "function_hook map_loaded, map_loaded_resume",
    "chest_made_entry:",
    "function_hook chest_made, chest_made_resume",
    "granted_entry:",
    "function_hook granted, granted_call, 0, 0",
    // Check for missing starter bags, and fill a new wallet, after the
    // pouch accepts a grant.
    // Forward the add's ninth argument on the stack as well as its registers.
    "granted_call:",
    "sub sp, sp, #0x30",
    "ldr x9, [sp, #0x30]",
    "str x9, [sp]",
    "stp x29, x30, [sp, #0x10]",
    "add x29, sp, #0x10",
    "stp x0, x1, [sp, #0x20]",
    "bl add_to_pouch",
    "str x0, [sp, #8]",
    "ldp x1, x2, [sp, #0x20]",
    "bl ensure_weapon_bags",
    "ldr x0, [sp, #8]",
    "ldp x29, x30, [sp, #0x10]",
    "add sp, sp, #0x30",
    "ret",
    "link_update_entry:",
    "function_hook link_update, link_update_resume, 0, 0",
    "picked_entry:",
    "function_hook picked, picked_resume",
    "taken_entry:",
    "function_hook taken, taken_resume",
    "nocked_entry:",
    "function_hook nocked, nocked_resume",
    "emptied_entry:",
    "function_hook_after emptied, emptied_resume",
    "npad_full_entry:",
    "npad_read npad_full_stub",
    "npad_handheld_entry:",
    "npad_read npad_handheld_stub",
    "npad_dual_entry:",
    "npad_read npad_dual_stub",
    "items_built_entry:",
    "function_hook items_built, items_built_resume, 0, 0",
    "items_left_entry:",
    "function_hook items_left, items_left_resume",
    "ui_update_entry:",
    "function_hook ui_update, ui_update_resume, 0, 0",
    "equipment_built_entry:",
    "function_hook equipment_built, equipment_built_resume",
    "equipment_left_entry:",
    "function_hook equipment_left, equipment_left_resume",
    "ocarina_input_entry:",
    "function_hook ocarina_input, ocarina_input_resume",
    "resident_made_entry:",
    "function_hook resident_made, resident_made_resume",
);

/// `main`, from where the hook starts.
fn main() -> usize {
    let start: usize;
    // SAFETY: a PC-relative address load, nothing else.
    unsafe {
        asm!(
            "adr {s}, __hook_start",
            s = out(reg) start,
            options(nomem, nostack, preserves_flags),
        );
    }
    start - CAVE as usize
}

/// `main` and the table, or `None` before one is written: the patch that
/// builds the hook into the game leaves the table to a cheat, which may
/// land after the hook first runs. With none, every hook leaves the game
/// as it is. Any other magic, or a table that doesn't parse, is a broken
/// install, and stops the game.
fn table() -> Option<(usize, Table<'static>)> {
    let main = main();
    // SAFETY: `TABLE` is zero padding the cheat writes, 8 byte aligned.
    let header = unsafe { &*((main + TABLE as usize) as *const Header) };
    match header.found() {
        Found::Nothing => return None,
        Found::Broken => rt::stop(b"BADTABLE"),
        Found::Table => {}
    }
    let at = (header as *const Header).cast::<u8>();
    let body = unsafe { slice::from_raw_parts(at.add(HEADER), header.body()) };
    match Table::parse(header, body) {
        Some(table) => Some((main, table)),
        None => rt::stop(b"BADTABLE"),
    }
}

/// Run `f` for a function hook, unless there's no table yet.
fn hooked(f: impl FnOnce(usize, &Table)) {
    if let Some((main, table)) = table() {
        f(main, &table);
    }
}

/// The chest list.
fn shared(main: usize) -> &'static Shared {
    // SAFETY: `LIST` is zeroed at start and only ever holds the list.
    unsafe { &*((main + LIST as usize) as *const Shared) }
}

/// The bytes before a NUL, if there is one within `MAX`.
///
/// # Safety
/// `p` is null or readable up to its NUL or `MAX`.
unsafe fn name<'a>(p: *const u8) -> Option<&'a [u8]> {
    if p.is_null() {
        return None;
    }
    let len = (0..MAX).find(|&i| unsafe { *p.add(i) } == 0)?;
    Some(unsafe { slice::from_raw_parts(p, len) })
}

/// The pointer at `p + off`, or `None` if `p` or it is null.
///
/// # Safety
/// `p` is null or readable at `off`.
unsafe fn at(p: usize, off: usize) -> Option<usize> {
    if p == 0 {
        return None;
    }
    let v = unsafe { *((p + off) as *const usize) };
    (v != 0).then_some(v)
}

/// The game's function at `off` in `main`, as the fn pointer type `F`.
///
/// # Safety
/// `off` is a function of type `F` in this build of `main`.
#[inline(always)]
unsafe fn func<F: Copy>(main: usize, off: u32) -> F {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    unsafe { core::mem::transmute_copy(&(main + off as usize)) }
}

/// Called in place of the event argument setter, with its arguments
/// and the opening node.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn content_name(
    request: *mut u8,
    key: *const *const u8,
    value: *const *const u8,
    _: usize,
    node: usize,
) {
    let table = table();
    let main = main();
    // SAFETY: the offsets were found in this build of `main`.
    unsafe {
        let setter: Setter = func(main, OFFSETS.funcs.setter);
        let Some((_, table)) = table else {
            return setter(request, key, value);
        };
        let give = if name(*key).is_some_and(|k| *k == *KEY) {
            let now = name(*value);
            let level = now.and_then(|now| level_for(main, &table, now));
            let mut vanilla = None;
            if let Some(actor) = at(node, 8).and_then(|n| at(n, 8)) {
                shared(main).with(|l| l.opened(actor));
                vanilla = dream::opening(main, &table, actor, level.or(now));
            }
            vanilla.or(level)
        } else {
            None
        };
        let chosen = give.map(<[u8]>::as_ptr);
        // The setter keeps the pointer, and the table's names never move.
        let value = chosen.as_ref().map_or(value, |p| p as *const *const u8);
        setter(request, key, value)
    }
}

/// Called in place of the drop reader, with its arguments.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drop_actor(
    out: *mut u8,
    placement: *const u8,
    a2: usize,
    a3: usize,
) -> usize {
    // SAFETY: the offsets were found in this build of `main`.
    unsafe {
        if let Some((main, table)) = table()
            && let Some(value) = drop_value(placement as usize)
        {
            rewrite(main, &table, placement as usize, value);
        }
        let reader: Reader = func(main(), OFFSETS.funcs.reader);
        reader(out, placement, a2, a3)
    }
}

/// Link is about to nock an arrow or seed with `user`, his EquipmentUser
/// component: he nocks the drawn bow's own.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn nocked(user: usize) {
    hooked(|main, _| unsafe { arrows::nocked(main, user) })
}

/// Link drew a bow with no ammo, and the game picked its message by his
/// age. Only the hooked function's return reaches this.
#[unsafe(no_mangle)]
unsafe extern "C" fn emptied(_: usize, node: usize) {
    hooked(|main, _| unsafe { arrows::emptied(main, node) })
}

/// Called in place of the child test the bow draw asks for its guide, with
/// Link: true picks the Slingshot's ("Shoot Seed"), false the Bow's
/// ("Shoot Arrow"). It follows the drawn bow's projectile, not his age.
///
/// # Safety
/// Only the game calls this, from the rewritten call site.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seed_guide(link: usize) -> bool {
    unsafe {
        if let Some((main, _)) = table()
            && let Some(seeds) = arrows::shoots_seeds(main, link)
        {
            return seeds;
        }
        let child: Childhood = func(main(), OFFSETS.funcs.childhood);
        child(link)
    }
}

/// Called in place of the pickup window's pouch count of the item Link
/// got, with its arguments: the number the window shows. A key copy (a
/// ring, or a key outside its own dungeon) has no pouch count of its own,
/// so it shows its dungeon's key counter. Otherwise the game's own count.
///
/// # Safety
/// Only the game calls this, from the rewritten call site.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pickup_count(
    manager: usize,
    got: *const *const u8,
    a: u32,
    b: u32,
) -> i32 {
    unsafe {
        if let Some((main, table)) = table()
            && let Some(Credit::Int(counter, _) | Credit::Add(counter, _)) =
                name(*got).and_then(|got| table.credit(got))
            && let Some(gd) = dev::single(main, table.offsets.gamedata)
            && let Some(keys) = refill::get_int(gd, counter)
        {
            return keys;
        }
        let count: Count = func(main(), OFFSETS.funcs.count);
        count(manager, got, a, b)
    }
}

/// The equipment slots' child test, at both of its gates (the equip
/// request and the actor it makes), each with the slot in `w20`: whether
/// Link counts as a child for `slot`. Not for the boots in a seed with
/// [`crate::CHILD_GEAR`], so they're made on him. Otherwise the game's own
/// answer, as it gave it.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gear_child(link: usize, slot: u32) -> bool {
    if table().is_some_and(|(_, table)| crate::gear_through(slot, table.flags)) {
        return false;
    }
    unsafe {
        let child: Childhood = func(main(), OFFSETS.funcs.childhood);
        child(link)
    }
}

/// What a creation call made on Link's equipment goes on with: where the
/// actor's name is read from, and the creator.
#[repr(C)]
pub struct Created {
    name: *const *const u8,
    create: usize,
}

/// Where an actor's creation params keep its owner: Link, for his
/// equipment.
const PARAMS_OWNER: usize = 0x70;

/// The equipment code hands an actor's name (`name`, read through) and its
/// creation params to the game's creator. For a child's tunic in a seed
/// with [`crate::CHILD_GEAR`], the name read is the seed's armor for him
/// ([`crate::child_armor`]) instead: every way the game puts armor on him
/// (the menu, the equip refresh, a map load, the menu's Link) goes through
/// one of these calls.
///
/// # Safety
/// Only the game calls this, from a rewritten creation call, with `name`
/// pointing at a name and `params` at its creation params.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gear_create(name: *const *const u8, params: usize) -> Created {
    unsafe {
        let main = main();
        let create = main + OFFSETS.funcs.make_actor as usize;
        let worn = core::ffi::CStr::from_ptr((*name).cast()).to_bytes();
        if let Some(name) = bracelet::worn(main, worn) {
            return Created { name, create };
        }
        let renamed = table().and_then(|(_, table)| {
            let at = crate::child_armor(worn, table.flags)?;
            let link = *((params + PARAMS_OWNER) as *const usize);
            let child: Childhood = func(main, OFFSETS.funcs.childhood);
            (link != 0 && child(link)).then_some(at)
        });
        let Some(at) = renamed else {
            return Created { name, create };
        };
        let cell = &shared(main).child_armor[at];
        cell.store(
            crate::CHILD_ARMOR[at].name().as_ptr() as usize,
            core::sync::atomic::Ordering::Relaxed,
        );
        Created {
            name: cell.as_ptr().cast(),
            create,
        }
    }
}

/// The D-pad's boots icon reads whether Link is a child from the HUD
/// status (`child`), and hides itself for one. Not in a seed with
/// [`crate::CHILD_GEAR`], where he wears them. Without a table, the
/// game's own answer.
#[unsafe(no_mangle)]
extern "C" fn gear_hud(child: bool) -> bool {
    match table() {
        Some((_, table)) => crate::hud_child(child, table.flags),
        None => child,
    }
}

/// The equipment menu asks whether every Kokiri Tunic cell shows as worn
/// rather than testing each cell, for no armor worn (`empty`) and the
/// game's child answer: [`crate::every_kokiri_worn`].
#[unsafe(no_mangle)]
extern "C" fn gear_worn(empty: bool, child: bool) -> bool {
    crate::every_kokiri_worn(empty, child, flags())
}

/// The equipment menu tests whether the cell named `cell` is worn: the
/// game's test, or [`crate::kokiri_worn`] with `worn` the armor slot's
/// name.
///
/// # Safety
/// Only the game calls this, from the rewritten call, with `cell` and
/// `worn` pointing at names.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gear_mark(menu: usize, cell: *const *const u8, worn: *const u8) -> bool {
    unsafe {
        let test: WornTest = func(main(), OFFSETS.funcs.worn);
        if test(menu, cell) {
            return true;
        }
        let (Some(cell), Some(worn)) = (name(*cell), name(worn)) else {
            return false;
        };
        crate::kokiri_worn(cell, worn, flags())
    }
}

/// The table's flags, none without a table.
#[inline(always)]
fn flags() -> u32 {
    table().map_or(0, |(_, table)| table.flags)
}

/// The game makes the resident actors (the player of an age, the
/// cameras, Navi) with their manager, on every area load: keep it for an
/// age swap in place.
#[unsafe(no_mangle)]
extern "C" fn resident_made(manager: usize) {
    hooked(|main, _| {
        let resident = &shared(main).resident;
        resident.store(manager, core::sync::atomic::Ordering::Release)
    })
}

/// A map has started loading: its chests come next.
#[unsafe(no_mangle)]
extern "C" fn map_loaded() {
    hooked(|main, table| {
        shared(main).with(List::clear);
        unsafe { rescue::loaded(main, table.offsets) };
    })
}

/// A holder slot's actor is about to be made by `node`.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn chest_made(node: usize) {
    hooked(|main, table| unsafe {
        record(main, table, node);
    })
}

/// `count` of `name` is about to be added to the pouch for `reason`:
/// credit it, then remake the closed chests of its line. Every holder that
/// adds to the pouch passes here once, so a copy credits its dungeon once.
/// [`picked`] also handles the pickup window. The Hall of Fallen Foes' swap
/// adds its loadout and puts Link's pouch back through here too, which
/// credits nothing; a Dream World check's get also goes to Link's own
/// pouch ([`dream`]).
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn granted(_: usize, added: *const *const u8, _: usize, count: i32, reason: u32) {
    hooked(|main, table| unsafe {
        if let Some(added) = name(*added) {
            dream::granted(main, table, added, count, reason);
            if !crate::dream::swapping(reason) {
                credit(main, table, added, false);
            }
            recreate(main, table, added);
            menu::granted(main, table, added);
        }
    })
}

/// A pickup window is opening on what Link takes (a pot's drop, a
/// freestanding item): credit it. The window's node binds the item's
/// name, its slot at `node + 0x20` tagged in the low 2 bits.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn picked(node: usize) {
    hooked(|main, table| unsafe {
        let slot = at(node, PICKED_NAME).map(|s| s & !3);
        if let Some(added) = slot
            .and_then(|s| at(s, 0))
            .and_then(|p| name(p as *const u8))
        {
            if !shared(main).with(|l| l.noticed(fnv(added))) {
                credit(main, table, added, true);
            }
        }
    })
}

/// Where the pickup window's node keeps its bound `ActorName`.
const PICKED_NAME: usize = 0x20;

/// Set what the table credits `added` with, if anything, unless the other
/// hook (the add, or with `picked` the pickup window) already credited
/// this get.
///
/// # Safety
/// The table's offsets are this build's.
unsafe fn credit(main: usize, table: &Table, added: &[u8], picked: bool) {
    let Some(credit) = table.credit(added) else {
        return;
    };
    let note = Credited {
        name: fnv(added),
        picked,
    };
    if !shared(main).with(|l| l.first_credit(note)) {
        return;
    }
    if credit == Credit::Freeze {
        shared(main)
            .traps
            .fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        return;
    }
    // SAFETY: the offsets were found in this build of `main`.
    let Some(gd) = (unsafe { dev::single(main, table.offsets.gamedata) }) else {
        return;
    };
    unsafe {
        match credit {
            Credit::Bool(hash) => dev::set_bool(main, table.offsets, gd, hash, true),
            Credit::Int(hash, n) => refill::set_int(gd, hash, n),
            Credit::Add(hash, n) => refill::add_int(gd, hash, n),
            Credit::Freeze => {}
        }
    }
}

/// Link takes a pickup into the pouch, window or not: set the flag of the
/// twinned holder it dropped from. A repeat take opens no window, so
/// `picked` misses it, and skips the pickup's own event too.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn taken(pouched: usize) {
    hooked(|main, table| unsafe {
        shared(main).with(List::inventory_changed);
        if table.spots == 0 {
            return;
        }
        let Some(actor) = at(pouched, OWNER) else {
            return;
        };
        let Some(name) = at(actor, ACTOR_NAME).and_then(|p| name(p as *const u8)) else {
            return;
        };
        let lies = *((actor + dev::POSITION) as *const [f32; 3]);
        let Some(gd) = dev::single(main, table.offsets.gamedata) else {
            return;
        };
        // A flag missing from GameData counts as picked, so nothing sets it.
        let picked = |flag| dev::get_bool(main, table.offsets, gd, flag) != Some(false);
        // A key missing from GameData counts as broken, as before keys
        // were asked.
        let whole = |placed| key_entries(gd).and_then(|e| keys::value(e, placed)) == Some(0);
        let spots = (0..table.spots).map_while(|i| dev::spot(main, table.offsets, gd, i));
        if let Some(spot) = nearest(spots, name, lies, picked, whole) {
            dev::set_bool(main, table.offsets, gd, spot.flag, true);
            if spot.held != 0 {
                // A keyless holder's twin waits for the next map load,
                // which clears this.
                dev::set_bool(main, table.offsets, gd, spot.held, true);
            }
            if spot.twin != 0
                && let Some(entries) = key_entries(gd)
            {
                // Breaks the twin as the holder is.
                keys::follow(entries, spot.placed, spot.twin);
            }
        }
    })
}

/// The GameData manager `gd`'s keys, laid end to end.
pub(super) unsafe fn key_entries(gd: usize) -> Option<&'static mut [u8]> {
    let count = unsafe { *((gd + keys::KEYS) as *const u32) } as usize;
    let at = unsafe { at(gd, keys::KEYS + 8) }?;
    // SAFETY: the manager's own sorted list, `count` entries long.
    Some(unsafe { slice::from_raw_parts_mut(at as *mut u8, count * keys::KEY_STRIDE) })
}

/// A component's actor: the pickup a pouch content belongs to, the
/// liftable a liftable component belongs to.
const OWNER: usize = 0x18;
/// An actor's name.
const ACTOR_NAME: usize = 0x260;

/// The drop request's source actor. The selector receives the request
/// as its third argument and fills an initially empty result list.
const DROP_SOURCE: usize = 0x40;

/// Skip selecting a Baba's drop until Link owns the bag for that drop.
/// An empty result list tells the caller there is nothing to spawn.
#[unsafe(no_mangle)]
unsafe extern "C" fn skip_baba_drop(_drop: usize, _result: usize, request: usize) -> bool {
    use crate::switches::{NUT_BAG_SLOT, STICK_BAG_SLOT, STRING64};
    use crate::{SHUFFLED_NUT_BAG, SHUFFLED_STICK_BAG};

    let Some((main, table)) = table() else {
        return false;
    };
    if table.flags & (SHUFFLED_NUT_BAG | SHUFFLED_STICK_BAG) == 0 {
        return false;
    }
    unsafe {
        let actor_name = at(request, DROP_SOURCE)
            .and_then(|actor| at(actor, ACTOR_NAME))
            .and_then(|text| name(text as *const u8));
        let Some(actor_name) = actor_name else {
            return false;
        };
        let (setting, slot) = match fnv(actor_name) {
            // The regular and withered Babas drop nuts.
            0x208b_3e77 | 0xd481_41a6 => (SHUFFLED_NUT_BAG, NUT_BAG_SLOT),
            // Their severed stems drop sticks.
            0x0dda_1148 | 0xa762_b831 => (SHUFFLED_STICK_BAG, STICK_BAG_SLOT),
            _ => return false,
        };
        table.flags & setting != 0
            && dev::single(main, table.offsets.gamedata)
                .and_then(|gd| refill::entry(gd, STRING64, slot))
                .is_some_and(|bag| *(bag as *const u8) == 0)
    }
}

/// Link is about to update: hold what the dev switches hold, run the app's
/// request, if there is one, void him out of deep water without a scale,
/// and between events forget the last credit.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn link_update(actor: usize) {
    hooked(|main, table| unsafe {
        landing::redirect(main, table.offsets);
        rescue::watch(main, &table, actor);
        if table.flags & DEV != 0 {
            refill::refill(main, &table, actor);
            dev::serve(main, table.offsets, actor);
        }
        start::serve(main, &table, actor);
        dev::hide_minimap(main, table.offsets);
        if table.flags & ICE_TRAPS != 0 {
            look::fit(main, &table);
            freeze::freeze(main, &table, actor);
        }
        swim::drown(main, &table, actor);
        if dev::playing(main, table.offsets) == Some(false) && shared(main).with(List::idle) {
            weapon_bags::repair_missing(main, &table);
            chests::refresh(main, &table);
        }
    })
}
