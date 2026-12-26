//! The hooks as the game runs them: the entry stubs the patches branch to,
//! the handlers behind them, and the reads of the game's memory they share.

use core::{arch::asm, arch::global_asm, slice};

use crate::layout::actor::{Actor, Component, EquipmentUser, Node};
use crate::layout::chest::{PouchContent, WindowNode};
use crate::layout::data::{GameData, Key};
use crate::layout::menu::Status;
use crate::layout::pouch::Pouch;
use crate::layout::{At, InRows, step as at};
use crate::saved::Saved;
use crate::{
    CAVE, Credit, Credited, DEV, Found, HEADER, Header, ICE_TRAPS, LIST, List, OFFSETS, Shared,
    TABLE, Table, fnv, keys,
};

mod arrows;
mod ask;
mod baba_drops;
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
mod gamedata;
mod gear;
mod hunt;
mod known;
mod landing;
mod look;
mod low;
mod menu;
mod one_hit;
mod pot;
mod refill;
mod rescue;
mod rt;
mod songbook;
mod start;
mod swap;
mod swim;
mod taken;
mod weapon_bags;
mod znx;
mod zr;

use chests::{drop_value, level_for, owned, record, recreate, rewrite};

/// What a call into the game at the end of a hook function gave back.
/// Without it the compiler ends the function with a jump to the game's (`br`)
/// in place of a call and a `ret`, and a build that translates the game's
/// code ahead of time can't tell where that goes: it may hand the caller
/// back other x19 to x28 than it had. A test keeps every `br` out.
#[inline(always)]
fn returned<T>(result: T) -> T {
    // SAFETY: no instruction. It only sits between the call and the end.
    unsafe { asm!("", options(nomem, nostack, preserves_flags)) };
    result
}

/// The argument the chest's get event gives and shows.
const KEY: &[u8] = b"ContentName";
/// Longer than any actor name, so a runaway string stops here.
const MAX: usize = 128;

// The call sites `bl` to content_name, hood_speed, the controller reads
// and seed_guide, and the hooked functions reach their entries, each at
// its offset in `entry`, one word apart in the order the table below lays
// them out. A hooked function comes in one of four ways: a `b` over its
// pacibsp (an entry hook), a `b` over the first word of a leaf with no
// pacibsp (a leaf hook: the drop reader), a `bl` from each of its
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
// slot `b`s to the function's own, a body hook's slot runs the word its
// `bl` took the place of, then `ret`s past that `bl`, and a leaf hook's
// runs the word its `b` took the place of, then `b`s past it. With
// `from_x19` the handler gets x19 as its first argument instead of x0.
// A controller
// read calls the game's `GetNpadStates` stub through its own slot, where
// the patch writes a `b` to the stub. Every branch is direct, so a build
// that translates the game's code ahead of time can follow each one: it
// lifts an import stub as an import, never as code a pointer could reach.
// Rust that ends with a call into the game goes through `returned`, or the
// compiler makes the call a jump to a register, which no build can follow.
global_asm!(
    ".macro function_hook handler, resume, may_skip=0, sign=1, from_x19=0",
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
    ".if \\from_x19",
    "mov x0, x19",
    ".endif",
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
    // back in the result's place. With `sign` off it runs no pacibsp: a
    // leaf's slot runs its first word.
    ".macro function_hook_after handler, resume, keep=1, sign=1",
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
    ".if \\sign",
    "pacibsp",
    ".endif",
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
    "b drop_actor_entry",
    "b map_loaded_entry",
    "b chest_made_entry",
    "b granted_entry",
    "b link_update_entry",
    "b hood_speed",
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
    "b taken_full_entry",
    "b pot_updated_entry",
    "b gear_hands_entry",
    "b side_hop_check_entry",
    "b backflip_check_entry",
    "b jump_attack_check_entry",
    "b cell_equip",
    "b cell_worn",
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
    "pot_updated_resume:",
    "brk #0",
    "jump_attack_check_resume:",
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
    "taken_full_resume:",
    "brk #0",
    "brk #0",
    // The leaf hooks' slots, two words each: the word the `b` took the
    // place of, then a `b` past it.
    "drop_actor_resume:",
    "brk #0",
    "brk #0",
    "side_hop_check_resume:",
    "brk #0",
    "brk #0",
    "backflip_check_resume:",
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
    // The gear creations' slot: a `b` to the actor creator's first word.
    "gear_create_resume:",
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
    "ldrb w0, [x8, #{child}]",
    "bl gear_hud",
    "mov w8, w0",
    "ldp x29, x30, [sp], #0x10",
    "ret",
    // The same load in the gauntlets' equip.
    "gear_hands_entry:",
    "stp x29, x30, [sp, #-0x10]!",
    "ldrb w0, [x8, #{child}]",
    "bl gear_hands",
    "mov w8, w0",
    "ldp x29, x30, [sp], #0x10",
    "ret",
    // A section of their own, so the build packs these stubs like any
    // function.
    ".pushsection .text.equip_stubs, \"ax\"",
    // In place of each equipment creation's `bl` to the creator: saves the
    // creator's register args (its stack args stay put), asks `gear_create`
    // which name to make, then goes on to the creator through its slot, as
    // the call would.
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
    "mov x1, x0",
    "ldr x0, [sp, #0x10]",
    "ldp x2, x3, [sp, #0x20]",
    "ldp x4, x5, [sp, #0x30]",
    "ldp x6, x7, [sp, #0x40]",
    "ldr x8, [sp, #0x50]",
    "ldp x29, x30, [sp], #0x60",
    "b gear_create_resume",
    // In place of the pause menu's `cbz w25` past its grey test, `cmp w1,
    // #0x4` on the cell's pouch category, with the child byte in w25.
    // `gear_menu` answers the category that test takes. A build that lifts
    // the game's code ahead of time keeps x19 to x28 across a `bl`, so the
    // answer goes in w1, and every other register the menu may hold is
    // kept.
    "gear_menu_entry:",
    "stp x29, x30, [sp, #-0xa0]!",
    "stp x0, x2, [sp, #0x10]",
    "stp x3, x4, [sp, #0x20]",
    "stp x5, x6, [sp, #0x30]",
    "stp x7, x8, [sp, #0x40]",
    "stp x9, x10, [sp, #0x50]",
    "stp x11, x12, [sp, #0x60]",
    "stp x13, x14, [sp, #0x70]",
    "stp x15, x16, [sp, #0x80]",
    "str x17, [sp, #0x90]",
    "cmp w25, #0x0",
    "cset w0, ne",
    "bl gear_menu",
    "mov w1, w0",
    "ldp x0, x2, [sp, #0x10]",
    "ldp x3, x4, [sp, #0x20]",
    "ldp x5, x6, [sp, #0x30]",
    "ldp x7, x8, [sp, #0x40]",
    "ldp x9, x10, [sp, #0x50]",
    "ldp x11, x12, [sp, #0x60]",
    "ldp x13, x14, [sp, #0x70]",
    "ldp x15, x16, [sp, #0x80]",
    "ldr x17, [sp, #0x90]",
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
    // Link's checks of the moves a feather gives: `feather_move` answers
    // in their place.
    "jump_check_entry:",
    "function_hook_after feather_move, jump_check_resume, 0",
    "jump_attack_check_entry:",
    "function_hook_after feather_move, jump_attack_check_resume, 0",
    "side_hop_check_entry:",
    "function_hook_after feather_move, side_hop_check_resume, 0, 0",
    "backflip_check_entry:",
    "function_hook_after feather_move, backflip_check_resume, 0, 0",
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
    "drop_actor_entry:",
    "function_hook drop_actor, drop_actor_resume, 0, 0",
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
    // The pickup update keeps the pickup's pouch content in x19.
    "taken_full_entry:",
    "function_hook taken_full, taken_full_resume, 0, 0, 1",
    // The Goron City spinning pot's prize.
    "pot_updated_entry:",
    "function_hook pot_updated, pot_updated_resume",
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
    child = const Status::CHILD.at(),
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

/// `actor`'s name, as [`name`] reads it.
///
/// # Safety
/// `actor` is null or a live actor.
unsafe fn actor_name<'a>(actor: At<Actor>) -> Option<&'a [u8]> {
    unsafe { name(actor.to(Actor::NAME)?.chars()) }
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
    node: At<Node>,
) {
    let table = table();
    let main = main();
    // SAFETY: the offsets were found in this build of `main`.
    unsafe {
        let setter = OFFSETS.funcs.setter.of(main);
        let Some((_, table)) = table else {
            return returned(setter(request, key, value));
        };
        let give = if name(*key).is_some_and(|k| *k == *KEY) {
            let now = name(*value);
            let level = now.and_then(|now| level_for(main, &table, now, true));
            let mut vanilla = None;
            if let Some(actor) = node.actor() {
                shared(main).with(|l| l.opened(actor.0));
                vanilla = dream::opening(main, &table, actor, level.or(now));
            }
            vanilla.or(level)
        } else {
            None
        };
        let chosen = give.map(<[u8]>::as_ptr);
        // The setter keeps the pointer, and the table's names never move.
        let value = chosen.as_ref().map_or(value, |p| p as *const *const u8);
        returned(setter(request, key, value))
    }
}

/// The drop reader is about to read `placement`: a chest's level goes
/// over it first.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn drop_actor(_: *mut u8, placement: *const u8) {
    // SAFETY: the offsets were found in this build of `main`.
    unsafe {
        if let Some((main, table)) = table()
            && let Some(value) = drop_value(placement as usize)
        {
            rewrite(main, &table, placement as usize, value);
        }
    }
}

/// Link is about to nock an arrow or seed with `user`, his EquipmentUser
/// component: he nocks the drawn bow's own.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn nocked(user: At<EquipmentUser>) {
    hooked(|main, _| unsafe { arrows::nocked(main, user) })
}

/// Link drew a bow with no ammo, and the game picked its message by his
/// age. Only the hooked function's return reaches this.
#[unsafe(no_mangle)]
unsafe extern "C" fn emptied(_: usize, node: At<Node>) {
    hooked(|main, _| unsafe { arrows::emptied(main, node) })
}

/// Called in place of the child test the bow draw asks for its guide, with
/// Link: true picks the Slingshot's ("Shoot Seed"), false the Bow's
/// ("Shoot Arrow"). It follows the drawn bow's projectile, not his age.
///
/// # Safety
/// Only the game calls this, from the rewritten call site.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seed_guide(link: At<Actor>) -> bool {
    unsafe {
        if let Some((main, _)) = table()
            && let Some(seeds) = arrows::shoots_seeds(main, link)
        {
            return seeds;
        }
        returned(OFFSETS.funcs.childhood.of(main())(link))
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
    pouch: At<Pouch>,
    got: *const *const u8,
    a: u32,
    b: u32,
) -> i32 {
    unsafe {
        if let Some((main, table)) = table()
            && let Some(
                Credit::Int(counter, _) | Credit::Add(counter, _) | Credit::Ring(counter, _),
            ) = name(*got).and_then(|got| table.credit(got))
            && let Some(gd) = dev::single(main, table.offsets.gamedata)
            && let Some(keys) = gamedata::get_int(gd, Saved::at(counter))
        {
            return keys;
        }
        returned(OFFSETS.funcs.count.of(main())(pouch, got, a, b))
    }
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
        one_hit::forget(main);
        unsafe {
            rescue::loaded(main, table.offsets);
            low::loaded(main, table);
            dream::own(main, table.offsets);
        }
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
            break_together(main, table);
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
/// name.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn picked(node: usize) {
    hooked(|main, table| unsafe {
        let slot = At::<WindowNode>::new(node)
            .to(WindowNode::ACTOR)
            .map(At::unbound);
        if let Some(added) = slot
            .and_then(|s| s.pick(0))
            .and_then(|text| name(text.chars()))
        {
            if !shared(main).with(|l| l.noticed(fnv(added))) {
                credit(main, table, added, true);
            }
        }
    })
}

/// The Ints a credit on `hash` counts in: its own and, for a small key,
/// the one of the keys found.
fn counters(hash: u32) -> impl Iterator<Item = u32> {
    let found = crate::small_keys::found(Saved::at(hash));
    [Some(hash), found.map(Saved::id)].into_iter().flatten()
}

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
            Credit::Bool(hash) => dev::set_bool(main, table.offsets, gd, Saved::at(hash), true),
            Credit::Int(hash, n) | Credit::Ring(hash, n) => {
                for counter in counters(hash) {
                    gamedata::set_int(gd, Saved::at(counter), n.into());
                }
                if matches!(credit, Credit::Ring(..))
                    && let Some(boss) = crate::small_keys::boss(Saved::at(hash))
                {
                    dev::set_bool(main, table.offsets, gd, boss, true);
                }
            }
            Credit::Add(hash, n) => {
                for counter in counters(hash) {
                    gamedata::add_int(gd, Saved::at(counter), n.into());
                }
            }
            Credit::Freeze => {}
        }
    }
}

/// The Goron City spinning pot is about to update, by its AI node.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn pot_updated(node: At<Node>) {
    hooked(|main, table| unsafe {
        pot::updated(main, table, node);
    })
}

/// Before a get flips a line's steps, break each holder's step copies
/// together ([`crate::spots::break_together`]): the copy a level-up stands
/// up is then as broken as the one it replaces.
///
/// # Safety
/// The table's offsets are this build's.
unsafe fn break_together(main: usize, table: &Table) {
    let Some(gd) = (unsafe { dev::single(main, table.offsets.gamedata) }) else {
        return;
    };
    let Some(entries) = (unsafe { key_entries(gd) }) else {
        return;
    };
    let spot = |i| unsafe { dev::spot(main, table.offsets, gd, i) };
    crate::spots::break_together(table.spots, spot, entries);
}

/// The GameData manager `gd`'s keys, laid end to end.
pub(super) unsafe fn key_entries(gd: At<GameData>) -> Option<&'static mut [u8]> {
    let count = unsafe { gd.get(GameData::KEY_COUNT) } as usize;
    let keys = unsafe { gd.to(GameData::KEYS) }?;
    // SAFETY: the manager's own sorted list, `count` entries long.
    Some(unsafe { slice::from_raw_parts_mut(keys.0 as *mut u8, count * Key::SIZE) })
}

/// The pickup whose pouch content is `pouched`, and its name.
///
/// # Safety
/// `pouched` is a live pickup's pouch content.
unsafe fn pickup<'a>(pouched: usize) -> Option<(At<Actor>, &'a [u8])> {
    unsafe {
        let actor = At::<PouchContent>::new(pouched)
            .within(PouchContent::PART)
            .to(Component::ACTOR)?;
        Some((actor, actor_name(actor)?))
    }
}

/// Link is about to update: hold what the dev switches hold, run the app's
/// request, if there is one, void him out of deep water without a scale,
/// mark the checks he revealed out in the world, and between events forget
/// the last credit and mark a take that waited for its event's end.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn link_update(actor: At<Actor>) {
    hooked(|main, table| unsafe {
        landing::redirect(main, table.offsets);
        rescue::watch(main, &table, actor);
        if table.flags & DEV != 0 {
            refill::refill(main, &table, actor);
            dev::serve(main, table.offsets, actor);
        }
        low::watch(main, &table);
        // After the switches, so held health still holds.
        one_hit::watch(main, &table, actor);
        start::serve(main, &table, actor);
        start::card(main, &table, actor);
        ask::when_due(main, &table, actor);
        hunt::win(main, &table, actor);
        dev::hide_minimap(main, table.offsets, actor);
        if table.flags & ICE_TRAPS != 0 {
            look::fit(main, &table);
            freeze::freeze(main, &table, actor);
        }
        swim::drown(main, &table, actor);
        feather::update(main, &table, actor);
        known::watch(main, &table, actor);
        // Every actor's update comes here, and a Bool written now reads as
        // before until the next frame: each would write them again.
        if dev::is_player(main, table.offsets, actor)
            && dev::playing(main, table.offsets) == Some(false)
        {
            taken::mark_due(main, &table);
            if shared(main).with(List::idle) {
                weapon_bags::repair_missing(main, &table);
                low::granted(main, &table);
                chests::refresh(main, &table);
            }
        }
    })
}
