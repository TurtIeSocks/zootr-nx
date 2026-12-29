//! Where the patch branches out of the game's code: the `b`s over its
//! own code, the calls sent to the hook, and the hooked functions.

use zootr_hook::{Build, Shared, V65536, V131072, entry, list};

use crate::game::Release;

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
/// The breakables' heap in the game, in MB. A shuffled pot stands with its
/// twin, and the Market's 50 want more than it has. A breakable made past
/// that has no model, and the game crashes reading it (#1872). The patch
/// makes it [`BREAKABLES_MB`](crate::gamedata::heap::BREAKABLES_MB).
pub(super) const GAME_BREAKABLES_MB: u32 = 9;
// The patch's last write, which a cheat reads to know if it ran.
const _: () = assert!(crate::gamedata::heap::BREAKABLES_MB != GAME_BREAKABLES_MB);
/// `movk x9, #(mb << 4), lsl #48`: a heap of `mb` MB, its size the pair's
/// high half.
pub(super) const fn breakables(mb: u32) -> u32 {
    0xf2e0_0009 | (mb << 4) << 5
}
/// The shop shelf's test of whether its count box shows a total: three
/// words, each `(at, word)`. The game shows none for an item with a fixed
/// cap. The patch asks what the pickup window asks, whether the item's
/// pouch row names a bag. Keys and souls name none, so they show their
/// count alone.
pub(super) const fn shelf_total(b: &Build) -> [(u32, u32); 3] {
    let (at, to) = (b.branches.shelf_total, b.branches.shelf_total_to);
    let words = (to - at - 8) / 4;
    [
        (at, 0xf940_5008),                    // ldr x8, [x0, #0xa0]
        (at + 4, 0x3940_0108),                // ldrb w8, [x8]
        (at + 8, 0x3500_0008 | (words << 5)), // cbnz w8, shelf_total_to
    ]
}
/// The pickup window's test of an item's deal, `w8`, each word as `(at,
/// word)`. The game never opens it for a small key, a Heart Container, a
/// Heart Piece or a Gold Skulltula Token ([`REFUSED`]). The patch opens it
/// for one whose pouch row, `x20`, names a bag. None of the game's do, so
/// they count only where a seed gives them one (`Tables::count_to`).
pub(super) const fn popup_deals(b: &Build) -> [(u32, u32); 8] {
    let (at, to) = (b.branches.popup_deals - 4, b.branches.popup_deals_to);
    let words = (to - at) / 4;
    [
        (at, REFUSED[0]),
        (at + 4, REFUSED[1]),
        (at + 8, 0x1ac8_2529), // lsr w9, w9, w8
        // tbz w9, #0, popup_deals_to
        (at + 12, 0x3600_0009 | (words - 3) << 5),
        (at + 16, 0xf940_5288), // ldr x8, [x20, #0xa0]
        (at + 20, 0x3940_0108), // ldrb w8, [x8]
        // cbz w8, popup_deals_to + 4: the check itself, which a 0 fails
        (at + 24, 0x3400_0008 | (words + 1 - 6) << 5),
        (at + 28, 0x1400_0000 | (words - 7)), // b popup_deals_to
    ]
}
/// `mov w9, #0x20c; movk w9, #0x40, lsl #16`: a bit per deal the pickup
/// window refuses, by its number in the game's list.
pub(super) const REFUSED: [u32; 2] = [0x5280_4189, 0x72a0_0809];
/// Each call site and the hook entry its `bl` goes to, as an offset into
/// the hook. The event request's string argument calls, where an opening
/// chest sets its `ContentName`, go to `content_name`. The bow draw's child test, which picks its guide, goes
/// to `seed_guide`, so a child Bow says "Shoot Arrow". The pickup
/// window's pouch count of the item Link got goes to `pickup_count`, so a
/// key copy shows its dungeon's key counter, not 0. The shop shelf's six
/// go there too, its count box's two and its own four. The shop shelf's placing of its cursor goes to
/// `shop_select`, so it sits on a stand-in's middle. The catch's size read, which hands over the landed fish, goes
/// to `fish_size`, so fishsanity knows which fish it was. The pouch add's
/// first picks for an empty ZR go to `zr_first`, so it takes an item
/// Link's age can use. The two can-lift checks' reads of the target's
/// grade go to `lift_target`, so a bag bomb lifts without the Power
/// Bracelet. The equip request's read of whether Link has the Goron
/// Bracelet goes to `bracelet_worn`, so a child keeps the Power Bracelet on
/// his wrist. The gear sites are [`super::gear::sites`].
pub(super) const fn calls(b: &Build) -> [(u32, u32); 17] {
    [
        (b.calls.content1, entry::CONTENT_NAME),
        (b.calls.content2, entry::CONTENT_NAME),
        (b.calls.seed_guide, entry::SEED_GUIDE),
        (b.calls.pickup_count, entry::PICKUP_COUNT),
        (b.calls.shelf_count1, entry::PICKUP_COUNT),
        (b.calls.shelf_count2, entry::PICKUP_COUNT),
        (b.calls.shelf_open1, entry::PICKUP_COUNT),
        (b.calls.shelf_open2, entry::PICKUP_COUNT),
        (b.calls.shelf_boxless, entry::PICKUP_COUNT),
        (b.calls.shelf_recount, entry::PICKUP_COUNT),
        (b.calls.shop_select, entry::SHOP_SELECT),
        (b.calls.fish_size, entry::FISH_SIZE),
        (b.calls.zr_first1, entry::ZR_FIRST),
        (b.calls.zr_first2, entry::ZR_FIRST),
        (b.calls.lift_target1, entry::LIFT_TARGET),
        (b.calls.lift_target2, entry::LIFT_TARGET),
        (b.calls.bracelet_worn, entry::BRACELET_WORN),
    ]
}
/// The speed setter's calls from the run, a hop's takeoff and the stop,
/// and the hook entry they go to, `hood_speed`, which scales the speed in
/// the Bunny Hood by the seed's percent.
pub(super) fn hood_calls(b: &Build) -> [(u32, u32); 4] {
    let c = &b.calls;
    [c.run, c.hop, c.hop_slow, c.stop].map(|at| (at, entry::HOOD_SPEED))
}
/// The controller device's three `GetNpadStates` calls (full key,
/// handheld, joy dual) and their hook entries, which run the trade slot's
/// cycle with the three Items page hooks, in a seed with [`zootr_hook::MENU_CYCLE`].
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
/// Each function hooked at its entry and the hook entry the `b` over its
/// `pacibsp` goes to. The nock sets Link's projectile to the drawn bow's,
/// so a child Bow fires arrows, and the out of ammo handler's message
/// follows that projectile, not Link's age. The other hooked
/// functions are [`wraps`] and [`bodies`]: a build that translates the
/// game's code ahead of time places its own hooks in them, and a `b` over
/// a function's first word either clashes with one of those or splits the
/// function where it translates it. The drop reader, which has no
/// `pacibsp`, is in [`leaves`].
pub(super) const fn hooks(b: &Build) -> [(u32, u32); 18] {
    let e = &b.entries;
    [
        (e.map_loaded, entry::MAP_LOADED),
        (e.chest_made, entry::CHEST_MADE),
        (e.picked, entry::PICKED),
        (e.items_left, entry::ITEMS_LEFT),
        (e.taken, entry::TAKEN),
        (e.nock, entry::NOCKED),
        (e.emptied, entry::EMPTIED),
        (e.equipment_built, entry::EQUIPMENT_BUILT),
        (e.equipment_left, entry::EQUIPMENT_LEFT),
        (e.resident_create.at(), entry::RESIDENT_MADE),
        (e.ocarina_input, entry::OCARINA_INPUT),
        (e.lift_grade, entry::LIFT_GRADE),
        (e.guides_set, entry::GUIDES_SET),
        (e.system_update, entry::SYSTEM_UPDATE),
        (e.jump_check, entry::JUMP_CHECK),
        (e.song_guides, entry::SONG_GUIDES),
        (e.pot_update, entry::POT_UPDATED),
        (e.jump_attack_check, entry::JUMP_ATTACK_CHECK),
    ]
}

/// A call to a wrapped function: where, and whether it's a `bl` (else a
/// tail call's `b`). The patch writes the same kind to the hook entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Call {
    pub at: u32,
    pub link: bool,
}
const fn bl(at: u32) -> Call {
    Call { at, link: true }
}
const fn tail(at: u32) -> Call {
    Call { at, link: false }
}

/// A function hooked by its calls: the function, its hook entry, and
/// every direct call to it in `main`, each sent to the entry. The entry's
/// slot goes on to the function's first word.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wrap {
    pub function: u32,
    pub entry: u32,
    pub calls: &'static [Call],
}

/// The pouch add's calls, in [`Release`]'s order. 1.0.0 ends one
/// function with a tail call to it.
const POUCH_ADD_CALLS: [&[Call]; 2] = [
    &[
        bl(0x113_7864),
        bl(0x113_850c),
        bl(0x113_9ce0),
        bl(0x286_2724),
        bl(0x2e3_4ffc),
        bl(0x2e3_508c),
        bl(0x334_4cdc),
        tail(0x334_4d20),
        bl(0x334_991c),
        bl(0x334_9a74),
        bl(0x334_b288),
        bl(0x334_b56c),
        bl(0x334_bdb0),
    ],
    &[
        bl(0xc6_f72c),
        bl(0xc6_f7e4),
        bl(0x110_d064),
        bl(0x110_d4b4),
        bl(0x110_e198),
        bl(0x110_f994),
        bl(0x28b_50a8),
        bl(0x33a_4560),
        bl(0x33a_9218),
        bl(0x33a_9398),
        bl(0x33a_abd8),
        bl(0x33a_aee0),
        bl(0x33a_b714),
    ],
];
/// The drop selector's calls, in [`Release`]'s order.
const SELECT_DROPS_CALLS: [&[Call]; 2] = [
    &[bl(0xad_ada4), bl(0xae_7598), bl(0x2d9_70c0), bl(0x2d9_71f4)],
    &[
        bl(0x78_4564),
        bl(0x11f_7a60),
        bl(0x2de_b5c0),
        bl(0x2de_b6f4),
    ],
];

/// The call wraps. The pouch add's grant credits its check and gives the
/// bag a weapon came without; its call inside itself is wrapped as well.
/// The drop selector skips a Deku Baba's nuts or sticks while their bag
/// is shuffled and not found. A test checks each list is every `b` and
/// `bl` to its function in the dumped `main`.
pub(super) const fn wraps(b: &Build, release: Release) -> [Wrap; 2] {
    let e = &b.entries;
    [
        Wrap {
            function: e.granted,
            entry: entry::GRANTED,
            calls: POUCH_ADD_CALLS[release as usize],
        },
        Wrap {
            function: e.select_drops,
            entry: entry::SELECT_DROPS,
            calls: SELECT_DROPS_CALLS[release as usize],
        },
    ]
}

/// A function hooked by a `bl` inside it: the function, where the `bl`
/// goes, its hook entry, and the word the `bl` takes the place of, which the entry's
/// slot runs before it returns. Each point comes after the function has
/// stored `x30`, with no temporary register or flag live across it, and
/// its word is a load or store off a register.
#[derive(Clone, Copy, Debug)]
pub(super) struct Body {
    pub function: u32,
    pub at: u32,
    pub entry: u32,
    pub word: u32,
}

/// `stp x28, x27, [sp, #0x30]`, Link's update's sixth word.
const STP_X28_X27_30: u32 = 0xa903_6ffc;
/// `stp x28, x27, [sp, #0xe0]`, the Items page build's sixth word.
const STP_X28_X27_E0: u32 = 0xa90e_6ffc;
/// `ldr x0, [x19, #0x4b8]`, the UI update's load of its tail call's
/// argument, in its one epilogue.
const LDR_X0_X19_4B8: u32 = 0xf942_5e60;
/// `ldr x8, [x19, #0x18]`, the pickup update's load of the pickup's actor
/// once the pouch has no room for it and no get window opens.
const LDR_X8_X19_18: u32 = 0xf940_0e68;

/// The body hooks. Link's update runs the mailbox's requests and the dev
/// switches in a seed with [`zootr_hook::DEV`], and springs ice traps: its hook runs
/// in its prologue, before the update. So does the Items page build's.
/// The UI update's runs at its end, after the frame's work and before
/// the tail call it ends with. The pickup update's runs where it drops a
/// pickup the pouch has no room for, which skips the take `taken` hooks.
pub(super) const fn bodies(b: &Build, release: Release) -> [Body; 4] {
    let e = &b.entries;
    let ui_end = match release {
        Release::V100 => 0x8a8,
        Release::V111 => 0x8bc,
    };
    let no_room = match release {
        Release::V100 => 0x93c,
        Release::V111 => 0xb90,
    };
    [
        Body {
            function: e.link_update,
            at: e.link_update + 0x14,
            entry: entry::LINK_UPDATE,
            word: STP_X28_X27_30,
        },
        Body {
            function: e.items_built,
            at: e.items_built + 0x14,
            entry: entry::ITEMS_BUILT,
            word: STP_X28_X27_E0,
        },
        Body {
            function: e.ui_update,
            at: e.ui_update + ui_end,
            entry: entry::UI_UPDATE,
            word: LDR_X0_X19_4B8,
        },
        Body {
            function: e.pickup_update,
            at: e.pickup_update + no_room,
            entry: entry::TAKEN_FULL,
            word: LDR_X8_X19_18,
        },
    ]
}

/// A function hooked by a `b` over its first word that has no `pacibsp`
/// (a leaf, which keeps `x30`): the function, its hook entry, and that
/// word, which the entry's slot runs before its `b` to the second.
#[derive(Clone, Copy, Debug)]
pub(super) struct Leaf {
    pub function: u32,
    pub entry: u32,
    pub word: u32,
}

/// `ldr x8, [x1, #0x40]`, the drop reader's first word.
const LDR_X8_X1_40: u32 = 0xf940_2028;
/// `ldr x8, [x0, #0x270]`, the side hop and backflip checks' first word.
const LDR_X8_X0_270: u32 = 0xf941_3808;

/// The leaf hooks. The drop reader, as a loading room reads a chest's
/// placement, goes to `drop_actor` first. Its two calls sit on words a
/// build that translates the game's code ahead of time finds its own
/// hooks by, so the reader is hooked, not its calls. Link's side hop and
/// backflip checks go to `feather_move`, as his jump's does.
pub(super) const fn leaves(b: &Build) -> [Leaf; 3] {
    [
        Leaf {
            function: b.funcs.reader,
            entry: entry::DROP_ACTOR,
            word: LDR_X8_X1_40,
        },
        Leaf {
            function: b.entries.side_hop_check,
            entry: entry::SIDE_HOP_CHECK,
            word: LDR_X8_X0_270,
        },
        Leaf {
            function: b.entries.backflip_check,
            entry: entry::BACKFLIP_CHECK,
            word: LDR_X8_X0_270,
        },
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
    use super::super::{Hook, branch};

    /// The gate's skips the recorder, the catch's the child test, the boot
    /// state's the child return, and the fonts' six drivers.
    #[test]
    fn each_skip_branches_over_what_it_leaves_out() {
        for h in Hook::all() {
            let at = &h.build.branches;
            let (boots, on) = super::super::gear::boots(&h.build);
            let skips = [
                // b gate_to, two words on
                (at.gate, 0x1400_0002u32.to_le_bytes()),
                // b catch_to, over tbz w9, #8, catch_orig
                (at.catch, 0x1400_0002u32.to_le_bytes()),
                (boots, branch(boots, on, false)),
                // b fonts_to, six registrations of four words on
                (at.fonts, 0x1400_0018u32.to_le_bytes()),
            ];
            let plain = h.plain(0, &[]).unwrap();
            for (at, word) in skips {
                let patch = plain.iter().find(|p| p.at == at).unwrap();
                assert_eq!(patch.bytes, word, "{} {at:#x}", h.release.name());
            }
        }
    }
}
