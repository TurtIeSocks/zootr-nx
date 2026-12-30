//! Code that runs inside the game. Built for `aarch64-unknown-none` by
//! `zootr-patch`'s build script and written into `main` by a cheat file, with a
//! table the seed writes. On the host it builds as a plain library, so
//! the table format and level picking are tested here and shared with the
//! writer.
//!
//! Two hooks pick the next level of a progressive line Link doesn't have.
//! As a room loads, `drop_actor` writes it over a chest's placement, which
//! decides the model and the get event's extra grants. As the chest opens,
//! `content_name` sets it as the get event's `ContentName`, which decides
//! the text and the item.
//!
//! A map's chests are all made as it loads, so three more keep a second
//! chest of a line in step: `map_loaded` empties the chest list,
//! `chest_made` fills it, and `granted` recreates each closed chest's
//! content as the level it now gives. `granted` also credits key copies
//! from every holder that adds to the pouch, and `picked`, as a pickup
//! window opens, from the floor, whose take stocks the pouch without the
//! add. `taken`, as any take goes into the pouch, window or not, sets the
//! flag of the twinned holder (a pot, box, rock or hive) whose drop it was,
//! once the get's event is over: a step's gate reads that flag.
//! A take the pouch has no room for (a rupee with the wallet full, or none
//! held) skips that, so `taken_full` sets it where the pickup's update
//! drops such a pickup.
//!
//! Link's speed requests from a run, a hop's takeoff and a stop go through
//! `hood_speed` too, which scales them by the seed's Bunny Hood speed while
//! Link wears the hood.
//!
//! Link's update is hooked too. A seed with ice traps fits a trap's look
//! there and freezes Link when one springs. Every seed (the patch sets
//! [`DEV`]) also runs the request the app leaves in the [`Mailbox`] there: a
//! teleport, an age switch, the time of day, a quest step, an item to give
//! or an event to start. It also holds what the dev [`switches`] the app
//! turns on keep full.

#![cfg_attr(target_os = "none", no_std, no_main)]

mod build;
pub mod counted;
mod cursors;
pub mod dream;
pub mod entry;
pub mod fairies;
mod feather;
#[cfg(target_os = "none")]
mod game;
mod gear;
pub mod goal_key;
pub mod gray;
pub mod ground;
pub mod hunt;
pub mod keys;
pub mod landing;
pub mod layout;
pub mod look;
pub mod low;
mod mailbox;
pub mod overlay;
pub mod rescue;
pub mod saved;
mod shared;
mod slots;
pub mod small_keys;
mod spots;
pub mod start_card;
pub mod starts;

/// The guide strip's entry Return to Start shows: the guide name table's
/// 13th, a duplicate of `Back` nothing asks for, which the patch points at
/// `Warp`, the guide line the seed names.
pub const WARP_GUIDE: u32 = 13;
/// The Randomizer tab's sort guides, the 11th and 12th, also duplicates
/// of `Back`: X's names the sort key, Y's its order.
pub const SORT_GUIDE: u32 = 11;
pub const ORDER_GUIDE: u32 = 12;
/// The Randomizer tab's pause overlay preset, which its page opens the
/// overlay with, and the − menu category the preset maps to: the first
/// past the game's 0 to 6. The preset's low 5 bits are 0, so the tab sound
/// table answers it with its first entry, the − menu's sounds.
pub const ZNX_PRESET: u32 = 0x7a0;
pub const ZNX_CATEGORY: u32 = 7;
const _: () = assert!(ZNX_PRESET > 19 && ZNX_PRESET & 0x1f == 0 && ZNX_PRESET < 0x1000);
macro_rules! znx_screen {
    () => {
        "ZnxMenu_00"
    };
}
/// The Randomizer page's screen and layout, which the seed adds, and its
/// name's hash (murmur3), which the screen manager finds it by.
pub const ZNX_SCREEN: &str = znx_screen!();
pub const ZNX_SCREEN_HASH: u32 = 0x15c0_9883;
/// The page's message file, which the seed adds, nul-terminated for the
/// game's lookup.
pub const ZNX_PAGE_FILE: &str = concat!("LayoutMsg/", znx_screen!(), "\0");
pub mod switches;
mod table;
pub mod traps;
pub mod ui;

pub use build::{
    Branches, Bss, Build, Calls, Entries, Func, Funcs, Global, Got, Imports, Offsets, Regions,
    Room, Sizes, V65536, V131072, Vtables,
};
pub use cursors::{CURSOR_REACH, Cursor, moved};
pub use feather::{CAP_SLOT, FLIP, Feather, FeatherWorn, Slots, is_child};
pub use gear::{
    ADULT_KOKIRI, ARMOR_SLOT, BAG_BOMBS, BOOTS_SLOT, CHILD_ARMOR, GORON_WORN, Gauntlets,
    HANDS_SLOT, MENU_ARMOR, bag_bomb, child_armor, child_gauntlets, every_kokiri_worn,
    gear_through, hud_child, kokiri_worn, menu_category,
};
pub use mailbox::{
    ARG_ACTOR, ARG_ASK, ARG_CHALLENGE, ARG_DUNGEON, ARG_EQUIP, ARG_MIXED, ARG_NOTICE,
    ARG_STEP_NAME, ARG_SUMMARY, ARG_TAKE, ARG_WARP, Ask, DEV_EVENT, GUARD, MAILBOX, Mailbox, NAME,
    Notice, Outcome, RETURN_EVENT, STEP_EVENT, play_event, rotation,
};
#[cfg(not(target_os = "none"))]
pub use shared::LAYOUT;
pub use shared::{CHESTS, Chest, Credited, List, Shared, Swap};
#[cfg(not(target_os = "none"))]
pub use slots::SlotSpec;
pub use slots::{ARROWS, Slot};
pub use spots::{ANYWHERE, REACH, Spot, break_together, look_range, nearest};
pub use switches::SWITCHES;
pub use table::{
    AMMO_COPY, BOMBCHU_BAG, CHILD_GEAR, CHILD_GOLDEN, CHILD_SILVER, Credit, DEV, FREE_BOMBCHUS,
    FULL_WALLETS, Found, GORON_POT, HEADER, Header, ICE_TRAPS, IF, Level, Levels, MAGIC,
    MENU_CYCLE, ONE_HIT_KO, ONE_TAP_SONGS, RANDOMIZER_TAB, SHUFFLED_JUMP, SHUFFLED_LIFT,
    SHUFFLED_NUT_BAG, SHUFFLED_STICK_BAG, SHUFFLED_SWIM, Table, WARP, after_grant, fnv, give, pick,
};
#[cfg(not(target_os = "none"))]
pub use table::{TableSpec, encode};

/// The build everything here is made for: the hook is compiled against it,
/// the same in every seed, so the hook calls through its offsets with no
/// table yet, and the patch is written for it. `build.rs` compiles the
/// hook once per build, 1.0.0's with `zootr_build="v65536"`. The host's
/// tools, which run against 1.1.1, see 1.1.1's.
#[cfg(not(zootr_build = "v65536"))]
pub const OFFSETS: Build = V131072;
#[cfg(zootr_build = "v65536")]
pub const OFFSETS: Build = V65536;
/// The part of [`OFFSETS`] the running hook calls through.
const RUNTIME: Offsets = OFFSETS.offsets();

/// Where our pieces go in `main`, from [`Build::regions`].
pub const CAVE: u32 = OFFSETS.regions.cave;
pub const TABLE: u32 = OFFSETS.regions.table;
pub const PANIC: u32 = OFFSETS.regions.panic;
/// The list sits at the page tail's top end, under [`PANIC`], and moves
/// down as [`Shared`] grows.
pub const LIST: u32 = list(&OFFSETS);
const _: () = assert!(list(&V65536) >= V65536.regions.bss_end + 16, "1.0.0's list");
const _: () = assert!(
    list(&V131072) >= V131072.regions.bss_end + 16,
    "1.1.1's list"
);

/// Where build `b`'s list sits: [`LIST`] for the build the hook is made for.
pub const fn list(b: &Build) -> u32 {
    (b.regions.panic - size_of::<Shared>() as u32) & !15
}
/// Where the hook's branch slots sit, right after the entries, each one
/// word but a body or leaf hook's two: each entry hook's resume, in the
/// order the hooks are listed, then each call wrap's, then each body
/// hook's, then each leaf hook's, then the full key, handheld and joy dual
/// controller reads. The patch writes a `b` into each: past the hooked
/// function's pacibsp, to a wrapped function's first word, or to the
/// game's `GetNpadStates` stub for that style. A body hook's slot gets the
/// word its `bl` took the place of and a `ret`, a leaf hook's the word its
/// `b` took the place of and a `b` past it. Then the system tick's two stubs, `GetSystemTick` and its
/// frequency. Then the Randomizer tab's five: back into the preset map,
/// its sound pick and the − header build. Then the actor creator, which the
/// gear creations go on to.
/// One word past the last entry.
pub const SLOTS: u32 = entry::CELL_WORN + 4;

/// The Deku Seed's name hash, the projectile an empty bow says "no Deku
/// seeds" for and the draw says "Shoot Seed" for. Every other one says
/// "no arrows" and "Shoot Arrow".
pub const DEKU_SEED: u32 = 0xdc49_1eef;
