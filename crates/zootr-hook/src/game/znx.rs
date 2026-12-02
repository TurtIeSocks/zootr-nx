//! The − menu's Randomizer tab: its place in the header, first of four.

use super::dev::single;
use super::{at, func, table};
use crate::{ZNX_CATEGORY, ZNX_PAGE_FILE, ZNX_SCREEN_HASH, ZNX_TITLE};
use core::arch::global_asm;

// The tab's entries, which the entries table in `game.rs` branches to.
global_asm!(
    // In place of the preset map's `cmp w1, #0x13` (the preset is in w21
    // too, the overlay in x19): the tab's preset
    // stores its category, then joins the rebuild the map's `b.hi` goes to.
    "preset_map_entry:",
    "cmp w21, #{preset}",
    "b.eq 2f",
    "cmp w21, #0x13",
    "b.hi 1f",
    "b preset_map_store",
    "2:",
    "mov w8, #{category}",
    "str w8, [x19, #{shown}]",
    "1:",
    "b preset_map_rebuild",
    // In place of the sound pick's `cmp w21, #0x13`: the tab's preset goes
    // to the per-preset table, whose entry for its low bits (0) is the −
    // menu's sounds.
    "preset_sound_entry:",
    "cmp w21, #{preset}",
    "b.eq 1f",
    "cmp w21, #0x13",
    "b.ls 1f",
    "b preset_sound_default",
    "1:",
    "b preset_sound_table",
    // In place of the header build's − branch's `mov w1, #4`, with the
    // overlay in x19, whether to animate in w20 and the pouch manager's
    // GOT page in x8: `minus_tabs` builds the four tabs and this returns
    // from the build as its own epilogue does. Without a table, the
    // game's own branch goes on.
    "minus_header_entry:",
    "str x8, [sp, #-0x10]!",
    "mov x0, x19",
    "mov w1, w20",
    "bl minus_tabs",
    "ldr x8, [sp], #0x10",
    "cbz w0, 1f",
    "ldp x20, x19, [sp, #0x40]",
    "ldp x22, x21, [sp, #0x30]",
    "ldr x23, [sp, #0x20]",
    "ldp x29, x30, [sp, #0x10]",
    "ldp d9, d8, [sp], #0x50",
    // retab, which the hook's target can't name.
    ".inst 0xd65f0fff",
    "1:",
    "mov w1, #4",
    "b minus_header_resume",
    preset = const crate::ZNX_PRESET,
    category = const ZNX_CATEGORY,
    shown = const SHOWN,
);

/// The overlay's tab list and its length, the shown category, and
/// whether Key Items and Threads of Time were seen unopened.
const TABS: usize = 0x330;
const TAB_COUNT: usize = 0x328;
const SHOWN: usize = 0x358;
const KEY_ITEMS_NEW: usize = 0x35d;
const LOG_NEW: usize = 0x35e;
/// A tab's layout root.
const TAB_ROOT: usize = 0x20;
/// The − menu's categories: Key Items, Threads of Time, Map.
const KEY_ITEMS: u32 = 6;
const LOG: u32 = 1;
const MAP: u32 = 2;
/// The pouch kind of the key items, and where an item list keeps its
/// count and items.
const KEY_ITEM_KIND: u32 = 4;
const LIST_COUNT: usize = 0x8;
const LIST_ITEMS: usize = 0x10;
/// The challenge log the Threads of Time test reads, in its holder.
const LOG_OF: usize = 0x4f8;
/// The message system's lookup, from its holder: `[[holder + 0x38] + 0xc8]`.
const MESSAGES_AT: [usize; 2] = [0x38, 0xc8];

/// The tab's label in the header's message file, which the seed adds.
const LABEL: &[u8] = b"Randomizer\0";
/// The screen manager's names, whose lookup (`(names, hash)`, the vtable
/// slot) gives a screen's row or -1, and its screens and their count.
const SCREEN_NAMES: usize = 0x48;
const SCREEN_FIND: usize = 0x50;
const SCREENS: usize = 0x10;
const SCREEN_COUNT: usize = 0x8;
/// A screen's layout root, and a byte that's nonzero while it's open.
const SCREEN_ROOT: usize = 0x28;
const SCREEN_OPEN: usize = 0x1a6;

type TabSet = unsafe extern "C" fn(usize, u32, bool);
type TabLight = unsafe extern "C" fn(usize, bool, bool);
type TabShow = unsafe extern "C" fn(usize, u32);
type PouchList = unsafe extern "C" fn(usize, u32) -> usize;
type Chain = unsafe extern "C" fn(usize) -> usize;
type ItemEntry = unsafe extern "C" fn(usize, u32) -> usize;
type Held = unsafe extern "C" fn(usize) -> bool;
type LogOpen = unsafe extern "C" fn(usize) -> bool;
type MapOpen = unsafe extern "C" fn() -> bool;
type Message = unsafe extern "C" fn(usize, *mut Text, *const *const u8, *const *const u8) -> u32;
type PaneFind = unsafe extern "C" fn(*const u8, usize, *mut usize) -> usize;
type PaneText = unsafe extern "C" fn(usize, usize, *const Text, u32, usize) -> u32;
type ScreenFind = unsafe extern "C" fn(usize, u32) -> i32;

/// A message the lookup fills: its text, its length, and a word the
/// game starts at -1.
#[repr(C)]
struct Text {
    text: usize,
    len: u32,
    end: i64,
}

/// The − menu's header, in place of the build's own − branch: the
/// Randomizer tab first, then Key Items, Threads of Time and Map, each
/// open as the game decides, the shown one lit. 0 without a table: the
/// game builds its own three.
///
/// # Safety
/// Only the − branch's entry calls this, with the overlay.
#[unsafe(no_mangle)]
unsafe extern "C" fn minus_tabs(overlay: usize, animate: u32) -> u32 {
    let Some((main, table)) = table() else {
        return 0;
    };
    unsafe {
        let o = table.offsets;
        let word = |off| *((overlay + off) as *const u32);
        let tabs = *((overlay + TABS) as *const *const usize);
        // Past the list, the game takes the first tab, as its own build does.
        let tab = |i: usize| *tabs.add(if (word(TAB_COUNT) as usize) > i { i } else { 0 });
        let set: TabSet = func(main, o.tab_set);
        let light: TabLight = func(main, o.tab_light);
        let show: TabShow = func(main, o.tab_show);

        let key_items = key_items_held(main, &o) && *((overlay + KEY_ITEMS_NEW) as *const u8) == 0;
        let log_open: LogOpen = func(main, o.log_open);
        let log = at(main, o.challenges as usize)
            .and_then(|h| at(h, LOG_OF))
            .is_some_and(|l| log_open(l))
            && *((overlay + LOG_NEW) as *const u8) == 0;
        let map_open: MapOpen = func(main, o.map_open);
        // Key Items' look for the Randomizer tab, which has no look of its
        // own, then its own label over Key Items'.
        let tabs_in_order = [
            (ZNX_CATEGORY, KEY_ITEMS, true),
            (KEY_ITEMS, KEY_ITEMS, key_items),
            (LOG, LOG, log),
            (MAP, MAP, map_open()),
        ];
        for (i, (category, look, open)) in tabs_in_order.into_iter().enumerate() {
            set(tab(i), look, open);
            light(tab(i), word(SHOWN) == category, animate & 1 == 1);
            show(tab(i), 0);
        }
        label(main, &o, tab(0));
    }
    1
}

/// Whether Link holds a key item, as the header's Key Items test asks.
///
/// # Safety
/// `o` is this build's.
unsafe fn key_items_held(main: usize, o: &crate::Offsets) -> bool {
    unsafe {
        let Some(manager) = single(main, o.pouch_menu) else {
            return false;
        };
        let list: PouchList = func(main, o.pouch_list);
        let name: Chain = func(main, o.item_name);
        let entry: ItemEntry = func(main, o.item_entry);
        let key: Chain = func(main, o.entry_key);
        let held: Held = func(main, o.key_held);
        let list = list(manager, KEY_ITEM_KIND);
        let count = *((list + LIST_COUNT) as *const i32);
        let items = *((list + LIST_ITEMS) as *const *const usize);
        (0..count.max(0) as usize).any(|i| held(key(entry(name(*items.add(i)), 0))))
    }
}

/// Puts the Randomizer label on `tab`, if the seed's message file has it.
///
/// # Safety
/// `tab` is a header tab.
unsafe fn label(main: usize, o: &crate::Offsets, tab: usize) {
    unsafe {
        let file = (main + o.tab_file as usize) as *const u8;
        let pane = (main + o.tab_pane as usize) as *const u8;
        put_text(
            main,
            o,
            *((tab + TAB_ROOT) as *const usize),
            file,
            pane,
            LABEL,
        );
    }
}

/// Our page's line: the seed's title on it while it's open. Each UI
/// update calls this.
///
/// # Safety
/// `o` is this build's.
#[unsafe(link_section = ".far4")]
pub(super) unsafe fn page(main: usize, o: &crate::Offsets) {
    unsafe {
        let Some(screen) = screen(main, o, ZNX_SCREEN_HASH) else {
            return;
        };
        if *((screen + SCREEN_OPEN) as *const u8) == 0 {
            return;
        }
        let Some(root) = at(screen, SCREEN_ROOT) else {
            return;
        };
        let pane = (main + o.page_pane as usize) as *const u8;
        put_text(
            main,
            o,
            root,
            ZNX_PAGE_FILE.as_ptr(),
            pane,
            ZNX_TITLE.as_bytes(),
        );
    }
}

/// The screen whose name hashes to `hash`, once the game has made it.
///
/// # Safety
/// `o` is this build's.
#[unsafe(link_section = ".far4")]
unsafe fn screen(main: usize, o: &crate::Offsets, hash: u32) -> Option<usize> {
    unsafe {
        let manager = at(main, o.screens as usize)?;
        let names = at(manager, SCREEN_NAMES)?;
        let find: ScreenFind = core::mem::transmute(at(at(names, 0)?, SCREEN_FIND)?);
        // An unknown name is -1, which the game's own lookups take as row 0.
        let row = find(names, hash);
        let count = *((manager + SCREEN_COUNT) as *const u32);
        if row < 0 || row as u32 >= count {
            return None;
        }
        at(at(manager, SCREENS)?, 8 * row as usize)
    }
}

/// Puts the line `label` of the message file `file` in the text pane at
/// `pane` under the layout `root`, if the file has it.
///
/// # Safety
/// `root` is a layout root; the three names are nul-terminated.
#[unsafe(link_section = ".far4")]
unsafe fn put_text(
    main: usize,
    o: &crate::Offsets,
    root: usize,
    file: *const u8,
    pane: *const u8,
    label: &[u8],
) {
    unsafe {
        let [system, lookup] = MESSAGES_AT;
        let Some(messages) = at(main, o.messages as usize)
            .and_then(|h| at(h, system))
            .and_then(|s| at(s, lookup))
        else {
            return;
        };
        let message: Message = func(main, o.message);
        let mut text = Text {
            text: 0,
            len: 0,
            end: -1,
        };
        let label = label.as_ptr();
        if message(messages, &mut text, &file, &label) != 0 {
            return;
        }
        let find: PaneFind = func(main, o.pane_find);
        let set: PaneText = func(main, o.pane_text);
        let mut layout = 0;
        let key = find(pane, root, &mut layout);
        if key != 0 && layout != 0 {
            set(layout, key, &text, 0, 0);
        }
    }
}
