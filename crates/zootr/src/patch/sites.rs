//! Where the patch branches out of the game's code: the `b`s over its
//! own code, the calls sent to the hook, and the hooked functions.

use zootr_hook::{Build, Shared, V65536, V131072, entry, list};

/// The physics step's `cbz` over the call into Havok's trace recorder, and
/// where it skips to. Made a `b`, the recorder never runs and holds the
/// cave.
pub(super) const fn gate(b: &Build) -> (u32, u32) {
    (b.branches.gate, b.branches.gate_to)
}
/// FreeType's registration of the six drivers for font formats the game
/// doesn't ship, and where it skips to. Made a `b`, their code holds the
/// rooms `far13` to `far19`.
pub(super) const fn fonts(b: &Build) -> (u32, u32) {
    (b.branches.fonts, b.branches.fonts_to)
}
/// Link's "can he catch the Boomerang" check's `tbz` into its child test
/// (the age override, then `PlayerGameParam.IsChild`), and where it skips
/// to: whether the Boomerang is back. Made a `b`, the adult catches it as
/// the child does, and every selector that asks gets the same answer.
pub(super) const fn catch(b: &Build) -> (u32, u32) {
    (b.branches.catch, b.branches.catch_to)
}
/// The `b`s written over the game's own code, each `(at, to)`.
pub(super) const fn skips(b: &Build) -> [(u32, u32); 4] {
    [gate(b), catch(b), super::gear::boots(b), fonts(b)]
}
/// Each call site and the hook entry its `bl` goes to, as an offset into
/// the hook. The event request's string argument calls, where an opening
/// chest sets its `ContentName`, go to `content_name`. The drop reader's
/// calls, where a loading room reads a chest's placement, go to
/// `drop_actor`. The bow draw's child test, which picks its guide, goes
/// to `seed_guide`, so a child Bow says "Shoot Arrow". The pickup
/// window's pouch count of the item Link got goes to `pickup_count`, so a
/// key copy shows its dungeon's key counter, not 0. The shop shelf's
/// placing of its cursor goes to `shop_select`, so it sits on a stand-in's
/// middle. The catch's size read, which hands over the landed fish, goes
/// to `fish_size`, so fishsanity knows which fish it was. The pouch add's
/// first picks for an empty ZR go to `zr_first`, so it takes an item
/// Link's age can use. The two can-lift checks' reads of the target's
/// grade go to `lift_target`, so a bag bomb lifts without the Power
/// Bracelet. The equip request's read of whether Link has the Goron
/// Bracelet goes to `bracelet_worn`, so a child keeps the Power Bracelet on
/// his wrist. The gear sites are [`gear::sites`].
pub(super) const fn calls(b: &Build) -> [(u32, u32); 13] {
    [
        (b.calls.content1, entry::CONTENT_NAME),
        (b.calls.content2, entry::CONTENT_NAME),
        (b.calls.drop1, entry::DROP_ACTOR),
        (b.calls.drop2, entry::DROP_ACTOR),
        (b.calls.seed_guide, entry::SEED_GUIDE),
        (b.calls.pickup_count, entry::PICKUP_COUNT),
        (b.calls.shop_select, entry::SHOP_SELECT),
        (b.calls.fish_size, entry::FISH_SIZE),
        (b.calls.zr_first1, entry::ZR_FIRST),
        (b.calls.zr_first2, entry::ZR_FIRST),
        (b.calls.lift_target1, entry::LIFT_TARGET),
        (b.calls.lift_target2, entry::LIFT_TARGET),
        (b.calls.bracelet_worn, entry::BRACELET_WORN),
    ]
}
/// The run node's call to the speed setter and the hook entry it goes to,
/// `run_speed`, which scales the speed in the Bunny Hood in a seed with
/// the setting.
pub(super) const fn run_call(b: &Build) -> (u32, u32) {
    (b.calls.run, entry::RUN_SPEED)
}
/// The controller device's three `GetNpadStates` calls (full key,
/// handheld, joy dual) and their hook entries, which run the trade slot's
/// cycle with the three Items page hooks, in a seed with [`MENU_CYCLE`].
pub(super) const fn npad_calls(b: &Build) -> [(u32, u32); 3] {
    [
        (b.calls.npad_full, entry::NPAD_FULL),
        (b.calls.npad_handheld, entry::NPAD_HANDHELD),
        (b.calls.npad_dual, entry::NPAD_DUAL),
    ]
}
/// The game's stubs for `nn::hid::GetNpadStates` those calls go to, in
/// the same order. The hook reaches them through its slots.
pub(super) const fn npad_stubs(b: &Build) -> [u32; 3] {
    [
        b.imports.npad_full,
        b.imports.npad_handheld,
        b.imports.npad_dual,
    ]
}
/// The game's system tick stubs, the hook's clock, in its slots' order.
pub(super) const fn tick_stubs(b: &Build) -> [u32; 2] {
    [b.imports.tick, b.imports.tick_frequency]
}
/// Each hooked function and the entry the `b` over its `pacibsp` goes to.
/// Link's update runs the mailbox's requests and the dev switches in a
/// seed with [`DEV`], and springs ice traps. The nock sets Link's
/// projectile to the drawn bow's, so a child Bow fires arrows, and the out
/// of ammo handler's message follows that projectile, not Link's age.
pub(super) const fn hooks(b: &Build) -> [(u32, u32); 21] {
    let e = &b.entries;
    [
        (e.map_loaded, entry::MAP_LOADED),
        (e.chest_made, entry::CHEST_MADE),
        (e.granted, entry::GRANTED),
        (e.link_update, entry::LINK_UPDATE),
        (e.picked, entry::PICKED),
        (e.items_built, entry::ITEMS_BUILT),
        (e.items_left, entry::ITEMS_LEFT),
        (e.ui_update, entry::UI_UPDATE),
        (e.taken, entry::TAKEN),
        (e.nock, entry::NOCKED),
        (e.emptied, entry::EMPTIED),
        (e.equipment_built, entry::EQUIPMENT_BUILT),
        (e.equipment_left, entry::EQUIPMENT_LEFT),
        (e.resident_create, entry::RESIDENT_MADE),
        (e.ocarina_input, entry::OCARINA_INPUT),
        (e.select_drops, entry::SELECT_DROPS),
        (e.lift_grade, entry::LIFT_GRADE),
        (e.guides_set, entry::GUIDES_SET),
        (e.system_update, entry::SYSTEM_UPDATE),
        (e.jump_check, entry::JUMP_CHECK),
        (e.song_guides, entry::SONG_GUIDES),
    ]
}
/// Whether build `b`'s shared state fits under its panic word, 8 byte
/// aligned, with the list's end right after the panic word.
pub(super) const fn lists_fit(b: &Build) -> bool {
    let (list, r) = (list(b), &b.regions);
    list + size_of::<Shared>() as u32 <= r.panic
        && list.is_multiple_of(8)
        && r.panic + 16 == r.list_end
}
const _: () = assert!(lists_fit(&V65536) && lists_fit(&V131072));

#[cfg(test)]
mod tests {
    use super::super::Hook;

    #[test]
    fn the_gate_skips_the_recorder() {
        for h in Hook::all() {
            let gate = &h.plain(0, &[]).unwrap()[0];
            assert_eq!(gate.at, h.build.branches.gate);
            // b gate_to, two words on
            assert_eq!(gate.bytes, 0x1400_0002u32.to_le_bytes());
        }
    }

    #[test]
    fn the_fonts_skip_six_drivers() {
        for h in Hook::all() {
            let fonts = &h.plain(0, &[]).unwrap()[3];
            assert_eq!(fonts.at, h.build.branches.fonts);
            // b fonts_to, six registrations of four words on
            assert_eq!(fonts.bytes, 0x1400_0018u32.to_le_bytes());
        }
    }

    #[test]
    fn the_catch_skips_the_child_test() {
        for h in Hook::all() {
            let catch = &h.plain(0, &[]).unwrap()[1];
            assert_eq!(catch.at, h.build.branches.catch);
            // b catch_to, over tbz w9, #8, catch_orig
            assert_eq!(catch.bytes, 0x1400_0002u32.to_le_bytes());
        }
    }
}
